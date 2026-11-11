//! Moody's window. A frontend to `moody-core`: it draws the session and turns input into
//! actions, and has no other way to change a project.

mod app;
mod peaks;
mod theme;
mod timeline;

pub use app::{App, Layout};

use eframe::egui;
use std::path::PathBuf;
use std::time::Instant;

/// Opens the window and runs until it is closed. Each of `files` becomes a track.
/// `started` is when the process began, to measure start-up (B-1).
pub fn run(files: Vec<PathBuf>, started: Instant) -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1440.0, 900.0]).with_title("Moody"),
        ..Default::default()
    };
    let create = move |cc: &eframe::CreationContext<'_>| {
        // ⌘= / ⌘- belong to the timeline, not to egui's whole-interface zoom.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        Ok(Box::new(App::new(files, started, true)) as Box<dyn eframe::App>)
    };
    eframe::run_native("moody", options, Box::new(create)).map_err(|e| e.to_string())
}
