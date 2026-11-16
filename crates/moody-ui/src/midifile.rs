//! A `.mid` dropped on the window or imported (I-7's other half): a MIDI item for each of
//! its tracks with notes or controllers, from where it was dropped (the playhead when not
//! over a lane), rescaled from the file's ticks to the model's.
//!
//! The first track goes onto the track it was dropped on when that track takes MIDI; the
//! others, and all of them otherwise, onto new tracks hearing every MIDI port, named after
//! the file's tracks, under it. One undo step.
//!
//! A file with a tempo map or signatures of its own that differ from the project's is
//! asked about (`import::ask_tempo`): kept, the notes are placed on the project's beats, as
//! a part played into it would be; used, the file's map overwrites the project's from the
//! bar of the import on (every tempo change and signature of the project from there is
//! gone), in the same undo step, and what is already there follows its
//! beats as for any change of tempo (`moody_core::retime`). Only onto a bar line: a file's
//! bars start on one.

use crate::app::App;
use crate::import::{Landing, Onto};
use moody_model::smf::Song;
use moody_model::{Colour, Item, MidiIn, Op, PPQ, Parent, Signature, TempoMap, TempoPoint, Track, TrackId, TrackSlot};
use std::path::Path;

/// Whether `path` is a file to import as MIDI, by its extension.
pub(crate) fn is_midi_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mid") || e.eq_ignore_ascii_case("midi") || e.eq_ignore_ascii_case("smf"))
}

/// The song in the MIDI file at `path`, or why it cannot be imported.
pub(crate) fn read_song(path: &Path) -> Result<Song, String> {
    let file = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let song = std::fs::read(path)
        .map_err(|e| e.to_string())
        .and_then(|bytes| Song::from_bytes(&bytes))
        .map_err(|why| format!("“{file}” cannot be read: {why}"))?;
    match song.tracks.is_empty() {
        true => Err(format!("“{file}” has no notes or controllers")),
        false => Ok(song),
    }
}

/// What a file's tempo map would do to the project's, imported at a time.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FileTempo {
    /// The file has no tempo and no signature, or they are the project's there already.
    Nothing,
    /// The project's map with the file's from `bar` on (counted from 0).
    Differs { map: TempoMap, bar: u32 },
    /// It cannot be used there, and why.
    Refused(String),
}

/// The project's map `project` overwritten by the file's from the bar at `at` seconds on:
/// every tempo change and signature of the project from there is gone, and the file's take
/// their place (what a file leaves out is its default, 120 bpm in 4/4).
pub(crate) fn file_tempo(song: &Song, project: &TempoMap, at: f64) -> FileTempo {
    if song.tempo.is_empty() && song.signatures.is_empty() {
        return FileTempo::Nothing;
    }
    let (mut bar, within) = project.bar_at(project.beat_at(at));
    if (within - project.signature_at_bar(bar).bar_beats()).abs() < 1e-6 {
        bar += 1;
    } else if within.abs() > 1e-6 {
        return FileTempo::Refused("it is not imported onto a bar line".into());
    }
    let start = project.beat_of_bar(bar);
    let mut points: Vec<TempoPoint> = project.points().iter().copied().filter(|p| p.beat < start - 1e-9).collect();
    // Until its first tempo, a file goes at 120 bpm.
    if song.tempo.first().is_none_or(|t| t.0 > 0) {
        points.push(TempoPoint::new(start, 120.0, false));
    }
    // A file holds microseconds a beat: 90 bpm comes back as 89.99995.
    let bpm = |bpm: f64| (bpm * 1000.0).round() / 1000.0;
    points.extend(song.tempo.iter().map(|&(tick, b)| TempoPoint::new(start + tick as f64 / PPQ as f64, bpm(b), false)));
    let mut signatures: Vec<Signature> = project.signatures().iter().copied().filter(|s| s.bar < bar).collect();
    // Each of the file's signatures at its bar, counted in the bars before it; until the
    // first, a file is in 4/4.
    if song.signatures.first().is_none_or(|s| s.0 > 0) {
        signatures.push(Signature { bar, beats_per_bar: 4, beat_unit: 4 });
    }
    let (mut tick, mut at_bar, mut ticks_per_bar) = (0, 0, 4 * PPQ);
    for &(at_tick, beats_per_bar, beat_unit) in &song.signatures {
        let gone = at_tick - tick;
        if beat_unit == 0 || gone % ticks_per_bar != 0 {
            return FileTempo::Refused("a signature of the file is not on a bar line of its own".into());
        }
        at_bar += (gone / ticks_per_bar) as u32;
        signatures.push(Signature { bar: bar + at_bar, beats_per_bar, beat_unit });
        (tick, ticks_per_bar) = (at_tick, beats_per_bar as i64 * 4 * PPQ / beat_unit as i64);
    }
    let map = match TempoMap::new(points, signatures) {
        Ok(map) => map,
        Err(e) => return FileTempo::Refused(e.to_string()),
    };
    // A ramp into a change the file's map takes away would move the bar itself.
    if (map.secs_at(start) - project.secs_at(start)).abs() > 1e-6 {
        return FileTempo::Refused(format!("a tempo ramp runs into bar {}", bar + 1));
    }
    match map == *project {
        true => FileTempo::Nothing,
        false => FileTempo::Differs { map, bar },
    }
}

