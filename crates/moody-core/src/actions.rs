//! The action registry (A-1): every operation a user can perform, with an id, a title,
//! the contexts it applies in and typed arguments. Key bindings, the palette, macros and
//! scripts all go through these.

use crate::Error;
use crate::args::{Args, Param};
use crate::session::{Placed, Session, Txn};
use moody_model::{
    ClickPattern, ClickSound, Colour, Content, Input, Item, ItemId, MAX_SUBDIVISION, Op, Parent, Signature, TempoMap, TempoPoint,
    Timebase, Track, TrackId, TrackProps, TrackSlot,
};

/// Where an action makes sense. Key bindings are resolved per context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    Global,
    Timeline,
}

#[derive(Clone, Copy)]
pub enum Run {
    /// Changes the document or the view inside a transaction: one undo step.
    Edit(fn(&mut Txn, &Args) -> Result<(), Error>),
    /// Works on the session itself (undo, redo) and makes no undo step of its own.
    Direct(fn(&mut Session, &Args) -> Result<(), Error>),
}

#[derive(Clone, Copy)]
pub struct ActionDef {
    /// Stable, used in key maps and scripts: `"item.split_at_cursor"`.
    pub id: &'static str,
    /// Shown in the palette and as the undo step's name.
    pub title: &'static str,
    /// Other words someone might look for it under, separated by commas: "new track,
    /// create". The palette matches on these too.
    pub also: &'static str,
    pub contexts: &'static [Context],
    pub params: &'static [Param],
    pub enabled: fn(&Session) -> bool,
    pub run: Run,
}

const GLOBAL: &[Context] = &[Context::Global];
const TIMELINE: &[Context] = &[Context::Timeline];

const fn edit(
    id: &'static str,
    title: &'static str,
    contexts: &'static [Context],
    params: &'static [Param],
    enabled: fn(&Session) -> bool,
    run: fn(&mut Txn, &Args) -> Result<(), Error>,
) -> ActionDef {
    ActionDef { id, title, also: "", contexts, params, enabled, run: Run::Edit(run) }
}

