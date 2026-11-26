//! The overview of a folder (DESIGN §6): on its own row, a block wherever a track inside
//! it has an item, and in the block a thin line for each of those tracks.

use super::draw::{Later, Paint, TrackRow};
use super::{Frame, Press, Release, Zone, zone_rect, zones::zone_at};
use crate::app::{App, ERASE, GLUE, MUTE, SELECT, SPLIT};
use crate::gestures::CMD;
use crate::gestures::{Kind, lanes};
use crate::theme::tint;
use eframe::egui::{Pos2, Rect, pos2};
use moody_model::{ItemId, Track, TrackId};
use serde_json::{Value, json};

/// The most room a track's line takes in a block, points: its line and the gap under it.
const PITCH: f32 = 5.0;

/// How far below the top of its row a folder's own items begin, points: the strip of the
/// overview that stays in sight and in reach above them. None on a track with nothing inside.
pub(crate) fn own_drop(track: &Track) -> f32 {
    if track.children.is_empty() { 0.0 } else { 10.0 }
}

/// Every track inside `folder`, at any depth, top to bottom as the rows are.
fn inside(folder: &Track) -> Vec<&Track> {
    fn walk<'a>(tracks: &'a [Track], out: &mut Vec<&'a Track>) {
        for track in tracks {
            out.push(track);
            walk(&track.children, out);
        }
    }
    let mut out = Vec::new();
    walk(&folder.children, &mut out);
    out
}

/// `spans` as blocks: one from where content starts until nothing goes on. Items that
/// only touch do not join, so a cut through every track that has content there ends a block.
fn blocks(mut spans: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (start, end) in spans {
        match out.last_mut() {
            Some(last) if start < last.1 - 1e-9 => last.1 = last.1.max(end),
            _ => out.push((start, end)),
        }
    }
    out
}

impl App {
    /// Where `track` has content on its own row: its items, or with takes what plays.
    fn content_of(&self, track: &Track) -> Vec<(f64, f64)> {
        self.items_of(track).into_iter().map(|(_, start, end)| (start, end)).collect()
    }

    /// The items `track` shows on its own row, each with its start and end.
    fn items_of(&self, track: &Track) -> Vec<(ItemId, f64, f64)> {
        match track.has_takes() {
            true => track.played(self.alone_on(track)).iter().map(|p| (p.item.id, p.item.start, p.item.end())).collect(),
            false => track.items().map(|i| (i.id, i.start, i.end())).collect(),
        }
    }

    /// The items under the block from `span.0` to `span.1` of folder `id`: those of every
    /// track inside it.
    pub fn block_items(&self, id: TrackId, span: (f64, f64)) -> Vec<ItemId> {
        let Some(folder) = self.session.project().track(id) else { return Vec::new() };
        let within = |(_, start, end): &(ItemId, f64, f64)| *start < span.1 && *end > span.0;
        let mut ids: Vec<ItemId> =
            inside(folder).into_iter().flat_map(|t| self.items_of(t)).filter(within).map(|(id, ..)| id).collect();
        ids.dedup();
        ids
    }

    /// The block of a folder's overview under `p`: the folder, the block's span, and the
    /// handle of it there, which a block has while all under it is selected.
    pub(super) fn block_at(&self, lanes: Rect, p: Pos2) -> Option<(TrackId, (f64, f64), Zone)> {
        if !lanes.contains(p) {
            return None;
        }
        let y = p.y - lanes.top() + self.scroll_y;
        let row = self.spot(y).filter(|spot| spot.lane.is_none())?.row;
        let rows = self.track_rows();
        let place = rows.get(row)?;
        let (id, t) = (place.track, self.time_of(lanes, p.x));
        let span = self.folder_overview(id).into_iter().find(|(start, end)| t >= *start && t < *end)?;
        let chosen = &self.session.group_selection().items;
        let zone = match self.block_items(id, span).iter().all(|item| chosen.contains(item)) {
            true => {
                let (x, w) = (((t - span.0) * self.pps) as f32, ((span.1 - span.0) * self.pps) as f32);
                // No fades: the items under a block start and end where they will, and one
                // handle for all their fades would not say which it sets.
                match zone_at(x, y - place.top - 2.0, w, place.h - 5.0) {
                    Zone::FadeIn | Zone::FadeOut => zone_at(x, place.h, w, place.h - 5.0),
                    zone => zone,
                }
            }
            false => Zone::Body,
        };
        Some((id, span, zone))
    }

