//! A show (#425): a setlist names songs, each a project of its own, and what happens after each.
//! What plays on stage is what was prepared of them: the sound of each output and the MIDI of
//! each port, with the song's tempo and parts. `Show::lay` puts prepared songs in the order
//! of the setlist as one project, which any Moody plays; `Prepared::at` says where a song is.
//!
//! A song is always prepared with `LEAD` bars counted in, of which the show takes as many as it
//! asks for: neither another order nor another count-in needs anything prepared again.

use crate::{
    ArrangementId, BPM_RANGE, Clip, Control, ControlKind, Entry, Error, Item, Key, KeyChange, Midi, MidiOut, Note, Output, PPQ,
    Parent, Project, ProjectProps, Section, SetSongId, Signature, Source, SourceId, TempoMap, TempoPoint, Timebase, Track,
    TrackSlot,
};
use serde::{Deserialize, Serialize};

/// The version of the setlist's file.
pub const SETLIST_FORMAT: u32 = 1;

/// The bars every song is prepared with before its music.
pub const LEAD: u32 = 2;

/// The longest a show waits by itself between two songs, seconds.
pub const MAX_PAUSE: f64 = 600.0;

/// Beside a rounding error, in beats and bars.
const NEAR: f64 = 1e-6;

/// The silence laid after a song that waits, past its tail, seconds.
const APART: f64 = 1.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setlist {
    pub format: u32,
    /// Bars counted in before each song, at most `LEAD`.
    pub count_in: u32,
    pub songs: Vec<SetSong>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetSong {
    /// What its prepared copy goes by, wherever the song stands and whatever it is called.
    pub id: SetSongId,
    /// The project's folder: from the setlist's own when it lies in it, else in full.
    pub project: String,
    /// The song's name, for when the project is not there to ask.
    pub name: String,
    /// The arrangement played; none is the timeline as it lies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrangement: Option<ArrangementId>,
    /// Shown on stage before it starts: "Drop D".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(default)]
    pub then: Then,
}

/// What happens after a song.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Then {
    /// The next one waits for the pedal.
    #[default]
    Wait,
    /// The next one follows on the beat, not counted in.
    On,
    /// The next one starts this many seconds after the music ends.
    After(f64),
}

impl SetSong {
    pub fn new(project: impl Into<String>, name: impl Into<String>) -> Self {
        let id = SetSongId::new();
        Self { id, project: project.into(), name: name.into(), arrangement: None, note: String::new(), then: Then::Wait }
    }
}

impl Default for Setlist {
    fn default() -> Self {
        Self { format: SETLIST_FORMAT, count_in: 1, songs: Vec::new() }
    }
}

impl Setlist {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a setlist is plain data") + "\n"
    }

    pub fn from_json(text: &str) -> Result<Setlist, Error> {
        #[derive(Deserialize)]
        struct Said {
            format: u32,
        }
        let bad = |e: serde_json::Error| Error::Format(format!("not a setlist: {e}"));
        // Its version before what it holds: a later one may hold something else.
        let format = serde_json::from_str::<Said>(text).map_err(bad)?.format;
        if format != SETLIST_FORMAT {
            return Err(Error::Format(format!("a setlist of format {format}: this Moody reads {SETLIST_FORMAT}")));
        }
        let set: Setlist = serde_json::from_str(text).map_err(bad)?;
        set.check()?;
        Ok(set)
    }

    fn check(&self) -> Result<(), Error> {
        if self.count_in > LEAD {
            return Err(Error::Invalid(format!("a show counts in {LEAD} bars at most")));
        }
        for (n, song) in self.songs.iter().enumerate() {
            if self.songs[..n].iter().any(|s| s.id == song.id) {
                return Err(Error::Invalid(format!("song {} is in the setlist twice under one id", song.id)));
            }
            if let Then::After(secs) = song.then
                && !(0.0..=MAX_PAUSE).contains(&secs)
            {
                return Err(Error::Invalid(format!("a pause is from 0 to {MAX_PAUSE} seconds")));
            }
        }
        Ok(())
    }
}

/// A stretch of a song with a name, in ticks. One without a name lies between two sections.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    pub from: i64,
    pub to: i64,
}

/// The sound a song sends to one output.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PreparedAudio {
    /// "Music", or the track with outputs of its own.
    pub name: String,
    /// Its file in the prepared song's folder.
    pub file: String,
    /// `None`: where the show's own mix goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Output>,
    pub hash: String,
    pub rate: u32,
    pub channels: u16,
    pub frames: u64,
}

/// What a track of the song sends to its MIDI port.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PreparedMidi {
    pub name: String,
    pub out: MidiOut,
    pub midi: Midi,
}

