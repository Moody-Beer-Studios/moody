//! Take lanes and the comp (SPEC C-1 to C-6). These actions change which lane plays when,
//! and the lanes themselves; none of them cuts, trims or moves an item, except
//! `comp.flatten`, which is asked for by name (C-5), `comp.trim`, which trims the takes
//! at the edge of a comp, `comp.move`, which moves its takes, and `take.move_item` and
//! `take.copy_item`, which move or copy one item among the lanes, those of other tracks too.

use crate::Error;
use crate::actions::{ActionDef, GLOBAL, TIMELINE, always, edit, has_tracks};
use crate::args::{Args, Param};
use crate::session::{Session, Txn};
use moody_model::comp::{assign, join, keep_heard, overlay, spans, tidy, within};
use moody_model::{
    Clip, Comp, CompId, CompSeg, Fade, FadeShape, Item, ItemId, Lane, LaneId, MIN_ITEM_LEN, Op, Played, TempoMap, Track, TrackId,
};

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
        Param::text("shape", "\"equal_power\", \"linear\" or \"logarithmic\"", Some("equal_power")),
    ];
    const LEVEL: &[Param] = &[Param::text("comp", "A comp's id", None), Param::num("db", "Level in decibels", None)];
    const COMP_FADE: &[Param] = &[
        Param::text("comp", "A comp's id", None),
        Param::num("seconds", "Fade length", None),
        Param::text(
            "shape",
            "\"logarithmic\", \"equal_power\", \"linear\", \"s_curve\" or one of Reaper's (\"reaper_linear\", \"reaper_fast_start\", \"reaper_slow_start\", \"reaper_s_curve\", \"reaper_steep\", \"reaper_equal_power\"); empty keeps the one it has, or takes logarithmic for a fade that had no length",
            Some(""),
        ),
        Param::num(
            "bend",
            "How the curve bends, -1 to 1: positive rises sooner, negative later; absent keeps the bend it has",
            Some(f64::NAN),
        ),
    ];
    const TRIM: &[Param] = &[
        Param::text("comp", "A comp's id", None),
        Param::text("edge", "\"start\" or \"end\"", None),
        Param::num("to", "Where that edge goes, seconds", None),
    ];
    const COMP_MOVE: &[Param] =
        &[Param::text("comp", "A comp's id", None), Param::num("seconds", "Distance in seconds; negative is earlier", None)];
    const MOVE_ITEM: &[Param] = &[
        Param::text("item", "An item's id, on a lane of a track with takes", None),
        Param::text(
            "lane",
            "The lane it goes to, of any track; a main lane makes it an ordinary item, \"new\" a new take lane at the bottom",
            None,
        ),
        Param::num("seconds", "Distance in seconds; negative is earlier", Some(0.0)),
        Param::text("track", "With \"new\": the track that gets the lane; empty is the item's own", Some("")),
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
            shape_comp(t, a, |comp| comp.gain_db = db)
        }),
        edit("comp.set_fade_in", "Set comp fade in", TIMELINE, COMP_FADE, always, |t, a| {
            let (len, kind, bend) = (a.num("seconds"), fade_shape(a.text("shape"))?, fade_bend(a));
            no_midi_fades(t, a)?;
            shape_comp(t, a, |comp| {
                let room = comp.len() - comp.fade_out.len;
                comp.fade_in = fade_of(comp.fade_in, len.clamp(0.0, room.max(0.0)), kind, bend);
            })
        }),
        edit("comp.set_fade_out", "Set comp fade out", TIMELINE, COMP_FADE, always, |t, a| {
            let (len, kind, bend) = (a.num("seconds"), fade_shape(a.text("shape"))?, fade_bend(a));
            no_midi_fades(t, a)?;
            shape_comp(t, a, |comp| {
                let room = comp.len() - comp.fade_in.len;
                comp.fade_out = fade_of(comp.fade_out, len.clamp(0.0, room.max(0.0)), kind, bend);
            })
        }),
        edit("comp.trim", "Trim comp", TIMELINE, TRIM, always, trim_comp),
        edit("comp.move", "Move comp", TIMELINE, COMP_MOVE, always, move_comp),
        edit("take.move_item", "Move take item", TIMELINE, MOVE_ITEM, always, move_item),
        edit("take.copy_item", "Copy take item", TIMELINE, MOVE_ITEM, always, copy_item),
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
pub(crate) fn fade_shape(name: &str) -> Result<Option<FadeShape>, Error> {
    match name {
        "" => Ok(None),
        other => FadeShape::from_name(other).map(Some).ok_or_else(|| {
            let names: Vec<String> = FadeShape::ALL.iter().map(|s| format!("\"{}\"", s.name())).collect();
            Error::Refused(format!("a fade is one of {}, not \"{other}\"", names.join(", ")))
        }),
    }
}

