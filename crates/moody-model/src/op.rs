//! Primitive edits. Every change to a project is one of these, and applying one returns
//! the edit that undoes it. Actions are built from them; they are also what the crash
//! journal will record, which is why they serialise.

use crate::{
    CompSeg, CompositionId, CompositionProps, Content, Error, Item, ItemId, Lane, LaneId, Project, Source, SourceId, StackShape,
    Track, TrackId, TrackProps, TrackSlot,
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
    /// Inserts a take lane with its items; `index` is counted with the main lane as 0.
    InsertLane {
        track: TrackId,
        index: usize,
        lane: Lane,
    },
    /// Removes a take lane with its items. Fails for the main lane and while the comp
    /// still plays the lane.
    RemoveLane(LaneId),
    SetLane {
        id: LaneId,
        name: String,
        mute: bool,
    },
    /// Moves a take lane among the take lanes of its track.
    MoveLane {
        id: LaneId,
        index: usize,
    },
    /// Replaces a track's comp.
    SetComp {
        track: TrackId,
        comp: Vec<CompSeg>,
    },
    /// Replaces the level and fades a track keeps for its stacks.
    SetStackShapes {
        track: TrackId,
        shapes: Vec<StackShape>,
    },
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
                check_comps(&track)?;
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
            Op::InsertLane { track, index, mut lane } => {
                if project.lane(lane.id).is_some() {
                    return Err(Error::Invalid(format!("lane {} already exists", lane.id)));
                }
                for (n, item) in lane.items.iter().enumerate() {
                    check_item(project, item)?;
                    if project.item(item.id).is_some() || lane.items[..n].iter().any(|i| i.id == item.id) {
                        return Err(Error::Invalid(format!("item {} already exists", item.id)));
                    }
                }
                let lanes = &mut project.track_mut(track)?.lanes;
                if index == 0 || index > lanes.len() {
                    return Err(Error::Invalid(format!("a take lane goes at a position from 1 to {}", lanes.len())));
                }
                let id = lane.id;
                sort(&mut lane.items);
                lanes.insert(index, lane);
                Ok(Op::RemoveLane(id))
            }
            Op::RemoveLane(id) => {
                let track = project.lane(id).ok_or(Error::missing("lane", id))?.0;
                let (track, index) = (track.id, track.lanes.iter().position(|l| l.id == id).expect("the lane was just found"));
                let found = project.track_mut(track)?;
                if index == 0 {
                    return Err(Error::Invalid("the main lane of a track cannot be removed".into()));
                }
                if found.comp.iter().any(|seg| seg.lane == id) {
                    return Err(Error::Invalid(format!("lane {id} is still in the comp")));
                }
                Ok(Op::InsertLane { track, index, lane: found.lanes.remove(index) })
            }
            Op::SetLane { id, name, mute } => {
                let lane = project.lane_mut(id)?;
                let old = Op::SetLane { id, name: std::mem::replace(&mut lane.name, name), mute: lane.mute };
                lane.mute = mute;
                Ok(old)
            }
            Op::MoveLane { id, index } => {
                let track = project.lane(id).ok_or(Error::missing("lane", id))?.0.id;
                let lanes = &mut project.track_mut(track)?.lanes;
                let from = lanes.iter().position(|l| l.id == id).expect("the lane was just found");
                if from == 0 || index == 0 || index >= lanes.len() {
                    return Err(Error::Invalid("only take lanes move, and only among the take lanes".into()));
                }
                let lane = lanes.remove(from);
                lanes.insert(index, lane);
                Ok(Op::MoveLane { id, index: from })
            }
            Op::SetComp { track, comp } => {
                let found = project.track_mut(track)?;
                crate::comp::check(found, &comp)?;
                Ok(Op::SetComp { track, comp: std::mem::replace(&mut found.comp, comp) })
            }
            Op::SetStackShapes { track, shapes } => {
                check_shapes(&shapes)?;
                let found = project.track_mut(track)?;
                Ok(Op::SetStackShapes { track, shapes: std::mem::replace(&mut found.stack_shapes, shapes) })
            }
        }
    }
}

/// The comps of a track and of its children name their own take lanes.
fn check_comps(track: &Track) -> Result<(), Error> {
    crate::comp::check(track, &track.comp)?;
    check_shapes(&track.stack_shapes)?;
    track.children.iter().try_for_each(check_comps)
}

/// Stack shapes run from a time to a later one, in order without overlapping, with fades
/// that fit and a level that is a number.
fn check_shapes(shapes: &[StackShape]) -> Result<(), Error> {
    for (n, shape) in shapes.iter().enumerate() {
        if !(shape.start.is_finite() && shape.end.is_finite() && shape.start >= 0.0 && shape.end > shape.start) {
            return Err(Error::Invalid("a stack runs from a time to a later one".into()));
        }
        let fades = [shape.fade_in.len, shape.fade_out.len];
        if fades.iter().any(|f| !f.is_finite() || *f < 0.0) || fades[0] + fades[1] > shape.end - shape.start + 1e-9 {
            return Err(Error::Invalid("the fades of a stack are negative or longer than the stack".into()));
        }
        if shape.gain_db.is_nan() || shape.gain_db == f64::INFINITY {
            return Err(Error::Invalid("the level of a stack is not a number".into()));
        }
        if shapes.get(n + 1).is_some_and(|next| next.start < shape.end - 1e-9) {
            return Err(Error::Invalid("stacks must be in order and not overlap".into()));
        }
    }
    Ok(())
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
