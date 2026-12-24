//! What can be dragged in a built-in's picture besides an EQ's bands and a multi-tap's steps
//! (the design page's `fxpanels`): the Compressor's threshold and ratio, the Gate's line, the
//! Octaver's levels and the Wah's pedal. Each is the value of a row under the picture.

use super::*;
use egui::Vec2;
use moody_dsp::fx::{ParamDesc, compressor, gate, octaver, wah};

/// Half as wide as a line or a dot is taken.
const REACH: f32 = 8.0;
pub const DOT: f32 = 4.5;

/// The Compressor's curve runs from here to 0 dB, both ways.
pub(super) const CURVE_LOW: f64 = -60.0;
/// The Gate's levels from here to 0 dB.
pub(super) const GATE_LOW: f32 = -80.0;
pub(super) const WAH_HZ: (f64, f64) = (100.0, 6000.0);
pub(super) const VOICES: [(u32, &str); 4] =
    [(octaver::SUB_2, "−2 oct"), (octaver::SUB_1, "−1 oct"), (octaver::DRY, "dry"), (octaver::UP_1, "+1 oct")];

/// The square of the Compressor's curve.
pub(super) fn curve_square(view: Rect) -> Rect {
    let side = (view.height() - 16.0).min(view.width() - 60.0);
    Rect::from_min_size(view.min + vec2(2.0, 2.0), vec2(side, side))
}

pub(super) fn curve_at(square: Rect, input: f64, output: f64) -> Pos2 {
    let to = |db: f64| ((db - CURVE_LOW) / -CURVE_LOW).clamp(0.0, 1.0) as f32;
    pos2(square.left() + square.width() * to(input), square.bottom() - square.height() * to(output))
}

/// The Gate's picture, and the part of it its levels are in.
pub(super) fn gate_plot(view: Rect) -> (Rect, Rect) {
    let area = Rect::from_min_max(view.min + vec2(2.0, 2.0), view.max - vec2(2.0, 13.0));
    (area, Rect::from_min_max(area.min + vec2(0.0, 4.0), area.max - vec2(0.0, 9.0)))
}

pub(super) fn gate_y(plot: Rect, db: f32) -> f32 {
    plot.bottom() - plot.height() * ((db - GATE_LOW) / -GATE_LOW).clamp(0.0, 1.0)
}

/// Where voice `n` of the Octaver has its bar.
pub(super) fn voice_slot(view: Rect, n: usize) -> Rect {
    let area = Rect::from_min_max(view.min + vec2(2.0, 2.0), view.max - vec2(2.0, 13.0));
    let inner = Rect::from_min_max(pos2(area.left() + 8.0, area.top() + 16.0), pos2(area.right() - 8.0, area.bottom() - 14.0));
    let w = inner.width() / VOICES.len() as f32;
    let x = inner.left() + w * n as f32;
    Rect::from_min_max(pos2(x + w * 0.25, inner.top()), pos2(x + w * 0.75, inner.bottom()))
}

pub(super) fn wah_plot(view: Rect) -> Rect {
    let area = Rect::from_min_max(view.min + vec2(2.0, 2.0), view.max - vec2(2.0, 13.0));
    Rect::from_min_max(pos2(area.left() + 6.0, area.top() + 16.0), pos2(area.right() - 6.0, area.bottom() - 3.0))
}

pub(super) fn wah_x(plot: Rect, hz: f64) -> f32 {
    plot.left() + plot.width() * ((hz / WAH_HZ.0).ln() / (WAH_HZ.1 / WAH_HZ.0).ln()).clamp(0.0, 1.0) as f32
}

/// The Wah's band, from one end of its pedal to the other.
pub(super) fn wah_band(plot: Rect, value: &dyn Fn(u32) -> f64) -> Rect {
    let range = value(wah::RANGE).round().clamp(0.0, (wah::RANGE_HZ.len() - 1) as f64) as usize;
    let (from, to) = wah::RANGE_HZ[range];
    Rect::from_x_y_ranges(wah_x(plot, from)..=wah_x(plot, to), plot.y_range())
}

/// What is dragged at `p` in the picture of `builtin` in `view`.
pub fn grip_at(builtin: &str, view: Rect, value: &dyn Fn(u32) -> f64, p: Pos2) -> Option<u32> {
    match builtin {
        "compressor" => {
            let square = curve_square(view);
            let [threshold, ratio] = curve_dots(square, value);
            // The ratio's dot first: with a high threshold the two are near each other.
            if (p - ratio).length() <= REACH + 2.0 && (p - ratio).length() <= (p - threshold).length() {
                return Some(compressor::RATIO);
            }
            (square.contains(p) && (p.x - threshold.x).abs() <= REACH).then_some(compressor::THRESHOLD)
        }
        "gate" => {
            let (_, plot) = gate_plot(view);
            let y = gate_y(plot, value(gate::THRESHOLD) as f32);
            (plot.x_range().contains(p.x) && (p.y - y).abs() <= REACH).then_some(gate::THRESHOLD)
        }
        "octaver" => (0..VOICES.len()).find(|n| voice_slot(view, *n).expand(3.0).contains(p)).map(|n| VOICES[n].0),
        "wah" if value(wah::MODE).round() == 0.0 => {
            let band = wah_band(wah_plot(view), value);
            band.expand2(vec2(REACH, 0.0)).contains(p).then_some(wah::PEDAL)
        }
        _ => None,
    }
}

