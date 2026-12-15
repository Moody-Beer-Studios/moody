//! The level block (Track Headers Compared, `#try`): a track's meter and its volume in one
//! box at the right end of its header. The fill is the level now, the two small triangles
//! are the handle where the volume stands, a line holds the loudest of the last seconds,
//! and the mark at its end stays lit once the track has clipped. Under 20 points wide it is
//! its thin form: a meter the row's height, upright, with the same parts.
//!
//! As built, in a track's header (`timeline/header.rs`): the layout gives it one of the
//! three widths, a drag sets the volume with `dragged` (sideways on the block, up and down
//! on the thin form), and a press on `clip_mark` clears the mark.

use super::state::State;
use crate::theme::Theme;
use eframe::egui::{Align2, Color32, CornerRadius, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// The block's height, and its widths: from a header of 300 points, from 236, and the thin
/// meter below that.
pub(crate) const H: f32 = 16.0;
pub(crate) const WIDE: f32 = 64.0;
pub(crate) const MID: f32 = 40.0;
pub(crate) const THIN: f32 = 10.0;
/// Under this width the block is drawn upright.
const UPRIGHT_UNDER: f32 = 20.0;
const R: f32 = 3.0;
/// The clip mark: the last points of the block, or the first of the thin form.
const CLIP_W: f32 = 4.0;
const CLIP_H: f32 = 3.0;
/// The handle's triangles: half their width, and how far they reach in.
const HANDLE: f32 = 4.0;
const HANDLE_THIN: f32 = 3.0;
/// How much is left of the fill's colours, and of the handle at rest.
const FILL: f32 = 0.8;
const HANDLE_REST: f32 = 0.7;
/// The least a drag takes from the foot of the law to its top: a narrow block is not twitchy.
pub(crate) const LEAST_SPAN: f32 = 60.0;
pub(crate) const LEAST_RISE: f32 = 30.0;
pub(crate) const VALUE_FONT: f32 = 10.0;
/// The value's line under the block.
pub(crate) const VALUE_H: f32 = 12.0;

/// Where a level stands along the block, dB against 0 to 1: the page's law, which gives
/// the top 24 dB nearly half the travel, where levels are set.
const LAW: [(f64, f64); 10] = [
    (-150.0, 0.0),
    (-60.0, 0.04),
    (-48.0, 0.1),
    (-36.0, 0.2),
    (-24.0, 0.34),
    (-12.0, 0.54),
    (-6.0, 0.66),
    (0.0, 0.78),
    (6.0, 0.9),
    (12.0, 1.0),
];

/// How far along the block `db` is, from 0 to 1.
pub(crate) fn pos(db: f64) -> f64 {
    for pair in LAW.windows(2) {
        let ((a, pa), (b, pb)) = (pair[0], pair[1]);
        if db <= b {
            return (pa + (pb - pa) * (db - a) / (b - a)).max(0.0);
        }
    }
    1.0
}

/// The level at `pos` along the block.
pub(crate) fn db_at(pos: f64) -> f64 {
    let pos = pos.clamp(0.0, 1.0);
    for pair in LAW.windows(2) {
        let ((a, pa), (b, pb)) = (pair[0], pair[1]);
        if pos <= pb {
            return a + (b - a) * (pos - pa) / (pb - pa);
        }
    }
    LAW[LAW.len() - 1].0
}

/// The volume a drag has come to: begun at `orig`, gone `along` points (what ⇧ made of
/// them) of the `span` the whole law takes, to a tenth of a dB. Back where it began is
/// `orig` itself.
pub(crate) fn dragged(orig: f64, along: f32, span: f32) -> f64 {
    if along == 0.0 {
        return orig;
    }
    (db_at(pos(orig) + (along / span) as f64) * 10.0).round() / 10.0
}

/// The volume as the header writes it under the block.
pub(crate) fn value_text(db: f64) -> String {
    format!("{} dB", crate::mixer::db_text(db))
}

/// What a block shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Level {
    /// The level now and the loudest of the last seconds, in dB; `meter::FLOOR` is silence.
    pub now: f32,
    pub hold: f32,
    /// The track has clipped since the mark was last cleared.
    pub clip: bool,
    /// Where the volume stands, in dB.
    pub volume: f64,
}

fn upright(rect: Rect) -> bool {
    rect.width() < UPRIGHT_UNDER
}

/// Where the clip mark is in a block's `rect`, drawn and pressed.
pub(crate) fn clip_mark(rect: Rect) -> Rect {
    match upright(rect) {
        true => Rect::from_min_size(rect.min + vec2(1.0, 1.0), vec2(rect.width() - 2.0, CLIP_H)),
        false => Rect::from_min_max(pos2(rect.right() - CLIP_W, rect.top()), rect.max),
    }
}

