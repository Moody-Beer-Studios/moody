//! The pointer in the timeline: which zone a press goes to, following drags, letting go,
//! the cursor, and files dropped on it.

use super::{FadeTarget, Frame, Pointed, Press, Release, XZone, Zone};
use crate::app::{App, DRAW, RANGE, SELECT, SPLIT};
use eframe::egui::{self, CursorIcon, Pos2};
use moody_model::FadeShape;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Something a press may land on: whether it took the press.
type PressZone = fn(&mut App, &Frame, Pos2) -> bool;

/// Where a press goes: to the first of these that takes it, so that where zones overlap
/// the earlier one wins. A new kind of press goes in here, in its place.
const PRESS_ORDER: [PressZone; 15] = [
    // The foot of the track list, over the headers it is drawn over.
    App::press_foot,
    // The ruler: the range's markers and band, the playhead.
    App::press_ruler,
    // The lower edges of the Tempo lane's header and of the tracks' headers.
    App::press_tempo_grip_zone,
    App::press_track_grip,
    App::press_folder,
    // Automation rows, header and lane (`auto.rs`).
    App::press_automation,
    // A take row's header, else a track's.
    App::press_headers,
    App::press_range_tool,
    // Take rows and comp boundaries (`takes.rs`).
    App::press_take_zone,
    App::press_crossfade,
    App::press_item,
    App::press_comp_tooled,
    App::press_comp,
    // The Draw tool's empty MIDI item (`notes.rs`).
    App::press_draw_midi,
    App::press_empty,
];

impl App {
    /// A press at `p`, given to the first zone that takes it.
    pub(super) fn press(&mut self, f: &Frame, p: Pos2) {
        PRESS_ORDER.iter().any(|zone| zone(self, f, p));
    }

    /// A press on the lower edge of the Tempo lane's header, unless a name is being edited.
    fn press_tempo_grip_zone(&mut self, f: &Frame, p: Pos2) -> bool {
        let on = self.tempo_grip_at(f.lanes, p) && self.rename.is_none();
        if on {
            self.press_tempo_grip(p, f.now);
        }
        on
    }

    fn press_take_zone(&mut self, f: &Frame, p: Pos2) -> bool {
        self.press_takes(p, f.lanes, f.snap, f.mods)
    }

    /// Follows the pointer while the button is down: each follows only the press it is for.
    pub(super) fn drag(&mut self, f: &Frame, p: Pos2) {
        let (lanes, snap, mods) = (f.lanes, f.snap, f.mods);
        self.apply_drag(p, snap, mods.ctrl);
        self.drag_comp(p, snap);
        self.drag_crossfade(p, snap);
        self.drag_range(p, lanes, snap);
        self.drag_header(p, lanes, &f.rows);
        self.drag_grip(p);
        self.drag_tempo_grip(p);
        self.drag_takes(p, lanes, snap);
        self.drag_band(p, lanes, mods.shift || mods.command);
        self.drag_automation(p, lanes, snap, mods);
        self.drag_stretch(p, snap);
    }

