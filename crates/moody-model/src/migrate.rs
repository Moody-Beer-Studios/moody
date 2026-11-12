//! Bringing older documents up to the current format (S-6). Each step takes the JSON of
//! one format to the next, so a document of any older format goes through every step
//! after it. Steps work on plain JSON because the types of old formats no longer exist.

use crate::{BPM_RANGE, Error, FORMAT};
use serde_json::{Value, json};

/// Takes a document one format on, or says why it cannot.
type Step = fn(&mut Value) -> Result<(), String>;

/// The step from format `n` to `n + 1` is `STEPS[n - 1]`.
const STEPS: &[Step] = &[v1_to_v2, v2_to_v3];

/// Migrates `doc` to `FORMAT` in place. Returns the format it was in when that was older,
/// and refuses a format newer than this build knows.
pub fn migrate(doc: &mut Value) -> Result<Option<u32>, Error> {
    let format = doc.get("format").and_then(Value::as_u64).ok_or_else(|| Error::Format("it has no format version".into()))?;
    if format > FORMAT as u64 {
        return Err(Error::Format(format!(
            "it is in format {format}, made by a newer Moody; this one reads up to format {FORMAT}"
        )));
    }
    if format == 0 {
        return Err(Error::Format("format 0 does not exist".into()));
    }
    let from = format as u32;
    for (n, step) in STEPS.iter().enumerate().skip(from as usize - 1) {
        step(doc).map_err(|e| Error::Format(format!("moving it from format {} to {}: {e}", n + 1, n + 2)))?;
        doc["format"] = json!(n + 2);
    }
    Ok((from < FORMAT).then_some(from))
}

/// Format 2 replaced the one tempo and signature of a composition with a tempo map.
fn v1_to_v2(doc: &mut Value) -> Result<(), String> {
    let compositions = doc.get_mut("compositions").and_then(Value::as_array_mut);
    for composition in compositions.into_iter().flatten() {
        let old = composition.get("tempo").ok_or("a composition has no tempo")?;
        let number = |key: &str| old.get(key).and_then(Value::as_f64).ok_or_else(|| format!("the tempo has no {key}"));
        // Format 1 allowed any positive tempo.
        let bpm = number("bpm")?.clamp(*BPM_RANGE.start(), *BPM_RANGE.end());
        let (beats_per_bar, beat_unit) = (number("beats_per_bar")?, number("beat_unit")?);
        composition["tempo"] = json!({
            "points": [{ "beat": 0.0, "bpm": bpm, "ramp": false }],
            "signatures": [{ "bar": 0, "beats_per_bar": beats_per_bar as u32, "beat_unit": beat_unit as u32 }],
        });
    }
    Ok(())
}

/// Format 3 made what an item plays one of several kinds: its source and offset moved
/// into `content.audio`.
fn v2_to_v3(doc: &mut Value) -> Result<(), String> {
    fn tracks(list: &mut Value) -> Result<(), String> {
        for track in list.as_array_mut().into_iter().flatten() {
            for lane in track.get_mut("lanes").and_then(Value::as_array_mut).into_iter().flatten() {
                for item in lane.get_mut("items").and_then(Value::as_array_mut).into_iter().flatten() {
                    let fields = item.as_object_mut().ok_or("an item is not an object")?;
                    let source = fields.remove("source").ok_or("an item has no source")?;
                    let offset = fields.remove("offset").ok_or("an item has no offset")?;
                    fields.insert("content".into(), json!({ "audio": { "source": source, "offset": offset } }));
                }
            }
            if let Some(children) = track.get_mut("children") {
                tracks(children)?;
            }
        }
        Ok(())
    }
    let compositions = doc.get_mut("compositions").and_then(Value::as_array_mut);
    for composition in compositions.into_iter().flatten() {
        if let Some(list) = composition.get_mut("tracks") {
            tracks(list)?;
        }
    }
    Ok(())
}
