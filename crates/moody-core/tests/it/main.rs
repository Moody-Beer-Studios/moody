//! moody-core's integration tests, in one binary: each file a module.

mod actions;
mod align;
mod arrangements;
mod attacks;
mod automation;
mod between_notes;
mod board;
mod clip;
mod comments;
mod controllers;
mod crossfades;
mod cues;
mod document;
mod draft;
mod drums;
mod flaws;
mod follow;
mod formats;
mod free;
mod freeze;
mod gain_line;
mod groove;
mod groups;
mod history_lines;
mod inplace;
mod item_controls;
mod items;
mod journal;
mod landing;
mod linked;
mod lock;
mod m5_seams;
mod macros;
mod midi;
mod midi_takes;
mod mix;
mod pitch;
mod pitch_cuts;
mod practice;
mod quantize;
mod retakes;
mod ripple;
mod scenarios;
mod seams;
mod sections;
mod share;
mod sound;
mod store;
mod takes;
mod templates;
mod ties;
mod tomidi;
mod twosettings;
mod undo_states;
mod variations;
mod versions;
mod visibility;
mod warp;
mod whatchanged;

use std::fs;
use std::path::{Path, PathBuf};

/// An empty folder for one test, inside Cargo's temp folder.
pub(crate) fn scratch(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    moody_core::canonical(&dir).unwrap()
}
