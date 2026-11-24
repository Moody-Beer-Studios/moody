//! A form's controls (the design page, section `rest`: the settings window, and Render's
//! button): larger than a panel's words, for a window that is read line by line. A box a
//! value is chosen or typed in, a row of choices in one box, and push buttons.

use super::state::State;
use crate::theme::Theme;
use eframe::egui::{Align2, Color32, FontId, Painter, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

/// A box's corner, and a choice's inside it.
pub(crate) const BOX_R: f32 = 5.0;
pub(crate) const CHOICE_R: f32 = 4.0;
/// A push button's corner; a quiet one's, beside a value.
pub(crate) const PUSH_R: f32 = 5.0;
pub(crate) const QUIET_R: f32 = 4.0;
pub(crate) const FONT: f32 = 11.0;
/// The primary button of a panel, Render's: its corner and its font.
pub(crate) const PRIMARY_R: f32 = 4.0;
pub(crate) const PRIMARY_FONT: f32 = 11.0;

/// The box a value is chosen or typed in: edged in the accent while it is being typed in.
pub(crate) fn field_box(painter: &Painter, t: &Theme, rect: Rect, typing: bool) {
    super::value::edged_box(painter, t, rect, BOX_R, typing);
}

/// One of a row of choices in a `field_box`: the current one stands on the selection's
/// colour.
pub(crate) fn choice(painter: &Painter, t: &Theme, part: Rect, text: &str, current: bool) {
    if current {
        painter.rect_filled(part.shrink(2.0), CHOICE_R, t.selection());
    }
    let ink = if current { t.text } else { t.dim };
    painter.text(part.center(), Align2::CENTER_CENTER, text, FontId::proportional(FONT), ink);
}

/// The mark at the right of a box that opens a list.
pub(crate) fn list_mark(painter: &Painter, t: &Theme, rect: Rect) {
    let tip = pos2(rect.right() - 14.0, rect.center().y + 3.0);
    let mark = vec![tip + vec2(-4.0, -5.0), tip + vec2(4.0, -5.0), tip];
    painter.add(Shape::convex_polygon(mark, t.dim, Stroke::NONE));
}

/// A push button that does something now: Run, Reveal.
pub(crate) fn push(painter: &Painter, t: &Theme, rect: Rect, label: &str, state: State) {
    let fill = if matches!(state, State::Hover | State::Press) { t.button_press } else { Color32::TRANSPARENT };
    painter.rect_filled(rect, PUSH_R, t.line);
    painter.rect_filled(rect, PUSH_R, fill);
    painter.rect_stroke(rect, PUSH_R, Stroke::new(1.0, t.faint), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(FONT), t.text);
}

/// A quiet push button beside a value, about the value: Reset, Remove.
pub(crate) fn quiet_push(painter: &Painter, t: &Theme, rect: Rect, label: &str, state: State) {
    let lifted = matches!(state, State::Hover | State::Press);
    painter.rect_filled(rect, QUIET_R, if lifted { t.line } else { t.panel });
    painter.rect_stroke(rect, QUIET_R, Stroke::new(1.0, t.line), StrokeKind::Inside);
    painter.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(FONT), if lifted { t.text } else { t.dim });
}

/// The panel's one button that does its work, Render's: in the accent when it can, at
/// rest in the line's colour with faint text when there is nothing to do.
pub(crate) fn primary(painter: &Painter, t: &Theme, rect: Rect, label: &str, can: bool) {
    painter.rect_filled(rect, PRIMARY_R, if can { t.accent } else { t.line });
    let ink = if can { t.bg } else { t.faint };
    painter.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(PRIMARY_FONT), ink);
}
