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
/// The box a value is typed in: its corner. A box that stays (a filter, a field of a
/// form) has a corner by where it is: `TYPING_R` on a panel's line, `LIST_R` over a list,
/// `form::BOX_R` in a window.
pub(crate) const TYPING_R: f32 = 3.0;
pub(crate) const LIST_R: f32 = 4.0;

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

/// A box that stays, a filter or a form's field: edged in the accent while it has the
/// keys, in the line's colour while it has not.
pub(crate) fn edged_box(painter: &Painter, t: &Theme, rect: Rect, corner: f32, typing: bool) {
    painter.rect_filled(rect, corner, t.bg);
    painter.rect_stroke(rect, corner, Stroke::new(1.0, if typing { t.accent } else { t.line }), StrokeKind::Inside);
}

/// A filter: its box, then what is typed from `at` with a caret while it has the keys, or
/// `placeholder`, faint, while it is empty and has not.
pub(crate) fn filter(
    painter: &Painter,
    t: &Theme,
    rect: Rect,
    corner: f32,
    (field, typing): (&TextField, bool),
    placeholder: &str,
    (at, font): (Pos2, FontId),
) {
    edged_box(painter, t, rect, corner, typing);
    if field.is_empty() && !typing {
        painter.text(at, Align2::LEFT_CENTER, placeholder, font, t.faint);
    } else {
        let caret = if typing { t.accent } else { eframe::egui::Color32::TRANSPARENT };
        // Text longer than the box scrolls inside the same margin at both ends.
        let margin = (at.x - rect.left() - 2.0).max(1.0);
        let inside = rect.shrink2(eframe::egui::vec2(margin, 1.0));
        field.paint(&painter.with_clip_rect(inside), at, font, t.text, caret, t.selection());
    }
}

/// A value being typed: its box, and the text with its caret and selection from `at`, the
/// left end of its line, clipped to the box.
pub(crate) fn typing(painter: &Painter, t: &Theme, rect: Rect, field: &TextField, at: Pos2, font: FontId) {
    typing_box(painter, t, rect);
    field.paint(&painter.with_clip_rect(rect), at, font, t.text, t.accent, t.selection());
}
