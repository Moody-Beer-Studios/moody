//! The Click panel (M-5), in the lower zone: the bars of the selected click region side by
//! side, each with its clicks drawn as bars of their level, as a step sequencer draws
//! them. A drag in a bar sets the levels under it (snapped to accent, beat, between and
//! silent; `⌘` sets any level), one undo step a drag; the buttons under a bar split its
//! beats; a double click on its number gives it back the region's pattern. The row on top
//! sets the region's own sound and split. Everything is an action (`click.set_bar`,
//! `click.reset_bar`, `click.set_pattern`), so the palette and scripts can do the same.

use crate::app::App;
use crate::mixer::{LOWER_H, Lower, MIN_LOWER_H};
use crate::scroll::Spans;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use moody_model::{CLICK_LEVELS, ClickPattern, ClickSound, Item, ItemId, TempoMap};
use serde_json::json;

const GRIP_H: f32 = 5.0;
const PAD: f32 = 8.0;
const TOP_H: f32 = 22.0;
const HEAD_H: f32 = 18.0;
const BUTTON_H: f32 = 16.0;
const BAR_GAP: f32 = 6.0;
const BEAT_GAP: f32 = 4.0;
const MIN_BAR_W: f32 = 76.0;
/// The splits of a beat the buttons offer; any other is set from the palette.
const SPLITS: [u32; 4] = [1, 2, 3, 4];
const DOUBLE_CLICK: f64 = 0.5;

/// A drag that sets the levels of one bar: where it began, and the levels so far.
#[derive(Clone, Debug)]
struct Paint {
    bar: u32,
    sub: u32,
    levels: Vec<f64>,
}

pub(crate) struct ClickPanel {
    /// Where the zone was drawn last frame.
    pub zone: Rect,
    window_h: f32,
    /// How far the bars are scrolled, points.
    scroll: f32,
    paint: Option<Paint>,
    grip: Option<(f32, f32)>,
    grip_click: Option<f64>,
    /// The bar whose number was last clicked, and when: a second click soon after resets it.
    head_click: Option<(u32, f64)>,
}

impl Default for ClickPanel {
    fn default() -> Self {
        ClickPanel {
            zone: Rect::NOTHING,
            window_h: 900.0,
            scroll: 0.0,
            paint: None,
            grip: None,
            grip_click: None,
            head_click: None,
        }
    }
}

/// One bar as the panel shows it.
#[derive(Clone, Debug)]
pub struct BarView {
    /// The song's bar, counted from 0.
    pub bar: u32,
    pub rect: Rect,
    pub head: Rect,
    /// Where its clicks are drawn and dragged, one rect each.
    pub cells: Vec<Rect>,
    pub splits: Vec<(u32, Rect)>,
    pub sub: u32,
    pub levels: Vec<f64>,
    /// It has a pattern of its own.
    pub own: bool,
    /// A signature starts here, or it is the first bar shown: "7/8".
    pub signature: Option<String>,
}

/// Where the panel's parts are, for drawing, the pointer, and tests.
#[derive(Clone, Debug)]
pub struct ClickLayout {
    pub zone: Rect,
    pub grip: Rect,
    pub sounds: Vec<(ClickSound, Rect)>,
    /// The region's own split of a beat.
    pub splits: Vec<(u32, Rect)>,
    /// Where the bars are, scrolled within it.
    pub strip: Rect,
    pub bars: Vec<BarView>,
    /// The region shown, if a click region is selected.
    pub region: Option<ItemId>,
}

impl ClickLayout {
    pub fn bar(&self, bar: u32) -> Option<&BarView> {
        self.bars.iter().find(|b| b.bar == bar)
    }
}

/// The level a point `frac` of the way up a cell sets: the nearest of the four steps, or
/// with `exact` any level, in twentieths.
fn level_at(frac: f32, exact: bool) -> f64 {
    let frac = frac.clamp(0.0, 1.0) as f64;
    if exact {
        return (frac * 20.0).round() / 20.0;
    }
    CLICK_LEVELS.into_iter().min_by(|a, b| (a - frac).abs().total_cmp(&(b - frac).abs())).unwrap_or(0.0)
}

