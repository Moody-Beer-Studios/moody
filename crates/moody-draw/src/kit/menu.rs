//! Menus (the design page, section `rest`, and the mock's `.menu`): a frame floating over
//! the window, a line per action with its key at the right, separators and headings.
//!
//! The line under the pointer is lit in a button's colour, its text staying as it was:
//! quieter than the accent, easier on the eyes in a menu that is run down line by line.
//! Everything that hangs over the window has the one frame: the right-click menus, the fx
//! and io lists, the menu of inputs, the lists of versions and of what replaces an fx. The
//! palette and the settings window are windows of their own, larger and over a scrim, and
//! keep theirs.

use crate::theme::Theme;
use egui::{self, Align2, Color32, FontId, Painter, Rect, Stroke, StrokeKind, pos2, vec2};
use moody_model::FadeShape;

/// A line's height, a separator's, a heading's, the room around the lines, and the frame's
/// least width.
pub const LINE_H: f32 = 24.0;
pub const SEPARATOR_H: f32 = 9.0;
pub const HEADING_H: f32 = 20.0;
pub const PAD: f32 = 4.0;
pub const MIN_WIDTH: f32 = 200.0;
pub const FRAME_R: f32 = 7.0;
pub const LIT_R: f32 = 4.0;
/// Under everything that floats: the menus, and egui's tooltips (`Theme::visuals`).
pub const SHADOW: egui::Shadow = egui::Shadow { offset: [0, 3], blur: 10, spread: 0, color: Color32::from_black_alpha(70) };
/// The text's room from the line's ends, and the tick's column.
pub const TEXT_PAD: f32 = 12.0;
pub const TICK_W: f32 = 16.0;
pub const TITLE_FONT: f32 = 12.0;
pub const KEY_FONT: f32 = 11.0;
pub const HEADING_FONT: f32 = 10.0;
/// Between a heading's capitals.
const HEADING_SPACE: f32 = 0.8;

/// The frame: a shadow, the darker `raise`, and an edge in the line's colour.
pub fn frame(painter: &Painter, t: &Theme, rect: Rect) {
    painter.add(SHADOW.as_shape(rect, FRAME_R));
    painter.rect_filled(rect, FRAME_R, t.raise);
    painter.rect_stroke(rect, FRAME_R, Stroke::new(1.0, t.line), StrokeKind::Outside);
}

/// How wide a frame is for its widest title and key, `key_w` 0 when no line has a key.
pub fn width(title_w: f32, key_w: f32) -> f32 {
    (title_w + if key_w > 0.0 { 28.0 + key_w } else { 0.0 } + 28.0 + 2.0 * PAD).max(MIN_WIDTH)
}

/// What a line says: its title, its key, whether it can be chosen now, and whether it
/// keeps a column for a tick (`Some(ticked)`).
#[derive(Clone, Copy, Debug)]
pub struct Line<'a> {
    pub title: &'a str,
    pub key: Option<&'a str>,
    pub enabled: bool,
    pub tick: Option<bool>,
}

/// The ground of a line under the pointer or chosen with the keys.
pub fn lit(painter: &Painter, t: &Theme, row: Rect) {
    painter.rect_filled(row.shrink2(vec2(PAD, 0.0)), LIT_R, t.button);
}

/// A list that hangs from a header's button or a window's name (the fx list, the io list,
/// what replaces an fx): the room around its lines, a line's height and the gap between two
/// things, the heading's height and the gap under it, and the text's room in a line.
pub const LIST_PAD: f32 = 8.0;
pub const LIST_LINE_H: f32 = 28.0;
pub const LIST_GAP: f32 = 3.0;
pub const LIST_HEAD_H: f32 = 19.0;
pub const LIST_HEAD_GAP: f32 = 5.0;
pub const LIST_SIDE: f32 = 6.0;

/// A line of a list that is a thing of its own, not a choice: an fx, a send.
pub fn thing(painter: &Painter, t: &Theme, rect: Rect, lit: bool) {
    painter.rect_filled(rect, LIT_R, if lit { t.button_hover } else { t.button });
}

/// The ground of a list's choice under the pointer or chosen with the keys.
pub fn choice(painter: &Painter, t: &Theme, rect: Rect) {
    painter.rect_filled(rect, LIT_R, t.button);
}

/// What a list is of, at its top in `rect`, cut where it would run past it.
pub fn title(painter: &Painter, t: &Theme, rect: Rect, text: &str) {
    let galley = crate::scroll::fitted(painter, text, super::font::bold(TITLE_FONT), t.text, rect.width());
    painter.galley(pos2(rect.left(), rect.center().y - galley.size().y * 0.5), galley, t.text);
}