/// A song as it plays in a show. All ticks count from the start of its files, `lead` before
/// the music.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prepared {
    pub format: u32,
    /// What the song was when it was prepared: another now means it changed.
    pub key: String,
    /// The arrangement's name; empty for the timeline as it lies.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub arrangement: String,
    pub lead: i64,
    /// Where the music ends; the files go on for their tail.
    pub len: i64,
    pub tempo: TempoMap,
    /// The key it begins in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starts_in: Option<Key>,
    /// End to end over the music.
    pub parts: Vec<Part>,
    pub audio: Vec<PreparedAudio>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub midi: Vec<PreparedMidi>,
}

/// Where in a song the show is, for the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The part, counted from 0; none during the count-in.
    pub part: Option<usize>,
    /// Bars to the end of the part (or of the count-in), the one that sounds counted in: 1 in the last.
    pub bars_left: u32,
    /// The beat in the bar, from 0, and how many it has, of `unit`.
    pub beat: u32,
    pub beats: u32,
    pub unit: u32,
}

fn beats(ticks: i64) -> f64 {
    ticks as f64 / PPQ as f64
}

/// Bars from the start, with the part of the bar.
fn bars(tempo: &TempoMap, beat: f64) -> f64 {
    let (bar, within) = tempo.bar_at(beat);
    bar as f64 + within / tempo.signature_at_bar(bar).bar_beats()
}

impl Prepared {
    /// Seconds from the start of its files to `tick`.
    pub fn secs_at(&self, tick: i64) -> f64 {
        self.tempo.secs_at(beats(tick))
    }

    /// How long its music is, seconds.
    pub fn secs(&self) -> f64 {
        self.secs_at(self.len) - self.secs_at(self.lead)
    }

    /// Where the song is, `secs` from the start of its files; none once the music is over.
    pub fn at(&self, secs: f64) -> Option<Place> {
        // On the tick, so that a rounding does not leave a downbeat in the bar before.
        let tick = (self.tempo.beat_at(secs.max(0.0)) * PPQ as f64).round() as i64;
        if tick >= self.len {
            return None;
        }
        let part = self.parts.iter().position(|p| tick >= p.from && tick < p.to);
        let end = part.map_or(if tick < self.lead { self.lead } else { self.len }, |p| self.parts[p].to);
        let left = bars(&self.tempo, beats(end)) - bars(&self.tempo, beats(tick));
        let (bar, within) = self.tempo.bar_at(beats(tick));
        let signature = self.tempo.signature_at_bar(bar);
        let beat = (within * signature.beat_unit as f64 / 4.0 + NEAR) as u32;
        Some(Place {
            part,
            bars_left: ((left - NEAR).ceil() as u32).max(1),
            beat: beat.min(signature.beats_per_bar - 1),
            beats: signature.beats_per_bar,
            unit: signature.beat_unit,
        })
    }
}

/// The parts of a song in ticks from its start: the sections `arrangement` plays, or those of the
/// timeline that lie in no other, with a part without a name over what none covers.
pub fn parts_of(props: &ProjectProps, arrangement: Option<ArrangementId>, end: f64) -> Vec<Part> {
    let tick = |secs: f64| (props.tempo.beat_at(secs) * PPQ as f64).round() as i64;
    let mut out: Vec<Part> = Vec::new();
    if let Some(id) = arrangement {
        let played = props.arrangements.iter().find(|a| a.id == id).map(|a| a.played(&props.sections)).unwrap_or_default();
        let mut at = 0;
        for s in played {
            let to = at + tick(s.end()) - tick(s.start);
            out.push(Part { name: s.name.clone(), from: at, to });
            at = to;
        }
        return out;
    }
    let mut regions: Vec<&Section> = props.sections.iter().filter(|s| !s.is_marker() && s.varies.is_none()).collect();
    // The longer first where two start together: it holds the other.
    regions.sort_by(|a, b| a.start.total_cmp(&b.start).then(b.len.total_cmp(&a.len)));
    let (mut at, end) = (0, tick(end));
    for s in regions {
        let (from, to) = (tick(s.start).max(at), tick(s.end()).min(end));
        if to <= from {
            continue;
        }
        if from > at {
            out.push(Part { name: String::new(), from: at, to: from });
        }
        out.push(Part { name: s.name.clone(), from, to });
        at = to;
    }
    if at < end {
        out.push(Part { name: String::new(), from: at, to: end });
    }
    out
}

