//! Undo and redo, the cursor, the range and the selection.

use super::*;

pub(super) fn actions() -> Vec<ActionDef> {
    vec![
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
            id: "edit.undo_steps",
            title: "Undo several steps",
            also: "",
            contexts: GLOBAL,
            params: STEPS,
            enabled: |s| s.undo_title().is_some(),
            run: Run::Direct(|s, a| {
                let steps = a.num("steps").max(1.0) as usize;
                let done = (0..steps).take_while(|_| s.undo()).count();
                (done > 0).then_some(()).ok_or(Error::Disabled("edit.undo_steps"))
            }),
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
    ]
}