pub fn standard() -> Vec<ActionDef> {
    const RANGE: &[Param] = &[
        Param::num("start", "Where the range starts, seconds", None),
        Param::num("end", "Where the range ends, seconds; after the start", None),
    ];
    const SECONDS: &[Param] = &[Param::num("seconds", "Distance in seconds; negative is earlier", None)];
    const DB: &[Param] = &[Param::num("db", "Level in decibels", None)];
    const NAME: &[Param] = &[Param::text("name", "The new name", None)];
    const BARS: &[Param] = &[
        Param::num("bars", "Bars to move; negative is earlier", None),
        Param::num("grace", "Moving back, how many seconds past a bar line still count as on it", Some(0.0)),
    ];
    const AT: &[Param] = &[Param::num("seconds", "Position on the timeline", None)];
    const FADE: &[Param] = &[Param::num("seconds", "Fade length", None)];
    const TRACK_NAME: &[Param] = &[Param::text("name", "Name; empty numbers the track", Some(""))];
    const MOVE: &[Param] = &[
        Param::num("seconds", "Distance in seconds; negative is earlier", Some(0.0)),
        Param::num("tracks", "Tracks down; negative is up", Some(0.0)),
    ];
    const COLOUR: &[Param] = &[Param::text("colour", "A colour as #rrggbb, or none for the automatic one", None)];
    const PLACES: &[Param] = &[Param::num("by", "Places to move; negative is up", None)];
    const TRIM: &[Param] = &[
        Param::num("start", "Seconds to move the start; negative extends", Some(0.0)),
        Param::num("end", "Seconds to move the end; positive extends", Some(0.0)),
    ];
    const INPUT: &[Param] = &[
        Param::num("first", "The first device input to record, counted from 1", None),
        Param::num("count", "How many inputs: 1 is mono, 2 is stereo", Some(1.0)),
    ];
    const CURSOR_BAR: &str = "Bar, counted from 1 as on the ruler; 0 is the bar of the cursor";
    const AT_BAR: &[Param] = &[Param::num("at_bar", CURSOR_BAR, Some(0.0))];
    const TEMPO: &[Param] = &[
        Param::num("bpm", "Quarter notes per minute", None),
        Param::num("at_bar", CURSOR_BAR, Some(0.0)),
        Param::flag("ramp", "Change evenly from here to the next tempo, rather than at once", Some(false)),
    ];
    const SIGNATURE: &[Param] = &[
        Param::num("beats_per_bar", "Beats in a bar: the upper number", None),
        Param::num("beat_unit", "The note that is one beat: the lower number", None),
        Param::num("at_bar", CURSOR_BAR, Some(0.0)),
    ];
    const TIMEBASE: &[Param] =
        &[Param::text("timebase", "\"musical\" keeps items at their beat, \"absolute\" at their time", None)];
    const CLICK_BARS: &[Param] = &[Param::num("bars", "Length in bars", Some(8.0))];
    const PATTERN: &[Param] = &[
        Param::num("subdivision", "Clicks per beat: 1 on the beat, 2 for eighths in 4/4", Some(1.0)),
        Param::text("sound", "\"beep\", \"block\" or \"rim\"", Some("beep")),
        Param::text("accents", "Levels from 0 to 1 of the clicks in a bar, by commas; empty for the default", Some("")),
    ];
    let mut actions = vec![
        ActionDef {
            id: "edit.undo",
            title: "Undo",
            also: "",
            contexts: GLOBAL,
            params: &[],
            enabled: |s| s.undo_title().is_some(),
            run: Run::Direct(|s, _| s.undo().then_some(()).ok_or(Error::Disabled("edit.undo"))),
        },
        ActionDef {
            id: "edit.redo",
            title: "Redo",
            also: "",
            contexts: GLOBAL,
            params: &[],
            enabled: |s| s.redo_title().is_some(),
            run: Run::Direct(|s, _| s.redo().then_some(()).ok_or(Error::Disabled("edit.redo"))),
        },
        edit("cursor.set", "Move cursor to time", TIMELINE, AT, always, |t, a| {
            t.view.cursor = a.num("seconds").max(0.0);
            Ok(())
        }),
        edit("cursor.move_by", "Move cursor by time", TIMELINE, SECONDS, always, |t, a| {
            t.view.cursor = (t.view.cursor + a.num("seconds")).max(0.0);
            Ok(())
        }),
        edit("cursor.to_range_start", "Move cursor to range start", TIMELINE, &[], has_range, |t, _| {
            t.view.cursor = t.view.range.map_or(t.view.cursor, |(start, _)| start);
            Ok(())
        }),
        edit("range.set", "Set time range", TIMELINE, RANGE, always, |t, a| {
            let (start, end) = (a.num("start"), a.num("end"));
            if !(start.is_finite() && end.is_finite() && start >= 0.0 && end > start) {
                return Err(Error::Refused("a range runs from a time to a later one".into()));
            }
            t.view.range = Some((start, end));
            Ok(())
        }),
        edit("range.clear", "Clear time range", TIMELINE, &[], has_range, |t, _| {
            t.view.range = None;
            Ok(())
        }),
        edit("range.from_selection", "Set range to selected items", TIMELINE, &[], has_items, |t, _| {
            let items = t.selected_items();
            let start = items.iter().map(|p| p.item.start).fold(f64::INFINITY, f64::min);
            let end = items.iter().map(|p| p.item.end()).fold(0.0, f64::max);
            t.view.range = Some((start, end));
            Ok(())
        }),
        edit("select.all_items", "Select all items", TIMELINE, &[], always, |t, _| {
            t.view.selection.items = t.items().into_iter().map(|p| p.item.id).collect();
            Ok(())
        }),
        edit("select.none", "Select nothing", TIMELINE, &[], always, |t, _| {
            t.view.selection.items.clear();
            t.view.selection.tracks.clear();
            Ok(())
        }),
        edit("cursor.move_by_bars", "Move cursor by bars", TIMELINE, BARS, always, |t, a| {
            let tempo = &t.composition().props.tempo;
            let (cursor, bars) = (t.view.cursor, a.num("bars"));
            // From inside a bar, one step back lands on its start and one forward on the
            // next. Within the grace time after a bar line, a step back treats the cursor
            // as still on that line: during playback the cursor has always moved on a
            // little, and stepping back would otherwise never get past the current bar.
            let here = tempo.bar_at_secs(cursor).max(0.0) as u32;
            let bar = tempo.bar_start_secs(here + 1) - tempo.bar_start_secs(here);
            let grace = a.num("grace").clamp(0.0, bar * 0.5);
            let snapped = match bars < 0.0 {
                true => (tempo.bar_at_secs((cursor - grace).max(0.0)) - 1e-9).ceil(),
                false => (tempo.bar_at_secs(cursor) + 1e-9).floor(),
            };
            t.view.cursor = tempo.bar_start_secs((snapped + bars).max(0.0) as u32);
            Ok(())
        }),
        edit("tempo.set", "Set tempo", TIMELINE, TEMPO, always, |t, a| {
            let (bpm, ramp, bar) = (a.num("bpm"), a.flag("ramp"), bar_arg(t, a)?);
            retime(t, |map| map.set_point(TempoPoint { beat: map.beat_of_bar(bar), bpm, ramp }))
        }),
        edit("tempo.remove_point", "Remove tempo change", TIMELINE, AT_BAR, always, |t, a| {
            let bar = bar_arg(t, a)?;
            retime(t, |map| map.remove_point(map.beat_of_bar(bar)).map(drop))
        }),
        edit("tempo.set_signature", "Set time signature", TIMELINE, SIGNATURE, always, |t, a| {
            let bar = bar_arg(t, a)?;
            let (beats_per_bar, beat_unit) = (a.num("beats_per_bar"), a.num("beat_unit"));
            if beats_per_bar.fract() != 0.0 || beat_unit.fract() != 0.0 || beats_per_bar < 1.0 || beat_unit < 1.0 {
                return Err(Error::Refused("a signature is two whole numbers".into()));
            }
            let signature = Signature { bar, beats_per_bar: beats_per_bar.min(1e6) as u32, beat_unit: beat_unit.min(1e6) as u32 };
            retime(t, |map| map.set_signature(signature))
        }),
        edit("tempo.remove_signature", "Remove time signature", TIMELINE, AT_BAR, always, |t, a| {
            let bar = bar_arg(t, a)?;
            retime(t, |map| map.remove_signature(bar).map(drop))
        }),
        edit("item.split_at_cursor", "Split items at cursor", TIMELINE, &[], can_split, |t, _| split(t, t.view.cursor)),
        edit("item.split_at", "Split items at time", TIMELINE, AT, has_items, |t, a| split(t, a.num("seconds"))),
        edit("item.delete", "Delete items", TIMELINE, &[], has_items, |t, _| {
            for p in t.selected_items() {
                t.apply(Op::RemoveItem(p.item.id))?;
            }
            Ok(())
        }),
        edit("item.move_by", "Move items", TIMELINE, MOVE, has_items, move_by),
        edit("item.duplicate", "Duplicate items", TIMELINE, &[], has_items, duplicate),
        edit("item.duplicate_to", "Duplicate items", TIMELINE, MOVE, has_items, duplicate_to),
        edit("item.glue", "Glue items", TIMELINE, &[], has_items, glue),
        edit("item.trim_start_to_cursor", "Trim item start to cursor", TIMELINE, &[], has_items, |t, _| {
            let at = t.view.cursor;
            trim(t, |item| (at, item.end()))
        }),
        edit("item.trim_end_to_cursor", "Trim item end to cursor", TIMELINE, &[], has_items, |t, _| {
            let at = t.view.cursor;
            trim(t, |item| (item.start, at))
        }),
        edit("item.trim_by", "Trim items", TIMELINE, TRIM, has_items, |t, a| {
            let (ds, de) = (a.num("start"), a.num("end"));
            trim(t, |item| (item.start + ds, item.end() + de))
        }),
        edit("item.slip_by", "Slip item contents", TIMELINE, SECONDS, has_items, |t, a| {
            let by = a.num("seconds");
            each_item(t, |item, source_secs| {
                // Positive moves the audio later, so the item shows earlier source material.
                // Clicks sit on the tempo map and cannot slip.
                let len = item.len;
                if let Content::Audio { offset, .. } = &mut item.content {
                    *offset = (*offset - by).min(source_secs - len).max(0.0);
                }
            })
        }),
        edit("item.set_gain", "Set item gain", TIMELINE, DB, has_items, |t, a| {
            let db = a.num("db");
            each_item(t, |item, _| item.gain_db = db)
        }),
        edit("item.adjust_gain", "Adjust item gain", TIMELINE, DB, has_items, |t, a| {
            let db = a.num("db");
            each_item(t, |item, _| item.gain_db += db)
        }),
        edit("item.set_fade_in", "Set fade in", TIMELINE, FADE, has_items, |t, a| {
            let len = a.num("seconds");
            each_item(t, |item, _| item.fade_in.len = len.clamp(0.0, item.len - item.fade_out.len))
        }),
        edit("item.set_fade_out", "Set fade out", TIMELINE, FADE, has_items, |t, a| {
            let len = a.num("seconds");
            each_item(t, |item, _| item.fade_out.len = len.clamp(0.0, item.len - item.fade_in.len))
        }),
        edit("item.toggle_mute", "Mute or unmute items", TIMELINE, &[], has_items, |t, _| {
            let on = !t.selected_items().iter().all(|p| p.item.mute);
            each_item(t, |item, _| item.mute = on)
        }),
        edit("item.rename", "Rename items", TIMELINE, NAME, has_items, |t, a| {
            let name = Some(a.text("name").trim()).filter(|n| !n.is_empty()).map(String::from);
            each_item(t, |item, _| item.name = name.clone())
        }),
        edit("item.set_timebase", "Set item timebase", TIMELINE, TIMEBASE, has_items, |t, a| {
            let timebase = match a.text("timebase") {
                "musical" => Timebase::Musical,
                "absolute" => Timebase::Absolute,
                other => return Err(Error::Refused(format!("a timebase is \"musical\" or \"absolute\", not \"{other}\""))),
            };
            each_item(t, |item, _| item.timebase = timebase)
        }),
        edit("track.add", "Add track", GLOBAL, TRACK_NAME, always, add_track),
        edit("track.delete", "Delete tracks", GLOBAL, &[], has_tracks, |t, _| {
            for id in t.view.selection.tracks.clone() {
                // A selected child goes with its selected parent.
                if t.project().track(id).is_some() {
                    t.apply(Op::RemoveTrack(id))?;
                }
            }
            Ok(())
        }),
        edit("track.rename", "Rename tracks", GLOBAL, NAME, has_tracks, |t, a| {
            let name = a.text("name").trim().to_string();
            if name.is_empty() {
                return Err(Error::Refused("a track needs a name".into()));
            }
            each_track(t, |props| props.name = name.clone())
        }),
        edit("track.set_colour", "Set track colour", GLOBAL, COLOUR, has_tracks, |t, a| {
            let colour = match a.text("colour").trim() {
                "none" => None,
                text => Some(parse_colour(text).ok_or_else(|| Error::Refused(format!("not a colour: \"{text}\"")))?),
            };
            each_track(t, |props| props.colour = colour)
        }),
        edit("track.duplicate", "Duplicate tracks", GLOBAL, &[], has_tracks, |t, _| duplicate_tracks(t, true)),
        edit("track.duplicate_empty", "Duplicate track without content", GLOBAL, &[], has_tracks, |t, _| {
            duplicate_tracks(t, false)
        }),
        edit("track.move", "Move tracks", GLOBAL, PLACES, has_tracks, move_tracks),
        edit("track.set_gain", "Set track gain", GLOBAL, DB, has_tracks, |t, a| {
            let db = a.num("db");
            each_track(t, |props| props.gain_db = db)
        }),
        edit("track.toggle_mute", "Mute or unmute tracks", GLOBAL, &[], has_tracks, |t, _| toggle_tracks(t, |p| &mut p.mute)),
        edit("track.toggle_solo", "Solo or unsolo tracks", GLOBAL, &[], has_tracks, |t, _| toggle_tracks(t, |p| &mut p.solo)),
        edit("track.set_input", "Set the input tracks record from", GLOBAL, INPUT, has_tracks, |t, a| {
            let (first, count) = (a.num("first"), a.num("count"));
            if first < 1.0 || count < 1.0 || first + count > 1024.0 || first.fract() != 0.0 || count.fract() != 0.0 {
                return Err(Error::Refused("inputs are counted in whole numbers from 1".into()));
            }
            let input = Input { first: first as u16, count: count as u16 };
            each_track(t, |props| props.input = Some(input))
        }),
        edit("track.toggle_arm", "Arm or disarm tracks", GLOBAL, &[], has_tracks, |t, _| toggle_tracks(t, |p| &mut p.armed)),
        edit("click.toggle", "Click on or off", GLOBAL, &[], always, toggle_click),
        edit("click.add_region", "Add click region", GLOBAL, CLICK_BARS, has_tracks, add_click_region),
        edit("click.set_pattern", "Set click pattern", TIMELINE, PATTERN, has_items, set_click_pattern),
    ];
    for action in &mut actions {
        action.also = ALSO.iter().find(|(id, _)| *id == action.id).map_or("", |(_, words)| words);
    }
    debug_assert!(ALSO.iter().all(|(id, _)| actions.iter().any(|a| a.id == *id)), "ALSO names an action that does not exist");
    actions
}

