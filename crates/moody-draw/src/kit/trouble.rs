//! What went wrong with a take (the design page, sections `takemarks` and `touchup`): the marks on
//! its wave, the small wave that stands for each kind, and the list behind the status line's count,
//! with a button on each place that can be touched up.

use super::font::bold;
use super::{State, button, menu};
use crate::theme::Theme;
use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Vec2, pos2, vec2};
use moody_model::FlawKind;

/// A peak's column, and the light edge at each side of it on the red of a recording.
const PEAK_W: f32 = 2.0;
const EDGE: f32 = 1.0;
const EDGE_LIGHT: f32 = 0.55;
/// From this width on a flat stretch is a line along the top, this thick.
const FLAT_FROM: f32 = 3.0;
const FLAT_H: f32 = 3.0;
/// The tick on the take's upper edge.
pub const TICK: Vec2 = vec2(5.0, 4.0);
/// Where the input gave nothing: the least width, and the line through it.
const HOLE_W: f32 = 5.0;
const HOLE_H: f32 = 2.0;
const DOTS: f32 = 2.0;
const DOT_W: f32 = 1.5;

/// A mark on a wave: from `x0` to `x1` on screen, the middle of the wave it is on, and how far
/// that wave reaches from there.
pub struct Mark {
    pub kind: FlawKind,
    pub x0: f32,
    pub x1: f32,
    pub mid: f32,
    pub reach: f32,
}

fn fill(mesh: &mut Mesh, rect: Rect, ink: Color32) {
    mesh.add_colored_rect(rect, ink);
}

impl Mark {
    /// The column of a peak, or the line along a flat stretch.
    fn clipped(&self) -> Rect {
        let end = if self.kind == FlawKind::Top { self.mid - self.reach } else { self.mid + self.reach };
        if self.x1 - self.x0 < FLAT_FROM {
            let x = ((self.x0 + self.x1 - PEAK_W) * 0.5).round();
            Rect::from_x_y_ranges(x..=x + PEAK_W, self.mid.min(end)..=self.mid.max(end))
        } else {
            Rect::from_x_y_ranges(self.x0..=self.x1, end - FLAT_H * 0.5..=end + FLAT_H * 0.5)
        }
    }

    /// The light edge of a peak on the red of a recording, `ground`. All of a take's go under
    /// all its marks: between peaks side by side they would stripe the red.
    pub fn paint_edge(&self, mesh: &mut Mesh, ground: Color32) {
        if self.kind.clipped() {
            fill(mesh, self.clipped().expand2(vec2(EDGE, 0.0)), ground.lerp_to_gamma(Color32::WHITE, EDGE_LIGHT));
        }
    }

    /// The mark without its tick, into the waveforms' mesh. `ground` is the take's own colour,
    /// where the wave has to stop.
    pub fn paint(&self, mesh: &mut Mesh, t: &Theme, ground: Color32) {
        let (red, middle) = (t.armed, (self.x0 + self.x1) * 0.5);
        match self.kind {
            FlawKind::Top | FlawKind::Bottom => fill(mesh, self.clipped(), red),
            FlawKind::Input | FlawKind::Chosen => {
                let half = ((self.x1 - self.x0) * 0.5).max(HOLE_W * 0.5);
                let rect = Rect::from_x_y_ranges(middle - half..=middle + half, self.mid - self.reach..=self.mid + self.reach);
                fill(mesh, rect, ground);
                fill(mesh, Rect::from_center_size(rect.center(), vec2(rect.width(), HOLE_H)), red);
            }
            FlawKind::Playback => {
                let x = middle.round();
                let mut y = self.mid - self.reach;
                while y < self.mid + self.reach {
                    fill(mesh, Rect::from_min_size(pos2(x, y), vec2(1.0, DOTS)), red);
                    y += 2.0 * DOTS;
                }
            }
        }
    }
}

