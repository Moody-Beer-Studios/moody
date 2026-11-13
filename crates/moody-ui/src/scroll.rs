//! Scrolling in the lower zone (DESIGN §3). Every panel lays out inside the rect it is
//! given, and a list that does not fit scrolls under the wheel or a trackpad, a whole line
//! (or strip, or bar) at a time: what is shown is never cut in half at an edge, and what is
//! not shown cannot be clicked. One way for every panel, so that they all feel the same.

use crate::theme::Theme;
use eframe::egui::{self, Painter, Rect, Vec2, pos2};

/// What the wheel and the trackpad moved in `events`, in points, as egui gives it: positive
/// is towards the top or the left of what scrolls.
pub(crate) fn wheel(events: &[egui::Event]) -> Vec2 {
    let mut sum = Vec2::ZERO;
    for event in events {
        if let egui::Event::MouseWheel { unit, delta, .. } = event {
            sum += match unit {
                egui::MouseWheelUnit::Point => *delta,
                egui::MouseWheelUnit::Line => *delta * 40.0,
                egui::MouseWheelUnit::Page => *delta * 400.0,
            };
        }
    }
    sum
}

/// Lines (or strips) along one axis, each a span from where it starts to where it ends,
/// counted from the start of what scrolls; `total` is where the last one's room ends.
pub(crate) struct Spans {
    pub spans: Vec<(f32, f32)>,
    pub total: f32,
}

impl Spans {
    /// Lines of `sizes` one after the other from `lead`, with `gap` between them and
    /// `lead` after the last as well.
    pub fn stacked(sizes: impl IntoIterator<Item = f32>, lead: f32, gap: f32) -> Self {
        let mut spans = Vec::new();
        let mut at = lead;
        for size in sizes {
            spans.push((at, at + size));
            at += size + gap;
        }
        let total = spans.last().map_or(0.0, |s| s.1) + lead;
        Spans { spans, total }
    }

    /// How far it can scroll in a view `room` long.
    pub fn most(&self, room: f32) -> f32 {
        (self.total - room).max(0.0)
    }

    /// Where it is drawn from when scrolled by `scroll` in a view `room` long: at the start
    /// of the line nearest, so that the first line is whole, or as far as it goes, so that
    /// the last is.
    pub fn offset(&self, room: f32, scroll: f32) -> f32 {
        let most = self.most(room);
        let scroll = scroll.clamp(0.0, most);
        let mut best = most;
        for start in self.spans.iter().map(|s| s.0).chain([0.0]).filter(|s| *s <= most) {
            if (start - scroll).abs() < (best - scroll).abs() {
                best = start;
            }
        }
        best
    }

    /// Where each line is in a view `room` long scrolled by `scroll`, counted from the
    /// view's start; None for one that is not wholly in sight.
    pub fn place(&self, room: f32, scroll: f32) -> Vec<Option<f32>> {
        let offset = self.offset(room, scroll);
        self.spans
            .iter()
            .map(|(start, end)| (*start >= offset - 0.01 && *end <= offset + room + 0.01).then_some(start - offset))
            .collect()
    }
}

/// The thin bar that says how far a list is scrolled, as the mixer's strips have it: along
/// `track`, upright when it is taller than wide.
pub(crate) fn draw_bar(painter: &Painter, t: &Theme, track: Rect, room: f32, total: f32, scroll: f32) {
    if total <= room + 0.5 || total <= 0.0 {
        return;
    }
    let scroll = scroll.clamp(0.0, total - room);
    let (from, part) = (scroll / total, room / total);
    let thumb = if track.height() > track.width() {
        let y = track.top() + track.height() * from;
        Rect::from_min_max(pos2(track.left(), y), pos2(track.right(), y + track.height() * part))
    } else {
        let x = track.left() + track.width() * from;
        Rect::from_min_max(pos2(x, track.top()), pos2(x + track.width() * part, track.bottom()))
    };
    painter.rect_filled(track, 1.0, t.meter_back);
    painter.rect_filled(thumb, 1.0, t.faint);
}

/// A line of text in `font`, cut to `width` with "…" when it is longer: never clipped
/// mid-glyph by an edge.
pub(crate) fn fitted(
    painter: &Painter,
    text: impl Into<String>,
    font: egui::FontId,
    ink: egui::Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.into(), font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    painter.layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scrolled_list_shows_whole_lines_and_its_last_at_the_end() {
        let lines = Spans::stacked([20.0; 10], 0.0, 0.0);
        assert_eq!(lines.most(50.0), 150.0);
        // Two whole lines fit in 50; the third would be cut and is left out.
        let shown: Vec<bool> = lines.place(50.0, 0.0).iter().map(Option::is_some).collect();
        assert_eq!(shown.iter().filter(|s| **s).count(), 2);
        // Scrolled 25, the list starts at the nearest line, the second.
        assert_eq!(lines.offset(50.0, 25.0), 20.0);
        assert_eq!(lines.place(50.0, 25.0)[1], Some(0.0));
        // As far as it goes, the last line is whole at the foot.
        let end = lines.place(50.0, 1000.0);
        assert_eq!(end[9], Some(30.0));
        assert_eq!(end[7], None, "cut at the top");
    }
}
