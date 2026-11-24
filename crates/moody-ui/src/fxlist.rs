//! The list of a track's fx that the chip in its header opens (the design page's
//! `plugins`): a way to an fx without the mixer. It stays a list: for each fx of the
//! chain a dot that bypasses it and its name, which opens its window, and "Add fx" at the
//! end. It lies over the window under the chip until a line is chosen, the chip is
//! pressed again, Escape, or a press beside it.

use crate::app::App;
use crate::gestures::Kind;
use crate::gestures::overlays as places;
use crate::pointer::Part;
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Stroke, pos2, vec2};
use moody_model::{FxId, FxKind, TrackId};
use serde_json::json;

const WIDTH: f32 = 220.0;
const ROW_H: f32 = 22.0;
const PAD: f32 = 4.0;

#[derive(Default)]
pub(crate) struct FxList {
    /// The track whose list is open, and the corner it hangs from.
    open: Option<(TrackId, Pos2)>,
    hover: Option<Pos2>,
    /// The track whose list a press closed this frame: its chip, pressed, leaves it closed.
    closed: Option<TrackId>,
}

/// A line of the list: an fx of the chain.
#[derive(Clone, Debug, PartialEq)]
pub struct FxListRow {
    pub fx: FxId,
    pub rect: Rect,
    /// The dot that bypasses it.
    pub dot: Rect,
}

/// Where the parts of the open list are.
#[derive(Clone, Debug, PartialEq)]
pub struct FxListLayout {
    pub track: TrackId,
    pub rect: Rect,
    pub heading: Rect,
    pub rows: Vec<FxListRow>,
    pub add: Rect,
}

impl App {
    /// Where the open list's parts are; none while none is open.
    pub fn fx_list_layout(&self) -> Option<FxListLayout> {
        let (track, at) = self.fx_list.open?;
        let chain = &self.session.project().track(track)?.props.fx;
        let height = 2.0 * PAD + (chain.len() + 2) as f32 * ROW_H;
        // Under the chip; where it would run out of the window, as far in as it fits.
        let window = self.window;
        let x = at.x.min(window.right() - 6.0 - WIDTH).max(window.left() + 6.0);
        let y = at.y.min(window.bottom() - 6.0 - height).max(window.top() + 6.0);
        let rect = Rect::from_min_size(pos2(x, y), vec2(WIDTH, height));
        let row = |n: usize| Rect::from_min_size(pos2(rect.left(), rect.top() + PAD + n as f32 * ROW_H), vec2(WIDTH, ROW_H));
        let rows = chain.iter().enumerate().map(|(n, slot)| {
            let rect = row(n + 1);
            FxListRow { fx: slot.id, rect, dot: Rect::from_min_size(rect.min, vec2(24.0, ROW_H)) }
        });
        Some(FxListLayout { track, rect, heading: row(0), rows: rows.collect(), add: row(chain.len() + 1) })
    }

    /// The chip of `track`, pressed: its list opens under it, or stays closed when it was
    /// the one open.
    pub(crate) fn toggle_fx_list(&mut self, track: TrackId, chip: Rect) {
        if self.fx_list.closed.take() != Some(track) {
            self.fx_list.open = Some((track, chip.left_bottom() + vec2(0.0, 4.0)));
        }
    }

    pub(crate) fn fx_list_of(&self) -> Option<TrackId> {
        self.fx_list.open.map(|(track, _)| track)
    }

    /// Closes the list; whether one was open.
    pub(crate) fn close_fx_list(&mut self) -> bool {
        self.fx_list.open.take().is_some()
    }

