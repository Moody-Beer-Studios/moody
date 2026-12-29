//! An effect's two settings and its matched level (the design page, section `compare`): *A | B*
//! in the bar of its window, the one heard lit, and the row of its level with the switch that
//! matches it. The switch is a row's own (`param::switch_rect`); while it listens, the row says
//! so in the place of its value.

use super::state::State;
use super::{button, font, param};
use crate::theme::Theme;
use egui::{Align2, FontId, Painter, Rect, Vec2, pos2, vec2};

/// The two letters with the ground about them, and the room they take in a bar.
pub const SIZE: Vec2 = vec2(40.0, 20.0);
pub const ROOM: f32 = SIZE.x + 6.0;
const CELL: Vec2 = vec2(18.0, 16.0);
/// The row of a level under a panel's rows, with the line over it.
pub const FOOT_H: f32 = param::HEIGHT + 7.0;

/// Where A and B are in `rect`, `SIZE` big.
pub fn cells(rect: Rect) -> [Rect; 2] {
    let cell = |n: f32| Rect::from_min_size(rect.min + vec2(2.0 + n * CELL.x, 2.0), CELL);
    [cell(0.0), cell(1.0)]
}

/// *A | B*: B lit when it is `on_b` that is heard, and faint while there is no second setting.
pub fn letters(painter: &Painter, t: &Theme, rect: Rect, on_b: bool, two: bool, state: [State; 2]) {
    painter.rect_filled(rect, 5.0, t.groove);
    for (n, (text, cell)) in ["A", "B"].into_iter().zip(cells(rect)).enumerate() {
        let on = on_b == (n == 1);
        let ink = match (on, state[n]) {
            (true, _) => t.bg,
            (false, State::Hover | State::Press) => t.text,
            (false, _) if two => t.dim,
            (false, _) => t.faint,
        };
        if on {
            painter.rect_filled(cell, 4.0, t.accent);
        }
        let font = if on || two { font::bold(10.0) } else { FontId::proportional(10.0) };
        painter.text(cell.center(), Align2::CENTER_CENTER, text, font, ink);
    }
}

/// The switch of a level's row in `rect`, beside its bar.
pub fn switch(painter: &Painter, t: &Theme, rect: Rect, word: &str, state: State, on: bool) {
    button::text(painter, t, rect, word, state, on);
}

/// What a level's row says in the place of its value while its fx is listened to.
pub fn says(painter: &Painter, t: &Theme, row: Rect, text: &str) {
    let at = pos2(row.right(), row.top() + param::LINE);
    painter.text(at, Align2::RIGHT_CENTER, text, FontId::proportional(10.5), t.accent);
}
