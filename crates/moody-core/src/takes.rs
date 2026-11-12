//! Take lanes and the comp (SPEC C-1 to C-6). These actions change which lane plays when,
//! and the lanes themselves; none of them cuts, trims or moves an item, except
//! `comp.flatten`, which is asked for by name (C-5).

use crate::Error;
use crate::actions::{ActionDef, GLOBAL, TIMELINE, always, edit, has_tracks};
use crate::args::{Args, Param};
use crate::session::{Session, Txn};
use moody_model::comp::{assign, spans, tidy, within};
use moody_model::{CompSeg, Fade, FadeShape, Item, ItemId, Lane, LaneId, MIN_ITEM_LEN, Op, StackShape, Track, TrackId};

/// A boundary given as a time is found within this of where it is.
const TOUCH: f64 = 1e-6;

/// The longest a comp crossfade can be made, seconds.
const MAX_FADE: f64 = 10.0;

pub(crate) fn actions() -> Vec<ActionDef> {
    const LANE: &[Param] = &[Param::text("lane", "A lane's id", None)];
    const ASSIGN: &[Param] = &[
        Param::text("lane", "The take lane to play, or the main lane to give the range back to it", None),
        Param::num("start", "Where the range starts, seconds", None),
        Param::num("end", "Where the range ends, seconds; after the start", None),
    ];
    const BOUNDARY: &[Param] = &[
        Param::text("track", "A track's id", None),
        Param::num("at", "Where the boundary is, seconds", None),
        Param::num("to", "Where it goes, seconds", None),
    ];
    const FADE: &[Param] = &[
        Param::text("track", "A track's id", None),
        Param::num("at", "Where the boundary is, seconds", None),
        Param::num("len", "Crossfade length, seconds", None),
        Param::text("shape", "\"equal_power\" or \"linear\"", Some("equal_power")),
    ];
    const LEVEL: &[Param] = &[
        Param::text("track", "A track's id", None),
        Param::num("at", "A time inside the stack, seconds", None),
        Param::num("db", "Level in decibels", None),
    ];
    const STACK_FADE: &[Param] = &[
        Param::text("track", "A track's id", None),
        Param::num("at", "A time inside the stack, seconds", None),
        Param::num("seconds", "Fade length", None),
        Param::text("shape", "\"equal_power\" or \"linear\"; empty keeps the one it has", Some("")),
    ];
    const RENAME: &[Param] = &[Param::text("lane", "A lane's id", None), Param::text("name", "The new name", None)];
    const MOVE: &[Param] =
        &[Param::text("lane", "A take lane's id", None), Param::num("by", "Places to move; negative is up", None)];
    vec![
        edit("comp.assign", "Comp range to take", TIMELINE, ASSIGN, always, comp_assign),
        edit("comp.move_boundary", "Move comp boundary", TIMELINE, BOUNDARY, always, move_boundary),
        edit("comp.set_fade", "Set comp crossfade", TIMELINE, FADE, always, set_fade),
        edit("comp.flatten", "Flatten comp", TIMELINE, &[], has_tracks, flatten),
        edit("comp.set_gain", "Set comp level", TIMELINE, LEVEL, always, |t, a| {
            let db = a.num("db");
            if db.is_nan() || db == f64::INFINITY {
                return Err(Error::Refused("a level is a number of decibels".into()));
            }
            shape_stack(t, a, |shape| shape.gain_db = db)
        }),
        edit("comp.set_fade_in", "Set comp fade in", TIMELINE, STACK_FADE, always, |t, a| {
            let (len, kind) = (a.num("seconds"), fade_shape(a.text("shape"))?);
            shape_stack(t, a, |shape| {
                let room = shape.end - shape.start - shape.fade_out.len;
                shape.fade_in = Fade { len: len.clamp(0.0, room.max(0.0)), shape: kind.unwrap_or(shape.fade_in.shape) };
            })
        }),
        edit("comp.set_fade_out", "Set comp fade out", TIMELINE, STACK_FADE, always, |t, a| {
            let (len, kind) = (a.num("seconds"), fade_shape(a.text("shape"))?);
            shape_stack(t, a, |shape| {
                let room = shape.end - shape.start - shape.fade_in.len;
                shape.fade_out = Fade { len: len.clamp(0.0, room.max(0.0)), shape: kind.unwrap_or(shape.fade_out.shape) };
            })
        }),
        edit("take.rename", "Rename take", TIMELINE, RENAME, always, |t, a| {
            let name = a.text("name").trim().to_string();
            if name.is_empty() {
                return Err(Error::Refused("a take needs a name".into()));
            }
            let (_, lane) = lane_arg(t, a)?;
            set_lane(t, &lane, name, lane.mute)
        }),
        edit("take.move", "Move take", TIMELINE, MOVE, always, move_take),
        edit("take.toggle_mute", "Mute or unmute take", TIMELINE, LANE, always, |t, a| {
            let (_, lane) = lane_arg(t, a)?;
            set_lane(t, &lane, lane.name.clone(), !lane.mute)
        }),
        edit("take.remove", "Remove take", TIMELINE, LANE, always, remove_take),
        edit("take.audition", "Audition take", TIMELINE, LANE, always, |t, a| {
            let (_, lane) = lane_arg(t, a)?;
            t.view.audition = if t.view.audition == Some(lane.id) { None } else { Some(lane.id) };
            Ok(())
        }),
        edit("takes.toggle", "Show or hide take lanes", GLOBAL, &[], has_tracks, |t, _| {
            let tracks: Vec<TrackId> = t.view.selection.tracks.iter().copied().filter(|id| with_takes(t, *id)).collect();
            if tracks.is_empty() {
                return Err(Error::Refused("the selected tracks have no take lanes".into()));
            }
            show(t, &tracks);
            Ok(())
        }),
        edit("takes.toggle_all", "Show or hide all take lanes", GLOBAL, &[], any_takes, |t, _| {
            let tracks: Vec<TrackId> =
                t.composition().tracks_flat().iter().map(|(track, _)| track.id).filter(|id| with_takes(t, *id)).collect();
            show(t, &tracks);
            Ok(())
        }),
    ]
}