/// The other names of the actions (see `ActionDef::also`), kept together so that they
/// read as one vocabulary.
const ALSO: &[(&str, &str)] = &[
    ("edit.undo", "revert, step back"),
    ("edit.redo", "step forward, again"),
    ("cursor.set", "go to, jump to, playhead, position"),
    ("cursor.move_by", "nudge playhead, seek"),
    ("cursor.move_by_bars", "playhead, next bar, previous bar, jump"),
    ("cursor.to_range_start", "playhead, go to range, selection start, punch in"),
    ("range.set", "time selection, loop region, punch region"),
    ("range.clear", "remove range, deselect range, no range"),
    ("range.from_selection", "time selection, loop items, punch items"),
    ("select.all_items", "everything"),
    ("select.none", "deselect, clear selection, unselect"),
    ("item.split_at_cursor", "cut, slice, razor"),
    ("item.split_at", "cut, slice"),
    ("item.delete", "remove, erase, clear"),
    ("item.move_by", "nudge, shift"),
    ("item.duplicate", "copy, clone, repeat"),
    ("item.duplicate_to", "copy to, alt drag, clone to"),
    ("item.glue", "join, merge, heal"),
    ("item.trim_start_to_cursor", "crop, cut the start"),
    ("item.trim_end_to_cursor", "crop, cut the end"),
    ("item.trim_by", "crop, resize, shorten, lengthen"),
    ("item.slip_by", "slide audio, offset"),
    ("item.set_gain", "volume, level, loudness"),
    ("item.adjust_gain", "volume, level, louder, quieter"),
    ("item.set_fade_in", "ramp up"),
    ("item.set_fade_out", "ramp down"),
    ("item.toggle_mute", "silence, disable, enable"),
    ("item.rename", "name, label, title"),
    ("item.set_timebase", "musical, absolute, follow tempo, lock to time"),
    ("tempo.set", "bpm, speed, tempo change, ramp, accelerando, ritardando"),
    ("tempo.remove_point", "delete tempo change, bpm"),
    ("tempo.set_signature", "meter, time signature, bar length, 3/4, 6/8"),
    ("tempo.remove_signature", "delete signature, meter"),
    ("track.add", "new track, create track, insert track"),
    ("track.delete", "remove track"),
    ("track.rename", "name, label, title"),
    ("track.set_colour", "color, paint, tint, hue"),
    ("track.duplicate", "copy track, clone track"),
    ("track.duplicate_empty", "copy track settings, clone track, template, without items"),
    ("track.move", "reorder, up, down, shift track, arrange"),
    ("track.set_gain", "volume, level, fader"),
    ("track.toggle_mute", "silence"),
    ("track.toggle_solo", "isolate, listen alone"),
    ("track.set_input", "source, channel, record from"),
    ("track.toggle_arm", "record enable, rec"),
    ("click.toggle", "metronome, click track, tick, beat"),
    ("click.add_region", "metronome, click track, tick"),
    ("click.set_pattern", "metronome, subdivision, accents, click sound, eighths"),
];