/// The tempo and signature a map starts `bar` with, as the question shows them.
pub(crate) fn tempo_summary(map: &TempoMap, bar: u32) -> String {
    let s = map.signature_at_bar(bar);
    let bpm = map.bpm_at(map.beat_of_bar(bar));
    let more = map.points().iter().filter(|p| p.beat > map.beat_of_bar(bar)).count()
        + map.signatures().iter().filter(|g| g.bar > bar).count();
    let bpm = if bpm.fract().abs() < 0.005 { format!("{bpm:.0}") } else { format!("{bpm:.2}") };
    match more {
        0 => format!("{bpm} bpm · {}/{}", s.beats_per_bar, s.beat_unit),
        n => format!("{bpm} bpm · {}/{} · {n} change{} after", s.beats_per_bar, s.beat_unit, if n == 1 { "" } else { "s" }),
    }
}

impl App {
    /// Imports the MIDI file at `path`, with its tempo map when `use_file` and there is one
    /// to use, else on the project's.
    pub(crate) fn import_midi(&mut self, path: &Path, at: f64, onto: Option<TrackId>, use_file: bool) {
        let file = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let song = match read_song(path) {
            Ok(song) => song,
            Err(why) => return self.message = why,
        };
        let at = at.max(0.0);
        let (tempo, said) = match (use_file, file_tempo(&song, &self.tempo(), at)) {
            (true, FileTempo::Differs { map, bar }) => {
                let said = format!(", its tempo and signatures overwriting the project's from bar {}", bar + 1);
                (Some(map), said)
            }
            (_, FileTempo::Refused(why)) => (None, format!("; its tempo and signatures are left out: {why}")),
            _ => (None, String::new()),
        };
        let landings = self.midi_landings(path, &song, at, onto, tempo.as_ref());
        let composition = self.session.view().composition;
        // New tracks go under the one dropped on, or at the end.
        let under = landings.iter().find_map(|l| match l.onto {
            Onto::New { under, .. } => under,
            Onto::Track(_) => None,
        });
        let mut slot = under.and_then(|id| self.session.project().slot_of(id)).map(|s| TrackSlot { index: s.index + 1, ..s });
        let count = self.session.project().composition(composition).map_or(0, |c| c.tracks.len());
        let colours = self.theme.tracks.clone();
        let parts = song.tracks.len();
        let result = self.session.edit("Import MIDI", |t| {
            // First, so that what is there moves with its beats and the new items do not.
            if let Some(map) = tempo {
                moody_core::retime(t, |old| {
                    *old = map;
                    Ok(())
                })?;
            }
            for (n, (part, landing)) in song.tracks.into_iter().zip(landings).enumerate() {
                let item = Item::new_midi(part.clip, landing.start, landing.len);
                let lane = match landing.onto {
                    Onto::Track(id) => t.project().track(id).map(|t| t.lanes[0].id).expect("checked by midi_landings"),
                    Onto::New { name, .. } => {
                        let mut track = Track::new(name);
                        let index = slot.map_or(count + n, |s| s.index);
                        let [r, g, b] = colours[index % colours.len()];
                        track.props.colour = Some(Colour(r, g, b));
                        track.props.midi_in = Some(MidiIn::default());
                        let lane = track.lanes[0].id;
                        let here = slot.unwrap_or(TrackSlot { parent: Parent::Composition(composition), index: count + n });
                        t.apply(Op::InsertTrack { slot: here, track })?;
                        slot = Some(TrackSlot { index: here.index + 1, ..here });
                        lane
                    }
                };
                t.apply(Op::InsertItem { lane, item })?;
            }
            Ok(())
        });
        match result {
            Ok(()) => {
                let s = if parts == 1 { "" } else { "s" };
                self.message = format!("imported “{file}”: {parts} MIDI item{s}{said}");
            }
            Err(e) => self.message = e.to_string(),
        }
    }

    /// Where each track of `song`, from `path`, lands at `at`: the first on `onto` when it
    /// takes MIDI, the others (all of them otherwise) on new tracks under it, or at the end.
    /// Its length is by `tempo`, the map it is imported with, else the project's.
    pub(crate) fn midi_landings(
        &self,
        path: &Path,
        song: &Song,
        at: f64,
        onto: Option<TrackId>,
        tempo: Option<&TempoMap>,
    ) -> Vec<Landing> {
        let stem = path.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let at = at.max(0.0);
        let tempo = tempo.cloned().unwrap_or_else(|| self.tempo());
        let beat = tempo.beat_at(at);
        let onto = onto.filter(|id| self.session.project().track(*id).is_some_and(Track::takes_midi));
        let parts = song.tracks.len();
        let landing = |(n, part): (usize, &moody_model::smf::Part)| {
            let clip = &part.clip;
            let last = clip.notes.iter().map(|n| n.end()).chain(clip.controls.iter().map(|c| c.at + 1)).max().unwrap_or(0);
            // To the file's end, or at least a beat.
            let ticks = last.max(song.len).max(PPQ);
            let len = tempo.secs_at(beat + ticks as f64 / PPQ as f64) - at;
            let onto = match (n, onto) {
                (0, Some(id)) => Onto::Track(id),
                _ => {
                    let name = match part.name.trim() {
                        "" if parts == 1 => stem.clone(),
                        "" => format!("{stem} {}", n + 1),
                        name => name.to_string(),
                    };
                    Onto::New { name, under: onto }
                }
            };
            Landing { start: at, len, onto }
        };
        song.tracks.iter().enumerate().map(landing).collect()
    }
}
