//! Take lanes in the timeline (C-1 to C-3): how tall a track is with its takes shown, the
//! rows of its lanes under it, and the swipe, boundary and take-moving gestures. The top row of a
//! track with takes shows what plays, cut as the engine cuts it.

use crate::app::{App, DRAW, MAX_TRACK_H, MIN_TRACK_H, Rename, SELECT};
use crate::theme::tint;
use crate::timeline::{HEADER_W, Press, Release, Zone, zone_at};
use eframe::egui::{self, Align2, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use moody_model::comp::boundaries;
use moody_model::{AutoId, Item, ItemId, LaneId, Track, TrackId};
use serde_json::{Value, json};

/// What the window keeps about take lanes besides the session's view state.
#[derive(Default)]
pub(crate) struct Takes {
    /// The take name last clicked, and when: a second click soon after edits it.
    click: Option<(LaneId, f64)>,
    /// The audition the engine was last given.
    pub audition_sent: Option<LaneId>,
}

/// Where a track is in the lanes.
#[derive(Clone)]
pub(crate) struct Row {
    pub track: TrackId,
    pub depth: usize,
    /// From the top of the first track, before scrolling.
    pub top: f32,
    /// The height of the track's own row, and of each lane row under it: both follow the
    /// track's own height (`App::height_of`).
    pub h: f32,
    pub sub: f32,
    /// The lanes drawn as rows under the track's own row, main lane first; none while its
    /// takes are hidden.
    pub lanes: Vec<LaneId>,
    /// The automation lanes drawn as rows under those, while automation is shown (X-7).
    pub autos: Vec<AutoId>,
}

impl Row {
    /// The height of the track's own row and the lane rows under it.
    pub fn total(&self) -> f32 {
        self.h + (self.sub_rows() + self.autos.len()) as f32 * self.sub
    }

    /// The top of automation row `n`, from the top of the first track: under the take rows.
    pub fn auto_top(&self, n: usize) -> f32 {
        self.lane_top(self.sub_rows() + n)
    }

    /// The top of lane row `n`, from the top of the first track.
    pub fn lane_top(&self, n: usize) -> f32 {
        self.top + self.h + n as f32 * self.sub
    }

    /// How many rows are drawn under the track's own: one per lane and, below them, an
    /// empty one to drop a take on for a lane of its own. Not a lane in the model.
    pub fn sub_rows(&self) -> usize {
        if self.lanes.is_empty() { 0 } else { self.lanes.len() + 1 }
    }

    /// Whether the lane row `n` is that empty one.
    pub fn is_drop_row(&self, n: usize) -> bool {
        !self.lanes.is_empty() && n == self.lanes.len()
    }
}

/// What a height in the lanes is over: a track's own row, or one of its lane rows, the
/// empty one under them included (`Row::is_drop_row`).
pub(crate) struct Spot {
    pub row: usize,
    pub lane: Option<usize>,
}

/// The parts of the timeline a track's rows are drawn into.
pub(crate) struct Canvas<'a> {
    pub lanes: Rect,
    pub lane_clip: &'a Painter,
    pub head_clip: &'a Painter,
}

/// What is at `y` among `rows`, measured from the top of the first.
pub(crate) fn spot_in(rows: &[Row], y: f32) -> Option<Spot> {
    let y = y.max(0.0);
    let row = rows.iter().rposition(|r| r.top <= y)?;
    let r = &rows[row];
    if y >= r.top + r.total() {
        return None;
    }
    let below = y - r.top - r.h;
    // The automation rows are not lanes of takes: what is there is `auto_spot_in`'s.
    if below >= r.sub_rows() as f32 * r.sub {
        return None;
    }
    let lane = (below >= 0.0).then(|| ((below / r.sub) as usize).min(r.sub_rows().saturating_sub(1)));
    Some(Spot { row, lane })
}

/// The automation row at `y` among `rows`, measured from the top of the first: the row of
/// its track and which of its automation rows.
pub(crate) fn auto_spot_in(rows: &[Row], y: f32) -> Option<(usize, usize)> {
    let row = rows.iter().rposition(|r| r.top <= y.max(0.0))?;
    let r = &rows[row];
    let below = y - r.auto_top(0);
    let n = (below / r.sub).floor();
    (below >= 0.0 && (n as usize) < r.autos.len()).then_some((row, n as usize))
}