fn always(_: &Session) -> bool {
    true
}

fn has_items(s: &Session) -> bool {
    !s.view().selection.items.is_empty()
}

fn has_range(s: &Session) -> bool {
    s.view().range.is_some()
}

fn has_tracks(s: &Session) -> bool {
    !s.view().selection.tracks.is_empty()
}

/// Split works on the selected items, or on everything under the cursor when no item is
/// selected.
fn can_split(s: &Session) -> bool {
    let (view, at) = (s.view(), s.view().cursor);
    let Some(composition) = s.project().composition(view.composition) else { return false };
    let any_selected = !view.selection.items.is_empty();
    let tracks = composition.tracks_flat();
    let mut items = tracks.iter().flat_map(|(t, _)| t.items());
    items.any(|i| i.can_split_at(at) && (!any_selected || view.selection.items.contains(&i.id)))
}

fn split(t: &mut Txn, at: f64) -> Result<(), Error> {
    let selected = t.selected_items();
    let from_selection = !selected.is_empty();
    let targets = if from_selection { selected } else { t.items() };
    for p in targets.into_iter().filter(|p| p.item.can_split_at(at)) {
        let (left, right) = p.item.split_at(at);
        if from_selection {
            t.view.selection.items.insert(right.id);
        }
        t.apply(Op::SetItem(left))?;
        t.apply(Op::InsertItem { lane: p.lane, item: right })?;
    }
    Ok(())
}