    /// The Range tool pressed on a folder's row: the range is over all the tracks inside,
    /// which are selected with it.
    pub(super) fn range_on_folder(&mut self, lanes: Rect, p: Pos2) {
        let row = self.spot(p.y - lanes.top() + self.scroll_y).filter(|spot| spot.lane.is_none()).map(|spot| spot.row);
        let Some(id) = row.and_then(|row| self.track_rows().get(row).map(|r| r.track)) else { return };
        let Some(folder) = self.session.project().track(id).filter(|t| !t.children.is_empty()) else { return };
        let tracks = std::iter::once(id).chain(inside(folder).into_iter().map(|t| t.id)).collect();
        self.session.view_mut().selection.tracks = tracks;
    }

    /// After a drag on a block: its items are what is selected, and the status line says
    /// when some of them are on tracks that are not shown.
    pub(super) fn end_block_drag(&mut self, items: Vec<ItemId>, copy: bool) {
        let hidden = &self.session.view().hidden;
        let project = self.session.project();
        let unseen = items.iter().filter(|id| project.item(**id).is_some_and(|p| hidden.contains(&p.track.id))).count();
        if unseen > 0 {
            self.message = format!("{unseen} of the items changed are on hidden tracks");
        }
        // A copy leaves the copies selected, as a copy of items does.
        if !copy {
            self.session.view_mut().selection.items = items.into_iter().collect();
        }
    }

    /// A press on a block with the Select tool: it selects the items under it, with `⇧`
    /// and `⌘` as on an item, and may become a drag.
    pub(super) fn press_block(&mut self, f: &Frame, p: Pos2) -> bool {
        let Some((folder, span, zone)) = self.block_at(f.lanes, p) else { return false };
        let items = self.block_items(folder, span);
        if matches!(self.tool, SELECT | SPLIT | GLUE | ERASE | MUTE) {
            self.press_on(match zone {
                Zone::TrimL | Zone::TrimR => lanes::BLOCK_EDGE,
                Zone::Gain => lanes::BLOCK_GAIN,
                _ => lanes::BLOCK_BODY,
            });
        }
        // The other tools work on all under the block at once.
        let tooled = match self.tool {
            SELECT => None,
            SPLIT => {
                let at = self.place_near(self.time_of(f.lanes, p.x), f.snap, &self.snap_points(true, true));
                Some(("item.split_at", json!({ "seconds": at })))
            }
            GLUE => Some(("item.glue", Value::Null)),
            ERASE => Some(("item.delete", Value::Null)),
            MUTE => Some(("item.toggle_mute", Value::Null)),
            _ => return false,
        };
        if let Some((action, args)) = tooled {
            self.does(Kind::Click);
            self.session.view_mut().selection.items = items.into_iter().collect();
            self.act(action, args);
            return true;
        }
        let all = items.iter().all(|id| self.session.group_selection().items.contains(id));
        let selection = &mut self.session.view_mut().selection.items;
        if f.mods.shift {
            match all {
                true => selection.retain(|id| !items.contains(id)),
                false => selection.extend(items.iter().copied()),
            }
            self.does(Kind::Click);
            return true;
        }
        let release = match (f.mods.command, all) {
            (true, true) => Release::Remove,
            (true, false) => {
                selection.extend(items.iter().copied());
                Release::Keep
            }
            (false, all) => {
                if !all {
                    *selection = items.iter().copied().collect();
                }
                Release::Only
            }
        };
        // A handle is for the items that start or end on its side of the block.
        let project = self.session.project();
        let at_edge = |id: &&ItemId| {
            project.item(**id).is_some_and(|found| match zone {
                Zone::TrimL => (found.item.start - span.0).abs() < 1e-6,
                Zone::TrimR => (found.item.end() - span.1).abs() < 1e-6,
                _ => true,
            })
        };
        let edge: Vec<ItemId> = items.iter().filter(at_edge).copied().collect();
        let copy = f.mods.alt && zone == Zone::Body;
        self.press = Press::Block { folder, span, zone, items, edge, at: p, moved: false, copy, release };
        true
    }

    /// A drag on a block: what is selected goes along the time with it, or copies of it do.
    pub(super) fn drag_block(&mut self, p: Pos2, snap: bool) {
        let pps = self.pps;
        let Press::Block { span, zone, edge, at, moved, copy, .. } = &mut self.press else { return };
        // A drag the user cancelled has taken its preview back; it does not start again.
        if *moved && !self.session.previewing() {
            self.press = Press::None;
            return;
        }
        if !*moved && (p - *at).length() < 3.0 {
            return;
        }
        *moved = true;
        let (span, zone, copy, dt, dy) = (*span, *zone, *copy, (p.x - at.x) as f64 / pps, p.y - at.y);
        let edge = edge.clone();
        self.does_live(Kind::Drag, CMD);
        if zone != Zone::Body {
            self.session.view_mut().selection.items = edge.iter().copied().collect();
        }
        match zone {
            Zone::Body => {
                let start = self.moved_span(span.0, span.1 - span.0, dt, snap);
                let id = if copy { "item.duplicate_to" } else { "item.move_by" };
                self.preview(id, json!({ "seconds": start - span.0, "tracks": 0 }));
            }
            Zone::TrimL => {
                let start = self.place_near(span.0 + dt, snap, &self.snap_points(true, true));
                self.preview("item.trim_by", json!({ "start": start - span.0 }));
            }
            Zone::TrimR => {
                let end = self.place_near(span.1 + dt, snap, &self.snap_points(true, true));
                self.preview("item.trim_by", json!({ "end": end - span.1 }));
            }
            // A block has no fade handles.
            Zone::FadeIn | Zone::FadeOut => {}
            // A tenth of a decibel per point, as on an item.
            Zone::Gain => self.preview("item.adjust_gain", json!({ "db": (-dy as f64 * 0.1).clamp(-60.0, 24.0) })),
        }
    }

