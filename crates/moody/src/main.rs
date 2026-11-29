//! Moody.
//!
//!   moody [PROJECT] [FILE.wav ...]
//!   moody render PROJECT [options]
//!   moody mcp PROJECT
//!   moody import-reaper SONG.rpp [FOLDER]
//!
//! Opens the window. A project folder or `.moody` document is opened; each audio file
//! becomes a track. With no project, a new idea is started. `render` renders a project to
//! files with no window and no audio device (see `render.rs`); `mcp` serves it to an assistant
//! outside over the Model Context Protocol (see `mcp.rs`); `import-reaper` makes a project
//! from a Reaper one (see `reaper.rs`).

// A window and no console on Windows; what is printed goes to the console it was run from.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod mcp;
mod reaper;
mod render;

use std::path::PathBuf;
use std::time::Instant;

// Debug builds abort if the audio callback allocates or frees (B-5).
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn main() {
    #[cfg(windows)]
    attach_console();
    // Started as the plug-in scan's helper when there is no `moody-scan` beside it.
    moody_plugins::serve_scan_if_asked();
    // Or as the helper that hosts one plug-in: the app is its own.
    moody_plugins::serve_host_if_asked();
    let started = Instant::now();
    if std::env::args_os().nth(1).is_some_and(|a| a == "render") {
        let args: Vec<String> = std::env::args_os().skip(2).map(|a| a.to_string_lossy().into_owned()).collect();
        std::process::exit(render::main(&args));
    }
    if std::env::args_os().nth(1).is_some_and(|a| a == "mcp") {
        let args: Vec<String> = std::env::args_os().skip(2).map(|a| a.to_string_lossy().into_owned()).collect();
        std::process::exit(mcp::main(&args));
    }
    if std::env::args_os().nth(1).is_some_and(|a| a == "import-reaper") {
        let args: Vec<String> = std::env::args_os().skip(2).map(|a| a.to_string_lossy().into_owned()).collect();
        std::process::exit(reaper::main(&args));
    }
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if let Err(e) = moody_ui::run(moody_ui::Options::standard(paths, started)) {
        eprintln!("moody: {e}");
        std::process::exit(1);
    }
}

/// Prints to the console Moody was run from, if any: a program of the window subsystem gets
/// none of its own. Output already led elsewhere (a pipe, as the scan's) is left there.
#[cfg(windows)]
fn attach_console() {
    unsafe extern "system" {
        fn AttachConsole(process: u32) -> i32;
        fn GetStdHandle(which: u32) -> *mut std::ffi::c_void;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    // SAFETY: plain Win32 calls with their documented constants.
    unsafe {
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}
