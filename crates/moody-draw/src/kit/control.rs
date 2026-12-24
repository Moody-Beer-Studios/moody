//! The controls of a MIDI controller as its panel draws them (the design page's
//! `controller`): a dial with its value on an arc, a fader or strip in its groove, a pad or
//! button, a keyboard, the two lines under a control that say what it plays, and the frames
//! it wears while it is laid out or tied.
//!
//! All sizes are at the panel's first size, where a step of its grid is `STEP` points; `s` is
//! how much larger it is shown. `Parts` says where the parts of a control are, for its
//! drawing and its presses.

use super::state::State;
use crate::scroll::fitted;
use crate::theme::Theme;
use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

/// A step of the grid, points.
pub const STEP: f32 = 12.0;
/// The dial's box, its arc and the disc inside it.
pub const DIAL: f32 = 36.0;
const ARC_R: f32 = 15.0;
const ARC_W: f32 = 3.0;
const DISC_R: f32 = 10.5;
const POINTER: (f32, f32) = (4.0, 9.5);
/// How far the dial turns each way from the top, in degrees.
const TURN: f32 = 135.0;
/// The ring where the real one stands.
const RING_R: f32 = 3.4;
const RING_W: f32 = 1.6;
/// The two lines under a control: their fonts and heights.
const NAME_FONT: f32 = 10.5;
const NAME_H: f32 = 13.0;
const UNDER_FONT: f32 = 9.5;
const UNDER_H: f32 = 12.0;
/// The groove of a fader or strip, and what is kept over and under it.
const GROOVE_W: f32 = 18.0;
const GROOVE_PAD: f32 = 4.0;
const GROOVE_FOOT: f32 = 28.0;
const CAP_H: f32 = 5.0;
const CAP_OUT: f32 = 3.0;
const PAD_IN: f32 = 2.0;
const PAD_R: f32 = 5.0;
const FRAME_R: f32 = 6.0;
/// The corner that sizes a control.
const CORNER: f32 = 10.0;
/// How far a black key goes down, and how wide it is of a white one.
const BLACK_H: f32 = 0.6;
const BLACK_W: f32 = 0.6;

/// Where a control that turns or slides stands.
#[derive(Clone, Copy, Debug, Default)]
pub struct Turn {
    /// 0 to 1.
    pub at: f32,
    /// Where the real one stands, while the value waits for it to pass.
    pub ring: Option<f32>,
    /// The colour of what it plays; none where it plays nothing.
    pub colour: Option<Color32>,
}

/// What a control plays, in the two lines on or under it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Label<'a> {
    pub name: &'a str,
    pub under: &'a str,
    /// The line under is a value that moves now.
    pub moves: bool,
    /// It plays nothing: the name is faint.
    pub free: bool,
}

/// How a control stands on its panel, by the ground and line around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    /// What it plays is lit in its effect's window.
    Lit,
    /// It waits for a setting to be pressed.
    Waits,
    /// It can be moved.
    Loose,
    /// It is chosen, to be moved.
    Chosen,
    /// It cannot be let go here.
    Clash,
}

/// Where the parts of a control in its rect are: what is turned or struck, and its lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    pub control: Rect,
    pub label: Rect,
}

/// A knob: the dial at the top, its lines under it.
pub fn knob(rect: Rect, s: f32) -> Parts {
    let control = Rect::from_min_size(pos2(rect.center().x - DIAL * s * 0.5, rect.top()), Vec2::splat(DIAL * s));
    let label = Rect::from_min_max(pos2(rect.left(), control.bottom()), rect.max);
    Parts { control, label: label.intersect(Rect::from_min_size(label.min, vec2(label.width(), (NAME_H + UNDER_H) * s))) }
}

