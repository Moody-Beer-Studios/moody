//! Edit groups (D-7): tracks whose items are edited as one, sample-locked, so that the mics
//! of one performance (a drum kit's) never drift apart. The group is only a set of tracks
//! kept with the composition; what "edited as one" means is moody-core's (`groups.rs`).

use crate::{Error, GroupId, TrackId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EditGroup {
    pub id: GroupId,
    pub name: String,
    /// Its tracks, by id so that a rename or a move keeps them, in no particular order. A
    /// track that has been deleted is passed over where the group is used.
    pub tracks: Vec<TrackId>,
}

impl EditGroup {
    pub fn new(name: impl Into<String>, tracks: Vec<TrackId>) -> Self {
        Self { id: GroupId::new(), name: name.into(), tracks }
    }
}

/// Says why the groups cannot be kept: a name that is empty or used twice, an id used
/// twice, a track in two groups.
pub(crate) fn check(groups: &[EditGroup]) -> Result<(), Error> {
    for (n, group) in groups.iter().enumerate() {
        if group.name.trim().is_empty() {
            return Err(Error::Invalid("an edit group needs a name".into()));
        }
        let earlier = &groups[..n];
        if earlier.iter().any(|g| g.name.eq_ignore_ascii_case(&group.name)) {
            return Err(Error::Invalid(format!("there is already an edit group named \"{}\"", group.name)));
        }
        if earlier.iter().any(|g| g.id == group.id) {
            return Err(Error::Invalid(format!("edit group {} is there twice", group.id)));
        }
        for (m, track) in group.tracks.iter().enumerate() {
            if group.tracks[..m].contains(track) || earlier.iter().any(|g| g.tracks.contains(track)) {
                return Err(Error::Invalid(format!("track {track} is in an edit group twice")));
            }
        }
    }
    Ok(())
}
