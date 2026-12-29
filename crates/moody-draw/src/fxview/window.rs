//! An effect's window as it lies over the song: its bar (the switch, the name with its list's
//! arrow, the track it is on, the cross) over its panel. The app draws its windows with this,
//! and a page on the web its live ones, so that they look the same.

use super::*;
use crate::kit::{self, State};

/// The bar's height, and the most a window is tall with it: its rows scroll beyond that.
pub const BAR_H: f32 = 22.0;
pub const MOST_H: f32 = 468.0;
/// Room before the name inside its button, and for the arrow after it.
pub const NAME_PAD: f32 = 4.0;
pub const ARROW_W: f32 = 16.0;
/// The least the track's chip gives way to in a narrow window.
const CHIP_LEAST: f32 = 40.0;
const CHIP_DOT: f32 = 16.0;
/// The room of the button that learns MIDI.
const LEARN_W: f32 = 22.0;

/// The bar's switch and cross, each 18 points square; the cross on the left where the system
/// closes windows there.
pub fn bar_buttons(bar: Rect, closes_left: bool) -> (Rect, Rect) {
    let button = |x: f32| Rect::from_min_size(pos2(x, bar.top() + 2.0), vec2(18.0, 18.0));
    match closes_left {
        true => (button(bar.left() + 26.0), button(bar.left() + 4.0)),
        false => (button(bar.left() + 4.0), button(bar.right() - 22.0)),
    }
}

/// What a window's bar names.
pub struct Title<'a> {
    pub title: &'a str,
    /// The track it is on, and its colour.
    pub owner: &'a str,
    pub colour: Option<Color32>,
    /// The track by its colour alone: the bar has *A | B* as well.
    pub narrow: bool,
    /// How wide the version's button after the name is, if there is one.
    pub version_w: f32,
    /// Whether the button that learns MIDI stands before the track's chip.
    pub learns: bool,
    /// The name's button under the pointer, and its list open.
    pub lit: bool,
    pub open: bool,
}

/// The name and the track's chip in `bar`, from `left` (just after the switch) to `end`
/// (before the cross). How wide the name's button came out, and where the chip begins.
pub fn draw_title(painter: &Painter, t: &Theme, bar: Rect, left: f32, end: f32, title: &Title) -> (f32, f32) {
    let font = FontId::proportional(12.0);
    // In a narrow window the chip gives way to the name and its version.
    let whole = painter.layout_no_wrap(title.title.to_string(), font.clone(), t.text).size().x;
    let learn_w = if title.learns { LEARN_W } else { 0.0 };
    let taken = NAME_PAD + whole + ARROW_W + title.version_w + learn_w + 6.0;
    let chip_w = kit::button::track_chip_width(painter, title.owner, title.colour.is_some());
    let room = end - left - taken;
    // With the button there, one that has no room for its name keeps its colour alone.
    let least = if title.learns && title.colour.is_some() { CHIP_DOT } else { CHIP_LEAST };
    let least = if title.narrow && title.colour.is_some() { CHIP_DOT } else { least };
    let chip_w = if room < CHIP_LEAST || (title.narrow && room < chip_w) { chip_w.min(least) } else { chip_w.min(room) };
    let chip_h = kit::button::TRACK_CHIP_H.min(bar.height() - 2.0);
    let chip = Rect::from_min_size(pos2(end - chip_w, bar.center().y - chip_h * 0.5), vec2(chip_w, chip_h));
    let owner = if chip_w <= CHIP_DOT { "" } else { title.owner };
    kit::button::track_chip(painter, t, chip, owner, title.colour);
    let room = chip.left() - 6.0 - left - title.version_w - learn_w;
    let galley = crate::scroll::fitted(painter, title.title.to_string(), font, t.text, room - ARROW_W);
    let name_w = NAME_PAD + galley.size().x + ARROW_W;
    // The name is a button: a ground under the pointer or while its list is open, and an
    // arrow after it.
    if title.lit || title.open {
        painter.rect_filled(name_rect(bar, left, name_w), 3.0, t.button);
    }
    let mid = bar.center().y;
    let arrow = pos2(left + NAME_PAD + galley.size().x + ARROW_W * 0.5, mid);
    painter.galley(pos2(left + NAME_PAD, mid - galley.size().y * 0.5), galley, t.text);
    kit::icon::Icon::Down.draw(painter, arrow, 10.0, if title.open { t.accent } else { t.dim });
    (name_w, chip.left())
}

/// The button that learns MIDI in `bar`, before the chip that begins at `chip`.
pub fn learn_rect(bar: Rect, chip: f32) -> Rect {
    Rect::from_center_size(pos2(chip - LEARN_W * 0.5 - 1.0, bar.center().y), vec2(LEARN_W - 2.0, 17.0))
}

/// The button of a window's name in `bar`, from `left`, `w` wide as it was drawn.
pub fn name_rect(bar: Rect, left: f32, w: f32) -> Rect {
    Rect::from_min_max(pos2(left, bar.top() + 2.0), pos2(left + w, bar.bottom() - 2.0))
}

/// Where the name's button begins: after the switch, or after *A | B*.
pub fn name_left(bypass: Rect, settings: Option<Rect>) -> f32 {
    settings.unwrap_or(bypass).right() + 4.0 - NAME_PAD
}

/// Where *A | B* are in `bar`, after the switch.
pub fn settings_rect(bar: Rect, bypass: Rect) -> Rect {
    let size = kit::twosettings::SIZE;
    Rect::from_min_size(pos2(bypass.right() + 3.0, bar.center().y - size.y * 0.5), size)
}

/// The bar's ground, drawn over the panel's top.
pub fn draw_bar_ground(painter: &Painter, t: &Theme, bar: Rect) {
    painter.rect_filled(bar, egui::CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 }, t.line);
}

/// A whole window's bar as the app draws one over the song: ground, switch, name, chip and
/// cross. `close` is the cross's state, `None` where there is no cross.
pub fn draw_bar(painter: &Painter, t: &Theme, bar: Rect, works: bool, title: &Title, close: Option<State>) -> f32 {
    let (bypass, cross) = bar_buttons(bar, false);
    draw_bar_ground(painter, t, bar);
    kit::button::bypass(painter, t, bypass.center(), kit::button::Bypass::Window, works);
    let end = if close.is_some() { cross.left() } else { bar.right() } - 4.0;
    let (w, _) = draw_title(painter, t, bar, name_left(bypass, None), end, title);
    if let Some(state) = close {
        kit::button::close(painter, t, cross, state);
    }
    w
}