/// How far along a meter of `db` reaches, 0 while it is silent.
fn meter_pos(db: f32) -> f32 {
    if db <= crate::meter::FLOOR { 0.0 } else { pos(db as f64) as f32 }
}

/// The fill's colours along the block: green to past the half, then through yellow and
/// orange to red near the top.
fn stops(t: &Theme) -> [(f32, Color32); 6] {
    let orange = t.solo.lerp_to_gamma(t.clip, 0.5);
    [(0.0, t.meter), (0.52, t.meter), (0.64, t.solo), (0.76, orange), (0.92, t.clip), (1.0, t.clip)]
}

fn colour_at(stops: &[(f32, Color32)], at: f32) -> Color32 {
    for pair in stops.windows(2) {
        let ((a, ca), (b, cb)) = (pair[0], pair[1]);
        if at <= b {
            return ca.lerp_to_gamma(cb, ((at - a) / (b - a)).clamp(0.0, 1.0));
        }
    }
    stops[stops.len() - 1].1
}

/// The colour of the hold line `at` along the block: of the stretch it stands in.
fn hold_colour(t: &Theme, at: f32) -> Color32 {
    match at {
        at if at < 0.52 => t.meter,
        at if at < 0.7 => t.solo,
        at if at < 0.84 => t.solo.lerp_to_gamma(t.clip, 0.5),
        _ => t.clip,
    }
}

/// The level block in `rect`: its thin form where `rect` is under 20 points wide.
pub(crate) fn draw(painter: &Painter, t: &Theme, rect: Rect, level: &Level, state: State) {
    let handle = match state {
        State::Press => t.accent,
        State::NotNow => t.text.gamma_multiply(super::state::NOT_NOW),
        State::Rest | State::Hover => t.text.gamma_multiply(HANDLE_REST),
    };
    let off = t.faint.gamma_multiply(0.3);
    let (now, hold, at) = (meter_pos(level.now), meter_pos(level.hold), pos(level.volume) as f32);
    let stops = stops(t).map(|(at, colour)| (at, colour.gamma_multiply(FILL)));
    let clip = clip_mark(rect);
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    if upright(rect) {
        painter.rect_stroke(rect, R, Stroke::new(1.0, t.line), eframe::egui::StrokeKind::Inside);
        let inner = rect.shrink(1.0);
        let y_of = |at: f32| inner.bottom() - at * inner.height();
        if now > 0.0 {
            // The colours run over the whole meter; the fill uncovers them from the foot.
            let mut mesh = Mesh::default();
            let ys = stops.iter().map(|(at, _)| *at).filter(|at| *at < now).chain([now]);
            for at in ys {
                let (y, colour) = (y_of(at), colour_at(&stops, at));
                mesh.colored_vertex(pos2(inner.left(), y), colour);
                mesh.colored_vertex(pos2(inner.right(), y), colour);
            }
            strips(&mut mesh);
            painter.add(Shape::mesh(mesh));
        }
        if hold > 0.0 {
            let y = y_of(hold).clamp(inner.top(), inner.bottom() - 1.0).round();
            painter.rect_filled(
                Rect::from_min_max(pos2(inner.left(), y), pos2(inner.right(), y + 1.0)),
                0.0,
                hold_colour(t, hold),
            );
        }
        painter.rect_filled(clip, 0.0, if level.clip { t.clip } else { off });
        let y = (inner.bottom() - (at * inner.height()).round()).clamp(inner.top(), inner.bottom());
        let tip = |from: f32, to: f32| vec![pos2(from, y - HANDLE), pos2(from, y + HANDLE), pos2(to, y)];
        painter.add(Shape::convex_polygon(tip(inner.left(), inner.left() + HANDLE_THIN), handle, Stroke::NONE));
        painter.add(Shape::convex_polygon(tip(inner.right(), inner.right() - HANDLE_THIN), handle, Stroke::NONE));
        return;
    }
    // Its own ground, darker than a button's, and a line around it: a control, not a button.
    painter.rect_filled(rect, R, t.level_back);
    if now > 0.0 {
        painter.add(Shape::mesh(fill(rect, now, &stops)));
    }
    if hold > 0.0 {
        let x = (rect.left() + hold * rect.width() - 1.0).clamp(rect.left(), rect.right() - 1.0).round();
        painter.rect_filled(Rect::from_min_max(pos2(x, rect.top()), pos2(x + 1.0, rect.bottom())), 0.0, hold_colour(t, hold));
    }
    let corners = CornerRadius { nw: 0, sw: 0, ne: R as u8, se: R as u8 };
    painter.rect_filled(clip, corners, if level.clip { t.clip } else { off });
    let edge = if state == State::Hover { t.dim } else { t.level_edge };
    painter.rect_stroke(rect, R, Stroke::new(1.0, edge), eframe::egui::StrokeKind::Inside);
    let x = rect.left() + (at * rect.width()).round();
    let tip = |from: f32, to: f32| vec![pos2(x - HANDLE, from), pos2(x + HANDLE, from), pos2(x, to)];
    painter.add(Shape::convex_polygon(tip(rect.top(), rect.top() + HANDLE), handle, Stroke::NONE));
    painter.add(Shape::convex_polygon(tip(rect.bottom(), rect.bottom() - HANDLE), handle, Stroke::NONE));
}