    /// Lets go of the press: a click that never became a drag does what a click does, and
    /// what a drag previewed is committed.
    pub(super) fn release(&mut self, f: &Frame) {
        let now = f.now;
        let cycle = self.fade_cycle(now);
        let press = std::mem::replace(&mut self.press, Press::None);
        self.release_automation(&press, f);
        self.release_stretch(&press);
        match press {
            // A rubber band has selected what it touched as it went.
            Press::Empty { moved: true, .. } => {}
            Press::Empty { at, .. } => {
                let at = self.place_near(self.time_of(f.lanes, at.x), f.snap, &self.snap_points(false, false));
                self.act("select.none", Value::Null);
                self.act("cursor.set", json!({ "seconds": at }));
            }
            Press::Range { moved: false, click_clears: true, .. } => self.act("range.clear", Value::Null),
            Press::Range { moved: false, click_toggles: true, .. } => self.act("range.toggle", Value::Null),
            // A click on one of several selected headers selects just that one; a drag
            // takes them all, the pressed one being one of them.
            Press::Header { track, moved: false, name, .. } => self.click_header(track, name, now),
            Press::Header { moved: true, drop: None, .. } => self.header_click = None,
            Press::Header { drop: Some(drop), .. } => self.drop_headers(drop),
            // A click on a take's row places the playhead, as on empty space.
            Press::Swipe { moved: false, from, .. } => self.act("cursor.set", json!({ "seconds": from })),
            // A second click on a crossfade soon after the first cycles its shape.
            Press::Crossfade { x, moved: false, .. } => match self.crossfade_click.take() {
                Some((last, at)) if last == x.earlier && now - at < 0.5 => {
                    let shape = self.session.project().item(x.earlier).map(|found| found.item.fade_out.shape);
                    // Two shapes for a crossfade; one that came from an item's fade goes to equal-power.
                    let next = if shape == Some(FadeShape::EqualPower) { "linear" } else { "equal_power" };
                    self.act("crossfade.set_shape", json!({ "shape": next }));
                }
                _ => self.crossfade_click = Some((x.earlier, now)),
            },
            // A plain click on one of several selected items selects just that one.
            Press::Item { id, moved: false, release, .. } | Press::TakeMove { id, moved: false, release, .. } => {
                // A double click on a MIDI item opens the Editor on it.
                self.clicked_item(id, now);
                self.editor.focused = false;
                let selection = &mut self.session.view_mut().selection;
                match release {
                    Release::Only => (selection.items, selection.comps) = ([id].into(), BTreeSet::new()),
                    Release::Remove => _ = selection.items.remove(&id),
                    Release::Keep => {}
                }
            }
            // And on a comp among other selected things, just that comp.
            Press::Comp { comp, moved: false, release, .. } => {
                let selection = &mut self.session.view_mut().selection;
                match release {
                    Release::Only => (selection.comps, selection.items) = ([comp].into(), BTreeSet::new()),
                    Release::Remove => _ = selection.comps.remove(&comp),
                    Release::Keep => {}
                }
            }
            _ => {}
        }
        if let Some((target, inward, fade)) = cycle {
            let (len, shape) = (fade.len, fade.shape.next().name());
            let which = if inward { "set_fade_in" } else { "set_fade_out" };
            match target {
                FadeTarget::Item(id) => {
                    self.session.view_mut().selection.items = [id].into();
                    self.act(&format!("item.{which}"), json!({ "seconds": len, "shape": shape }));
                }
                FadeTarget::Comp(comp) => {
                    self.act(&format!("comp.{which}"), json!({ "comp": comp.to_string(), "seconds": len, "shape": shape }));
                }
            }
        }
        self.session.commit_preview();
    }

    /// A second click soon after the first on a fade's handle, or on the corner of
    /// something that has a fade there, cycles the shape of that fade: the fade to cycle,
    /// when this release is that second click.
    fn fade_cycle(&mut self, now: f64) -> Option<(FadeTarget, bool, moody_model::Fade)> {
        let fade_click = match &self.press {
            Press::Item { id, zone: zone @ (Zone::FadeIn | Zone::FadeOut), moved: false, orig, .. } => {
                let inward = *zone == Zone::FadeIn;
                Some((FadeTarget::Item(*id), inward, if inward { orig.fade_in } else { orig.fade_out }))
            }
            Press::Comp { comp, zone: zone @ (Zone::FadeIn | Zone::FadeOut), moved: false, orig, .. } => {
                let inward = *zone == Zone::FadeIn;
                Some((FadeTarget::Comp(*comp), inward, if inward { orig.fade_in } else { orig.fade_out }))
            }
            _ => None,
        };
        match (fade_click.filter(|(_, _, fade)| fade.len > 0.0), self.fade_click.take()) {
            (Some(click), Some((target, inward, at))) if (target, inward) == (click.0, click.1) && now - at < 0.5 => Some(click),
            (Some((target, inward, _)), _) => {
                self.fade_click = Some((target, inward, now));
                None
            }
            (None, _) => None,
        }
    }