/// A list's line that makes one more of its things: a `+` and what of, dim, in the accent
/// under the pointer.
pub fn add(painter: &Painter, t: &Theme, rect: Rect, text: &str, lit: bool) {
    let at = pos2(rect.left() + LIST_SIDE, rect.center().y);
    let ink = if lit { t.accent } else { t.dim };
    painter.text(at, Align2::LEFT_CENTER, format!("+ {text}"), FontId::proportional(TITLE_FONT), ink);
}

/// A shape as the window names it.
pub fn shape_title(shape: FadeShape) -> &'static str {
    match shape {
        FadeShape::Logarithmic => "Logarithmic",
        FadeShape::EqualPower => "Equal power",
        FadeShape::Linear => "Linear",
        FadeShape::SCurve => "S-curve",
        FadeShape::ReaperLinear => "REAPER's linear",
        FadeShape::ReaperFastStart => "REAPER's fast start",
        FadeShape::ReaperSlowStart => "REAPER's slow start",
        FadeShape::ReaperSCurve => "REAPER's S-curve",
        FadeShape::ReaperSteep => "REAPER's steep S-curve",
        FadeShape::ReaperEqualPower => "REAPER's equal power",
    }
}

/// The picture of a curve before a line's title, and the gap between them.
pub const CURVE_W: f32 = 20.0;
const CURVE_H: f32 = 13.0;
pub const CURVE_GAP: f32 = 8.0;

/// A line in `row`, the frame's full width, lit while it is the one chosen.
pub fn line(painter: &Painter, t: &Theme, row: Rect, line: Line, lit: bool) {
    draw_line(painter, t, row, line, lit, None);
}

/// A line that chooses a curve (a fade's shape), drawn small between the tick and the
/// title: `level`, 0 to 1, along its way from 0 to 1.
pub fn curved(painter: &Painter, t: &Theme, row: Rect, line: Line, lit: bool, level: &dyn Fn(f64) -> f32) {
    draw_line(painter, t, row, line, lit, Some(level));
}

fn draw_line(painter: &Painter, t: &Theme, row: Rect, line: Line, lit: bool, level: Option<&dyn Fn(f64) -> f32>) {
    if lit && line.enabled {
        self::lit(painter, t, row);
    }
    let text = if line.enabled { t.text } else { t.faint };
    let (mut x, y) = (row.left() + TEXT_PAD, row.center().y);
    let title = FontId::proportional(TITLE_FONT);
    if let Some(ticked) = line.tick {
        if ticked {
            painter.text(pos2(x, y), Align2::LEFT_CENTER, "✓", title.clone(), text);
        }
        x += TICK_W;
    }
    if let Some(level) = level {
        const STEPS: usize = 16;
        let r = Rect::from_min_size(pos2(x, y - CURVE_H * 0.5), vec2(CURVE_W, CURVE_H)).shrink2(vec2(1.0, 2.0));
        let at = |k: usize| {
            let u = k as f64 / STEPS as f64;
            pos2(r.left() + r.width() * u as f32, r.bottom() - r.height() * level(u))
        };
        let ink = text.gamma_multiply(0.75);
        painter.add(egui::Shape::line((0..=STEPS).map(at).collect(), Stroke::new(1.5, ink)));
        x += CURVE_W + CURVE_GAP;
    }
    painter.text(pos2(x, y), Align2::LEFT_CENTER, line.title, title, text);
    if let Some(key) = line.key {
        painter.text(pos2(row.right() - TEXT_PAD, y), Align2::RIGHT_CENTER, key, FontId::monospace(KEY_FONT), t.faint);
    }
}

/// A version's line in the list of a built-in's versions: its height, and what it says.
pub const VERSION_H: f32 = 39.0;
/// The words under a list.
pub const FOOT_H: f32 = 20.0;

#[derive(Clone, Copy, Debug)]
pub struct VersionLine<'a> {
    pub title: &'a str,
    /// At the line's end: the Moody it came with.
    pub note: &'a str,
    /// Under both: what is different to hear.
    pub news: &'a str,
    pub ticked: bool,
}

/// A version's line in `row`, the one that plays ticked; lit under the
/// pointer and while it plays.
pub fn version(painter: &Painter, t: &Theme, row: Rect, line: VersionLine, lit: bool) {
    if lit {
        self::lit(painter, t, row);
    }
    let (left, right) = (row.left() + TEXT_PAD, row.right() - TEXT_PAD);
    let y = row.top() + 12.0;
    if line.ticked {
        painter.text(pos2(left, y), Align2::LEFT_CENTER, "✓", FontId::proportional(12.0), t.accent);
    }
    let x = left + TICK_W;
    painter.text(pos2(x, y), Align2::LEFT_CENTER, line.title, FontId::proportional(12.0), t.text);
    painter.text(pos2(right, y), Align2::RIGHT_CENTER, line.note, FontId::proportional(10.5), t.faint);
    let news = crate::scroll::fitted(painter, line.news.to_string(), FontId::proportional(11.0), t.dim, right - x);
    painter.galley(pos2(x, row.top() + 27.0 - news.size().y * 0.5), news, t.dim);
}

