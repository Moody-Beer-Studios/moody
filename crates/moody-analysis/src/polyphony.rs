//! The notes of a sound that plays several at once (a strummed guitar, a piano), found by
//! a small network trained on many instruments (`net`). A line that plays one note at a
//! time is better found by `notes`: it hears low notes this does not, and their cents.
//!
//! The network says for every 11.6 ms how much each key sounds and how much it starts. A
//! note begins where a key's start peaks, or where the key suddenly sounds louder, and
//! lasts until the key has been quiet for a while.

mod net;

use crate::cache::CacheFiles;
use crate::onsets::mix;
use moody_dsp::resample::{Kernel, Quality};
use net::{FRAMES, HOP, KEYS, Net, RATE, WINDOW};
use std::io;
use std::path::Path;

/// The share of `plays_several`. In 360 recordings of guitar it tells accompaniment from solos
/// in 345.
const SEVERAL: f64 = 0.45;

/// The windows overlap by this many frames, and half of them are left out at either end of
/// each: there the network does not see enough of what is around.
const OVERLAP: usize = 30;
const EDGE: usize = OVERLAP / 2;
/// The samples from one window to the next, and the frames kept of each.
const STEP: usize = WINDOW - OVERLAP * HOP;
const KEPT: usize = FRAMES - OVERLAP;

/// A key that sounds has ended once it has been under `Keep::sounds` for this many frames (128 ms).
const QUIET: usize = 11;
/// A note of this many frames or fewer (58 ms) is none.
const TOO_SHORT: usize = 5;
/// The MIDI pitch of the lowest key.
const LOWEST: u8 = 21;

/// One of the notes heard together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayedNote {
    /// Where it is, seconds of the source file.
    pub from: f64,
    pub to: f64,
    /// Its MIDI pitch.
    pub pitch: u8,
    /// How sure the network is that it sounds, 0 to 1, on average over the note.
    pub sure: f32,
}

/// How sure the network must be of a note for it to be one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keep {
    Fewer,
    #[default]
    Normal,
    More,
}

impl Keep {
    pub const ALL: [Keep; 3] = [Keep::Fewer, Keep::Normal, Keep::More];

    /// A key starts where its start peaks at this or more. Chosen on recordings of guitar
    /// chords and solos, as `sounds` is: `Normal` is right most often, `More` is the original's.
    fn starts(self) -> f32 {
        [0.7, 0.6, 0.5][self as usize]
    }

    /// It sounds while it is at least this.
    fn sounds(self) -> f32 {
        [0.5, 0.4, 0.3][self as usize]
    }
}

/// The notes a file plays, for each `Keep`: by where they start, then by pitch.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Played {
    kept: [Vec<PlayedNote>; 3],
}

impl Played {
    /// The notes of a file's channels (mixed to mono). `report` is told how far it has got, 0 to 1.
    pub fn of(rate: u32, channels: &[impl AsRef<[f32]>], report: &mut dyn FnMut(f64)) -> Self {
        let mono = mix(channels);
        if rate == 0 || mono.is_empty() {
            report(1.0);
            return Self::default();
        }
        let heard = hear(&mono, rate as f64, report);
        let kept = Keep::ALL.map(|keep| decode(&heard, keep));
        report(1.0);
        Self { kept }
    }

    pub fn notes(&self, keep: Keep) -> &[PlayedNote] {
        &self.kept[keep as usize]
    }

