//! The level meter (the design page, sections `headers` and `mixer`), drawn in a track's
//! header and, on its fader's scale, in the mixer.

use crate::meter::{self, MeterReading};
use eframe::egui::{self, Rect, pos2};

/// How far up a meter a level is, from 0 to 1: the fader's scale, in the headers as in
/// the mixer, so that a level reads the same in both (a header linear in dB once showed
/// -36 dB two thirds up). The bottom is empty, not the start of the law.
pub(crate) fn part(db: f32) -> f32 {
    if db <= meter::FLOOR { 0.0 } else { crate::mixer::fader_pos(db as f64) as f32 }
}

/// A meter in `strip`: a faint scale, the bar of each channel from the foot up (hot from
/// -6 dB), the peak-hold line, and the clip mark in the top three points.
pub(crate) fn draw(painter: &egui::Painter, strip: Rect, reading: &MeterReading, theme: &crate::theme::Theme) {
    draw_on(painter, strip, reading, theme, &part);
}

/// A level lying along `rect`, full at 1: an input's or an output's in the settings window,
/// and the load, in the colour of what is wrong while it is `hot`.
pub(crate) fn across(painter: &egui::Painter, theme: &crate::theme::Theme, rect: Rect, full: f32, hot: bool) {
    let r = rect.height() / 2.0;
    painter.rect_filled(rect, r, theme.meter_back);
    let lit = Rect::from_min_size(rect.min, egui::vec2(rect.width() * full.clamp(0.0, 1.0), rect.height()));
    if lit.width() > 0.0 {
        painter.with_clip_rect(lit).rect_filled(rect, r, if hot { theme.armed } else { theme.meter });
    }
}

/// As `draw`, with `part` saying how far up its scale a level is, from 0 to 1: the
/// mixer draws its meters on the scale of the fader beside them.
pub(crate) fn draw_on(
    painter: &egui::Painter,
    strip: Rect,
    reading: &MeterReading,
    theme: &crate::theme::Theme,
    part: &dyn Fn(f32) -> f32,
) {
    let scale = Rect::from_min_max(pos2(strip.left(), strip.top() + 4.0), strip.max);
    let height = |db: f32| scale.height() * part(db);
    let at = |db: f32| scale.bottom() - height(db);
    let bars: &[f32] = if reading.channels == 1 { &[2.0] } else { &[0.0, 4.0] };
    for (n, dx) in bars.iter().enumerate() {
        let (left, width) = (strip.left() + dx, 3.0);
        let column = |top: f32, bottom: f32| Rect::from_min_max(pos2(left, top), pos2(left + width, bottom));
        painter.rect_filled(column(scale.top(), scale.bottom()), 0.0, theme.meter_back);
        let (db, hold) = (reading.db[n], reading.hold[n]);
        if db > meter::FLOOR {
            painter.rect_filled(column(at(db.min(meter::HOT)), scale.bottom()), 0.0, theme.meter);
            if db > meter::HOT {
                painter.rect_filled(column(at(db), at(meter::HOT)), 0.0, theme.meter_hot);
            }
        }
        if hold > meter::FLOOR {
            let y = at(hold).clamp(scale.top(), scale.bottom() - 1.0);
            let colour = if hold >= meter::HOT { theme.meter_hot } else { theme.meter };
            painter.rect_filled(column(y, y + 1.0), 0.0, colour);
        }
    }
    let mark = Rect::from_min_max(strip.min, pos2(strip.right(), strip.top() + 3.0));
    painter.rect_filled(mark, 0.0, if reading.clip { theme.clip } else { theme.meter_back });
}