    /// Takes the pointer in the list, before the parts under it: a press on a line acts,
    /// one beside the list closes it and goes on to what it lands on.
    pub(crate) fn fx_list_pointer(&mut self) {
        self.fx_list.closed = None;
        let Some(layout) = self.fx_list_layout() else {
            (self.fx_list.open, self.fx_list.hover) = (None, None);
            return;
        };
        let pointer = self.pointer_in(Part::FxList, layout.rect);
        self.fx_list.hover = pointer.over;
        let Some(p) = pointer.press() else {
            if pointer.pressed {
                (self.fx_list.open, self.fx_list.closed) = (None, Some(layout.track));
            }
            return;
        };
        if let Some(row) = layout.rows.iter().find(|row| row.rect.contains(p)) {
            let fx = row.fx;
            if row.dot.contains(p) {
                self.did(places::FXLIST_DOT, Kind::Click);
                self.act("fx.toggle_bypass", json!({ "fx": fx.to_string() }));
            } else {
                self.did(places::FXLIST_NAME, Kind::Click);
                self.fx_list.open = None;
                self.open_fx_window(fx);
            }
        } else if layout.add.contains(p) {
            self.did(places::FXLIST_ADD, Kind::Click);
            self.fx_list.open = None;
            self.run_menu_with("fx.add", json!({ "track": layout.track.to_string() }));
        } else {
            self.press_on(places::FXLIST_REST);
        }
    }

    /// Draws the open list over the window's parts.
    pub(crate) fn fx_list_ui(&mut self, ctx: &egui::Context) {
        let Some(layout) = self.fx_list_layout() else { return };
        let Some(track) = self.session.project().track(layout.track) else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("fx-list")));
        let t = &self.theme;
        let (body, small) = (FontId::proportional(12.0), FontId::proportional(10.0));
        painter.rect_filled(layout.rect.translate(vec2(0.0, 3.0)).expand(3.0), 7.0, t.scrim);
        painter.rect_filled(layout.rect, 5.0, t.panel);
        painter.rect_stroke(layout.rect, 5.0, Stroke::new(1.0, t.line), egui::StrokeKind::Inside);
        let over = |rect: Rect| self.fx_list.hover.is_some_and(|p| rect.contains(p));
        let lift = |rect: Rect| {
            if over(rect) {
                painter.rect_filled(rect.shrink2(vec2(3.0, 1.0)), 3.0, t.line);
            }
        };
        let left = layout.rect.left() + 10.0;
        let heading = format!("{} · fx chain", track.props.name);
        let galley = crate::scroll::fitted(&painter, &heading, small.clone(), t.dim, WIDTH - 20.0);
        painter.galley(pos2(left, layout.heading.center().y - galley.size().y * 0.5), galley, t.dim);
        let instrument = self.instrument_of(layout.track);
        for (row, slot) in layout.rows.iter().zip(&track.props.fx) {
            lift(row.rect);
            // The dot: full while the fx works, a ring while it is bypassed.
            let dot = pos2(left + 4.0, row.rect.center().y);
            match slot.bypass {
                true => painter.circle_stroke(dot, 3.5, Stroke::new(1.2, t.dim)),
                false => painter.circle_filled(dot, 4.0, t.accent),
            };
            let tag = match &slot.kind {
                FxKind::Builtin { .. } => "built-in",
                FxKind::Plugin { .. } if instrument == Some(slot.id) => "instrument",
                FxKind::Plugin { .. } => "",
            };
            let end = row.rect.right() - 10.0;
            let tagged = painter.text(pos2(end, row.rect.center().y), Align2::RIGHT_CENTER, tag, small.clone(), t.faint);
            let ink = if slot.bypass { t.dim } else { t.text };
            let room = tagged.left() - 8.0 - (left + 14.0);
            let name = crate::scroll::fitted(&painter, crate::mixer::slot_title(slot), body.clone(), ink, room);
            painter.galley(pos2(left + 14.0, row.rect.center().y - name.size().y * 0.5), name, ink);
        }
        lift(layout.add);
        let mid = layout.add.center().y;
        painter.text(pos2(left + 4.0, mid), Align2::CENTER_CENTER, "+", body.clone(), t.dim);
        painter.text(pos2(left + 14.0, mid), Align2::LEFT_CENTER, "Add fx", body, t.dim);
        painter.text(pos2(layout.rect.right() - 10.0, mid), Align2::RIGHT_CENTER, "palette", small, t.faint);
    }
}