/// How far a block move of the selected items can go: the seconds and whole tracks asked
/// for, held back where the first item reaches time zero or the outermost item reaches
/// the first or last track. Also the tracks in display order.
fn block_move(t: &Txn, items: &[Placed], args: &Args) -> (f64, i64, Vec<TrackId>) {
    let order: Vec<TrackId> = t.composition().tracks_flat().iter().map(|(track, _)| track.id).collect();
    let row = |id: TrackId| order.iter().position(|o| *o == id).expect("a placed item is on a track of this composition") as i64;
    let earliest = items.iter().map(|p| p.item.start).fold(f64::INFINITY, f64::min);
    let (top, bottom) = items.iter().fold((i64::MAX, i64::MIN), |(a, b), p| (a.min(row(p.track)), b.max(row(p.track))));
    let seconds = args.num("seconds").max(-earliest);
    let rows = (args.num("tracks").round() as i64).clamp(-top, order.len() as i64 - 1 - bottom);
    (seconds, rows, order)
}

/// The first lane of the track `rows` below the one `from` is on.
fn lane_below(t: &Txn, order: &[TrackId], from: TrackId, rows: i64) -> moody_model::LaneId {
    let row = order.iter().position(|o| *o == from).expect("a placed item is on a track of this composition") as i64;
    let target = order[(row + rows) as usize];
    t.project().track(target).expect("the track is in the composition").lanes[0].id
}

/// Moves the selection as one block: it stops when the first item reaches time zero or
/// the outermost item reaches the first or last track.
fn move_by(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let items = t.selected_items();
    let (seconds, rows, order) = block_move(t, &items, args);
    if seconds == 0.0 && rows == 0 {
        return Ok(());
    }
    for p in items {
        let mut item = p.item;
        item.start += seconds;
        if rows == 0 {
            t.apply(Op::SetItem(item))?;
        } else {
            let lane = lane_below(t, &order, p.track, rows);
            t.apply(Op::RemoveItem(item.id))?;
            t.apply(Op::InsertItem { lane, item })?;
        }
    }
    Ok(())
}

/// Copies the selection as one block, moved like `item.move_by` would, and selects the
/// copies. The originals stay.
fn duplicate_to(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let items = t.selected_items();
    let (seconds, rows, order) = block_move(t, &items, args);
    t.view.selection.items.clear();
    for p in items {
        let mut copy = p.item;
        copy.id = ItemId::new();
        copy.start += seconds;
        let lane = if rows == 0 { p.lane } else { lane_below(t, &order, p.track, rows) };
        t.view.selection.items.insert(copy.id);
        t.apply(Op::InsertItem { lane, item: copy })?;
    }
    Ok(())
}