/// The words under a list, in `row`.
pub fn foot(painter: &Painter, t: &Theme, row: Rect, text: &str) {
    painter.text(pos2(row.left() + TEXT_PAD, row.center().y), Align2::LEFT_CENTER, text, FontId::proportional(10.5), t.faint);
}

/// What a line that opens a submenu ends with, where a key would be.
pub const MORE: &str = "›";

/// The sign at the end of a line that opens a submenu.
pub fn more(painter: &Painter, t: &Theme, row: Rect) {
    let at = pos2(row.right() - TEXT_PAD, row.center().y);
    painter.text(at, Align2::RIGHT_CENTER, MORE, FontId::proportional(TITLE_FONT), t.dim);
}

/// A separator across `row`.
pub fn separator(painter: &Painter, t: &Theme, row: Rect) {
    let y = row.center().y;
    painter.line_segment([pos2(row.left() + 8.0, y), pos2(row.right() - 8.0, y)], Stroke::new(1.0, t.line));
}

/// A heading over a group of lines, or over the whole menu, saying what it is of: small,
/// in spaced capitals, no wider than the row.
pub fn heading(painter: &Painter, t: &Theme, row: Rect, text: &str) {
    heading_at(painter, row.shrink2(vec2(TEXT_PAD, 0.0)), text, t.faint);
}

/// The same heading over a group anywhere else, in a panel or a window: from the left of
/// `rect`, in its middle, no wider than it.
pub fn heading_at(painter: &Painter, rect: Rect, text: &str, ink: egui::Color32) {
    let mut format = egui::TextFormat::simple(FontId::proportional(HEADING_FONT), ink);
    format.extra_letter_spacing = HEADING_SPACE;
    let mut job = egui::text::LayoutJob::single_section(text.to_uppercase(), format);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width());
    let galley = painter.layout_job(job);
    painter.galley(pos2(rect.left(), rect.center().y - galley.size().y * 0.5), galley, ink);
}

/// The room a menu's filter takes at its top: a line, and a gap under it.
pub const QUERY_H: f32 = LINE_H + PAD;
/// What stands between a submenu's name and a line found in it.
pub const WITHIN: &str = " › ";

/// The filter at a menu's top (the design page, `menufilter`): what was typed, with its
/// caret, in the box of a filter.
pub fn query(painter: &Painter, t: &Theme, row: Rect, field: &crate::field::TextField) {
    let rect = row.shrink2(vec2(PAD, 1.0));
    let text = (pos2(rect.left() + TEXT_PAD - PAD, rect.center().y), FontId::proportional(TITLE_FONT));
    super::value::filter(painter, t, rect, super::value::LIST_R, (field, true), "", text);
}

/// A line a menu's filter found: as `line`, its submenu's name before it, faint, and the
/// letters that matched (`hits`, counted in chars of the title) underlined.
pub fn found(painter: &Painter, t: &Theme, row: Rect, line: Line, within: Option<&str>, hits: &[usize], lit: bool) {
    if lit && line.enabled {
        self::lit(painter, t, row);
    }
    let text = if line.enabled { t.text } else { t.faint };
    let title = FontId::proportional(TITLE_FONT);
    let mut job = egui::text::LayoutJob::default();
    if let Some(within) = within {
        job.append(&format!("{within}{WITHIN}"), 0.0, egui::TextFormat::simple(title.clone(), t.faint));
    }
    if line.tick == Some(true) {
        job.append("✓ ", 0.0, egui::TextFormat::simple(title.clone(), text));
    }
    for (n, c) in line.title.chars().enumerate() {
        let mut format = egui::TextFormat::simple(title.clone(), text);
        if hits.contains(&n) {
            format.underline = Stroke::new(1.0, text);
        }
        job.append(c.encode_utf8(&mut [0; 4]), 0.0, format);
    }
    let galley = painter.layout_job(job);
    let at = pos2(row.left() + TEXT_PAD, row.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, text);
    if let Some(key) = line.key {
        painter.text(
            pos2(row.right() - TEXT_PAD, row.center().y),
            Align2::RIGHT_CENTER,
            key,
            FontId::monospace(KEY_FONT),
            t.faint,
        );
    }
}
