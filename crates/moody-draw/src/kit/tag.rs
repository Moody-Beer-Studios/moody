//! What plays a value by MIDI (the design page's `midilearn`): a tag after the value's name
//! that says the knob or pad (`CC 21`), a ring on the bar where that knob stands while the
//! value waits for it, and the look of a row while an effect learns: tinted where a press
//! picks it, framed where it waits for a knob.
//!
//! The same tag stands beside an action's key where a footswitch or a pad runs the action
//! (`midiactions`): `before`.
//!
//! `place` says where the tags of a row are without a painter, so that a press and the drawing
//! agree. The zone says what a click on one opens (`moody-ui/src/mixer/tiepanel.rs`).

use super::param::{BAR_H, BAR_TOP, LINE, NAME_FONT};
use super::state::State;
use super::{Icon, pick};
use crate::theme::Theme;
use egui::{Align2, FontId, Painter, Rect, Stroke, StrokeKind, pos2, vec2};

pub const H: f32 = 14.0;
const FONT: f32 = 9.5;
/// How wide a character of it is: they are all one width.
const CHAR: f32 = 5.8;
const PAD: f32 = 4.0;
/// The arrow before one that plays both ends of a bar.
const BOTH_W: f32 = 11.0;
const GAP: f32 = 2.0;
/// Between the name and the first.
const AFTER: f32 = 5.0;
const R: f32 = 3.0;
const RING_R: f32 = 4.0;
/// How far a learning row's ground reaches past it, and its rounding.
const OUT: f32 = 5.0;
const ROW_R: f32 = 4.0;
const WORDS_FONT: f32 = 10.5;

/// What a tag says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    /// "CC 21", "Note 36"; of a switch also when it runs, "CC 66 each tap".
    pub text: String,
    /// It plays both ends of a bar.
    pub both: bool,
}

impl Tag {
    /// The number alone, where there is no room for more.
    fn short(&self) -> &str {
        self.text.rsplit(' ').next().unwrap_or(&self.text)
    }

    fn says(&self, short: bool) -> &str {
        if short { self.short() } else { &self.text }
    }

    fn width(&self, short: bool) -> f32 {
        2.0 * PAD + self.says(short).chars().count() as f32 * CHAR + if self.both { BOTH_W } else { 0.0 }
    }
}

/// A tag where it stands, and whether it says the number alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub rect: Rect,
    pub short: bool,
}

/// The room `tags` ask for after a name.
pub fn room(tags: &[Tag]) -> f32 {
    match tags {
        [] => 0.0,
        _ => AFTER + tags.iter().map(|t| t.width(false) + GAP).sum::<f32>(),
    }
}

/// Where `tags` are in `row`, from `after` (the end of the name) and before `end`: their
/// numbers alone where there is no room for more, and over the end of the name where there is
/// none for those (`fitted_name` cuts it).
pub fn place(row: Rect, after: f32, end: f32, tags: &[Tag]) -> Vec<Placed> {
    let whole = |short: bool| tags.iter().map(|t| t.width(short) + GAP).sum::<f32>();
    let after = after + AFTER;
    let short = after + whole(false) > end;
    let mut x = after.min(end - whole(short)).max(row.left());
    let place = |tag: &Tag| {
        let w = tag.width(short);
        let rect = Rect::from_min_size(pos2(x, row.top() + LINE - H * 0.5), vec2(w, H));
        x += w + GAP;
        Placed { rect, short }
    };
    tags.iter().map(place).collect()
}

/// Where `tag` is with its right end at `right` and `mid` its middle: beside a key, in a list
/// of actions.
pub fn before(right: f32, mid: f32, tag: &Tag) -> Placed {
    Placed { rect: Rect::from_min_max(pos2(right - tag.width(false), mid - H * 0.5), pos2(right, mid + H * 0.5)), short: false }
}

/// `name` as far as it fits in `row` before the first of `tags`.
pub fn fitted_name<'a>(row: Rect, name: &'a str, tags: &[Placed]) -> std::borrow::Cow<'a, str> {
    let Some(first) = tags.first() else { return name.into() };
    let room = first.rect.left() - 2.0 - row.left();
    if pick::about_width(name, NAME_FONT) <= room {
        return name.into();
    }
    let mut cut = name.to_string();
    while !cut.is_empty() && pick::about_width(&cut, NAME_FONT) + NAME_FONT * 0.8 > room {
        cut.pop();
    }
    if cut.is_empty() { cut.into() } else { format!("{}…", cut.trim_end()).into() }
}

