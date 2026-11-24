//! Buttons (the design page, sections `mouse`, `top` and `headers`): an icon on the bars,
//! a letter for M S R ø F, a word in a panel's line, an icon with a label, a chip that
//! counts or names something, and the ground a group of buttons stands on.

use super::icon::{GRID, Icon};
use super::state::{Look, State};
use crate::theme::Theme;
use eframe::egui::{self, Align2, Color32, FontId, Painter, Rect, Stroke, StrokeKind, pos2, vec2};

/// The side of a button with an icon on a bar, its corner, and the side of its icon.
pub(crate) const ICON_BUTTON: f32 = 24.0;
pub(crate) const ICON_BUTTON_R: f32 = 5.0;
/// A lettered button: a track header's is 18 × 16, a strip's as high and narrower. One
/// corner for both, as on the design page (`.tb`).
pub(crate) const LETTER_R: f32 = 4.0;
pub(crate) const LETTER_FONT: f32 = 10.0;
/// A word on a panel's line (Shown, Path, the Editor's keys, Render's settings).
pub(crate) const TEXT_BUTTON_R: f32 = 3.0;
pub(crate) const TEXT_BUTTON_FONT: f32 = 10.0;
/// A chip on a header's second line: `fx2`, the input, the automation mode.
pub(crate) const CHIP_R: f32 = 3.0;
pub(crate) const CHIP_FONT: f32 = 10.0;
/// How far the ground of a group of buttons reaches past them, and its corner.
pub(crate) const GROUP_PAD: f32 = 2.0;
pub(crate) const GROUP_R: f32 = 6.0;
/// An icon with a label: the room before the icon, the icon's room, and the gap to the text.
pub(crate) const LABEL_PAD: f32 = 4.0;
pub(crate) const LABEL_ICON: f32 = 16.0;
pub(crate) const LABEL_GAP: f32 = 5.0;

/// A button with an icon in `rect`, painted with `look` (`Theme::icon_button`).
pub(crate) fn icon(painter: &Painter, rect: Rect, icon: Icon, look: Look) {
    painter.rect_filled(rect, ICON_BUTTON_R, look.fill);
    icon.draw(painter, rect.center(), GRID, look.ink);
}

/// A button with an icon and a label after it, as the snap and the arrangement's chip:
/// the icon alone, centred, when `label` is empty.
pub(crate) fn icon_label(painter: &Painter, rect: Rect, icon: Icon, label: &str, font: FontId, look: Look) {
    painter.rect_filled(rect, ICON_BUTTON_R, look.fill);
    if label.is_empty() {
        return icon.draw(painter, rect.center(), GRID, look.ink);
    }
    icon.draw(painter, pos2(rect.left() + LABEL_PAD + GRID * 0.5, rect.center().y), GRID, look.ink);
    let x = rect.left() + LABEL_PAD + LABEL_ICON + LABEL_GAP;
    painter.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, label, font, look.ink);
}

/// How wide `icon_label` wants to be for `label`, given its text's width.
pub(crate) fn icon_label_width(text_width: f32) -> f32 {
    if text_width <= 0.0 { ICON_BUTTON } else { LABEL_PAD + LABEL_ICON + LABEL_GAP + text_width + LABEL_PAD * 2.0 }
}

/// A lettered button (M S R ø F), painted with `look` (`Theme::letter_button`).
pub(crate) fn letter(painter: &Painter, rect: Rect, letter: &str, look: Look) {
    painter.rect_filled(rect, LETTER_R, look.fill);
    let font = FontId::proportional(if rect.height() < 16.0 { LETTER_FONT - 1.0 } else { LETTER_FONT });
    painter.text(rect.center(), Align2::CENTER_CENTER, letter, font, look.ink);
}

