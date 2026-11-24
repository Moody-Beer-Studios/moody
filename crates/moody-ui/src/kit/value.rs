//! Values (the design page, sections `top` and `status`): a small label over its value, as
//! the tempo and the signature, and the box a value is typed in.
//!
//! Text that changes by itself never moves anything (section `status`): a value that
//! changes while playing is set in a monospaced font, in a room of its longest value.

use super::state::State;
use crate::field::TextField;
use crate::theme::Theme;
use eframe::egui::{Align2, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2};

/// A labelled value: its corner, the label's size above the middle and the value's below.
pub(crate) const LABELLED_R: f32 = 5.0;
pub(crate) const LABEL_FONT: f32 = 9.0;
pub(crate) const VALUE_FONT: f32 = 13.0;
/// The room before the label and the value.
pub(crate) const LABELLED_PAD: f32 = 6.0;
/// The box a value is typed in: its corner.
pub(crate) const TYPING_R: f32 = 3.0;

/// A label in capitals over its value, lifted under the pointer: BPM over 120.00.
pub(crate) fn labelled(painter: &Painter, t: &Theme, rect: Rect, label: &str, value: &str, state: State) {
    if matches!(state, State::Hover | State::Press) {
        painter.rect_filled(rect, LABELLED_R, t.button_hover);
    }
    let x = rect.left() + LABELLED_PAD;
    painter.text(pos2(x, rect.center().y - 2.0), Align2::LEFT_BOTTOM, label, FontId::proportional(LABEL_FONT), t.faint);
    painter.text(pos2(x, rect.center().y + 1.0), Align2::LEFT_TOP, value, FontId::monospace(VALUE_FONT), t.text);
}

/// The box a value is being typed in, drawn under its text: the canvas, edged in the
/// accent. A header's name, a strip's level, a parameter, a lane's value.
pub(crate) fn typing_box(painter: &Painter, t: &Theme, rect: Rect) {
    painter.rect_filled(rect, TYPING_R, t.bg);
    painter.rect_stroke(rect, TYPING_R, Stroke::new(1.0, t.accent), StrokeKind::Inside);
}

/// A value being typed: its box, and the text with its caret and selection from `at`, the
/// left end of its line, clipped to the box.
pub(crate) fn typing(painter: &Painter, t: &Theme, rect: Rect, field: &TextField, at: Pos2, font: FontId) {
    typing_box(painter, t, rect);
    field.paint(&painter.with_clip_rect(rect), at, font, t.text, t.accent, t.selection());
}