impl App {
    /// The height of a lane row under a track row `h` high: a little lower than the track's.
    pub(crate) fn sub_of(h: f32) -> f32 {
        (h * 0.7).round().max(14.0)
    }

    /// The height of a lane row under a track of the default height.
    pub(crate) fn sub_h(&self) -> f32 {
        Self::sub_of(self.track_h)
    }

    /// The height of the track's own row: the default, times the factor it was given by
    /// dragging its header's lower edge, kept within what a header can hold.
    pub(crate) fn height_of(&self, track: TrackId) -> f32 {
        match self.track_scale.get(&track) {
            Some(factor) => (self.track_h * factor).clamp(MIN_TRACK_H, MAX_TRACK_H),
            None => self.track_h,
        }
    }

    /// The tracks in display order, where they are and which lane rows they show.
    pub(crate) fn track_rows(&self) -> Vec<Row> {
        let view = self.session.view();
        let Some(composition) = self.session.project().composition(view.composition) else { return Vec::new() };
        let mut top = 0.0;
        let mut out = Vec::new();
        // A folded folder hides what is inside it.
        for (track, depth) in view.visible_tracks(composition) {
            let shown = track.has_takes() && view.takes_shown.contains(&track.id);
            let lanes = if shown { track.lanes.iter().map(|l| l.id).collect() } else { Vec::new() };
            let autos = match view.automation_shown {
                true => track.automation.lanes.iter().map(|l| l.id).collect(),
                false => Vec::new(),
            };
            let h = self.height_of(track.id);
            let row = Row { track: track.id, depth, top, h, sub: Self::sub_of(h), lanes, autos };
            top += row.total();
            out.push(row);
        }
        out
    }

    /// The top of the track on `row`, from the top of the first track.
    pub(crate) fn row_top(&self, row: usize) -> f32 {
        self.track_rows().get(row).map_or(self.rows_height(), |r| r.top)
    }

    /// The height of all tracks together.
    pub(crate) fn rows_height(&self) -> f32 {
        self.track_rows().last().map_or(0.0, |r| r.top + r.total())
    }

    /// What is at `y`, measured from the top of the first track. Above it is the first.
    pub(crate) fn spot(&self, y: f32) -> Option<Spot> {
        spot_in(&self.track_rows(), y)
    }

    /// The name and the mute and audition buttons of a lane row whose top is at `top`.
    fn take_header(&self, lanes: Rect, top: f32, row: &Row) -> (Rect, [Rect; 2]) {
        let (bottom, right, depth) = (top + row.sub - 1.0, lanes.left() - 1.0, row.depth);
        let cy = (top + bottom) * 0.5;
        let size = vec2(18.0, (row.sub - 6.0).clamp(8.0, 14.0));
        let buttons = [1.0, 0.0].map(|n: f32| Rect::from_center_size(pos2(right - 18.0 - n * 22.0, cy), size));
        let left = lanes.left() - HEADER_W + 32.0 + depth as f32 * 12.0;
        (Rect::from_min_max(pos2(left, top), pos2((buttons[0].left() - 4.0).max(left), bottom)), buttons)
    }

    /// Where the name of the lane `id` is drawn, when its row is shown.
    pub(crate) fn take_name_rect(&self, lanes: Rect, id: LaneId) -> Option<Rect> {
        let rows = self.track_rows();
        let (row, n) = rows.iter().find_map(|r| r.lanes.iter().position(|l| *l == id).map(|n| (r, n)))?;
        let top = lanes.top() + row.lane_top(n) - self.scroll_y;
        Some(self.take_header(lanes, top, row).0)
    }

    /// The comp boundary under `p` in the row of a track with takes.
    pub(crate) fn boundary_at(&self, p: Pos2, lanes: Rect) -> Option<(TrackId, f64)> {
        let spot = self.spot(p.y - lanes.top() + self.scroll_y).filter(|s| s.lane.is_none() && lanes.contains(p))?;
        let id = self.track_rows().get(spot.row)?.track;
        let track = self.session.project().track(id).filter(|t| t.has_takes())?;
        let x = |t: f64| self.x_of(lanes, t);
        let near = handles(track).into_iter().filter(|b| (x(*b) - p.x).abs() <= 4.0);
        near.min_by(|a, b| (x(*a) - p.x).abs().total_cmp(&(x(*b) - p.x).abs())).map(|at| (id, at))
    }

