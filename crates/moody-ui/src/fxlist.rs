//! The list of a track's fx that the chip in its header opens (the design page's
//! `plugins`): a way to an fx without the mixer. It stays a list: for each fx of the
//! chain a dot that bypasses it and its name, which opens its window, and "Add fx" at the
//! end. The cross at the end of a line, shown while the pointer is on it, removes the fx.
//! It lies over the window under the chip until a line is chosen, the chip is
//! pressed again, Escape, or a press beside it.

use crate::app::App;
use crate::commands::Entry;
use crate::gestures::overlays as places;
use crate::gestures::{Kind, Place};
use crate::plugins::keep;
use crate::pointer::Part;
use crate::theme::Theme;
use eframe::egui::{self, Align2, FontId, Painter, Pos2, Rect, pos2, vec2};
use moody_model::{FxId, FxKind, FxSlot, TrackId};
use serde_json::json;

/// The id of the palette line that opens an fx's window: this, then the fx's id.
pub(crate) const FX_WINDOW_LINE: &str = "fxwin:";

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
    /// The cross at its end that removes it, drawn while the pointer is on the line.
    pub remove: Rect,
}

/// The side of the cross at the end of a line.
const CROSS: f32 = 18.0;
/// How far in from a line's end its cross is.
const CROSS_INSET: f32 = 4.0;

/// Where the tags of a chain's lines end, Add fx's too: before the cross, whether it is
/// drawn or not, so the tags stay put and in one column.
pub(crate) fn tag_end(line: Rect) -> f32 {
    line.right() - CROSS_INSET - CROSS - 4.0
}

impl FxListRow {
    /// The line of `fx` in `rect`, its dot `dot_w` wide at the start and its cross at the end.
    pub(crate) fn new(fx: FxId, rect: Rect, dot_w: f32) -> Self {
        let dot = Rect::from_min_size(rect.min, vec2(dot_w, rect.height()));
        let remove = Rect::from_center_size(pos2(rect.right() - CROSS_INSET - CROSS * 0.5, rect.center().y), vec2(CROSS, CROSS));
        FxListRow { fx, rect, dot, remove }
    }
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
        let rows = chain.iter().enumerate().map(|(n, slot)| FxListRow::new(slot.id, row(n + 1), 24.0));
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
        const LINE: FxLinePlaces = FxLinePlaces {
            dot: places::FXLIST_DOT,
            name: places::FXLIST_NAME,
            remove: places::FXLIST_REMOVE,
            add: places::FXLIST_ADD,
        };
        if let Some(row) = layout.rows.iter().find(|row| row.rect.contains(p)) {
            // The list goes once a window is opened; a bypass or a removal leaves it.
            if !row.dot.contains(p) && !row.remove.contains(p) {
                self.fx_list.open = None;
            }
            self.press_fx_line(&LINE, row, p);
        } else if layout.add.contains(p) {
            self.fx_list.open = None;
            self.press_add_fx(&LINE, layout.track);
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
        let small = FontId::proportional(10.0);
        crate::kit::menu::frame(&painter, t, layout.rect);
        let lift = |rect: Rect| {
            if self.fx_list.hover.is_some_and(|p| rect.contains(p)) {
                crate::kit::menu::lit(&painter, t, rect);
            }
        };
        let left = layout.rect.left() + 10.0;
        let heading = format!("{} · fx chain", track.props.name);
        let galley = crate::scroll::fitted(&painter, &heading, small, t.dim, WIDTH - 20.0);
        painter.galley(pos2(left, layout.heading.center().y - galley.size().y * 0.5), galley, t.dim);
        let instrument = self.instrument_of(layout.track);
        for (row, slot) in layout.rows.iter().zip(&track.props.fx) {
            lift(row.rect);
            draw_fx_line(&painter, t, row, left, slot, fx_tag(slot, instrument), self.fx_list.hover);
        }
        lift(layout.add);
        draw_add_fx(&painter, t, layout.add, left, tag_end(layout.add));
    }

    /// A press on a line of a chain, in the header's list or the inspector: on its dot it
    /// bypasses the fx, on its cross it removes it, elsewhere it opens the fx's window.
    pub(crate) fn press_fx_line(&mut self, places: &FxLinePlaces, row: &FxListRow, p: Pos2) {
        if row.dot.contains(p) {
            self.did(places.dot, Kind::Click);
            self.act("fx.toggle_bypass", json!({ "fx": row.fx.to_string() }));
        } else if row.remove.contains(p) {
            self.did(places.remove, Kind::Click);
            self.act("fx.remove", json!({ "fx": row.fx.to_string() }));
        } else {
            self.did(places.name, Kind::Click);
            self.open_fx_window(row.fx);
        }
    }

