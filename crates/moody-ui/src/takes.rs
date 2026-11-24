//! Lanes in the timeline (C-1, C-2): how tall a track is with its lanes shown, the rows of
//! its lanes under it, and the swipe, click and take-moving gestures. The top row of a
//! track with takes shows what plays, as the engine plays it.

use crate::app::{App, DRAW, MAX_TRACK_H, MIN_TRACK_H, Rename, SELECT};
use crate::gestures::{CMD, CTRL};
use crate::gestures::{Kind, Place, takes as on};
use crate::theme::tint;
use crate::timeline::{HEADER_W, Press, Release, Zone, zone_at};
use eframe::egui::{self, Align2, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use moody_model::{AutoId, Item, ItemId, LaneId, Track, TrackId};
use serde_json::{Value, json};

/// What the window keeps about lanes besides the session's view state.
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
    /// The lanes drawn as rows under the track's own row; none while they are hidden.
    /// During a drag they are the lanes of before it, with those it added after them: a
    /// lane the drag leaves empty keeps its row until the drag is let go, so that no row
    /// moves under the pointer (DESIGN §7).
    pub lanes: Vec<LaneId>,
    /// Whether the empty row is drawn under them: not while a drag has put a lane in its
    /// place.
    pub spare: bool,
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
        if self.lanes.is_empty() { 0 } else { self.lanes.len() + self.spare as usize }
    }

    /// Whether the lane row `n` is that empty one.
    pub fn is_drop_row(&self, n: usize) -> bool {
        self.spare && !self.lanes.is_empty() && n == self.lanes.len()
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

/// The place of the gesture table that a zone of a take is: what is not a zone is its body.
fn take_place(zone: Option<Zone>) -> Place {
    match zone {
        None | Some(Zone::Body) => on::TAKE_BODY,
        Some(Zone::TrimL | Zone::TrimR) => on::TAKE_EDGE,
        Some(Zone::FadeIn | Zone::FadeOut) => on::TAKE_FADE,
        Some(Zone::Gain) => on::TAKE_GAIN,
    }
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
        let project = self.session.project();
        // The tracks as they were before the drag in progress, if one changes the project.
        let rest = self.rest.as_ref().filter(|_| self.session.previewing());
        let mut top = 0.0;
        let mut out = Vec::new();
        // A folded folder hides what is inside it.
        for (track, depth) in view.visible_tracks(project) {
            let was = rest.and_then(|rest| rest.track(track.id)).unwrap_or(track);
            let shown = was.has_takes() && view.takes_shown.contains(&track.id);
            let mut lanes: Vec<LaneId> = if shown { was.lanes.iter().map(|l| l.id).collect() } else { Vec::new() };
            let before = lanes.len();
            if shown {
                lanes.extend(track.lanes.iter().map(|l| l.id).filter(|id| was.lane(*id).is_none()));
            }
            let spare = lanes.len() == before;
            let autos = match view.automation_shown {
                true => track.automation.lanes.iter().map(|l| l.id).collect(),
                false => Vec::new(),
            };
            let h = self.height_of(track.id);
            let row = Row { track: track.id, depth, top, h, sub: Self::sub_of(h), lanes, spare, autos };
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

    /// The colours the lanes of a track of `colour` are told apart by: the track colours
    /// but the one nearest its own, so that no lane is taken for the track.
    fn lane_palette(&self, colour: [u8; 3]) -> Vec<[u8; 3]> {
        let far = |c: &[u8; 3]| (0..3).map(|n| (c[n] as i32 - colour[n] as i32).pow(2)).sum::<i32>();
        let mut palette = self.theme.tracks.clone();
        if palette.len() > 1 {
            let nearest = (0..palette.len()).min_by_key(|n| far(&palette[*n])).expect("it is not empty");
            palette.remove(nearest);
        }
        palette
    }

    /// The colour of the lane `id` of `track`, whose own colour is `colour` (`Lane::colour`).
    pub(crate) fn lane_colour(&self, track: &Track, colour: [u8; 3], id: LaneId) -> [u8; 3] {
        let palette = self.lane_palette(colour);
        let index = track.lanes.iter().position(|l| l.id == id).unwrap_or(0);
        palette[track.lane_colour(index) % palette.len()]
    }

    /// The name of a lane row whose top is at `top`, and its button for hearing the lane
    /// alone.
    fn take_header(&self, lanes: Rect, top: f32, row: &Row) -> (Rect, Rect) {
        let (bottom, right, depth) = (top + row.sub - 1.0, lanes.left() - 1.0, row.depth);
        let cy = (top + bottom) * 0.5;
        let size = vec2(18.0, (row.sub - 6.0).clamp(8.0, 14.0));
        let button = Rect::from_center_size(pos2(right - 18.0, cy), size);
        let left = lanes.left() - HEADER_W + 32.0 + depth as f32 * 12.0;
        (Rect::from_min_max(pos2(left, top), pos2((button.left() - 4.0).max(left), bottom)), button)
    }

    /// Where the name of the lane `id` is drawn, when its row is shown.
    pub(crate) fn take_name_rect(&self, lanes: Rect, id: LaneId) -> Option<Rect> {
        let rows = self.track_rows();
        let (row, n) = rows.iter().find_map(|r| r.lanes.iter().position(|l| *l == id).map(|n| (r, n)))?;
        let top = lanes.top() + row.lane_top(n) - self.scroll_y;
        Some(self.take_header(lanes, top, row).0)
    }

    /// The zone of an item in a lane row that `p` is in, as on a track's own row: an edge
    /// trims, the top corners fade, the top middle sets the gain. The rest of the item is
    /// its body, not a zone, so it has none.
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
            self.did(on::DISCLOSURE, Kind::Click);
            self.session.view_mut().selection.tracks = [row.track].into();
            self.act("lanes.toggle", Value::Null);
            return true;
        };
        // Nothing is on the empty row's header.
        let Some(&lane) = row.lanes.get(n) else {
            self.press_on(on::NEW_HEAD);
            return true;
        };
        let name = track.lane(lane).map(|l| l.name.clone()).unwrap_or_default();
        let top = y0 + row.h + n as f32 * row.sub;
        let (name_rect, audition) = self.take_header(lanes, top, row);
        if audition.contains(p) {
            self.did(on::LANE_SOLO, Kind::Click);
            self.act("lane.audition", json!({ "lane": lane.to_string() }));
        } else if name_rect.contains(p) {
            self.press_on(on::LANE_NAME);
            // A second click on the name soon after the first edits it, as for tracks.
            match self.takes.click.take() {
                Some((last, at)) if last == lane && now - at < 0.5 => {
                    self.does(Kind::Double);
                    self.rename =
                        Some(Rename { track: row.track, text: crate::field::TextField::selected(name), lane: Some(lane) });
                }
                _ => self.takes.click = Some((lane, now)),
            }
        } else {
            self.press_on(on::LANE_HEAD);
        }
        true
    }

    /// Whether `p` is over the row of a lane, where the Draw tool swipes: not the empty row
    /// under them.
    pub(crate) fn lane_row_at(&self, p: Pos2, lanes: Rect) -> bool {
        let Some(Spot { row, lane: Some(n) }) = self.spot(p.y - lanes.top() + self.scroll_y) else { return false };
        !self.track_rows()[row].is_drop_row(n)
    }

    /// A press in the lanes that belongs to takes. With the Draw tool a press on a lane
    /// row begins a swipe, or is a click on a piece. With the Select tool the items
    /// in lane rows are worked as on any track where a zone trims, fades or sets the gain;
    /// the body swipes the comp when dragged sideways and is lifted to another lane when
    /// dragged up or down (`drag_takes`). Returns whether it was one of these.
    pub(crate) fn press_takes(&mut self, p: Pos2, lanes: Rect, snap: bool, mods: egui::Modifiers) -> bool {
        if !(self.tool == SELECT || self.tool == DRAW) || !lanes.contains(p) {
            return false;
        }
        if self.tool == DRAW {
            let Some(Spot { row, lane: Some(n) }) = self.spot(p.y - lanes.top() + self.scroll_y) else { return false };
            // A swipe on the empty row has no lane to give the range to, and starts nothing.
            let Some(&lane) = self.track_rows()[row].lanes.get(n) else {
                self.press_on(on::NEW_ROW);
                return true;
            };
            let on_take = self.lane_hit(p, lanes).map(|(_, zone)| zone);
            self.press_on(if on_take.is_some() { take_place(on_take) } else { on::ROW_EMPTY });
            let at = self.time_of(lanes, p.x);
            let from = self.place_near(at, snap, &self.snap_points(false, false));
            self.press = Press::Swipe { lane, from, at: p, moved: false };
            return true;
        }
        let zone = self.lane_zone_at(p, lanes);
        let Some((id, _)) = zone.or_else(|| self.lane_hit(p, lanes)) else { return false };
        let Some(found) = self.session.project().item(id) else { return false };
        let (track, orig) = (found.track.id, Box::new(found.item.clone()));
        self.press_on(take_place(zone.map(|(_, zone)| zone)));
        if mods.shift {
            self.does(Kind::Click);
        }
        // Where a swipe would begin, should the drag turn out to be one.
        let swipe = self.spot(p.y - lanes.top() + self.scroll_y).and_then(|spot| {
            let lane = *self.track_rows()[spot.row].lanes.get(spot.lane?)?;
            let from = self.place_near(self.time_of(lanes, p.x), snap, &self.snap_points(false, false));
            Some((lane, from, self.session.view().selection.items.clone()))
        });
        let selection = &mut self.session.view_mut().selection;
        // `⇧` takes a take in or out at once; `⌘` does after the press, since it may become
        // a drag, in which `⌘` suspends snap.
        if mods.shift {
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
            // One of several selected: a drag of it takes them all and a level drag changes
            // them all, a click selects it alone. An edge or a fade is its own (DESIGN §7).
            (false, true) if matches!(zone, None | Some((_, Zone::Gain))) => Release::Only,
            (false, _) => {
                selection.items = [id].into();
                Release::Only
            }
        };
        self.press = match zone {
            // Worked as on any track: a trim leaves the audio where it is, as far as its
            // source reaches.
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
                swipe,
                release,
            },
        };
        true
    }

    /// A swipe in progress has its lane play over the stretch swept so far; an item being
    /// moved goes to the lane row under it. Both as previews, so the gesture is one undo
    /// step.
    pub(crate) fn drag_takes(&mut self, p: Pos2, lanes: Rect, snap: bool, slip: bool) {
        // The body of a take with the Select tool: the first `DECIDE` points say whether
        // the drag swipes the comp (sideways) or lifts the take (up or down), and it does
        // not change its mind. A copy (`⌥`) and a slip (`⌃`) are neither.
        const DECIDE: f32 = 6.0;
        if let Press::TakeMove { at, moved: false, copy: false, swipe: Some((lane, from, selected)), .. } = &self.press
            && !slip
        {
            let (d, at, lane, from) = (p - *at, *at, *lane, *from);
            if d.length() < DECIDE {
                return;
            }
            if d.x.abs() > d.y.abs() {
                self.session.view_mut().selection.items = selected.clone();
                self.press = Press::Swipe { lane, from, at, moved: true };
            }
        }
        let (from_x, moving) = match &mut self.press {
            Press::Swipe { at, moved, .. } | Press::TakeMove { at, moved, .. } => {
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
        self.does_live(Kind::Drag, CMD | CTRL);
        let points = self.snap_points(false, false);
        match self.press {
            Press::Swipe { lane, from, .. } => {
                let t = self.place_near(self.time_of(lanes, p.x), snap, &points);
                if (t - from).abs() < 1e-6 {
                    self.session.cancel_preview();
                } else {
                    self.preview("lanes.activate", json!({ "lane": lane.to_string(), "start": t.min(from), "end": t.max(from) }));
                }
            }
            Press::TakeMove { .. } => self.drag_take_item(p, lanes, from_x, snap, slip),
            _ => {}
        }
    }

    /// A drag of an item in a lane row: to the lane row the pointer is level with, the empty
    /// one under them making a lane of its own, and in time only once it has gone `FREE`
    /// points sideways, so that a change of lane keeps the take in time. Over another track
    /// it goes there: to a lane row of its takes, or from its own row to the first lane that
    /// is free where it lands. With
    /// `⌥` it is copied instead and the original stays. The rows are those of the press: a
    /// preview adds and takes away lanes, which must not move what the pointer is over.
    /// With `⌃` (`slip`) it stays where it is and its content slips, as an item's does in a
    /// track's own row.
    fn drag_take_item(&mut self, p: Pos2, lanes: Rect, from_x: f32, snap: bool, slip: bool) {
        const FREE: f32 = 8.0;
        if slip {
            return self.preview("item.slip_by", json!({ "seconds": (p.x - from_x) as f64 / self.pps }));
        }
        let Press::TakeMove { id, track, rows, orig, free, copy, .. } = &mut self.press else { return };
        *free |= (p.x - from_x).abs() > FREE;
        let (id, track, rows, orig, free, copy) = (*id, *track, rows.clone(), orig.clone(), *free, *copy);
        let y = p.y - lanes.top() + self.scroll_y;
        let Some(own) = rows.iter().find(|r| r.track == track) else { return };
        let over = spot_in(&rows, y).map(|spot| &rows[spot.row]).filter(|r| r.track != track);
        let row = over.unwrap_or(own);
        let below = y - row.top - row.h;
        let n = (below / row.sub).floor().max(0.0) as usize;
        let lane = match (row.lanes.get(n), below < 0.0 || row.lanes.is_empty()) {
            // On another track's own row it lands as a recording does (R-5).
            (_, true) if over.is_some() => "free".to_string(),
            (Some(l), _) => l.to_string(),
            _ => "new".to_string(),
        };
        let seconds = match free {
            true => self.moved_start(&orig, (p.x - from_x) as f64 / self.pps, snap) - orig.start,
            false => 0.0,
        };
        let action = if copy { "lane.copy_item" } else { "lane.move_item" };
        self.preview(action, json!({ "item": id.to_string(), "lane": lane, "seconds": seconds, "track": row.track.to_string() }));
    }

    /// The disclosure control of a track with takes: a triangle, with how many lanes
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
            let count = format!("{}", track.lanes.len());
            c.head_clip.text(badge.center(), Align2::CENTER_CENTER, count, FontId::proportional(9.0), self.theme.text);
        }
    }

    /// The rows of a track's lanes under its own: each lane's items, at full strength
    /// where they play and dimmed where they are muted, and a header with the lane's name
    /// and a button for hearing it alone. An item under the pointer or being dragged is left in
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
        // What the track plays of its MIDI: those notes are drawn at full strength (C-7).
        let played = self.played_for_drawing(track, None);
        // With what the edit groups reach (D-7).
        let selected = self.session.group_selection();
        let audition = self.session.view().audition;
        let sub_h = row.sub;
        let to_x = |t: f64| self.x_of(c.lanes, t);
        let (t_left, t_right) = (self.scroll_t, self.scroll_t + c.lanes.width() as f64 / self.pps);
        for (n, id) in row.lanes.iter().enumerate() {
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
            // A lane the drag in progress has emptied keeps its row, bare, until it is let go.
            let Some(lane) = track.lane(*id) else { continue };
            let colour = self.lane_colour(track, colour, lane.id);
            let (name_rect, button) = self.take_header(c.lanes, top, row);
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
                    c.head_clip.with_clip_rect(name_rect).text(
                        pos2(name_rect.left(), name_rect.center().y),
                        Align2::LEFT_CENTER,
                        lane.name.as_str(),
                        FontId::proportional(11.0),
                        self.theme.dim,
                    );
                }
            }
            // Hearing the lane alone (C-6): all of it, in place of what plays.
            let alone = audition == Some(lane.id);
            c.head_clip.rect_filled(button, 3.0, if alone { self.theme.solo } else { self.theme.line });
            let ink = if alone { self.theme.bg } else { self.theme.dim };
            c.head_clip.text(button.center(), Align2::CENTER_CENTER, "S", FontId::proportional(9.0), ink);

            for item in lane.items.iter().filter(|i| i.end() > t_left && i.start < t_right) {
                // A piece plays or it does not: the one flag (DESIGN §7).
                let plays = !item.mute || alone;
                let strength = if plays { 1.0 } else { 0.5 };
                let (x0, x1) = (to_x(item.start), to_x(item.end()));
                let r = Rect::from_min_max(pos2(x0, top + 2.0), pos2(x1 - 1.0, bottom - 3.0));
                let span = (x0.max(left).floor(), (x1 - 1.0).min(right));
                c.lane_clip.rect_filled(r, 3.0, tint(colour, 0.10 * strength, self.theme.lane));
                if zoned == Some(item.id) || matches!(&self.press, Press::Item { id, .. } if *id == item.id) {
                    *hot = Some((r, item.clone()));
                }
                if plays {
                    c.lane_clip.rect_filled(r, 3.0, tint(colour, 0.24, self.theme.lane));
                }
                // A MIDI take's played notes are drawn below, each as a whole.
                let as_played = played.is_some() && item.is_midi() && !item.mute;
                let ink = if as_played || !plays { 0.35 * strength } else { 1.0 };
                self.draw_wave(mesh, item, r, span, self.theme.wave(tint(colour, ink, self.theme.lane)));
                if let Some(played) = played.as_ref().filter(|_| as_played) {
                    // From where the take has the note to where it ends in what plays: one
                    // a cut picked up begins before the piece, one it cut ends on it, and
                    // one that is not played stays dim.
                    let notes = played.notes.iter().filter(|n| n.item == item.id).map(|n| (n.from, n.off, n.note));
                    let notes = notes.chain(crate::timeline::notes::held_into(played, item));
                    self.draw_note_bars(mesh, item, r, span, self.theme.wave(tint(colour, 1.0, self.theme.lane)), notes);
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
        if row.lanes.is_empty() || !row.spare {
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
