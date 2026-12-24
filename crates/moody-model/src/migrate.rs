//! Bringing older documents up to the current format (S-6). Each step takes the JSON of
//! one format to the next, so a document of any older format this build still reads goes
//! through every step after it. Steps work on plain JSON because the types of old formats
//! no longer exist.

use crate::{Error, FORMAT};
use serde_json::{Value, json};

/// Takes a document one format on, or says why it cannot.
type Step = fn(&mut Value) -> Result<(), String>;

/// The oldest format this build reads. Format 6 made takes lanes of ordinary items, with
/// no comp (format 5 kept a comp as ranges that name a lane; the formats before it kept
/// the timeline in a list of compositions). Nothing was released before it, so the formats
/// before it have no way in.
pub const OLDEST: u32 = 6;

/// The step from format `n` to `n + 1` is `STEPS[n - OLDEST]`.
const STEPS: &[Step] = &[choose_stretching, second_versions];

/// Format 8 came with the first second version of a built-in (the Piano's). Nothing in a document
/// changes: one without a version plays the first, as before. The number alone makes an older
/// Moody refuse a song that it would play with the wrong version.
fn second_versions(_: &mut Value) -> Result<(), String> {
    Ok(())
}

/// Format 7 lets Moody choose what an item is stretched as. An item that is stretched keeps the
/// one it was heard with, which is what a file that says nothing means; one that is not gets
/// the choice made for it once it is.
fn choose_stretching(doc: &mut Value) -> Result<(), String> {
    match doc {
        Value::Array(all) => all.iter_mut().try_for_each(choose_stretching),
        Value::Object(fields) => {
            if let Some(Value::Array(items)) = fields.get_mut("items") {
                for item in items.iter_mut().filter_map(Value::as_object_mut) {
                    let says = ["stretch_mode", "warp", "transpose", "pitch"].iter().any(|k| item.contains_key(*k));
                    if !says && item.get("content").is_some_and(|c| c.get("audio").is_some()) {
                        item.insert("stretch_mode".into(), json!("auto"));
                    }
                }
            }
            fields.values_mut().try_for_each(choose_stretching)
        }
        _ => Ok(()),
    }
}

/// Migrates `doc` to `FORMAT` in place. Returns the format it was in when that was older,
/// and refuses a format newer than this build knows or older than it reads.
pub fn migrate(doc: &mut Value) -> Result<Option<u32>, Error> {
    let format = doc.get("format").and_then(Value::as_u64).ok_or_else(|| Error::Format("it has no format version".into()))?;
    if format > FORMAT as u64 {
        return Err(Error::Format(format!(
            "it is in format {format}, made by a newer Moody; this one reads up to format {FORMAT}"
        )));
    }
    if format < OLDEST as u64 {
        return Err(Error::Format(format!(
            "it is in format {format}, from before takes were lanes without a comp; this Moody reads format {OLDEST} and later"
        )));
    }
    let from = format as u32;
    for (n, step) in STEPS.iter().enumerate().skip((from - OLDEST) as usize) {
        let (was, next) = (OLDEST as usize + n, OLDEST as usize + n + 1);
        step(doc).map_err(|e| Error::Format(format!("moving it from format {was} to {next}: {e}")))?;
        doc["format"] = json!(next);
    }
    Ok((from < FORMAT).then_some(from))
}