    /// The zone of an item in a lane row that `p` is in, as on a track's own row: an edge
    /// trims, the top corners fade, the top middle sets the gain. The rest of the item is
    /// the comp swipe, not a zone, so it has none.
    pub(crate) fn lane_zone_at(&self, p: Pos2, lanes: Rect) -> Option<(ItemId, Zone)> {
        self.lane_hit(p, lanes).filter(|(_, zone)| *zone != Zone::Body)
    }

    /// The item in a lane row that `p` is over, and the zone of it.
    pub(crate) fn lane_hit(&self, p: Pos2, lanes: Rect) -> Option<(ItemId, Zone)> {
        let Spot { row, lane: Some(n) } = self.spot(p.y - lanes.top() + self.scroll_y).filter(|_| lanes.contains(p))? else {
            return None;
        };
        let row = &self.track_rows()[row];
        let track = self.session.project().track(row.track)?;
        let lane = track.lane(*row.lanes.get(n)?)?;
        let t = self.time_of(lanes, p.x);
        let item = lane.items.iter().rfind(|i| t >= i.start && t < i.end())?;
        let (x, w) = (((t - item.start) * self.pps) as f32, (item.len * self.pps) as f32);
        // The item is drawn from 2 points under the top of its row, 5 short of it.
        let top = row.lane_top(n) + 2.0;
        let y = p.y - lanes.top() + self.scroll_y - top;
        Some((item.id, zone_at(x, y, w, row.sub - 5.0)))
    }

    /// A press in the header column on a track's disclosure control or on the header of
    /// a lane row. Returns whether it was one; then it goes no further.
    pub(crate) fn press_take_header(&mut self, p: Pos2, lanes: Rect, now: f64) -> bool {
        let Some(spot) = self.spot(p.y - lanes.top() + self.scroll_y) else { return false };
        let rows = self.track_rows();
        let row = &rows[spot.row];
        let y0 = lanes.top() + row.top - self.scroll_y;
        let Some(track) = self.session.project().track(row.track) else { return false };
        let Some(n) = spot.lane else {
            if !self.header_layout(lanes, row).takes.is_some_and(|r| r.contains(p)) {
                return false;
            }
            self.session.view_mut().selection.tracks = [row.track].into();
            self.act("takes.toggle", Value::Null);
            return true;
        };
        // Nothing is on the empty row's header.
        let Some(&lane) = row.lanes.get(n) else { return true };
        let name = track.lane(lane).map(|l| l.name.clone()).unwrap_or_default();
        let top = y0 + row.h + n as f32 * row.sub;
        let (name_rect, [mute, audition]) = self.take_header(lanes, top, row);
        let args = json!({ "lane": lane.to_string() });
        if mute.contains(p) {
            self.act("take.toggle_mute", args);
        } else if audition.contains(p) {
            self.act("take.audition", args);
        } else if n > 0 && name_rect.contains(p) {
            // A second click on the name soon after the first edits it, as for tracks.
            match self.takes.click.take() {
                Some((last, at)) if last == lane && now - at < 0.5 => {
                    self.rename =
                        Some(Rename { track: row.track, text: crate::field::TextField::selected(name), lane: Some(lane) });
                }
                _ => self.takes.click = Some((lane, now)),
            }
        }
        true
    }

    /// Whether `p` is over the row of a lane, where the Draw tool swipes: not the empty row
    /// under them.
    pub(crate) fn lane_row_at(&self, p: Pos2, lanes: Rect) -> bool {
        let Some(Spot { row, lane: Some(n) }) = self.spot(p.y - lanes.top() + self.scroll_y) else { return false };
        !self.track_rows()[row].is_drop_row(n)
    }

