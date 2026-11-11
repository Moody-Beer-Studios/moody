//! Moody.
//!
//!   moody [FILE.wav ...]    open the window; each file becomes a track

use std::path::PathBuf;
use std::time::Instant;

// Debug builds abort if the audio callback allocates or frees (B-5).
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn main() {
    let started = Instant::now();
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if let Err(e) = moody_ui::run(files, started) {
        eprintln!("moody: {e}");
        std::process::exit(1);
    }
}
