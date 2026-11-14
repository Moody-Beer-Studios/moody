//! A `.mid` dropped on the window (I-7's other half): a MIDI item for each of its tracks
//! with notes or controllers, from where it was dropped (the playhead when not over a
//! lane), rescaled from the file's ticks to the model's. The file's tempo map and
//! signatures are not applied to the project: the notes are placed on the song's beats, as
//! a part played into it would be.
//!
//! The first track goes onto the track it was dropped on when that track takes MIDI; the
//! others, and all of them otherwise, onto new tracks hearing every MIDI port, named after
//! the file's tracks, under it. One undo step.

use crate::app::App;
use moody_model::smf::Song;
use moody_model::{Colour, Item, MidiIn, Op, PPQ, Parent, Track, TrackId, TrackSlot};
use std::path::Path;

/// Whether `path` is a file to import as MIDI, by its extension.
pub(crate) fn is_midi_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mid") || e.eq_ignore_ascii_case("midi") || e.eq_ignore_ascii_case("smf"))
}

impl App {
    pub(crate) fn import_midi(&mut self, path: &Path, at: f64, onto: Option<TrackId>) {
        let file = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let song = match std::fs::read(path).map_err(|e| e.to_string()).and_then(|bytes| Song::from_bytes(&bytes)) {
            Ok(song) => song,
            Err(why) => return self.message = format!("“{file}” cannot be read: {why}"),
        };
        if song.tracks.is_empty() {
            return self.message = format!("“{file}” has no notes or controllers");
        }
        let stem = path.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let at = at.max(0.0);
        let composition = self.session.view().composition;
        let tempo = self.session.project().composition(composition).map(|c| c.props.tempo.clone()).unwrap_or_default();
        let beat = tempo.beat_at(at);
        let onto = onto.filter(|id| self.session.project().track(*id).is_some_and(Track::takes_midi));
        // New tracks go under the one dropped on, or at the end.
        let mut slot = onto.and_then(|id| self.session.project().slot_of(id)).map(|s| TrackSlot { index: s.index + 1, ..s });
        let count = self.session.project().composition(composition).map_or(0, |c| c.tracks.len());
        let colours = self.theme.tracks.clone();
        let parts = song.tracks.len();
        let result = self.session.edit("Import MIDI", |t| {
            for (n, part) in song.tracks.into_iter().enumerate() {
                let last =
                    part.clip.notes.iter().map(|n| n.end()).chain(part.clip.controls.iter().map(|c| c.at + 1)).max().unwrap_or(0);
                // To the file's end, or at least a beat.
                let ticks = last.max(song.len).max(PPQ);
                let len = tempo.secs_at(beat + ticks as f64 / PPQ as f64) - at;
                let item = Item::new_midi(part.clip, at, len);
                let lane = match (n, onto) {
                    (0, Some(id)) => t.project().track(id).map(|t| t.lanes[0].id).expect("checked above"),
                    _ => {
                        let name = match part.name.trim() {
                            "" if parts == 1 => stem.clone(),
                            "" => format!("{stem} {}", n + 1),
                            name => name.to_string(),
                        };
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
            Ok(()) => self.message = format!("imported “{file}”: {parts} MIDI item{}", if parts == 1 { "" } else { "s" }),
            Err(e) => self.message = e.to_string(),
        }
    }
}
