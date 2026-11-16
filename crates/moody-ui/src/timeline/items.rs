//! Gestures on what is in a track's own row: items, comps, crossfades, and the empty lane
//! space a rubber band is drawn in.

use super::zones::comp_item;
use super::{Frame, Press, Release, XZone, Zone};
use crate::app::{App, ERASE, GLUE, MUTE, SELECT, SPLIT, STRETCH};
use eframe::egui::{Pos2, Rect};
use moody_model::{CompId, Item, ItemId};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Points of vertical drag per unit of bend.
pub(super) const BEND_POINTS: f32 = 80.0;
/// How far a fade handle must be pulled up or down before that bends the fade, so that
/// a drag that means to set the length does not bend it by accident.
const BEND_AFTER: f32 = 6.0;

/// The bend a fade handle dragged `dy` points down (up is negative) stands for, from the
/// `orig` bend it started with; `None` while the drag has not yet gone far enough up or
/// down. Once it has, it stays on, even if the pointer comes back.
fn fade_bend(bent: &mut bool, dy: f32, orig: f64) -> Option<f64> {
    *bent |= dy.abs() > BEND_AFTER;
    // Counted from where the threshold was passed, so the curve does not jump there.
    let past = dy.signum() * (dy.abs() - BEND_AFTER).max(0.0);
    bent.then(|| (orig + (-past / BEND_POINTS) as f64).clamp(-1.0, 1.0))
}

/// The arguments of a fade action: its length and, once there is one, the bend.
fn fade_args(comp: Option<&str>, seconds: f64, bend: Option<f64>) -> Value {
    let mut args = json!({ "seconds": seconds });
    if let Some(comp) = comp {
        args["comp"] = json!(comp);
    }
    if let Some(bend) = bend {
        args["bend"] = json!(bend);
    }
    args
}

impl App {
    /// A press on a crossfade with the Select tool.
    pub(super) fn press_crossfade(&mut self, f: &Frame, p: Pos2) -> bool {
        let Some((x, zone)) = f.hits.crossfade.filter(|_| self.tool == SELECT) else { return false };
        // Both items are selected, which keeps them out of the snap points and
        // is what the crossfade actions work on.
        self.session.view_mut().selection.items = [x.earlier, x.later].into();
        self.session.view_mut().selection.comps.clear();
        self.press = Press::Crossfade { x, zone, at: p, moved: false };
        true
    }

    /// A press on an item: with the Select tool it selects it and may become a drag; the
    /// other tools act on it at once.
    pub(super) fn press_item(&mut self, f: &Frame, p: Pos2) -> bool {
        let Some(hit) = &f.hits.item else { return false };
        let mods = f.mods;
        // A counterpart in an edit group is shown selected, and acts so (D-7).
        let selected = self.session.group_selection().items.contains(&hit.item);
        let only = |app: &mut App| {
            let selection = &mut app.session.view_mut().selection;
            (selection.items, selection.comps) = ([hit.item].into(), BTreeSet::new());
        };
        match self.tool {
            SELECT if mods.shift => {
                let items = &mut self.session.view_mut().selection.items;
                if !items.remove(&hit.item) {
                    items.insert(hit.item);
                }
            }
            SELECT => {
                let release = match (mods.command, selected) {
                    (true, true) => Release::Remove,
                    (true, false) => {
                        self.session.view_mut().selection.items.insert(hit.item);
                        Release::Keep
                    }
                    (false, selected) => {
                        if !selected {
                            only(self);
                        }
                        Release::Only
                    }
                };
                if let Some(found) = self.session.project().item(hit.item) {
                    self.press = Press::Item {
                        id: hit.item,
                        zone: hit.zone,
                        at: p,
                        orig: Box::new(found.item.clone()),
                        moved: false,
                        copy: mods.alt && hit.zone == Zone::Body,
                        bent: false,
                        release,
                    };
                }
            }
            SPLIT => {
                only(self);
                let at = self.place_near(self.time_of(f.lanes, p.x), f.snap, &self.snap_points(true, true));
                self.act("item.split_at", json!({ "seconds": at }));
            }
            GLUE => {
                only(self);
                self.act("item.glue", Value::Null);
            }
            ERASE => {
                only(self);
                self.act("item.delete", Value::Null);
            }
            MUTE => {
                only(self);
                self.act("item.toggle_mute", Value::Null);
            }
            STRETCH => self.press_stretch(f, p, hit.item, hit.zone),
            _ => {}
        }
        true
    }

    /// A press on a comp with a tool that works on it as a whole.
    pub(super) fn press_comp_tooled(&mut self, f: &Frame, p: Pos2) -> bool {
        let Some(hit) = &f.hits.comp_tooled else { return false };
        let selection = &mut self.session.view_mut().selection;
        (selection.comps, selection.items) = ([hit.comp.id].into(), BTreeSet::new());
        match self.tool {
            SPLIT => {
                let at = self.place_near(self.time_of(f.lanes, p.x), f.snap, &self.snap_points(true, true));
                self.act("item.split_at", json!({ "seconds": at }));
            }
            GLUE => self.act("item.glue", Value::Null),
            ERASE => self.act("item.delete", Value::Null),
            _ => self.act("item.toggle_mute", Value::Null),
        }
        true
    }

