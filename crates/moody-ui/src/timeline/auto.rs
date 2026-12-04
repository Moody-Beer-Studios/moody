//! Automation rows in the timeline (X-7): under a track's take rows while automation is
//! shown (`A`), one row per lane with a quieter header that names it and says its value at
//! the playhead. Where a row and its points are is `AutoRowLayout`, which drawing, pressing
//! and the tests share. The Select tool picks points (`⇧` adds), drags them, and draws a
//! rubber band over them from empty space. The Draw tool adds a point with a click and
//! draws a stretch with a drag: a point on each grid line the hand passed (`⌘`: wherever
//! it went), less those a straight line between the others gives back, so that a ramp is
//! two points and a curve a handful. The Erase tool deletes the point it is on, and the
//! Range tool drags the automation inside the time range. With the Select tool `⌥` draws
//! as the Draw tool does, except on the curve between two points, which `⌥`-dragging up or
//! down bends (as a fade's handle bends a fade: the curve follows the hand) and
//! `⌥`-double-click straightens. Each gesture is an action, previewed while it lasts, and
//! one undo step.

use super::draw::{Paint, TrackRow};
use super::{Frame, Press, Release};
use crate::app::{App, DRAW, ERASE, RANGE, SELECT};
use crate::gestures::{CMD, SHIFT};
use crate::gestures::{Kind, automation as on};
use crate::takes::Row;
use crate::theme::tint;
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Stroke, pos2};
use moody_model::{AutoId, AutoLane, AutoMode, AutoPoint, TrackId, automation::thin};
use serde_json::json;

/// The actions an automation lane runs from a gesture rather than from a menu line: with
/// `menu::IN_PLACE`, how it is known that nothing is out of reach.
#[cfg(test)]
pub(crate) const AUTO_GESTURES: &[&str] = &[
    "automation.add_point",
    "automation.set_point",
    "automation.move_points",
    "automation.set_bend",
    "automation.delete_points",
    "automation.write",
];

/// How near a point a press takes it, points.
const GRAB: f32 = 6.0;
/// What the stroke of the Draw tool leaves out when it is thinned: points that lie this
/// near, in points on screen, to a straight line between the ones kept; never less than
/// `STROKE_LEAST` of the control's travel, in a row so tall that a point is less.
const STROKE_THIN: f32 = 1.5;
const STROKE_LEAST: f64 = 0.004;
/// Grid lines a stroke puts points on, at most.
const STROKE_LINES: usize = 4096;

/// Where an automation row is on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoRowLayout {
    pub track: TrackId,
    pub lane: AutoId,
    /// The row's header, left of the lanes.
    pub head: Rect,
    pub name: Rect,
    /// Where the value at the playhead is written in the header.
    pub value: Rect,
    /// The row in the lanes, as wide as they are.
    pub rect: Rect,
    /// Where values are drawn in `rect`: the least at its foot, the most at its top.
    pub plot: Rect,
}

impl AutoRowLayout {
    /// The height of a value at `pos` along the lane's control (0 to 1).
    pub fn y_of(&self, pos: f64) -> f32 {
        self.plot.bottom() - pos.clamp(0.0, 1.0) as f32 * self.plot.height()
    }

    /// Where along the lane's control a height is.
    pub fn pos_at(&self, y: f32) -> f64 {
        ((self.plot.bottom() - y) / self.plot.height().max(1.0)).clamp(0.0, 1.0) as f64
    }
}