/// Joins a mesh's pairs of vertices, one pair after the other, into strips.
fn strips(mesh: &mut Mesh) {
    for n in (0..mesh.vertices.len() as u32).step_by(2).skip(1) {
        mesh.add_triangle(n - 2, n - 1, n);
        mesh.add_triangle(n - 1, n, n + 1);
    }
}

/// The fill of a block in `rect` to `now` along it, coloured by `stops` over the whole
/// block and round where the block's own corners are.
fn fill(rect: Rect, now: f32, stops: &[(f32, Color32)]) -> Mesh {
    let end = rect.left() + now * rect.width();
    // How far the block's edge is in at `x`: its corners are quarter circles.
    let inset = |x: f32| {
        let d = (R - (x - rect.left())).max(R - (rect.right() - x)).clamp(0.0, R);
        R - (R * R - d * d).sqrt()
    };
    let corner = |from: f32| (0..=6).map(move |n| from + n as f32 * R / 6.0);
    let at_stops = stops.iter().map(|(at, _)| rect.left() + at * rect.width());
    let mut xs: Vec<f32> = corner(rect.left()).chain(corner(rect.right() - R)).chain(at_stops).filter(|x| *x < end).collect();
    xs.push(end);
    xs.sort_by(f32::total_cmp);
    let mut mesh = Mesh::default();
    for x in xs {
        let (dy, colour) = (inset(x), colour_at(stops, (x - rect.left()) / rect.width()));
        mesh.colored_vertex(pos2(x, rect.top() + dy), colour);
        mesh.colored_vertex(pos2(x, rect.bottom() - dy), colour);
    }
    strips(&mut mesh);
    mesh
}

/// The volume under the block, its right end at `right_top`: dim while the pointer is on
/// the block, the text's colour while it is held.
pub(crate) fn value(painter: &Painter, t: &Theme, right_top: Pos2, db: f64, held: bool) {
    let ink = if held { t.text } else { t.dim };
    painter.text(right_top, Align2::RIGHT_TOP, value_text(db), FontId::monospace(VALUE_FONT), ink);
}

/// The figure alone, written in the block at its right end: a block of a list, which has
/// no line under it.
pub(crate) fn value_in(painter: &Painter, t: &Theme, rect: Rect, db: f64, held: bool) {
    let ink = if held { t.text } else { t.dim };
    let at = pos2(rect.right() - 7.0, rect.center().y);
    painter.text(at, Align2::RIGHT_CENTER, crate::mixer::db_text(db), FontId::monospace(9.5), ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_law_goes_both_ways_and_ends_where_the_fader_does() {
        for db in [-150.0, -60.0, -30.0, -12.0, -4.0, 0.0, 3.5, 12.0] {
            assert!((db_at(pos(db)) - db).abs() < 1e-9, "{db}");
        }
        assert_eq!((pos(-200.0), pos(0.0), pos(12.0), pos(24.0)), (0.0, 0.78, 1.0, 1.0));
        assert_eq!((db_at(-1.0), db_at(2.0)), (-150.0, 12.0));
    }

    #[test]
    fn a_drag_goes_by_the_law_to_a_tenth_and_back_where_it_began_changes_nothing() {
        // 0 dB is at 0.78: 12 hundredths of a 100-point span further is +6.
        assert_eq!(dragged(0.0, 12.0, 100.0), 6.0);
        assert_eq!(dragged(0.0, -12.0, 100.0), -6.0);
        assert_eq!(dragged(-4.03, 0.0, 100.0), -4.03);
        assert_eq!(dragged(0.0, 500.0, 100.0), 12.0);
        assert_eq!(dragged(0.0, -500.0, 100.0), -150.0);
    }

    #[test]
    fn the_clip_mark_is_at_the_end_of_the_block_and_at_the_top_of_the_thin_form() {
        let block = Rect::from_min_size(pos2(100.0, 4.0), vec2(MID, H));
        assert_eq!(clip_mark(block), Rect::from_min_max(pos2(136.0, 4.0), pos2(140.0, 20.0)));
        let thin = Rect::from_min_size(pos2(100.0, 4.0), vec2(THIN, 40.0));
        assert_eq!(clip_mark(thin), Rect::from_min_max(pos2(101.0, 5.0), pos2(109.0, 8.0)));
    }
}
