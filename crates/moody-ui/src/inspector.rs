//! The inspector in the left zone (the design page's `hiding` and `plugins`): the selected
//! track's instrument and fx chain, the second way to a track's fx besides the header's
//! list and the mixer. Its lines are the header list's: a dot that bypasses, a name that
//! opens the fx's window, and "Add fx". It shows the first selected track in the order of
//! the tracks and follows the selection; `I` and the top bar's button open and close it.

use crate::app::App;
use crate::fxlist::{FxLinePlaces, FxListRow, Let, draw_add_fx, draw_fx_line, draw_gap, fx_tag, tag_end};
use crate::gestures::Kind;
use crate::gestures::inspector as places;
use crate::pointer::Part;
use crate::scroll::Axis;
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Stroke, pos2, vec2};
use moody_model::TrackId;

/// The zone's width, as the design page's mock has it.
pub(crate) const WIDTH: f32 = 240.0;
const TITLE_H: f32 = 36.0;
const HEAD_H: f32 = 26.0;
const ROW_H: f32 = 22.0;
const GAP: f32 = 3.0;
/// Room left and right of the lines, and under the last line of a part.
const PAD: f32 = 8.0;
/// The dot's room at the start of a line: a press there bypasses.
const DOT_W: f32 = 24.0;

/// The places of the inspector's lines.
const LINE: FxLinePlaces = FxLinePlaces { dot: places::DOT, name: places::NAME, remove: places::REMOVE, add: places::ADD };

pub(crate) const COMMAND: &str = "view.toggle_inspector";

/// What the left zone shows: one of two things, switched by the two buttons at the top
/// bar's left edge, as Cubase's does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Left {
    Inspector,
    Tracks,
}

impl Left {
    /// As the view file keeps it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Left::Inspector => "inspector",
            Left::Tracks => "tracks",
        }
    }

    pub(crate) fn from_name(name: &str) -> Option<Left> {
        [Left::Inspector, Left::Tracks].into_iter().find(|left| left.name() == name)
    }
}

pub(crate) struct Inspector {
    /// What the left zone shows; none while it is closed.
    pub(crate) shows: Option<Left>,
    /// Where the zone was drawn last frame.
    pub(crate) rect: Rect,
    scroll: f32,
    pub(crate) hover: Option<Pos2>,
    /// The name of a line, held since its press.
    pub(crate) held: Option<crate::fxlist::Held>,
}

impl Default for Inspector {
    fn default() -> Self {
        Inspector { shows: None, rect: Rect::NOTHING, scroll: 0.0, hover: None, held: None }
    }
}

/// Where the parts of the inspector are, scrolled as drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct InspectorLayout {
    /// The whole zone.
    pub rect: Rect,
    /// The track it shows: the first selected one; none while no track is selected.
    pub track: Option<TrackId>,
    /// The track's colour, name and kind; with no track, the line that asks for one.
    pub title: Rect,
    /// The headings of the parts, Instrument (while the track has one) and Fx.
    pub headings: Vec<Rect>,
    pub instrument: Option<FxListRow>,
    /// A line for each fx of the chain but the instrument, in the chain's order.
    pub fx: Vec<FxListRow>,
    pub add: Option<Rect>,
    /// Where what it shows ends, unscrolled: more than the zone's height when it scrolls.
    pub height: f32,
}

impl App {
    /// The track the inspector shows: the first selected, in the order of the tracks.
    fn inspected(&self) -> Option<TrackId> {
        let selected = &self.session.view().selection.tracks;
        self.session.project().tracks_flat().iter().map(|(t, _)| t.id).find(|id| selected.contains(id))
    }

