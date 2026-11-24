//! The view of a project, kept in `.moody/view.json` so that it opens as it was left. It
//! is not part of the document and not undoable; losing the file loses nothing else.

use moody_model::{SetId, TrackId};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Horizontal zoom (points per second), horizontal and vertical scroll, track height,
/// the factor of it that tracks of a height of their own have, the height of the Tempo
/// lane, the panel of the lower zone and its height, and playhead position.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ViewState {
    pub pps: f64,
    pub scroll_t: f64,
    pub scroll_y: f64,
    pub track_h: f64,
    pub tempo_h: f64,
    pub scales: BTreeMap<TrackId, f64>,
    /// What the lower zone shows, by name ("mixer"); empty while it is closed.
    pub lower: String,
    pub lower_h: f64,
    pub cursor: f64,
    /// Which tracks are shown: the hidden ones, the folded folders and the visibility set
    /// last recalled (T-10, T-8). Each user's own, as the rest of the view is.
    pub hidden: BTreeSet<TrackId>,
    pub folded: BTreeSet<TrackId>,
    pub set: Option<SetId>,
    /// The arrangement chosen to play (O-4), if one is.
    pub arrangement: Option<moody_model::ArrangementId>,
    /// The time range, the one turned off, and whether the range is looped.
    pub range: Option<(f64, f64)>,
    pub range_off: Option<(f64, f64)>,
    pub looping: bool,
    /// Whether the mixer shows the path of the selection instead of the tracks shown.
    pub mixer_path: bool,
}

impl ViewState {
    fn in_range(&self) -> bool {
        let within = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        within(self.pps, 0.01, 20_000.0)
            && within(self.scroll_t, 0.0, 1e7)
            && within(self.scroll_y, 0.0, 1e7)
            && within(self.track_h, 16.0, 260.0)
            && within(self.tempo_h, 20.0, 240.0)
            && within(self.lower_h, 100.0, 4000.0)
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
            // Missing in files from before the lane could be resized: the default.
            tempo_h: get("tempo_h").unwrap_or(crate::lanes::TEMPO_H as f64),
            // Missing in files from before tracks had a height of their own; an entry that
            // cannot be read is the default height, not a reason to lose the rest.
            scales: value
                .get("track_scales")
                .and_then(Value::as_object)
                .map(|map| {
                    let entry = |(id, v): (&String, &Value)| Some((id.parse().ok()?, v.as_f64()?));
                    map.iter().filter_map(entry).filter(|(_, f)| f.is_finite() && (0.05..=20.0).contains(f)).collect()
                })
                .unwrap_or_default(),
            // Missing in files from before the lower zone: closed, at its default height.
            lower: value.get("lower").and_then(Value::as_str).unwrap_or_default().to_string(),
            lower_h: get("lower_h").unwrap_or(crate::mixer::LOWER_H as f64),
            cursor: get("cursor")?,
            // Missing in files from before tracks could be hidden: all shown, none folded.
            hidden: ids(&value, "hidden"),
            folded: ids(&value, "folded"),
            set: value.get("set").and_then(Value::as_str).and_then(|id| id.parse().ok()),
            // Missing in files from before arrangements: the timeline as it lies.
            arrangement: value.get("arrangement").and_then(Value::as_str).and_then(|id| id.parse().ok()),
            // Missing in files from before the range was kept: none, and no loop.
            range: span(&value, "range"),
            range_off: span(&value, "range_off"),
            looping: value.get("looping").and_then(Value::as_bool).unwrap_or(false),
            mixer_path: value.get("mixer_path").and_then(Value::as_bool).unwrap_or(false),
        };
        view.in_range().then_some(view)
    }

    /// Best effort: a view that cannot be kept is not worth a message.
    pub fn write(&self, file: &Path) {
        let scales: BTreeMap<String, f64> = self.scales.iter().map(|(id, f)| (id.to_string(), *f)).collect();
        let text = json!({
            "pps": self.pps, "scroll_t": self.scroll_t, "scroll_y": self.scroll_y,
            "track_h": self.track_h, "tempo_h": self.tempo_h, "track_scales": scales,
            "lower": self.lower, "lower_h": self.lower_h, "cursor": self.cursor,
            "hidden": self.hidden.iter().map(TrackId::to_string).collect::<Vec<_>>(),
            "folded": self.folded.iter().map(TrackId::to_string).collect::<Vec<_>>(),
            "set": self.set.map(|id| id.to_string()),
            "arrangement": self.arrangement.map(|id| id.to_string()),
            "range": self.range.map(|(a, b)| [a, b]), "range_off": self.range_off.map(|(a, b)| [a, b]),
            "looping": self.looping, "mixer_path": self.mixer_path,
        });
        if let Some(dir) = file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(file, text.to_string());
    }
}