fn with_takes(t: &Txn, id: TrackId) -> bool {
    t.project().track(id).is_some_and(Track::has_takes)
}

/// Shows the take lanes of `tracks`, or hides them when they are all shown already.
fn show(t: &mut Txn, tracks: &[TrackId]) {
    let shown = &mut t.view.takes_shown;
    if tracks.iter().all(|id| shown.contains(id)) {
        shown.retain(|id| !tracks.contains(id));
    } else {
        shown.extend(tracks);
    }
}

/// The lane named by the `lane` argument, with the track it is on.
fn lane_arg(t: &Txn, args: &Args) -> Result<(Track, Lane), Error> {
    let text = args.text("lane");
    let id: LaneId = text.parse().map_err(|_| Error::Refused(format!("\"{text}\" is not a lane id")))?;
    let (track, lane) = t.project().lane(id).ok_or_else(|| Error::Refused(format!("there is no lane {id}")))?;
    Ok((track.clone(), lane.clone()))
}

fn track_arg(t: &Txn, args: &Args) -> Result<Track, Error> {
    let text = args.text("track");
    let id: TrackId = text.parse().map_err(|_| Error::Refused(format!("\"{text}\" is not a track id")))?;
    t.project().track(id).cloned().ok_or_else(|| Error::Refused(format!("there is no track {id}")))
}

fn set_lane(t: &mut Txn, lane: &Lane, name: String, mute: bool) -> Result<(), Error> {
    if name == lane.name && mute == lane.mute {
        return Ok(());
    }
    t.apply(Op::SetLane { id: lane.id, name, mute })
}

/// Gives the track `comp`, when that changes anything.
fn set_comp(t: &mut Txn, track: &Track, comp: Vec<CompSeg>) -> Result<(), Error> {
    if comp == track.comp {
        return Ok(());
    }
    t.apply(Op::SetComp { track: track.id, comp })
}

/// The swipe (C-2): from `start` to `end` the track plays `lane`, as far as it has audio:
/// one segment for each stretch of its items the range reaches, none over a gap. Over no
/// audio at all nothing happens. Giving the range back to the main lane is not clipped.
fn comp_assign(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let (track, lane) = lane_arg(t, args)?;
    let (start, end) = (args.num("start").max(0.0), args.num("end"));
    if end - start < MIN_ITEM_LEN {
        return Err(Error::Refused("a comp range runs from a time to a later one".into()));
    }
    let main = track.lanes[0].id;
    if lane.id == main {
        return set_comp(t, &track, assign(&track.comp, main, main, start, end));
    }
    let comp = within(&spans(&lane), start, end)
        .into_iter()
        .fold(track.comp.clone(), |comp, (from, to)| assign(&comp, main, lane.id, from, to));
    set_comp(t, &track, comp)
}

