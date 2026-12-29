//! The files of a job read back once they are written (#426): that each is as long as the
//! others of its range, that the click is where the song has it, and that a `.mid` has its
//! sections and its first cue at the same times as the audio.

use super::show::NEAR;
use super::{FileResult, Format, Job, Outcome, Planned, Source};
use crate::media::Audio;
use moody_model::smf::Song;
use moody_model::{Content, ControlKind};
use std::path::Path;

/// How far a click or a cue may be from its place, seconds: nothing a player hears, and
/// more than a `.mid`'s whole microseconds a beat add up to over a set.
const CLOSE: f64 = 0.003;

/// How far before a click's place its sound is looked for, and how far after.
const LOOK: (f64, f64) = (0.012, 0.03);

/// Silence, for a file: under the dither of 16 bits.
const SILENT: f32 = 1e-4;

/// What is wrong with a written file.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    /// Its place in the job.
    pub file: usize,
    pub why: String,
}

/// What reading the files back found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Checked {
    pub faults: Vec<Fault>,
    /// How many files were read.
    pub files: usize,
    /// Places the clicks were heard at, of those asked for: the count-in, the start and every section.
    pub clicks: usize,
    /// Sections and first cues found at their time in the `.mid` files.
    pub marks: usize,
}

impl Checked {
    /// In a line, for a person.
    pub fn text(&self) -> String {
        let s = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
        match self.faults.len() {
            0 => {
                let mut out = format!("{} read back: the lengths are right", s(self.files, "file"));
                if self.clicks > 0 {
                    out += &format!(", the click is in place at {}", s(self.clicks, "point"));
                }
                if self.marks > 0 {
                    out += &format!(
                        ", {} of the MIDI in time",
                        s(self.marks, "section and cue").replace("section and cues", "sections and cues")
                    );
                }
                out
            }
            n => format!("{} read back: {} wrong", s(self.files, "file"), s(n, "thing")),
        }
    }
}

/// How long the sound of a file is, seconds, and its samples where Moody can read them.
fn sound(path: &Path, format: Format) -> Result<(f64, Option<Audio>), String> {
    if format != Format::Flac {
        let audio = Audio::load(path).map_err(|e| e.to_string())?;
        return Ok((audio.secs(), Some(audio)));
    }
    // Moody writes FLAC and does not read it: its first block says how long it is.
    let mut head = [0u8; 26];
    let read = std::fs::File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head));
    read.map_err(|e| e.to_string())?;
    if &head[..4] != b"fLaC" {
        return Err("is not a FLAC file".into());
    }
    let packed = u64::from_be_bytes(head[18..26].try_into().expect("eight bytes"));
    let (rate, frames) = (packed >> 44, packed & 0xf_ffff_ffff);
    Ok((frames as f64 / rate.max(1) as f64, None))
}

