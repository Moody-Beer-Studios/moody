//! Putting items rendered in place (D-12) into the document: the rendered files of a
//! track are items on one new take lane, "Rendered", marked `rendered` so that they play
//! after the track's fx, and the comp plays each from its start to the end of its tail.
//! What they were rendered from goes to a take lane of its own and is kept, so that
//! choosing that take again (or undo) brings it back. The render itself runs in the
//! background (`moody_engine::inplace`); this is the one undo step at its end.

use crate::Error;
use crate::session::{Session, Txn};
use moody_model::comp::{assign, keep_heard, overlay};
use moody_model::{COMP_FADE, CompSeg, Fade, Item, ItemId, LaneId, Op, Source, TrackId};

/// Positions closer than this are the same place.
const NEAR: f64 = 1e-9;

/// One rendered file for a track: where it goes and what it is called.
#[derive(Clone, Debug, PartialEq)]
pub struct Rendered {
    pub track: TrackId,
    /// The file, not yet among the project's sources.
    pub source: Source,
    /// Where the item starts: where the file's first frame belongs.
    pub start: f64,
    /// How long the item is: the run and the tail that is heard of it.
    pub len: f64,
    pub name: String,
}

/// Adds rendered files as items, a track's on one new take lane, as one undo step named
/// `title`, and selects the new items.
pub fn add_rendered(session: &mut Session, title: &str, rendered: Vec<Rendered>) -> Result<Vec<ItemId>, Error> {
    session.edit(title, |t| {
        let mut tracks: Vec<TrackId> = Vec::new();
        for r in &rendered {
            if !tracks.contains(&r.track) && t.project().track(r.track).is_some() {
                tracks.push(r.track);
            }
        }
        let mut added = Vec::new();
        for track in tracks {
            let mut items = Vec::new();
            for r in rendered.iter().filter(|r| r.track == track) {
                let mut item = Item::new(r.source.id, r.start, r.len, 0.0);
                (item.rendered, item.name) = (true, Some(r.name.clone()));
                t.apply(Op::AddSource(r.source.clone()))?;
                items.push(item);
            }
            added.extend(items.iter().map(|i| i.id));
            take_over(t, track, items)?;
        }
        if added.is_empty() {
            return Err(Error::Refused("the tracks rendered are gone".into()));
        }
        t.view.selection.items = added.iter().copied().collect();
        t.view.selection.comps.clear();
        Ok(added)
    })
}

/// Puts `items` on a new take lane of `track` and has the comp play each over its span, as
/// a recording does (R-5): what is under them on the main lane becomes a take of its own,
/// heard where it was heard outside them. The boundaries the new lane has get no
/// crossfade: a rendered item begins as what it stands for began and ends in silence.
fn take_over(t: &mut Txn, track: TrackId, items: Vec<Item>) -> Result<LaneId, Error> {
    let found = t.project().track(track).ok_or_else(|| Error::Refused(format!("there is no track {track}")))?.clone();
    let main = &found.lanes[0];
    let spans: Vec<(f64, f64)> = items.iter().map(|i| (i.start, i.end())).collect();
    let over = |i: &Item| spans.iter().any(|&(start, end)| i.start < end && i.end() > start);
    let under: Vec<Item> = main.items.iter().filter(|i| over(i)).cloned().collect();
    if !under.is_empty() {
        let heard = keep_heard(&found, &under, LaneId::new());
        for old in &under {
            t.apply(Op::RemoveItem(old.id))?;
        }
        let lane = crate::takes::new_take(t, track, under)?;
        if main.mute {
            let name = t.project().lane(lane).map(|(_, l)| l.name.clone()).unwrap_or_default();
            t.apply(Op::SetLane { id: lane, name, mute: true })?;
        }
        let comp = heard.into_iter().fold(found.comp.clone(), |comp, seg| overlay(&comp, CompSeg { lane, ..seg }));
        t.apply(Op::SetComp { track, comp })?;
    }
    let id = crate::takes::new_take(t, track, items)?;
    let now = t.project().track(track).expect("the track was just found");
    let main = now.lanes[0].id;
    let name = (1..)
        .map(|n| if n == 1 { "Rendered".to_string() } else { format!("Rendered {n}") })
        .find(|name| now.lanes.iter().all(|l| &l.name != name))
        .expect("some name is free");
    let mut comp = spans.iter().fold(now.comp.clone(), |comp, &(start, end)| assign(&comp, main, id, start, end));
    let none = Fade { len: 0.0, ..COMP_FADE };
    let ends: Vec<f64> = comp.iter().filter(|s| s.lane == id).map(|s| s.end).collect();
    for seg in &mut comp {
        if seg.lane == id {
            (seg.fade, seg.end_fade) = (none, none);
        } else if ends.iter().any(|e| (seg.start - e).abs() < NEAR) {
            seg.fade = none;
        }
    }
    t.apply(Op::SetComp { track, comp })?;
    t.apply(Op::SetLane { id, name, mute: false })?;
    Ok(id)
}