/// Lays out automation row `n` of `row`, whose top is at `top` on screen.
fn row_layout(lanes: Rect, row: &Row, n: usize, top: f32) -> AutoRowLayout {
    let bottom = top + row.sub - 1.0;
    let right = lanes.left() - 1.0;
    let left = lanes.left() - super::HEADER_W + 32.0 + row.depth as f32 * 12.0;
    let value = Rect::from_min_max(pos2((right - 64.0).max(left), top), pos2(right - 8.0, bottom));
    AutoRowLayout {
        track: row.track,
        lane: row.autos[n],
        head: Rect::from_min_max(pos2(lanes.left() - super::HEADER_W, top), pos2(right, bottom)),
        name: Rect::from_min_max(pos2(left, top), pos2((value.left() - 4.0).max(left), bottom)),
        value,
        rect: Rect::from_min_max(pos2(lanes.left(), top), pos2(lanes.right(), bottom)),
        plot: Rect::from_min_max(pos2(lanes.left(), top + 5.0), pos2(lanes.right(), bottom - 4.0)),
    }
}

impl App {
    /// Every automation row shown, on screen, in the order of the tracks.
    pub(crate) fn auto_rows(&self, lanes: Rect) -> Vec<AutoRowLayout> {
        let mut out = Vec::new();
        for row in self.track_rows() {
            for n in 0..row.autos.len() {
                let top = lanes.top() + row.auto_top(n) - self.scroll_y;
                out.push(row_layout(lanes, &row, n, top));
            }
        }
        out
    }

    /// The automation row under `p`, header or lane, when it is on screen.
    pub(crate) fn auto_row_at(&self, lanes: Rect, p: Pos2) -> Option<AutoRowLayout> {
        if p.y < lanes.top() || p.x >= lanes.right() {
            return None;
        }
        let rows = self.track_rows();
        let (row, n) = crate::takes::auto_spot_in(&rows, p.y - lanes.top() + self.scroll_y)?;
        let top = lanes.top() + rows[row].auto_top(n) - self.scroll_y;
        Some(row_layout(lanes, &rows[row], n, top))
    }

    /// Where point `point` of `lane` is drawn in `row`.
    pub(crate) fn auto_point_pos(&self, row: &AutoRowLayout, lane: &AutoLane, point: AutoPoint) -> Pos2 {
        pos2(self.x_of(row.rect, point.t), row.y_of(lane.position(point.v)))
    }