/// The `bend` argument of a fade action, clamped to -1 to 1; `None` when it is absent.
/// Absence is the default of NaN, which a given argument can never be (they are finite).
pub(crate) fn fade_bend(args: &Args) -> Option<f64> {
    let bend = args.num("bend");
    (!bend.is_nan()).then(|| bend.clamp(-1.0, 1.0))
}

/// `fade` made `len` long. It keeps its shape and bend unless `shape` names one or `bend`
/// gives one; a fade that had no length takes the default shape of item and comp fades
/// and no bend, which is how new ones come by it while crossfades stay equal-power and
/// what files stored is left alone.
pub(crate) fn fade_of(fade: Fade, len: f64, shape: Option<FadeShape>, bend: Option<f64>) -> Fade {
    let had = fade.len > 0.0;
    let (kept, bent) = if had { (fade.shape, fade.bend) } else { (FadeShape::ITEM, 0.0) };
    Fade { len, shape: shape.unwrap_or(kept), bend: bend.unwrap_or(bent) }
}

/// The comp named by the `comp` argument, with the track it is on.
pub(crate) fn comp_arg(t: &Txn, args: &Args) -> Result<(Track, Comp), Error> {
    let text = args.text("comp");
    let id: CompId = text.parse().map_err(|_| Error::Refused(format!("\"{text}\" is not a comp id")))?;
    let (track, comp) = t.project().comp(id).ok_or_else(|| Error::Refused(format!("there is no comp {id}")))?;
    Ok((track.clone(), comp.clone()))
}

/// Replaces the comp with `comp`'s id on `track` by `comp`, when that changes anything.
pub(crate) fn put_comp(t: &mut Txn, track: &Track, comp: Comp) -> Result<(), Error> {
    let comps: Vec<Comp> = track.comps.iter().map(|c| if c.id == comp.id { comp.clone() } else { c.clone() }).collect();
    if comps == track.comps {
        return Ok(());
    }
    t.apply(Op::SetComps { track: track.id, comps })
}

/// Whether every take of `comp` is MIDI: such a comp has a level, heard as velocity, and
/// no fades, as a MIDI item has none.
pub fn midi_comp(track: &Track, comp: &Comp) -> bool {
    let mut takes = track.take_items().filter(|i| comp.items.contains(&i.id)).peekable();
    takes.peek().is_some() && takes.all(Item::is_midi)
}

/// Refuses a fade on a comp of MIDI takes, in the words a MIDI item's fade is refused in.
fn no_midi_fades(t: &Txn, args: &Args) -> Result<(), Error> {
    let (track, comp) = comp_arg(t, args)?;
    match midi_comp(&track, &comp) {
        true => Err(Error::Refused(crate::midi::NO_COMP_FADES.into())),
        false => Ok(()),
    }
}

/// Changes the level or fades of the comp named by the `comp` argument: the top row of a
/// track with takes, worked on as one item.
fn shape_comp(t: &mut Txn, args: &Args, change: impl FnOnce(&mut Comp)) -> Result<(), Error> {
    let (track, mut comp) = comp_arg(t, args)?;
    change(&mut comp);
    comp.fit_fades();
    put_comp(t, &track, comp)
}

