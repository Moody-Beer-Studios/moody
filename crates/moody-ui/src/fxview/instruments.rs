//! The faces of Moody's own instruments (design page `#sampler`): the Drum machine's 16 pads,
//! four by four with pad 1 at the bottom left, each lit as it sounds; the Sampler's sound with
//! where it starts, ends and loops, and where the newest note reads in it.

use super::small;
use crate::theme::Theme;
use eframe::egui::{Align2, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use moody_dsp::fx::{Readout, drums, sampler};
use moody_model::pads::note_name;

/// Room between two pads.
const GAP: f32 = 4.0;

/// What a pad's face shows.
pub(crate) struct PadFace<'a> {
    pub name: &'a str,
    pub key: u8,
    /// Its choke group, 0 for none.
    pub choke: u8,
    pub empty: bool,
}

/// The pads' cells in `view`, pad 1 at the bottom left and pad 16 at the top right, as a
/// drum machine's pads are laid out.
pub(crate) fn pad_cells(view: Rect) -> [Rect; drums::PADS] {
    let grid = view;
    let w = (grid.width() - 3.0 * GAP) / 4.0;
    let h = (grid.height() - 3.0 * GAP) / 4.0;
    std::array::from_fn(|n| {
        let (column, row) = ((n % 4) as f32, (3 - n / 4) as f32);
        Rect::from_min_size(pos2(grid.left() + column * (w + GAP), grid.top() + row * (h + GAP)), vec2(w, h))
    })
}

/// The pad under `p` in `view`.
pub(crate) fn pad_at(view: Rect, p: Pos2) -> Option<usize> {
    pad_cells(view).iter().position(|c| c.contains(p))
}

/// The Drum machine's pads: each named, with its key at its foot; lit by how loud it sounds
/// now (`readout`, one value a pad); the selected one ringed; an empty one dashed, saying a
/// sound may be dropped on it. The rows under them are the selected pad's, headed by its name.
pub(crate) fn draw_drums(
    painter: &Painter,
    t: &Theme,
    view: Rect,
    pads: &[PadFace],
    selected: usize,
    readout: Option<&Readout>,
    pointer: Option<Pos2>,
) {
    let name_font = FontId::proportional(10.0);
    for (n, cell) in pad_cells(view).into_iter().enumerate() {
        let Some(pad) = pads.get(n) else { continue };
        let hover = pointer.is_some_and(|p| cell.contains(p));
        let lit = readout.map_or(0.0, |r| r.get(n).clamp(0.0, 1.0));
        if pad.empty {
            dashed_rect(painter, cell, if hover { t.dim } else { t.line });
        } else {
            painter.rect_filled(cell, 4.0, if hover { t.button_hover } else { t.button });
            if lit > 0.01 {
                painter.rect_filled(cell, 4.0, t.accent.gamma_multiply(0.15 + 0.5 * lit.sqrt()));
            }
        }
        if n == selected {
            painter.rect_stroke(cell, 4.0, Stroke::new(1.5, t.accent), StrokeKind::Inside);
        }
        let ink = if pad.empty { t.faint } else { t.text };
        let room = cell.width() - 10.0;
        let galley = crate::scroll::fitted(painter, pad.name, name_font.clone(), ink, room);
        painter.galley(pos2(cell.left() + 5.0, cell.top() + 4.0), galley, ink);
        let key = note_name(pad.key);
        painter.text(cell.right_bottom() + vec2(-4.0, -3.0), Align2::RIGHT_BOTTOM, key, FontId::monospace(8.0), t.faint);
        if pad.choke > 0 {
            let at = pos2(cell.left() + 5.0, cell.bottom() - 3.0);
            painter.text(at, Align2::LEFT_BOTTOM, format!("choke {}", pad.choke), FontId::proportional(8.0), t.accent);
        } else if pad.empty && cell.height() > 30.0 {
            small(painter, t, pos2(cell.left() + 5.0, cell.bottom() - 3.0), Align2::LEFT_BOTTOM, "drop a sound");
        }
    }
}

/// A rectangle drawn in dashes, as an empty pad is.
fn dashed_rect(painter: &Painter, rect: Rect, ink: eframe::egui::Color32) {
    let stroke = Stroke::new(1.0, ink);
    let r = rect.shrink(0.5);
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    for side in corners.windows(2) {
        painter.extend(eframe::egui::Shape::dashed_line(&[side[0], side[1]], stroke, 3.0, 3.0));
    }
}

