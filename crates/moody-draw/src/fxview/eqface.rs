//! An EQ's panel (the design page's `fxpanels`): its curve, whose handles are dragged, a
//! button for each band, and the line and the three values of the band held. What the band is
//! stands by its handle and in its line; either opens the list of types.

use super::*;
use crate::kit::{self, State, pick};

pub const VIEW_H: f32 = 160.0;
const BUTTON_H: f32 = 24.0;
const LINE_H: f32 = 26.0;
const TAG_H: f32 = 18.0;
/// The columns of Frequency, Gain and Q.
const COLUMN_GAP: f32 = 16.0;
/// What the list of types does besides, under them.
pub const FLAT: &str = "Back to flat";
pub const BYPASS: &str = "Bypass this band";
pub const WORK: &str = "Turn this band on";
pub const LEARN: &str = "Control by MIDI…";

/// Where the parts under the curve are, and the name by the handle of the band held.
#[derive(Clone, Debug, PartialEq)]
pub struct EqFace {
    pub held: usize,
    pub bands: Vec<Rect>,
    /// The held band's switch, and the button that says its type.
    pub works: Rect,
    pub kind: Rect,
    pub tag: Rect,
    /// Its values, by the names they are stored under. A cut and a notch have no gain.
    pub rows: Vec<(&'static str, Rect)>,
    pub bottom: f32,
}

/// The name parameter `field` of band `band` is stored under.
pub fn param(band: usize, field: u32) -> &'static str {
    eq::PARAMS[(band as u32 * eq::PER_BAND + field) as usize].name
}

/// Where a band's handle stands, up and down: at its gain; a cut's as high as it peaks at its
/// corner, which its Q says; a notch's on the line.
pub fn handle_db(band: &eq::BandSettings) -> f64 {
    match band.kind {
        k if eq::has_gain(k) => band.gain,
        eq::NOTCH => 0.0,
        _ => (20.0 * (band.q / std::f64::consts::FRAC_1_SQRT_2).log10()).clamp(-SPAN_DB, SPAN_DB),
    }
}

/// The values a handle dragged to `at` gives `band`, by field: its frequency, and the gain,
/// or for a cut the Q, that puts it there.
pub fn dragged(plot: &Plot, band: &eq::BandSettings, at: Pos2) -> Vec<(u32, f64)> {
    let mut to = vec![(eq::FREQ, plot.freq(at.x).clamp(LOW_HZ, HIGH_HZ))];
    let db = plot.db(at.y).clamp(-SPAN_DB, SPAN_DB);
    match band.kind {
        k if eq::has_gain(k) => to.push((eq::GAIN, db)),
        eq::NOTCH => {}
        _ => to.push((eq::Q, (std::f64::consts::FRAC_1_SQRT_2 * 10f64.powf(db / 20.0)).clamp(0.1, 18.0))),
    }
    to
}

impl EqFace {
    /// Under the curve in `view`, of `bands` with `held` held.
    pub fn new(view: Rect, bands: &[eq::BandSettings], held: usize) -> Self {
        let held = held.min(eq::BANDS - 1);
        let gap = 3.0;
        let w = (view.width() - gap * (eq::BANDS - 1) as f32) / eq::BANDS as f32;
        let top = view.bottom() + 4.0;
        let button = |n: usize| Rect::from_min_size(pos2(view.left() + n as f32 * (w + gap), top), vec2(w, BUTTON_H));
        let line = Rect::from_min_size(pos2(view.left(), top + BUTTON_H + 3.0), vec2(view.width(), LINE_H));
        let works = Rect::from_center_size(pos2(line.left() + 9.0, line.center().y), vec2(18.0, 18.0));
        let name = eq::TYPES[bands[held].kind];
        let kind_w = (pick::about_width(name, 11.0) + 26.0 + kit::menu::CURVE_W + 12.0).ceil();
        let kind = Rect::from_min_size(pos2(line.left() + 74.0, line.center().y - 9.0), vec2(kind_w, 18.0));
        let column = (view.width() - 2.0 * COLUMN_GAP) / 3.0;
        let rows = [eq::FREQ, eq::GAIN, eq::Q].into_iter().enumerate();
        let rows = rows.filter(|(_, f)| *f != eq::GAIN || eq::has_gain(bands[held].kind)).map(|(n, field)| {
            let at = pos2(view.left() + n as f32 * (column + COLUMN_GAP), line.bottom());
            (param(held, field), Rect::from_min_size(at, vec2(column, panel::ROW_H)))
        });
        let plot = eq_plot(view);
        let handle = eq_handles(&plot, bands)[held];
        let tag_w = (pick::about_width(name, 10.0) + 26.0).ceil();
        let left = (handle.x - tag_w * 0.5).clamp(plot.rect.left() + 3.0, plot.rect.right() - tag_w - 3.0);
        let over = handle.y - 32.0;
        let y = if over > plot.rect.top() + 1.0 { over } else { handle.y + 14.0 };
        let tag = Rect::from_min_size(pos2(left, y), vec2(tag_w, TAG_H));
        EqFace {
            held,
            bands: (0..eq::BANDS).map(button).collect(),
            works,
            kind,
            tag,
            rows: rows.collect(),
            bottom: line.bottom() + panel::ROW_H,
        }
    }

