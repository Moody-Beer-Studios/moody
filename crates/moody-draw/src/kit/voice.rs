//! Listening for voice commands (the design page, section `voice`): the sign beside record
//! with the microphone's level under it, and the strip at the foot of the lanes, which is
//! read from a chair with a guitar on one's lap, so its words are large.

use super::button;
use super::font::bold;
use super::icon::{GRID, Icon};
use super::state::Look;
use crate::theme::Theme;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

/// The strip's distance from the edges of the lanes, its heights with the words that count
/// and with the one heard, and its corner.
pub const MARGIN: f32 = 14.0;
pub const HEIGHT: f32 = 46.0;
pub const HEARD_HEIGHT: f32 = 66.0;
const R: f32 = 12.0;
/// A word that counts: its ground, the room either side of it, and its size.
const WORD_H: f32 = 30.0;
const WORD_PAD: f32 = 11.0;
const WORD_R: f32 = 8.0;
const WORD_FONT: f32 = 15.0;
const GAP: f32 = 6.0;
const ALL: &str = "All words";
const ALL_FONT: f32 = 12.0;
const ALL_PAD: f32 = 8.0;
/// The word heard, and what it did.
const HEARD_FONT: f32 = 26.0;
const DID_FONT: f32 = 15.0;
const HEARD_GAP: f32 = 12.0;
/// The room before the microphone, and after the last thing.
const LEAD: f32 = 14.0;
const HEARD_LEAD: f32 = 16.0;
const END: f32 = 8.0;
const HEARD_END: f32 = 20.0;

/// What the strip shows.
pub enum Strip<'a> {
    /// The words that count now.
    Words(&'a [&'a str]),
    /// What was heard and what it did; `asked` when it was not sure and did nothing.
    Heard { words: &'a str, did: &'a str, asked: bool },
}

fn heard_words(words: &str, asked: bool) -> String {
    if asked { format!("{words}?") } else { words.to_string() }
}

fn width(painter: &Painter, text: &str, font: FontId) -> f32 {
    painter.layout_no_wrap(text.to_string(), font, Color32::WHITE).size().x
}

/// How large the strip wants to be.
pub fn size(painter: &Painter, strip: &Strip) -> Vec2 {
    match strip {
        Strip::Words(words) => {
            let words = words.iter().map(|w| width(painter, w, bold(WORD_FONT)) + 2.0 * WORD_PAD + GAP).sum::<f32>();
            let all = width(painter, ALL, FontId::proportional(ALL_FONT)) + 2.0 * ALL_PAD;
            vec2((LEAD + GRID + GAP + 4.0 + words + all + END).ceil(), HEIGHT)
        }
        Strip::Heard { words, did, asked } => {
            let words = width(painter, &heard_words(words, *asked), bold(HEARD_FONT));
            let did = width(painter, did, FontId::proportional(DID_FONT));
            vec2((HEARD_LEAD + GRID + 2.0 * HEARD_GAP + words + did + HEARD_END).ceil(), HEARD_HEIGHT)
        }
    }
}

/// The strip in `rect`, of `size`; edged in the record colour while `recording`. Where its
/// *All words* is, while it shows the words.
pub fn strip(painter: &Painter, t: &Theme, rect: Rect, strip: &Strip, recording: bool, over: Option<Pos2>) -> Option<Rect> {
    let edge = if recording { t.armed } else { t.line };
    painter.rect(rect, R, t.panel, Stroke::new(1.0, edge), StrokeKind::Inside);
    let (y, sign) = (rect.center().y, if recording { t.armed } else { t.accent });
    match strip {
        Strip::Words(words) => {
            let mut x = rect.left() + LEAD;
            Icon::Mic.draw(painter, pos2(x + GRID * 0.5, y), GRID, sign);
            x += GRID + GAP + 4.0;
            for word in *words {
                let galley = painter.layout_no_wrap(word.to_string(), bold(WORD_FONT), t.text);
                let ground = Rect::from_min_size(pos2(x, y - WORD_H * 0.5), vec2(galley.size().x + 2.0 * WORD_PAD, WORD_H));
                painter.rect_filled(ground, WORD_R, t.button);
                painter.galley(pos2(x + WORD_PAD, y - galley.size().y * 0.5), galley, t.text);
                x = ground.right() + GAP;
            }
            let all = Rect::from_min_max(pos2(x, y - WORD_H * 0.5), pos2(rect.right() - END, y + WORD_H * 0.5));
            let ink = if over.is_some_and(|p| all.contains(p)) { t.text } else { t.dim };
            painter.text(all.center(), Align2::CENTER_CENTER, ALL, FontId::proportional(ALL_FONT), ink);
            Some(all)
        }
        Strip::Heard { words, did, asked } => {
            let mut x = rect.left() + HEARD_LEAD;
            Icon::Mic.draw(painter, pos2(x + GRID * 0.5, y), GRID, sign);
            x += GRID + HEARD_GAP;
            let ink = if *asked { t.dim } else { t.text };
            let words = painter.text(pos2(x, y), Align2::LEFT_CENTER, heard_words(words, *asked), bold(HEARD_FONT), ink);
            let at = pos2(words.right() + HEARD_GAP, y);
            painter.text(at, Align2::LEFT_CENTER, did, FontId::proportional(DID_FONT), t.dim);
            None
        }
    }
}

/// The sign beside record, painted with `look`: while it is on, `level` (0 to 1) of the
/// microphone runs under it.
pub fn sign(painter: &Painter, t: &Theme, rect: Rect, look: Look, level: Option<f32>) {
    button::icon(painter, rect, Icon::Mic, look);
    let Some(level) = level else { return };
    let line = Rect::from_min_max(pos2(rect.left() + 6.0, rect.bottom() - 5.0), pos2(rect.right() - 6.0, rect.bottom() - 3.0));
    painter.rect_filled(line, 1.0, t.accent.gamma_multiply(0.28));
    let mut lit = line;
    lit.set_width(line.width() * level.clamp(0.0, 1.0));
    painter.rect_filled(lit, 1.0, t.accent);
}
