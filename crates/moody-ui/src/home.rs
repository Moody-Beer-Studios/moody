//! The home folder, and paths said and typed with it as `~`.

use std::path::{Path, PathBuf};

/// The home folder. Windows itself sets no `HOME`, only shells such as Git Bash do: it has
/// `USERPROFILE`.
pub(crate) fn dir() -> Option<PathBuf> {
    ["HOME", "USERPROFILE"].into_iter().filter_map(std::env::var_os).find(|home| !home.is_empty()).map(PathBuf::from)
}

/// `path` with the home folder as `~`, as it is said in the window.
pub(crate) fn short(path: &Path) -> String {
    short_in(path, dir().as_deref())
}

fn short_in(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(inside) if inside.as_os_str().is_empty() => "~".into(),
        Some(inside) => Path::new("~").join(inside).display().to_string(),
        None => path.display().to_string(),
    }
}

/// `~/…` as the home folder: what a typed path may start with. On Windows `~\…` too.
pub(crate) fn expand(path: &str) -> PathBuf {
    expand_in(path, dir().as_deref())
}

fn expand_in(path: &str, home: Option<&Path>) -> PathBuf {
    let path = path.trim();
    let inside = path.strip_prefix('~').and_then(|rest| rest.strip_prefix(std::path::is_separator));
    match (inside, home) {
        (Some(inside), Some(home)) => home.join(inside),
        _ => PathBuf::from(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_in_the_home_folder_is_said_with_a_tilde_and_read_back() {
        let home = Path::new(if cfg!(windows) { r"C:\Users\beer" } else { "/Users/beer" });
        let song = home.join("Music").join("Night Bus");
        let said = short_in(&song, Some(home));
        assert_eq!(said, if cfg!(windows) { r"~\Music\Night Bus" } else { "~/Music/Night Bus" });
        assert_eq!(expand_in(&said, Some(home)), song);
        assert_eq!(expand_in(" ~/Music/Night Bus ", Some(home)), song);
        assert_eq!(short_in(home, Some(home)), "~");
    }

    #[test]
    fn a_path_elsewhere_stays_as_it_is() {
        let home = Path::new(if cfg!(windows) { r"C:\Users\beer" } else { "/Users/beer" });
        let near = home.with_file_name("beers").join("kick.wav");
        assert_eq!(short_in(&near, Some(home)), near.display().to_string());
        assert_eq!(short_in(&near, None), near.display().to_string());
        assert_eq!(expand_in("~beer/kick.wav", Some(home)), PathBuf::from("~beer/kick.wav"));
    }
}