/// Whether `next` carries on exactly where `item` stops, on the timeline and in the
/// content, at the same level and with no fade between them: joining them changes
/// nothing that is heard.
fn continues(item: &Item, next: &Item) -> bool {
    const NEAR: f64 = 1e-6;
    let same_content = match (&item.content, &next.content) {
        (Content::Audio { source: a, offset: at }, Content::Audio { source: b, offset: bt }) => {
            a == b && (bt - (at + item.len)).abs() < NEAR
        }
        // Clicks sit on the tempo map, so equal patterns always continue each other.
        (Content::Click(a), Content::Click(b)) => a == b,
        _ => false,
    };
    same_content
        && (next.start - item.end()).abs() < NEAR
        && item.gain_db == next.gain_db
        && item.mute == next.mute
        && item.fade_out.len == 0.0
        && next.fade_in.len == 0.0
}

/// Joins selected items that continue one another back into one: the reverse of a split.
/// With a single item selected, it is joined with the pieces on either side of it.
fn glue(t: &mut Txn, _: &Args) -> Result<(), Error> {
    let selected = t.selected_items();
    let chosen = t.view.selection.items.clone();
    let single = chosen.len() == 1;
    let joins = |a: ItemId, b: ItemId| match single {
        true => chosen.contains(&a) || chosen.contains(&b),
        false => chosen.contains(&a) && chosen.contains(&b),
    };
    let mut lanes = Vec::new();
    for p in &selected {
        if !lanes.contains(&p.lane) {
            lanes.push(p.lane);
        }
    }
    let mut ops = Vec::new();
    for lane in lanes {
        let items = t.project().lane(lane).map(|(_, l)| l.items.clone()).unwrap_or_default();
        // The item being grown, the id of its last piece, and whether it has grown.
        let mut head: Option<(Item, ItemId, bool)> = None;
        let flush = |head: Option<(Item, ItemId, bool)>, ops: &mut Vec<Op>| {
            if let Some((mut item, _, true)) = head {
                item.fit_fades();
                ops.push(Op::SetItem(item));
            }
        };
        for item in items {
            if let Some((whole, last, grown)) = &mut head
                && continues(whole, &item)
                && joins(*last, item.id)
            {
                whole.len += item.len;
                whole.fade_out = item.fade_out;
                (*last, *grown) = (item.id, true);
                t.view.selection.items.remove(&item.id);
                t.view.selection.items.insert(whole.id);
                ops.push(Op::RemoveItem(item.id));
                continue;
            }
            flush(head.take(), &mut ops);
            head = Some((item.clone(), item.id, false));
        }
        flush(head, &mut ops);
    }
    if ops.is_empty() {
        return Err(Error::Refused(
            "only pieces that were split from one item, and still sit together, can be glued so far".into(),
        ));
    }
    for op in ops {
        t.apply(op)?;
    }
    Ok(())
}

/// Copies the selection to directly after itself and selects the copies.
fn duplicate(t: &mut Txn, _: &Args) -> Result<(), Error> {
    let items = t.selected_items();
    let start = items.iter().map(|p| p.item.start).fold(f64::INFINITY, f64::min);
    let end = items.iter().map(|p| p.item.end()).fold(0.0, f64::max);
    t.view.selection.items.clear();
    for p in items {
        let mut copy = p.item;
        copy.id = ItemId::new();
        copy.start += end - start;
        t.view.selection.items.insert(copy.id);
        t.apply(Op::InsertItem { lane: p.lane, item: copy })?;
    }
    Ok(())
}

/// The `at_bar` argument as a bar counted from 0: as given, or the cursor's bar.
fn bar_arg(t: &Txn, args: &Args) -> Result<u32, Error> {
    let bar = args.num("at_bar");
    if bar == 0.0 {
        Ok(t.composition().props.tempo.bar_at_secs(t.view.cursor).max(0.0) as u32)
    } else if bar >= 1.0 && bar.fract() == 0.0 && bar <= u32::MAX as f64 {
        Ok(bar as u32 - 1)
    } else {
        Err(Error::Refused("bars are counted in whole numbers from 1".into()))
    }
}

/// Changes the tempo map and, in the same step, moves every musical item of the
/// composition so that it starts on the beat it started on before. Lengths and source
/// offsets stay: the audio is not stretched.
fn retime(t: &mut Txn, change: impl FnOnce(&mut TempoMap) -> Result<(), moody_model::Error>) -> Result<(), Error> {
    let id = t.view.composition;
    let mut props = t.composition().props.clone();
    let old = props.tempo.clone();
    change(&mut props.tempo).map_err(|e| Error::Refused(e.to_string()))?;
    let new = props.tempo.clone();
    if new == old {
        return Ok(());
    }
    t.apply(Op::SetComposition { id, props })?;
    for p in t.items().into_iter().filter(|p| p.item.timebase == Timebase::Musical) {
        let mut item = p.item;
        let was = item.start;
        item.start = new.secs_at(old.beat_at(was)).max(0.0);
        // Items the change does not reach would otherwise drift by rounding errors.
        if (item.start - was).abs() > 1e-9 {
            t.apply(Op::SetItem(item))?;
        }
    }
    Ok(())
}

/// The length of an audio item's source, seconds; 0 for other items.
fn source_secs(t: &Txn, item: &Item) -> f64 {
    item.source().and_then(|id| t.project().source(id)).map_or(0.0, |s| s.secs())
}

