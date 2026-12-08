//! The pictures of the amp and the cab (design page `#guitar`): the cab's two responses
//! across pitch, A full and B dashed, as loud as the blend has them.

use super::small;
use crate::theme::Theme;
use eframe::egui::{Align2, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use moody_dsp::fx::{Readout, cab};

/// The cab: each response's level from 40 Hz to 20 kHz, +12 to −36 dB, the one blended less
/// fainter; the file's name, or where to drop one.
pub(crate) fn draw_cab(
    painter: &Painter,
    t: &Theme,
    view: Rect,
    value: &dyn Fn(u32) -> f64,
    readout: Option<&Readout>,
    file: Option<&str>,
) {
    let area = Rect::from_min_max(view.min + vec2(2.0, 2.0), view.max - vec2(2.0, 13.0));
    painter.rect_filled(area, 3.0, t.bg);
    let plot = Rect::from_min_max(pos2(area.left() + 6.0, area.top() + 16.0), pos2(area.right() - 6.0, area.bottom() - 3.0));
    let pick = |id: u32| value(id).round().clamp(0.0, (cab::CABS.len() - 1) as f64) as usize;
    let (a, b) = (pick(cab::RESPONSE_A), pick(cab::RESPONSE_B));
    let blend = (value(cab::BLEND) / 100.0).clamp(0.0, 1.0) as f32;
    let has_file = readout.is_some_and(|r| r.get(cab::HAS_FILE) >= 0.5);
    let curve = |at: usize| -> Option<Vec<Pos2>> {
        let r = readout?;
        let points: Vec<Pos2> = (0..cab::POINTS)
            .map(|k| {
                let db = r.get(at + k) as f64;
                let x = plot.left() + plot.width() * k as f32 / (cab::POINTS - 1) as f32;
                pos2(x, plot.top() + plot.height() * ((12.0 - db) / 48.0).clamp(0.0, 1.0) as f32)
            })
            .collect();
        (r.get(at) > -150.0).then_some(points)
    };
    if let Some(points) = curve(cab::CURVE_B) {
        let ink = t.dim.gamma_multiply(0.4 + 0.6 * blend);
        painter.extend(Shape::dashed_line(&points, Stroke::new(1.2, ink), 3.0, 2.0));
    }
    if let Some(points) = curve(cab::CURVE_A) {
        painter.add(Shape::line(points, Stroke::new(1.6, t.accent.gamma_multiply(0.4 + 0.6 * (1.0 - blend)))));
    }
    painter.rect_stroke(area, 3.0, Stroke::new(1.0, t.line), StrokeKind::Inside);
    let name = |which: usize| -> String {
        if which == cab::FILE {
            file.and_then(|f| std::path::Path::new(f).file_stem()).map_or("File".into(), |s| s.to_string_lossy().into_owned())
        } else {
            cab::CABS[which].to_string()
        }
    };
    let said = format!("A {} · B {}, {:.0} %", name(a), name(b), blend * 100.0);
    painter.text(pos2(area.left() + 4.0, area.top() + 3.0), Align2::LEFT_TOP, said, FontId::monospace(9.0), t.dim);
    if (a == cab::FILE || b == cab::FILE) && !has_file {
        let ink = t.accent;
        painter.text(area.center(), Align2::CENTER_CENTER, "Drop a cab IR (WAV) here", FontId::proportional(11.0), ink);
    }
    small(painter, t, pos2(plot.left(), area.bottom() + 2.0), Align2::LEFT_TOP, "40 Hz");
    small(painter, t, pos2(area.right(), area.bottom() + 2.0), Align2::RIGHT_TOP, "20 kHz");
}