impl Job {
    /// Reads back the files that were written, `results` by their place in the job.
    pub fn check(&self, results: &[Option<FileResult>]) -> Checked {
        let mut out = Checked::default();
        let tempo = &self.project.props.tempo;
        // The first audio file of each range, which the others are held to.
        let mut lengths: Vec<(usize, f64)> = Vec::new();
        for (n, file) in self.files.iter().enumerate() {
            let Some(result) = results.get(n).and_then(Option::as_ref).filter(|r| r.outcome == Outcome::Wrote) else { continue };
            out.files += 1;
            let lead = file.lead_secs(tempo);
            let music = lead + file.to - file.from;
            let mut fault = |why: String| out.faults.push(Fault { file: n, why });
            if file.is_midi() {
                let read = std::fs::read(&result.path).map_err(|e| e.to_string());
                match read.and_then(|bytes| Song::from_bytes(&bytes)) {
                    Ok(song) => out.marks += self.check_midi(n, file, &song, lead, music, &mut fault),
                    Err(why) => fault(format!("cannot be read back: {why}")),
                }
                continue;
            }
            let (secs, audio) = match sound(&result.path, self.settings.format) {
                Ok(read) => read,
                Err(why) => {
                    fault(format!("cannot be read back: {why}"));
                    continue;
                }
            };
            // An MP3 is whole frames, with the encoder's silence before it.
            let (short, long) = match self.settings.format {
                Format::Mp3 => (0.0, 4.0 * 1152.0 / self.rate as f64),
                _ => (1.5 / self.rate as f64, 1.5 / self.rate as f64),
            };
            if secs < music - short {
                fault(format!("is {} long, and its range is {}", clock(secs), clock(music)));
            }
            let alike = |&&(m, _): &&(usize, f64)| {
                let other = &self.files[m];
                other.range == file.range && other.route == file.route
            };
            match lengths.iter().find(alike) {
                Some(&(m, length)) if (secs - length).abs() > short.max(long) => {
                    fault(format!("is {} long, and {} is {}", clock(secs), self.files[m].name, clock(length)));
                }
                Some(_) => {}
                None => lengths.push((n, secs)),
            }
            let Some(audio) = audio else { continue };
            let peak = audio.channels.iter().flat_map(|c| c.iter()).fold(0.0f32, |m, x| m.max(x.abs()));
            if peak < SILENT {
                // A stem that has nothing to play in a part of the song is silent there, and right.
                if self.has_to_sound(file) {
                    fault("is silent".into());
                }
            } else if self.settings.format != Format::Mp3 {
                for at in self.click_marks(file, lead) {
                    match onset(&audio, at) {
                        Some(off) if off.abs() <= CLOSE => out.clicks += 1,
                        Some(off) => {
                            let ms = off * 1000.0;
                            out.faults.push(Fault { file: n, why: format!("has its click at {} off by {ms:.0} ms", clock(at)) });
                        }
                        None => out.faults.push(Fault { file: n, why: format!("has no click at {}", clock(at)) }),
                    }
                }
            }
        }
        out
    }

    /// Whether something in `file` plays in its range: audio, a click or a note, muted tracks too.
    fn has_to_sound(&self, file: &Planned) -> bool {
        let whole = [(file.from, file.to)];
        let route = if file.route.is_empty() { &whole[..] } else { &file.route };
        let under = match file.source {
            Source::Track(id) => Some(self.dry_under(id)),
            Source::Master => None,
        };
        let tracks = self.project.tracks_flat().into_iter().map(|(t, _)| t);
        let mut tracks = tracks.filter(|t| under.as_ref().is_none_or(|under| under.contains(&t.id)));
        tracks.any(|t| {
            let played = t.items().filter(|i| !i.mute && i.midi().is_none_or(|m| !m.clip.notes.is_empty()));
            let mut played = played.filter(|i| route.iter().any(|(from, to)| i.start < to - NEAR && i.end() > from + NEAR));
            !super::midifile::no_audio(&self.project, t) && played.next().is_some()
        })
    }

    /// Where in `file` a click must be heard: at its start, where the music begins and at the
    /// first click of every section, for a click track; nowhere in any other file.
    fn click_marks(&self, file: &Planned, lead: f64) -> Vec<f64> {
        let Source::Track(id) = file.source else { return Vec::new() };
        let Some(track) = self.project.track(id).filter(|t| t.is_click()) else { return Vec::new() };
        let mut out = Vec::new();
        if lead > 0.0 {
            out.push(0.0);
        }
        // One muted by hand in the click editor has no sound there.
        let first = |from: f64, to: f64| {
            let clicks = track.items().filter(|i| !i.mute && i.start < to && i.end() > from).flat_map(|i| match &i.content {
                Content::Click(pattern) => pattern.clicks(&self.project.props.tempo, i.start.max(from - 1e-9), i.end().min(to)),
                _ => Vec::new(),
            });
            clicks.filter(|c| c.level > 0.0).map(|c| c.secs).min_by(f64::total_cmp)
        };
        let mut before = lead;
        let whole = [(file.from, file.to)];
        for &(from, to) in if file.route.is_empty() { &whole[..] } else { &file.route } {
            let sections = self.project.props.sections.iter().map(|s| s.start).filter(|s| *s > from && *s < to);
            let mut starts: Vec<f64> = std::iter::once(from).chain(sections).collect();
            starts.sort_by(f64::total_cmp);
            // One that a jump cuts in the middle fades, and is not looked for.
            out.extend(starts.iter().filter_map(|s| first(*s, to)).filter(|s| s + LOOK.1 < to).map(|s| before + s - from));
            before += to - from;
        }
        out.dedup_by(|a, b| (*a - *b).abs() < NEAR);
        out
    }

