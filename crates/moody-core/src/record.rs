//! Putting finished recordings into the document.

use crate::Error;
use crate::session::Session;
use moody_model::{Item, ItemId, MIN_ITEM_LEN, Op, Source, TempoMap, TrackId};

/// A file that was recorded for a track.
#[derive(Clone, Debug, PartialEq)]
pub struct Recorded {
    pub track: TrackId,
    /// The file, not yet among the project's sources.
    pub source: Source,
    /// Where on the timeline the first frame of the file belongs.
    pub file_start: f64,
    /// The punch-in point: where the item begins.
    pub from: f64,
    /// Where the item ends: the punch-out point, or where the transport was stopped.
    /// Whatever the file holds past it stays behind the right edge.
    pub until: f64,
}

/// Where a recording starts the transport and where it punches in and out (R-2, R-3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Punch {
    /// Where the transport starts, and so where capture begins.
    pub start: f64,
    /// Where the take begins.
    pub from: f64,
    /// Where the take ends by itself; `None` records until stopped.
    pub to: Option<f64>,
}

/// What a recording is doing at a transport position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Before the punch-in point: capturing, but the take has not begun.
    PreRoll,
    Recording,
    /// At or past the punch-out point.
    PunchedOut,
}

impl Punch {
    /// The plan for `R` pressed at `cursor`. With a `range` the take is the range;
    /// otherwise it begins at the cursor. Starting from a stopped transport it runs in
    /// `pre_roll_bars` bars early (by the tempo map, never before the song start); when
    /// the transport is `playing` already there is none, and recording drops in at once:
    /// at the cursor, or at the range start if that is still ahead. A range the cursor
    /// has passed is ignored then.
    pub fn plan(tempo: &TempoMap, cursor: f64, range: Option<(f64, f64)>, pre_roll_bars: f64, playing: bool) -> Self {
        let cursor = cursor.max(0.0);
        if playing {
            return match range.filter(|(_, end)| cursor < *end) {
                Some((start, end)) => Self { start: cursor, from: start.max(cursor), to: Some(end) },
                None => Self { start: cursor, from: cursor, to: None },
            };
        }
        let (from, to) = match range {
            Some((start, end)) => (start.max(0.0), Some(end)),
            None => (cursor, None),
        };
        let beat = tempo.beat_at(from);
        let bar_beats = tempo.signature_at_bar(tempo.bar_at(beat).0).bar_beats();
        let start = tempo.secs_at((beat - pre_roll_bars.max(0.0) * bar_beats).max(0.0)).clamp(0.0, from);
        Self { start, from, to }
    }

    pub fn phase(&self, pos: f64) -> Phase {
        if pos < self.from {
            Phase::PreRoll
        } else if self.to.is_some_and(|to| pos >= to) {
            Phase::PunchedOut
        } else {
            Phase::Recording
        }
    }

    /// Where the take ends when the transport is stopped at `pos`.
    pub fn end_at(&self, pos: f64) -> f64 {
        self.to.map_or(pos, |to| pos.min(to))
    }
}

/// Where an item for a take goes: `start` and `len` on the timeline, `offset` into the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub start: f64,
    pub len: f64,
    pub offset: f64,
}

/// Where a file whose first frame is at `file_start` and that holds `secs` of audio is
/// shown as an item between `from` and `until`. The audio outside stays in the file, behind
/// the edges. `None` when nothing of the file lies in between, as when the transport was
/// stopped before the punch-in point.
pub fn placement(file_start: f64, secs: f64, from: f64, until: f64) -> Option<Placement> {
    let start = from.max(file_start).max(0.0);
    let end = until.min(file_start + secs);
    (end - start >= MIN_ITEM_LEN).then_some(Placement { start, len: end - start, offset: start - file_start })
}

/// Adds the takes of one recording as sources and items, as one undo step, and selects
/// the new items. An item runs from the punch-in to the punch-out or stop; what the file
/// holds outside that stays behind its edges and can be dragged out (R-4). Recorded over
/// existing items, or on a track that has takes, it goes on a new take lane (R-5).
pub fn add_recordings(session: &mut Session, takes: Vec<Recorded>) -> Result<Vec<ItemId>, Error> {
    add(session, "Record", takes, false)
}

/// As `add_recordings`; with `group`, tracks recorded together that are in no edit group
/// become one, in the same undo step (D-7), as the setting `group_recorded` has it.
pub fn add_recordings_grouped(session: &mut Session, takes: Vec<Recorded>, group: bool) -> Result<Vec<ItemId>, Error> {
    add(session, "Record", takes, group)
}

/// Adds what a capture handed out (R-7) as `add_recordings` adds a recording, as one undo
/// step named "Capture": in the order given, so that where stretches overlap on a track
/// each later one is the next take and the comp plays the last one played.
pub fn add_captures(session: &mut Session, takes: Vec<Recorded>) -> Result<Vec<ItemId>, Error> {
    add(session, "Capture", takes, false)
}

/// As `add_captures`, grouping as `add_recordings_grouped` does.
pub fn add_captures_grouped(session: &mut Session, takes: Vec<Recorded>, group: bool) -> Result<Vec<ItemId>, Error> {
    add(session, "Capture", takes, group)
}

fn add(session: &mut Session, title: &str, takes: Vec<Recorded>, group: bool) -> Result<Vec<ItemId>, Error> {
    session.edit(title, |t| {
        let mut added = Vec::new();
        let mut tracks: Vec<TrackId> = Vec::new();
        for take in takes {
            let Some(track) = t.project().track(take.track) else { continue };
            let Some(Placement { start, len, offset }) = placement(take.file_start, take.source.secs(), take.from, take.until)
            else {
                continue;
            };
            let item = Item::new(take.source.id, start, len, offset);
            // Over what is there already, a recording becomes a take and the comp plays
            // it; what was there becomes a take too, heard as it was (R-5, `record_take`).
            let over = track.lanes[0].items.iter().any(|i| i.start < item.end() && i.end() > item.start);
            let (lane, as_take) = (track.lanes[0].id, over || track.has_takes());
            added.push(item.id);
            if !tracks.contains(&take.track) {
                tracks.push(take.track);
            }
            t.apply(Op::AddSource(take.source))?;
            if as_take {
                crate::takes::record_take(t, take.track, item)?;
            } else {
                t.apply(Op::InsertItem { lane, item })?;
            }
        }
        if added.is_empty() {
            return Err(Error::Refused("nothing was recorded".into()));
        }
        t.view.selection.items = added.iter().copied().collect();
        if group {
            crate::groups::group_recorded(t, tracks)?;
        }
        Ok(added)
    })
}