    /// The cursor for what is held, or else for what the pointer is over.
    pub(super) fn set_cursor(&self, ctx: &egui::Context, f: &Frame, z: &Pointed) {
        let (lanes, over) = (f.lanes, f.over);
        // Over the body of an item in a lane row a drag would move it.
        let take_grab = matches!(self.press, Press::TakeMove { .. })
            || (self.tool == SELECT
                && matches!(self.press, Press::None)
                && over.and_then(|p| self.lane_hit(p, lanes)).is_some_and(|(_, zone)| zone == Zone::Body));
        let grip = matches!(self.press, Press::Grip { .. } | Press::TempoGrip { .. })
            || (matches!(self.press, Press::None)
                && over.is_some_and(|p| self.grip_at(lanes, p).is_some() || self.tempo_grip_at(lanes, p)));
        // On an automation lane: a point to grab, or where the Draw tool draws.
        let auto = over.filter(|p| lanes.contains(*p) && matches!(self.press, Press::None)).and_then(|p| {
            let row = self.auto_row_at(lanes, p)?;
            Some((self.tool, self.auto_point_at(&row, p).is_some(), f.mods.alt && self.auto_segment_at(&row, p).is_some()))
        });
        if matches!(self.press, Press::AutoPoints { moved: true, .. }) {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        } else if matches!(self.press, Press::AutoBend { .. }) || matches!(auto, Some((SELECT, false, true))) {
            // `⌥` on the curve between two points bends it.
            ctx.set_cursor_icon(CursorIcon::ResizeVertical);
        } else if let Some((tool, on_point, _)) = auto {
            match (tool, on_point) {
                (SELECT, true) => ctx.set_cursor_icon(CursorIcon::Grab),
                (DRAW, _) => ctx.set_cursor_icon(CursorIcon::Crosshair),
                (crate::app::ERASE, true) => ctx.set_cursor_icon(CursorIcon::PointingHand),
                _ => {}
            }
        } else if grip {
            ctx.set_cursor_icon(CursorIcon::ResizeVertical);
        } else if let Some(zone) = z.x_zone {
            ctx.set_cursor_icon(if zone == XZone::Body { CursorIcon::Grab } else { CursorIcon::ResizeHorizontal });
        } else if take_grab {
            ctx.set_cursor_icon(CursorIcon::Grab);
        } else if matches!(self.press, Press::Swipe { .. })
            || (self.tool == DRAW && over.is_some_and(|p| lanes.contains(p) && self.lane_row_at(p, lanes)))
        {
            // The hand of the Draw tool, wherever a swipe can begin.
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        } else if let Some(zone) = z.active_zone {
            ctx.set_cursor_icon(match zone {
                Zone::Body => CursorIcon::Grab,
                Zone::TrimL | Zone::TrimR => CursorIcon::ResizeHorizontal,
                Zone::FadeIn | Zone::FadeOut => CursorIcon::Crosshair,
                Zone::Gain => CursorIcon::ResizeVertical,
            });
        } else if matches!(self.press, Press::Boundary { .. })
            || ((self.tool == SELECT || self.tool == DRAW) && over.is_some_and(|p| self.boundary_at(p, lanes).is_some()))
            // An edge or a warp marker the Stretch tool would take hold of.
            || over.is_some_and(|p| self.stretch_grip(f, p))
        {
            ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
        } else if f.hits.item.is_some() && self.tool == SPLIT {
            ctx.set_cursor_icon(CursorIcon::VerticalText);
        } else if over.is_some_and(|p| self.marker_at(p, lanes).is_some())
            || (matches!(self.press, Press::Range { click_clears: false, .. }) && over.is_some_and(|p| p.y < lanes.top()))
        {
            ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
        } else if self.tool == RANGE && over.is_some_and(|p| lanes.contains(p) || (p.y < lanes.top() && p.x >= lanes.left())) {
            let on_edge = over.is_some_and(|p| self.range_anchor(p, lanes, f.snap).1);
            let grabbing = matches!(self.press, Press::Range { click_clears: false, .. });
            ctx.set_cursor_icon(if on_edge || grabbing { CursorIcon::ResizeHorizontal } else { CursorIcon::Crosshair });
        }
    }

    /// Files dropped on the timeline: in the lanes, at the time and on the track under the
    /// pointer; elsewhere, at the playhead.
    pub(super) fn import_dropped(&mut self, ui: &egui::Ui, f: &Frame) {
        for file in ui.input(|i| i.raw.dropped_files.clone()) {
            let path = file.path().to_path_buf();
            let (at, track) = match f.over.filter(|p| f.lanes.contains(*p)) {
                Some(p) => {
                    (self.place_near(self.time_of(f.lanes, p.x), f.snap, &self.snap_points(false, true)), f.track_at(self, p))
                }
                None => (self.cursor(), None),
            };
            self.import(&path, at, track);
        }
    }
}