    /// A press in the lanes that belongs to takes. On a comp boundary it grabs it. With
    /// the Draw tool a press on a lane row begins a swipe. With the Select tool the items
    /// in lane rows are worked as on any track: a zone trims, fades or sets the gain, the
    /// body picks the item up to move it. Returns whether it was one of these.
    pub(crate) fn press_takes(&mut self, p: Pos2, lanes: Rect, snap: bool, mods: egui::Modifiers) -> bool {
        if !(self.tool == SELECT || self.tool == DRAW) || !lanes.contains(p) {
            return false;
        }
        if let Some((track, at)) = self.boundary_at(p, lanes) {
            self.press = Press::Boundary { track, at, grab: p, moved: false };
            return true;
        }
        if self.tool == DRAW {
            let Some(Spot { row, lane: Some(n) }) = self.spot(p.y - lanes.top() + self.scroll_y) else { return false };
            // A swipe on the empty row has no lane to give the range to, and starts nothing.
            let Some(&lane) = self.track_rows()[row].lanes.get(n) else { return true };
            let at = self.time_of(lanes, p.x);
            let from = self.place_near(at, snap, &self.snap_points(false, false));
            self.press = Press::Swipe { lane, from, at: p, moved: false };
            return true;
        }
        let zone = self.lane_zone_at(p, lanes);
        let Some((id, _)) = zone.or_else(|| self.lane_hit(p, lanes)) else { return false };
        let Some(found) = self.session.project().item(id) else { return false };
        let (track, orig) = (found.track.id, Box::new(found.item.clone()));
        let selection = &mut self.session.view_mut().selection;
        // `⇧` takes a take in or out at once; `⌘` does after the press, since it may become
        // a drag, in which `⌘` suspends snap.
        if mods.shift && !mods.command {
            if !selection.items.remove(&id) {
                selection.items.insert(id);
            }
            return true;
        }
        let release = match (mods.command, selection.items.contains(&id)) {
            (true, true) => Release::Remove,
            (true, false) => {
                selection.items.insert(id);
                Release::Keep
            }
            (false, _) => {
                (selection.items, selection.comps) = ([id].into(), Default::default());
                Release::Only
            }
        };
        self.press = match zone {
            // Worked as on any track: a trim leaves the audio where it is, as far as its
            // source reaches. The comp keeps to the item: a boundary on the edge follows it.
            Some((_, zone)) => Press::Item { id, zone, at: p, orig, moved: false, copy: false, bent: false, release },
            None => Press::TakeMove {
                id,
                track,
                rows: self.track_rows(),
                at: p,
                orig,
                moved: false,
                free: false,
                copy: mods.alt,
                release,
            },
        };
        true
    }

    /// A swipe in progress assigns the range swept so far to its lane; a boundary being
    /// dragged follows the pointer; an item being moved goes to the lane row under it.
    /// All as previews, so the gesture is one undo step.
    pub(crate) fn drag_takes(&mut self, p: Pos2, lanes: Rect, snap: bool) {
        let (from_x, moving) = match &mut self.press {
            Press::Swipe { at, moved, .. } | Press::Boundary { grab: at, moved, .. } | Press::TakeMove { at, moved, .. } => {
                if !*moved && (p - *at).length() < 3.0 {
                    return;
                }
                *moved = true;
                (at.x, true)
            }
            _ => (0.0, false),
        };
        if !moving {
            return;
        }
        let points = self.snap_points(false, false);
        match self.press {
            Press::Swipe { lane, from, .. } => {
                let t = self.place_near(self.time_of(lanes, p.x), snap, &points);
                if (t - from).abs() < 1e-6 {
                    self.session.cancel_preview();
                } else {
                    self.preview("comp.assign", json!({ "lane": lane.to_string(), "start": t.min(from), "end": t.max(from) }));
                }
            }
            Press::Boundary { track, at, .. } => {
                let to = self.place_near(at + (p.x - from_x) as f64 / self.pps, snap, &points);
                self.preview("comp.move_boundary", json!({ "track": track.to_string(), "at": at, "to": to }));
            }
            Press::TakeMove { .. } => self.drag_take_item(p, lanes, from_x, snap),
            _ => {}
        }
    }

