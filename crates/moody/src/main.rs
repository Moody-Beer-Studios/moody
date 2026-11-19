//! Moody.
//!
//!   moody [PROJECT] [FILE.wav ...]
//!   moody render PROJECT [options]
//!
//! Opens the window. A project folder or `.moody` document is opened; each audio file
//! becomes a track. With no project, a new idea is started. `render` renders a project to
//! files with no window and no audio device (see `render.rs`).

mod render;

use std::path::PathBuf;
use std::time::Instant;

// Debug builds abort if the audio callback allocates or frees (B-5).
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn main() {
    // Started as the plug-in scan's helper when there is no `moody-scan` beside it.
    moody_plugins::serve_scan_if_asked();
    // Or as the helper that hosts one plug-in: the app is its own.
    moody_plugins::serve_host_if_asked();
    let started = Instant::now();
    if std::env::args_os().nth(1).is_some_and(|a| a == "render") {
        let args: Vec<String> = std::env::args_os().skip(2).map(|a| a.to_string_lossy().into_owned()).collect();
        std::process::exit(render::main(&args));
    }
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if let Err(e) = moody_ui::run(moody_ui::Options::standard(paths, started)) {
        eprintln!("moody: {e}");
        std::process::exit(1);
    }
}
