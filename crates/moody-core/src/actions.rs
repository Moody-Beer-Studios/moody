//! The action registry (A-1): every operation a user can perform, with an id, a title,
//! the contexts it applies in and typed arguments. Key bindings, the palette, macros and
//! scripts all go through these.

use crate::Error;
use crate::args::{Args, Param};
use crate::crossfade::{MAX_PARAM, settle};
use crate::session::{Placed, Session, Txn};
use crate::takes::{fade_bend, fade_of, fade_shape};
use moody_model::{
    BarClick, ClickPattern, ClickSound, Colour, Content, Input, Item, ItemId, LaneId, MAX_SUBDIVISION, MIN_ITEM_LEN, Op, Parent,
    Section, SectionId, Signature, TempoMap, TempoPoint, Timebase, Track, TrackId, TrackProps, TrackSlot,
};

/// Where an action makes sense. Key bindings are resolved per context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    Global,
    Timeline,
    /// The lower zone's MIDI editor, while the last press was in it (DESIGN §10).
    MidiEditor,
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

pub(crate) const GLOBAL: &[Context] = &[Context::Global];
pub(crate) const TIMELINE: &[Context] = &[Context::Timeline];

pub(crate) const fn edit(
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
    const PAN: &[Param] = &[Param::num("pan", "-1 is hard left, 0 the middle, 1 hard right", None)];
    const NAME: &[Param] = &[Param::text("name", "The new name", None)];
    const BARS: &[Param] = &[
        Param::num("bars", "Bars to move; negative is earlier", None),
        Param::num("grace", "Moving back, how many seconds past a bar line still count as on it", Some(0.0)),
    ];
    const AT: &[Param] = &[Param::num("seconds", "Position on the timeline", None)];
    const FADE: &[Param] = &[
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
    const TRACK_NAME: &[Param] = &[Param::text("name", "Name; empty numbers the track", Some(""))];
    const FOLLOW: Param = Param::flag("automation", "The automation of the track goes with items moved along it", Some(true));
    const MOVE: &[Param] = &[
        Param::num("seconds", "Distance in seconds; negative is earlier", Some(0.0)),
        Param::num("tracks", "Tracks down; negative is up", Some(0.0)),
        MAX_PARAM,
        FOLLOW,
    ];
    // A copy leaves what it lands on as it is: the originals are never cut back.
    const COPY: &[Param] = &[
        Param::num("seconds", "Distance in seconds; negative is earlier", Some(0.0)),
        Param::num("tracks", "Tracks down; negative is up", Some(0.0)),
        FOLLOW,
    ];
    const DUPLICATE: &[Param] = &[FOLLOW];
    const COLOUR: &[Param] = &[Param::text("colour", "A colour as #rrggbb, or none for the automatic one", None)];
    const PLACES: &[Param] = &[Param::num("by", "Places to move; negative is up", None)];
    const PARENT: &[Param] = &[Param::text("parent", "The folder's track id", None)];
    const MOVE_TO: &[Param] = &[
        Param::text("parent", "The folder's track id; empty is the top level", Some("")),
        Param::num("index", "Place among its tracks once the moved ones are out; negative is last", Some(-1.0)),
    ];
    const TRACK_OPT: &[Param] = &[Param::text("track", "A track's id; empty is the selected tracks", Some(""))];
    const TRIM: &[Param] = &[
        Param::num("start", "Seconds to move the start; negative extends", Some(0.0)),
        Param::num("end", "Seconds to move the end; positive extends", Some(0.0)),
        MAX_PARAM,
    ];
    const CROSSFADE: &[Param] = &[MAX_PARAM];
    const ARM: &[Param] = &[Param::text("track", "A track's id; empty is the selected tracks", Some(""))];
    const INPUT: &[Param] = &[
        Param::num("first", "The first device input to record, counted from 1", None),
        Param::num("count", "How many inputs: 1 is mono, 2 is stereo", Some(1.0)),
    ];
    const CURSOR_BAR: &str = "Bar, counted from 1 as on the ruler; 0 is the bar of the cursor";
    const AT_BAR: &[Param] = &[Param::num("at_bar", CURSOR_BAR, Some(0.0))];
    const TO_BAR: &[Param] = &[Param::text("bar", "A bar counted from 1 as on the ruler, or bar.beat: 17, 17.3", None)];
    const TEMPO: &[Param] = &[
        Param::num("bpm", "Quarter notes per minute", None),
        Param::num("at_bar", CURSOR_BAR, Some(0.0)),
        Param::flag("ramp", "Change evenly from here to the next tempo, rather than at once", Some(false)),
        Param::flag(
            "per_second",
            "With ramp: evenly per second (a straight line against time, as in Reaper), not per beat",
            Some(false),
        ),
    ];
    const SIGNATURE: &[Param] = &[
        Param::num("beats_per_bar", "Beats in a bar: the upper number", None),
        Param::num("beat_unit", "The note that is one beat: the lower number", None),
        Param::num("at_bar", CURSOR_BAR, Some(0.0)),
    ];
    const MOVE_SIGNATURE: &[Param] = &[
        Param::num("from_bar", "The bar the signature is at, counted from 1", None),
        Param::num("to_bar", "The bar it goes to, counted from 1", None),
    ];
    const MOVE_POINT: &[Param] = &[
        Param::num("from_bar", "The bar the tempo point is at, counted from 1", None),
        Param::num("to_bar", "The bar it goes to, counted from 1; the first point stays at bar 1", None),
        Param::num("bpm", "Quarter notes per minute it has afterwards", None),
    ];
    const TIMEBASE: &[Param] =
        &[Param::text("timebase", "\"musical\" keeps items at their beat, \"absolute\" at their time", None)];
    const CLICK_BARS: &[Param] = &[Param::num("bars", "Length in bars", Some(8.0))];
    const PATTERN: &[Param] = &[
        Param::num("subdivision", "Clicks per beat: 1 on the beat, 2 for eighths in 4/4", Some(1.0)),
        Param::text("sound", "\"beep\", \"block\" or \"rim\"", Some("beep")),
        Param::text("accents", "Levels from 0 to 1 of the clicks in a bar, by commas; empty for the default", Some("")),
    ];
    const CLICK_BAR: &[Param] = &[
        Param::num("at_bar", CURSOR_BAR, Some(0.0)),
        Param::num("subdivision", "Clicks per beat in this bar; 0 keeps what it has", Some(0.0)),
        Param::text("levels", "Levels from 0 (silent) to 1 (accent) of its clicks, by commas; empty for the default", Some("")),
    ];
    const SECTION: &[Param] = &[Param::text("id", "A section's id; empty is the one under the cursor", Some(""))];
    const SECTION_NAME: &[Param] = &[
        Param::text("id", "A section's id; empty is the one under the cursor", Some("")),
        Param::text("name", "The new name", None),
    ];
    const SECTION_COLOUR: &[Param] = &[
        Param::text("id", "A section's id; empty is the one under the cursor", Some("")),
        Param::text("colour", "A colour as #rrggbb, or none for the automatic one", None),
    ];
    const PROJECT_RATE: &[Param] =
        &[Param::text("rate", "Hz or kHz: 48000, 44.1; \"files\" is the rate most of the project's audio files have", None)];
    const SECTION_ADD: &[Param] = &[
        Param::text("name", "Name; empty numbers the section", Some("")),
        Param::num("at_bar", CURSOR_BAR, Some(0.0)),
        Param::num(
            "bars",
            "Length in bars; 0 runs to the next edge of a section, or 8 bars, or over the range if one is set",
            Some(0.0),
        ),
        Param::text("colour", "A colour as #rrggbb; empty is the automatic one", Some("")),
    ];
    const MARKER_ADD: &[Param] = &[Param::text("name", "Name; empty numbers the marker", Some(""))];
    const SECTION_MOVE: &[Param] =
        &[Param::text("id", "The section", None), Param::num("start", "Where it starts, seconds", None)];
    const SECTION_RESIZE: &[Param] = &[
        Param::text("id", "The section", None),
        Param::num("start", "Where it starts, seconds", None),
        Param::num("len", "How long it is, seconds", None),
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
            t.view.range_off = None;
            Ok(())
        }),
        edit("range.clear", "Clear time range", TIMELINE, &[], has_range, |t, _| {
            t.view.range = None;
            t.view.range_off = None;
            Ok(())
        }),
        edit("range.toggle", "Turn the time range on or off", TIMELINE, &[], has_any_range, |t, _| {
            // Off keeps the range, so that the same one comes back.
            (t.view.range, t.view.range_off) = (t.view.range_off, t.view.range);
            Ok(())
        }),
        edit("range.from_selection", "Set range to selected items", TIMELINE, &[], has_items, |t, _| {
            let items = t.selected_items();
            let start = items.iter().map(|p| p.item.start).fold(f64::INFINITY, f64::min);
            let end = items.iter().map(|p| p.item.end()).fold(0.0, f64::max);
            t.view.range = Some((start, end));
            Ok(())
        }),
        edit("range.from_section", "Set range to section", TIMELINE, SECTION, always, |t, a| {
            let section = section_target(t, a.text("id"))?;
            if section.is_marker() {
                return Err(Error::Refused("a marker has no length to set the range to".into()));
            }
            t.view.range = Some((section.start, section.end()));
            Ok(())
        }),
        // With tracks selected, everything on them, on every lane: a comp as a whole
        // (DESIGN §7). Where they hold nothing, or none is selected, everything there is.
        edit("select.all_items", "Select all items", TIMELINE, &[], always, |t, _| {
            let tracks = &t.view.selection.tracks;
            let all = t.items();
            let on: std::collections::BTreeSet<ItemId> =
                all.iter().filter(|p| tracks.contains(&p.track)).map(|p| p.item.id).collect();
            t.view.selection.items = if on.is_empty() { all.into_iter().map(|p| p.item.id).collect() } else { on };
            Ok(())
        }),
        edit("select.none", "Select nothing", TIMELINE, &[], always, |t, _| {
            t.view.selection.items.clear();
            t.view.selection.tracks.clear();
            Ok(())
        }),
        edit("track.select_next", "Select the next track", GLOBAL, &[], always, |t, _| step_track(t, true)),
        edit("track.select_previous", "Select the previous track", GLOBAL, &[], always, |t, _| step_track(t, false)),
        edit("cursor.move_by_bars", "Move cursor by bars", TIMELINE, BARS, always, |t, a| {
            let tempo = &t.project().props.tempo;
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
        edit("cursor.to_bar", "Move cursor to bar", TIMELINE, TO_BAR, always, |t, a| {
            let (bar, beat) = bar_and_beat(a.text("bar"))?;
            let tempo = &t.project().props.tempo;
            // A beat is the signature's own: an eighth in 6/8.
            let beats = tempo.signature_at_bar(bar);
            if beat >= beats.beats_per_bar {
                return Err(Error::Refused(format!("bar {} has {} beats", bar + 1, beats.beats_per_bar)));
            }
            let quarters = tempo.beat_of_bar(bar) + beat as f64 * 4.0 / beats.beat_unit as f64;
            t.view.cursor = tempo.secs_at(quarters).max(0.0);
            Ok(())
        }),
        edit("tempo.set", "Set tempo", TIMELINE, TEMPO, always, |t, a| {
            let (bpm, ramp, bar) = (a.num("bpm"), a.flag("ramp"), bar_arg(t, a)?);
            let per_second = ramp && a.flag("per_second");
            retime(t, |map| map.set_point(TempoPoint { beat: map.beat_of_bar(bar), bpm, ramp, per_second }))
        }),
        edit("tempo.remove_point", "Remove tempo change", TIMELINE, AT_BAR, always, |t, a| {
            let bar = bar_arg(t, a)?;
            retime(t, |map| map.remove_point(map.beat_of_bar(bar)).map(drop))
        }),
        edit("tempo.move_point", "Move tempo change", TIMELINE, MOVE_POINT, always, |t, a| {
            let bar = |name: &str| match a.num(name) {
                n if n >= 1.0 && n.fract() == 0.0 && n <= u32::MAX as f64 => Ok(n as u32 - 1),
                _ => Err(Error::Refused("bars are counted in whole numbers from 1".into())),
            };
            let (from, to, bpm) = (bar("from_bar")?, bar("to_bar")?, a.num("bpm"));
            retime(t, |map| {
                let beat = map.beat_of_bar(from);
                let point = *map
                    .points()
                    .iter()
                    .find(|p| p.beat == beat)
                    .ok_or_else(|| moody_model::Error::Invalid(format!("there is no tempo point at bar {}", from + 1)))?;
                let to_beat = map.beat_of_bar(to);
                if from != to {
                    // As with signatures, one bar holds one point: moving onto another would swallow it.
                    if beat == 0.0 || map.points().iter().any(|p| p.beat == to_beat) {
                        return Err(moody_model::Error::Invalid(match beat == 0.0 {
                            true => "the first tempo point stays at the start".into(),
                            false => format!("there is already a tempo point at bar {}", to + 1),
                        }));
                    }
                    map.remove_point(beat)?;
                }
                map.set_point(TempoPoint { beat: to_beat, bpm, ..point })
            })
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
        edit("tempo.move_signature", "Move time signature", TIMELINE, MOVE_SIGNATURE, always, |t, a| {
            let bar = |name: &str| match a.num(name) {
                n if n >= 1.0 && n.fract() == 0.0 && n <= u32::MAX as f64 => Ok(n as u32 - 1),
                _ => Err(Error::Refused("bars are counted in whole numbers from 1".into())),
            };
            let (from, to) = (bar("from_bar")?, bar("to_bar")?);
            retime(t, |map| {
                // One bar holds one signature: moving onto another would swallow it.
                if from != to && map.signatures().iter().any(|s| s.bar == to) {
                    return Err(moody_model::Error::Invalid(format!("there is already a signature at bar {}", to + 1)));
                }
                let signature = map.remove_signature(from)?;
                map.set_signature(Signature { bar: to, ..signature })
            })
        }),
        edit("project.set_rate", "Set the project's sample rate", GLOBAL, PROJECT_RATE, always, |t, a| {
            let rate = project_rate_arg(a.text("rate"))?;
            if rate == t.project().record_rate {
                return Ok(());
            }
            t.apply(Op::SetRecordRate(rate))
        }),
        edit("section.add", "Add section", TIMELINE, SECTION_ADD, always, add_section),
        edit("marker.add", "Add marker", TIMELINE, MARKER_ADD, always, |t, a| {
            let name = match a.text("name").trim() {
                "" => format!("Marker {}", t.project().props.sections.iter().filter(|s| s.is_marker()).count() + 1),
                name => name.to_string(),
            };
            let marker = Section::new(name, t.view.cursor, 0.0);
            edit_sections(t, |list| list.push(marker))
        }),
        edit("section.rename", "Rename section", TIMELINE, SECTION_NAME, always, |t, a| {
            let name = a.text("name").trim().to_string();
            if name.is_empty() {
                return Err(Error::Refused("a section needs a name".into()));
            }
            let id = section_target(t, a.text("id"))?.id;
            edit_sections(t, |list| list.iter_mut().filter(|s| s.id == id).for_each(|s| s.name = name.clone()))
        }),
        edit("section.set_colour", "Set section colour", TIMELINE, SECTION_COLOUR, always, |t, a| {
            let colour = match a.text("colour").trim() {
                "none" => None,
                text => Some(parse_colour(text).ok_or_else(|| Error::Refused(format!("not a colour: \"{text}\"")))?),
            };
            let id = section_target(t, a.text("id"))?.id;
            edit_sections(t, |list| list.iter_mut().filter(|s| s.id == id).for_each(|s| s.colour = colour))
        }),
        edit("section.remove", "Remove section", TIMELINE, SECTION, always, |t, a| {
            let id = section_target(t, a.text("id"))?.id;
            edit_sections(t, |list| list.retain(|s| s.id != id))
        }),
        edit("section.move", "Move section", TIMELINE, SECTION_MOVE, always, |t, a| {
            let section = section_target(t, a.text("id"))?;
            // Regions may overlap, so only the start of the song stops it.
            let start = a.num("start").max(0.0);
            edit_sections(t, |list| list.iter_mut().filter(|s| s.id == section.id).for_each(|s| s.start = start))
        }),
        edit("section.resize", "Resize section", TIMELINE, SECTION_RESIZE, always, |t, a| {
            let section = section_target(t, a.text("id"))?;
            if section.is_marker() {
                return Err(Error::Refused("a marker has no length; move it instead".into()));
            }
            let end = a.num("start") + a.num("len").max(0.0);
            let start = a.num("start").min(end - MIN_ITEM_LEN).max(0.0);
            let len = (end - start).max(MIN_ITEM_LEN);
            edit_sections(t, |list| list.iter_mut().filter(|s| s.id == section.id).for_each(|s| (s.start, s.len) = (start, len)))
        }),
        ActionDef {
            id: "cursor.next_section",
            title: "Move cursor to next section",
            also: "",
            contexts: TIMELINE,
            params: &[],
            enabled: |s| section_stop(s, true).is_some(),
            run: Run::Edit(|t, _| {
                t.view.cursor = section_stop_from(&t.project().props.sections, t.view.cursor, true).unwrap_or(t.view.cursor);
                Ok(())
            }),
        },
        ActionDef {
            id: "cursor.previous_section",
            title: "Move cursor to previous section",
            also: "",
            contexts: TIMELINE,
            params: &[],
            enabled: |s| section_stop(s, false).is_some(),
            run: Run::Edit(|t, _| {
                t.view.cursor = section_stop_from(&t.project().props.sections, t.view.cursor, false).unwrap_or(t.view.cursor);
                Ok(())
            }),
        },
        edit("item.split_at_cursor", "Split items at cursor", TIMELINE, &[], can_split, |t, _| split(t, t.view.cursor)),
        edit("item.split_at", "Split items at time", TIMELINE, AT, has_selection, |t, a| split(t, a.num("seconds"))),
        edit("item.delete", "Delete items", TIMELINE, &[], has_selection, |t, _| {
            for p in t.selected_items() {
                t.apply(Op::RemoveItem(p.item.id))?;
            }
            Ok(())
        }),
        edit("item.move_by", "Move items", TIMELINE, MOVE, has_selection, move_by),
        edit("item.duplicate", "Duplicate items", TIMELINE, DUPLICATE, has_selection, duplicate),
        edit("item.duplicate_to", "Duplicate items", TIMELINE, COPY, has_selection, duplicate_to),
        edit("item.glue", "Glue items", TIMELINE, &[], has_selection, glue),
        edit("item.trim_start_to_cursor", "Trim item start to cursor", TIMELINE, CROSSFADE, has_items, |t, a| {
            let at = t.view.cursor;
            trim(t, a, |item| (at, item.end()))
        }),
        edit("item.trim_end_to_cursor", "Trim item end to cursor", TIMELINE, CROSSFADE, has_items, |t, a| {
            let at = t.view.cursor;
            trim(t, a, |item| (item.start, at))
        }),
        edit("item.trim_by", "Trim items", TIMELINE, TRIM, has_items, |t, a| {
            let (ds, de) = (a.num("start"), a.num("end"));
            trim(t, a, |item| (item.start + ds, item.end() + de))
        }),
        edit("item.slip_by", "Slip item contents", TIMELINE, SECONDS, has_items, |t, a| {
            let by = a.num("seconds");
            each_item(t, |item, source_secs| {
                // Positive moves the audio later, so the item shows earlier source material.
                // Clicks sit on the tempo map and cannot slip.
                // A reversed item shows its source backwards, so moving the audio later
                // shows later source material.
                let (len, by) = (item.len, if item.reversed { -by } else { by });
                match &mut item.content {
                    Content::Audio { offset, .. } => *offset = (*offset - by).min(source_secs - len).max(0.0),
                    // Notes have no file to run out of.
                    Content::Midi(midi) => midi.offset -= by,
                    Content::Click(_) => {}
                }
            })
        }),
        edit("item.set_gain", "Set item gain", TIMELINE, DB, has_items, |t, a| {
            let db = a.num("db");
            each_item(t, |item, _| item.gain_db = db)
        }),
        edit("item.adjust_gain", "Adjust item gain", TIMELINE, DB, has_items, |t, a| {
            let db = a.num("db");
            each_item(t, |item, _| item.gain_db = adjusted_gain(item.gain_db, db))
        }),
        edit("item.set_fade_in", "Set fade in", TIMELINE, FADE, has_items, |t, a| {
            let (len, shape, bend) = (a.num("seconds"), fade_shape(a.text("shape"))?, fade_bend(a));
            crate::midi::refuse_all_midi(
                &t.selected_items().iter().map(|p| p.item.clone()).collect::<Vec<_>>(),
                crate::midi::NO_FADES,
            )?;
            each_item(t, |item, _| {
                if !item.is_midi() {
                    item.fade_in = fade_of(item.fade_in, len.clamp(0.0, item.len - item.fade_out.len), shape, bend)
                }
            })
        }),
        edit("item.set_fade_out", "Set fade out", TIMELINE, FADE, has_items, |t, a| {
            let (len, shape, bend) = (a.num("seconds"), fade_shape(a.text("shape"))?, fade_bend(a));
            crate::midi::refuse_all_midi(
                &t.selected_items().iter().map(|p| p.item.clone()).collect::<Vec<_>>(),
                crate::midi::NO_FADES,
            )?;
            each_item(t, |item, _| {
                if !item.is_midi() {
                    item.fade_out = fade_of(item.fade_out, len.clamp(0.0, item.len - item.fade_in.len), shape, bend)
                }
            })
        }),
        edit("item.toggle_mute", "Mute or unmute items", TIMELINE, &[], has_selection, |t, _| {
            let items = t.selected_items();
            let on = !items.iter().all(|p| p.item.mute);
            if on {
                for p in items.into_iter().filter(|p| !p.item.mute) {
                    t.apply(Op::SetItem(Item { mute: true, ..p.item }))?;
                }
                return Ok(());
            }
            // An item that is unmuted plays where it lies, as a take that is chosen does:
            // what played there is cut at its ends and muted (DESIGN §7).
            let mut tracks: Vec<TrackId> = Vec::new();
            for p in &items {
                if !tracks.contains(&p.track) {
                    tracks.push(p.track);
                }
            }
            let max = t.view.crossfade_max;
            for track in tracks {
                let ids: Vec<ItemId> = items.iter().filter(|p| p.track == track).map(|p| p.item.id).collect();
                crate::takes::on_track(t, track, max, |track, reach| track.unmute(&ids, reach))?;
            }
            Ok(())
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
            if timebase == Timebase::Absolute {
                let items: Vec<Item> = t.selected_items().into_iter().map(|p| p.item).collect();
                crate::midi::refuse_all_midi(&items, crate::midi::ALWAYS_MUSICAL)?;
            }
            each_item(t, |item, _| {
                if !item.is_midi() {
                    item.timebase = timebase
                }
            })
        }),
        edit("track.add", "Add track", GLOBAL, TRACK_NAME, always, add_track),
        edit("track.delete", "Delete tracks", GLOBAL, &[], has_tracks, |t, _| {
            for id in t.view.selection.tracks.clone() {
                // A selected child goes with its selected parent.
                if t.project().track(id).is_some() {
                    t.apply(Op::RemoveTrack(id))?;
                }
            }
            // A send to a track that is gone goes with it; undo brings both back.
            let tracks: Vec<Track> = t.project().tracks_flat().into_iter().map(|(track, _)| track.clone()).collect();
            for track in tracks {
                let sends: Vec<_> = track.props.sends.iter().filter(|s| t.project().track(s.to).is_some()).cloned().collect();
                if sends != track.props.sends {
                    t.apply(Op::SetTrack { id: track.id, props: TrackProps { sends, ..track.props } })?;
                }
            }
            // So do they from the visibility sets.
            crate::visibility::forget_gone(t)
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
        edit("track.move_into", "Move tracks into a folder", GLOBAL, PARENT, has_tracks, |t, a| move_to(t, a.text("parent"), -1)),
        edit("track.move_out", "Move tracks out of their folder", GLOBAL, &[], has_tracks, move_out),
        edit("track.move_to", "Move tracks to a place", GLOBAL, MOVE_TO, has_tracks, |t, a| {
            move_to(t, a.text("parent"), a.num("index").round() as i64)
        }),
        edit("track.toggle_folded", "Fold or unfold a folder", GLOBAL, TRACK_OPT, always, toggle_folded),
        edit("track.set_gain", "Set track gain", GLOBAL, DB, has_tracks, |t, a| {
            let db = a.num("db");
            each_track(t, |props| props.gain_db = db)
        }),
        edit("track.set_pan", "Set track pan", GLOBAL, PAN, has_tracks, |t, a| {
            let pan = a.num("pan").clamp(-1.0, 1.0);
            each_track(t, |props| props.pan = pan)
        }),
        edit("track.toggle_mute", "Mute or unmute tracks", GLOBAL, &[], has_tracks, |t, _| toggle_tracks(t, |p| &mut p.mute)),
        edit("track.toggle_solo", "Solo or unsolo tracks", GLOBAL, &[], has_tracks, |t, _| toggle_tracks(t, |p| &mut p.solo)),
        edit("track.set_input", "Set the input tracks record from", GLOBAL, INPUT, has_tracks, |t, a| {
            let (first, count) = (a.num("first"), a.num("count"));
            if first < 1.0 || count < 1.0 || first + count > 1024.0 || first.fract() != 0.0 || count.fract() != 0.0 {
                return Err(Error::Refused("inputs are counted in whole numbers from 1".into()));
            }
            let input = Input { first: first as u16, count: count as u16 };
            let tracks = recording_tracks(t)?;
            each_of(t, &tracks, |props| props.input = Some(input))
        }),
        edit("track.toggle_arm", "Arm or disarm tracks", GLOBAL, ARM, always, |t, a| {
            // A named track alone, selected or not: its button does not select it.
            let tracks = match a.text("track") {
                "" => recording_tracks(t)?,
                text => {
                    let id = text.parse::<TrackId>().map_err(|_| Error::Refused(format!("not a track id: \"{text}\"")))?;
                    match t.project().track(id) {
                        Some(track) if track.is_click() => {
                            return Err(Error::Refused(format!(
                                "“{}” is a click track: it has nothing to record",
                                track.props.name
                            )));
                        }
                        Some(_) => vec![id],
                        None => return Err(Error::Refused(format!("there is no track {id} here"))),
                    }
                }
            };
            let all_on = tracks.iter().filter_map(|id| t.project().track(*id)).all(|track| track.props.armed);
            let tracks = crate::groups::armed_with(t, tracks);
            each_of(t, &tracks, |props| props.armed = !all_on)
        }),
        edit("click.toggle", "Click on or off", GLOBAL, &[], always, toggle_click),
        edit("click.add_region", "Add click region", GLOBAL, CLICK_BARS, has_tracks, add_click_region),
        edit("click.set_pattern", "Set click pattern", TIMELINE, PATTERN, has_items, set_click_pattern),
        edit("click.set_bar", "Set the click of a bar", TIMELINE, CLICK_BAR, has_items, set_click_bar),
        edit("click.reset_bar", "Give a bar back the region's click", TIMELINE, AT_BAR, has_items, |t, a| {
            let bar = bar_arg(t, a)?;
            change_bar(t, bar, |_| Ok(None))
        }),
    ];
    actions.extend(crate::takes::actions());
    actions.extend(crate::crossfade::actions());
    actions.extend(crate::mix::actions());
    actions.extend(crate::presets::actions());
    actions.extend(crate::automation::actions());
    actions.extend(crate::ripple::actions());
    actions.extend(crate::visibility::actions());
    actions.extend(crate::arrangements::actions());
    actions.extend(crate::transients::actions());
    actions.extend(crate::levels::actions());
    actions.extend(crate::reverse::actions());
    actions.extend(crate::groups::actions());
    actions.extend(crate::midi::actions());
    actions.extend(crate::warp::actions());
    actions.extend(crate::gain::actions());
    actions.extend(crate::pitch::actions());
    actions.extend(crate::quantize::actions());
    actions.extend(crate::align::actions());
    actions.extend(crate::controllers::actions());
    actions.extend(crate::comments::actions());
    for action in &mut actions {
        let also = ALSO
            .iter()
            .chain(crate::ripple::ALSO)
            .chain(crate::arrangements::ALSO)
            .chain(crate::groups::ALSO)
            .chain(crate::midi::ALSO)
            .chain(crate::presets::ALSO)
            .chain(crate::warp::ALSO)
            .chain(crate::gain::ALSO)
            .chain(crate::pitch::ALSO)
            .chain(crate::quantize::ALSO)
            .chain(crate::align::ALSO)
            .chain(crate::controllers::ALSO)
            .chain(crate::comments::ALSO)
            .find(|(id, _)| *id == action.id);
        action.also = also.map_or("", |(_, words)| words);
    }
    debug_assert!(ALSO.iter().all(|(id, _)| actions.iter().any(|a| a.id == *id)), "ALSO names an action that does not exist");
    actions
}

/// The other names of the actions (see `ActionDef::also`), kept together so that they
/// read as one vocabulary.
const ALSO: &[(&str, &str)] = &[
    ("edit.undo", "revert, step back"),
    ("edit.redo", "step forward, again"),
    ("cursor.set", "go to time, jump to time, playhead, position, seconds"),
    ("cursor.to_bar", "go to, goto, go to bar, jump to, locate, playhead, position, beat"),
    ("cursor.move_by", "nudge playhead, seek"),
    ("cursor.move_by_bars", "playhead, next bar, previous bar, jump"),
    ("cursor.to_range_start", "playhead, go to range, selection start, punch in"),
    ("range.set", "time selection, loop region, punch region"),
    ("range.clear", "remove range, deselect range, no range"),
    ("range.toggle", "disable range, deactivate, bypass, hide range"),
    ("range.from_selection", "time selection, loop items, punch items"),
    ("range.from_section", "region, selected region, loop section, loop region, time selection"),
    ("select.all_items", "everything"),
    ("select.none", "deselect, clear selection, unselect"),
    ("track.select_next", "track below, down, move selection"),
    ("track.select_previous", "track above, up, move selection"),
    ("section.add", "verse, chorus, intro, part, region, arrangement, structure"),
    ("marker.add", "locator, flag, cue, bookmark, memo"),
    ("section.rename", "name, label, title, verse, chorus"),
    ("section.set_colour", "color, paint, tint, hue"),
    ("section.remove", "delete section, delete marker, erase"),
    ("section.move", "shift section, nudge section, marker"),
    ("section.resize", "lengthen, shorten, crop section"),
    ("cursor.next_section", "next marker, jump, playhead, verse, chorus"),
    ("cursor.previous_section", "previous marker, jump, playhead, verse, chorus"),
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
    ("item.set_fade_in", "ramp up, fade shape, fade curve, bend, logarithmic, equal power, linear, s-curve, ease"),
    ("item.set_fade_out", "ramp down, fade shape, fade curve, bend, logarithmic, equal power, linear, s-curve, ease"),
    ("item.toggle_mute", "silence, disable, enable"),
    ("item.rename", "name, label, title"),
    ("item.set_timebase", "musical, absolute, follow tempo, lock to time"),
    ("project.set_rate", "sample rate, khz, 44.1, 48, 96, project settings, render rate"),
    ("tempo.set", "bpm, speed, tempo change, ramp, accelerando, ritardando"),
    ("tempo.remove_point", "delete tempo change, bpm"),
    ("tempo.move_point", "drag tempo change, shift tempo change, bpm"),
    ("tempo.set_signature", "meter, time signature, bar length, 3/4, 6/8"),
    ("tempo.remove_signature", "delete signature, meter"),
    ("tempo.move_signature", "drag signature, meter, shift bar"),
    ("track.add", "new track, create track, insert track"),
    ("track.delete", "remove track"),
    ("track.rename", "name, label, title"),
    ("track.set_colour", "color, paint, tint, hue"),
    ("track.duplicate", "copy track, clone track"),
    ("track.duplicate_empty", "copy track settings, clone track, template, without items"),
    ("track.move", "reorder, up, down, shift track, arrange"),
    ("track.move_into", "folder, group, bus, nest, child, submix"),
    ("track.move_out", "folder, ungroup, unnest, parent, bus"),
    ("track.move_to", "reorder, drag, folder, nest, arrange"),
    ("track.toggle_folded", "folder, collapse, expand, disclose, hide children, group"),
    ("track.set_gain", "volume, level, fader"),
    ("track.set_pan", "balance, panorama, left, right, stereo position"),
    ("track.toggle_mute", "silence"),
    ("track.toggle_solo", "isolate, listen alone"),
    ("track.set_input", "source, channel, record from"),
    ("track.set_output", "hardware output, route, destination, headphones, cue, monitor mix, outputs 3-4"),
    ("track.set_format", "mono, stereo, channels, channel format, sum to mono, width"),
    ("track.toggle_arm", "record enable, rec"),
    ("click.toggle", "metronome, click track, tick, beat"),
    ("click.add_region", "metronome, click track, tick"),
    ("click.set_pattern", "metronome, subdivision, accents, click sound, eighths"),
    ("click.set_bar", "metronome, per bar, accents, silent beats, subdivision, fill, click pattern"),
    ("click.reset_bar", "metronome, per bar, click pattern, default, clear"),
    ("item.crossfade", "blend, overlap, join smoothly, fade between, dissolve"),
    ("crossfade.set_length", "crossfade length, overlap length, blend length"),
    ("crossfade.set_shape", "equal power, linear, logarithmic, crossfade curve, fade curve"),
    ("crossfade.set", "move crossfade, crossfade edges, slide crossfade"),
    ("lanes.activate", "swipe, comp, choose take, pick take, best take, play lane"),
    ("lanes.choose", "click take, choose take, pick take, play take, unmute take, glue take"),
    ("lanes.move_cut", "comp edge, cut position, slide cut, comp boundary, trim both"),
    ("lanes.set_cut_fade", "crossfade length, crossfade at cut, comp crossfade"),
    ("lanes.clean_up", "delete unused takes, remove muted items, tidy lanes, consolidate lanes, flatten lanes"),
    ("lane.move_item", "move take, drag take, take to lane, new lane, take to new lane"),
    ("lane.copy_item", "copy take, duplicate take, take to lane"),
    ("lane.rename", "name take, label take, name lane, title"),
    ("lane.move", "reorder lanes, reorder takes, lane up, lane down"),
    ("lane.audition", "solo take, listen to take, preview take, audition take, hear lane alone"),
    ("lanes.toggle", "show takes, hide takes, take lanes, playlists"),
    ("lanes.toggle_all", "show all takes, hide all takes, take lanes, playlists"),
    ("track.toggle_phase", "phase, polarity, invert, flip, ø"),
    ("track.unfreeze", "thaw, unfreeze, frozen, plug-ins back, live, freeze"),
    ("fx.add", "effect, plugin, insert, processor, utility, gain, width, mono"),
    ("fx.remove", "delete effect, delete plugin, remove insert"),
    ("fx.move", "reorder effects, drag plugin, effect order, move insert"),
    ("fx.copy", "duplicate effect, duplicate plugin, copy insert, same settings on another track"),
    ("fx.toggle_bypass", "disable effect, enable effect, bypass plugin, off"),
    ("fx.set_param", "parameter, knob, effect setting, plugin setting, automate"),
    ("send.add", "aux, bus, effect return, reverb send, route"),
    ("send.remove", "delete send, delete aux, unroute"),
    ("send.set_level", "send volume, aux level, send gain"),
    ("send.toggle_pre", "pre-fader, post-fader, pre fader, post fader, headphone mix"),
    ("send.toggle_mute", "silence send, disable send, enable send"),
    ("master.set_gain", "master volume, master fader, output level, main out"),
    ("automation.toggle", "show automation, hide automation, envelopes, lanes, a"),
    ("automation.add", "automate, envelope, new automation lane, volume automation, pan automation, parameter"),
    ("automation.remove", "delete automation lane, delete envelope"),
    ("automation.set_mode", "read, touch, latch, off, write automation, automation mode"),
    ("automation.add_point", "envelope point, breakpoint, node"),
    ("automation.set_point", "move envelope point, drag breakpoint"),
    ("automation.move_points", "move envelope points, shift breakpoints"),
    ("automation.set_bend", "curve, envelope shape, tension, fast start, fast end, slow start, slow end, bezier, swell"),
    ("automation.delete_points", "remove envelope points, erase breakpoints"),
    ("automation.write", "draw automation, record automation, envelope"),
    ("automation.clear_range", "erase automation, delete envelope points in range"),
    ("automation.move_range", "shift automation, move envelope, range"),
    ("track.hide", "conceal, declutter, unclutter, visibility"),
    ("track.show", "unhide, reveal, bring back, hidden tracks, visibility"),
    ("track.show_only", "focus, hide others, hide the rest, visibility"),
    ("track.show_all", "unhide all, reveal, hidden tracks, visibility"),
    ("set.save", "visibility set, screenset, track view, store view, layout"),
    ("set.recall", "visibility set, screenset, track view, switch, layout"),
    ("set.update", "visibility set, screenset, overwrite, store"),
    ("set.rename", "visibility set, screenset"),
    ("set.delete", "visibility set, screenset, remove"),
    ("transients.toggle", "show transients, hide transients, hits, onsets, markers, tab"),
    ("item.set_transient_sensitivity", "transient threshold, onset sensitivity, detection, hits"),
    ("item.split_at_transients", "slice at hits, cut at onsets, chop drums, beat detective, transient split"),
    ("cursor.next_transient", "tab, next hit, next onset, jump"),
    ("cursor.previous_transient", "shift tab, previous hit, previous onset, jump"),
    ("item.even_out_levels", "level match, normalize, normalise, loudness, balance, gain match, vocals"),
    ("item.toggle_reverse", "reverse, backwards, flip, reversed reverb, swell"),
];

pub(crate) fn always(_: &Session) -> bool {
    true
}

fn has_items(s: &Session) -> bool {
    !s.view().selection.items.is_empty()
}

/// Items are selected: what the actions that move, copy, cut or remove work on.
fn has_selection(s: &Session) -> bool {
    has_items(s)
}

fn has_range(s: &Session) -> bool {
    s.view().range.is_some()
}

fn has_any_range(s: &Session) -> bool {
    s.view().range.is_some() || s.view().range_off.is_some()
}

pub(crate) fn has_tracks(s: &Session) -> bool {
    !s.view().selection.tracks.is_empty()
}

/// Split works on the selected items, or on everything under the cursor when nothing is
/// selected: every lane is cut there, for an exact edge. Of each item cut, only the later
/// piece ends up selected.
fn can_split(s: &Session) -> bool {
    let (view, at) = (s.view(), s.view().cursor);
    let any_selected = !view.selection.items.is_empty();
    let tracks = s.project().tracks_flat();
    let mut items = tracks.iter().flat_map(|(t, _)| t.items());
    items.any(|i| i.can_split_at(at) && (!any_selected || view.selection.items.contains(&i.id)))
}

/// The range a level that is dragged stays in, decibels (DESIGN §7).
pub const ITEM_GAIN_DB: (f64, f64) = (-60.0, 24.0);

/// `gain` changed by `db`, each piece of a selection for itself: no further than the
/// range a single piece is dragged in. One that was set outside it by number is not
/// pulled in by a change away from it.
fn adjusted_gain(gain: f64, db: f64) -> f64 {
    let (low, high) = ITEM_GAIN_DB;
    match db >= 0.0 {
        true => (gain + db).min(high.max(gain)),
        false => (gain + db).max(low.min(gain)),
    }
}

fn split(t: &mut Txn, at: f64) -> Result<(), Error> {
    let selected: Vec<Placed> = t.selected_items();
    let from_selection = !selected.is_empty();
    let mut targets = if from_selection { selected } else { t.items() };
    targets.retain(|p| p.item.can_split_at(at));
    let chosen = targets.len();
    over_the_cut(t, &mut targets, at);
    for (n, p) in targets.into_iter().enumerate() {
        let (left, right) = p.item.split_at(at);
        if from_selection && n < chosen {
            // Only the later piece stays selected, so the next edit goes on from there.
            t.view.selection.items.remove(&left.id);
            t.view.selection.items.insert(right.id);
        }
        t.apply(Op::SetItem(left))?;
        t.apply(Op::InsertItem { lane: p.lane, item: right })?;
    }
    Ok(())
}

/// Adds to `targets`, items about to be cut at `at`, the pieces that play there in their
/// place: a piece that lies wholly inside an item that plays is heard instead of it (C-5),
/// and the later half of that item, starting inside the piece, would be heard instead of
/// the piece from the cut on. Cut there as well, the piece goes on playing: a split
/// changes nothing that is heard.
fn over_the_cut(t: &Txn, targets: &mut Vec<Placed>, at: f64) {
    const NEAR: f64 = 1e-6;
    let audio = |i: &Item| matches!(i.content, Content::Audio { .. });
    let plays = |i: &Item| !i.mute && (audio(i) || i.is_midi());
    let mut n = 0;
    while n < targets.len() {
        let under = targets[n].clone();
        n += 1;
        if !plays(&under.item) {
            continue;
        }
        let Some(track) = t.project().track(under.track) else { continue };
        for lane in &track.lanes {
            for item in &lane.items {
                let inside = item.start > under.item.start + NEAR && item.end() < under.item.end() - NEAR;
                let same_kind = audio(item) == audio(&under.item);
                if plays(item) && same_kind && inside && item.can_split_at(at) && targets.iter().all(|p| p.item.id != item.id) {
                    targets.push(Placed { track: under.track, lane: lane.id, item: item.clone() });
                }
            }
        }
    }
}

/// The rows of the track list as the window shows them: a folded folder hides what is in it,
/// and a hidden track is not there.
/// A drag counts the rows it crosses, so these are what it must count too.
struct Shown {
    order: Vec<TrackId>,
    /// The row of every track; a hidden one has the row of the folder that hides it.
    row: std::collections::BTreeMap<TrackId, usize>,
}

impl Shown {
    fn of(t: &Txn) -> Shown {
        fn walk(tracks: &[Track], view: &crate::View, hidden_in: Option<usize>, out: &mut Shown) {
            // A hidden track has no row, nor what is in it: nothing on it is selected.
            for track in tracks.iter().filter(|t| !view.hidden.contains(&t.id)) {
                let row = hidden_in.unwrap_or(out.order.len());
                if hidden_in.is_none() {
                    out.order.push(track.id);
                }
                out.row.insert(track.id, row);
                walk(&track.children, view, hidden_in.or(view.folded.contains(&track.id).then_some(row)), out);
            }
        }
        let mut shown = Shown { order: Vec::new(), row: Default::default() };
        walk(&t.project().tracks, t.view, None, &mut shown);
        shown
    }

    fn row(&self, id: TrackId) -> i64 {
        self.row[&id] as i64
    }
}

/// How far a block move of the selected items can go: the seconds and whole rows asked
/// for, held back where the first item reaches time zero or the outermost item reaches
/// the first or last row. Also the rows shown.
fn block_move(t: &Txn, items: &[Placed], args: &Args) -> (f64, i64, Shown) {
    let shown = Shown::of(t);
    let earliest = items.iter().map(|p| p.item.start).fold(f64::INFINITY, f64::min);
    // A hidden track has no row: only its items an edit group reaches are moved, in time only.
    let rows_of = items.iter().filter_map(|p| shown.row.get(&p.track)).map(|row| *row as i64);
    let (top, bottom) = rows_of.fold((i64::MAX, i64::MIN), |(a, b), row| (a.min(row), b.max(row)));
    let seconds = args.num("seconds").max(-earliest);
    let mut rows = match top <= bottom {
        true => (args.num("tracks").round() as i64).clamp(-top, shown.order.len() as i64 - 1 - bottom),
        false => 0,
    };
    rows = crate::groups::in_time_only(t, rows);
    (seconds, rows, shown)
}

/// The lane `item` goes to on the track `rows` below the one `from` is on, in the rows
/// shown: its first lane for a piece that plays, which then lands (`settle_move`), and
/// for a muted one the first lane free where it lies, a new one if none is, so that it
/// comes to lie under what plays and not over it. A folded folder's row is the folder's
/// own track.
fn lane_below(t: &mut Txn, shown: &Shown, from: TrackId, rows: i64, item: &Item) -> Result<LaneId, Error> {
    let target = shown.order[(shown.row(from) + rows) as usize];
    match item.mute {
        true => crate::takes::free_lane(t, target, item.start, item.end()),
        false => Ok(t.project().track(target).expect("the track is in the project").lanes[0].id),
    }
}

/// Moves the selection as one block: it stops when the first item reaches time zero or
/// the outermost item reaches the first or last row. An item that comes to lie over
/// something that plays lands there as a recording does (`crossfade::settle_move`).
fn move_by(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let mut items = t.selected_items();
    let placed = items.clone();
    let (seconds, rows, shown) = block_move(t, &items, args);
    if seconds == 0.0 && rows == 0 {
        return Ok(());
    }
    // What plays first: the muted pieces find their lanes under it (`lane_below`).
    items.sort_by_key(|p| p.item.mute);
    let mut moved = Vec::new();
    for p in items {
        let mut item = p.item;
        moved.push((item.id, (rows == 0).then_some((item.start, item.end()))));
        item.start += seconds;
        if rows == 0 {
            t.apply(Op::SetItem(item))?;
        } else {
            let lane = lane_below(t, &shown, p.track, rows, &item)?;
            t.apply(Op::RemoveItem(item.id))?;
            t.apply(Op::InsertItem { lane, item })?;
        }
    }
    if rows == 0 && args.flag("automation") {
        follow_items(t, &placed, seconds, false)?;
    }
    crate::crossfade::settle_move(t, &moved, args.num("crossfade_max"))
}

/// The automation of each track goes with its items, moved or copied `seconds` along it
/// (DESIGN §8): the stretches they cover, merged, the latest first when they go later, so
/// that none lands on one still to go.
fn follow_items(t: &mut Txn, items: &[Placed], seconds: f64, copy: bool) -> Result<(), Error> {
    if seconds == 0.0 {
        return Ok(());
    }
    let mut by_track: std::collections::BTreeMap<TrackId, Vec<(f64, f64)>> = Default::default();
    for p in items {
        by_track.entry(p.track).or_default().push((p.item.start, p.item.end()));
    }
    for (track, mut spans) in by_track {
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut merged: Vec<(f64, f64)> = Vec::new();
        for (start, end) in spans {
            match merged.last_mut() {
                Some(last) if start <= last.1 => last.1 = last.1.max(end),
                _ => merged.push((start, end)),
            }
        }
        if seconds > 0.0 {
            merged.reverse();
        }
        crate::automation::follow(t, track, &merged, seconds, copy)?;
    }
    Ok(())
}

/// Copies the selection as one block, moved like `item.move_by` would, and selects the
/// copies. The originals stay.
fn duplicate_to(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let items = t.selected_items();
    let (seconds, rows, shown) = block_move(t, &items, args);
    if rows == 0 && args.flag("automation") {
        follow_items(t, &items, seconds, true)?;
    }
    copy_selection(t, items, seconds, |t, p, copy| match rows {
        0 => Ok(p.lane),
        _ => lane_below(t, &shown, p.track, rows, copy),
    })
}

/// Copies `items` (the selection) `seconds` later, each onto the lane `lane` gives, and
/// selects the copies. A copy that plays lands as a recording does where it comes to lie
/// over something that plays.
fn copy_selection(
    t: &mut Txn,
    items: Vec<Placed>,
    seconds: f64,
    lane: impl Fn(&mut Txn, &Placed, &Item) -> Result<LaneId, Error>,
) -> Result<(), Error> {
    t.view.selection.items.clear();
    let mut copies = Vec::new();
    // What plays first: on another track the muted pieces find their lanes under it.
    let mut items = items;
    items.sort_by_key(|p| p.item.mute);
    for p in items {
        let mut copy = p.item.clone();
        copy.id = ItemId::new();
        copy.start += seconds;
        copies.push((copy.id, None));
        t.view.selection.items.insert(copy.id);
        let lane = lane(t, &p, &copy)?;
        t.apply(Op::InsertItem { lane, item: copy })?;
    }
    let max = t.view.crossfade_max;
    crate::crossfade::settle_move(t, &copies, max)
}

/// Whether `next` carries on exactly where `item` stops, on the timeline and in the
/// content, at the same level and with no fade between them: joining them changes
/// nothing that is heard.
fn continues(item: &Item, next: &Item) -> bool {
    const NEAR: f64 = 1e-6;
    let same_content = match (&item.content, &next.content) {
        // Pitch edits differ when one piece was tuned after a split: each keeps its own (`glue`).
        (Content::Audio { .. }, Content::Audio { .. }) => item.runs_into(&Item { pitch: item.pitch.clone(), ..next.clone() }),
        // Clicks sit on the tempo map, so equal patterns always continue each other; the
        // bars of their own each keeps are joined (`join_bars`).
        (Content::Click(a), Content::Click(b)) => a.same_but_bars(b),
        // Notes are merged when glued (`midi::join`), so any two that touch go together.
        (Content::Midi(_), Content::Midi(_)) => true,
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
    let chosen: std::collections::BTreeSet<ItemId> = selected.iter().map(|p| p.item.id).collect();
    let single = t.view.selection.items.len() == 1;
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
                // Where the two meet in the source: the end of the piece first in the source.
                if let Some(at) = item.offset().map(|o| if whole.reversed { o + item.len } else { o }) {
                    whole.pitch = whole.pitch.joined(&item.pitch, whole.warp.source(at), !whole.reversed);
                }
                join_bars(&t.project().props.tempo, whole, &item);
                crate::midi::join(&t.project().props.tempo, whole, &item);
                whole.len += item.len;
                // Reversed, the later piece plays the earlier part of the source.
                if let (true, Content::Audio { offset, .. }, Some(from)) = (whole.reversed, &mut whole.content, item.offset()) {
                    *offset = from;
                }
                whole.fade_out = item.fade_out;
                (*last, *grown) = (item.id, true);
                let items = &mut t.view.selection.items;
                if items.remove(&item.id) || (single && items.contains(&whole.id)) {
                    items.insert(whole.id);
                }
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

/// Gives the click region `whole`, about to take in `next` after it, the bars of their own
/// that each plays: its own up to where `next` starts, those of `next` from there. A
/// split gives both halves all bars, and a bar edited since is edited where it is heard.
fn join_bars(tempo: &TempoMap, whole: &mut Item, next: &Item) {
    let (Content::Click(a), Content::Click(b)) = (&mut whole.content, &next.content) else { return };
    let from = tempo.bar_at_secs(next.start).floor().max(0.0) as u32;
    let mut bars: Vec<BarClick> = a.bars.iter().filter(|bar| bar.bar < from).cloned().collect();
    bars.extend(b.bars.iter().filter(|bar| bar.bar >= from).cloned());
    a.bars = bars;
}

/// Copies the selection to directly after itself and selects the copies.
fn duplicate(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let items = t.selected_items();
    let start = items.iter().map(|p| p.item.start).fold(f64::INFINITY, f64::min);
    let end = items.iter().map(|p| p.item.end()).fold(0.0, f64::max);
    if args.flag("automation") {
        follow_items(t, &items, end - start, true)?;
    }
    copy_selection(t, items, end - start, |_, p, _| Ok(p.lane))
}

/// The `at_bar` argument as a bar counted from 0: as given, or the cursor's bar.
pub(crate) fn bar_arg(t: &Txn, args: &Args) -> Result<u32, Error> {
    let bar = args.num("at_bar");
    if bar == 0.0 {
        Ok(t.project().props.tempo.bar_at_secs(t.view.cursor).max(0.0) as u32)
    } else if bar >= 1.0 && bar.fract() == 0.0 && bar <= u32::MAX as f64 {
        Ok(bar as u32 - 1)
    } else {
        Err(Error::Refused("bars are counted in whole numbers from 1".into()))
    }
}

/// A place typed as "17" or "17.3" (or "17 3", "17:3"), as a bar and a beat in it, both
/// counted from 0.
fn bar_and_beat(typed: &str) -> Result<(u32, u32), Error> {
    let refused = || Error::Refused(format!("\"{typed}\" is not a bar or a bar.beat such as 17 or 17.3"));
    let counted = |part: &str| part.parse::<u32>().ok().filter(|n| *n >= 1).map(|n| n - 1).ok_or_else(refused);
    let parts: Vec<&str> = typed.split(['.', ':', ' ']).filter(|part| !part.is_empty()).collect();
    match parts[..] {
        [bar] => Ok((counted(bar)?, 0)),
        [bar, beat] => Ok((counted(bar)?, counted(beat)?)),
        _ => Err(refused()),
    }
}

/// Positions closer than this are the same place.
const NEAR: f64 = 1e-9;

/// What `project.set_rate` was given: a rate in Hz or kHz ("48000", "44.1", "96k"), or
/// none of its own ("files", or nothing).
fn project_rate_arg(text: &str) -> Result<Option<u32>, Error> {
    let typed = text.trim().to_lowercase();
    if typed.is_empty() || ["files", "own", "none"].contains(&typed.as_str()) {
        return Ok(None);
    }
    let number = typed.trim_end_matches("hz").trim_end_matches('k').trim().replace(',', ".");
    let hz = number.parse::<f64>().ok().map(|n| if n < 1000.0 { n * 1000.0 } else { n });
    match hz.filter(|hz| (8_000.0..=768_000.0).contains(hz)) {
        Some(hz) => Ok(Some(hz.round() as u32)),
        None => Err(Error::Refused(format!("not a sample rate: \"{text}\""))),
    }
}

/// Changes the sections of the project. Nothing happens when `change`
/// leaves them as they were.
fn edit_sections(t: &mut Txn, change: impl FnOnce(&mut Vec<Section>)) -> Result<(), Error> {
    let mut props = t.project().props.clone();
    change(&mut props.sections);
    if props == t.project().props {
        return Ok(());
    }
    t.apply(Op::SetProject { props })
}

/// The section with the given id, or, when `id` is empty, the one under the cursor: a
/// marker standing on it, else the region it is inside (the innermost of several).
fn section_target(t: &Txn, id: &str) -> Result<Section, Error> {
    let sections = &t.project().props.sections;
    if !id.is_empty() {
        let id: SectionId = id.parse().map_err(|_| Error::Refused(format!("\"{id}\" is not a section id")))?;
        return sections.iter().find(|s| s.id == id).cloned().ok_or_else(|| Error::Refused(format!("there is no section {id}")));
    }
    let at = t.view.cursor;
    let marker = sections.iter().find(|s| s.is_marker() && (s.start - at).abs() < 1e-6);
    marker
        .or(moody_model::region_at(sections, at))
        .cloned()
        .ok_or_else(|| Error::Refused("there is no section under the cursor".into()))
}

/// The start of the next section or marker after (or before) `from`.
fn section_stop_from(sections: &[Section], from: f64, forward: bool) -> Option<f64> {
    let starts = sections.iter().map(|s| s.start);
    match forward {
        true => starts.filter(|s| *s > from + 1e-6).min_by(f64::total_cmp),
        false => starts.filter(|s| *s < from - 1e-6).max_by(f64::total_cmp),
    }
}

fn section_stop(s: &Session, forward: bool) -> Option<f64> {
    let project = s.project();
    section_stop_from(&project.props.sections, s.view().cursor, forward)
}

/// Adds a section over the time range when one is set and no bar or length is given, else
/// from the start of a bar to the next edge of a section, or for a given number of bars (or
/// 8). Sections may overlap: inside one, the new one is nested in it.
fn add_section(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let by_range = if args.num("at_bar") == 0.0 && args.num("bars") == 0.0 { t.view.range } else { None };
    let (start, end) = match by_range {
        Some((start, end)) => (start, end),
        None => {
            let bar = bar_arg(t, args)?;
            let bars = args.num("bars");
            if bars < 0.0 || bars.fract() != 0.0 || bars > 10_000.0 {
                return Err(Error::Refused("a section is a whole number of bars long".into()));
            }
            let tempo = &t.project().props.tempo;
            let sections = &t.project().props.sections;
            let start = tempo.bar_start_secs(bar);
            // With no length given it fills the room there is: up to where the next region
            // starts or the one it is in ends.
            let edges = sections.iter().filter(|s| !s.is_marker()).flat_map(|s| [s.start, s.end()]);
            let next = edges.filter(|edge| *edge > start + NEAR).fold(f64::INFINITY, f64::min);
            let wanted = tempo.bar_start_secs(bar + if bars == 0.0 { 8 } else { bars as u32 });
            (start, if bars == 0.0 && next.is_finite() { next } else { wanted })
        }
    };
    let colour = match args.text("colour").trim() {
        "" => None,
        text => Some(parse_colour(text).ok_or_else(|| Error::Refused(format!("not a colour: \"{text}\"")))?),
    };
    let sections = &t.project().props.sections;
    if by_range.is_some() && start < 0.0 {
        return Err(Error::Refused("a section cannot start before the beginning".into()));
    }
    let name = match args.text("name").trim() {
        "" => format!("Section {}", sections.iter().filter(|s| !s.is_marker()).count() + 1),
        name => name.to_string(),
    };
    let mut section = Section::new(name, start, end - start);
    section.colour = colour;
    edit_sections(t, |list| list.push(section))
}

/// Changes the tempo map and, in the same step, moves every musical item of the
/// project so that it starts on the beat it started on before, and every section so
/// that its start and end stay on theirs. Lengths and source offsets stay: the audio is
/// not stretched.
pub fn retime(t: &mut Txn, change: impl FnOnce(&mut TempoMap) -> Result<(), moody_model::Error>) -> Result<(), Error> {
    let mut props = t.project().props.clone();
    let old = props.tempo.clone();
    change(&mut props.tempo).map_err(|e| Error::Refused(e.to_string()))?;
    let new = props.tempo.clone();
    if new == old {
        return Ok(());
    }
    let on_beat = |secs: f64| new.secs_at(old.beat_at(secs)).max(0.0);
    for s in &mut props.sections {
        let (start, end) = (on_beat(s.start), on_beat(s.end()));
        // As with items, what the change does not reach keeps its exact position.
        let moved = (start - s.start).abs() > NEAR || (end - s.end()).abs() > NEAR;
        if moved {
            (s.start, s.len) = (start, end - start);
        }
    }
    t.apply(Op::SetProject { props })?;
    for p in t.items().into_iter().filter(|p| p.item.timebase == Timebase::Musical || p.item.is_midi()) {
        let mut item = p.item.clone();
        let was = item.start;
        item.start = new.secs_at(old.beat_at(was)).max(0.0);
        // Notes are in beats: a MIDI item keeps the beats of its origin and its end too.
        let (start, end) = (item.start, new.secs_at(old.beat_at(was + item.len)));
        if let Content::Midi(midi) = &mut item.content {
            midi.offset = start - new.secs_at(old.beat_at(was - midi.offset));
            item.len = (end - start).max(MIN_ITEM_LEN);
        }
        // Items the change does not reach would otherwise drift by rounding errors.
        let stretched = item.is_midi() && (item.len - p.item.len).abs() > 1e-9;
        if (item.start - was).abs() > 1e-9 || stretched {
            t.apply(Op::SetItem(item))?;
        }
    }
    Ok(())
}

/// The length of an audio item's source, seconds; 0 for other items.
pub(crate) fn source_secs(t: &Txn, item: &Item) -> f64 {
    item.source().and_then(|id| t.project().source(id)).map_or(0.0, |s| s.secs())
}

/// Moves the edges of each selected item to where `edges` says, within its content.
fn trim(t: &mut Txn, args: &Args, edges: impl Fn(&Item) -> (f64, f64)) -> Result<(), Error> {
    let mut moved = Vec::new();
    for p in t.selected_items() {
        let source_secs = source_secs(t, &p.item);
        let (start, end) = edges(&p.item);
        let trimmed = p.item.trimmed(source_secs, start, end);
        if trimmed != p.item {
            moved.push((p.item.id, Some((p.item.start, p.item.end()))));
            t.apply(Op::SetItem(trimmed))?;
        }
    }
    settle(t, &moved, args.num("crossfade_max"))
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

pub(crate) fn each_track(t: &mut Txn, change: impl Fn(&mut TrackProps)) -> Result<(), Error> {
    let tracks: Vec<TrackId> = t.view.selection.tracks.iter().copied().collect();
    each_of(t, &tracks, change)
}

/// The selected tracks that can record. A click track has nothing to record: it is passed
/// over, and refused when it is all there is.
/// Selects the track under the lowest selected one, or over the highest: of the tracks
/// shown, and it stops at the last and the first. With none selected, the first or the last.
fn step_track(t: &mut Txn, down: bool) -> Result<(), Error> {
    let shown: Vec<TrackId> = t.view.visible_tracks(t.project()).iter().map(|(track, _)| track.id).collect();
    let Some(last) = shown.len().checked_sub(1) else { return Ok(()) };
    let mut selected = shown.iter().enumerate().filter(|(_, id)| t.view.selection.tracks.contains(id)).map(|(n, _)| n);
    let to = match down {
        true => selected.next_back().map_or(0, |n| (n + 1).min(last)),
        false => selected.next().map_or(last, |n| n.saturating_sub(1)),
    };
    t.view.selection.tracks = [shown[to]].into();
    Ok(())
}

fn recording_tracks(t: &Txn) -> Result<Vec<TrackId>, Error> {
    let selected: Vec<&Track> = t.view.selection.tracks.iter().filter_map(|id| t.project().track(*id)).collect();
    let tracks: Vec<TrackId> = selected.iter().filter(|track| !track.is_click()).map(|track| track.id).collect();
    match selected.iter().find(|track| track.is_click()) {
        Some(click) if tracks.is_empty() => {
            Err(Error::Refused(format!("“{}” is a click track: it has nothing to record", click.props.name)))
        }
        _ => Ok(tracks),
    }
}

fn each_of(t: &mut Txn, tracks: &[TrackId], change: impl Fn(&mut TrackProps)) -> Result<(), Error> {
    for &id in tracks {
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
pub(crate) fn toggle_tracks(t: &mut Txn, field: fn(&mut TrackProps) -> &mut bool) -> Result<(), Error> {
    let selected = t.view.selection.tracks.clone();
    let all_on = selected.iter().filter_map(|id| t.project().track(*id)).all(|track| *field(&mut track.props.clone()));
    each_track(t, |props| *field(props) = !all_on)
}

/// Where a new track goes: below the last selected one, or at the bottom.
pub(crate) fn new_track_slot(t: &Txn) -> TrackSlot {
    let flat = t.project().tracks_flat();
    let below = flat.iter().rev().map(|(track, _)| track.id).find(|id| t.view.selection.tracks.contains(id));
    match below.and_then(|id| t.project().slot_of(id)) {
        Some(slot) => TrackSlot { index: slot.index + 1, ..slot },
        None => TrackSlot { parent: Parent::Root, index: t.project().tracks.len() },
    }
}

/// Adds a track below the last selected one, or at the bottom, and selects it.
fn add_track(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let flat = t.project().tracks_flat();
    let name = match args.text("name").trim() {
        "" => format!("Track {}", flat.len() + 1),
        name => name.to_string(),
    };
    let slot = new_track_slot(t);
    let track = Track::new(name);
    t.view.selection.tracks = [track.id].into();
    t.apply(Op::InsertTrack { slot, track })
}

/// The fewest bars a new click track's region covers.
const CLICK_MIN_BARS: u32 = 64;

/// Adds a click track at the top when the project has none, with one region from the
/// start to past the end of the song; otherwise mutes or unmutes the first click track.
fn toggle_click(t: &mut Txn, _: &Args) -> Result<(), Error> {
    let existing = t.project().tracks_flat().into_iter().map(|(track, _)| track).find(|track| track.is_click());
    if let Some(track) = existing {
        let (id, mut props) = (track.id, track.props.clone());
        props.mute = !props.mute;
        return t.apply(Op::SetTrack { id, props });
    }
    let tempo = &t.project().props.tempo;
    let song = tempo.bar_at_secs(t.project().end()).ceil() as u32;
    let len = tempo.bar_start_secs(song.max(CLICK_MIN_BARS));
    let mut track = Track::new("Click");
    track.lanes[0].items.push(Item::click(ClickPattern::default(), 0.0, len));
    let slot = TrackSlot { parent: Parent::Root, index: 0 };
    t.apply(Op::InsertTrack { slot, track })
}

/// Adds a click region on the first selected track, from the start of the cursor's bar.
fn add_click_region(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let bars = args.num("bars");
    if bars < 1.0 || bars.fract() != 0.0 || bars > 10_000.0 {
        return Err(Error::Refused("a click region is a whole number of bars, at least 1".into()));
    }
    let flat = t.project().tracks_flat();
    let track = flat.iter().map(|(track, _)| *track).find(|track| t.view.selection.tracks.contains(&track.id));
    let Some(lane) = track.map(|track| track.lanes[0].id) else {
        return Err(Error::Refused("select the track to put the click on".into()));
    };
    let tempo = &t.project().props.tempo;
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
    if !t.selected_items().iter().any(|p| p.item.click_pattern().is_some()) {
        return Err(Error::Refused("none of the selected items is a click region".into()));
    }
    // The bars of their own stay: they are what the region plays otherwise.
    each_item(t, |item, _| {
        if let Content::Click(old) = &mut item.content {
            *old = ClickPattern { subdivision: subdivision as u32, accents: accents.clone(), sound, bars: old.bars.clone() };
        }
    })
}

/// Gives `bar` of the selected click regions that play it a pattern of its own, or back
/// to theirs with None (M-5). Refused when none of them plays that bar.
fn change_bar(t: &mut Txn, bar: u32, own: impl Fn(&ClickPattern) -> Result<Option<BarClick>, Error>) -> Result<(), Error> {
    let tempo = t.project().props.tempo.clone();
    let plays = |item: &Item| {
        let (first, end) = (tempo.bar_at_secs(item.start).floor(), tempo.bar_at_secs(item.end()));
        (first..end).contains(&(bar as f64))
    };
    let regions: Vec<Item> =
        t.selected_items().iter().map(|p| p.item.clone()).filter(|i| i.click_pattern().is_some() && plays(i)).collect();
    if regions.is_empty() {
        return Err(Error::Refused(format!("none of the selected click regions plays bar {}", bar + 1)));
    }
    for mut item in regions {
        if let Content::Click(pattern) = &mut item.content {
            let own = own(pattern)?;
            pattern.set_bar(bar, own);
        }
        t.apply(Op::SetItem(item))?;
    }
    Ok(())
}

/// Gives a bar of the selected click regions its own clicks per beat and levels.
fn set_click_bar(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let bar = bar_arg(t, args)?;
    let subdivision = args.num("subdivision");
    if subdivision < 0.0 || subdivision > MAX_SUBDIVISION as f64 || subdivision.fract() != 0.0 {
        return Err(Error::Refused(format!("a beat is split into a whole number of clicks, 1 to {MAX_SUBDIVISION}")));
    }
    let levels = args.text("levels").split(',').map(str::trim).filter(|a| !a.is_empty());
    let levels = levels
        .map(|a| a.parse::<f64>().ok().filter(|level| (0.0..=1.0).contains(level)))
        .collect::<Option<Vec<f64>>>()
        .ok_or_else(|| Error::Refused("levels are from 0 to 1, separated by commas".into()))?;
    let beats = t.project().props.tempo.signature_at_bar(bar).beats_per_bar;
    change_bar(t, bar, |pattern| {
        let (now, playing) = pattern.bar_levels(bar, beats);
        let sub = if subdivision == 0.0 { now } else { subdivision as u32 };
        let count = (beats * sub) as usize;
        if levels.len() > count {
            return Err(Error::Refused(format!("bar {} has {count} clicks, not {}", bar + 1, levels.len())));
        }
        // Without levels: those it plays now when the split stays, otherwise the default.
        let levels = match (levels.is_empty(), sub == now) {
            (false, _) => levels.clone(),
            (true, true) => playing,
            (true, false) => (0..count).map(|n| pattern.default_level(n, sub)).collect(),
        };
        Ok(Some(BarClick { bar, subdivision: sub, levels }))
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
    let order = t.project().tracks_flat();
    order.into_iter().map(|(track, _)| track.id).filter(|id| selected.contains(id) && !inside_selected(*id)).collect()
}

/// A copy of `track` with new ids all through; `content` keeps the items.
fn copy_track(track: &Track, content: bool) -> Track {
    let mut copy = track.clone();
    copy.id = TrackId::new();
    // Each fx gets an instance of its own.
    for slot in &mut copy.props.fx {
        slot.id = moody_model::FxId::new();
    }
    for send in &mut copy.props.sends {
        send.id = moody_model::SendId::new();
    }
    // Its lanes move its own fx and sends.
    for lane in &mut copy.automation.lanes {
        lane.id = moody_model::AutoId::new();
        match &mut lane.target {
            moody_model::AutoTarget::Param { fx, .. } => {
                let at = track.props.fx.iter().position(|s| s.id == *fx);
                if let Some(at) = at {
                    *fx = copy.props.fx[at].id;
                }
            }
            moody_model::AutoTarget::Send { send } => {
                let at = track.props.sends.iter().position(|s| s.id == *send);
                if let Some(at) = at {
                    *send = copy.props.sends[at].id;
                }
            }
            _ => {}
        }
        if !content {
            lane.points.clear();
        }
    }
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
            Parent::Root => t.project().tracks.len(),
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

/// Whether `id` is `of` or lies inside it.
fn within(t: &Txn, id: TrackId, of: TrackId) -> bool {
    let mut at = Some(id);
    while let Some(id) = at {
        if id == of {
            return true;
        }
        at = match t.project().slot_of(id) {
            Some(TrackSlot { parent: Parent::Track(up), .. }) => Some(up),
            _ => None,
        };
    }
    false
}

/// Takes the selected tracks (a child goes with its parent) out and puts them under
/// `parent` (empty is the top level), in display order, starting at `index` among the
/// tracks that stay; negative is after them all. A track cannot go into itself or into
/// anything inside it.
fn move_to(t: &mut Txn, parent: &str, index: i64) -> Result<(), Error> {
    let moving = top_selected(t);
    let parent = match parent.trim() {
        "" => Parent::Root,
        text => {
            let id: TrackId = text.parse().map_err(|_| Error::Refused(format!("not a track id: \"{text}\"")))?;
            if t.project().track(id).is_none() {
                return Err(Error::Refused(format!("there is no track {id}")));
            }
            if moving.iter().any(|m| within(t, id, *m)) {
                return Err(Error::Refused("a track cannot go into itself".into()));
            }
            Parent::Track(id)
        }
    };
    let mut taken = Vec::new();
    for id in moving.iter().rev() {
        taken.push(t.project().track(*id).expect("selected tracks exist").clone());
        t.apply(Op::RemoveTrack(*id))?;
    }
    let count = match parent {
        Parent::Root => t.project().tracks.len(),
        Parent::Track(id) => t.project().track(id).map_or(0, |track| track.children.len()),
    };
    let first = if index < 0 { count } else { (index as usize).min(count) };
    for (n, track) in taken.into_iter().rev().enumerate() {
        t.apply(Op::InsertTrack { slot: TrackSlot { parent, index: first + n }, track })?;
    }
    Ok(())
}

/// Moves each selected track out of its folder, to the place directly after the folder.
fn move_out(t: &mut Txn, _: &Args) -> Result<(), Error> {
    let mut placed: Vec<(TrackId, usize)> = Vec::new();
    for id in top_selected(t) {
        let Some(TrackSlot { parent: Parent::Track(folder), .. }) = t.project().slot_of(id) else { continue };
        let track = t.project().track(id).expect("selected tracks exist").clone();
        t.apply(Op::RemoveTrack(id))?;
        let slot = t.project().slot_of(folder).expect("a folder outlives its child's removal");
        let n = match placed.iter().position(|(f, _)| *f == folder) {
            Some(n) => n,
            None => {
                placed.push((folder, 0));
                placed.len() - 1
            }
        };
        t.apply(Op::InsertTrack { slot: TrackSlot { index: slot.index + 1 + placed[n].1, ..slot }, track })?;
        placed[n].1 += 1;
    }
    Ok(())
}

/// Folds an open folder and opens a folded one: the given track, or each selected one.
fn toggle_folded(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let ids = match args.text("track").trim() {
        "" => t.view.selection.tracks.iter().copied().collect(),
        text => vec![text.parse::<TrackId>().map_err(|_| Error::Refused(format!("not a track id: \"{text}\"")))?],
    };
    for id in ids {
        if t.project().track(id).is_some_and(|track| !track.children.is_empty()) && !t.view.folded.remove(&id) {
            t.view.folded.insert(id);
        }
    }
    Ok(())
}
