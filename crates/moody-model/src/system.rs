//! What Rust's standard library asks the system and has no answer to on a page on the web,
//! where it panics: the crates ask here instead.

use std::path::PathBuf;

/// The number of this process. A page has only the one.
pub fn process_id() -> u32 {
    if cfg!(target_family = "wasm") { 1 } else { std::process::id() }
}

/// The folder for files that need not be kept.
pub fn temp_dir() -> PathBuf {
    if cfg!(target_family = "wasm") { "/tmp".into() } else { std::env::temp_dir() }
}