    /// Holds a `.mid` read back to the song: how many of its marks are in time.
    fn check_midi(&self, n: usize, file: &Planned, song: &Song, lead: f64, music: f64, fault: &mut impl FnMut(String)) -> usize {
        let secs = song.secs_at(song.len);
        if (secs - music).abs() > CLOSE {
            fault(format!("is {} long, and its range is {}", clock(secs), clock(music)));
        }
        let mut right = 0;
        // The sections, by where the song has them.
        let mut before = lead;
        let whole = [(file.from, file.to)];
        for &(from, to) in if file.route.is_empty() { &whole[..] } else { &file.route } {
            for section in self.project.props.sections.iter().filter(|s| s.start >= from - 1e-9 && s.start < to - 1e-9) {
                let at = before + section.start - from;
                let off = song.markers.iter().filter(|m| m.1 == section.name).map(|m| song.secs_at(m.0) - at);
                match off.min_by(|a, b| a.abs().total_cmp(&b.abs())) {
                    Some(off) if off.abs() <= CLOSE => right += 1,
                    Some(off) => fault(format!("has “{}” at {} off by {:.0} ms", section.name, clock(at), off * 1000.0)),
                    None => fault(format!("does not say where “{}” begins", section.name)),
                }
            }
            before += to - from;
        }
        // The first cue of each kind of message: a program, or whichever controller is first.
        if let Some(cue) = self.cues(n).first() {
            let program = |k: ControlKind| matches!(k, ControlKind::Program { .. });
            let same = |c: &&moody_model::Control| {
                c.ch == cue.ch && c.value == cue.value && (c.kind == cue.kind || (program(c.kind) && program(cue.kind)))
            };
            let found = song.tracks.iter().flat_map(|t| &t.clip.controls).filter(same).map(|c| song.secs_at(c.at) - cue.at);
            match found.min_by(|a, b| a.abs().total_cmp(&b.abs())) {
                Some(off) if off.abs() <= CLOSE => right += 1,
                Some(off) => fault(format!("has its first cue off by {:.0} ms", off * 1000.0)),
                None => fault("does not hold its first cue".into()),
            }
        }
        right
    }
}

/// How far from `at` seconds a click begins, seconds; none when nothing is heard there. A
/// click begins where it first has a third of its height.
fn onset(audio: &Audio, at: f64) -> Option<f64> {
    let rate = audio.rate as f64;
    let from = ((at - LOOK.0) * rate).round().max(0.0) as usize;
    let to = (((at + LOOK.1) * rate).round() as usize).min(audio.frames());
    if from >= to {
        return None;
    }
    let level = |i: usize| audio.channels.iter().map(|c| c[i].abs()).fold(0.0f32, f32::max);
    let peak = (from..to).map(level).fold(0.0, f32::max);
    if peak < SILENT {
        return None;
    }
    (from..to).find(|i| level(*i) >= peak / 3.0).map(|i| i as f64 / rate - at)
}

/// A time as a person reads it: 3:04.250.
fn clock(secs: f64) -> String {
    let ms = (secs * 1000.0).round().max(0.0) as u64;
    format!("{}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}