    /// A press on a comp with the Select tool, as on an item.
    pub(super) fn press_comp(&mut self, f: &Frame, p: Pos2) -> bool {
        let Some(hit) = &f.hits.comp else { return false };
        let (comp, zone) = (&hit.comp, hit.zone);
        // A comp is selected as itself, not as its takes.
        let selection = &mut self.session.view_mut().selection;
        if f.mods.shift {
            if !selection.comps.remove(&comp.id) {
                selection.comps.insert(comp.id);
            }
        } else {
            let selected = selection.comps.contains(&comp.id);
            let release = match (f.mods.command, selected) {
                (true, true) => Release::Remove,
                (true, false) => {
                    selection.comps.insert(comp.id);
                    Release::Keep
                }
                (false, selected) => {
                    if !selected {
                        (selection.comps, selection.items) = ([comp.id].into(), BTreeSet::new());
                    }
                    Release::Only
                }
            };
            let orig = Box::new(comp_item(comp));
            let rows = self.track_rows();
            self.press = Press::Comp { comp: comp.id, zone, at: p, orig, rows, moved: false, bent: false, release };
        }
        true
    }

    /// A press on empty lane space: a click, or the start of a rubber band.
    pub(super) fn press_empty(&mut self, f: &Frame, p: Pos2) -> bool {
        if !f.lanes.contains(p) {
            return false;
        }
        let selection = &self.session.view().selection;
        let base = (selection.items.clone(), selection.comps.clone());
        self.press = Press::Empty { at: p, moved: false, base };
        true
    }

    /// A drag on a crossfade as the action that sets it: the edges trim one item each,
    /// the body moves both together and no audio moves.
    pub(super) fn drag_crossfade(&mut self, p: Pos2, snap: bool) {
        let pps = self.pps;
        let Press::Crossfade { x, zone, at, moved } = &mut self.press else { return };
        if !*moved && (p - *at).length() < 3.0 {
            return;
        }
        *moved = true;
        let (x, zone, dt) = (*x, *zone, (p.x - at.x) as f64 / pps);
        let points = self.snap_points(true, true);
        let (start, end) = match zone {
            XZone::EdgeL => (self.place_near(x.start + dt, snap, &points).min(x.end), x.end),
            XZone::EdgeR => (x.start, self.place_near(x.end + dt, snap, &points).max(x.start)),
            XZone::Body => {
                let by = self.place_near(x.start + dt, snap, &points) - x.start;
                (x.start + by, x.end + by)
            }
        };
        self.preview("crossfade.set", json!({ "earlier": x.earlier.to_string(), "start": start, "end": end }));
    }

    /// Turns the drag so far into the action it stands for, and previews that.
    pub(super) fn apply_drag(&mut self, p: Pos2, snap: bool, slip: bool) {
        let (pps, lanes) = (self.pps, self.lanes);
        let Press::Item { zone, at, orig, moved, copy, bent, .. } = &mut self.press else { return };
        if !*moved && (p - *at).length() < 3.0 {
            return;
        }
        *moved = true;
        let (zone, orig, copy) = (*zone, orig.clone(), *copy);
        let dt = (p.x - at.x) as f64 / pps;
        let dy = p.y - at.y;
        let press_y = at.y;
        let bend = fade_bend(bent, dy, if zone == Zone::FadeIn { orig.fade_in.bend } else { orig.fade_out.bend });
        match zone {
            Zone::Body if slip => self.preview("item.slip_by", json!({ "seconds": dt })),
            Zone::Body => {
                let start = self.moved_start(&orig, dt, snap);
                // Rows are of different heights: the row the pointer is in, from the one it was
                // pressed in.
                let tracks = self.row_at_y(lanes, p.y) as f32 - self.row_at_y(lanes, press_y) as f32;
                let id = if copy { "item.duplicate_to" } else { "item.move_by" };
                self.preview(id, json!({ "seconds": start - orig.start, "tracks": tracks }));
            }
            Zone::TrimL => {
                let points = [self.snap_points(true, true), self.shown_transients(&orig)].concat();
                let start = self.place_near(orig.start + dt, snap, &points);
                self.preview("item.trim_by", json!({ "start": start - orig.start }));
            }
            Zone::TrimR => {
                let points = [self.snap_points(true, true), self.shown_transients(&orig)].concat();
                let end = self.place_near(orig.end() + dt, snap, &points);
                self.preview("item.trim_by", json!({ "end": end - orig.end() }));
            }
            Zone::FadeIn => self.preview("item.set_fade_in", fade_args(None, (orig.fade_in.len + dt).max(0.0), bend)),
            Zone::FadeOut => self.preview("item.set_fade_out", fade_args(None, (orig.fade_out.len - dt).max(0.0), bend)),
            // A tenth of a decibel per point.
            Zone::Gain => self.preview("item.set_gain", json!({ "db": (orig.gain_db - dy as f64 * 0.1).clamp(-60.0, 24.0) })),
        }
    }