/// What was recorded where a place is touched up, seen from close in: a dotted red line through
/// `points`, over what is played there now.
pub fn recorded(mesh: &mut Mesh, t: &Theme, points: &[Pos2]) {
    let (mut along, mut dash) = (0.0f32, None);
    for (a, b) in points.iter().zip(points.iter().skip(1)) {
        let len = (*b - *a).length();
        for n in 0..len.ceil() as usize {
            // One in every other pair of points.
            let at = ((along + n as f32) / DOTS) as u32;
            if at.is_multiple_of(2) && dash.replace(at) != Some(at) {
                fill(mesh, Rect::from_center_size(a.lerp(*b, n as f32 / len), Vec2::splat(DOT_W)), t.armed);
            }
        }
        along += len;
    }
}

/// The tick at `x` on the take's upper edge `y`: full, or an outline where the take is whole; grey
/// where it is touched up.
pub fn tick(mesh: &mut Mesh, t: &Theme, x: f32, y: f32, kind: FlawKind, touched: bool) {
    let ink = if touched { t.faint } else { t.armed };
    let r = Rect::from_min_size(pos2((x - TICK.x * 0.5).round(), y), TICK);
    // Its corners are off by a point.
    let (tall, wide) = (r.shrink2(vec2(1.0, 0.0)), r.shrink2(vec2(0.0, 1.0)));
    if kind != FlawKind::Playback {
        fill(mesh, tall, ink);
        fill(mesh, wide, ink);
        return;
    }
    fill(mesh, tall.with_max_y(r.top() + 1.0), ink);
    fill(mesh, tall.with_min_y(r.bottom() - 1.0), ink);
    fill(mesh, wide.with_max_x(r.left() + 1.0), ink);
    fill(mesh, wide.with_min_x(r.right() - 1.0), ink);
}

/// A small wave with the bar or the gap in red that stands for `kind`.
pub const ICON: Vec2 = vec2(11.0, 14.0);

pub fn icon(painter: &Painter, t: &Theme, centre: Pos2, kind: FlawKind) {
    // Each bar: from the left, from the top, its height, and whether it is red.
    const CLIP: [(f32, f32, f32, bool); 5] =
        [(0.0, 5.0, 4.0, false), (2.5, 3.0, 8.0, false), (5.0, 0.0, 14.0, true), (7.5, 4.0, 6.0, false), (10.0, 5.5, 3.0, false)];
    const HOLE: [(f32, f32, f32, bool); 5] =
        [(0.0, 3.0, 8.0, false), (2.5, 6.3, 1.4, true), (4.4, 6.3, 1.4, true), (6.3, 6.3, 1.4, true), (10.0, 3.0, 8.0, false)];
    const GAP: [(f32, f32, f32, bool); 8] = [
        (0.0, 4.0, 6.0, false),
        (2.5, 2.0, 10.0, false),
        (5.0, 0.0, 2.0, true),
        (5.0, 4.0, 2.0, true),
        (5.0, 8.0, 2.0, true),
        (5.0, 12.0, 2.0, true),
        (7.5, 2.0, 10.0, false),
        (10.0, 4.0, 6.0, false),
    ];
    let bars: &[_] = match kind {
        FlawKind::Top | FlawKind::Bottom | FlawKind::Chosen => &CLIP,
        FlawKind::Input => &HOLE,
        FlawKind::Playback => &GAP,
    };
    let from = centre - ICON * 0.5;
    for (x, y, h, red) in bars {
        let bar = Rect::from_min_size(from + vec2(*x, *y), vec2(1.6, *h));
        painter.rect_filled(bar, 0.0, if *red { t.armed } else { t.faint });
    }
}

pub const CARD_W: f32 = 392.0;
const PAD: f32 = 14.0;
const END: f32 = 6.0;
pub const ROW_H: f32 = 28.0;
const HEAD_H: f32 = 28.0;
const LEAD: f32 = 22.0;
const BUTTON_H: f32 = 20.0;
const BUTTON_PAD: f32 = 8.0;
const FONT: f32 = 12.0;
const SMALL: f32 = 11.0;
const DOT: f32 = 4.0;

/// An armed track: where its sound comes from, and how loud it has been.
pub struct Armed<'a> {
    pub name: &'a str,
    pub input: &'a str,
    pub level: &'a str,
    pub colour: Color32,
    /// The level, or what stands in the way, is said in red.
    pub bad: bool,
    /// Its dot is red too: nothing would be recorded.
    pub away: bool,
}