    /// A palette line per fx of the project, in the order of the tracks and their chains:
    /// "Open “Helix Native” on Guitar Left", the fourth way to an fx without the mixer.
    pub(crate) fn fx_window_entries(&self) -> Vec<Entry> {
        let project = self.session.project();
        let mut entries = Vec::new();
        for (track, _) in project.tracks_flat() {
            let instrument = self.instrument_of(track.id);
            for slot in &track.props.fx {
                let what = match () {
                    _ if slot.bypass => " (bypassed)",
                    _ if instrument == Some(slot.id) => " (instrument)",
                    _ => "",
                };
                let name = crate::mixer::slot_title(slot);
                entries.push(Entry {
                    id: keep(format!("{FX_WINDOW_LINE}{}", slot.id)),
                    title: keep(format!("Open “{name}” on {}{what}", track.props.name)),
                    also: "fx window, plug-in window, editor, show fx",
                    params: &[],
                    enabled: true,
                    via: None,
                });
            }
        }
        entries
    }

    /// Runs a line of `fx_window_entries`; false when `id` is not one.
    pub(crate) fn open_fx_window_line(&mut self, id: &str) -> bool {
        let Some(fx) = id.strip_prefix(FX_WINDOW_LINE) else { return false };
        match fx.parse() {
            Ok(fx) => self.open_fx_window(fx),
            Err(_) => self.message = "that fx is not in the project".into(),
        }
        true
    }

    /// "Add fx": the palette asks which, and it goes at the end of `track`'s chain.
    pub(crate) fn press_add_fx(&mut self, places: &FxLinePlaces, track: TrackId) {
        self.did(places.add, Kind::Click);
        self.run_menu_with("fx.add", json!({ "track": track.to_string() }));
    }
}

/// The places of a chain's lines, in the zone they are drawn in.
pub(crate) struct FxLinePlaces {
    pub dot: Place,
    pub name: Place,
    pub remove: Place,
    pub add: Place,
}

/// What a line of a chain is tagged with: a built-in, or the track's instrument.
pub(crate) fn fx_tag(slot: &FxSlot, instrument: Option<FxId>) -> &'static str {
    match &slot.kind {
        FxKind::Builtin { .. } => "built-in",
        FxKind::Plugin { .. } if instrument == Some(slot.id) => "instrument",
        FxKind::Plugin { .. } => "",
    }
}

/// A line of a chain: the dot at `left`, the name after it, the tag before the cross, and
/// the cross while `hover` is on the line.
pub(crate) fn draw_fx_line(
    painter: &Painter,
    t: &Theme,
    line: &FxListRow,
    left: f32,
    slot: &FxSlot,
    tag: &str,
    hover: Option<Pos2>,
) {
    let (row, end) = (line.rect, tag_end(line.rect));
    if hover.is_some_and(|p| row.contains(p)) {
        crate::kit::button::close(painter, t, line.remove, crate::kit::State::hovered(line.remove, hover));
    }
    let (body, small) = (FontId::proportional(12.0), FontId::proportional(10.0));
    // The dot: full while the fx works, a ring while it is bypassed.
    let dot = pos2(left + 4.0, row.center().y);
    crate::kit::button::bypass(painter, t, dot, crate::kit::button::Bypass::Line, !slot.bypass);
    let tagged = painter.text(pos2(end, row.center().y), Align2::RIGHT_CENTER, tag, small, t.faint);
    let ink = if slot.bypass { t.dim } else { t.text };
    let room = tagged.left() - 8.0 - (left + 14.0);
    let name = crate::scroll::fitted(painter, crate::mixer::slot_title(slot), body, ink, room);
    painter.galley(pos2(left + 14.0, row.center().y - name.size().y * 0.5), name, ink);
}

/// The line "Add fx" at the end of a chain, laid out as its other lines.
pub(crate) fn draw_add_fx(painter: &Painter, t: &Theme, row: Rect, left: f32, end: f32) {
    let (body, small) = (FontId::proportional(12.0), FontId::proportional(10.0));
    let mid = row.center().y;
    painter.text(pos2(left + 4.0, mid), Align2::CENTER_CENTER, "+", body.clone(), t.dim);
    painter.text(pos2(left + 14.0, mid), Align2::LEFT_CENTER, "Add fx", body, t.dim);
    painter.text(pos2(end, mid), Align2::RIGHT_CENTER, "palette", small, t.faint);
}