/// Trims the comp at one edge, as an item is trimmed: inwards, every take of it that
/// reaches past `to` is cut back to it, its audio staying where it is; outwards, the takes
/// whose edge was the comp's grow, each as far as its source reaches. No item is made
/// shorter than an item can be. The comp spans its takes, so it follows, as the comp
/// segments do for any trim (`Txn::fit_comps`).
fn trim_comp(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let (track, comp) = comp_arg(t, args)?;
    let start = match args.text("edge") {
        "start" => true,
        "end" => false,
        other => return Err(Error::Refused(format!("an edge is \"start\" or \"end\", not \"{other}\""))),
    };
    let to = args.num("to");
    if !to.is_finite() {
        return Err(Error::Refused("a trim goes to a time".into()));
    }
    let items: Vec<Item> = track.take_items().filter(|i| comp.items.contains(&i.id)).cloned().collect();
    let to = match start {
        true => items.iter().fold(to, |to, i| to.min(i.end() - MIN_ITEM_LEN)).max(0.0),
        false => items.iter().fold(to, |to, i| to.max(i.start + MIN_ITEM_LEN)),
    };
    const EDGE: f64 = 1e-6;
    for item in items {
        let edge = if start { item.start } else { item.end() };
        let (outer, reaches) = match start {
            true => (to < comp.start, item.start < to),
            false => (to > comp.end, item.end() > to),
        };
        let on_edge = (edge - if start { comp.start } else { comp.end }).abs() <= EDGE;
        if !(if outer { on_edge } else { reaches }) {
            continue;
        }
        let source = crate::actions::source_secs(t, &item);
        let trimmed = match start {
            true => item.trimmed(source, to, item.end()),
            false => item.trimmed(source, item.start, to),
        };
        if trimmed != item {
            t.apply(Op::SetItem(trimmed))?;
        }
    }
    Ok(())
}

/// Moves every take of a comp by `seconds`, no earlier than time zero, on the lanes they
/// are on. The comp spans them and its segments ride along (`comp::fit`).
fn move_comp(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let (track, comp) = comp_arg(t, args)?;
    let by = args.num("seconds").max(-comp.start);
    if !by.is_finite() {
        return Err(Error::Refused("a move is a number of seconds".into()));
    }
    if by == 0.0 {
        return Ok(());
    }
    for item in track.take_items().filter(|i| comp.items.contains(&i.id)) {
        t.apply(Op::SetItem(Item { start: item.start + by, ..item.clone() }))?;
    }
    Ok(())
}

/// The lane an item goes to by the `lane` argument, and the track that has it. `"new"` makes a
/// take lane at the bottom of the `track` argument's track, or of `own` when there is none.
fn target_lane(t: &mut Txn, args: &Args, own: &Track) -> Result<(TrackId, LaneId), Error> {
    let lane = args.text("lane");
    if lane == "new" {
        let track = match args.text("track") {
            "" => own.id,
            _ => track_arg(t, args)?.id,
        };
        return Ok((track, new_take(t, track, Vec::new())?));
    }
    let to: LaneId = lane.parse().map_err(|_| Error::Refused(format!("\"{lane}\" is not a lane id")))?;
    let (track, _) = t.project().lane(to).ok_or_else(|| Error::Refused(format!("there is no lane {to}")))?;
    Ok((track.id, to))
}