/// The tempo map of a song given as a `.mid` has it: changes by tick.
pub fn tempo_of(song: &crate::smf::Song) -> Result<TempoMap, Error> {
    let points = song.tempo.iter().map(|(at, bpm)| TempoPoint::new(beats(*at), *bpm, false)).collect();
    let mut signatures: Vec<Signature> = Vec::new();
    let mut last = 0;
    for &(at, beats_per_bar, beat_unit) in &song.signatures {
        // A bar a jump cut short is a bar.
        let bar = signatures.last().map_or(0, |s| s.bar + ((beats(at - last) / s.bar_beats()).ceil() as u32).max(1));
        signatures.push(Signature { bar, beats_per_bar, beat_unit });
        last = at;
    }
    TempoMap::new(points, signatures)
}

/// A song in the show, seconds in its project.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Where it starts to play, its count-in first.
    pub start: f64,
    /// Where its files would start: what `Prepared::at` counts from.
    pub origin: f64,
    /// Where its music starts and ends.
    pub music: f64,
    pub music_end: f64,
    /// Where its tail has rung out.
    pub end: f64,
    /// Whether the next song starts by itself.
    pub goes_on: bool,
}

/// A setlist laid out to be played.
#[derive(Clone, Debug, PartialEq)]
pub struct Show {
    /// All songs one after another on tracks of their own. Each run of songs, from one that waits
    /// for the pedal to the next, is an arrangement: play it, and it stops after its last.
    pub project: Project,
    pub songs: Vec<Placed>,
    /// The files its sources play: the song, counted from 0, and the file in its folder.
    pub files: Vec<(SourceId, usize, String)>,
}

impl Show {
    /// Lays `songs` out, each a song of the setlist and what was prepared of it.
    pub fn lay(count_in: u32, songs: &[(SetSong, Prepared)]) -> Result<Show, Error> {
        let mut points: Vec<TempoPoint> = Vec::new();
        let mut signatures: Vec<Signature> = Vec::new();
        let mut keys: Vec<KeyChange> = Vec::new();
        // Where each begins: its beat and its bar in the show, and the tick of its files played first.
        let mut begins: Vec<(f64, i64)> = Vec::new();
        let (mut beat, mut bar) = (0.0, 0u32);
        for (n, (song, prepared)) in songs.iter().enumerate() {
            let counted = if n > 0 && songs[n - 1].0.then == Then::On { 0 } else { count_in.min(LEAD) };
            let skipped = LEAD - counted;
            let from = prepared.tempo.beat_of_bar(skipped);
            begins.push((beat, (from * PPQ as f64).round() as i64));
            points.push(TempoPoint::new(beat, prepared.tempo.bpm_at(from), false));
            points.extend(
                prepared
                    .tempo
                    .points()
                    .iter()
                    .filter(|p| p.beat > from + NEAR)
                    .map(|p| TempoPoint { beat: beat + p.beat - from, ..*p }),
            );
            let first = prepared.tempo.signature_at_bar(skipped);
            signatures.push(Signature { bar, ..first });
            signatures.extend(
                prepared
                    .tempo
                    .signatures()
                    .iter()
                    .filter(|s| s.bar > skipped)
                    .map(|s| Signature { bar: bar + s.bar - skipped, ..*s }),
            );
            keys.extend(prepared.starts_in.map(|key| KeyChange { bar, key }));

            // To the next, which begins on a bar: the time between is whole bars at a tempo that fits it.
            let so_far = TempoMap::new(points.clone(), signatures.clone())?;
            let end = beat + beats(prepared.len) - from;
            let (last, within) = so_far.bar_at(end + NEAR);
            let bar_beats = so_far.signature_at_bar(last).bar_beats();
            let rest = if within < 2.0 * NEAR { 0.0 } else { bar_beats - within };
            let bpm = so_far.bpm_at(end - NEAR);
            let ended = so_far.secs_at(end);
            let rung = so_far.secs_at(beat) - prepared.tempo.secs_at(from) + files_secs(prepared);
            let gap = match song.then {
                Then::On => rest * 60.0 / bpm,
                Then::After(secs) => secs,
                Then::Wait => (rung - ended).max(0.0) + APART,
            };
            let whole = ((gap * bpm / 60.0 - rest) / bar_beats).round().max(0.0);
            let whole = if rest == 0.0 && gap > NEAR { whole.max(1.0) } else { whole };
            let between = rest + whole * bar_beats;
            if between > NEAR {
                points.push(TempoPoint::new(
                    end,
                    (between * 60.0 / gap.max(NEAR)).clamp(*BPM_RANGE.start(), *BPM_RANGE.end()),
                    false,
                ));
            }
            beat = end + between;
            bar = last + whole as u32 + u32::from(rest > 0.0);
        }
        let mut show = Show { project: Project::new(), songs: Vec::new(), files: Vec::new() };
        if songs.is_empty() {
            return Ok(show);
        }
        let mut props = show.project.props.clone();
        props.tempo = TempoMap::new(points, signatures)?;
        props.keys = keys;
        let tempo = props.tempo.clone();

        for ((song, prepared), &(beat, from)) in songs.iter().zip(&begins) {
            let at = |tick: i64| tempo.secs_at(beat + beats(tick - from));
            let (start, skipped) = (at(from), prepared.secs_at(from));
            let placed = Placed {
                start,
                origin: start - skipped,
                music: at(prepared.lead),
                music_end: at(prepared.len),
                end: (start - skipped + files_secs(prepared)).max(at(prepared.len)),
                goes_on: song.then != Then::Wait && show.songs.len() + 1 < songs.len(),
            };
            let parts = prepared.parts.iter().filter(|p| !p.name.is_empty());
            props.sections.extend(parts.map(|p| Section::new(p.name.clone(), at(p.from), at(p.to) - at(p.from))));
            for audio in &prepared.audio {
                let id = SourceId::new();
                let (rate, channels, frames) = (audio.rate, audio.channels, audio.frames);
                show.project.sources.push(Source { id, path: String::new(), hash: audio.hash.clone(), rate, channels, frames });
                show.files.push((id, show.songs.len(), audio.file.clone()));
                let mut item = Item::new(id, start, frames as f64 / rate as f64 - skipped, skipped);
                item.timebase = Timebase::Absolute;
                let mut track = Track::new(format!("{} · {}", song.name, audio.name));
                track.props.output = audio.output;
                add(&mut show.project, track, item)?;
            }
            for midi in &prepared.midi {
                let item = Item::new_midi(clip_from(&midi.midi.clip, from), start, placed.music_end - start);
                let mut track = Track::new(format!("{} · {}", song.name, midi.name));
                track.props.midi_out = Some(midi.out.clone());
                add(&mut show.project, track, item)?;
            }
            show.songs.push(placed);
        }
        // Over each song a section of its own, and an arrangement of those that play in one go.
        for n in 0..songs.len() {
            let to = if show.songs[n].goes_on { show.songs[n + 1].start } else { show.songs[n].end };
            let whole = Section::new(songs[n].0.name.clone(), show.songs[n].start, to - show.songs[n].start);
            if n == 0 || !show.songs[n - 1].goes_on {
                // The number keeps apart a song played twice.
                props.arrangements.push(crate::Arrangement::new(format!("{} {}", n + 1, songs[n].0.name), Vec::new()));
            }
            props.arrangements.last_mut().expect("made for the first").entries.push(Entry::once(whole.id));
            props.sections.push(whole);
        }
        crate::Op::SetProject { props }.apply(&mut show.project)?;
        Ok(show)
    }

