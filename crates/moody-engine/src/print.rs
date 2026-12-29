//! Printed tracks (`#sharing`, issue #417): a track's sound as audio that travels with the
//! song, for a computer that lacks its plug-ins. A print is what a freeze of the track would
//! play (`freeze::job_of`), before its fader, pan and sends, so it is mixed as the track is.
//! Unlike a freeze it leaves the track as it can be edited, and it plays only where it is
//! wanted: by itself when a plug-in the track hears cannot run. The engine and renders are
//! then given the track as frozen to it (`laid`), so nothing is heard twice.

use crate::freeze;
use crate::media::{Audio, Media};
use moody_model::{FxKind, FxSlot, Plays, Project, Track, TrackId};
use std::path::Path;

/// What a print depends on: what a frozen file does (`freeze::key`), and its plug-ins'
/// settings, which can change while it is there.
pub fn key(project: &Project, track: &Track) -> String {
    let mut text = freeze::key(project, track);
    let inside = freeze::within(track);
    for slot in std::iter::once(track).chain(inside.iter().map(|(t, _)| *t)).flat_map(|t| &t.props.fx) {
        if let FxKind::Plugin { state: Some(state), .. } = &slot.kind {
            text.push_str(state);
        }
    }
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

/// Whether the print of `track` was made before its last change.
pub fn is_old(project: &Project, track: &Track) -> bool {
    track.props.print.as_ref().is_some_and(|p| p.audio.key != key(project, track))
}

/// The plug-ins of `track`'s own chain that are heard, those on pedal boards as slots of
/// their own.
pub fn plugins(track: &Track) -> Vec<FxSlot> {
    let heard = track.props.fx.iter().filter(|slot| !track.props.fx_out(slot));
    let slots = heard.flat_map(|slot| match &slot.board {
        Some(board) => board.nodes.iter().map(|n| slot.node_slot(n)).collect(),
        None => vec![slot.clone()],
    });
    slots.filter(|slot| matches!(slot.kind, FxKind::Plugin { .. })).collect()
}

/// The tracks of `project` that play their print: those told to, and those left to
/// themselves that hear a plug-in that `cannot` run. A folder also for a track inside it
/// that has no print of its own. None that is frozen, or inside a track already named.
pub fn playing(project: &Project, cannot: &dyn Fn(&FxSlot) -> bool) -> Vec<TrackId> {
    let lacks = |t: &Track| plugins(t).iter().any(cannot);
    fn walk(tracks: &[Track], lacks: &dyn Fn(&Track) -> bool, out: &mut Vec<TrackId>) {
        for t in tracks.iter().filter(|t| t.props.freeze.is_none()) {
            let plays = t.props.print.as_ref().is_some_and(|p| match p.plays {
                Plays::Print => true,
                Plays::Live => false,
                Plays::Auto => lacks(t) || freeze::within(t).iter().any(|(t, _)| t.props.print.is_none() && lacks(t)),
            });
            match plays {
                true => out.push(t.id),
                false => walk(&t.children, lacks, out),
            }
        }
    }
    let mut out = Vec::new();
    // Most songs have none, and this is asked often.
    if project.all_tracks().iter().any(|t| t.props.print.is_some()) {
        walk(&project.tracks, &lacks, &mut out);
    }
    out
}

/// `project` as it is played when `playing` play their prints: frozen to them.
pub fn laid(mut project: Project, playing: &[TrackId]) -> Project {
    fn walk(tracks: &mut [Track], playing: &[TrackId]) {
        for t in tracks {
            if let Some(print) = t.props.print.as_ref().filter(|_| playing.contains(&t.id)) {
                t.props.freeze = Some(print.audio.clone());
            }
            walk(&mut t.children, playing);
        }
    }
    walk(&mut project.tracks, playing);
    project
}

/// Reads the files of the prints of `playing` in folder `dir` (`Store::prints_dir`) into `media`.
/// Those with one that cannot be read leave the list and are returned with why.
pub fn load(project: &Project, playing: &mut Vec<TrackId>, dir: &Path, media: &mut Media) -> Vec<(TrackId, String)> {
    let mut lost = Vec::new();
    playing.retain(|track| {
        let Some(print) = project.track(*track).and_then(|t| t.props.print.as_ref()) else { return false };
        for id in print.audio.files().filter(|id| media.get(*id).is_none()).collect::<Vec<_>>() {
            match Audio::load_wav(&freeze::path(dir, id)) {
                Ok(mut audio) => {
                    freeze::trim(&mut audio);
                    media.insert(id, audio);
                }
                Err(e) => {
                    lost.push((*track, e.to_string()));
                    return false;
                }
            }
        }
        true
    });
    lost
}
