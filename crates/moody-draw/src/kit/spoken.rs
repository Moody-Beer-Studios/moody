//! The conversation with Moody as it is spoken (the design page, section `agent`): what was
//! said, the answer large enough to read with a guitar on one's lap, and the words to say next.

use super::font::bold;
use super::icon::{GRID, Icon};
use crate::theme::Theme;
use egui::text::LayoutJob;
use egui::{Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use std::sync::Arc;

/// The most it takes of the width.
pub const WIDTH: f32 = 780.0;
const R: f32 = 12.0;
const PAD: Vec2 = vec2(18.0, 14.0);
/// Beside the cross.
const RIGHT: f32 = 40.0;
const GAP: f32 = 8.0;
/// What was said, the answer, what else there is to it, and the words to say.
const YOU_FONT: f32 = 15.0;
const SAY_FONT: f32 = 23.0;
const MORE_FONT: f32 = 14.0;
const WORD_FONT: f32 = 17.0;
const WORD_H: f32 = 38.0;
const WORD_PAD: f32 = 16.0;
const WORD_R: f32 = 8.0;
const CROSS: f32 = 24.0;
/// The rows the rest of an answer gets: all of it is in the conversation.
const MORE_ROWS: usize = 3;
const SAY_ROWS: usize = 3;

/// What is shown; what is empty is left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spoken {
    pub you: String,
    pub say: String,
    pub more: String,
    pub words: Vec<String>,
}

/// It laid out, ready to paint at `rect`.
pub struct Laid {
    pub rect: Rect,
    you: Option<(Pos2, Arc<Galley>)>,
    say: Option<(Pos2, Arc<Galley>)>,
    more: Option<(Pos2, Arc<Galley>)>,
    /// Each word to say, and where it can be pressed.
    pub words: Vec<Rect>,
    /// Away with it.
    pub cross: Rect,
}

/// Lays it out with its bottom left at `at`, no wider than `width`.
pub fn lay(painter: &Painter, t: &Theme, spoken: &Spoken, at: Pos2, width: f32) -> Laid {
    let width = width.min(WIDTH);
    let room = width - PAD.x - RIGHT;
    let text = |text: &str, font: FontId, ink: Color32, room: f32, rows: usize| {
        let mut job = LayoutJob::simple(text.to_string(), font, ink, room);
        job.wrap.max_rows = rows;
        painter.layout_job(job)
    };
    let mut y = PAD.y;
    let mut row = |galley: Arc<Galley>, x: f32| {
        let at = pos2(x, y);
        y += galley.size().y + GAP;
        (at, galley)
    };
    let indent = GRID + 9.0;
    let you = (!spoken.you.is_empty())
        .then(|| row(text(&spoken.you, FontId::proportional(YOU_FONT), t.dim, room - indent, 2), PAD.x + indent));
    let say = (!spoken.say.is_empty()).then(|| row(text(&spoken.say, bold(SAY_FONT), t.text, room, SAY_ROWS), PAD.x));
    let more = (!spoken.more.is_empty())
        .then(|| row(text(&spoken.more, FontId::proportional(MORE_FONT), t.dim, room, MORE_ROWS), PAD.x));
    let mut words = Vec::new();
    let mut x = PAD.x;
    if !spoken.words.is_empty() {
        y += 3.0;
    }
    for word in &spoken.words {
        let wide = painter.layout_no_wrap(word.clone(), bold(WORD_FONT), t.text).size().x + 2.0 * WORD_PAD;
        if x > PAD.x && x + wide > width - PAD.x {
            (x, y) = (PAD.x, y + WORD_H + GAP);
        }
        words.push(Rect::from_min_size(pos2(x, y), vec2(wide, WORD_H)));
        x += wide + GAP;
    }
    if !words.is_empty() {
        y += WORD_H + GAP;
    }
    let height = (y - GAP + PAD.y).ceil();
    // One that only waits takes no more width than it needs.
    let small = spoken.say.is_empty() && spoken.words.is_empty();
    let widest = [&you, &more].into_iter().flatten().map(|(at, g)| at.x + g.size().x).fold(0.0, f32::max);
    let width = if small { (widest + RIGHT).ceil().min(width) } else { width };
    let rect = Rect::from_min_size(pos2(at.x, at.y - height), vec2(width, height));
    let by = rect.min.to_vec2();
    let moved = |placed: Option<(Pos2, Arc<Galley>)>| placed.map(|(at, g)| (at + by, g));
    let cross = Rect::from_min_size(pos2(rect.right() - 8.0 - CROSS, rect.top() + 8.0), Vec2::splat(CROSS));
    let words = words.into_iter().map(|r| r.translate(by)).collect();
    Laid { rect, you: moved(you), say: moved(say), more: moved(more), words, cross }
}

/// Paints it, lit where the pointer is `over`.
pub fn paint(painter: &Painter, t: &Theme, spoken: &Spoken, laid: &Laid, over: Option<Pos2>) {
    painter.rect(laid.rect, R, t.panel, Stroke::new(1.0, t.line), StrokeKind::Inside);
    if let Some((at, galley)) = &laid.you {
        let first = galley.rows.first().map_or(galley.size().y, |r| r.rect().height());
        Icon::Mic.draw(painter, pos2(laid.rect.left() + PAD.x + GRID * 0.5, at.y + first * 0.5), GRID, t.accent);
    }
    for (at, galley) in [&laid.you, &laid.say, &laid.more].into_iter().flatten() {
        painter.galley(*at, galley.clone(), t.text);
    }
    let lit = |r: &Rect| over.is_some_and(|p| r.contains(p));
    for (rect, word) in laid.words.iter().zip(&spoken.words) {
        painter.rect_filled(*rect, WORD_R, if lit(rect) { t.button_hover } else { t.button });
        painter.text(rect.center(), Align2::CENTER_CENTER, word, bold(WORD_FONT), t.text);
    }
    Icon::Close.draw(painter, laid.cross.center(), 12.0, if lit(&laid.cross) { t.text } else { t.dim });
}