    /// The seconds between `from` and `to` in which something sounds, and in which two notes
    /// or more do.
    pub fn sounding(&self, from: f64, to: f64) -> (f64, f64) {
        let mut edges: Vec<(f64, i32)> = Vec::new();
        for n in self.notes(Keep::Normal).iter().filter(|n| n.from < to && n.to > from) {
            edges.extend([(n.from.max(from), 1), (n.to.min(to), -1)]);
        }
        edges.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut one, mut two, mut on, mut was) = (0.0, 0.0, 0, from);
        for (at, by) in edges {
            one += if on >= 1 { at - was } else { 0.0 };
            two += if on >= 2 { at - was } else { 0.0 };
            (on, was) = (on + by, at);
        }
        (one, two)
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        for notes in &self.kept {
            bytes.extend_from_slice(&(notes.len() as u64).to_le_bytes());
            for n in notes {
                bytes.extend_from_slice(&n.from.to_le_bytes());
                bytes.extend_from_slice(&n.to.to_le_bytes());
                bytes.push(n.pitch);
                bytes.extend_from_slice(&n.sure.to_le_bytes());
            }
        }
        bytes
    }

    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut rest = bytes.strip_prefix(MAGIC)?;
        let mut take = |n: usize| -> Option<&[u8]> {
            let (head, tail) = rest.split_at_checked(n)?;
            rest = tail;
            Some(head)
        };
        let mut played = Self::default();
        for notes in &mut played.kept {
            let count = u64::from_le_bytes(take(8)?.try_into().ok()?);
            for _ in 0..count {
                let from = f64::from_le_bytes(take(8)?.try_into().ok()?);
                let to = f64::from_le_bytes(take(8)?.try_into().ok()?);
                let pitch = take(1)?[0];
                notes.push(PlayedNote { from, to, pitch, sure: f32::from_le_bytes(take(4)?.try_into().ok()?) });
            }
        }
        rest.is_empty().then_some(played)
    }
}

/// Whether a sound plays several notes at once rather than one at a time, from `sounding`:
/// two or more sound together for at least this share of the time that something does.
pub fn plays_several((one, two): (f64, f64)) -> bool {
    one > 0.0 && two / one >= SEVERAL
}

/// The version is in the magic, as in the other caches: other thresholds or another network
/// are another version.
const MAGIC: &[u8; 8] = b"MDPLAYD1";

/// The notes played, cached beside a file's other analysis by its content hash.
#[derive(Clone, Debug)]
pub struct PlayedCache {
    files: CacheFiles,
}

impl PlayedCache {
    pub fn new(cache_dir: &Path) -> Self {
        Self { files: CacheFiles::new(cache_dir.join("analysis"), "played") }
    }

    /// The cached notes of the file with this content hash; anything unreadable counts as not cached.
    pub fn load(&self, hash: &str) -> Option<Played> {
        Played::from_bytes(&self.files.read(hash)?)
    }

    pub fn store(&self, hash: &str, played: &Played) -> io::Result<()> {
        self.files.write(hash, || played.to_bytes())
    }

    /// From the cache when it has it; returns whether it came from there. A cache that cannot
    /// be written is not an error.
    pub fn get(&self, hash: &str, rate: u32, channels: &[impl AsRef<[f32]>], report: &mut dyn FnMut(f64)) -> (Played, bool) {
        if let Some(played) = self.load(hash) {
            report(1.0);
            return (played, true);
        }
        let played = Played::of(rate, channels, report);
        let _ = self.store(hash, &played);
        (played, false)
    }
}

/// What the network hears in a whole file: a row of `KEYS` for each frame.
struct Heard {
    times: Vec<f64>,
    sounds: Vec<f32>,
    starts: Vec<f32>,
}