/// Moves one item of a track with takes to another lane, of its track or another, the main
/// lane included, and by `seconds` in time. The comp goes with it: in time, the parts of
/// segments over it ride along; to a take lane they go to that lane; to a main lane they
/// are dropped, as the main lane plays it there; and from a main lane, segments are made
/// for it where it was heard. On another track it is the same: the source loses the
/// segments over the item, the target gets them on the lane, and the item, now a take
/// there, joins the comp it lands on or founds one (`comp::settle`), as when any item moves
/// between tracks. A lane it leaves empty goes. `"new"` as the lane puts it on a take lane
/// of its own, added below the others.
fn move_item(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let text = args.text("item");
    let id: ItemId = text.parse().map_err(|_| Error::Refused(format!("\"{text}\" is not an item id")))?;
    let found = t.project().item(id).ok_or_else(|| Error::Refused(format!("there is no item {id}")))?;
    let (track, from, item) = (found.track.clone(), found.lane.id, found.item.clone());
    let by = args.num("seconds").max(-item.start);
    if !by.is_finite() {
        return Err(Error::Refused("a move is a number of seconds".into()));
    }
    // The empty row under the lanes: the item goes to a take lane made for it, in this step.
    let (target, to) = target_lane(t, args, &track)?;
    let moved = Item { start: item.start + by, ..item.clone() };
    if to == from {
        // The comp rides along by itself (`comp::fit`).
        return if by == 0.0 { Ok(()) } else { t.apply(Op::SetItem(moved)) };
    }
    let main = track.lanes[0].id;
    let (lo, hi) = (item.start, item.end());
    // What of the comp is over the item, and what is not.
    let mut kept = Vec::new();
    let mut over = Vec::new();
    for seg in &track.comp {
        let (a, b) = (seg.start.max(lo), seg.end.min(hi));
        if seg.lane != from || b - a <= 1e-9 {
            kept.push(*seg);
            continue;
        }
        if seg.start < a {
            kept.push(CompSeg { end: a, ..*seg });
        }
        if seg.end > b {
            kept.push(CompSeg { start: b, ..*seg });
        }
        over.push(CompSeg { start: a, end: b, ..*seg });
    }
    if from == main {
        over = keep_heard(&track, std::slice::from_ref(&item), to);
    }
    if target == track.id {
        let mut comp = kept;
        if to != main {
            for seg in over {
                comp = overlay(&comp, CompSeg { start: seg.start + by, end: seg.end + by, lane: to, ..seg });
            }
        }
        tidy(&mut comp);
        t.apply(Op::RemoveItem(id))?;
        t.apply(Op::InsertItem { lane: to, item: moved })?;
        return set_comp(t, &track, comp);
    }
    // To another track: its comp is laid over with what was heard of the item.
    let other = t.project().track(target).expect("the lane was found on this track").clone();
    let on_take_lane = other.lanes[0].id != to;
    set_comp(t, &track, kept)?;
    t.apply(Op::RemoveItem(id))?;
    t.apply(Op::InsertItem { lane: to, item: moved })?;
    if on_take_lane {
        t.view.takes_shown.insert(target);
        let comp = over.into_iter().fold(other.comp.clone(), |comp, seg| {
            overlay(&comp, CompSeg { start: seg.start + by, end: seg.end + by, lane: to, ..seg })
        });
        set_comp(t, &other, comp)?;
    }
    Ok(())
}

/// Copies one item to a lane, of its track or another, `seconds` later: the copy has an
/// id of its own and is selected alone. The comp does not change, so nothing is heard
/// differently until the copy is chosen with a swipe; a copy on a take lane joins the comp
/// it lands on or founds one, and one on a main lane is an ordinary item.
fn copy_item(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let text = args.text("item");
    let id: ItemId = text.parse().map_err(|_| Error::Refused(format!("\"{text}\" is not an item id")))?;
    let found = t.project().item(id).ok_or_else(|| Error::Refused(format!("there is no item {id}")))?;
    let (track, item) = (found.track.clone(), found.item.clone());
    let by = args.num("seconds").max(-item.start);
    if !by.is_finite() {
        return Err(Error::Refused("a move is a number of seconds".into()));
    }
    let (_, to) = target_lane(t, args, &track)?;
    let copy = Item { id: ItemId::new(), start: item.start + by, ..item };
    t.view.selection.items = [copy.id].into();
    t.view.selection.comps.clear();
    t.apply(Op::InsertItem { lane: to, item: copy })
}

