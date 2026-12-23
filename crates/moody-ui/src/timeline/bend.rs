//! The dot on a fade's curve that bends it, and the one where the two curves of a crossfade
//! meet, which bends both (the design page, `fades`): where it lies, the bend that brings the
//! curve under the pointer, and the press on it in a track's own row. The Waveform view of the
//! Editor has the same dot (`editor/wave_handles.rs`).

use super::zones::{FADES_MIN_H, FADES_MIN_W};
use super::{Frame, Press};
use crate::app::App;
use crate::fademenu;
use crate::finer::FINE;
use crate::gestures::{Kind, SHIFT, lanes};
use crate::theme::Theme;
use eframe::egui::{Painter, Pos2, Rect, Shape, Stroke, pos2};
use moody_model::{Fade, FadeShape, ItemId, Track, TrackId};
use serde_json::json;

/// How near the dot a press takes it, points, and its radius: at rest, and lit.
pub(crate) const REACH: f32 = 8.0;
const DOT_R: f32 = 4.0;
const DOT_LIT_R: f32 = 5.0;
/// The least height and width of a fade with a dot: a smaller one has the list alone.
const MIN_H: f32 = 34.0;
const MIN_W: f32 = 30.0;

/// What a double click on a dot says where nothing is bent.
pub(crate) const FADE_STRAIGHT: &str =
    "the fade is straight already: a double click on its handle at the top goes to the next shape";
const CROSS_STRAIGHT: &str = "the crossfade is straight already: a double click beside the dot goes to the next shape";

/// How far along a fade of `shape` its dot lies, from its silent end: where a bend moves the
/// curve well. A logarithmic fade hardly moves in its middle, and an S-curve's never does.
fn along(shape: FadeShape) -> f64 {
    match shape {
        FadeShape::Logarithmic => 0.8,
        FadeShape::SCurve => 0.7,
        _ => 0.5,
    }
}

/// `fade` bent `by` more, in steps of a hundredth.
fn bent(fade: Fade, by: f64) -> Fade {
    Fade { bend: (((fade.bend + by) * 100.0).round() / 100.0).clamp(-1.0, 1.0), ..fade }
}

/// Where in `from..to` the rising `f` reaches `want`.
fn solve(from: f64, to: f64, want: f64, f: impl Fn(f64) -> f64) -> f64 {
    let (mut lo, mut hi) = (from, to);
    for _ in 0..30 {
        let mid = (lo + hi) * 0.5;
        if f(mid) < want { lo = mid } else { hi = mid }
    }
    (lo + hi) * 0.5
}

/// What a dot bends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Curve {
    /// A fade, and whether it is the fade in.
    Fade(Fade, bool),
    /// The fade out of a crossfade's earlier item and the fade in of its later one.
    Cross([Fade; 2]),
}

impl Curve {
    fn fades(self) -> Vec<(Fade, bool)> {
        match self {
            Curve::Fade(fade, inward) => vec![(fade, inward)],
            Curve::Cross([out, into]) => vec![(out, false), (into, true)],
        }
    }

    /// The bend a drag starts from: a crossfade's is that of its earlier side.
    fn bend(self) -> f64 {
        match self {
            Curve::Fade(fade, _) | Curve::Cross([fade, _]) => fade.bend,
        }
    }

    fn by(self, by: f64) -> Curve {
        let clamped = |fade: Fade| Fade { bend: (fade.bend + by).clamp(-1.0, 1.0), ..fade };
        match self {
            Curve::Fade(fade, inward) => Curve::Fade(clamped(fade), inward),
            Curve::Cross(fades) => Curve::Cross(fades.map(clamped)),
        }
    }

    fn is_bent(self) -> bool {
        self.fades().iter().any(|(fade, _)| fade.bend != 0.0)
    }

    /// Where the dot is: how far from the left, 0 to 1, and the level there.
    fn spot(self) -> (f64, f64) {
        match self {
            Curve::Fade(fade, inward) => {
                let u = along(fade.shape);
                (if inward { u } else { 1.0 - u }, fade.gain(u))
            }
            // Two S-curves meet halfway up however steep they are.
            Curve::Cross([out, into]) if out.shape == FadeShape::SCurve && into.shape == FadeShape::SCurve => {
                Curve::Fade(into, true).spot()
            }
            Curve::Cross([out, into]) => {
                let u = solve(0.0, 1.0, 0.0, |u| into.gain(u) - out.gain(1.0 - u));
                (u, into.gain(u))
            }
        }
    }

    /// How much bend brings the dot to `level`, or as near as a bend goes.
    fn to_level(self, level: f64) -> f64 {
        solve(-2.0, 2.0, level, |by| self.by(by).spot().1)
    }
}

/// A dot as it lies in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dot {
    pub curve: Curve,
    pub at: Pos2,
    /// The stretch the curve is drawn in: silence a point above its foot, full level a point
    /// under its top.
    pub area: Rect,
}