    /// Moves what is under the curve up by `y`.
    pub fn scroll(&mut self, y: f32) {
        let up = vec2(0.0, -y);
        self.bands.iter_mut().for_each(|r| *r = r.translate(up));
        self.rows.iter_mut().for_each(|(_, r)| *r = r.translate(up));
        (self.works, self.kind) = (self.works.translate(up), self.kind.translate(up));
    }
}

/// What the list of a band's types holds; `works` says whether the band does, and `learns`
/// whether MIDI can play it (not on a page of the web).
pub fn items<'a>(title: &'a str, works: bool, learns: bool) -> pick::Items<'a> {
    let extra: &[&str] = if works { &[BYPASS, FLAT, LEARN] } else { &[WORK, FLAT, LEARN] };
    let extra = if learns { extra } else { &extra[..2] };
    pick::Items { names: eq::TYPES, extra, title: Some(title), curves: true, skip: 0 }
}

/// The curve type `kind` has, small: its level from 0 to 1 at `u` along five octaves about it.
pub fn curve_level(kind: usize, u: f64) -> f32 {
    let gain = if eq::has_gain(kind) { 13.0 } else { 0.0 };
    let q = if kind == eq::BELL { 0.8 } else { 0.71 };
    let band = eq::BandSettings { on: true, kind, freq: 632.0, gain, q };
    let db = band.response_db(40.0 * 250f64.powf(u), 48_000.0);
    let zero = if eq::has_gain(kind) { 0.2 } else { 0.75 };
    ((zero + db / 26.0) as f32).clamp(0.0, 1.0)
}

/// A type's curve in `rect`.
fn glyph(painter: &Painter, rect: Rect, kind: usize, ink: Color32) {
    let at = |n: usize| {
        let u = n as f64 / 20.0;
        pos2(rect.left() + rect.width() * u as f32, rect.bottom() - rect.height() * curve_level(kind, u))
    };
    painter.add(Shape::line((0..=20).map(at).collect(), Stroke::new(1.4, ink)));
}

/// Draws the parts under the curve but the values' rows, and the held band's name over the
/// curve with `over`, `painter` being held to the list. `open` where the list of types is.
#[allow(clippy::too_many_arguments)]
pub fn draw_face(
    painter: &Painter,
    over: &Painter,
    t: &Theme,
    face: &EqFace,
    bands: &[eq::BandSettings],
    hover: Option<Pos2>,
    open: bool,
) {
    for (n, (rect, band)) in face.bands.iter().zip(bands).enumerate() {
        let lit = n == face.held || hover.is_some_and(|p| rect.contains(p));
        let colour = band_colour(t, n);
        painter.rect_filled(*rect, 4.0, if lit { t.button_hover } else { t.button });
        if n == face.held {
            let foot = Rect::from_min_max(pos2(rect.left() + 4.0, rect.bottom() - 2.0), pos2(rect.right() - 4.0, rect.bottom()));
            painter.rect_filled(foot, 1.0, colour);
        }
        let mid = rect.center();
        band_dot(painter, t, mid - vec2(12.0, 0.0), n, band.on, 7.0);
        let ink = if band.on { t.dim } else { t.faint };
        glyph(painter, Rect::from_center_size(mid + vec2(10.0, 0.0), vec2(18.0, 10.0)), band.kind, ink);
    }
    let band = &bands[face.held];
    kit::button::bypass(painter, t, face.works.center(), kit::button::Bypass::Window, band.on);
    let name = format!("Band {}", face.held + 1);
    let at = pos2(face.works.right() + 5.0, face.works.center().y);
    painter.text(at, Align2::LEFT_CENTER, name, FontId::proportional(11.0), t.text);
    let state = if open { State::Hover } else { State::hovered(face.kind, hover) };
    painter.rect_filled(face.kind, kit::button::TEXT_BUTTON_R, t.text_button(state, None).fill);
    let y = face.kind.center().y;
    let curve = Rect::from_center_size(pos2(face.kind.left() + 17.0, y), vec2(20.0, 10.0));
    glyph(painter, curve, band.kind, t.text);
    let arrow = if open { t.accent } else { t.dim };
    painter.text(pos2(curve.right() + 6.0, y), Align2::LEFT_CENTER, eq::TYPES[band.kind], FontId::proportional(11.0), t.text);
    kit::Icon::Down.draw(painter, pos2(face.kind.right() - 9.0, y), 10.0, arrow);
    // The name by the handle, over the curve.
    let lit = hover.is_some_and(|p| face.tag.contains(p));
    over.rect_filled(face.tag, 4.0, if lit { t.button } else { t.raise });
    over.rect_stroke(face.tag, 4.0, Stroke::new(1.0, t.line), StrokeKind::Inside);
    let at = pos2(face.tag.left() + 7.0, face.tag.center().y);
    over.text(at, Align2::LEFT_CENTER, eq::TYPES[band.kind], FontId::proportional(10.0), t.text);
    kit::Icon::Down.draw(over, pos2(face.tag.right() - 10.0, face.tag.center().y), 10.0, arrow);
}

/// The values of band `band` back to flat: no gain, and the Q its type starts with. The type
/// and the frequency stay.
pub fn flat(band: usize, kind: usize) -> Vec<(&'static str, f64)> {
    vec![(param(band, eq::GAIN), 0.0), (param(band, eq::Q), if kind == eq::BELL { 1.0 } else { 0.71 })]
}
