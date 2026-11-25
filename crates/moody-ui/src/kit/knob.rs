//! The pan knob (the design page, sections `headers` and `mouse`): one knob, the same on a
//! track's header and on a mixer strip, a little smaller in the header. A ring open at the
//! foot, lit from the top to where the track stands, so hard left and hard right read at
//! a glance, and its position beside it in the strip's words (C, L30, R100).
//!
//! As built, in a track's header (`timeline/header.rs` `draw_pan`) and on a mixer strip
//! (`mixer/draw.rs`): each layout gives it `Knob::width`, and a drag turns it with
//! `dragged`: up or right turns it right, ⇧ finer, a double click centres it.

use super::state::State;
use crate::theme::Theme;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

/// Where the knob is drawn: its ring's box, its height with the ground, and the gap before
/// its text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Knob {
    /// On a track's header's second line.
    Header,
    /// On a mixer strip.
    Strip,
}

/// How far the ring turns each way from the top, in degrees.
const TURN: f32 = 135.0;
/// The ring's drawing, in the 17-point box the design page draws it in: the ring's radius,
/// and the pointer's ends from the centre.
const BOX: f32 = 17.0;
const RING: f32 = 7.0;
const POINTER: (f32, f32) = (2.5, 6.5);
/// The text's size and its room, wide enough for "R100" in mono.
pub(crate) const TEXT_FONT: f32 = 9.5;
pub(crate) const TEXT_W: f32 = 22.0;
pub(crate) const KNOB_R: f32 = 4.0;
/// How far a drag goes from hard left to hard right, in points, as the header's pan.
pub(crate) const TRAVEL: f32 = 52.0;

impl Knob {
    /// The ring's box, its side in points.
    pub(crate) const fn ring(self) -> f32 {
        match self {
            Knob::Header => 13.0,
            Knob::Strip => 18.0,
        }
    }

    pub(crate) const fn height(self) -> f32 {
        match self {
            Knob::Header => 17.0,
            Knob::Strip => 22.0,
        }
    }

    const fn gap(self) -> f32 {
        match self {
            Knob::Header => 2.0,
            Knob::Strip => 3.0,
        }
    }

    /// The knob's width with its text.
    pub(crate) const fn width(self) -> f32 {
        1.0 + self.ring() + self.gap() + TEXT_W + 1.0
    }
}

/// The point on a circle of `r` around `c` at `deg` from the top, clockwise.
fn at(c: Pos2, r: f32, deg: f32) -> Pos2 {
    let a = deg.to_radians();
    c + vec2(r * a.sin(), -r * a.cos())
}

/// The arc of `r` around `c` from `from` to `to` degrees.
fn arc(c: Pos2, r: f32, from: f32, to: f32) -> Vec<Pos2> {
    let steps = ((to - from).abs() / 9.0).ceil().max(1.0) as usize;
    (0..=steps).map(|n| at(c, r, from + (to - from) * n as f32 / steps as f32)).collect()
}

/// The position in the strip's words: C, L30, R100.
pub(crate) fn pan_text(pan: f32) -> String {
    crate::mixer::pan_text(pan as f64)
}

/// The pan knob in `rect`, at `pan` from -1 (hard left) to 1, its position beside it when
/// `rect` is `knob.width()` wide, its ring alone when narrower. `quiet` is a header's row
/// that is neither under the pointer nor selected: a knob at the centre is then faint, so
/// that a row says what is unusual about it without shouting what is normal.
pub(crate) fn pan(painter: &Painter, t: &Theme, rect: Rect, knob: Knob, pan: f32, state: State, quiet: bool) {
    let lifted = matches!(state, State::Hover | State::Press);
    if lifted {
        painter.rect_filled(rect, KNOB_R, t.button_hover);
    }
    let fade = |c: Color32| if state == State::NotNow { c.gamma_multiply(super::state::NOT_NOW) } else { c };
    let centred = (pan * 100.0).round() == 0.0;
    let ink = fade(match (centred, quiet, lifted) {
        (_, _, true) | (false, _, _) => t.text,
        (true, true, false) => t.faint,
        (true, false, false) => t.dim,
    });
    let side = knob.ring();
    let scale = side / BOX;
    let c = pos2(rect.left() + 1.0 + side * 0.5, rect.center().y);
    let track = fade(t.faint.gamma_multiply(0.55));
    painter.add(Shape::line(arc(c, RING * scale, -TURN, TURN), Stroke::new(2.0 * scale, track)));
    let a = pan.clamp(-1.0, 1.0) * TURN;
    if !centred {
        painter.add(Shape::line(arc(c, RING * scale, 0.0, a), Stroke::new(2.0 * scale, ink)));
    }
    let stroke = Stroke::new(1.6 * scale, ink);
    painter.line_segment([at(c, POINTER.0 * scale, a), at(c, POINTER.1 * scale, a)], stroke);
    // Round ends, as the design page draws them.
    for p in [at(c, RING * scale, -TURN), at(c, RING * scale, TURN)] {
        painter.circle_filled(p, scale, track);
    }
    // Its position beside it, where `rect` has room for it.
    if rect.width() + 0.5 < knob.width() {
        return;
    }
    let x = c.x + side * 0.5 + knob.gap();
    painter.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, pan_text(pan), FontId::monospace(TEXT_FONT), ink);
}

/// Where a drag that began at `orig` has turned the knob, `moved` from its press: up or
/// right turns it right, ⇧ (`fine`) a tenth as far.
pub(crate) fn dragged(orig: f64, moved: Vec2, fine: bool) -> f64 {
    let along = moved.x - moved.y;
    let scale = if fine { 0.1 } else { 1.0 };
    (orig + (along / TRAVEL * 2.0 * scale) as f64).clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_up_or_right_turns_the_knob_right_and_shift_turns_it_a_tenth_as_far() {
        assert_eq!(dragged(0.0, vec2(TRAVEL * 0.5, 0.0), false), 1.0);
        assert_eq!(dragged(0.0, vec2(0.0, -TRAVEL * 0.5), false), 1.0);
        assert_eq!(dragged(0.0, vec2(-TRAVEL * 0.25, 0.0), false), -0.5);
        assert!((dragged(0.0, vec2(TRAVEL * 0.5, 0.0), true) - 0.1).abs() < 1e-6);
        assert_eq!(dragged(0.9, vec2(TRAVEL, 0.0), false), 1.0);
    }

    #[test]
    fn the_ring_is_open_at_the_foot_and_the_pointer_stands_at_the_top_when_centred() {
        let c = pos2(10.0, 10.0);
        let ring = arc(c, RING, -TURN, TURN);
        // Every point of the ring is above the foot's gap.
        let gap = at(c, RING, 180.0);
        assert!(ring.iter().all(|p| (*p - gap).length() > 4.0), "{ring:?}");
        assert!((at(c, POINTER.1, 0.0) - pos2(10.0, 10.0 - POINTER.1)).length() < 1e-4);
        assert_eq!(pan_text(-0.3), "L30");
        assert_eq!(pan_text(0.0), "C");
    }
}