/// A lettered button that fills from the left as a job comes along (freezing, rendering in
/// place): `done` of it in `colour`, on `ground` (`Theme::quiet_on`).
pub(crate) fn letter_filling(
    painter: &Painter,
    t: &Theme,
    rect: Rect,
    letter: &str,
    done: f32,
    colour: Color32,
    ground: Color32,
) {
    painter.rect_filled(rect, LETTER_R, ground);
    let mut part = rect;
    part.set_right(rect.left() + rect.width() * done.clamp(0.0, 1.0));
    painter.with_clip_rect(part).rect_filled(rect, LETTER_R, colour.gamma_multiply(0.7));
    self::letter(painter, rect, letter, Look { fill: Color32::TRANSPARENT, ink: t.text });
}

/// A button edged in `colour`, over what was painted: record with a range to punch into,
/// a frozen track that plays live.
pub(crate) fn edge(painter: &Painter, rect: Rect, corner: f32, colour: Color32) {
    painter.rect_stroke(rect.shrink(0.5), corner, Stroke::new(1.0, colour), StrokeKind::Inside);
}

/// A word on a panel's line: lit in the accent when it is what is set, its text cut to fit.
pub(crate) fn text(painter: &Painter, t: &Theme, rect: Rect, text: &str, state: State, on: bool) {
    let look = t.text_button(state, on);
    painter.rect_filled(rect, TEXT_BUTTON_R, look.fill);
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(TEXT_BUTTON_FONT), look.ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 4.0);
    let galley = painter.layout_job(job);
    painter.galley(rect.center() - galley.size() * 0.5, galley, look.ink);
}

/// How a chip says what it holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Chip {
    /// Filled: what can be opened (the fx chain).
    Filled,
    /// Edged: what is chosen from a list (the input, the automation mode).
    Edged,
}

/// A chip on a header's second line: `text` in `ink` (faint for what is normal, dim for
/// what is set, the accent while its list is open), on `ground`, the quiet colour of the
/// row it is on (`Theme::quiet_on`). Text too long for it ends in "…".
pub(crate) fn chip(painter: &Painter, rect: Rect, kind: Chip, text: &str, ink: Color32, ground: Color32) {
    match kind {
        Chip::Filled => _ = painter.rect_filled(rect, CHIP_R, ground),
        Chip::Edged => _ = painter.rect_stroke(rect, CHIP_R, Stroke::new(1.0, ground), StrokeKind::Inside),
    }
    let galley = crate::scroll::fitted(painter, text.to_string(), FontId::proportional(CHIP_FONT), ink, rect.width() - 4.0);
    painter.galley(rect.center() - galley.size() * 0.5, galley, ink);
}

/// The ground of a group of buttons, the nine tools or Shown and Path: one rounded field
/// a little larger than the buttons in `first`..`last`.
pub(crate) fn group(painter: &Painter, t: &Theme, first: Rect, last: Rect) {
    painter.rect_filled(first.union(last).expand(GROUP_PAD), GROUP_R, t.button);
}

/// A menu's mark at the right end of a button: the tool that stands for the nine.
pub(crate) fn menu_mark(painter: &Painter, rect: Rect, ink: Color32) {
    Icon::Down.draw(painter, pos2(rect.right() - 7.0, rect.center().y), 10.0, ink);
}

/// Where the icon of a button with a menu's mark goes: in the room left of the mark.
pub(crate) fn with_menu_mark(rect: Rect) -> egui::Pos2 {
    pos2(rect.left() + ICON_BUTTON * 0.5, rect.center().y)
}

/// The two rings of the channel format (mono one, stereo two), as on a header and a strip:
/// mono in the text's colour, stereo, what most tracks are, quiet.
pub(crate) fn format(painter: &Painter, t: &Theme, rect: Rect, mono: bool) {
    let (apart, ink) = if mono { (0.0, t.text) } else { (2.5, t.faint) };
    for side in [-apart, apart] {
        painter.circle_stroke(rect.center() + vec2(side, 0.0), 4.0, Stroke::new(1.0, ink));
    }
}
