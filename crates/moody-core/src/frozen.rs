//! What an edit may not do to a frozen track (T-7): change what its frozen file holds, its
//! items, lanes, comps, polarity and fx, or arm it, so that nothing is lost or goes stale
//! by accident. The lanes of its fx are in the file too (X-7). Every transaction is checked here once, as comps are fitted: an action that
//! would do it is refused as a whole, saying which track and how to go on. Its fader, pan,
//! mute, solo, sends, name and colour stay free, and so does removing it.

use crate::Error;
use moody_model::{AutoLane, AutoMode, AutoOwner, Automation, ItemId, LaneId, Op, Project, TrackId, TrackProps};
use std::collections::HashMap;

/// The frozen tracks of a project as a transaction began, and what is theirs.
pub(crate) struct Frozen {
    tracks: HashMap<TrackId, TrackProps>,
    lanes: HashMap<LaneId, TrackId>,
    items: HashMap<ItemId, TrackId>,
    automation: HashMap<TrackId, Automation>,
}

impl Frozen {
    /// None when no track is frozen, which is the usual case and costs nothing more.
    pub(crate) fn of(project: &Project) -> Option<Frozen> {
        let frozen: Vec<_> = project.all_tracks().into_iter().filter(|t| t.props.freeze.is_some()).collect();
        if frozen.is_empty() {
            return None;
        }
        let mut out = Frozen { tracks: HashMap::new(), lanes: HashMap::new(), items: HashMap::new(), automation: HashMap::new() };
        for track in frozen {
            out.tracks.insert(track.id, track.props.clone());
            out.automation.insert(track.id, track.automation.clone());
            for lane in &track.lanes {
                out.lanes.insert(lane.id, track.id);
                out.items.extend(lane.items.iter().map(|i| (i.id, track.id)));
            }
        }
        Some(out)
    }

    /// Refuses `ops` when one of them changes a frozen track where it may not.
    pub(crate) fn check(&self, ops: &[Op]) -> Result<(), Error> {
        let touched = ops.iter().find_map(|op| match op {
            Op::SetTrack { id, props } => {
                self.tracks.get(id).filter(|was| props.freeze.is_some() && changes(was, props)).map(|_| *id)
            }
            Op::InsertItem { lane, .. } | Op::RemoveLane(lane) | Op::SetLane { id: lane, .. } | Op::MoveLane { id: lane, .. } => {
                self.lanes.get(lane).copied()
            }
            Op::RemoveItem(item) => self.items.get(item).copied(),
            Op::SetItem(item) => self.items.get(&item.id).copied(),
            Op::InsertLane { track, .. } | Op::SetComp { track, .. } | Op::SetComps { track, .. } => {
                self.tracks.contains_key(track).then_some(*track)
            }
            // The lanes of its fx and its controller lanes are in the file; those of its
            // fader, pan, mute and sends play after it and stay free.
            Op::SetAutomation { owner: AutoOwner::Track(id), automation } => {
                self.automation.get(id).filter(|was| fx_lanes(was) != fx_lanes(automation)).map(|_| *id)
            }
            _ => None,
        });
        match touched {
            Some(id) => {
                let name = self.tracks.get(&id).map_or("", |p| p.name.as_str());
                Err(Error::Refused(format!("“{name}” is frozen: unfreeze it to change it")))
            }
            None => Ok(()),
        }
    }
}

/// What of a track's automation its frozen file holds: the lanes of its fx and of what its
/// instrument is sent (I-4), and its mode when it has any.
fn fx_lanes(automation: &Automation) -> (Option<AutoMode>, Vec<&AutoLane>) {
    let lanes: Vec<&AutoLane> = automation.lanes.iter().filter(|l| l.target.in_chain()).collect();
    ((!lanes.is_empty()).then_some(automation.mode), lanes)
}

/// Whether `now` changes what the file of a track frozen with `was` holds, or arms it.
fn changes(was: &TrackProps, now: &TrackProps) -> bool {
    // Sent to a port, its MIDI would be heard there and in the file.
    was.fx != now.fx
        || was.phase != now.phase
        || was.format != now.format
        || (now.armed && !was.armed)
        || (now.midi_out.is_some() && was.midi_out != now.midi_out)
}