/// The track ids listed under `key`; one that cannot be read is left out.
fn ids(value: &Value, key: &str) -> BTreeSet<TrackId> {
    let list = value.get(key).and_then(Value::as_array);
    list.map(|list| list.iter().filter_map(|id| id.as_str()?.parse().ok()).collect()).unwrap_or_default()
}

/// The range under `key`: two times, the start before the end; anything else is none.
fn span(value: &Value, key: &str) -> Option<(f64, f64)> {
    let ends = value.get(key)?.as_array()?;
    let (a, b) = (ends.first()?.as_f64()?, ends.get(1)?.as_f64()?);
    (ends.len() == 2 && a >= 0.0 && a < b && b <= 1e7).then_some((a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_comes_back_and_a_bad_file_is_ignored() {
        let dir = std::env::temp_dir().join(format!("moody-viewfile-{}", std::process::id()));
        let file = dir.join(".moody").join("view.json");
        let scales = BTreeMap::from([(TrackId::new(), 1.5)]);
        let (lower, lower_h) = ("mixer".to_string(), 420.0);
        let view = ViewState {
            pps: 120.0,
            scroll_t: 3.5,
            scroll_y: 10.0,
            track_h: 90.0,
            tempo_h: 120.0,
            scales,
            lower,
            lower_h,
            cursor: 2.0,
            hidden: [TrackId::new(), TrackId::new()].into(),
            folded: [TrackId::new()].into(),
            set: Some(SetId::new()),
            arrangement: Some(moody_model::ArrangementId::new()),
            range: Some((1.0, 5.0)),
            range_off: Some((2.0, 3.0)),
            looping: true,
            mixer_path: true,
        };
        view.write(&file);
        assert_eq!(ViewState::read(&file), Some(view.clone()));

        // A file from before tracks had heights of their own has none; bad entries go.
        let id = TrackId::new();
        let old = r#"{"pps":120,"scroll_t":0,"scroll_y":0,"track_h":72,"cursor":0}"#;
        fs::write(&file, old).unwrap();
        assert_eq!(ViewState::read(&file).map(|v| (v.scales, v.tempo_h)), Some((BTreeMap::new(), crate::lanes::TEMPO_H as f64)));
        assert_eq!(ViewState::read(&file).map(|v| (v.lower, v.lower_h)), Some((String::new(), crate::mixer::LOWER_H as f64)));
        let shown = ViewState::read(&file).map(|v| (v.hidden.is_empty(), v.folded.is_empty(), v.set));
        assert_eq!(shown, Some((true, true, None)), "a file from before hiding shows everything");
        let mixed = format!(
            r#"{{"pps":120,"scroll_t":0,"scroll_y":0,"track_h":72,"cursor":0,"track_scales":{{"{id}":2.0,"x":1.5,"{}":-3}}}}"#,
            TrackId::new()
        );
        fs::write(&file, mixed).unwrap();
        assert_eq!(ViewState::read(&file).map(|v| v.scales), Some(BTreeMap::from([(id, 2.0)])));

        for bad in ["", "not json", "{}", r#"{"pps":-1,"scroll_t":0,"scroll_y":0,"track_h":72,"cursor":0}"#] {
            fs::write(&file, bad).unwrap();
            assert_eq!(ViewState::read(&file), None, "{bad:?}");
        }
        assert_eq!(ViewState::read(&dir.join("missing.json")), None);
        let _ = fs::remove_dir_all(dir);
    }
}