/// A place in the last recording.
pub struct Place<'a> {
    pub kind: FlawKind,
    pub says: &'a str,
    pub note: &'a str,
    pub at: &'a str,
    /// It was pressed last.
    pub hot: bool,
    pub end: End<'a>,
}

/// What ends a place's line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End<'a> {
    /// Not while it still records.
    Empty,
    /// What the button does: touch it up, or have it as it was recorded.
    Button(&'a str),
    /// Why there is none.
    Words(&'a str),
}

/// What the list says.
pub struct Card<'a> {
    pub armed: &'a [Armed<'a>],
    /// What a take is moved back by, how that is known, and the button beside it.
    pub delay: (&'a str, &'a str, &'a str),
    /// Over the places: which of them are in sight where not all are.
    pub last: &'a str,
    pub places: &'a [Place<'a>],
    /// What the button for all of them does; none where there is none to touch up.
    pub all: Option<&'a str>,
    /// Not while it still records: the marks are on no take yet.
    pub can_clear: bool,
    /// Said where there are no places.
    pub none: &'a str,
}

/// Where the parts of the list are.
#[derive(Clone, Debug, PartialEq)]
pub struct CardLayout {
    pub rect: Rect,
    heads: [Rect; 3],
    armed: Vec<Rect>,
    delay: Rect,
    pub measure: Rect,
    /// There while there is anything to clear.
    pub clear: Option<Rect>,
    /// The button for all places, and each place's own.
    pub all: Option<Rect>,
    pub buttons: Vec<Option<Rect>>,
    pub places: Vec<Rect>,
    none: Rect,
}

pub const CLEAR: &str = "Clear the marks";
pub const TOUCH: &str = "Touch up";
pub const BACK: &str = "As recorded";

/// How high the list is with `armed` tracks and `places`.
pub fn card_height(armed: usize, places: usize) -> f32 {
    2.0 * END + 3.0 * HEAD_H + (armed.max(1) + 1 + places.max(1)) as f32 * ROW_H
}

/// The list with its foot at `corner`'s and its right edge there.
pub fn lay_card(painter: &Painter, corner: Pos2, card: &Card) -> CardLayout {
    let h = card_height(card.armed.len(), card.places.len());
    let rect = Rect::from_min_size(corner - vec2(CARD_W, h), vec2(CARD_W, h));
    let mut y = rect.top() + END;
    let mut take = |h: f32| {
        let r = Rect::from_min_size(pos2(rect.left(), y), vec2(CARD_W, h));
        y = r.bottom();
        r
    };
    let ending = |row: Rect, right: f32, text: &str| {
        let w = button::words_width(painter, text) + 2.0 * BUTTON_PAD;
        Rect::from_center_size(pos2(right - w * 0.5, row.center().y), vec2(w, BUTTON_H))
    };
    let button = |row: Rect, text: &str| ending(row, row.right() - PAD, text);
    let first = take(HEAD_H);
    let armed = (0..card.armed.len().max(1)).map(|_| take(ROW_H)).collect();
    let second = take(HEAD_H);
    let delay = take(ROW_H);
    let third = take(HEAD_H);
    let clear = (card.can_clear && !card.places.is_empty()).then(|| button(third, CLEAR));
    let all = card.all.map(|text| ending(third, clear.map_or(third.right() - PAD, |c| c.left() - 6.0), text));
    let none = Rect::from_min_size(third.left_bottom(), vec2(CARD_W, ROW_H));
    let places: Vec<Rect> = card.places.iter().map(|_| take(ROW_H)).collect();
    let ends = places.iter().zip(card.places).map(|(row, place)| match place.end {
        End::Button(text) => Some(button(*row, text)),
        _ => None,
    });
    let buttons = ends.collect();
    CardLayout {
        rect,
        heads: [first, second, third],
        armed,
        delay,
        measure: button(delay, card.delay.2),
        clear,
        all,
        buttons,
        places,
        none,
    }
}