impl Dot {
    /// The dot of `curve` drawn in `area`; none where the fade is too small for one.
    pub(crate) fn new(curve: Curve, area: Rect) -> Option<Dot> {
        if area.width() < MIN_W || area.height() < MIN_H {
            return None;
        }
        let (across, level) = curve.spot();
        Some(Dot { curve, at: Self::place(area, across, level), area })
    }

    /// The dot of a fade of an item drawn in `r`, at `pps` points a second.
    pub(crate) fn of_fade(fade: Fade, inward: bool, r: Rect, pps: f64) -> Option<Dot> {
        let len = (fade.len * pps) as f32;
        let (from, to) = if inward { (r.left(), r.left() + len) } else { (r.right() - len, r.right()) };
        Dot::new(Curve::Fade(fade, inward), Rect::from_min_max(pos2(from, r.top()), pos2(to, r.bottom())))
    }

    fn place(area: Rect, across: f64, level: f64) -> Pos2 {
        pos2(area.left() + area.width() * across as f32, area.bottom() - 1.0 - level as f32 * (area.height() - 2.0))
    }

    fn near(&self, p: Pos2) -> bool {
        self.at.distance(p) <= REACH
    }

    /// How much more bend follows the pointer `dy` points down from the dot, so that the curve
    /// stays under it.
    pub(crate) fn dragged(&self, dy: f32) -> f64 {
        let level = self.curve.spot().1 - (dy / (self.area.height() - 2.0)) as f64;
        let by = self.curve.to_level(level.clamp(0.0, 1.0));
        bent(Fade { bend: self.curve.bend(), ..Fade::default() }, by).bend - self.curve.bend()
    }

    /// The dot, and while it is `lit` the shapes without their bend, dotted.
    pub(crate) fn draw(&self, painter: &Painter, t: &Theme, lit: bool) {
        if lit && self.curve.is_bent() {
            let ink = Stroke::new(1.0, t.text.gamma_multiply(0.5));
            let steps = ((self.area.width() / 4.0) as usize).clamp(8, 64);
            for (fade, inward) in self.curve.fades() {
                let plain = Fade { bend: 0.0, ..fade };
                let at = |n: usize| {
                    let u = n as f64 / steps as f64;
                    Self::place(self.area, u, plain.gain(if inward { u } else { 1.0 - u }))
                };
                painter.extend(Shape::dashed_line(&(0..=steps).map(at).collect::<Vec<_>>(), ink, 2.0, 3.0));
            }
        }
        let fill = if lit { t.accent } else { t.panel };
        painter.circle(self.at, if lit { DOT_LIT_R } else { DOT_R }, fill, Stroke::new(1.5, t.accent));
    }
}

/// Whose dot it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum On {
    /// A fade of an item, the fade in or the fade out.
    Fade {
        item: ItemId,
        inward: bool,
    },
    Cross {
        earlier: ItemId,
        later: ItemId,
    },
}

/// The dot of a crossfade whose curves are drawn between `x` and `y` (`draw_crossfade`, whose
/// curves lie a point lower than a fade's).
pub(super) fn cross_dot(fades: [Fade; 2], (x0, x1): (f32, f32), (y0, y1): (f32, f32)) -> Option<Dot> {
    Dot::new(Curve::Cross(fades), Rect::from_min_max(pos2(x0, y0 + 1.0), pos2(x1, y1 + 1.0)))
}