/// Moves the comp boundary at `at` to `to`, no further than the segments on either side
/// of it allow, and no further than the audio of the take that would grow (C-3). Only
/// numbers in the comp change.
fn move_boundary(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let track = track_arg(t, args)?;
    let (at, to) = (args.num("at"), args.num("to"));
    let mut comp = track.comp.clone();
    let starts = comp.iter().position(|seg| (seg.start - at).abs() < TOUCH);
    let ends = comp.iter().position(|seg| (seg.end - at).abs() < TOUCH);
    let lo = match (ends, starts) {
        (Some(n), _) => comp[n].start + MIN_ITEM_LEN,
        (None, Some(n)) => n.checked_sub(1).map_or(0.0, |before| comp[before].end),
        (None, None) => return Err(Error::Refused(format!("there is no comp boundary at {at:.3} s"))),
    };
    let hi = match (starts, ends) {
        (Some(n), _) => comp[n].end - MIN_ITEM_LEN,
        (None, Some(n)) => comp.get(n + 1).map_or(f64::INFINITY, |after| after.start),
        (None, None) => unreachable!("refused above"),
    };
    // The segment that grows can only reach as far as its take has audio.
    let reach = |n: usize| track.span_of(&comp[n]);
    let lo = starts.and_then(reach).map_or(lo, |(from, _)| lo.max(from));
    let hi = ends.and_then(reach).map_or(hi, |(_, to)| hi.min(to));
    let to = to.clamp(lo, hi.max(lo));
    if let Some(n) = ends {
        comp[n].end = to;
    }
    if let Some(n) = starts {
        comp[n].start = to;
    }
    tidy(&mut comp);
    set_comp(t, &track, comp)
}

/// A fade shape by name; `None` for an empty name.
fn fade_shape(name: &str) -> Result<Option<FadeShape>, Error> {
    match name {
        "" => Ok(None),
        "equal_power" => Ok(Some(FadeShape::EqualPower)),
        "linear" => Ok(Some(FadeShape::Linear)),
        other => Err(Error::Refused(format!("a fade is \"equal_power\" or \"linear\", not \"{other}\""))),
    }
}

/// Changes the level or fades of the stack at the `at` argument on the `track` argument:
/// the top row of a track with takes, worked on as one item.
fn shape_stack(t: &mut Txn, args: &Args, change: impl FnOnce(&mut StackShape)) -> Result<(), Error> {
    let track = track_arg(t, args)?;
    if !track.has_takes() {
        return Err(Error::Refused(format!("track {} has no takes; its items have levels and fades of their own", track.id)));
    }
    let at = args.num("at");
    let stack = track.stack_at(at).ok_or_else(|| Error::Refused(format!("track {} has nothing at {at:.3} s", track.id)))?;
    let mut shape = track.shape_of(&stack);
    change(&mut shape);
    shape.fit_fades();
    let mut shapes: Vec<StackShape> = track.stack_shapes.iter().copied().filter(|s| !s.on(&stack)).collect();
    if !shape.is_plain() {
        shapes.push(shape);
    }
    shapes.sort_by(|a, b| a.start.total_cmp(&b.start));
    if shapes == track.stack_shapes {
        return Ok(());
    }
    t.apply(Op::SetStackShapes { track: track.id, shapes })
}

/// The crossfade at the boundary at `at` (C-4).
fn set_fade(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let track = track_arg(t, args)?;
    let (at, len) = (args.num("at"), args.num("len"));
    let shape = match args.text("shape") {
        "equal_power" => FadeShape::EqualPower,
        "linear" => FadeShape::Linear,
        other => return Err(Error::Refused(format!("a crossfade is \"equal_power\" or \"linear\", not \"{other}\""))),
    };
    if !(0.0..=MAX_FADE).contains(&len) {
        return Err(Error::Refused(format!("a crossfade is from 0 to {MAX_FADE} seconds long")));
    }
    let fade = Fade { len, shape };
    let mut comp = track.comp.clone();
    if let Some(seg) = comp.iter_mut().find(|seg| (seg.start - at).abs() < TOUCH) {
        seg.fade = fade;
    } else if let Some(seg) = comp.iter_mut().find(|seg| (seg.end - at).abs() < TOUCH) {
        seg.end_fade = fade;
    } else {
        return Err(Error::Refused(format!("there is no comp boundary at {at:.3} s")));
    }
    set_comp(t, &track, comp)
}

