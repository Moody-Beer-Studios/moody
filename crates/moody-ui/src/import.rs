//! "Import…" (I-7): audio and MIDI files brought in from the menu, as a drop brings them
//! in, at the playhead. The files the arguments name, or those the chooser gives; tests and
//! macros name them, so they never open a chooser.

use crate::app::App;
use eframe::egui;
use moody_model::TrackId;
use serde_json::Value;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// What the chooser gave, taken on the next frame.
#[derive(Default)]
pub(crate) struct Imports {
    picked: Rc<RefCell<Vec<PathBuf>>>,
    ctx: Option<egui::Context>,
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

    pub(crate) fn tick_imports(&mut self, ctx: &egui::Context) {
        if self.imports.ctx.is_none() {
            self.imports.ctx = Some(ctx.clone());
        }
        let picked = std::mem::take(&mut *self.imports.picked.borrow_mut());
        if !picked.is_empty() {
            self.import_files(picked);
        }
    }
}
