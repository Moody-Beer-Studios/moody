//! The History window (the design page's `history`, a task's window of its own): every step
//! of the undo history, oldest at the top, the redo side dim after the state the project is
//! in, and where it was saved. A click on a line goes to the state after that step, undoing
//! or redoing the steps between (`edit.go_to_step`), so the window and ⌘Z agree.

use crate::app::App;
use crate::gestures::Kind;
use crate::gestures::panels as places;
use crate::panel::Lower;
use eframe::egui::{self, Align2, CursorIcon, FontId, Painter, Pos2, Rect, Stroke, pos2, vec2};
use moody_core::HistoryLine;
use serde_json::json;

/// The key and the palette's command that show and hide the window.
pub(crate) const TOGGLE: &str = "view.toggle_history";
const ROW_H: f32 = 22.0;
/// A line that marks a state rather than a step: the start, and where it was saved.
const MARK_H: f32 = 18.0;
const FOOT_H: f32 = 26.0;
const TIME_W: f32 = 36.0;

#[derive(Default)]
pub(crate) struct HistoryWindow {
    /// How far the list is scrolled, points.
    scroll: f32,
    /// The state the list was last scrolled to show, so that it follows a new step or an
    /// undo but stays where it was scrolled otherwise.
    shown: Option<(usize, usize)>,
    /// The size of the history as the foot says it, and the revision it was measured at.
    bytes: Option<(u64, usize)>,
}

/// What a row of the list is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryRow {
    /// The start: the project as it was opened, or as old as the history kept with it.
    Start,
    /// A step, counted from 1 at the oldest: a click goes to the state after it.
    Step(usize),
    /// Where the project was saved, after this many steps.
    Saved(usize),
}

impl HistoryRow {
    /// How many steps are done in the state the row stands for.
    pub fn state(self) -> usize {
        match self {
            HistoryRow::Start => 0,
            HistoryRow::Step(n) | HistoryRow::Saved(n) => n,
        }
    }
}

/// Where the window's parts are, for drawing, the pointer, and tests.
#[derive(Clone, Debug)]
pub struct HistoryLayout {
    pub zone: Rect,
    pub list: Rect,
    /// The rows in sight, top to bottom.
    pub rows: Vec<(HistoryRow, Rect)>,
    pub foot: Rect,
}

impl HistoryLayout {
    pub fn row(&self, row: HistoryRow) -> Option<Rect> {
        self.rows.iter().find(|(r, _)| *r == row).map(|(_, rect)| *rect)
    }
}

/// `secs` since 1970 as the local hour and minute.
fn clock(secs: u64) -> String {
    let (_, _, _, hour, minute, _) = moody_core::local_time(secs as i64);
    format!("{hour:02}:{minute:02}")
}

/// `secs` since 1970 as the local day and month: 28 Nov.
fn day(secs: u64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let (_, month, day, _, _, _) = moody_core::local_time(secs as i64);
    format!("{day} {}", MONTHS[(month as usize).saturating_sub(1).min(11)])
}