fn hear(mono: &[f32], rate: f64, report: &mut dyn FnMut(f64)) -> Heard {
    let kernel = Kernel::new(rate, RATE, Quality::Offline);
    let len = (mono.len() as f64 * RATE / rate).ceil() as usize;
    let net = Net::new();
    let windows = (len + EDGE * HOP).div_ceil(STEP);
    let mut heard = Heard { times: Vec::new(), sounds: Vec::new(), starts: Vec::new() };
    let mut x = vec![0.0f32; WINDOW];
    for w in 0..windows {
        // The first window starts early, so that the file's start is not in the part left out.
        let first = (w * STEP) as i64 - (EDGE * HOP) as i64;
        for (i, v) in x.iter_mut().enumerate() {
            let at = first + i as i64;
            *v = if (0..len as i64).contains(&at) { kernel.sample(mono, at as f64 * rate / RATE) } else { 0.0 };
        }
        let part = net.hear(&x);
        heard.times.extend((EDGE..EDGE + KEPT).map(|f| (first + (f * HOP) as i64) as f64 / RATE));
        heard.sounds.extend_from_slice(&part.sounds[EDGE * KEYS..(EDGE + KEPT) * KEYS]);
        heard.starts.extend_from_slice(&part.starts[EDGE * KEYS..(EDGE + KEPT) * KEYS]);
        report((w + 1) as f64 / windows as f64);
    }
    // What lies past the end of the file.
    let end = len as f64 / RATE;
    let frames = heard.times.partition_point(|t| *t <= end);
    heard.times.truncate(frames);
    heard.sounds.truncate(frames * KEYS);
    heard.starts.truncate(frames * KEYS);
    heard
}

/// The notes in what the network heard, as Basic Pitch finds them (`note_creation.py`):
/// from the last start to the first, each note taking what sounds of its key and of the
/// keys beside it, so that a note is not found twice.
fn decode(heard: &Heard, keep: Keep) -> Vec<PlayedNote> {
    let frames = heard.times.len();
    let starts = starts(heard);
    let mut left = heard.sounds.clone();
    let mut out = Vec::new();
    for f in (1..frames.saturating_sub(1)).rev() {
        for key in (0..KEYS).rev() {
            let start = |f: usize| starts[f * KEYS + key];
            if start(f) < keep.starts() || start(f) <= start(f - 1) || start(f) <= start(f + 1) {
                continue;
            }
            let (mut end, mut quiet) = (f + 1, 0);
            while end < frames - 1 && quiet < QUIET {
                quiet = if left[end * KEYS + key] < keep.sounds() { quiet + 1 } else { 0 };
                end += 1;
            }
            end -= quiet;
            if end - f <= TOO_SHORT {
                continue;
            }
            let sure = (f..end).map(|i| heard.sounds[i * KEYS + key]).sum::<f32>() / (end - f) as f32;
            for i in f..end {
                left[i * KEYS + key.saturating_sub(1)..=i * KEYS + (key + 1).min(KEYS - 1)].fill(0.0);
            }
            out.push(PlayedNote { from: heard.times[f].max(0.0), to: heard.times[end], pitch: LOWEST + key as u8, sure });
        }
    }
    out.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.pitch.cmp(&b.pitch)));
    out
}