fn csv(levels: &[f64]) -> String {
    levels.iter().map(|l| format!("{l}")).collect::<Vec<_>>().join(",")
}

impl App {
    /// Whether the lower zone shows the Click panel.
    pub fn click_shown(&self) -> bool {
        self.lower == Some(Lower::Click)
    }

    /// Where the Click panel is, while it is shown.
    pub fn click_layout(&self) -> Option<ClickLayout> {
        (self.click_shown() && self.click.zone.is_positive()).then(|| self.click_layout_in(self.click.zone))
    }

    /// The click region the panel edits: the first selected one.
    fn click_region(&self) -> Option<Item> {
        let selection = &self.session.view().selection.items;
        let composition = self.session.project().composition(self.session.view().composition)?;
        let tracks = composition.tracks_flat();
        let mut items = tracks.iter().flat_map(|(t, _)| t.items());
        items.find(|i| i.click_pattern().is_some() && selection.contains(&i.id)).cloned()
    }

    fn click_tempo(&self) -> TempoMap {
        let view = self.session.view();
        self.session.project().composition(view.composition).map(|c| c.props.tempo.clone()).unwrap_or_default()
    }

    /// `click.panel`: shows the Click panel, or closes the zone. With no click region
    /// selected, the one under the cursor on the first click track is, or that track's
    /// first: the panel always has something to show when there is a click.
    pub(crate) fn toggle_click_panel(&mut self) {
        self.toggle_lower(Lower::Click);
        if !self.click_shown() || self.click_region().is_some() {
            return;
        }
        let cursor = self.cursor();
        let view = self.session.view();
        let Some(composition) = self.session.project().composition(view.composition) else { return };
        let tracks = composition.tracks_flat();
        let Some((track, _)) = tracks.iter().find(|(t, _)| t.is_click()) else { return };
        let regions: Vec<&Item> = track.items().collect();
        let at = regions.iter().find(|i| i.start <= cursor && cursor < i.end()).or(regions.first());
        if let Some(id) = at.map(|i| i.id) {
            self.session.view_mut().selection.items = [id].into();
        }
    }

