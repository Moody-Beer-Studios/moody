//! The overview of a folder (DESIGN §6): on its own row, a block wherever a track inside
//! it has an item, and in the block a thin line for each of those tracks.

use super::draw::{Later, Paint, TrackRow};
use super::{Frame, Press, Release};
use crate::app::{App, SELECT};
use crate::theme::tint;
use eframe::egui::{Pos2, Rect, pos2};
use moody_model::{ItemId, Track, TrackId};
use serde_json::json;

/// The most room a track's line takes in a block, points: its line and the gap under it.
const PITCH: f32 = 5.0;

/// How far below the top of its row a folder's own items begin, points: the strip of the
/// overview that stays in sight and in reach above them. None on a track with nothing inside.
pub(super) fn own_drop(track: &Track) -> f32 {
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

    /// The block of a folder's overview under `p`: the folder and the block's span.
    pub(super) fn block_at(&self, lanes: Rect, p: Pos2) -> Option<(TrackId, (f64, f64))> {
        if !lanes.contains(p) {
            return None;
        }
        let row = self.spot(p.y - lanes.top() + self.scroll_y).filter(|spot| spot.lane.is_none())?.row;
        let id = self.track_rows().get(row)?.track;
        let t = self.time_of(lanes, p.x);
        self.folder_overview(id).into_iter().find(|(start, end)| t >= *start && t < *end).map(|span| (id, span))
    }

    /// A press on a block with the Select tool: it selects the items under it, with `⇧`
    /// and `⌘` as on an item, and may become a drag.
    pub(super) fn press_block(&mut self, f: &Frame, p: Pos2) -> bool {
        let Some((folder, span)) = self.block_at(f.lanes, p).filter(|_| self.tool == SELECT) else { return false };
        let items = self.block_items(folder, span);
        let all = items.iter().all(|id| self.session.group_selection().items.contains(id));
        let selection = &mut self.session.view_mut().selection.items;
        if f.mods.shift {
            match all {
                true => selection.retain(|id| !items.contains(id)),
                false => selection.extend(items.iter().copied()),
            }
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
        self.press = Press::Block { span, items, at: p, moved: false, copy: f.mods.alt, release };
        true
    }

    /// A drag on a block: what is selected goes along the time with it, or copies of it do.
    pub(super) fn drag_block(&mut self, p: Pos2, snap: bool) {
        let pps = self.pps;
        let Press::Block { span, at, moved, copy, .. } = &mut self.press else { return };
        // A drag the user cancelled has taken its preview back; it does not start again.
        if *moved && !self.session.previewing() {
            self.press = Press::None;
            return;
        }
        if !*moved && (p - *at).length() < 3.0 {
            return;
        }
        *moved = true;
        let (span, copy, dt) = (*span, *copy, (p.x - at.x) as f64 / pps);
        let start = self.moved_span(span.0, span.1 - span.0, dt, snap);
        let id = if copy { "item.duplicate_to" } else { "item.move_by" };
        self.preview(id, json!({ "seconds": start - span.0, "tracks": 0 }));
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