    /// A drag of an item in a lane row: to the lane row the pointer is level with, the empty
    /// one under them making a lane of its own, and in time only once it has gone `FREE`
    /// points sideways, so that a change of lane keeps the take in time. Over another track
    /// it goes there: to a lane row of its takes, or to its main lane from its own row. With
    /// `⌥` it is copied instead and the original stays. The rows are those of the press: a
    /// preview adds and takes away lanes, which must not move what the pointer is over.
    fn drag_take_item(&mut self, p: Pos2, lanes: Rect, from_x: f32, snap: bool) {
        const FREE: f32 = 8.0;
        let Press::TakeMove { id, track, rows, orig, free, copy, .. } = &mut self.press else { return };
        *free |= (p.x - from_x).abs() > FREE;
        let (id, track, rows, orig, free, copy) = (*id, *track, rows.clone(), orig.clone(), *free, *copy);
        let y = p.y - lanes.top() + self.scroll_y;
        let Some(own) = rows.iter().find(|r| r.track == track) else { return };
        let over = spot_in(&rows, y).map(|spot| &rows[spot.row]).filter(|r| r.track != track);
        let row = over.unwrap_or(own);
        let below = y - row.top - row.h;
        let n = (below / row.sub).floor().max(0.0) as usize;
        let main = self.session.project().track(row.track).map(|t| t.lanes[0].id);
        let lane = match (row.lanes.get(n), below < 0.0 || row.lanes.is_empty()) {
            (_, true) if over.is_some() => main.map_or("new".to_string(), |m| m.to_string()),
            (Some(l), _) => l.to_string(),
            _ => "new".to_string(),
        };
        let seconds = match free {
            true => self.moved_start(&orig, (p.x - from_x) as f64 / self.pps, snap) - orig.start,
            false => 0.0,
        };
        let action = if copy { "take.copy_item" } else { "take.move_item" };
        self.preview(action, json!({ "item": id.to_string(), "lane": lane, "seconds": seconds, "track": row.track.to_string() }));
    }