fn size(bytes: usize) -> String {
    match bytes {
        0..1_000 => format!("{bytes} bytes"),
        1_000..1_000_000 => format!("{} KB", bytes.div_ceil(1_000)),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}

impl App {
    /// Whether the History window is shown.
    pub fn history_shown(&self) -> bool {
        self.panel_shown(Lower::History)
    }

    /// Where the History window's parts are, while it is shown.
    pub fn history_layout(&self) -> Option<HistoryLayout> {
        self.shown_zone(Lower::History).map(|zone| self.history_layout_in(zone))
    }

    /// The rows of the list, top to bottom, with each one's height.
    fn history_rows(&self) -> Vec<(HistoryRow, f32)> {
        let (total, _) = self.session.history_len();
        let saved = self.session.history_saved().map(|(n, _)| n).filter(|n| *n > 0);
        let mut rows = vec![(HistoryRow::Start, MARK_H)];
        for n in 1..=total {
            rows.push((HistoryRow::Step(n), ROW_H));
            if saved == Some(n) {
                rows.push((HistoryRow::Saved(n), MARK_H));
            }
        }
        rows
    }

    fn history_layout_in(&self, zone: Rect) -> HistoryLayout {
        let inner = Rect::from_min_max(zone.min + vec2(6.0, 6.0), zone.max - vec2(6.0, FOOT_H));
        let foot = Rect::from_min_max(pos2(zone.left(), zone.bottom() - FOOT_H), zone.max);
        let mut y = inner.top() - self.history.scroll;
        let mut rows = Vec::new();
        for (row, h) in self.history_rows() {
            let rect = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), h));
            if rect.bottom() > inner.top() && rect.top() < inner.bottom() {
                rows.push((row, rect));
            }
            y += h;
        }
        HistoryLayout { zone, list: inner, rows, foot }
    }

    /// The zone of the History window: takes the pointer, then draws.
    pub(crate) fn history_panel(&mut self, ui: &mut egui::Ui, painter: &Painter, zone: Rect) {
        let pointer = self.pointer_in(self.part_of(Lower::History), zone);
        let events = self.turned(&pointer);
        let layout = self.history_layout_in(zone);
        if let Some(p) = pointer.press() {
            match layout.rows.iter().find(|(_, r)| r.intersect(layout.list).contains(p)) {
                Some((row, _)) => {
                    let place = if matches!(row, HistoryRow::Step(_)) { places::HISTORY_STEP } else { places::HISTORY_MARK };
                    self.did(place, Kind::Click);
                    self.history_go(*row);
                }
                None => self.press_on(places::HISTORY_REST),
            }
        }
        let d = crate::scroll::wheel(&events).y;
        if d != 0.0 && pointer.over.is_some_and(|p| layout.list.contains(p)) {
            self.did(places::HISTORY_LIST, Kind::Wheel);
            self.history.scroll -= d;
        }
        // Scrolled to the present when it moved, as it does after a new step or an undo.
        let rows = self.history_rows();
        let (total, done) = self.session.history_len();
        if self.history.shown != Some((total, done)) {
            self.history.shown = Some((total, done));
            let top: f32 = rows.iter().take_while(|(row, _)| *row != HistoryRow::Step(done)).map(|(_, h)| h).sum();
            let top = if done == 0 { 0.0 } else { top };
            let s = &mut self.history.scroll;
            if top < *s {
                *s = top;
            } else if top + ROW_H > *s + layout.list.height() {
                *s = top + ROW_H - layout.list.height();
            }
        }
        let height: f32 = rows.iter().map(|(_, h)| h).sum();
        self.history.scroll = self.history.scroll.clamp(0.0, (height - layout.list.height()).max(0.0));

        let layout = self.history_layout_in(zone);
        if layout.rows.iter().any(|(_, r)| pointer.over.is_some_and(|p| r.intersect(layout.list).contains(p))) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        for (row, rect) in &layout.rows {
            if let HistoryRow::Step(n) = row
                && let Some(line) = self.session.history_line(n - 1)
            {
                let on = self.history_touched(&line);
                let tip = if on.is_empty() { line.title.clone() } else { format!("{}: {on}", line.title) };
                self.tip(&pointer, rect.intersect(layout.list), tip, "");
            }
        }
        self.draw_history(painter, &layout, pointer.over);
    }

    /// Goes to the state `row` stands for, and says how far it went.
    fn history_go(&mut self, row: HistoryRow) {
        let (_, done) = self.session.history_len();
        let to = row.state();
        if to == done {
            return;
        }
        self.act("edit.go_to_step", json!({ "step": to }));
        let n = to.abs_diff(done);
        let steps = if n == 1 { "1 step" } else { &format!("{n} steps") };
        let named = match row {
            HistoryRow::Start => "the start".to_string(),
            HistoryRow::Saved(_) => "where it was saved".to_string(),
            HistoryRow::Step(n) => self.session.history_line(n - 1).map_or(String::new(), |l| format!("“{}”", l.title)),
        };
        self.message = match to < done {
            true => format!("Back to {named}: {steps} undone, each still a step of redo"),
            false => format!("Forward to {named}: {steps} redone"),
        };
    }

    /// What a step touched, as a line says it faintly: the tracks by name, and the items.
    fn history_touched(&self, line: &HistoryLine) -> String {
        let project = self.session.project();
        let mut parts: Vec<String> =
            line.tracks.iter().filter_map(|id| project.track(*id)).map(|t| t.props.name.clone()).collect();
        if parts.len() > 2 {
            parts = vec![format!("{} tracks", parts.len())];
        }
        if line.items > 1 {
            parts.push(format!("{} items", line.items));
        }
        if line.project && parts.is_empty() {
            parts.push("the project".into());
        }
        parts.join(" · ")
    }

    fn draw_history(&mut self, painter: &Painter, layout: &HistoryLayout, hover: Option<Pos2>) {
        let t = self.theme.clone();
        painter.rect_filled(layout.zone, 0.0, t.panel);
        let (total, done) = self.session.history_len();
        let clip = painter.with_clip_rect(layout.list);
        let small = FontId::proportional(10.0);
        let body = FontId::proportional(11.0);
        let mono = FontId::monospace(10.0);
        for (row, rect) in &layout.rows {
            let later = row.state() > done;
            let lit = hover.is_some_and(|p| rect.intersect(layout.list).contains(p));
            match row {
                HistoryRow::Start | HistoryRow::Saved(_) => {
                    let label = match row {
                        HistoryRow::Start => match self.session.history_began() {
                            (_, true) => {
                                let oldest = self.session.history_line(0).map_or(0, |l| l.made);
                                format!("Kept from {}", day(oldest))
                            }
                            (opened, false) => format!("Opened {}", clock(opened)),
                        },
                        _ => match self.session.history_saved() {
                            Some((_, secs)) if secs > 0 => format!("Saved {}", clock(secs)),
                            _ => "Saved".to_string(),
                        },
                    };
                    let present = row.state() == done && *row == HistoryRow::Start;
                    let ink = if lit || present {
                        t.text
                    } else if later {
                        t.faint.gamma_multiply(0.5)
                    } else {
                        t.faint
                    };
                    let galley = clip.layout_no_wrap(label, small.clone(), ink);
                    let x = if *row == HistoryRow::Start { rect.left() + 30.0 } else { rect.center().x - galley.size().x / 2.0 };
                    let text = pos2(x, rect.center().y - galley.size().y / 2.0);
                    let y = rect.center().y.round() + 0.5;
                    let line = Stroke::new(1.0, t.line);
                    clip.line_segment([pos2(rect.left() + 6.0, y), pos2(text.x - 8.0, y)], line);
                    clip.line_segment([pos2(text.x + galley.size().x + 8.0, y), pos2(rect.right() - 6.0, y)], line);
                    clip.galley(text, galley, ink);
                    if present {
                        clip.rect_filled(Rect::from_min_size(rect.min, vec2(2.0, rect.height())), 0.0, t.accent);
                    }
                }
                HistoryRow::Step(n) => {
                    let Some(line) = self.session.history_line(n - 1) else { continue };
                    let present = *n == done;
                    if present || lit {
                        clip.rect_filled(*rect, 3.0, t.button);
                    }
                    if present {
                        clip.rect_filled(Rect::from_min_size(rect.min, vec2(2.0, rect.height())), 0.0, t.accent);
                    }
                    let fade = |c: egui::Color32| if later { c.gamma_multiply(0.45) } else { c };
                    let y = rect.center().y;
                    clip.text(pos2(rect.left() + 6.0, y), Align2::LEFT_CENTER, clock(line.made), mono.clone(), fade(t.faint));
                    let x = rect.left() + 6.0 + TIME_W + 8.0;
                    let room = Rect::from_min_max(pos2(x, rect.top()), pos2(rect.right() - 6.0, rect.bottom()));
                    let text = clip.with_clip_rect(room.intersect(layout.list));
                    let title = text.layout_no_wrap(line.title.clone(), body.clone(), fade(t.text));
                    let w = title.size().x;
                    text.galley(pos2(x, y - title.size().y / 2.0), title, fade(t.text));
                    let on = self.history_touched(&line);
                    if !on.is_empty() {
                        text.text(pos2(x + w + 8.0, y), Align2::LEFT_CENTER, on, body.clone(), fade(t.dim));
                    }
                }
            }
        }
        // The foot: how much is kept.
        painter.line_segment(
            [pos2(layout.foot.left(), layout.foot.top() + 0.5), pos2(layout.foot.right(), layout.foot.top() + 0.5)],
            Stroke::new(1.0, t.line),
        );
        let revision = self.session.revision();
        let bytes = match self.history.bytes {
            Some((at, bytes)) if at == revision => bytes,
            _ => {
                let bytes = self.session.history_bytes();
                self.history.bytes = Some((revision, bytes));
                bytes
            }
        };
        let steps = if total == 1 { "1 step".to_string() } else { format!("{total} steps") };
        let kept = if self.store().is_some() { "kept with the project" } else { "kept once the project is saved" };
        let foot = format!("{steps} · {kept} · {}", size(bytes));
        painter.text(pos2(layout.foot.left() + 12.0, layout.foot.center().y), Align2::LEFT_CENTER, foot, small, t.faint);
    }
}