/// The Sampler: its sound's peaks, the part between Start and End in the accent and the rest
/// faint, the loop's stretch shaded while it loops, where the newest note reads; the file's
/// name, length and root above it, or where to drop one.
pub(crate) fn draw_sampler(
    painter: &Painter,
    t: &Theme,
    view: Rect,
    value: &dyn Fn(u32) -> f64,
    readout: Option<&Readout>,
    file: Option<&str>,
) {
    let area = Rect::from_min_max(view.min + vec2(2.0, 2.0), view.max - vec2(2.0, 2.0));
    painter.rect_filled(area, 3.0, t.bg);
    let plot = Rect::from_min_max(area.min + vec2(6.0, 16.0), area.max - vec2(6.0, 13.0));
    let secs = readout.map_or(0.0, |r| r.get(sampler::SECS));
    let name = file.and_then(|f| std::path::Path::new(f).file_name()).map(|n| n.to_string_lossy().into_owned());
    let root = note_name(value(sampler::ROOT).round().clamp(0.0, 127.0) as u8);
    let x = |fraction: f64| plot.left() + plot.width() * fraction.clamp(0.0, 1.0) as f32;
    let (start, end) = (value(sampler::START) / 100.0, value(sampler::END) / 100.0);
    match readout.filter(|_| secs > 0.0) {
        Some(r) => {
            let looping = value(sampler::PLAYS).round() as usize == sampler::LOOP;
            if looping {
                let (from, to) = (value(sampler::LOOP_START) / 100.0, value(sampler::LOOP_END) / 100.0);
                let band = Rect::from_x_y_ranges(x(from)..=x(to), plot.y_range());
                painter.rect_filled(band, 0.0, t.accent.gamma_multiply(0.12));
            }
            // The sound's outline, filled: what plays in the accent, what is cut off faint.
            let middle = plot.center().y;
            let step = plot.width() / sampler::PEAKS as f32;
            let reach = |p: usize| r.get(sampler::PEAKS_AT + p).clamp(0.0, 1.0) * plot.height() / 2.0;
            let mut top = Vec::with_capacity(sampler::PEAKS);
            for p in 0..sampler::PEAKS {
                let at = (p as f64 + 0.5) / sampler::PEAKS as f64;
                let ink = if (start..=end).contains(&at) { t.accent } else { t.faint };
                let column = Rect::from_x_y_ranges(
                    plot.left() + step * p as f32..=plot.left() + step * (p + 1) as f32 + 1.0,
                    middle - reach(p)..=middle + reach(p),
                );
                // Opaque, so that the overlap of two columns does not show as a seam.
                painter.rect_filled(column, 0.0, t.bg.lerp_to_gamma(ink, 0.45));
                top.push(pos2(plot.left() + step * (p as f32 + 0.5), middle - reach(p)));
            }
            let bottom: Vec<Pos2> = top.iter().map(|q| pos2(q.x, 2.0 * middle - q.y)).collect();
            for line in [top, bottom] {
                painter.add(eframe::egui::Shape::line(line, Stroke::new(1.0, t.accent)));
            }
            for (fraction, word, align) in [(start, "start", Align2::LEFT_TOP), (end, "end", Align2::RIGHT_TOP)] {
                let mx = x(fraction);
                painter.line_segment([pos2(mx, plot.top()), pos2(mx, plot.bottom())], Stroke::new(1.5, t.text));
                small(painter, t, pos2(mx, plot.bottom() + 2.0), align, word);
            }
            let head = r.get(sampler::PLAYHEAD);
            if head >= 0.0 {
                let hx = x(head as f64);
                painter
                    .line_segment([pos2(hx, plot.top()), pos2(hx, plot.bottom())], Stroke::new(1.0, t.text.gamma_multiply(0.7)));
            }
            let words = format!("{} · {secs:.2} s · root {root}", name.as_deref().unwrap_or("sound"));
            let galley = crate::scroll::fitted(painter, words, FontId::proportional(9.0), t.dim, area.width() - 12.0);
            painter.galley(pos2(area.left() + 6.0, area.top() + 3.0), galley, t.dim);
        }
        None => {
            let words = match &name {
                Some(name) => format!("{name}: no sound read"),
                None => "drop a sound here, or click to choose one".into(),
            };
            painter.text(area.center(), Align2::CENTER_CENTER, words, FontId::proportional(10.0), t.faint);
        }
    }
    painter.rect_stroke(area, 3.0, Stroke::new(1.0, t.line), StrokeKind::Inside);
}