/// A fader or strip: its groove, and its lines at the foot where it has them.
pub fn slide(rect: Rect, named: bool, s: f32) -> Parts {
    let foot = if named { GROOVE_FOOT } else { GROOVE_PAD } * s;
    let control = Rect::from_min_max(
        pos2(rect.center().x - GROOVE_W * s * 0.5, rect.top() + GROOVE_PAD * s),
        pos2(rect.center().x + GROOVE_W * s * 0.5, rect.bottom() - foot),
    );
    let label = Rect::from_min_max(pos2(rect.left(), rect.bottom() - (NAME_H + UNDER_H) * s), rect.max);
    Parts { control, label: if named { label } else { Rect::NOTHING } }
}

/// A pad or button: struck anywhere but on its lines, which stand in its middle.
pub fn pad(rect: Rect, s: f32) -> Parts {
    let control = rect.shrink(PAD_IN * s);
    let lines = vec2(control.width() - 6.0 * s, ((NAME_H + UNDER_H) * s).min(control.height()));
    Parts { control, label: Rect::from_center_size(control.center(), lines) }
}

/// The corner of a chosen control that sizes it.
pub fn corner(rect: Rect) -> Rect {
    Rect::from_center_size(rect.max - Vec2::splat(1.0), Vec2::splat(CORNER))
}

fn on_arc(c: Pos2, r: f32, at: f32) -> Pos2 {
    let a = ((at * 2.0 - 1.0) * TURN).to_radians();
    c + vec2(r * a.sin(), -r * a.cos())
}

fn arc(painter: &Painter, c: Pos2, to: f32, s: f32, colour: Color32) {
    let steps = (to * 48.0).ceil().max(1.0) as usize;
    let line = (0..=steps).map(|n| on_arc(c, ARC_R * s, to * n as f32 / steps as f32)).collect();
    painter.add(Shape::line(line, Stroke::new(ARC_W * s, colour)));
    for end in [0.0, to] {
        painter.circle_filled(on_arc(c, ARC_R * s, end), ARC_W * s * 0.5, colour);
    }
}

/// A dial in `rect`: what it plays filled along its arc, in its colour.
pub fn dial(painter: &Painter, t: &Theme, rect: Rect, turn: &Turn, state: State, s: f32) {
    let c = rect.center();
    let at = turn.at.clamp(0.0, 1.0);
    arc(painter, c, 1.0, s, t.button);
    if let Some(colour) = turn.colour.filter(|_| at > 0.004) {
        arc(painter, c, at, s, colour);
    }
    let tied = turn.colour.is_some();
    let disc = match state {
        State::Rest | State::NotNow => {
            if tied {
                t.button_hover
            } else {
                t.button
            }
        }
        _ => t.button_press,
    };
    painter.circle_filled(c, DISC_R * s, disc);
    let ink = if tied { t.text } else { t.faint };
    painter.line_segment([on_arc(c, POINTER.0 * s, at), on_arc(c, POINTER.1 * s, at)], Stroke::new(2.0 * s, ink));
    if let Some(ring) = turn.ring {
        painter.circle(on_arc(c, ARC_R * s, ring.clamp(0.0, 1.0)), RING_R * s, t.panel, Stroke::new(RING_W * s, t.accent));
    }
}

/// How far the cap of a slide in `groove` goes, points.
pub fn slide_travel(groove: Rect) -> f32 {
    groove.height().max(1.0)
}

/// A fader or strip in its `groove`, filled up to its cap where it plays something.
pub fn groove(painter: &Painter, t: &Theme, groove: Rect, turn: &Turn, state: State, s: f32) {
    let r = 4.0 * s;
    painter.rect_filled(groove, r, t.groove);
    let y = |at: f32| groove.bottom() - groove.height() * at.clamp(0.0, 1.0);
    if let Some(colour) = turn.colour {
        painter.rect_filled(Rect::from_min_max(pos2(groove.left(), y(turn.at)), groove.max), r, colour.gamma_multiply(0.55));
    }
    if let Some(ring) = turn.ring {
        painter.circle(pos2(groove.center().x, y(ring)), RING_R * s, t.panel, Stroke::new(RING_W * s, t.accent));
    }
    let cap = Rect::from_center_size(pos2(groove.center().x, y(turn.at)), vec2(groove.width() + 2.0 * CAP_OUT * s, CAP_H * s));
    let ink = if turn.colour.is_some() || state != State::Rest { t.text } else { t.dim };
    painter.rect_filled(cap, 2.0 * s, ink);
}