    fn click_layout_in(&self, zone: Rect) -> ClickLayout {
        let grip = Rect::from_min_max(zone.min, pos2(zone.right(), zone.top() + GRIP_H));
        let inner = Rect::from_min_max(zone.min + vec2(PAD, GRIP_H + PAD - 2.0), zone.max - vec2(PAD, PAD));
        let mut out = ClickLayout {
            zone,
            grip,
            sounds: Vec::new(),
            splits: Vec::new(),
            strip: Rect::from_min_max(pos2(inner.left(), inner.top() + TOP_H + 8.0), inner.max),
            bars: Vec::new(),
            region: None,
        };
        let Some(region) = self.click_region() else { return out };
        let Some(pattern) = region.click_pattern() else { return out };
        out.region = Some(region.id);
        // The top row: the region's sound, then its split of a beat.
        let mut x = inner.left() + 210.0;
        for sound in ClickSound::ALL {
            out.sounds.push((sound, Rect::from_min_size(pos2(x, inner.top() + 3.0), vec2(48.0, BUTTON_H))));
            x += 51.0;
        }
        x += 70.0;
        for split in SPLITS {
            out.splits.push((split, Rect::from_min_size(pos2(x, inner.top() + 3.0), vec2(24.0, BUTTON_H))));
            x += 27.0;
        }

        // The bars the region plays, side by side.
        let tempo = self.click_tempo();
        let first = tempo.bar_at_secs(region.start).floor().max(0.0) as u32;
        let end = tempo.bar_at_secs(region.end()).ceil().max(first as f64 + 1.0) as u32;
        let strip = out.strip;
        // Whole bars only: one an edge would cut is left out, and the scroll stops at bars.
        let widths = self.click_bar_widths();
        let spans = Spans::stacked(widths.iter().copied(), 0.0, BAR_GAP);
        let places = spans.place(strip.width(), self.click.scroll);
        for (bar, at) in (first..end).zip(places) {
            let Some(at) = at else { continue };
            let signature = tempo.signature_at_bar(bar);
            let (sub, levels) = pattern.bar_levels(bar, signature.beats_per_bar);
            let cell = bar_cell(sub);
            let beats = signature.beats_per_bar as f32;
            let w = widths[(bar - first) as usize];
            let rect = Rect::from_min_size(pos2(strip.left() + at, strip.top()), vec2(w, strip.height()));
            let head = Rect::from_min_size(rect.min, vec2(w, HEAD_H));
            let buttons_top = rect.bottom() - BUTTON_H - 4.0;
            let body =
                Rect::from_min_max(pos2(rect.left() + 6.0, head.bottom() + 4.0), pos2(rect.right() - 6.0, buttons_top - 6.0));
            let spare = body.width() - (levels.len() as f32 * cell + (beats - 1.0) * BEAT_GAP);
            let cells = (0..levels.len())
                .map(|n| {
                    let beat = (n as u32 / sub) as f32;
                    let left = body.left() + spare * 0.5 + n as f32 * cell + beat * BEAT_GAP;
                    Rect::from_min_max(pos2(left, body.top()), pos2(left + cell, body.bottom()))
                })
                .collect();
            let bw = (w - 12.0 - 3.0 * (SPLITS.len() as f32 - 1.0)) / SPLITS.len() as f32;
            let splits = SPLITS
                .iter()
                .enumerate()
                .map(|(n, s)| {
                    (*s, Rect::from_min_size(pos2(rect.left() + 6.0 + n as f32 * (bw + 3.0), buttons_top), vec2(bw, BUTTON_H)))
                })
                .collect();
            let starts = bar == first || tempo.signatures().iter().any(|s| s.bar == bar);
            out.bars.push(BarView {
                bar,
                rect,
                head,
                cells,
                splits,
                sub,
                levels,
                own: pattern.bar(bar).is_some(),
                signature: starts.then(|| format!("{}/{}", signature.beats_per_bar, signature.beat_unit)),
            });
        }
        out
    }

