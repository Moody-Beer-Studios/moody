//! Putting finished recordings into the document.

use crate::Error;
use crate::session::Session;
use moody_model::{Item, ItemId, MIN_ITEM_LEN, Op, Source, TrackId};

/// A file that was recorded for a track.
#[derive(Clone, Debug, PartialEq)]
pub struct Recorded {
    pub track: TrackId,
    /// The file, not yet among the project's sources.
    pub source: Source,
    /// Where on the timeline the first frame of the file belongs.
    pub file_start: f64,
    /// Where the transport was when recording was asked for.
    pub from: f64,
}

/// Adds the takes of one recording as sources and items, as one undo step, and selects
/// the new items. An item starts where recording was asked for; what the file holds from
/// before that moment stays behind its left edge and can be trimmed out (R-4).
pub fn add_recordings(session: &mut Session, takes: Vec<Recorded>) -> Result<Vec<ItemId>, Error> {
    session.edit("Record", |t| {
        let mut added = Vec::new();
        for take in takes {
            let Some(lane) = t.project().track(take.track).and_then(|track| track.lanes.first()).map(|lane| lane.id) else {
                continue;
            };
            let start = take.from.max(take.file_start).max(0.0);
            let offset = start - take.file_start;
            let len = take.source.secs() - offset;
            if len < MIN_ITEM_LEN {
                continue;
            }
            let item = Item::new(take.source.id, start, len, offset);
            added.push(item.id);
            t.apply(Op::AddSource(take.source))?;
            t.apply(Op::InsertItem { lane, item })?;
        }
        if added.is_empty() {
            return Err(Error::Refused("nothing was recorded".into()));
        }
        t.view.selection.items = added.iter().copied().collect();
        Ok(added)
    })
}
