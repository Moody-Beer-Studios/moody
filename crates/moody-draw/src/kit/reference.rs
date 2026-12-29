//! Holding the mix against a finished recording (the design page, section `reference`): the
//! two words that say which is heard, the recording's waveform with the passage that repeats,
//! and the bar over the lanes while it is not the mix that is heard.

use super::state::State;
use super::{button, font};
use crate::theme::Theme;
use egui::{Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::sync::Arc;

/// *Mix | Reference*: a word's size, and the room about the two.
pub const WORD: Vec2 = vec2(84.0, 26.0);
const ROUND: f32 = 3.0;

/// Where the two words are, from `at`: their ground, *Mix* and *Reference*.
pub fn words_at(at: Pos2) -> (Rect, [Rect; 2]) {
    let word = |n: f32| Rect::from_min_size(at + vec2(ROUND + n * WORD.x, ROUND), WORD);
    (Rect::from_min_size(at, vec2(2.0 * (WORD.x + ROUND), WORD.y + 2.0 * ROUND)), [word(0.0), word(1.0)])
}

/// The two words at `at`, the one that is heard lit.
pub fn words(painter: &Painter, t: &Theme, at: Pos2, reference: bool, state: [State; 2]) {
    let (ground, words) = words_at(at);
    painter.rect_filled(ground, 7.0, t.groove);
    for (n, (text, r)) in ["Mix", "Reference"].into_iter().zip(words).enumerate() {
        let on = reference == (n == 1);
        let ink = match (on, n, state[n]) {
            (true, 1, _) => Color32::WHITE,
            (true, ..) => t.bg,
            (false, _, State::Rest | State::NotNow) => t.dim,
            (false, ..) => t.text,
        };
        if on {
            painter.rect_filled(r, 5.0, if n == 1 { t.reference } else { t.accent });
        }
        let font = if on { font::bold(12.5) } else { FontId::proportional(12.5) };
        painter.text(r.center(), Align2::CENTER_CENTER, text, font, ink);
    }
}

/// What the waveform shows; its places run from 0 to 1 over the whole recording.
pub struct Wave<'a> {
    /// The lowest and the highest of each stretch, all as long.
    pub bins: &'a [[f32; 2]],
    pub passage: (f64, f64),
    /// The passage's ends in words.
    pub says: &'a str,
    pub at: Option<f64>,
}

pub fn wave(painter: &Painter, t: &Theme, rect: Rect, wave: &Wave) {
    painter.rect_filled(rect, 6.0, t.groove);
    let clip = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let x = |at: f64| rect.left() + (at.clamp(0.0, 1.0) as f32) * rect.width();
    let half = rect.height() / 2.0 - 4.0;
    let columns = rect.width().floor().max(1.0) as usize;
    for column in 0..columns.min(columns * wave.bins.len()) {
        let from = column * wave.bins.len() / columns;
        let to = ((column + 1) * wave.bins.len() / columns).max(from + 1).min(wave.bins.len());
        let (low, high) = wave.bins[from..to].iter().fold((0.0f32, 0.0f32), |(l, h), b| (l.min(b[0]), h.max(b[1])));
        let left = rect.left() + column as f32;
        let y = |v: f32| rect.center().y - v.clamp(-1.0, 1.0) * half;
        clip.rect_filled(Rect::from_min_max(pos2(left, y(high) - 0.5), pos2(left + 1.0, y(low) + 0.5)), 0.0, t.dim);
    }
    let passage = Rect::from_min_max(pos2(x(wave.passage.0), rect.top()), pos2(x(wave.passage.1), rect.bottom()));
    clip.rect_filled(passage, 0.0, t.reference.gamma_multiply(0.28));
    for x in [passage.left() + 1.0, passage.right() - 1.0] {
        clip.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(2.0, t.reference));
    }
    // Inside the passage, or beside it where that is too narrow.
    let says = clip.layout_no_wrap(wave.says.to_string(), FontId::monospace(10.0), t.text);
    let left = match says.size().x + 10.0 {
        w if w <= passage.width() => passage.left() + 5.0,
        w if passage.right() + w <= rect.right() => passage.right() + 5.0,
        w => (passage.left() - w + 5.0).max(rect.left() + 5.0),
    };
    let at = pos2(left, rect.top() + 3.0);
    clip.rect_filled(Rect::from_min_size(at, says.size()).expand2(vec2(2.0, 0.0)), 2.0, t.groove.gamma_multiply(0.75));
    clip.galley(at, says, t.text);
    if let Some(at) = wave.at {
        clip.rect_filled(Rect::from_min_size(pos2(x(at), rect.top()), vec2(1.0, rect.height())), 0.0, t.text);
    }
}