/// Turns the comp of each selected track into ordinary items on its main lane: the
/// pieces that play, with fades where the crossfades were. The take lanes go. Items of
/// the main lane that play whole stay as they are.
fn flatten(t: &mut Txn, _: &Args) -> Result<(), Error> {
    let tracks: Vec<Track> = t
        .view
        .selection
        .tracks
        .iter()
        .filter_map(|id| t.project().track(*id))
        .filter(|track| track.has_takes())
        .cloned()
        .collect();
    if tracks.is_empty() {
        return Err(Error::Refused("the selected tracks have no take lanes".into()));
    }
    for track in tracks {
        let main = &track.lanes[0];
        // The stacks' levels and fades are worked into what this leaves once the takes
        // are gone, as for any track that loses its takes (`Txn::fit_comps`).
        let pieces = Track { stack_shapes: Vec::new(), ..track.clone() }.pieces(None);
        t.apply(Op::SetComp { track: track.id, comp: Vec::new() })?;
        for lane in &track.lanes[1..] {
            t.apply(Op::RemoveLane(lane.id))?;
        }
        if main.mute {
            t.apply(Op::SetLane { id: main.id, name: main.name.clone(), mute: false })?;
        }
        let whole = |item: &Item| {
            let mut own = pieces.iter().filter(|p| p.item.id == item.id);
            own.next().is_some_and(|p| p.item == *item) && own.next().is_none()
        };
        let kept: Vec<ItemId> = main.items.iter().filter(|item| whole(item)).map(|item| item.id).collect();
        for item in main.items.iter().filter(|item| !kept.contains(&item.id)) {
            t.apply(Op::RemoveItem(item.id))?;
        }
        for piece in pieces.into_iter().filter(|p| !kept.contains(&p.item.id)) {
            let item = Item { id: ItemId::new(), ..piece.item };
            t.apply(Op::InsertItem { lane: main.id, item })?;
        }
        t.view.takes_shown.remove(&track.id);
        if t.view.audition == Some(main.id) {
            t.view.audition = None;
        }
    }
    Ok(())
}

fn move_take(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let (track, lane) = lane_arg(t, args)?;
    let from = track.lanes.iter().position(|l| l.id == lane.id).expect("the lane is on its track");
    if from == 0 {
        return Err(Error::Refused("the main lane stays at the top".into()));
    }
    let to = (from as i64 + args.num("by").round() as i64).clamp(1, track.lanes.len() as i64 - 1) as usize;
    if to == from {
        return Ok(());
    }
    t.apply(Op::MoveLane { id: lane.id, index: to })
}

/// Removes a take lane, and with it its part of the comp: the main lane plays there again.
fn remove_take(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let (track, lane) = lane_arg(t, args)?;
    if track.lanes[0].id == lane.id {
        return Err(Error::Refused("the main lane of a track cannot be removed".into()));
    }
    let comp = track.comp.iter().copied().filter(|seg| seg.lane != lane.id).collect();
    set_comp(t, &track, comp)?;
    t.apply(Op::RemoveLane(lane.id))
}

/// Puts a recording on a new take lane at the bottom of `track`, named after its place
/// among the takes, and has the comp play it from start to end (R-5). Nothing else moves.
pub(crate) fn record_take(t: &mut Txn, track: TrackId, item: Item) -> Result<LaneId, Error> {
    let found = t.project().track(track).ok_or_else(|| Error::Refused(format!("there is no track {track}")))?.clone();
    let mut n = found.lanes.len() + 1;
    while found.lanes.iter().any(|l| l.name == format!("Take {n}")) {
        n += 1;
    }
    let (start, end) = (item.start, item.end());
    let mut lane = Lane::new(format!("Take {n}"));
    lane.items.push(item);
    let id = lane.id;
    t.apply(Op::InsertLane { track, index: found.lanes.len(), lane })?;
    let comp = assign(&found.comp, found.lanes[0].id, id, start, end);
    t.apply(Op::SetComp { track, comp })?;
    Ok(id)
}

/// Whether the session has a track with take lanes in the composition being edited.
fn any_takes(s: &Session) -> bool {
    s.project().composition(s.view().composition).is_some_and(|c| c.tracks_flat().iter().any(|(t, _)| t.has_takes()))
}