    /// The blocks of the overview on the row of folder `id`, each from its start to its end.
    pub fn folder_overview(&self, id: TrackId) -> Vec<(f64, f64)> {
        let Some(folder) = self.session.project().track(id) else { return Vec::new() };
        blocks(inside(folder).into_iter().flat_map(|t| self.content_of(t)).collect())
    }

    /// Draws the overview of the folder on row `t`, under whatever the folder itself holds.
    pub(super) fn draw_overview(&self, d: &Paint, t: &TrackRow, later: &mut Later) {
        let tracks = inside(t.track);
        if tracks.is_empty() {
            return;
        }
        let flat = self.session.project().tracks_flat();
        // As a track's own row has it: by its place among all tracks.
        let colour_of = |track: &Track| {
            let n = flat.iter().position(|(other, _)| other.id == track.id).unwrap_or(0);
            track.props.colour.map_or(self.theme.tracks[n % self.theme.tracks.len()], |c| [c.0, c.1, c.2])
        };
        let content: Vec<Vec<(f64, f64)>> = tracks.iter().map(|track| self.content_of(track)).collect();
        let (top, foot) = (t.y0 + 2.0, t.y1 - 3.0);
        let strength = if t.track.props.mute { 0.4 } else { 1.0 };
        let (t_left, t_right) = d.times();
        for (start, end) in blocks(content.iter().flatten().copied().collect()) {
            if end <= t_left || start >= t_right {
                continue;
            }
            let r = Rect::from_min_max(pos2(d.to_x(start), top), pos2(d.to_x(end) - 1.0, foot));
            // Lit with all the items under it selected, half lit with some.
            let under = self.block_items(t.track.id, (start, end));
            let chosen = under.iter().filter(|id| d.selected().items.contains(id)).count();
            let lit = match chosen {
                0 => 0.12,
                n if n == under.len() => 0.34,
                _ => 0.22,
            };
            d.lane_clip.rect_filled(r, 4.0, tint(t.colour, lit * strength, self.theme.lane));
            if chosen > 0 && chosen == under.len() {
                later.outlines.push((r, 4.0));
                // Its handle under the pointer lights up, as an item's does.
                let over = d.f.over.filter(|p| r.contains(*p) && d.f.hits.item.is_none() && self.tool == SELECT);
                if let Some(lit) = over.and(d.z.active_zone).and_then(|zone| zone_rect(zone, r)) {
                    d.lane_clip.rect_filled(lit, 2.0, self.theme.lit);
                }
            }
            // A line for each track inside, each at its own height in every block.
            // With items of the folder's own on the row they keep to the strip above them.
            let room = match t.track.items().next() {
                Some(_) => Rect::from_min_max(pos2(r.left(), r.top() + 1.5), pos2(r.right(), r.top() + own_drop(t.track) - 2.0)),
                None => r.shrink2(eframe::egui::vec2(0.0, 4.0)),
            };
            let pitch = (room.height() / tracks.len() as f32).min(PITCH);
            let thick = (pitch - 1.5).clamp(1.0, 3.0);
            let first = room.center().y - pitch * tracks.len() as f32 * 0.5 + (pitch - thick) * 0.5;
            for (n, (track, spans)) in tracks.iter().zip(&content).enumerate() {
                let ink = tint(colour_of(track), if track.props.mute { 0.3 } else { 0.85 } * strength, self.theme.lane);
                let y = first + n as f32 * pitch;
                for (a, b) in spans.iter().filter(|(a, b)| *a < end && *b > start && *b > t_left && *a < t_right) {
                    let (x0, x1) = (d.to_x(*a).max(r.left()) + 2.0, d.to_x(*b).min(r.right() + 1.0) - 3.0);
                    if x1 > x0 {
                        d.lane_clip.rect_filled(Rect::from_min_max(pos2(x0, y), pos2(x1, y + thick)), 1.0, ink);
                    }
                }
            }
        }
    }
}