const NOTICE_H: f32 = 34.0;
const NOTICE_GAP: f32 = 10.0;
const NOTICE_LEFT: f32 = 12.0;
const NOTICE_RIGHT: f32 = 6.0;
const BACK: &str = "Back to the mix";
const BACK_H: f32 = 22.0;
const BACK_PAD: f32 = 9.0;

/// The bar that says it is not the mix that is heard, laid out: `rect` and `back` are its own
/// and its button's.
pub struct Notice {
    pub rect: Rect,
    pub back: Rect,
    texts: Vec<(f32, Arc<Galley>)>,
}

/// Lays the bar out with its foot's middle at `foot`, no wider than `room`: the recording's
/// `name` is cut first.
pub fn notice(painter: &Painter, foot: Pos2, room: f32, name: &str, gain: &str) -> Notice {
    let lay = |text: &str, font: FontId| painter.layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let plain = || FontId::proportional(12.0);
    let (hear, not) = (lay("You hear ", plain()), lay(", not the mix", plain()));
    let gain = lay(gain, FontId::monospace(11.0));
    let back = lay(BACK, font::bold(12.0)).size().x + 2.0 * BACK_PAD;
    let gains = if gain.size().x > 0.0 { gain.size().x + NOTICE_GAP } else { 0.0 };
    let rest = NOTICE_LEFT + hear.size().x + not.size().x + NOTICE_GAP + gains + back + NOTICE_RIGHT;
    let mut job = egui::text::LayoutJob::simple_singleline(name.into(), font::bold(12.0), Color32::WHITE);
    job.wrap = egui::text::TextWrapping::truncate_at_width((room - rest).max(24.0));
    let name = painter.layout_job(job);
    let width = (rest + name.size().x).ceil();
    let rect = Rect::from_min_size(pos2((foot.x - width / 2.0).round(), (foot.y - NOTICE_H).round()), vec2(width, NOTICE_H));
    let mut x = rect.left() + NOTICE_LEFT;
    let mut texts = Vec::new();
    for (galley, gap) in [(hear, 0.0), (name, 0.0), (not, NOTICE_GAP), (gain, 0.0)] {
        let w = galley.size().x;
        texts.push((x, galley));
        x += w + gap;
    }
    let right = rect.right() - NOTICE_RIGHT;
    let back =
        Rect::from_min_max(pos2(right - back, rect.center().y - BACK_H / 2.0), pos2(right, rect.center().y + BACK_H / 2.0));
    Notice { rect, back, texts }
}

impl Notice {
    pub fn paint(&self, painter: &Painter, t: &Theme, state: State) {
        painter.rect_filled(self.rect, 8.0, t.reference);
        for (x, galley) in &self.texts {
            painter.galley(pos2(*x, self.rect.center().y - galley.size().y / 2.0), galley.clone(), Color32::WHITE);
        }
        let lift = if matches!(state, State::Hover | State::Press) { 0.32 } else { 0.2 };
        painter.rect_filled(self.back, button::TEXT_BUTTON_R, Color32::WHITE.gamma_multiply(lift));
        painter.text(self.back.center(), Align2::CENTER_CENTER, BACK, font::bold(12.0), Color32::WHITE);
    }
}
