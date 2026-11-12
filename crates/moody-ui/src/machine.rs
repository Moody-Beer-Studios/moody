//! What Moody remembers about this machine rather than what the user chose (that is
//! `settings.toml`, see `settings.rs`): the measured round-trip latency of each pair of
//! devices (B-7).

use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub(crate) struct Machine {
    path: PathBuf,
    /// Seconds, by device pair (see `pair`).
    round_trips: Map<String, Value>,
}

/// The name a pair of devices is remembered under. The rates are part of it: a device's
/// latency in seconds is not the same at every rate.
pub(crate) fn pair(output: &str, out_rate: u32, input: &str, in_rate: u32) -> String {
    format!("{output} @ {out_rate} -> {input} @ {in_rate}")
}

impl Machine {
    /// Reads the file at `path`. A missing or unreadable one gives an empty record.
    pub fn load(path: &Path) -> Self {
        let read = std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let round_trips = read.and_then(|v| v.get("round_trips")?.as_object().cloned()).unwrap_or_default();
        Self { path: path.to_path_buf(), round_trips }
    }

    pub fn round_trip(&self, pair: &str) -> Option<f64> {
        self.round_trips.get(pair)?.as_f64()
    }

    /// Remembers a measurement and writes the file.
    pub fn set_round_trip(&mut self, pair: &str, secs: f64) -> Result<(), String> {
        self.round_trips.insert(pair.to_string(), json!(secs));
        let fail = |e: std::io::Error| format!("{}: {e}", self.path.display());
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        let text = serde_json::to_string_pretty(&json!({ "round_trips": self.round_trips })).unwrap_or_default();
        std::fs::write(&self.path, text + "\n").map_err(fail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measurements_are_kept_per_device_pair_across_runs() {
        let path = std::env::temp_dir().join(format!("moody-machine-{}", std::process::id())).join("deep").join("settings.json");
        let helix = pair("Helix", 48_000, "Helix", 48_000);
        let mut machine = Machine::load(&path);
        assert_eq!(machine.round_trip(&helix), None);
        machine.set_round_trip(&helix, 0.004354).unwrap();
        let again = Machine::load(&path);
        assert_eq!(again.round_trip(&helix), Some(0.004354));
        assert_eq!(again.round_trip(&pair("Helix", 44_100, "Helix", 44_100)), None);
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }
}