    /// Where the inspector's parts are; none while it is closed.
    pub fn inspector_layout(&self) -> Option<InspectorLayout> {
        if self.inspector.shows != Some(Left::Inspector) {
            return None;
        }
        let rect = self.inspector.rect;
        let top = rect.top() - self.inspector.scroll;
        let title = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), TITLE_H));
        let mut layout = InspectorLayout {
            rect,
            track: None,
            title,
            headings: Vec::new(),
            instrument: None,
            fx: Vec::new(),
            add: None,
            height: TITLE_H,
        };
        let Some(track) = self.inspected() else { return Some(layout) };
        let Some(chain) = self.session.project().track(track).map(|t| &t.props.fx) else { return Some(layout) };
        layout.track = Some(track);
        let mut y = title.bottom();
        let line = |y: f32| Rect::from_min_max(pos2(rect.left() + PAD, y), pos2(rect.right() - PAD, y + ROW_H));
        let row = |fx, y: f32| FxListRow::new(fx, line(y), DOT_W);
        let instrument = self.instrument_of(track);
        if let Some(fx) = instrument {
            layout.headings.push(Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), HEAD_H)));
            layout.instrument = Some(row(fx, y + HEAD_H));
            y += HEAD_H + ROW_H + PAD;
        }
        layout.headings.push(Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), HEAD_H)));
        y += HEAD_H;
        for slot in chain.iter().filter(|slot| Some(slot.id) != instrument) {
            layout.fx.push(row(slot.id, y));
            y += ROW_H + GAP;
        }
        layout.add = Some(line(y));
        layout.height = y + ROW_H + PAD - top;
        Some(layout)
    }

    /// The left zone shows `what`, in place of the other, or closes when `what` is shown:
    /// `view.toggle_inspector`, `view.toggle_track_list` and their buttons.
    pub(crate) fn toggle_left(&mut self, what: Left) {
        self.inspector.shows = (self.inspector.shows != Some(what)).then_some(what);
        self.inspector.scroll = 0.0;
        // A filter out of sight takes no more typing.
        self.track_list.filtering = false;
    }

    /// The left zone, while the inspector is open: takes its pointer and draws it.
    pub(crate) fn inspector_ui(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        self.inspector.rect = rect;
        let pointer = self.pointer_in(Part::Left, rect);
        self.inspector.hover = pointer.over;
        let wheel = crate::scroll::wheel(&self.turned(&pointer)).y;
        if wheel != 0.0 {
            self.did(places::ANYWHERE, Kind::Wheel);
            let most = self.inspector_layout().map_or(0.0, |l| (l.height - rect.height()).max(0.0));
            self.inspector.scroll = (self.inspector.scroll - wheel).clamp(0.0, most);
        }
        // What it shows may have shrunk under the scroll: a shorter chain, another track.
        let most = self.inspector_layout().map_or(0.0, |l| (l.height - rect.height()).max(0.0));
        self.inspector.scroll = self.inspector.scroll.min(most);
        let Some(layout) = self.inspector_layout() else {
            self.inspector.held = None;
            return;
        };
        if let (Some(held), Some(track)) = (self.inspector.held.take(), layout.track) {
            let (movable, chain) = self.movable_lines(track, &layout.fx);
            match self.hold_fx_line(held, &pointer, &movable, &chain) {
                Let::Holding(held) => self.inspector.held = Some(held),
                Let::Clicked(fx) => self.open_fx_window(fx),
                Let::Done => {}
            }
        }
        let right = pointer.over.filter(|_| pointer.secondary);
        if let Some((p, row)) = right
            .and_then(|p| layout.instrument.iter().chain(&layout.fx).find(|row| row.rect.contains(p)).map(|r| (p, r.clone())))
        {
            self.right_on_fx_line(&LINE, &row, p);
        }
        if let Some(p) = pointer.press() {
            self.inspector_press(&layout, p);
        }
        self.draw_inspector(ui, &layout);
    }

    fn inspector_press(&mut self, layout: &InspectorLayout, p: Pos2) {
        if let Some(row) = layout.instrument.iter().chain(&layout.fx).find(|row| row.rect.contains(p)) {
            self.inspector.held = self.press_fx_line(&LINE, row, p);
        } else if let (Some(track), Some(_)) = (layout.track, layout.add.filter(|add| add.contains(p))) {
            self.press_add_fx(&LINE, track);
        } else {
            self.press_on(places::REST);
        }
    }

    fn draw_inspector(&self, ui: &egui::Ui, layout: &InspectorLayout) {
        let t = &self.theme;
        let rect = layout.rect;
        ui.painter().rect_filled(rect, 0.0, t.panel);
        ui.painter().vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, t.line));
        let painter = crate::scroll::view(ui.painter(), rect.with_max_x(rect.right() - 1.0), Axis::Down);
        let Some(track) = layout.track.and_then(|id| self.session.project().track(id)) else {
            let ask = "Select a track to see its instrument and fx here.";
            let galley = painter.layout(ask.into(), FontId::proportional(12.0), t.faint, rect.width() - 32.0);
            painter.galley(pos2(rect.left() + 16.0, rect.top() + 16.0), galley, t.faint);
            return;
        };
        // The title: the track's colour, its name and what kind of track it is.
        let flat = self.session.project().tracks_flat();
        let n = flat.iter().position(|(tr, _)| tr.id == track.id).unwrap_or(0);
        let colour = t.own_or_palette(track.props.colour, n);
        let mid = layout.title.center().y;
        let swatch = Rect::from_center_size(pos2(rect.left() + 16.0, mid), vec2(12.0, 12.0));
        painter.rect_filled(swatch, 3.0, egui::Color32::from_rgb(colour[0], colour[1], colour[2]));
        let kind = match () {
            _ if !track.children.is_empty() => "folder",
            _ if track.is_click() => "click",
            _ if track.takes_midi() => "MIDI",
            _ => "audio",
        };
        let small = FontId::proportional(11.0);
        let said = painter.text(pos2(rect.right() - 10.0, mid), Align2::RIGHT_CENTER, kind, small, t.faint);
        let room = said.left() - 8.0 - (swatch.right() + 8.0);
        let name = crate::scroll::fitted(&painter, &track.props.name, FontId::proportional(14.0), t.text, room);
        painter.galley(pos2(swatch.right() + 8.0, mid - name.size().y * 0.5), name, t.text);
        // The parts: a heading, then their lines.
        let heading = FontId::proportional(10.5);
        let titles = if layout.instrument.is_some() { ["INSTRUMENT", "FX"].as_slice() } else { ["FX"].as_slice() };
        for (head, title) in layout.headings.iter().zip(titles) {
            painter.hline(head.x_range(), head.top(), Stroke::new(1.0, t.line));
            painter.text(pos2(head.left() + 10.0, head.center().y), Align2::LEFT_CENTER, *title, heading.clone(), t.dim);
        }
        let over = |r: Rect| self.inspector.hover.is_some_and(|p| r.contains(p));
        let ground = |r: Rect| if over(r) { t.button_hover } else { t.button };
        let held = self.inspector.held.and_then(|held| held.moving());
        for row in layout.instrument.iter().chain(&layout.fx) {
            let Some(slot) = track.props.fx.iter().find(|slot| slot.id == row.fx) else { continue };
            let ground = if held == Some(row.fx) { t.button_hover } else { ground(row.rect) };
            painter.rect_filled(row.rect, 4.0, ground);
            // The instrument has a part of its own, so it needs no tag.
            draw_fx_line(
                &painter,
                t,
                row,
                row.rect.left() + 6.0,
                slot,
                fx_tag(slot, None),
                self.inspector.hover.filter(|_| held.is_none()),
            );
        }
        draw_gap(&painter, t, &self.movable_lines(track.id, &layout.fx).0, self.inspector.held);
        if let Some(add) = layout.add {
            if over(add) {
                painter.rect_filled(add, 4.0, t.button);
            }
            draw_add_fx(&painter, t, add, add.left() + 6.0, tag_end(add));
        }
        let bottom = layout.title.top() + layout.height;
        painter.hline(rect.x_range(), bottom, Stroke::new(1.0, t.line));
    }
}