    /// The point of the lane in `row` under `p`, the nearest when several are.
    pub(crate) fn auto_point_at(&self, row: &AutoRowLayout, p: Pos2) -> Option<usize> {
        let (_, lane) = self.auto_lane(row.lane)?;
        let near = lane.points.iter().enumerate().map(|(n, pt)| (n, (self.auto_point_pos(row, lane, *pt) - p).length()));
        near.filter(|(_, d)| *d <= GRAB).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(n, _)| n)
    }

    /// The segment of the lane in `row` whose curve is under `p`, by the point it starts
    /// at, when it can be bent: not a jump, not level, not a stepped lane's.
    pub(crate) fn auto_segment_at(&self, row: &AutoRowLayout, p: Pos2) -> Option<usize> {
        let (_, lane) = self.auto_lane(row.lane)?;
        if lane.stepped() || super::controllers::blocks(lane) {
            return None;
        }
        let t = self.time_of(row.rect, p.x);
        let n = lane.points.partition_point(|q| q.t <= t).checked_sub(1)?;
        let (a, b) = (lane.points[n], *lane.points.get(n + 1)?);
        if b.t <= a.t || a.v == b.v {
            return None;
        }
        // The curve itself, not the height at the pointer: a bent one can be steep.
        let near = (-GRAB as i32..=GRAB as i32).filter_map(|dx| {
            let x = p.x + dx as f32;
            let v = lane.value_at(self.time_of(row.rect, x))?;
            Some((pos2(x, row.y_of(lane.position(v))) - p).length())
        });
        near.fold(f32::INFINITY, f32::min).le(&GRAB).then_some(n)
    }

    /// A time and a value from where the pointer is in `row`: the time on the grid unless
    /// `snap` is off.
    fn auto_at(&self, row: &AutoRowLayout, lane: &AutoLane, p: Pos2, snap: bool) -> AutoPoint {
        let t = self.place_near(self.time_of(row.rect, p.x), snap, &self.snap_points(false, false));
        AutoPoint::new(t, lane.value(row.pos_at(p.y)))
    }

    /// A press on an automation row: its header selects the track; in the lane, what the
    /// tool does there. Whether it was one.
    pub(super) fn press_automation(&mut self, f: &Frame, p: Pos2) -> bool {
        let Some(row) = self.auto_row_at(f.lanes, p) else { return false };
        if p.x < f.lanes.left() {
            self.did(on::HEAD, Kind::Click);
            self.session.view_mut().selection.tracks = [row.track].into();
            self.track_anchor = Some(row.track);
            return true;
        }
        let hit = self.auto_point_at(&row, p);
        // The curve is a place of its own where it can be bent, though only `⌥` takes it.
        let place = match hit {
            Some(_) => on::POINT,
            None if self.auto_segment_at(&row, p).is_some() => on::SEGMENT,
            None => on::EMPTY,
        };
        // Outside the range the Range tool's press is not this row's.
        if self.tool != RANGE {
            self.press_on(place);
        }
        let Some((_, lane)) = self.auto_lane(row.lane).map(|(o, l)| (o, l.clone())) else { return true };
        match self.tool {
            SELECT => match (hit, self.auto_segment_at(&row, p).filter(|_| f.mods.alt)) {
                // `⌥` takes away what it would draw: the point goes, at the press, as with Erase.
                (Some(n), _) if f.mods.alt && !f.mods.shift => {
                    self.does(Kind::Click);
                    self.autos.points.clear();
                    self.act("automation.delete_points", json!({ "lane": row.lane.to_string(), "points": n.to_string() }));
                }
                (Some(n), _) => self.press_auto_point(row.lane, &lane, n, p, f.mods),
                (None, Some(n)) => {
                    // Up raises the curve, whichever way the segment goes.
                    let up = if lane.points[n + 1].v > lane.points[n].v { 1.0 } else { -1.0 };
                    self.press = Press::AutoBend { lane: row.lane, point: n, at: p, orig: lane.points[n].bend, up, moved: false };
                }
                // `⌥` draws, for a quick point without the Draw tool.
                (None, None) if f.mods.alt => self.press_auto_draw(&row, &lane, p, f.snap),
                (None, None) => {
                    let add = f.mods.shift || f.mods.command;
                    if !add {
                        self.autos.points.clear();
                    }
                    let base = self.autos.points.clone();
                    self.press = Press::AutoEmpty { at: p, base, add, moved: false };
                }
            },
            DRAW => self.press_auto_draw(&row, &lane, p, f.snap),
            ERASE => {
                if let Some(n) = hit {
                    self.does(Kind::Click);
                    self.autos.points.clear();
                    self.act("automation.delete_points", json!({ "lane": row.lane.to_string(), "points": n.to_string() }));
                }
            }
            RANGE => {
                let t = self.time_of(f.lanes, p.x);
                match self.session.view().range {
                    Some(range) if t >= range.0 && t <= range.1 => {
                        self.press_on(place);
                        self.press = Press::AutoRange { lane: row.lane, at: p, moved: false, from: range }
                    }
                    // Elsewhere the Range tool draws a range, as on any lane.
                    _ => return false,
                }
            }
            _ => {}
        }
        true
    }

    /// A press that draws: a point if it is let go where it is, a stroke if it is dragged.
    fn press_auto_draw(&mut self, row: &AutoRowLayout, lane: &AutoLane, p: Pos2, snap: bool) {
        let first = self.auto_at(row, lane, p, snap);
        self.press = Press::AutoDraw { lane: row.lane, at: p, stroke: vec![first], last: first.t, moved: false };
    }

    /// The points a stroke writes: on each grid line it passed, at the height it had
    /// there, or with `snap` off wherever the hand went; then without those a straight line
    /// between the others gives back.
    fn stroke_points(&self, row: &AutoRowLayout, lane: &AutoLane, stroke: &[AutoPoint], snap: bool) -> Vec<AutoPoint> {
        let (Some(first), Some(last)) = (stroke.first(), stroke.last()) else { return Vec::new() };
        let tolerance = ((STROKE_THIN / row.plot.height().max(1.0)) as f64).max(STROKE_LEAST);
        if !snap {
            return thin(lane, stroke, tolerance);
        }
        // The stroke's height at a time, along the lane's law as it is drawn.
        let height = |t: f64| {
            let n = stroke.partition_point(|q| q.t < t);
            match (n.checked_sub(1).and_then(|n| stroke.get(n)), stroke.get(n)) {
                (Some(a), Some(b)) if b.t > a.t => {
                    let (pa, pb) = (lane.position(a.v), lane.position(b.v));
                    lane.value(pa + (pb - pa) * (t - a.t) / (b.t - a.t))
                }
                (_, Some(b)) => b.v,
                (Some(a), None) => a.v,
                (None, None) => first.v,
            }
        };
        let (tempo, grid) = (self.tempo(), self.snap_grid());
        let (from, to) = (self.place(first.t, true), self.place(last.t, true));
        let mut points = vec![AutoPoint::new(from, height(from))];
        let mut t = from;
        while t < to - 1e-9 && points.len() < STROKE_LINES {
            // The next line: the grid starts again at each bar, where a step may be cut short.
            let ahead = tempo.secs_at(tempo.beat_at(t) + grid);
            let next = self.place(ahead, true);
            t = if next > t + 1e-9 { next.min(to) } else { ahead.min(to) };
            points.push(AutoPoint::new(t, height(t)));
        }
        thin(lane, &points, tolerance)
    }

    /// A press on point `n` with the Select tool: `⇧` takes it in or out of the selection
    /// at once, `⌘` after the press (it may become a drag, where `⌘` suspends snap).
    fn press_auto_point(&mut self, id: AutoId, lane: &AutoLane, n: usize, p: Pos2, mods: egui::Modifiers) {
        let mut chosen = self.auto_selected(id);
        if mods.shift {
            self.does(Kind::Click);
            if !chosen.remove(&n) {
                chosen.insert(n);
            }
            self.autos.points.insert(id, chosen);
            return;
        }
        let release = match (mods.command, chosen.contains(&n)) {
            (true, true) => Release::Remove,
            (true, false) => {
                chosen.insert(n);
                Release::Keep
            }
            (false, true) => Release::Only,
            // A point that was not selected is the selection, in every lane.
            (false, false) => {
                self.autos.points.clear();
                chosen = [n].into();
                Release::Only
            }
        };
        self.autos.points.insert(id, chosen.clone());
        let which = chosen.into_iter().collect();
        let lanes: Vec<AutoId> = self.autos.points.keys().copied().filter(|other| *other != id).collect();
        let others = lanes.into_iter().filter_map(|other| {
            let points: Vec<usize> = self.auto_selected(other).into_iter().collect();
            let orig = self.auto_lane(other)?.1.points.clone();
            (!points.is_empty()).then_some((other, points, orig))
        });
        let others = others.collect();
        self.press =
            Press::AutoPoints { lane: id, at: p, orig: lane.points.clone(), grabbed: n, which, others, moved: false, release };
    }

    /// Follows a drag on an automation row: points, a stroke of the Draw tool, or the
    /// automation of the time range.
    pub(super) fn drag_automation(&mut self, p: Pos2, lanes: Rect, snap: bool, mods: egui::Modifiers) {
        if matches!(self.press, Press::AutoEmpty { .. }) {
            return self.drag_auto_band(p, lanes);
        }
        let at = match &mut self.press {
            Press::AutoPoints { at, moved, .. }
            | Press::AutoDraw { at, moved, .. }
            | Press::AutoRange { at, moved, .. }
            | Press::AutoBend { at, moved, .. } => {
                if !*moved && (p - *at).length() < 3.0 {
                    return;
                }
                *moved = true;
                *at
            }
            _ => return,
        };
        let id = match &self.press {
            Press::AutoPoints { lane, .. }
            | Press::AutoDraw { lane, .. }
            | Press::AutoRange { lane, .. }
            | Press::AutoBend { lane, .. } => *lane,
            _ => return,
        };
        let Some(row) = self.auto_rows(lanes).into_iter().find(|r| r.lane == id) else { return };
        // As it was when the gesture began: a preview changes it.
        let Some(lane) = self.rest_lane(id) else { return };
        self.does_live(Kind::Drag, CMD | SHIFT);
        // Up and down, ⇧ held makes it finer, read every frame: what was dragged before it
        // changed stays. Time goes with the pointer.
        let rise = -self.finer.moved(p, mods.shift, crate::finer::FINE).y as f64;
        let drawn = AutoPoint::new(self.time_of(row.rect, p.x).max(0.0), lane.value(row.pos_at(p.y)));
        match &mut self.press {
            Press::AutoPoints { orig, grabbed, which, others, .. } => {
                let (orig, grabbed, which, others) = (orig.clone(), *grabbed, which.clone(), others.clone());
                let by = rise / row.plot.height().max(1.0) as f64;
                let grabbed_at = orig[grabbed];
                let t = self.place_near(grabbed_at.t + (p.x - at.x) as f64 / self.pps, snap, &self.snap_points(false, false));
                let args = match which.as_slice() {
                    // With points of other lanes: all by the same time and part of their travel.
                    _ if !others.is_empty() => {
                        let all = std::iter::once((id, which.clone()))
                            .chain(others.iter().map(|(lane, points, _)| (*lane, points.clone())));
                        json!({ "picks": App::picks_arg(all), "seconds": t - grabbed_at.t, "by": by })
                    }
                    [one] => {
                        let value = lane.value(lane.position(orig[*one].v) + by);
                        json!({ "lane": id.to_string(), "point": one, "seconds": t.max(0.0), "value": value })
                    }
                    _ => {
                        let list: Vec<String> = which.iter().map(|n| n.to_string()).collect();
                        json!({ "lane": id.to_string(), "points": list.join(","), "seconds": t - grabbed_at.t, "by": by })
                    }
                };
                let action =
                    if which.len() == 1 && others.is_empty() { "automation.set_point" } else { "automation.move_points" };
                self.preview(action, args);
            }
            Press::AutoBend { point, orig, up, .. } => {
                let by = rise / super::items::BEND_POINTS as f64;
                let bend = (*orig + *up * by).clamp(-1.0, 1.0);
                let args = json!({ "lane": id.to_string(), "point": *point, "bend": bend });
                self.preview("automation.set_bend", args);
            }
            Press::AutoDraw { stroke, last, .. } => {
                // The hand goes either way, and going back over the stroke draws it again:
                // what it has swept since it was last seen gives way to where it is.
                let (lo, hi) = (last.min(drawn.t), last.max(drawn.t));
                stroke.retain(|q| q.t <= lo || q.t >= hi);
                stroke.retain(|q| q.t != drawn.t);
                stroke.insert(stroke.partition_point(|q| q.t < drawn.t), drawn);
                *last = drawn.t;
                let stroke = stroke.clone();
                let points = self.stroke_points(&row, &lane, &stroke, snap);
                let (start, end) = (points[0].t, points[points.len() - 1].t);
                let text: Vec<String> = points.iter().map(|q| format!("{}:{}", q.t, q.v)).collect();
                if end > start {
                    let args = json!({ "lane": id.to_string(), "start": start, "end": end, "points": text.join(" ") });
                    self.preview("automation.write", args);
                } else if self.session.previewing() {
                    // Back inside one grid step: nothing is written until it leaves again.
                    self.session.cancel_preview();
                }
            }
            Press::AutoRange { from: (start, end), .. } => {
                let (start, end) = (*start, *end);
                let to = self.place_near(start + (p.x - at.x) as f64 / self.pps, snap, &self.snap_points(false, false));
                let args = json!({ "lane": id.to_string(), "seconds": to - start, "start": start, "end": end });
                self.preview("automation.move_range", args);
            }
            _ => {}
        }
    }

    /// A rubber band from a press on empty lane space: the points it holds, of every lane
    /// it crosses, are the ones selected, with those selected before when it adds.
    fn drag_auto_band(&mut self, p: Pos2, lanes: Rect) {
        let Press::AutoEmpty { at, base, add, moved } = &mut self.press else { return };
        if !*moved && (p - *at).length() < 3.0 {
            return;
        }
        *moved = true;
        let (at, mut chosen) = (*at, if *add { base.clone() } else { Default::default() });
        self.does(Kind::Drag);
        for (lane, points) in self.auto_points_in(Rect::from_two_pos(at, p.clamp(lanes.min, lanes.max)), lanes) {
            chosen.entry(lane).or_default().extend(points);
        }
        self.autos.points = chosen;
    }

    /// The lane `id` as it was before the drag being previewed.
    fn rest_lane(&self, id: AutoId) -> Option<AutoLane> {
        let project = self.rest.as_ref().filter(|_| self.session.previewing()).unwrap_or(self.session.project());
        let tracks = project.tracks_flat();
        let found = tracks.iter().find_map(|(t, _)| t.automation.lane(id));
        found.or_else(|| project.props.master.automation.lane(id)).cloned()
    }

    /// Lets go of a press on an automation row.
    pub(super) fn release_automation(&mut self, press: &Press, f: &Frame) {
        match press {
            Press::AutoEmpty { at, moved: false, .. } => {
                self.does(Kind::Click);
                let t = self.place_near(self.time_of(f.lanes, at.x), f.snap, &self.snap_points(false, false));
                self.act("cursor.set", json!({ "seconds": t }));
            }
            Press::AutoPoints { lane, grabbed, moved: false, release, .. } => {
                self.does(Kind::Click);
                let mut chosen = self.auto_selected(*lane);
                match release {
                    Release::Only => {
                        self.autos.points.clear();
                        chosen = [*grabbed].into();
                    }
                    Release::Remove => _ = chosen.remove(grabbed),
                    Release::Keep => {}
                }
                self.autos.points.insert(*lane, chosen);
            }
            // A drag of points leaves them selected where they went: they are the ones
            // that were not there before.
            Press::AutoPoints { lane, moved: true, orig, others, .. } => {
                let lanes = std::iter::once((*lane, orig)).chain(others.iter().map(|(lane, _, orig)| (*lane, orig)));
                for (lane, orig) in lanes {
                    let now = self.auto_lane(lane).map(|(_, l)| l.points.clone()).unwrap_or_default();
                    let chosen: std::collections::BTreeSet<usize> =
                        now.iter().enumerate().filter(|(_, p)| !orig.contains(p)).map(|(n, _)| n).collect();
                    if !chosen.is_empty() {
                        self.autos.points.insert(lane, chosen);
                    }
                }
            }
            // A second `⌥`-click on a segment soon after the first straightens it.
            Press::AutoBend { lane, point, moved: false, .. } => match self.autos.bend_click.take() {
                Some((last, n, at)) if (last, n) == (*lane, *point) && f.now - at < 0.5 => {
                    self.does(Kind::Double);
                    self.act("automation.set_bend", json!({ "lane": lane.to_string(), "point": point, "bend": 0.0 }));
                }
                _ => self.autos.bend_click = Some((*lane, *point, f.now)),
            },
            // A click, and a drag that never left the grid step it began in, add a point.
            Press::AutoDraw { lane, stroke, moved, last, .. } if !*moved || !self.session.previewing() => {
                if !*moved {
                    self.does(Kind::Click);
                }
                let at = stroke.iter().find(|q| q.t == *last).or(stroke.first());
                if let Some(point) = at {
                    let t = if *moved { self.place(point.t, f.snap) } else { point.t };
                    let args = json!({ "lane": lane.to_string(), "seconds": t, "value": point.v });
                    self.act("automation.add_point", args);
                }
            }
            _ => {}
        }
    }

    /// The automation rows of a track, under its take rows: a quiet header with the lane's
    /// name and its value at the playhead, the curve, its points, and while a drag holds a
    /// point or a pass writes, the value as text.
    pub(super) fn draw_auto_rows(&self, d: &Paint, t: &TrackRow) {
        let lanes = d.f.lanes;
        let place = t.place;
        let mode = t.track.automation.mode;
        for n in 0..place.autos.len() {
            let top = lanes.top() + place.auto_top(n) - self.scroll_y;
            if top + place.sub < lanes.top() || top > lanes.bottom() {
                continue;
            }
            let row = row_layout(lanes, place, n, top);
            let Some(lane) = t.track.automation.lane(row.lane) else { continue };
            self.draw_auto_head(d, &row, lane, mode);
            self.draw_auto_lane(d, t, &row, lane, mode);
        }
    }

    /// Whether a MIDI item of `track` has events of controller `kind`.
    fn items_have(&self, track: moody_model::TrackId, kind: moody_model::ControlKind) -> bool {
        let Some(track) = self.session.project().track(track) else { return false };
        let mut items = track.items().filter_map(|i| i.midi());
        items.any(|m| m.clip.controls.iter().any(|c| moody_core::of_kind(c.kind, kind)))
    }

    fn draw_auto_head(&self, d: &Paint, row: &AutoRowLayout, lane: &AutoLane, mode: AutoMode) {
        let head = &d.head_clip;
        head.rect_filled(row.head, 0.0, self.theme.panel);
        head.line_segment([row.head.left_top(), row.head.right_top()], Stroke::new(1.0, self.theme.line));
        let font = FontId::proportional(11.0);
        let ink = if mode.reads() { self.theme.dim } else { self.theme.faint };
        let named = head.with_clip_rect(row.name).text(
            pos2(row.name.left(), row.name.center().y),
            Align2::LEFT_CENTER,
            &lane.name,
            font,
            ink,
        );
        // A controller the track's items have events of too: both are sent.
        if let Some(kind) = lane.target.control()
            && self.items_have(row.track, kind)
        {
            head.with_clip_rect(row.name).text(
                pos2(named.right() + 6.0, row.name.center().y),
                Align2::LEFT_CENTER,
                "also in items",
                FontId::proportional(10.0),
                self.theme.faint,
            );
        }
        let owner = moody_model::AutoOwner::Track(row.track);
        let value = self.shown_value(owner, &lane.target);
        if let Some(v) = value {
            let ink = if self.writing(lane.id) { self.theme.accent } else { self.theme.faint };
            let text = self.auto_text(lane, v);
            head.with_clip_rect(row.value).text(
                pos2(row.value.right(), row.value.center().y),
                Align2::RIGHT_CENTER,
                text,
                FontId::proportional(10.0),
                ink,
            );
        }
    }

    fn draw_auto_lane(&self, d: &Paint, t: &TrackRow, row: &AutoRowLayout, lane: &AutoLane, mode: AutoMode) {
        let clip = &d.lane_clip;
        clip.line_segment([row.rect.left_top(), row.rect.right_top()], Stroke::new(1.0, self.theme.line));
        let colour = tint(t.colour, if mode.reads() { 0.9 } else { 0.35 }, self.theme.lane);
        let (left, right) = (row.rect.left().max(clip.clip_rect().left()), row.rect.right().min(clip.clip_rect().right()));
        if lane.points.is_empty() {
            // No points: the control's own value plays, a quiet line where it stands.
            let owner = moody_model::AutoOwner::Track(row.track);
            if let Some(v) = self.control_value(owner, &lane.target) {
                let y = row.y_of(lane.position(v));
                let mut x = left;
                while x < right {
                    clip.line_segment([pos2(x, y), pos2((x + 4.0).min(right), y)], Stroke::new(1.0, self.theme.faint));
                    x += 8.0;
                }
            }
        } else if super::controllers::blocks(lane) {
            self.draw_controller_blocks(d, row, lane, colour);
        } else {
            // The curve as it plays, and through each point exactly: a bent segment leaves
            // its point steeply, and a sample beside it would cut the corner.
            let mut line = Vec::new();
            let mut points = lane.points.iter().map(|p| self.auto_point_pos(row, lane, *p)).peekable();
            let mut x = left;
            while x <= right + 1.0 {
                while let Some(at) = points.next_if(|at| at.x <= x) {
                    if at.x >= left {
                        line.push(at);
                    }
                }
                if let Some(v) = lane.value_at(self.time_of(row.rect, x)) {
                    line.push(pos2(x, row.y_of(lane.position(v))));
                }
                x += 1.0;
            }
            clip.add(egui::Shape::line(line, Stroke::new(1.5, colour)));
        }
        // A pass being written, over the curve.
        for stretch in self.pass_points(lane.id) {
            let line: Vec<Pos2> = stretch.iter().map(|p| self.auto_point_pos(row, lane, *p)).collect();
            if line.len() > 1 {
                clip.add(egui::Shape::line(line, Stroke::new(2.0, self.theme.accent)));
            }
        }
        let chosen = self.auto_selected(lane.id);
        let hover = d.f.hover.filter(|p| row.rect.contains(*p)).and_then(|p| self.auto_point_at(row, p));
        let held = match &self.press {
            Press::AutoPoints { lane: id, grabbed, moved: true, .. } if *id == lane.id => Some(*grabbed),
            _ => None,
        };
        for (n, point) in lane.points.iter().enumerate() {
            let at = self.auto_point_pos(row, lane, *point);
            if at.x < left - 6.0 || at.x > right + 6.0 {
                continue;
            }
            let lit = chosen.contains(&n);
            let r = if hover == Some(n) { 4.0 } else { 3.0 };
            clip.circle_filled(at, r, if lit { self.theme.accent } else { self.theme.lane });
            clip.circle_stroke(at, r, Stroke::new(1.5, if lit { self.theme.accent } else { colour }));
        }
        // The value as text while a point is dragged or a stroke drawn.
        let shown = match &self.press {
            Press::AutoPoints { lane: id, moved: true, .. } if *id == lane.id => {
                held.and(d.f.hover).and_then(|p| self.nearest_point(row, lane, p))
            }
            Press::AutoDraw { lane: id, stroke, last, .. } if *id == lane.id => stroke.iter().find(|q| q.t == *last).copied(),
            _ => None,
        };
        if let Some(point) = shown {
            let at = self.auto_point_pos(row, lane, point);
            let text = self.auto_text(lane, point.v);
            let above = at.y - 8.0 > row.rect.top() + 10.0;
            let (anchor, y) = if above { (Align2::CENTER_BOTTOM, at.y - 6.0) } else { (Align2::CENTER_TOP, at.y + 6.0) };
            let font = FontId::proportional(10.0);
            let galley = clip.layout_no_wrap(text, font, self.theme.text);
            let rect = anchor.anchor_size(pos2(at.x, y), galley.size()).expand(2.0);
            clip.rect_filled(rect, 3.0, self.theme.panel);
            clip.galley(rect.min + egui::vec2(2.0, 2.0), galley, self.theme.text);
        }
    }

    /// The point of `lane` nearest the pointer in time: the one being dragged.
    fn nearest_point(&self, row: &AutoRowLayout, lane: &AutoLane, p: Pos2) -> Option<AutoPoint> {
        let t = self.time_of(row.rect, p.x);
        lane.points.iter().copied().min_by(|a, b| (a.t - t).abs().total_cmp(&(b.t - t).abs()))
    }
}