    /// What plays when song `n` is started: from where to where, and the last song in it.
    pub fn run(&self, n: usize) -> Option<(f64, f64, usize)> {
        let start = self.songs.get(n)?.start;
        let last = (n..self.songs.len()).find(|k| !self.songs[*k].goes_on)?;
        Some((start, self.songs[last].end, last))
    }

    /// The song `secs` is in: a pause that ends by itself belongs to the song before it.
    pub fn song_at(&self, secs: f64) -> Option<usize> {
        self.songs.iter().rposition(|s| s.start <= secs + NEAR)
    }
}

fn add(project: &mut Project, mut track: Track, item: Item) -> Result<(), Error> {
    track.lanes[0].items.push(item);
    let slot = TrackSlot { parent: Parent::Root, index: project.tracks.len() };
    crate::Op::InsertTrack { slot, track }.apply(project).map(|_| ())
}

/// The seconds of the longest of its files.
fn files_secs(prepared: &Prepared) -> f64 {
    prepared.audio.iter().map(|a| a.frames as f64 / a.rate as f64).fold(prepared.secs_at(prepared.len), f64::max)
}

/// `clip` from tick `from` on, counted from it: what was set before it is set at its start.
fn clip_from(clip: &Clip, from: i64) -> Clip {
    let slot = |c: &Control| {
        let kind = match c.kind {
            ControlKind::Program { .. } => ControlKind::Program { bank: None },
            kind => kind,
        };
        (c.ch, kind)
    };
    let notes = clip.notes.iter().filter(|n| n.at >= from).map(|n| Note { at: n.at - from, ..*n }).collect();
    let mut controls: Vec<Control> = Vec::new();
    for c in &clip.controls {
        let c = Control { at: (c.at - from).max(0), ..*c };
        if c.at == 0 {
            controls.retain(|k| slot(k) != slot(&c));
        }
        controls.push(c);
    }
    Clip::new(notes, controls)
}