    /// The comp boundaries in a track's own row, a thin line each: faint until the pointer
    /// is on their comp, and lit on the one it is on or holds.
    pub(crate) fn draw_boundaries(&self, c: &Canvas, track: &Track, y0: f32, hover: Option<Pos2>) {
        let lit = hover.and_then(|p| self.boundary_at(p, c.lanes)).filter(|(id, _)| *id == track.id).map(|(_, at)| at);
        // The held one follows the drag, so it is known by the pointer, not by where it was.
        let held = matches!(self.press, Press::Boundary { track: id, .. } if id == track.id);
        let lit = lit.or_else(|| {
            let t = hover.filter(|_| held).map(|p| self.time_of(c.lanes, p.x))?;
            handles(track).into_iter().min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs()))
        });
        let height = self.height_of(track.id);
        let row = Rect::from_min_max(pos2(c.lanes.left(), y0), pos2(c.lanes.right(), y0 + height));
        let pointed = hover.filter(|p| row.contains(*p)).map(|p| self.time_of(c.lanes, p.x));
        for at in handles(track) {
            let x = self.x_of(c.lanes, at);
            let hot = lit == Some(at);
            let near =
                pointed.is_some_and(|t| track.comps.iter().any(|c| c.start <= at && at <= c.end && c.start <= t && t < c.end));
            let colour = match (hot, near || held) {
                (true, _) => self.theme.accent,
                (false, true) => self.theme.dim,
                (false, false) => self.theme.dim.gamma_multiply(0.35),
            };
            c.lane_clip.line_segment([pos2(x, y0 + 2.0), pos2(x, y0 + height - 3.0)], Stroke::new(1.0, colour));
        }
    }

    /// The disclosure control of a track with takes: a triangle, with how many takes
    /// there are while they are hidden.
    pub(crate) fn draw_disclosure(&self, c: &Canvas, track: &Track, row: &Row, at: Option<Rect>) {
        let Some(r) = at else { return };
        let (cx, cy) = (r.left() + 5.0, r.center().y);
        let shown = !row.lanes.is_empty();
        let points = match shown {
            true => vec![pos2(cx - 4.0, cy - 2.5), pos2(cx + 4.0, cy - 2.5), pos2(cx, cy + 3.0)],
            false => vec![pos2(cx - 2.5, cy - 4.0), pos2(cx + 3.0, cy), pos2(cx - 2.5, cy + 4.0)],
        };
        c.head_clip.add(Shape::convex_polygon(points, self.theme.dim, Stroke::NONE));
        if !shown {
            let badge = Rect::from_min_size(pos2(r.left() + 12.0, r.top()), vec2(18.0, r.height()));
            c.head_clip.rect_filled(badge, 6.0, self.theme.line);
            let count = format!("{}", track.lanes.len() - 1);
            c.head_clip.text(badge.center(), Align2::CENTER_CENTER, count, FontId::proportional(9.0), self.theme.text);
        }
    }

    /// The rows of a track's lanes under its own: each lane's items, at full strength
    /// where the comp plays them and dimmed elsewhere, and a header with the lane's name,
    /// a mute and an audition button. An item under the pointer or being dragged is left in
    /// `hot` for its zone to light up; `zoned` is the one whose zone the pointer is over.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_take_rows(
        &self,
        c: &Canvas,
        mesh: &mut Mesh,
        hot: &mut Option<(Rect, Item)>,
        zoned: Option<ItemId>,
        track: &Track,
        row: &Row,
        y0: f32,
        colour: [u8; 3],
    ) -> Vec<(Rect, f32)> {
        let mut outlines = Vec::new();
        let regions = track.regions();
        // What the comp plays of its MIDI: those notes are drawn at full strength (C-7).
        let played = self.played_for_drawing(track);
        // With what the edit groups reach (D-7).
        let selected = self.session.group_selection();
        let audition = self.session.view().audition;
        let sub_h = row.sub;
        let to_x = |t: f64| self.x_of(c.lanes, t);
        let (t_left, t_right) = (self.scroll_t, self.scroll_t + c.lanes.width() as f64 / self.pps);
        for (n, id) in row.lanes.iter().enumerate() {
            let Some(lane) = track.lane(*id) else { continue };
            let top = y0 + row.h + n as f32 * sub_h;
            let bottom = top + sub_h;
            if bottom < c.lanes.top() || top > c.lanes.bottom() {
                continue;
            }
            let (left, right) = (c.lanes.left(), c.lanes.right());
            c.lane_clip.line_segment([pos2(left, top), pos2(right, top)], Stroke::new(1.0, self.theme.line));
            let head = Rect::from_min_max(pos2(left - HEADER_W, top), pos2(left - 1.0, bottom - 1.0));
            c.head_clip.rect_filled(head, 0.0, self.theme.panel);
            c.head_clip.line_segment([pos2(head.left(), top), pos2(head.right(), top)], Stroke::new(1.0, self.theme.line));
            let (name_rect, buttons) = self.take_header(c.lanes, top, row);
            match self.rename.as_ref().filter(|r| r.lane == Some(lane.id)) {
                Some(rename) => {
                    let field = name_rect.shrink2(vec2(0.0, 2.0));
                    c.head_clip.rect_filled(field, 3.0, self.theme.bg);
                    c.head_clip.rect_stroke(field, 3.0, Stroke::new(1.0, self.theme.accent), StrokeKind::Inside);
                    rename.text.paint(
                        &c.head_clip.with_clip_rect(field),
                        pos2(field.left() + 4.0, field.center().y),
                        FontId::proportional(11.0),
                        self.theme.text,
                        self.theme.accent,
                        self.theme.selection(),
                    );
                }
                None => {
                    let name = if n == 0 { "Main" } else { lane.name.as_str() };
                    let ink = if lane.mute { self.theme.faint } else { self.theme.dim };
                    c.head_clip.with_clip_rect(name_rect).text(
                        pos2(name_rect.left(), name_rect.center().y),
                        Align2::LEFT_CENTER,
                        name,
                        FontId::proportional(11.0),
                        ink,
                    );
                }
            }
            let states = [("M", lane.mute, self.theme.muted), ("A", audition == Some(lane.id), self.theme.solo)];
            for (button, (label, on, lit)) in buttons.into_iter().zip(states) {
                c.head_clip.rect_filled(button, 3.0, if on { lit } else { self.theme.line });
                let ink = if on { self.theme.bg } else { self.theme.dim };
                c.head_clip.text(button.center(), Align2::CENTER_CENTER, label, FontId::proportional(9.0), ink);
            }

            let strength = if lane.mute { 0.5 } else { 1.0 };
            for item in lane.items.iter().filter(|i| i.end() > t_left && i.start < t_right) {
                let (x0, x1) = (to_x(item.start), to_x(item.end()));
                let r = Rect::from_min_max(pos2(x0, top + 2.0), pos2(x1 - 1.0, bottom - 3.0));
                let span = (x0.max(left).floor(), (x1 - 1.0).min(right));
                c.lane_clip.rect_filled(r, 3.0, tint(colour, 0.10 * strength, self.theme.lane));
                if zoned == Some(item.id) || matches!(&self.press, Press::Item { id, .. } if *id == item.id) {
                    *hot = Some((r, item.clone()));
                }
                self.draw_wave(mesh, item, None, r, span, self.theme.wave(tint(colour, 0.35 * strength, self.theme.lane)));
                for region in regions.iter().filter(|g| g.lane == lane.id) {
                    let (a, b) = (item.start.max(region.start), item.end().min(region.end));
                    if b <= a {
                        continue;
                    }
                    let (xa, xb) = (to_x(a).max(r.left()), to_x(b).min(r.right()));
                    c.lane_clip.rect_filled(
                        Rect::from_min_max(pos2(xa, r.top()), pos2(xb, r.bottom())),
                        3.0,
                        tint(colour, 0.24 * strength, self.theme.lane),
                    );
                    // A MIDI take's played notes are drawn below, each as a whole.
                    if played.is_some() && item.is_midi() && !lane.mute && !item.mute {
                        continue;
                    }
                    let span = (xa.max(span.0).floor(), xb.min(span.1));
                    self.draw_wave(mesh, item, None, r, span, self.theme.wave(tint(colour, strength, self.theme.lane)));
                }
                if let Some(played) = played.as_ref().filter(|_| item.is_midi() && !lane.mute && !item.mute) {
                    // From where the take has the note to where it ends in the comp: one a
                    // boundary picked up begins before the heard range, one it cut ends on
                    // it, and one that is not played stays dim.
                    let notes = played.notes.iter().filter(|n| n.item == item.id).map(|n| (n.from, n.off, n.note));
                    self.draw_note_bars(mesh, item, r, span, self.theme.wave(tint(colour, strength, self.theme.lane)), notes);
                }
                self.draw_transients(mesh, item, r, span);
                // For the caller to draw after the waveforms, which would otherwise cover it.
                if selected.items.contains(&item.id) {
                    outlines.push((r, 3.0));
                }
            }
        }
        self.draw_drop_row(c, row, y0);
        outlines
    }
}