/// Moves the edges of each selected item to where `edges` says, within its content.
fn trim(t: &mut Txn, edges: impl Fn(&Item) -> (f64, f64)) -> Result<(), Error> {
    for p in t.selected_items() {
        let source_secs = source_secs(t, &p.item);
        let (start, end) = edges(&p.item);
        let trimmed = p.item.trimmed(source_secs, start, end);
        if trimmed != p.item {
            t.apply(Op::SetItem(trimmed))?;
        }
    }
    Ok(())
}

/// Changes each selected item; `change` also gets the length of the item's source.
fn each_item(t: &mut Txn, change: impl Fn(&mut Item, f64)) -> Result<(), Error> {
    for p in t.selected_items() {
        let source_secs = source_secs(t, &p.item);
        let mut item = p.item.clone();
        change(&mut item, source_secs);
        if item != p.item {
            t.apply(Op::SetItem(item))?;
        }
    }
    Ok(())
}

fn each_track(t: &mut Txn, change: impl Fn(&mut TrackProps)) -> Result<(), Error> {
    for id in t.view.selection.tracks.clone() {
        let Some(track) = t.project().track(id) else { continue };
        let mut props = track.props.clone();
        change(&mut props);
        if props != track.props {
            t.apply(Op::SetTrack { id, props })?;
        }
    }
    Ok(())
}

/// Turns a switch on for all selected tracks, or off when it is already on for all.
fn toggle_tracks(t: &mut Txn, field: fn(&mut TrackProps) -> &mut bool) -> Result<(), Error> {
    let selected = t.view.selection.tracks.clone();
    let all_on = selected.iter().filter_map(|id| t.project().track(*id)).all(|track| *field(&mut track.props.clone()));
    each_track(t, |props| *field(props) = !all_on)
}

/// Adds a track below the last selected one, or at the bottom, and selects it.
fn add_track(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let flat = t.composition().tracks_flat();
    let name = match args.text("name").trim() {
        "" => format!("Track {}", flat.len() + 1),
        name => name.to_string(),
    };
    let below = flat.iter().rev().map(|(track, _)| track.id).find(|id| t.view.selection.tracks.contains(id));
    let slot = match below.and_then(|id| t.project().slot_of(id)) {
        Some(slot) => TrackSlot { index: slot.index + 1, ..slot },
        None => TrackSlot { parent: Parent::Composition(t.view.composition), index: t.composition().tracks.len() },
    };
    let track = Track::new(name);
    t.view.selection.tracks = [track.id].into();
    t.apply(Op::InsertTrack { slot, track })
}

/// The fewest bars a new click track's region covers.
const CLICK_MIN_BARS: u32 = 64;

/// Adds a click track at the top when the composition has none, with one region from the
/// start to past the end of the song; otherwise mutes or unmutes the first click track.
fn toggle_click(t: &mut Txn, _: &Args) -> Result<(), Error> {
    let existing = t.composition().tracks_flat().into_iter().map(|(track, _)| track).find(|track| track.is_click());
    if let Some(track) = existing {
        let (id, mut props) = (track.id, track.props.clone());
        props.mute = !props.mute;
        return t.apply(Op::SetTrack { id, props });
    }
    let tempo = &t.composition().props.tempo;
    let song = tempo.bar_at_secs(t.composition().end()).ceil() as u32;
    let len = tempo.bar_start_secs(song.max(CLICK_MIN_BARS));
    let mut track = Track::new("Click");
    track.lanes[0].items.push(Item::click(ClickPattern::default(), 0.0, len));
    let slot = TrackSlot { parent: Parent::Composition(t.view.composition), index: 0 };
    t.apply(Op::InsertTrack { slot, track })
}

/// Adds a click region on the first selected track, from the start of the cursor's bar.
fn add_click_region(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let bars = args.num("bars");
    if bars < 1.0 || bars.fract() != 0.0 || bars > 10_000.0 {
        return Err(Error::Refused("a click region is a whole number of bars, at least 1".into()));
    }
    let flat = t.composition().tracks_flat();
    let track = flat.iter().map(|(track, _)| *track).find(|track| t.view.selection.tracks.contains(&track.id));
    let Some(lane) = track.map(|track| track.lanes[0].id) else {
        return Err(Error::Refused("select the track to put the click on".into()));
    };
    let tempo = &t.composition().props.tempo;
    let bar = tempo.bar_at_secs(t.view.cursor).max(0.0) as u32;
    let start = tempo.bar_start_secs(bar);
    let item = Item::click(ClickPattern::default(), start, tempo.bar_start_secs(bar + bars as u32) - start);
    t.view.selection.items = [item.id].into();
    t.apply(Op::InsertItem { lane, item })
}