/// A pad or button's ground: `lit` along its foot while the switch it plays is on, filled
/// while it is `down`.
pub fn pad_ground(painter: &Painter, t: &Theme, control: Rect, turn: &Turn, (lit, down): (bool, bool), state: State, s: f32) {
    let colour = turn.colour.unwrap_or(t.accent);
    let ground = match (down, state) {
        (true, _) => colour,
        (_, State::Hover | State::Press) => t.button_hover,
        _ if turn.colour.is_some() => t.button,
        _ => t.button.gamma_multiply(0.45),
    };
    painter.rect_filled(control, PAD_R * s, ground);
    if lit && !down {
        let foot = Rect::from_min_max(pos2(control.left(), control.bottom() - 3.0 * s), control.max);
        let r = (PAD_R * s) as u8;
        painter.rect_filled(foot, CornerRadius { nw: 0, ne: 0, sw: r, se: r }, colour);
    }
}

/// The two lines of a control in `rect`, on a pad that is `down` in the ink of its fill.
pub fn label(painter: &Painter, t: &Theme, rect: Rect, label: &Label, (down, state): (bool, State), s: f32) {
    if state == State::Hover && !down {
        painter.rect_filled(rect, 3.0, t.button);
    }
    let clip = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let of = |ink: Color32| if down { t.on_ink } else { ink };
    let name = if label.free { t.faint } else { t.text };
    let under = if label.moves { t.accent } else { t.faint };
    let whole = (NAME_H + UNDER_H) * s;
    let y = rect.center().y - whole * 0.5;
    let lines = [
        (label.name, y + NAME_H * s * 0.5, FontId::proportional(NAME_FONT * s), name),
        (label.under, y + (NAME_H + UNDER_H * 0.5) * s, FontId::proportional(UNDER_FONT * s), under),
    ];
    for (text, y, font, ink) in lines {
        if !text.is_empty() {
            let galley = fitted(&clip, text.to_string(), font, of(ink), rect.width() - 2.0);
            clip.galley(pos2(rect.center().x - galley.size().x * 0.5, y - galley.size().y * 0.5), galley, of(ink));
        }
    }
}

/// Whether `note` is a black key.
pub fn is_black(note: u8) -> bool {
    matches!(note % 12, 1 | 3 | 6 | 8 | 10)
}

/// The keys from `low` on, `count` of them, in `rect`: the white ones, then the black ones,
/// which lie over them.
pub fn keys(rect: Rect, low: u8, count: u8, s: f32) -> Vec<(u8, Rect)> {
    let rect = Rect::from_min_max(rect.min + vec2(0.0, PAD_IN * s), rect.max);
    let notes = || (0..count).map(move |n| low.saturating_add(n));
    let whites = notes().filter(|n| !is_black(*n)).count().max(1);
    let w = rect.width() / whites as f32;
    let (mut white, mut black, mut nth) = (Vec::new(), Vec::new(), 0.0);
    for note in notes() {
        let x = rect.left() + nth * w;
        if is_black(note) {
            let left = (x - BLACK_W * 0.5 * w).max(rect.left());
            let right = (x + BLACK_W * 0.5 * w).min(rect.right());
            black.push((note, Rect::from_min_max(pos2(left, rect.top()), pos2(right, rect.top() + rect.height() * BLACK_H))));
        } else {
            white.push((note, Rect::from_min_size(pos2(x, rect.top()), vec2(w, rect.height()))));
            nth += 1.0;
        }
    }
    white.extend(black);
    white
}

/// The key of `keys` at `p`: a black one before the white one under it.
pub fn key_at(keys: &[(u8, Rect)], p: Pos2) -> Option<u8> {
    keys.iter().rev().find(|(_, r)| r.contains(p)).map(|(note, _)| *note)
}

