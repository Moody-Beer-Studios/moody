//! The view of a project, kept in `.moody/view.json` so that it opens as it was left. It
//! is not part of the document and not undoable; losing the file loses nothing else.

use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// Horizontal zoom (points per second), horizontal and vertical scroll, track height and
/// playhead position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ViewState {
    pub pps: f64,
    pub scroll_t: f64,
    pub scroll_y: f64,
    pub track_h: f64,
    pub cursor: f64,
}

impl ViewState {
    fn in_range(&self) -> bool {
        let within = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        within(self.pps, 0.01, 20_000.0)
            && within(self.scroll_t, 0.0, 1e7)
            && within(self.scroll_y, 0.0, 1e7)
            && within(self.track_h, 16.0, 260.0)
            && within(self.cursor, 0.0, 1e7)
    }

    /// Reads the file; anything missing, unreadable or out of range is `None`, silently.
    pub fn read(file: &Path) -> Option<ViewState> {
        let value: Value = serde_json::from_str(&fs::read_to_string(file).ok()?).ok()?;
        let get = |key: &str| value.get(key)?.as_f64();
        let view = ViewState {
            pps: get("pps")?,
            scroll_t: get("scroll_t")?,
            scroll_y: get("scroll_y")?,
            track_h: get("track_h")?,
            cursor: get("cursor")?,
        };
        view.in_range().then_some(view)
    }

    /// Best effort: a view that cannot be kept is not worth a message.
    pub fn write(&self, file: &Path) {
        let text = json!({
            "pps": self.pps, "scroll_t": self.scroll_t, "scroll_y": self.scroll_y,
            "track_h": self.track_h, "cursor": self.cursor,
        });
        if let Some(dir) = file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(file, text.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_comes_back_and_a_bad_file_is_ignored() {
        let dir = std::env::temp_dir().join(format!("moody-viewfile-{}", std::process::id()));
        let file = dir.join(".moody").join("view.json");
        let view = ViewState { pps: 120.0, scroll_t: 3.5, scroll_y: 10.0, track_h: 90.0, cursor: 2.0 };
        view.write(&file);
        assert_eq!(ViewState::read(&file), Some(view));

        for bad in ["", "not json", "{}", r#"{"pps":-1,"scroll_t":0,"scroll_y":0,"track_h":72,"cursor":0}"#] {
            fs::write(&file, bad).unwrap();
            assert_eq!(ViewState::read(&file), None, "{bad:?}");
        }
        assert_eq!(ViewState::read(&dir.join("missing.json")), None);
        let _ = fs::remove_dir_all(dir);
    }
}