/// Where the Compressor's two dots are on its curve: at the threshold, and at 0 dB for the ratio.
pub(super) fn curve_dots(square: Rect, value: &dyn Fn(u32) -> f64) -> [Pos2; 2] {
    let (threshold, ratio, knee) = (value(compressor::THRESHOLD), value(compressor::RATIO), value(compressor::KNEE));
    [threshold, 0.0].map(|x| curve_at(square, x, compressor::curve(x, threshold, ratio, knee)))
}

/// Whether `id` of `builtin` is dragged up and down, not sideways.
pub fn upright(builtin: &str, id: u32) -> bool {
    match builtin {
        "compressor" => id == compressor::RATIO,
        "wah" => false,
        _ => true,
    }
}

/// `desc` of `builtin`, which was `orig`, dragged `by` in its picture in `view`.
pub fn dragged(builtin: &str, view: Rect, desc: &ParamDesc, orig: f64, by: Vec2, value: &dyn Fn(u32) -> f64) -> f64 {
    let up = |height: f32, whole: f64| orig - (by.y / height) as f64 * whole;
    let to = match builtin {
        "compressor" if desc.id == compressor::RATIO => {
            // The curve's end follows the pointer: the ratio that brings 0 dB there.
            let threshold = value(compressor::THRESHOLD);
            let end = threshold - threshold / orig - (by.y / curve_square(view).height()) as f64 * -CURVE_LOW;
            if threshold > -0.05 {
                orig
            } else if end <= threshold {
                desc.max
            } else {
                -threshold / (end - threshold)
            }
        }
        "compressor" => orig + (by.x / curve_square(view).width()) as f64 * -CURVE_LOW,
        "gate" => up(gate_plot(view).1.height(), -GATE_LOW as f64),
        "octaver" => up(voice_slot(view, 0).height(), 100.0),
        "wah" => orig + (by.x / wah_band(wah_plot(view), value).width()) as f64 * 100.0,
        _ => orig,
    };
    to.clamp(desc.min, desc.max)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Rect = Rect { min: Pos2 { x: 10.0, y: 20.0 }, max: Pos2 { x: 230.0, y: 130.0 } };

    fn desc(builtin: &str, id: u32) -> ParamDesc {
        let builtin = moody_dsp::fx::BUILTINS.iter().find(|b| b.name == builtin).unwrap();
        *builtin.params.iter().find(|d| d.id == id).unwrap()
    }

    /// The value a dot is at follows the pointer: dragged from where it is, it is under it.
    #[test]
    fn the_compressors_dots_go_with_the_pointer() {
        let set = |threshold: f64, ratio: f64| {
            move |id: u32| match id {
                compressor::THRESHOLD => threshold,
                compressor::RATIO => ratio,
                _ => 0.0,
            }
        };
        let was = set(-30.0, 4.0);
        let [threshold, ratio] = curve_dots(curve_square(VIEW), &was);
        assert_eq!(grip_at("compressor", VIEW, &was, threshold), Some(compressor::THRESHOLD));
        assert_eq!(grip_at("compressor", VIEW, &was, ratio), Some(compressor::RATIO));
        let to = dragged("compressor", VIEW, &desc("compressor", compressor::RATIO), 4.0, vec2(0.0, -10.0), &was);
        let now = curve_dots(curve_square(VIEW), &set(-30.0, to))[1];
        assert!((now - ratio - vec2(0.0, -10.0)).length() < 0.1, "{ratio:?} to {now:?}");
        let to = dragged("compressor", VIEW, &desc("compressor", compressor::THRESHOLD), -30.0, vec2(12.0, 0.0), &was);
        let now = curve_dots(curve_square(VIEW), &set(to, 4.0))[0];
        assert!((now.x - threshold.x - 12.0).abs() < 0.1);
        // Below the threshold no ratio reaches: the most there is.
        let most = desc("compressor", compressor::RATIO).max;
        assert_eq!(dragged("compressor", VIEW, &desc("compressor", compressor::RATIO), 4.0, vec2(0.0, 90.0), &was), most);
    }

    #[test]
    fn a_wahs_pedal_is_dragged_only_while_a_pedal_plays_it() {
        let set = |mode: f64| {
            move |id: u32| {
                if id == wah::MODE {
                    mode
                } else if id == wah::PEDAL {
                    50.0
                } else {
                    0.0
                }
            }
        };
        let band = wah_band(wah_plot(VIEW), &set(0.0));
        assert_eq!(grip_at("wah", VIEW, &set(0.0), band.center()), Some(wah::PEDAL));
        assert_eq!(grip_at("wah", VIEW, &set(1.0), band.center()), None);
        let to = dragged("wah", VIEW, &desc("wah", wah::PEDAL), 50.0, vec2(band.width() * 0.25, 0.0), &set(0.0));
        assert!((to - 75.0).abs() < 0.01, "{to}");
    }
}