    /// The lower zone, when it shows the Click panel: takes the pointer, then draws.
    pub(crate) fn click_panel(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::hover());
        self.click.zone = resp.rect;
        self.click.window_h = ui.ctx().content_rect().height();
        self.click_pointer(ui, resp.rect);
        let layout = self.click_layout_in(resp.rect);
        self.draw_click(&painter, &layout);
    }

    fn click_pointer(&mut self, ui: &mut egui::Ui, zone: Rect) {
        let (hover, pressed, down, released, now, command, events) = ui.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.time,
                i.modifiers.command,
                i.events.clone(),
            )
        });
        // A drag that Escape took back is over.
        if self.click.paint.is_some() && !self.session.previewing() {
            self.click.paint = None;
        }
        let blocked = self.palette.is_some() || self.context.is_some() || self.input_menu.is_some();
        let over = hover.filter(|p| zone.contains(*p) && !blocked);
        let layout = self.click_layout_in(zone);
        if let Some(p) = over.filter(|_| pressed) {
            self.click_press(p, &layout, now, command);
        }
        if let (true, Some(p), Some((at, base))) = (down, hover, self.click.grip) {
            let most = (self.click.window_h - 300.0).max(MIN_LOWER_H);
            self.lower_h = (base + at - p.y).clamp(MIN_LOWER_H, most);
        }
        if let (true, Some(p), Some(paint)) = (down, hover, self.click.paint.clone()) {
            self.click_paint(p, &layout, paint, command);
        }
        if released {
            self.click.grip = None;
            if self.click.paint.take().is_some() {
                self.session.commit_preview();
            }
        }
        if over.is_some() {
            let d = crate::scroll::wheel(&events);
            // Across, or down as across: the bars run one way only.
            self.click.scroll -= if d.x.abs() > d.y.abs() { d.x } else { d.y };
        }
        let spans = Spans::stacked(self.click_bar_widths(), 0.0, BAR_GAP);
        self.click.scroll = self.click.scroll.clamp(0.0, spans.most(layout.strip.width()));
        let icon = if self.click.grip.is_some() || over.is_some_and(|p| layout.grip.contains(p)) {
            Some(CursorIcon::ResizeVertical)
        } else if self.click.paint.is_some()
            || over.is_some_and(|p| layout.bars.iter().any(|b| b.cells.iter().any(|c| c.contains(p))))
        {
            Some(CursorIcon::PointingHand)
        } else {
            None
        };
        if let Some(icon) = icon {
            ui.ctx().set_cursor_icon(icon);
        }
    }

    /// How wide each bar of the region is, side by side.
    fn click_bar_widths(&self) -> Vec<f32> {
        let Some(region) = self.click_region() else { return Vec::new() };
        let Some(pattern) = region.click_pattern() else { return Vec::new() };
        let tempo = self.click_tempo();
        let first = tempo.bar_at_secs(region.start).floor().max(0.0) as u32;
        let end = tempo.bar_at_secs(region.end()).ceil().max(first as f64 + 1.0) as u32;
        (first..end)
            .map(|bar| {
                let beats = tempo.signature_at_bar(bar).beats_per_bar;
                let (sub, levels) = pattern.bar_levels(bar, beats);
                (levels.len() as f32 * bar_cell(sub) + (beats as f32 - 1.0) * BEAT_GAP + 12.0).max(MIN_BAR_W)
            })
            .collect()
    }

    fn click_press(&mut self, p: Pos2, layout: &ClickLayout, now: f64, command: bool) {
        if layout.grip.contains(p) {
            match self.click.grip_click.take() {
                Some(at) if now - at < DOUBLE_CLICK => self.lower_h = LOWER_H,
                _ => {
                    self.click.grip_click = Some(now);
                    self.click.grip = Some((p.y, self.lower_height(self.click.window_h)));
                }
            }
            return;
        }
        let Some(pattern) = self.click_region().and_then(|r| r.click_pattern().cloned()) else { return };
        let region_args = |pattern: &ClickPattern| json!({ "subdivision": pattern.subdivision, "sound": pattern.sound.name(), "accents": csv(&pattern.accents) });
        if let Some((sound, _)) = layout.sounds.iter().find(|(_, r)| r.contains(p)) {
            let changed = ClickPattern { sound: *sound, ..pattern.clone() };
            return self.act("click.set_pattern", region_args(&changed));
        }
        if let Some((split, _)) = layout.splits.iter().find(|(_, r)| r.contains(p)) {
            // Accents written for another split would land on the wrong clicks.
            let accents = if *split == pattern.subdivision { pattern.accents.clone() } else { Vec::new() };
            let changed = ClickPattern { subdivision: *split, accents, ..pattern.clone() };
            return self.act("click.set_pattern", region_args(&changed));
        }
        let Some(bar) = layout.bars.iter().find(|b| b.rect.contains(p)) else { return };
        let at_bar = bar.bar + 1;
        if bar.head.contains(p) {
            match self.click.head_click.take() {
                Some((b, at)) if b == bar.bar && now - at < DOUBLE_CLICK => {
                    self.act("click.reset_bar", json!({ "at_bar": at_bar }));
                }
                _ => {
                    self.click.head_click = Some((bar.bar, now));
                    let secs = self.click_tempo().bar_start_secs(bar.bar);
                    self.act("cursor.set", json!({ "seconds": secs }));
                }
            }
            return;
        }
        if let Some((split, _)) = bar.splits.iter().find(|(_, r)| r.contains(p)) {
            return self.act("click.set_bar", json!({ "at_bar": at_bar, "subdivision": split }));
        }
        if bar.cells.iter().any(|c| c.contains(p)) {
            let paint = Paint { bar: bar.bar, sub: bar.sub, levels: bar.levels.clone() };
            self.click_paint(p, layout, paint, command);
        }
    }

    /// Sets the level of the click under the pointer in the bar being painted, and shows
    /// the whole drag so far as one previewed step.
    fn click_paint(&mut self, p: Pos2, layout: &ClickLayout, mut paint: Paint, exact: bool) {
        let Some(bar) = layout.bar(paint.bar) else { return };
        let Some(n) = bar.cells.iter().position(|c| c.left() <= p.x && p.x < c.right()) else {
            self.click.paint = Some(paint);
            return;
        };
        let cell = bar.cells[n];
        let level = level_at((cell.bottom() - p.y) / cell.height(), exact);
        let first = self.click.paint.is_none();
        if !first && paint.levels.get(n) == Some(&level) {
            return;
        }
        if let Some(l) = paint.levels.get_mut(n) {
            *l = level;
        }
        let args = json!({ "at_bar": paint.bar + 1, "subdivision": paint.sub, "levels": csv(&paint.levels) });
        if let Err(e) = self.session.preview("click.set_bar", args) {
            self.message = e.to_string();
            self.session.cancel_preview();
            return;
        }
        self.click.paint = Some(paint);
    }

    fn draw_click(&self, painter: &Painter, layout: &ClickLayout) {
        let t = &self.theme;
        let zone = layout.zone;
        painter.rect_filled(zone, 0.0, t.bg);
        let lit = self.click.grip.is_some();
        painter.line_segment(
            [pos2(zone.left(), zone.top() + 0.5), pos2(zone.right(), zone.top() + 0.5)],
            Stroke::new(1.0, if lit { t.accent } else { t.line }),
        );
        let small = FontId::proportional(10.0);
        let body = FontId::proportional(11.0);
        let title = FontId::proportional(13.0);
        let top = zone.top() + GRIP_H + PAD - 2.0 + 3.0 + BUTTON_H * 0.5;
        let left = zone.left() + PAD;
        painter.text(pos2(left, top), Align2::LEFT_CENTER, "Click", title, t.text);
        let Some(region) = self.click_region() else {
            let hint = if self.session.project().all_tracks().iter().any(|t| t.is_click()) {
                "Select a click region to set its bars"
            } else {
                "There is no click yet: C adds a click track"
            };
            painter.text(zone.center(), Align2::CENTER_CENTER, hint, body, t.dim);
            return;
        };
        let Some(pattern) = region.click_pattern() else { return };
        let tempo = self.click_tempo();
        let first = tempo.bar_at_secs(region.start).floor().max(0.0) as u32 + 1;
        let last = tempo.bar_at_secs(region.end()).ceil().max(first as f64) as u32;
        let what = format!("bars {first}–{last}");
        painter.text(pos2(left + 44.0, top), Align2::LEFT_CENTER, what, body.clone(), t.dim);
        let button = |r: Rect, text: &str, on: bool| {
            painter.rect_filled(r, 3.0, if on { t.accent } else { t.line });
            let ink = if on { t.bg } else { t.dim };
            painter.text(r.center(), Align2::CENTER_CENTER, text, small.clone(), ink);
        };
        if let Some((_, r)) = layout.sounds.first() {
            painter.text(pos2(r.left() - 6.0, r.center().y), Align2::RIGHT_CENTER, "Sound", small.clone(), t.dim);
        }
        for (sound, r) in &layout.sounds {
            button(*r, sound.name(), pattern.sound == *sound);
        }
        if let Some((_, r)) = layout.splits.first() {
            painter.text(pos2(r.left() - 6.0, r.center().y), Align2::RIGHT_CENTER, "Per beat", small.clone(), t.dim);
        }
        for (split, r) in &layout.splits {
            button(*r, &split.to_string(), pattern.subdivision == *split);
        }
        if let Some((_, r)) = layout.splits.last() {
            let hint = "Drag in a bar to set its clicks (⌘ any level) · double-click its number for the region's";
            let room = zone.right() - PAD - r.right() - 16.0;
            if room > 120.0 {
                // Placed by its own width from the right edge: cut with "…", never by the edge.
                let galley = crate::scroll::fitted(painter, hint, small.clone(), t.faint, room);
                let at = pos2(zone.right() - PAD - galley.size().x, r.center().y - galley.size().y * 0.5);
                painter.galley(at, galley, t.faint);
            }
        }
        // How far along the bars are, when they do not all fit.
        let spans = Spans::stacked(self.click_bar_widths(), 0.0, BAR_GAP);
        let s = layout.strip;
        let bar = Rect::from_min_max(pos2(s.left() + 4.0, s.bottom() + 3.0), pos2(s.right() - 4.0, s.bottom() + 5.0));
        crate::scroll::draw_bar(painter, t, bar, s.width(), spans.total, self.click.scroll);

        let strip = painter.with_clip_rect(layout.strip);
        let cursor_bar = tempo.bar_at_secs(self.cursor()).floor().max(0.0) as u32;
        for bar in &layout.bars {
            let here = bar.bar == cursor_bar;
            strip.rect_filled(bar.rect, 4.0, if here { t.line } else { t.strip });
            if bar.own {
                strip.rect_stroke(bar.rect, 4.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
            }
            let number = (bar.bar + 1).to_string();
            let ink = if bar.own { t.accent } else { t.text };
            let at = pos2(bar.head.left() + 7.0, bar.head.center().y + 1.0);
            strip.text(at, Align2::LEFT_CENTER, number, body.clone(), ink);
            if let Some(signature) = &bar.signature {
                let at = pos2(bar.head.right() - 7.0, bar.head.center().y + 1.0);
                strip.text(at, Align2::RIGHT_CENTER, signature, small.clone(), t.dim);
            }
            // The clicks: a column each, as tall as it is loud; an accent in the accent.
            for (n, (cell, level)) in bar.cells.iter().zip(&bar.levels).enumerate() {
                let column = cell.shrink2(vec2(1.0, 0.0));
                strip.rect_filled(column, 1.5, t.groove);
                if *level <= 0.0 {
                    let dot = Rect::from_center_size(pos2(column.center().x, column.bottom() - 3.0), vec2(3.0, 3.0));
                    strip.rect_filled(dot, 1.5, t.faint);
                    continue;
                }
                let h = (column.height() * *level as f32).max(2.0);
                let fill = Rect::from_min_max(pos2(column.left(), column.bottom() - h), column.max);
                let ink = match *level >= 1.0 {
                    true => t.accent,
                    false => tint_of(t.text, if (n as u32).is_multiple_of(bar.sub) { 0.75 } else { 0.5 }),
                };
                strip.rect_filled(fill, 1.5, ink);
            }
            for (split, r) in &bar.splits {
                let on = bar.sub == *split;
                strip.rect_filled(*r, 3.0, if on { t.lit } else { t.line });
                strip.text(r.center(), Align2::CENTER_CENTER, split.to_string(), small.clone(), if on { t.text } else { t.dim });
            }
        }
    }
}

/// How wide a click is drawn in a bar split `sub` ways.
fn bar_cell(sub: u32) -> f32 {
    match sub {
        1..=4 => 12.0,
        5..=8 => 8.0,
        _ => 5.0,
    }
}

/// `colour` at `strength`, over nothing: for ink on the panel's own colours.
fn tint_of(colour: Color32, strength: f32) -> Color32 {
    colour.gamma_multiply(strength)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_snaps_to_the_four_levels_unless_exact() {
        assert_eq!(level_at(0.95, false), 1.0);
        assert_eq!(level_at(0.7, false), 0.6);
        assert_eq!(level_at(0.4, false), 0.3);
        assert_eq!(level_at(0.1, false), 0.0);
        assert_eq!(level_at(0.42, true), 0.4);
        assert_eq!(level_at(1.4, true), 1.0);
    }
}