/// How much each key starts at each frame: what the network says, or where that is more,
/// how suddenly the key sounds louder than one and two frames before (its largest step in
/// the file counting as much as the network's surest start).
fn starts(heard: &Heard) -> Vec<f32> {
    let louder = |i: usize| {
        let now = heard.sounds[i];
        if i < 2 * KEYS { 0.0 } else { (now - heard.sounds[i - KEYS]).min(now - heard.sounds[i - 2 * KEYS]).max(0.0) }
    };
    let surest = heard.starts.iter().copied().fold(0.0, f32::max);
    let largest = (0..heard.sounds.len()).map(louder).fold(1e-9, f32::max);
    heard.starts.iter().enumerate().map(|(i, s)| s.max(surest * louder(i) / largest)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Strings let go one after another, each eight harmonics that die away: A2, then E3
    /// and A3, C#4, E4. A window long.
    fn strings() -> Vec<f32> {
        let notes = [(0.1, 110.0), (0.4, 164.81), (0.4, 220.0), (0.9, 277.18), (1.2, 329.63)];
        (0..WINDOW)
            .map(|i| {
                let t = i as f64 / RATE;
                let mut sum = 0.0;
                for (_, hz, u) in notes.iter().map(|(on, hz)| (on, hz, t - on)).filter(|(_, _, u)| *u >= 0.0) {
                    for h in 1..9 {
                        sum += (std::f64::consts::TAU * hz * h as f64 * u).sin() * (-2.0 * u).exp() * 0.1 / h as f64;
                    }
                }
                sum as f32
            })
            .collect()
    }

    /// The original's answers for `strings` (nmp.onnx of basic-pitch 0.4.0, run by
    /// onnxruntime), at some frames and keys: (frame, key, sounds, starts).
    const ORIGINAL: [(usize, usize, f32, f32); 25] = [
        (10, 24, 0.79728, 0.81697),
        (40, 24, 0.77737, 0.15009),
        (83, 24, 0.76161, 0.10498),
        (110, 24, 0.70235, 0.10187),
        (150, 24, 0.66581, 0.07490),
        (10, 31, 0.08447, 0.05964),
        (40, 31, 0.87808, 0.17094),
        (83, 31, 0.78563, 0.08532),
        (110, 31, 0.67771, 0.10655),
        (150, 31, 0.64182, 0.07648),
        (10, 36, 0.20016, 0.22683),
        (40, 36, 0.80692, 0.11644),
        (83, 36, 0.69076, 0.14002),
        (110, 36, 0.55794, 0.10696),
        (150, 36, 0.43846, 0.09350),
        (10, 40, 0.10164, 0.08427),
        (40, 40, 0.08294, 0.09674),
        (83, 40, 0.85773, 0.10213),
        (110, 40, 0.79487, 0.09356),
        (150, 40, 0.75566, 0.05312),
        (10, 43, 0.08801, 0.07627),
        (40, 43, 0.09194, 0.04305),
        (83, 43, 0.17650, 0.05943),
        (110, 43, 0.73858, 0.08549),
        (150, 43, 0.71709, 0.09251),
    ];

    #[test]
    fn the_share_that_sounds_together_tells_chords_from_a_line() {
        let note = |from, to, pitch| PlayedNote { from, to, pitch, sure: 0.9 };
        let of = |notes: Vec<PlayedNote>| Played { kept: [Vec::new(), notes, Vec::new()] };
        let chord = of(vec![note(1.0, 3.0, 40), note(1.0, 2.0, 47), note(1.5, 3.0, 52)]);
        assert_eq!(chord.sounding(0.0, 10.0), (2.0, 1.5 + 0.5));
        assert_eq!(chord.sounding(2.5, 10.0), (0.5, 0.5), "only what lies inside counts");
        assert!(plays_several(chord.sounding(0.0, 10.0)));
        // Strings of a line ring into each other a little.
        let line = of(vec![note(0.0, 1.1, 40), note(1.0, 2.1, 43), note(2.0, 3.0, 45)]);
        assert!(!plays_several(line.sounding(0.0, 10.0)));
        assert!(!plays_several(Played::default().sounding(0.0, 10.0)), "silence is no chord");
    }

    #[test]
    fn notes_kept_in_the_cache_come_back_as_they_were_and_a_broken_file_does_not() {
        let note = PlayedNote { from: 0.25, to: 1.5, pitch: 52, sure: 0.75 };
        let played = Played { kept: [vec![], vec![note], vec![note, PlayedNote { pitch: 59, ..note }]] };
        let bytes = played.to_bytes();
        assert_eq!(Played::from_bytes(&bytes), Some(played));
        assert_eq!(Played::from_bytes(&bytes[..bytes.len() - 1]), None);
    }

    #[test]
    fn the_network_answers_as_the_original_does() {
        let heard = Net::new().hear(&strings());
        for (frame, key, sounds, starts) in ORIGINAL {
            let i = frame * KEYS + key;
            assert!((heard.sounds[i] - sounds).abs() < 1e-3, "sounds at {frame}, {key}: {} not {sounds}", heard.sounds[i]);
            assert!((heard.starts[i] - starts).abs() < 1e-3, "starts at {frame}, {key}: {} not {starts}", heard.starts[i]);
        }
    }
}