/// Moves `comp` of the track `from` to the track `to`, `by` seconds later, with all its
/// takes. Its takes go on lanes of their own at the bottom of the target, one for each lane
/// of the source they were on, with the lane's name (a new one when taken) and mute; the
/// source keeps the lanes that other comps still have items on, and loses the others. The
/// comp keeps its id, level and fades, and the parts of the source's comp over it go with
/// it. It lands as a recording or a swipe does: where it is laid over what the target
/// plays, its ranges win, the main lane under it stays as it is, and a comp of the target
/// that it comes over becomes one with it (`comp::join`). Takes the target shows are shown.
pub(crate) fn move_comp_to(t: &mut Txn, from: TrackId, comp: &Comp, to: TrackId, by: f64) -> Result<(), Error> {
    let source = t.project().track(from).ok_or_else(|| Error::Refused(format!("there is no track {from}")))?.clone();
    if from == to {
        for item in source.take_items().filter(|i| comp.items.contains(&i.id)) {
            t.apply(Op::SetItem(Item { start: item.start + by, ..item.clone() }))?;
        }
        return Ok(());
    }
    let target = t.project().track(to).ok_or_else(|| Error::Refused(format!("there is no track {to}")))?.clone();
    let mut lanes: Vec<(LaneId, Lane)> = Vec::new();
    for lane in &source.lanes[1..] {
        let items: Vec<Item> =
            lane.items.iter().filter(|i| comp.items.contains(&i.id)).map(|i| Item { start: i.start + by, ..i.clone() }).collect();
        if items.is_empty() {
            continue;
        }
        let mut name = lane.name.clone();
        let mut n = target.lanes.len() + lanes.len() + 1;
        while target.lanes.iter().chain(lanes.iter().map(|(_, l)| l)).any(|l| l.name == name) {
            name = format!("Take {n}");
            n += 1;
        }
        let mut moved = Lane::new(name);
        (moved.mute, moved.items) = (lane.mute, items);
        lanes.push((lane.id, moved));
    }
    // The source's ranges over the comp, cut out of its comp and put on the new lanes.
    let (mut stays, mut goes) = (Vec::new(), Vec::new());
    for seg in &source.comp {
        let new = lanes.iter().find(|(old, _)| *old == seg.lane).map(|(_, l)| l.id);
        let (a, b) = (seg.start.max(comp.start), seg.end.min(comp.end));
        let Some(new) = new.filter(|_| b - a > 1e-9) else {
            stays.push(*seg);
            continue;
        };
        if seg.start < a {
            stays.push(CompSeg { end: a, ..*seg });
        }
        if seg.end > b {
            stays.push(CompSeg { start: b, ..*seg });
        }
        goes.push(CompSeg { start: a + by, end: b + by, lane: new, ..*seg });
    }
    set_comp(t, &source, stays)?;
    for item in source.take_items().filter(|i| comp.items.contains(&i.id)) {
        t.apply(Op::RemoveItem(item.id))?;
    }
    let rest: Vec<Comp> = source.comps.iter().filter(|c| c.id != comp.id).cloned().collect();
    t.apply(Op::SetComps { track: from, comps: rest })?;
    for (_, lane) in &lanes {
        let index = t.project().track(to).expect("the target was just found").lanes.len();
        t.apply(Op::InsertLane { track: to, index, lane: lane.clone() })?;
    }
    let laid = goes.into_iter().fold(target.comp.clone(), |laid, seg| overlay(&laid, seg));
    t.apply(Op::SetComp { track: to, comp: laid })?;
    let arrived = Comp { start: comp.start + by, end: comp.end + by, ..comp.clone() };
    t.apply(Op::SetComps { track: to, comps: join(&target.comps, arrived) })?;
    t.view.takes_shown.insert(to);
    Ok(())
}

