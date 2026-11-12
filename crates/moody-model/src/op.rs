//! Primitive edits. Every change to a project is one of these, and applying one returns
//! the edit that undoes it. Actions are built from them; they are also what the crash
//! journal will record, which is why they serialise.

use crate::{
    CompositionId, CompositionProps, Content, Error, Item, ItemId, LaneId, Project, Source, SourceId, Track, TrackId, TrackProps,
    TrackSlot,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    SetRecordRate(Option<u32>),
    AddSource(Source),
    /// Fails while an item still uses the source.
    RemoveSource(SourceId),
    SetComposition {
        id: CompositionId,
        props: CompositionProps,
    },
    /// Inserts a track with everything in it.
    InsertTrack {
        slot: TrackSlot,
        track: Track,
    },
    /// Removes a track with its items and children.
    RemoveTrack(TrackId),
    SetTrack {
        id: TrackId,
        props: TrackProps,
    },
    InsertItem {
        lane: LaneId,
        item: Item,
    },
    RemoveItem(ItemId),
    /// Replaces the item with the same id, in place.
    SetItem(Item),
}

impl Op {
    /// Applies the edit and returns its inverse. On error the project is unchanged.
    pub fn apply(self, project: &mut Project) -> Result<Op, Error> {
        match self {
            Op::SetRecordRate(rate) => {
                if rate == Some(0) {
                    return Err(Error::Invalid("the record rate cannot be 0".into()));
                }
                Ok(Op::SetRecordRate(std::mem::replace(&mut project.record_rate, rate)))
            }
            Op::AddSource(source) => {
                if project.source(source.id).is_some() {
                    return Err(Error::Invalid(format!("source {} already exists", source.id)));
                }
                if source.rate == 0 || source.channels == 0 {
                    return Err(Error::Invalid("a source needs a sample rate and at least one channel".into()));
                }
                let id = source.id;
                project.sources.push(source);
                Ok(Op::RemoveSource(id))
            }
            Op::RemoveSource(id) => {
                let index = project.sources.iter().position(|s| s.id == id).ok_or(Error::missing("source", id))?;
                if project.all_tracks().into_iter().flat_map(Track::items).any(|i| i.source() == Some(id)) {
                    return Err(Error::Invalid(format!("source {id} is still used by an item")));
                }
                // Sources are only ever appended, so undoing a removal from the middle would
                // reorder them. Only the last one can go; that is all undo needs.
                if index + 1 != project.sources.len() {
                    return Err(Error::Invalid("only the most recently added source can be removed".into()));
                }
                Ok(Op::AddSource(project.sources.remove(index)))
            }
            Op::SetComposition { id, mut props } => {
                crate::section::tidy(&mut props.sections)?;
                let old = std::mem::replace(&mut project.composition_mut(id)?.props, props);
                Ok(Op::SetComposition { id, props: old })
            }
            Op::InsertTrack { slot, track } => {
                if project.track(track.id).is_some() {
                    return Err(Error::Invalid(format!("track {} already exists", track.id)));
                }
                if track.lanes.is_empty() {
                    return Err(Error::Invalid("a track needs at least one lane".into()));
                }
                let id = track.id;
                let siblings = project.siblings_mut(slot.parent)?;
                if slot.index > siblings.len() {
                    return Err(Error::Invalid(format!("no position {} among {} tracks", slot.index, siblings.len())));
                }
                siblings.insert(slot.index, track);
                Ok(Op::RemoveTrack(id))
            }
            Op::RemoveTrack(id) => {
                let slot = project.slot_of(id).ok_or(Error::missing("track", id))?;
                let track = project.siblings_mut(slot.parent)?.remove(slot.index);
                Ok(Op::InsertTrack { slot, track })
            }
            Op::SetTrack { id, props } => {
                if !props.gain_db.is_finite() && props.gain_db != f64::NEG_INFINITY {
                    return Err(Error::Invalid("the track gain is not a number".into()));
                }
                if !(-1.0..=1.0).contains(&props.pan) {
                    return Err(Error::Invalid("pan must be between -1 and 1".into()));
                }
                let old = std::mem::replace(&mut project.track_mut(id)?.props, props);
                Ok(Op::SetTrack { id, props: old })
            }
            Op::InsertItem { lane, item } => {
                check_item(project, &item)?;
                if project.item(item.id).is_some() {
                    return Err(Error::Invalid(format!("item {} already exists", item.id)));
                }
                let id = item.id;
                let lane = project.lane_mut(lane)?;
                lane.items.push(item);
                sort(&mut lane.items);
                Ok(Op::RemoveItem(id))
            }
            Op::RemoveItem(id) => {
                let lane = project.item(id).ok_or(Error::missing("item", id))?.lane.id;
                let items = &mut project.lane_mut(lane)?.items;
                let index = items.iter().position(|i| i.id == id).expect("the item was just found in this lane");
                Ok(Op::InsertItem { lane, item: items.remove(index) })
            }
            Op::SetItem(item) => {
                check_item(project, &item)?;
                let lane = project.item(item.id).ok_or(Error::missing("item", item.id))?.lane.id;
                let items = &mut project.lane_mut(lane)?.items;
                let slot = items.iter_mut().find(|i| i.id == item.id).expect("the item was just found in this lane");
                let old = std::mem::replace(slot, item);
                sort(items);
                Ok(Op::SetItem(old))
            }
        }
    }
}

fn sort(items: &mut [Item]) {
    items.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
}

fn check_item(project: &Project, item: &Item) -> Result<(), Error> {
    let numbers = [item.start, item.len, item.offset().unwrap_or(0.0), item.fade_in.len, item.fade_out.len];
    if numbers.iter().any(|n| !n.is_finite() || *n < 0.0) || item.len <= 0.0 {
        return Err(Error::Invalid(format!("item {} has a time that is negative or not a number", item.id)));
    }
    if item.gain_db.is_nan() || item.gain_db == f64::INFINITY {
        return Err(Error::Invalid(format!("item {} has a gain that is not a number", item.id)));
    }
    if item.fade_in.len + item.fade_out.len > item.len + 1e-9 {
        return Err(Error::Invalid(format!("the fades of item {} are longer than the item", item.id)));
    }
    match &item.content {
        Content::Audio { source, .. } if project.source(*source).is_none() => return Err(Error::missing("source", source)),
        Content::Click(pattern) => {
            if let Some(why) = pattern.problem() {
                return Err(Error::Invalid(why));
            }
        }
        Content::Audio { .. } => {}
    }
    Ok(())
}
