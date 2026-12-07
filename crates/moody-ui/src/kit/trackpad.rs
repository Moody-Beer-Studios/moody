//! The trackpad drawn as its pads (the design page, section `trackpad`): the trackpad's
//! own shape in the groove's colour, cut into pads, each with its drum's name, lit in the
//! track's colour as it is hit (brighter the louder) and outlined while chosen. A pad that
//! plays nothing is left empty. The edge nearest you is at the bottom; the pads are counted
//! along the nearest row first, as the trackpad's layouts count them.

use crate::theme::Theme;
use eframe::egui::{Align2, Color32, FontId, Painter, Rect, Stroke, StrokeKind, pos2, vec2};

/// The trackpad's width to its height.
pub(crate) const ASPECT: f32 = 1.6;
/// The groove around the pads; its corner and a pad's.
const RIM: f32 = 4.0;
const RIM_R: f32 = 12.0;
const PAD_R: f32 = 7.0;
/// The gap a pad leaves inside its cell.
const INSET: f32 = 3.0;
/// The room under the picture for its words.
pub(crate) const WORDS_H: f32 = 18.0;

/// A pad as it is drawn.
#[derive(Clone, Debug)]
pub(crate) struct Pad<'a> {
    /// The drum it plays; None for nothing.
    pub name: Option<&'a str>,
    /// How lit, 0 to 1: a hit's flash as it fades.
    pub lit: f32,
    pub chosen: bool,
}

/// The cell of pad `n` of a trackpad in `rect` cut into `cols` × `rows`.
pub(crate) fn cell(rect: Rect, cols: usize, rows: usize, n: usize) -> Rect {
    let (w, h) = (rect.width() / cols as f32, rect.height() / rows as f32);
    let (col, row) = (n % cols, n / cols);
    Rect::from_min_size(pos2(rect.left() + col as f32 * w, rect.bottom() - (row + 1) as f32 * h), vec2(w, h))
}

/// The trackpad in `rect`, its pads and, under it, `words`.
pub(crate) fn pads(painter: &Painter, t: &Theme, rect: Rect, cols: usize, pads: &[Pad], accent: Color32, words: &str) {
    let rows = pads.len().div_ceil(cols.max(1)).max(1);
    painter.rect_filled(rect.expand(RIM), RIM_R, t.groove);
    let font = FontId::proportional(if rows > 2 { 10.0 } else { 11.0 });
    for (n, pad) in pads.iter().enumerate() {
        let r = cell(rect, cols, rows, n).shrink(INSET);
        if pad.name.is_some() {
            painter.rect_filled(r, PAD_R, t.lane);
        }
        if pad.lit > 0.0 {
            painter.rect_filled(r, PAD_R, accent.gamma_multiply(pad.lit.clamp(0.0, 1.0)));
        }
        let (width, ink) = if pad.chosen { (1.5, t.text) } else { (1.0, t.line) };
        painter.rect_stroke(r, PAD_R, Stroke::new(width, ink), StrokeKind::Inside);
        let (name, ink) = match pad.name {
            Some(name) => (name, t.text),
            None => ("Nothing", t.faint),
        };
        let galley = crate::scroll::fitted(painter, name.to_string(), font.clone(), ink, r.width() - 10.0);
        painter.galley(r.center() - galley.size() * 0.5, galley, ink);
    }
    let under = pos2(rect.center().x, rect.bottom() + RIM + 7.0);
    painter.text(under, Align2::CENTER_TOP, words, FontId::proportional(9.5), t.faint);
}

/// How lit a pad hit at `vel` is `ago` seconds later: a quarter of a second to fade, the
/// louder the brighter.
pub(crate) fn flash(vel: u8, ago: f64) -> f32 {
    let left = (1.0 - ago / 0.25).max(0.0) as f32;
    left * (0.35 + 0.65 * vel as f32 / 127.0)
}