/// `tag` at its place.
pub fn draw(painter: &Painter, t: &Theme, at: Placed, tag: &Tag, state: State) {
    let hover = state != State::Rest;
    painter.rect_filled(at.rect, R, t.accent.gamma_multiply(if hover { 0.32 } else { 0.16 }));
    let mut x = at.rect.left() + PAD;
    if tag.both {
        both(painter, pos2(x + 4.0, at.rect.center().y), Stroke::new(1.0, t.accent));
        x += BOTH_W;
    }
    let font = FontId::monospace(FONT);
    painter.text(pos2(x, at.rect.center().y), Align2::LEFT_CENTER, tag.says(at.short), font, t.accent);
}

/// An arrow both ways, drawn: not every font has one.
fn both(painter: &Painter, c: egui::Pos2, stroke: Stroke) {
    painter.line_segment([c - vec2(4.0, 0.0), c + vec2(4.0, 0.0)], stroke);
    for side in [-1.0, 1.0] {
        let tip = c + vec2(4.0 * side, 0.0);
        for up in [-2.0, 2.0] {
            painter.line_segment([tip, tip + vec2(-2.0 * side, up)], stroke);
        }
    }
}

/// Where the control that plays the value of `row` stands along its bar, 0 to 1, while the
/// value waits for it to pass.
pub fn ring(painter: &Painter, t: &Theme, row: Rect, at: f32) {
    let c = pos2(row.left() + row.width() * at.clamp(0.0, 1.0), row.top() + BAR_TOP + BAR_H * 0.5);
    painter.circle(c, RING_R, t.panel, Stroke::new(1.5, t.accent));
}

/// The ground of a value a press picks while its effect learns, in a frame while it `waits`
/// for a control.
pub fn learning(painter: &Painter, t: &Theme, rect: Rect, waits: bool, state: State) {
    let rect = rect.expand2(vec2(OUT, 0.0)).shrink2(vec2(0.0, 0.5));
    painter.rect_filled(rect, ROW_R, t.accent.gamma_multiply(if state == State::Rest { 0.07 } else { 0.15 }));
    if waits {
        painter.rect_stroke(rect, ROW_R, Stroke::new(1.5, t.accent), StrokeKind::Inside);
    }
}

/// The line around a value whose control is under the pointer in the controller's panel, or
/// that a control's name is being dragged to.
pub fn lit(painter: &Painter, t: &Theme, rect: Rect) {
    let rect = rect.expand2(vec2(OUT, 0.0)).shrink2(vec2(0.0, 0.5));
    painter.rect_stroke(rect, ROW_R, Stroke::new(1.5, t.accent.gamma_multiply(0.7)), StrokeKind::Inside);
}

/// What a row that waits asks for, where its value is said.
pub fn asks(painter: &Painter, t: &Theme, row: Rect, words: &str) {
    let at = pos2(row.right(), row.top() + LINE);
    painter.text(at, Align2::RIGHT_CENTER, words, FontId::proportional(WORDS_FONT), t.accent);
}

/// The name of a row that waits, where the rest of it is not drawn: a choice's or a switch's.
pub fn name(painter: &Painter, t: &Theme, row: Rect, text: &str) {
    super::param::name(painter, row, text, row.right(), t.text);
}

/// The button in a window's bar that begins to learn, lit while it does.
pub fn button(painter: &Painter, t: &Theme, rect: Rect, on: bool, state: State) {
    let look = t.text_button(state, on.then_some(t.accent));
    if on || state != State::Rest {
        painter.rect_filled(rect, R, look.fill);
    }
    Icon::Midi.draw(painter, rect.center(), 12.0, if on || state != State::Rest { look.ink } else { t.dim });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(text: &str) -> Tag {
        Tag { text: text.into(), both: false }
    }

    #[test]
    fn tags_stand_after_the_name_and_shorten_before_they_cover_it() {
        let row = Rect::from_min_size(pos2(10.0, 0.0), vec2(200.0, 28.0));
        let tags = [tag("CC 21"), tag("CC 22")];
        let wide = place(row, 60.0, 200.0, &tags);
        assert!(!wide[0].short && wide[0].rect.left() > 60.0 && wide[1].rect.left() > wide[0].rect.right());
        assert_eq!(fitted_name(row, "Cuts", &wide), "Cuts");
        let less = place(row, 60.0, 120.0, &tags);
        assert!(less[0].short && less[1].rect.right() <= 120.0);
        assert_eq!((less[0].rect.left(), tags[0].says(true)), (wide[0].rect.left(), "21"));
        let least = place(row, 90.0, 100.0, &tags);
        assert!(least[1].rect.right() <= 100.0, "the name gives way: {least:?}");
        assert!(fitted_name(row, "Listens to", &least).ends_with('…'));
    }
}