/// Gives the selected click regions a new pattern; other selected items are left alone.
fn set_click_pattern(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let subdivision = args.num("subdivision");
    if subdivision < 1.0 || subdivision > MAX_SUBDIVISION as f64 || subdivision.fract() != 0.0 {
        return Err(Error::Refused(format!("a beat is split into a whole number of clicks, 1 to {MAX_SUBDIVISION}")));
    }
    let sound = args.text("sound").trim();
    let sound = ClickSound::from_name(sound).ok_or_else(|| {
        let names: Vec<&str> = ClickSound::ALL.iter().map(|s| s.name()).collect();
        Error::Refused(format!("the click sounds are {}, not \"{sound}\"", names.join(", ")))
    })?;
    let accents = args.text("accents").split(',').map(str::trim).filter(|a| !a.is_empty());
    let accents = accents
        .map(|a| a.parse::<f64>().ok().filter(|level| (0.0..=1.0).contains(level)))
        .collect::<Option<Vec<f64>>>()
        .ok_or_else(|| Error::Refused("accents are levels from 0 to 1, separated by commas".into()))?;
    let pattern = ClickPattern { subdivision: subdivision as u32, accents, sound };
    if !t.selected_items().iter().any(|p| p.item.click_pattern().is_some()) {
        return Err(Error::Refused("none of the selected items is a click region".into()));
    }
    each_item(t, |item, _| {
        if let Content::Click(old) = &mut item.content {
            *old = pattern.clone();
        }
    })
}

/// `#rrggbb`.
fn parse_colour(text: &str) -> Option<Colour> {
    let hex = text.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(Colour(byte(0)?, byte(2)?, byte(4)?))
}

/// The selected tracks that no selected track contains: a child goes with its parent.
fn top_selected(t: &Txn) -> Vec<TrackId> {
    let selected = &t.view.selection.tracks;
    let inside_selected = |id: TrackId| {
        let mut at = t.project().slot_of(id);
        while let Some(TrackSlot { parent: Parent::Track(up), .. }) = at {
            if selected.contains(&up) {
                return true;
            }
            at = t.project().slot_of(up);
        }
        false
    };
    let order = t.composition().tracks_flat();
    order.into_iter().map(|(track, _)| track.id).filter(|id| selected.contains(id) && !inside_selected(*id)).collect()
}

/// A copy of `track` with new ids all through; `content` keeps the items.
fn copy_track(track: &Track, content: bool) -> Track {
    let mut copy = track.clone();
    copy.id = TrackId::new();
    for lane in &mut copy.lanes {
        lane.id = moody_model::LaneId::new();
        if !content {
            lane.items.clear();
        }
        for item in &mut lane.items {
            item.id = ItemId::new();
        }
    }
    copy.children = track.children.iter().map(|child| copy_track(child, content)).collect();
    copy
}

/// Puts a copy of each selected track directly below it and selects the copies. Without
/// `content` the copies keep the settings, the lanes and the children, but no items, and
/// are not armed: they would otherwise record the same input twice.
fn duplicate_tracks(t: &mut Txn, content: bool) -> Result<(), Error> {
    let mut copies = Vec::new();
    for id in top_selected(t) {
        let (Some(track), Some(slot)) = (t.project().track(id), t.project().slot_of(id)) else { continue };
        let mut copy = copy_track(track, content);
        if !content {
            copy.props.armed = false;
        }
        copies.push(copy.id);
        t.apply(Op::InsertTrack { slot: TrackSlot { index: slot.index + 1, ..slot }, track: copy })?;
    }
    t.view.selection.tracks = copies.into_iter().collect();
    t.view.selection.items.clear();
    Ok(())
}

/// Moves the selected tracks `by` places among their siblings, each group of siblings as
/// one block: it stops when the outermost track reaches the first or last place.
fn move_tracks(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let by = args.num("by").round() as i64;
    let mut groups: Vec<(Parent, Vec<(usize, TrackId)>)> = Vec::new();
    for id in t.view.selection.tracks.clone() {
        let Some(slot) = t.project().slot_of(id) else { continue };
        match groups.iter_mut().find(|(parent, _)| *parent == slot.parent) {
            Some((_, moving)) => moving.push((slot.index, id)),
            None => groups.push((slot.parent, vec![(slot.index, id)])),
        }
    }
    for (parent, mut moving) in groups {
        moving.sort_by_key(|(index, _)| *index);
        let count = match parent {
            Parent::Composition(_) => t.composition().tracks.len(),
            Parent::Track(id) => t.project().track(id).map_or(0, |track| track.children.len()),
        } as i64;
        let first = moving[0].0 as i64;
        let last = moving[moving.len() - 1].0 as i64;
        let by = by.clamp(-first, count - 1 - last);
        if by == 0 {
            continue;
        }
        // Take them all out, then put each back at its new place, top down: the places
        // are final because everything above them is already in.
        // A track is read when its turn comes: an earlier group may have changed a child.
        let mut taken = Vec::new();
        for (index, id) in moving.iter().rev() {
            taken.push((*index, t.project().track(*id).expect("selected tracks exist").clone()));
            t.apply(Op::RemoveTrack(*id))?;
        }
        for (index, track) in taken.into_iter().rev() {
            t.apply(Op::InsertTrack { slot: TrackSlot { parent, index: (index as i64 + by) as usize }, track })?;
        }
    }
    Ok(())
}