impl App {
    /// The dot at `p` in a track's own row.
    pub(crate) fn bend_at(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)]) -> Option<(On, Dot)> {
        // The crossfade lies over the items' own fades, and its dot is the one that shows.
        let cross = match (self.crossfade_at(lanes, p, rows), self.cut_at(lanes, p, rows)) {
            (Some((x, _)), _) => Some((x.earlier, x.later, (x.start, x.end))),
            (_, Some(cut)) => Some((cut.left, cut.right, (cut.at - cut.fade * 0.5, cut.at + cut.fade * 0.5))),
            _ => None,
        };
        let (track, y) = self.own_row_at(lanes, p, rows)?;
        if let Some((earlier, later, span)) = cross {
            let dot = {
                let find = |id| track.items().find(|i| i.id == id);
                let x = (self.x_of(lanes, span.0), self.x_of(lanes, span.1));
                cross_dot([find(earlier)?.fade_out, find(later)?.fade_in], x, y)?
            };
            return dot.near(p).then_some((On::Cross { earlier, later }, dot));
        }
        let id = self.item_hit(lanes, p, rows)?;
        let item = track.items().find(|i| i.id == id)?;
        // A piece that lies muted beneath what plays shows no fades.
        if item.is_midi() || (track.has_takes() && item.mute) {
            return None;
        }
        let r = Rect::from_min_max(pos2(self.x_of(lanes, item.start), y.0), pos2(self.x_of(lanes, item.end()) - 1.0, y.1));
        let dots = [(item.fade_in, true), (item.fade_out, false)].map(|(fade, inward)| (inward, self.fade_dot(fade, inward, r)));
        dots.into_iter().filter_map(|(inward, dot)| Some((On::Fade { item: id, inward }, dot?))).find(|(_, dot)| dot.near(p))
    }

    /// The dot of a fade of an item drawn in `r` in a track's own row.
    pub(super) fn fade_dot(&self, fade: Fade, inward: bool, r: Rect) -> Option<Dot> {
        let room = fade.len > 0.0 && r.width() >= FADES_MIN_W && r.height() >= FADES_MIN_H;
        Dot::of_fade(fade, inward, r, self.pps).filter(|_| room)
    }

    /// The track whose own row `p` is in, and between which heights its items are drawn.
    fn own_row_at(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)]) -> Option<(&Track, (f32, f32))> {
        let row = self.spot(p.y - lanes.top() + self.scroll_y).filter(|spot| spot.lane.is_none())?.row;
        let track = self.session.project().track(rows.get(row)?.0)?;
        let place = self.track_rows().get(row).map(|r| (r.top, r.h))?;
        let top = lanes.top() - self.scroll_y + place.0;
        Some((track, (top + super::overview::own_drop(track) + 2.0, top + place.1 - 3.0)))
    }

    /// A press on a dot: what it bends is selected, unless it is among what is.
    pub(super) fn press_bend(&mut self, f: &Frame, p: Pos2) -> bool {
        let Some((on, dot)) = f.hits.bend else { return false };
        let selected = self.session.group_selection().items;
        match on {
            On::Fade { item, .. } => {
                self.press_on(lanes::FADE_BEND);
                if !selected.contains(&item) {
                    self.session.view_mut().selection.items = [item].into();
                }
            }
            On::Cross { earlier, later } => {
                self.press_on(lanes::XFADE_BEND);
                self.session.view_mut().selection.items = [earlier, later].into();
            }
        }
        self.press = Press::Bend { on, dot, at: p, moved: false };
        true
    }

    /// A drag of a dot up or down: the curve stays under the pointer.
    pub(super) fn drag_bend(&mut self, p: Pos2, fine: bool) {
        let Press::Bend { on, dot, at, moved } = &mut self.press else { return };
        if !*moved && (p.y - at.y).abs() < 2.0 {
            return;
        }
        *moved = true;
        let (on, dot) = (*on, *dot);
        let by = dot.dragged(self.finer.moved(p, fine, FINE).y);
        self.does_live(Kind::Drag, SHIFT);
        match on {
            On::Fade { inward, .. } => {
                let id = if inward { fademenu::SET_IN } else { fademenu::SET_OUT };
                self.preview(id, json!({ "bend": dot.curve.bend() + by }));
            }
            On::Cross { .. } => self.preview("crossfade.adjust_bend", json!({ "by": by })),
        }
    }

    /// A dot let go where it was pressed: the second time soon after the first, what it bends
    /// is straight again.
    pub(super) fn click_bend(&mut self, on: On, dot: &Dot, now: f64) {
        self.does(Kind::Click);
        if !self.bend_click.second(on, now) {
            return;
        }
        self.does(Kind::Double);
        if !dot.curve.is_bent() {
            self.message = if let On::Fade { .. } = on { FADE_STRAIGHT } else { CROSS_STRAIGHT }.into();
            return;
        }
        let id = match on {
            On::Fade { inward: true, .. } => fademenu::SET_IN,
            On::Fade { .. } => fademenu::SET_OUT,
            On::Cross { .. } => fademenu::BEND_CROSS,
        };
        self.act(id, json!({ "bend": 0.0 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fade(shape: FadeShape, bend: f64) -> Fade {
        Fade { len: 1.0, shape, bend }
    }

    #[test]
    fn a_drag_puts_the_curve_under_the_pointer_for_every_shape_on_a_fade_and_on_a_crossfade() {
        let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 402.0));
        for shape in FadeShape::ALL {
            for curve in [
                Curve::Fade(fade(shape, 0.0), true),
                Curve::Fade(fade(shape, 0.2), false),
                Curve::Cross([fade(shape, 0.0), fade(shape, 0.0)]),
            ] {
                let dot = Dot::new(curve, area).unwrap();
                for dy in [-14.0, 14.0] {
                    let to = Dot::new(curve.by(dot.dragged(dy)), area).unwrap();
                    // A hundredth of a bend is at most a few points of so tall a fade.
                    assert!((to.at.y - dot.at.y - dy).abs() < 4.0, "{shape:?} {curve:?} {dy}: {} → {}", dot.at.y, to.at.y);
                }
                assert_eq!(dot.dragged(0.0).abs(), 0.0, "{shape:?}: held still it stays");
            }
        }
    }

    #[test]
    fn a_long_way_stops_at_the_end_of_the_range_and_a_small_fade_has_no_dot() {
        let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 60.0));
        let dot = Dot::new(Curve::Fade(fade(FadeShape::Linear, 0.3), true), area).unwrap();
        assert!((dot.dragged(-500.0) - 0.7).abs() < 1e-9 && (dot.dragged(500.0) + 1.3).abs() < 1e-9);
        assert!(Dot::new(dot.curve, Rect::from_min_max(pos2(0.0, 0.0), pos2(20.0, 60.0))).is_none());
        assert!(Dot::new(dot.curve, Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 20.0))).is_none());
    }
}