/// A key `is_black` or white, filled with the accent while it is `down`; `name` at its foot.
pub fn key(painter: &Painter, t: &Theme, rect: Rect, black: bool, down: bool, name: &str, s: f32) {
    let r = (if black { 3.0 } else { 4.0 } * s) as u8;
    let round = CornerRadius { nw: 0, ne: 0, sw: r, se: r };
    let ground = if black { t.piano_black } else { t.piano_white };
    painter.rect_filled(rect, round, if down { t.accent } else { ground });
    if !black {
        painter.rect_stroke(rect, round, Stroke::new(1.0, t.line), StrokeKind::Inside);
    }
    if !name.is_empty() {
        let at = pos2(rect.center().x, rect.bottom() - 7.0 * s);
        painter.text(at, Align2::CENTER_CENTER, name, FontId::monospace(9.0 * s), if down { t.on_ink } else { t.piano_ink });
    }
}

/// The ground under a control, and its line: before the control.
pub fn frame(painter: &Painter, t: &Theme, rect: Rect, frame: Frame) {
    let (tint, line) = match frame {
        Frame::Lit => (0.13, None),
        Frame::Waits => (0.08, Some((1.5, t.accent))),
        Frame::Loose => (0.0, Some((1.0, t.button_hover))),
        Frame::Chosen => (0.12, Some((1.5, t.accent))),
        Frame::Clash => (0.12, Some((1.5, t.armed))),
    };
    painter.rect_filled(rect, FRAME_R, t.panel);
    painter.rect_filled(rect, FRAME_R, t.accent.gamma_multiply(tint));
    if let Some((w, colour)) = line {
        painter.rect_stroke(rect, FRAME_R, Stroke::new(w, colour), StrokeKind::Inside);
    }
}

/// The corner that sizes the one chosen.
pub fn size_corner(painter: &Painter, t: &Theme, rect: Rect) {
    painter.rect_filled(corner(rect), 3.0, t.accent);
}

/// The dots of the grid in `board`, a step `step` apart, while it is laid out.
pub fn grid(painter: &Painter, t: &Theme, board: Rect, step: f32) {
    let (across, down) = ((board.width() / step).round() as i32, (board.height() / step).round() as i32);
    for y in 0..=down {
        for x in 0..=across {
            let at = board.min + vec2(x as f32, y as f32) * step;
            painter.rect_filled(Rect::from_center_size(at, Vec2::splat(1.5)), 0.0, t.bar_line);
        }
    }
}

/// Whether the controller is there: a filled dot, or an empty ring.
pub fn connected(painter: &Painter, t: &Theme, centre: Pos2, there: bool) {
    if there {
        painter.circle_filled(centre, 3.5, t.meter);
    } else {
        painter.circle_stroke(centre, 2.8, Stroke::new(1.5, t.armed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keyboard_s_white_keys_fill_it_and_a_black_one_is_found_over_them() {
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(576.0, 84.0));
        let keys = keys(rect, 48, 25, 1.0);
        assert_eq!((keys.len(), keys.iter().filter(|(n, _)| !is_black(*n)).count()), (25, 15));
        assert!((keys[14].1.right() - rect.right()).abs() < 0.01 && keys[14].0 == 72);
        let (_, sharp) = keys.iter().find(|(n, _)| *n == 49).unwrap();
        assert_eq!(key_at(&keys, sharp.center()), Some(49));
        assert_eq!(key_at(&keys, pos2(sharp.center().x + 1.0, rect.bottom() - 2.0)), Some(50));
    }

    #[test]
    fn a_control_s_parts_lie_inside_it_and_its_lines_do_not_cover_what_is_turned() {
        let rect = Rect::from_min_size(pos2(5.0, 5.0), vec2(60.0, 72.0));
        for parts in [knob(rect, 1.0), slide(rect, true, 1.0)] {
            assert!(rect.contains_rect(parts.control) && rect.contains_rect(parts.label), "{parts:?}");
            assert!(!parts.control.shrink(0.1).intersects(parts.label.shrink(0.1)), "{parts:?}");
        }
        assert!(pad(rect, 1.0).control.contains_rect(pad(rect, 1.0).label));
    }
}