/// The crossfade at the boundary at `at` (C-4).
fn set_fade(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let track = track_arg(t, args)?;
    let (at, len) = (args.num("at"), args.num("len"));
    let shape = fade_shape(args.text("shape"))?.unwrap_or_default();
    if !(0.0..=MAX_FADE).contains(&len) {
        return Err(Error::Refused(format!("a crossfade is from 0 to {MAX_FADE} seconds long")));
    }
    let fade = Fade { len, shape, ..Default::default() };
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
/// the main lane that play whole stay as they are, but for the level and fades of a comp
/// they played through, which are worked into them as into the pieces (`comp::bake`).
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
        // The comps' levels and fades are worked into what this leaves once the takes
        // are gone, as for any track that loses its takes (`Txn::fit_comps`).
        let pieces = Track { comps: Vec::new(), ..track.clone() }.pieces(None);
        // MIDI is written as it plays (`Track::played_midi`), not piece by piece.
        let tempo = crate::midi::tempo_of(t.project(), track.id);
        let played = track.played_midi(None, &tempo);
        t.apply(Op::SetComp { track: track.id, comp: Vec::new() })?;
        for lane in &track.lanes[1..] {
            t.apply(Op::RemoveLane(lane.id))?;
        }
        if main.mute {
            t.apply(Op::SetLane { id: main.id, name: main.name.clone(), mute: false })?;
        }
        let whole = |item: &Item| {
            let mut own = pieces.iter().filter(|p| p.item.id == item.id);
            let untouched = own.next().is_some_and(|p| p.item == *item) && own.next().is_none();
            untouched && (item.mute || !item.is_midi() || plays_as_alone(item, &played, &tempo))
        };
        let kept: Vec<ItemId> = main.items.iter().filter(|item| whole(item)).map(|item| item.id).collect();
        for item in main.items.iter().filter(|item| !kept.contains(&item.id)) {
            t.apply(Op::RemoveItem(item.id))?;
        }
        for piece in pieces.into_iter().filter(|p| !kept.contains(&p.item.id) && (p.item.mute || !p.item.is_midi())) {
            let item = Item { id: ItemId::new(), ..piece.item };
            t.apply(Op::InsertItem { lane: main.id, item })?;
        }
        for item in flat_midi(&track, &played, &kept, &tempo) {
            t.apply(Op::InsertItem { lane: main.id, item })?;
        }
        t.view.takes_shown.remove(&track.id);
        if t.view.audition == Some(main.id) {
            t.view.audition = None;
        }
    }
    Ok(())
}

/// Whether `item`, of the main lane, plays in the comp exactly as it would alone on a
/// track without takes: then flattening leaves it as it is.
fn plays_as_alone(item: &Item, played: &Played, tempo: &TempoMap) -> bool {
    let Some(midi) = item.midi() else { return true };
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9;
    let notes: Vec<_> = played.notes.iter().filter(|n| n.item == item.id).collect();
    let controls: Vec<_> = played.controls.iter().filter(|c| c.item == item.id).collect();
    let (own, own_controls) = (midi.heard(item.start, item.end(), tempo), midi.heard_controls(item.start, item.end(), tempo));
    let alone = |n: &(f64, f64, moody_model::Note)| moody_model::played::velocity(n.2.vel, item.gain_db);
    notes.len() == own.len()
        && controls.len() == own_controls.len()
        && notes.iter().all(|n| own.iter().any(|o| o.2 == n.note && near(o.0, n.on) && near(o.1, n.off) && alone(o) == n.vel))
        && controls.iter().zip(&own_controls).all(|(c, o)| !c.chased && c.control == o.1 && near(c.at, o.0))
}