    /// What the rubber band `band` touches, in lanes at `lanes`: items of tracks' own rows,
    /// the comps of those with takes, and the items of the lane rows shown under them.
    fn touched(&self, band: Rect, lanes: Rect) -> (BTreeSet<ItemId>, BTreeSet<CompId>) {
        let time = |x: f32| self.time_of(lanes, x);
        let (t0, t1) = (time(band.left()), time(band.right()));
        let (y0, y1) = (band.top() - lanes.top() + self.scroll_y, band.bottom() - lanes.top() + self.scroll_y);
        let over = |a: f32, len: f32| a < y1 && a + len > y0;
        let across = |i: &Item| i.start < t1 && i.end() > t0;
        let (mut items, mut comps) = (BTreeSet::new(), BTreeSet::new());
        for row in self.track_rows() {
            let Some(track) = self.session.project().track(row.track) else { continue };
            if over(row.top, row.h) {
                if track.has_takes() {
                    comps.extend(track.comps.iter().filter(|c| c.start < t1 && c.end > t0).map(|c| c.id));
                    // What the main lane plays outside the comps is an item of its own.
                    let loose = |i: &&Item| {
                        let (a, b) = (i.start.max(t0), i.end().min(t1));
                        !track.comps.iter().any(|c| c.start <= a && c.end >= b)
                    };
                    items.extend(track.lanes[0].items.iter().filter(|i| across(i)).filter(loose).map(|i| i.id));
                } else {
                    items.extend(track.lanes[0].items.iter().filter(|i| across(i)).map(|i| i.id));
                }
            }
            for (n, id) in row.lanes.iter().enumerate() {
                let Some(lane) = track.lane(*id) else { continue };
                if over(row.lane_top(n), row.sub) {
                    items.extend(lane.items.iter().filter(|i| across(i)).map(|i| i.id));
                }
            }
        }
        (items, comps)
    }

    /// Follows a drag from empty space with the Select tool: the band grows with the
    /// pointer and what it touches is selected, in addition to what was selected at the
    /// press when `add`.
    pub(super) fn drag_band(&mut self, p: Pos2, lanes: Rect, add: bool) {
        let Press::Empty { at, moved, base } = &mut self.press else { return };
        if self.tool != SELECT || (!*moved && (p - *at).length() < 3.0) {
            return;
        }
        *moved = true;
        // The anchor keeps its place in time and row when the view scrolls, also out of sight;
        // the pointer's end is where it is in the lanes.
        let (band, base) = (Rect::from_two_pos(*at, p.clamp(lanes.min, lanes.max)), base.clone());
        let (mut items, mut comps) = self.touched(band, lanes);
        if add {
            items.extend(base.0);
            comps.extend(base.1);
        }
        let selection = &mut self.session.view_mut().selection;
        (selection.items, selection.comps) = (items, comps);
    }

    /// A drag on a comp, as a preview: its body moves its takes in time (the segments ride
    /// along), its edges trim it, its corners set its fades and its top middle its level,
    /// as on an item.
    pub(super) fn drag_comp(&mut self, p: Pos2, snap: bool) {
        let pps = self.pps;
        let Press::Comp { comp, zone, at, orig, rows, moved, bent, .. } = &mut self.press else { return };
        if !*moved && (p - *at).length() < 3.0 {
            return;
        }
        *moved = true;
        let (comp, zone, orig, dt, dy) = (comp.to_string(), *zone, orig.clone(), (p.x - at.x) as f64 / pps, p.y - at.y);
        // The tracks it goes down, in the rows of the press.
        let row_at = |y: f32| {
            let y = (y - self.lanes.top() + self.scroll_y).max(0.0);
            rows.iter().position(|r| y < r.top + r.total()).unwrap_or(rows.len()) as f32
        };
        let tracks = row_at(p.y) - row_at(at.y);
        let bend = fade_bend(bent, dy, if zone == Zone::FadeIn { orig.fade_in.bend } else { orig.fade_out.bend });
        match zone {
            Zone::FadeIn => {
                let seconds = (orig.fade_in.len + dt).max(0.0);
                self.preview("comp.set_fade_in", fade_args(Some(&comp), seconds, bend));
            }
            Zone::FadeOut => {
                let seconds = (orig.fade_out.len - dt).max(0.0);
                self.preview("comp.set_fade_out", fade_args(Some(&comp), seconds, bend));
            }
            Zone::Gain => {
                let db = (orig.gain_db - dy as f64 * 0.1).clamp(-60.0, 24.0);
                self.preview("comp.set_gain", json!({ "comp": comp, "db": db }));
            }
            Zone::TrimL | Zone::TrimR => {
                let points = self.snap_points(true, true);
                let (edge, from) = if zone == Zone::TrimL { ("start", orig.start) } else { ("end", orig.end()) };
                let to = self.place_near(from + dt, snap, &points);
                self.preview("comp.trim", json!({ "comp": comp, "edge": edge, "to": to }));
            }
            // To the track of the row it is let go in, with its takes.
            Zone::Body => {
                let start = self.moved_start(&orig, dt, snap);
                self.preview("item.move_by", json!({ "seconds": start - orig.start, "tracks": tracks }));
            }
        }
    }
}
