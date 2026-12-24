//! The theme lives in moody-draw; reading a user's theme from its file is the app's.

use std::path::{Path, PathBuf};

pub(crate) use moody_draw::theme::*;

/// Where the theme called `name` is read from, when it is a file of the user's.
pub fn file(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.toml"))
}

/// The theme called `name`: the user's file in `dir` when there is one, else the built-in
/// of that name (`load_with`).
pub fn load(name: &str, dir: &Path) -> (Theme, Vec<String>) {
    let path = file(dir, name);
    load_with(name, &path.display().to_string(), || std::fs::read_to_string(&path))
}