/// The MIDI a comp plays as items for the main lane: one for each run of pieces that
/// follow straight on with the same gain in the same comp, holding what was heard: notes
/// cut and picked up as the boundaries had them, and the controller events the chase
/// sent. The notes keep the velocities they were written with: the gain stays on the
/// item, and the comp's level is worked in with the audio's (`comp::bake`).
fn flat_midi(track: &Track, played: &Played, kept: &[ItemId], tempo: &TempoMap) -> Vec<Item> {
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for (n, piece) in played.pieces.iter().enumerate().filter(|(_, p)| !kept.contains(&p.item)) {
        let joins = runs.last().and_then(|run| run.last()).map(|last| &played.pieces[*last]).is_some_and(|last| {
            (last.end - piece.start).abs() <= 1e-9 && last.gain_db == piece.gain_db && last.comp == piece.comp
        });
        match runs.last_mut().filter(|_| joins) {
            Some(run) => run.push(n),
            None => runs.push(vec![n]),
        }
    }
    let name_of = |id: ItemId| track.items().find(|i| i.id == id).and_then(|i| i.name.clone());
    let mut out = Vec::new();
    for run in runs {
        let (first, last) = (&played.pieces[run[0]], &played.pieces[run[run.len() - 1]]);
        let (start, end) = (first.start, last.end);
        if end - start < MIN_ITEM_LEN {
            continue;
        }
        let notes: Vec<_> = played.notes.iter().filter(|n| run.contains(&n.piece)).map(|n| (n.on, n.off, n.note)).collect();
        let controls: Vec<_> = played.controls.iter().filter(|c| run.contains(&c.piece)).map(|c| (c.at, c.control)).collect();
        let mut item = Item::new_midi(Clip::from_secs(&notes, &controls, start, tempo), start, end - start);
        item.gain_db = first.gain_db;
        // One take's name when the run is of one take; a comp of several has none.
        item.name = name_of(first.item).filter(|_| run.iter().all(|n| played.pieces[*n].item == first.item));
        out.push(item);
    }
    out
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

/// A new take lane at the bottom of `track`, named after its place among the takes,
/// holding `items`.
pub(crate) fn new_take(t: &mut Txn, track: TrackId, items: Vec<Item>) -> Result<LaneId, Error> {
    let found = t.project().track(track).ok_or_else(|| Error::Refused(format!("there is no track {track}")))?;
    let mut n = found.lanes.len() + 1;
    while found.lanes.iter().any(|l| l.name == format!("Take {n}")) {
        n += 1;
    }
    let mut lane = Lane::new(format!("Take {n}"));
    lane.items = items;
    let id = lane.id;
    t.apply(Op::InsertLane { track, index: found.lanes.len(), lane })?;
    Ok(id)
}

/// Puts a recording on a new take lane at the bottom of `track` and has the comp play it
/// from start to end (R-5). What it was recorded over on the main lane becomes a take of
/// its own first, played where it was heard, so that every take of the comp really is one
/// and the same is heard outside the recording.
pub(crate) fn record_take(t: &mut Txn, track: TrackId, item: Item) -> Result<LaneId, Error> {
    let (start, end) = (item.start, item.end());
    let found = t.project().track(track).ok_or_else(|| Error::Refused(format!("there is no track {track}")))?.clone();
    let main = &found.lanes[0];
    let under: Vec<Item> = main.items.iter().filter(|i| i.start < end && i.end() > start).cloned().collect();
    if !under.is_empty() {
        let heard = keep_heard(&found, &under, LaneId::new());
        for old in &under {
            t.apply(Op::RemoveItem(old.id))?;
        }
        let lane = new_take(t, track, under)?;
        if main.mute {
            let name = t.project().lane(lane).map(|(_, l)| l.name.clone()).unwrap_or_default();
            t.apply(Op::SetLane { id: lane, name, mute: true })?;
        }
        let comp = heard.into_iter().fold(found.comp.clone(), |comp, seg| overlay(&comp, CompSeg { lane, ..seg }));
        t.apply(Op::SetComp { track, comp })?;
    }
    let id = new_take(t, track, vec![item])?;
    let found = t.project().track(track).expect("the track was just found");
    let comp = assign(&found.comp, found.lanes[0].id, id, start, end);
    t.apply(Op::SetComp { track, comp })?;
    Ok(id)
}

/// Whether the session has a track with take lanes in the composition being edited.
fn any_takes(s: &Session) -> bool {
    s.project().composition(s.view().composition).is_some_and(|c| c.tracks_flat().iter().any(|(t, _)| t.has_takes()))
}