impl App {
    /// The empty row under a track's lanes, where a take dropped gets a lane of its own:
    /// the background only, fainter than a lane, with a quiet hint in its header.
    fn draw_drop_row(&self, c: &Canvas, row: &Row, y0: f32) {
        if row.lanes.is_empty() {
            return;
        }
        let top = y0 + row.h + row.lanes.len() as f32 * row.sub;
        let bottom = top + row.sub;
        if bottom < c.lanes.top() || top > c.lanes.bottom() {
            return;
        }
        let (left, right) = (c.lanes.left(), c.lanes.right());
        c.lane_clip.line_segment([pos2(left, top), pos2(right, top)], Stroke::new(1.0, self.theme.line));
        let head = Rect::from_min_max(pos2(left - HEADER_W, top), pos2(left - 1.0, bottom - 1.0));
        c.head_clip.rect_filled(head, 0.0, self.theme.bg);
        c.head_clip.line_segment([pos2(head.left(), top), pos2(head.right(), top)], Stroke::new(1.0, self.theme.line));
        let (name, _) = self.take_header(c.lanes, top, row);
        let text = pos2(name.left(), name.center().y);
        c.head_clip.with_clip_rect(name).text(
            text,
            Align2::LEFT_CENTER,
            "New take",
            FontId::proportional(11.0),
            self.theme.faint,
        );
    }
}

/// The comp boundaries of `track` that have a handle: not those at the start or end of a
/// comp, where trimming the comp does the job (`comp.trim`).
fn handles(track: &Track) -> Vec<f64> {
    let on_edge = |at: f64| track.comps.iter().any(|c| (c.start - at).abs() < 1e-6 || (c.end - at).abs() < 1e-6);
    boundaries(&track.comp).into_iter().filter(|at| !on_edge(*at)).collect()
}