/// `text` from the left of `row`, then `note` small beside it, cut before `right`.
fn says(painter: &Painter, t: &Theme, row: Rect, right: f32, text: (&str, FontId), note: &str) {
    let mut job = egui::text::LayoutJob::default();
    job.append(text.0, 0.0, egui::TextFormat::simple(text.1, t.text));
    job.append(note, 7.0, egui::TextFormat::simple(FontId::proportional(SMALL), t.dim));
    let left = row.left() + PAD + LEAD;
    job.wrap = egui::text::TextWrapping::truncate_at_width(right - left);
    let galley = painter.layout_job(job);
    painter.galley(pos2(left, row.center().y - galley.size().y * 0.5), galley, t.text);
}

pub fn card(painter: &Painter, t: &Theme, at: &CardLayout, card: &Card, over: Option<Pos2>) {
    menu::frame(painter, t, at.rect);
    for (head, text) in at.heads.iter().zip(["Armed", "A take is moved back by", card.last]) {
        let right = at.all.or(at.clear).filter(|c| head.contains(c.center())).map_or(head.right() - PAD, |c| c.left() - 6.0);
        menu::heading_at(painter, head.with_min_x(head.left() + PAD).with_max_x(right), text, t.dim);
    }
    let small = |row: Rect, text: &str| {
        let at = pos2(row.left() + PAD + LEAD, row.center().y);
        painter.text(at, Align2::LEFT_CENTER, text, FontId::proportional(SMALL), t.dim);
    };
    if card.armed.is_empty() {
        small(at.armed[0], "No track is armed");
    }
    for (row, track) in at.armed.iter().zip(card.armed) {
        let dot = pos2(row.left() + PAD + DOT, row.center().y);
        painter.circle_filled(dot, DOT, if track.away { t.armed } else { track.colour });
        let ink = if track.bad { t.armed } else { t.dim };
        let end = pos2(row.right() - PAD, row.center().y);
        let level = painter.text(end, Align2::RIGHT_CENTER, track.level, FontId::monospace(SMALL), ink);
        says(painter, t, *row, level.left() - 8.0, (track.name, FontId::proportional(FONT)), track.input);
    }
    let (value, how, word) = card.delay;
    says(painter, t, at.delay, at.measure.left() - 8.0, (value, bold(FONT)), how);
    button::text(painter, t, at.measure, word, State::hovered(at.measure, over), false);
    if let Some(clear) = at.clear {
        button::text(painter, t, clear, CLEAR, State::hovered(clear, over), false);
    }
    if let (Some(all), Some(text)) = (at.all, card.all) {
        button::text(painter, t, all, text, State::hovered(all, over), false);
    }
    // The times stand under each other, left of the widest button there can be.
    let ends = card.places.iter().any(|p| p.end != End::Empty);
    let column = if ends { button::words_width(painter, BACK) + 2.0 * BUTTON_PAD + 10.0 } else { 0.0 };
    if card.places.is_empty() {
        small(at.none, card.none);
    }
    for ((row, button), place) in at.places.iter().zip(&at.buttons).zip(card.places) {
        if place.hot || over.is_some_and(|p| row.contains(p)) {
            painter.rect_filled(row.shrink2(vec2(1.0, 0.0)), 0.0, t.line);
        }
        icon(painter, t, pos2(row.left() + PAD + ICON.x * 0.5, row.center().y), place.kind);
        let end = pos2(row.right() - PAD, row.center().y);
        match (place.end, button) {
            (End::Button(text), Some(rect)) => button::text(painter, t, *rect, text, State::hovered(*rect, over), false),
            (End::Words(why), _) => {
                painter.text(end, Align2::RIGHT_CENTER, why, FontId::proportional(SMALL), t.faint);
            }
            _ => {}
        }
        let end = end - vec2(column, 0.0);
        let time = painter.text(end, Align2::RIGHT_CENTER, place.at, FontId::monospace(SMALL), t.dim);
        says(painter, t, *row, time.left() - 8.0, (place.says, FontId::proportional(FONT)), place.note);
    }
}
