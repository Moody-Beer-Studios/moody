//! "Import…" (I-7): audio and MIDI files brought in from the menu, as a drop brings them
//! in, at the playhead. The files the arguments name, or those the chooser gives; tests and
//! macros name them, so they never open a chooser.
//!
//! Where a file lands is decided here once (`Landing`), for the import and for the ghost
//! the timeline draws while files are dragged over it, so that the two cannot disagree.

use crate::app::App;
use crate::midifile::{FileTempo, file_tempo, tempo_summary};
use crate::palette::Choice;
use eframe::egui;
use moody_engine::Audio;
use moody_model::smf::Song;
use moody_model::{TempoMap, TrackId};
use serde_json::{Value, json};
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
    /// `paths` holds a path a line; empty, the chooser asks for them. They go at `at`
    /// seconds, else the playhead; onto the track `track` names, or new tracks for "none",
    /// else the selected track. `tempo` answers the question a MIDI file's own tempo map
    /// asks: "file" or "project"; without it, it is asked.
    pub(crate) fn import_command(&mut self, args: &Value) {
        let paths: Vec<PathBuf> = args["paths"]
            .as_str()
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(PathBuf::from)
            .collect();
        let tempo = match args["tempo"].as_str().unwrap_or_default() {
            "" => None,
            "file" => Some(true),
            "project" => Some(false),
            other => return self.message = format!("tempo is \"file\" or \"project\", not \"{other}\""),
        };
        let at = args["at"].as_f64().filter(|at| at.is_finite()).unwrap_or_else(|| self.cursor());
        let track = match args["track"].as_str().unwrap_or_default() {
            "" => self.selected_track(),
            "none" => None,
            id => match id.parse() {
                Ok(id) => Some(id),
                Err(_) => return self.message = format!("not a track id: {id}"),
            },
        };
        if !paths.is_empty() {
            return self.import_files(paths, at, track, tempo);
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

    /// The first selected track, from the top.
    fn selected_track(&self) -> Option<TrackId> {
        let selected = &self.session.view().selection.tracks;
        self.session.project().all_tracks().iter().map(|t| t.id).find(|id| selected.contains(id))
    }

    /// Each file at `at` on `track`, as a drop there puts it: an undo step each. A MIDI file
    /// with a tempo map of its own is asked about first, unless `tempo` answers it: whether
    /// to use the file's (`true`) or keep the project's. The question stops the import
    /// until it is answered, and the answer goes for that file and every MIDI file after it,
    /// so that one import asks once at most.
    pub(crate) fn import_files(&mut self, paths: Vec<PathBuf>, at: f64, track: Option<TrackId>, tempo: Option<bool>) {
        for (n, path) in paths.iter().enumerate() {
            if tempo.is_none()
                && crate::midifile::is_midi_file(path)
                && let Ok(song) = crate::midifile::read_song(path)
                && let FileTempo::Differs { map, bar } = file_tempo(&song, &self.tempo(), at.max(0.0))
            {
                return self.ask_tempo(&paths[n..], at, track, &map, bar);
            }
            self.import_with(path, at, track, tempo.unwrap_or(false));
        }
    }

    /// Asks whether the file `paths[0]` overwrites the project's tempo and signatures with
    /// its own from `bar` on, which makes `map`, or goes in on the project's.
    fn ask_tempo(&mut self, paths: &[PathBuf], at: f64, track: Option<TrackId>, map: &TempoMap, bar: u32) {
        let file = paths[0].file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let given = json!({
            "paths": paths.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n"),
            "at": at,
            "track": track.map_or_else(|| "none".to_string(), |id| id.to_string()),
        });
        let mut choices = vec![
            Choice::new("Keep the project's tempo and signatures", "project"),
            Choice::new("Overwrite the project's with the file's tempo and signatures", "file"),
        ];
        choices[1].note = format!("{} from bar {}", tempo_summary(map, bar), bar + 1);
        choices[0].note = tempo_summary(&self.tempo(), bar);
        let question = format!("“{file}” has a tempo map of its own · Enter chooses · Esc imports nothing");
        self.ask_choice("project.import", given, "tempo", choices, question);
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
            let (at, track) = (self.cursor(), self.selected_track());
            self.import_files(picked, at, track, None);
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
