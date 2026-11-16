//! "Import…" (I-7): audio and MIDI files brought in from the menu, as a drop brings them
//! in, at the playhead. The files the arguments name, or those the chooser gives; tests and
//! macros name them, so they never open a chooser.
//!
//! Where a file lands is decided here once (`Landing`), for the import and for the ghost
//! the timeline draws while files are dragged over it, so that the two cannot disagree.

use crate::app::App;
use eframe::egui;
use moody_engine::Audio;
use moody_model::TrackId;
use moody_model::smf::Song;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// How long a ghost is while its file is still being read.
pub(crate) const UNKNOWN_SECS: f64 = 2.0;

/// What the chooser gave, taken on the next frame; what is known of the files being
/// dragged over the window, and their ghosts.
pub(crate) struct Imports {
    picked: Rc<RefCell<Vec<PathBuf>>>,
    ctx: Option<egui::Context>,
    /// Of each file being dragged over the window: read once per hover, off the frame.
    pub(crate) probes: HashMap<PathBuf, Probe>,
    probed: (Sender<Read>, Receiver<Read>),
    /// Where the files being dragged would land if let go now.
    pub(crate) ghosts: Vec<Ghost>,
}

/// A file read off the frame, and what it holds or why it cannot be imported.
type Read = (PathBuf, Result<Probe, String>);

impl Default for Imports {
    fn default() -> Self {
        Imports { picked: Rc::default(), ctx: None, probes: HashMap::new(), probed: channel(), ghosts: Vec::new() }
    }
}

/// What a file being dragged holds, as far as where it lands goes.
pub(crate) enum Probe {
    Reading,
    Audio(f64),
    Midi(Box<Song>),
    Refused,
}

/// What a file brings in where: an item on a track that is there, or on a new one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Landing {
    pub start: f64,
    pub len: f64,
    pub onto: Onto,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Onto {
    Track(TrackId),
    /// A new track of `name`: under `under`, or at the end of the song's tracks.
    New {
        name: String,
        under: Option<TrackId>,
    },
}

/// Where a file being dragged would land if let go now, on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Ghost {
    /// The file's name, which the ghost shows.
    pub name: String,
    /// The item's span: from its start to its end, over its track's own row.
    pub item: egui::Rect,
    /// The row of the new track it would be on, across header and lanes, and its name.
    pub row: Option<(egui::Rect, String)>,
}

impl App {
    /// `paths` holds a path a line; empty, the chooser asks for them.
    pub(crate) fn import_command(&mut self, args: &Value) {
        let paths: Vec<PathBuf> = args["paths"]
            .as_str()
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(PathBuf::from)
            .collect();
        if !paths.is_empty() {
            return self.import_files(paths);
        }
        if self.finder {
            #[cfg(target_os = "macos")]
            if let Some(ctx) = self.imports.ctx.clone()
                && crate::picker::choose_files(
                    &ctx,
                    "Choose the audio and MIDI files to import at the playhead",
                    "Import",
                    &["wav", "wave", "mid", "midi", "smf"],
                    self.imports.picked.clone(),
                )
            {
                return;
            }
        }
        self.message = "name the files to import, or drop them on the window".into();
    }

    /// Each file at the playhead, on the selected track as a drop on it would put it: an
    /// undo step each, as a drop of several files makes.
    fn import_files(&mut self, paths: Vec<PathBuf>) {
        let at = self.cursor();
        let selected = &self.session.view().selection.tracks;
        let track: Option<TrackId> = self.session.project().all_tracks().iter().map(|t| t.id).find(|id| selected.contains(id));
        for path in paths {
            self.import(&path, at, track);
        }
    }

    /// Where an audio file of `secs` lands at `at`: on `track`, else on a new track at the end.
    pub(crate) fn audio_landing(&self, path: &Path, secs: f64, at: f64, track: Option<TrackId>) -> Landing {
        let onto = match track.filter(|id| self.session.project().track(*id).is_some()) {
            Some(id) => Onto::Track(id),
            None => {
                Onto::New { name: path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), under: None }
            }
        };
        Landing { start: at.max(0.0), len: secs, onto }
    }

    /// Reads the files being dragged over the window that are not read yet, each on a
    /// thread of its own, and takes in what has been read. Forgets them once none is dragged.
    pub(crate) fn probe_hovered(&mut self, hovered: &[PathBuf]) {
        if hovered.is_empty() {
            self.imports.probes.clear();
            return;
        }
        while let Ok((path, (probe, refusal))) = self.imports.probed.1.try_recv().map(|(p, r)| (p, split(r))) {
            if let Some(slot) = self.imports.probes.get_mut(&path) {
                *slot = probe;
                if let Some(why) = refusal {
                    self.message = why;
                }
            }
        }
        for path in hovered {
            if self.imports.probes.contains_key(path) {
                continue;
            }
            self.imports.probes.insert(path.clone(), Probe::Reading);
            let (path, sender) = (path.clone(), self.imports.probed.0.clone());
            std::thread::spawn(move || {
                let read = probe(&path);
                sender.send((path, read)).ok();
            });
        }
    }

    pub(crate) fn tick_imports(&mut self, ctx: &egui::Context) {
        if self.imports.ctx.is_none() {
            self.imports.ctx = Some(ctx.clone());
        }
        let picked = std::mem::take(&mut *self.imports.picked.borrow_mut());
        if !picked.is_empty() {
            self.import_files(picked);
        }
    }

    /// Where the files being dragged would land, as the timeline last drew them.
    pub fn import_ghosts(&self) -> &[Ghost] {
        &self.imports.ghosts
    }

    /// Whether every file being dragged over the window has been read.
    pub fn hovered_read(&self) -> bool {
        !self.imports.probes.values().any(|p| matches!(p, Probe::Reading))
    }
}

/// A refusal is said once, in the status line, as the import would say it.
fn split(read: Result<Probe, String>) -> (Probe, Option<String>) {
    match read {
        Ok(probe) => (probe, None),
        Err(why) => (Probe::Refused, Some(why)),
    }
}

/// What `path` holds, read as its import reads it.
fn probe(path: &Path) -> Result<Probe, String> {
    if crate::midifile::is_midi_file(path) {
        return crate::midifile::read_song(path).map(|song| Probe::Midi(Box::new(song)));
    }
    let (rate, _, frames) = Audio::probe_wav(path).map_err(|e| e.to_string())?;
    Ok(Probe::Audio(frames as f64 / rate as f64))
}
