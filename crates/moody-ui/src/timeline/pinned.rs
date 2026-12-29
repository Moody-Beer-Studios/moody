//! The master and the monitor on one line pinned under the tracks, as their strips stand at
//! the end of the mixer: the tracks scroll beneath it. The master is a header in the tracks'
//! columns: its name, its fx and the level block (its meter and gain). The monitor stands
//! beside it, under the lanes: its level, which has no meter, Mute, Dim, Mono, Swap, Ref
//! and Phones. They are not tracks: not selected, moved or dropped on. Each is hidden and shown
//! on its own (`track.toggle_hidden`), and the line is as low as a row goes, whatever the
//! tracks' height: it takes room from them.

use super::header::{LETTER, LevelDrag};
use super::{Frame, Press};
use crate::app::App;
use crate::context::Target;
use crate::gestures::{Kind, Place, SHIFT, headers};
use crate::kit::icon::fx_rack;
use crate::kit::{self, Look, State, button, level};
use crate::pointer::Pointer;
use eframe::egui::{self, Pos2, Rect, pos2};
use moody_model::{AutoOwner, AutoTarget};
use serde_json::{Value, json};

/// The line's height, with the hair line under it.
pub(crate) const PIN_H: f32 = 24.0;
/// The least of the tracks' area the line leaves: it is gone in a timeline too short for it.
const LEAST_LANES: f32 = 72.0;
/// The monitor's switches, in the order the mixer's strip has them, and what each runs.
const SWITCHES: [(&str, &str); 4] = [
    ("Dim", "monitor.toggle_dim"),
    ("Mono", "monitor.toggle_mono"),
    ("Swap", "monitor.toggle_swap"),
    ("Mute", "monitor.toggle_mute"),
];
const MUTE: usize = 3;
/// The monitor's columns, from the lanes' left edge: its name, which the level's value
/// takes the place of while it is pointed at or held, and the block after it.
const NAME: f32 = 12.0;
const NAME_W: f32 = 56.0;
const AFTER_BLOCK: f32 = 9.0;
/// Between the switches and what opens a window.
const APART: f32 = 8.0;

/// The master or the monitor on the pinned line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinnedRow {
    /// Its side of the line: under the headers, or under the lanes.
    pub rect: Rect,
    pub name: Rect,
    /// The level block: the master's in the tracks' column, the meter and the gain in one.
    pub level: Rect,
    /// Where the level is written while it is pointed at or held: beside the master's fx, and
    /// in the place of the monitor's name.
    pub value: Rect,
    /// The master's fx, before its level: opens the list of its chain.
    pub fx: Option<Rect>,
    /// The monitor's Mute, after its level.
    pub mute: Option<Rect>,
    /// The monitor's Dim, Mono and Swap; none for one that had to give way.
    pub words: [Option<Rect>; 3],
    /// How many gave way, behind a button that opens the monitor's menu, which has them.
    pub more: Option<(Rect, usize)>,
    /// *Ref*, which hears the reference in the mix's place.
    pub reference: Option<Rect>,
    /// *Phones*, which opens the headphone mixes.
    pub phones: Option<Rect>,
}

/// Where the pinned line is: the master, and beside it the monitor, each while shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinnedLayout {
    /// The line across the timeline, with the hair line above it.
    pub rect: Rect,
    pub master: Option<PinnedRow>,
    pub monitor: Option<PinnedRow>,
}

impl PinnedLayout {
    /// What is shown, left to right, and whether each is the monitor.
    fn rows(&self) -> impl Iterator<Item = (&PinnedRow, bool)> {
        self.master.iter().map(|row| (row, false)).chain(self.monitor.iter().map(|row| (row, true)))
    }
}

/// What a press on a pinned row's level block drags.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PinLevel {
    pub monitor: bool,
    pub at: Pos2,
    pub orig: f64,
    pub drag: LevelDrag,
}

/// The master's side of the line, in the tracks' columns.
fn master_row(left: f32, split: f32, y: f32) -> PinnedRow {
    let width = split - left;
    let facts = super::header::Facts { stereo: true, ..Default::default() };
    let head = super::header::header_layout(moody_model::TrackId::new(), left, width, y, PIN_H, facts);
    let end = super::header::columns(left, width).0;
    // Where a track has its pan.
    let fx = Rect::from_min_size(pos2(end - button::HEAD_W, y + 1.0), egui::vec2(button::HEAD_W, button::HEAD_H));
    let value_top = fx.center().y - level::VALUE_H * 0.5;
    let value = Rect::from_min_max(pos2(fx.left() - 56.0, value_top), pos2(fx.left() - 6.0, value_top + level::VALUE_H));
    PinnedRow {
        rect: Rect::from_min_max(pos2(left, y), pos2(split - 1.0, y + PIN_H - 1.0)),
        name: Rect::from_min_max(head.name.min, pos2(value.left(), head.name.bottom())),
        level: head.level,
        value,
        fx: Some(fx),
        mute: None,
        words: [None; 3],
        more: None,
        reference: None,
        phones: None,
    }
}

impl App {
    /// How much of the timeline `rect` the line takes, with the hair line above it: where the
    /// tracks' lanes end, from its bottom. Nothing with both hidden, or no room for it.
    pub(super) fn pinned_height(&self, rect: Rect) -> f32 {
        let view = self.session.view();
        let room = rect.height() - super::RULER_H - self.global_h() - LEAST_LANES;
        let shown = !(view.master_hidden && view.monitor_hidden);
        if shown && room >= PIN_H + 1.0 { PIN_H + 1.0 } else { 0.0 }
    }

    /// Where the pinned line is; none in a timeline too short for it, or with both hidden.
    pub fn pinned_layout(&self) -> Option<PinnedLayout> {
        let window = self.window;
        if self.pinned_height(window) == 0.0 {
            return None;
        }
        let y = window.bottom() - PIN_H;
        let (left, split, right) = (window.left(), self.lanes.left(), window.right());
        let view = self.session.view();
        Some(PinnedLayout {
            rect: Rect::from_min_max(pos2(left, y - 1.0), pos2(right, window.bottom())),
            master: (!view.master_hidden).then(|| master_row(left, split, y)),
            monitor: (!view.monitor_hidden).then(|| self.monitor_row(split, right, y)),
        })
    }

    /// The monitor's side of the line. Where it is too narrow for every word, Swap, Mono and
    /// Dim give way in that order, one that is on after those that are off.
    fn monitor_row(&self, left: f32, right: f32, y: f32) -> PinnedRow {
        let section = self.monitor_section();
        let on = [section.dim, section.mono, section.swap];
        let top = y + super::header::line_1(PIN_H, true);
        let name = Rect::from_min_size(pos2(left + NAME, top), egui::vec2(NAME_W, LETTER.y));
        let block = Rect::from_min_size(pos2(name.right(), top + 1.0), egui::vec2(level::MID, level::H));
        let mute = Rect::from_min_size(pos2(block.right() + AFTER_BLOCK, top), LETTER);
        let width = |word: &str| button::head_word_width(word) + 4.0;
        let (reference, phones) = (width("Ref"), width("Phones"));
        let room = right - NAME - phones - button::HEAD_GAP - reference - APART - (mute.right() + button::HEAD_GAP);
        let mut shown = [true; 3];
        let takes = |shown: &[bool; 3]| {
            let words = (0..3).filter(|n| shown[*n]).map(|n| width(SWITCHES[n].0) + button::HEAD_GAP).sum::<f32>();
            words + if shown.contains(&false) { button::HEAD_W + button::HEAD_GAP } else { 0.0 }
        };
        while takes(&shown) > room && shown.contains(&true) {
            let last = |lit: bool| (0..3).rev().find(|n| shown[*n] && on[*n] == lit);
            let Some(n) = last(false).or(last(true)) else { break };
            shown[n] = false;
        }
        let mut x = mute.right() + button::HEAD_GAP;
        let mut next = |w: f32| {
            let r = Rect::from_min_size(pos2(x, y + 1.0), egui::vec2(w, button::HEAD_H));
            x += w + button::HEAD_GAP;
            r
        };
        let words = [0, 1, 2].map(|n| shown[n].then(|| next(width(SWITCHES[n].0))));
        let gone = shown.iter().filter(|shown| !**shown).count();
        let more = (gone > 0).then(|| (next(button::HEAD_W), gone));
        let [reference, phones] = [reference, phones].map(|w| next(w).translate(egui::vec2(APART - button::HEAD_GAP, 0.0)));
        PinnedRow {
            rect: Rect::from_min_max(pos2(left, y), pos2(right, y + PIN_H - 1.0)),
            name,
            level: block,
            value: Rect::from_center_size(name.center(), egui::vec2(NAME_W - 12.0, level::VALUE_H)),
            fx: None,
            mute: Some(mute),
            words,
            more,
            reference: Some(reference).filter(|r| r.right() <= right),
            phones: Some(phones).filter(|r| r.right() <= right),
        }
    }

    /// The place of the table of gestures at `p` on the pinned line.
    fn pinned_place(&self, layout: &PinnedLayout, p: Pos2) -> Place {
        let on = |r: Option<Rect>| r.is_some_and(|r| r.contains(p));
        let monitor = p.x >= self.lanes.left();
        match if monitor { layout.monitor } else { layout.master } {
            None => headers::PIN_EMPTY,
            Some(row) if monitor => match () {
                () if row.level.contains(p) => headers::PIN_MONITOR_LEVEL,
                () if on(row.more.map(|(r, _)| r)) => headers::PIN_MONITOR_MORE,
                () if on(row.reference) => headers::PIN_MONITOR_REF,
                () if on(row.mute) || on(row.phones) || row.words.iter().any(|r| on(*r)) => headers::PIN_MONITOR_BUTTON,
                () => headers::PIN_MONITOR,
            },
            Some(row) if row.level.contains(p) => headers::PIN_MASTER_LEVEL,
            Some(row) if on(row.fx) => headers::PIN_MASTER_FX,
            Some(_) => headers::PIN_MASTER,
        }
    }

    /// A press under the tracks' area is the pinned rows': it never reaches a track
    /// scrolled beneath them.
    pub(super) fn press_pinned(&mut self, f: &Frame, p: Pos2) -> bool {
        if p.y < f.lanes.bottom() {
            return false;
        }
        let Some(layout) = self.pinned_layout() else { return false };
        let place = self.pinned_place(&layout, p);
        self.press_on(place);
        let level_of = |row: Option<&PinnedRow>| row.map_or(LevelDrag { span: level::LEAST_SPAN, up: false }, block);
        fn block(row: &PinnedRow) -> LevelDrag {
            match row.level.width() < 20.0 {
                true => LevelDrag { span: row.level.height().max(level::LEAST_RISE), up: true },
                false => LevelDrag { span: row.level.width().max(level::LEAST_SPAN), up: false },
            }
        }
        if place == headers::PIN_MASTER_LEVEL {
            // As the mixer's fader: a second press soon after the first is 0 dB.
            if self.pin_click.second(false, f.now) {
                self.does(Kind::Double);
                if !self.automate_once(AutoOwner::Master, &AutoTarget::Gain, 0.0) {
                    self.act("master.set_gain", json!({ "db": 0.0 }));
                }
            } else {
                let orig = self.master_level();
                self.press = Press::PinLevel(PinLevel { monitor: false, at: p, orig, drag: level_of(layout.master.as_ref()) });
            }
        } else if place == headers::PIN_MONITOR_LEVEL {
            if self.pin_click.second(true, f.now) {
                self.does(Kind::Double);
                self.set_monitor(|m| m.level_db = 0.0, true);
            } else {
                let orig = self.monitor_section().level_db;
                self.press = Press::PinLevel(PinLevel { monitor: true, at: p, orig, drag: level_of(layout.monitor.as_ref()) });
            }
        } else if place == headers::PIN_MASTER_FX {
            self.does(Kind::Click);
            self.toggle_fx_list(None, layout.master.and_then(|row| row.fx).unwrap_or(Rect::NOTHING));
        } else if place == headers::PIN_MONITOR_MORE {
            self.does(Kind::Click);
            self.open_context_on(p, Target::Monitor);
        } else if place == headers::PIN_MONITOR_REF {
            self.does(Kind::Click);
            self.toggle_reference();
        } else if place == headers::PIN_MONITOR_BUTTON {
            let rects = layout.monitor.map_or([None; 4], |row| [row.words[0], row.words[1], row.words[2], row.mute]);
            if let Some(n) = rects.iter().position(|r| r.is_some_and(|r| r.contains(p))) {
                self.does(Kind::Click);
                self.audio_command(SWITCHES[n].1, &Value::Null);
            } else {
                self.does(Kind::Click);
                self.toggle_lower(crate::panel::Lower::Cues);
            }
        }
        true
    }

    /// Whether the pinned level under `p` is the thin meter, dragged up and down; none
    /// where there is no level.
    pub(super) fn pinned_level_at(&self, p: Pos2) -> Option<bool> {
        let layout = self.pinned_layout()?;
        layout.rows().map(|(row, _)| row.level).find(|r| r.contains(p)).map(|r| r.width() < 20.0)
    }

    /// The master's level as its block shows it: its automation's while that plays.
    fn master_level(&self) -> f64 {
        let gain = self.session.project().props.master.gain_db;
        self.shown_value(AutoOwner::Master, &AutoTarget::Gain).unwrap_or(gain)
    }

    /// Follows a drag of a pinned row's level block: the master's gain as one undo step, or
    /// written to its lane; the monitor's level, which is this machine's.
    pub(super) fn drag_pinned(&mut self, p: Pos2, fine: bool) {
        let Press::PinLevel(held) = self.press else { return };
        let d = self.finer.moved(p, fine, crate::finer::FINE);
        if (p - held.at).length() > 2.0 {
            self.pin_click.forget();
        }
        // Back where it was pressed is no edit: a click leaves no undo step.
        if d == egui::Vec2::ZERO && !self.session.previewing() && !self.pin_moved {
            return;
        }
        self.does_live(Kind::Drag, SHIFT);
        self.pin_moved = true;
        let db = level::dragged(held.orig, if held.drag.up { -d.y } else { d.x }, held.drag.span);
        if held.monitor {
            self.set_monitor(|m| m.level_db = db, false);
        } else if !self.automate(AutoOwner::Master, &AutoTarget::Gain, db) {
            self.preview("master.set_gain", json!({ "db": db }));
        }
    }

    /// Lets go of a pinned level: the monitor's is kept for this machine.
    pub(super) fn release_pinned(&mut self, press: &Press) {
        if let Press::PinLevel(held) = press {
            if held.monitor && self.pin_moved {
                self.set_monitor(|_| {}, true);
            }
            self.pin_moved = false;
        }
    }

    /// Escape on a pinned level held: the monitor's level has no preview to take back.
    pub(crate) fn pinned_escape(&mut self) -> bool {
        let Press::PinLevel(held) = self.press else { return false };
        if held.monitor {
            self.set_monitor(|m| m.level_db = held.orig, false);
        }
        self.session.cancel_preview();
        (self.press, self.pin_moved) = (Press::None, false);
        true
    }

    /// A right click on a pinned row opens its menu: the Master menu, as on its strip, or the
    /// monitor's.
    pub(super) fn right_on_pinned(&mut self, p: Pos2) {
        let Some(layout) = self.pinned_layout() else { return };
        let place = self.pinned_place(&layout, p);
        self.did(place, Kind::Right);
        if place == headers::PIN_MONITOR_REF {
            self.toggle_lower(crate::panel::Lower::Reference);
        } else if place != headers::PIN_EMPTY {
            self.open_context_on(p, if p.x < self.lanes.left() { Target::Master } else { Target::Monitor });
        }
    }

    /// The line, over whatever of the tracks reaches under them.
    pub(super) fn draw_pinned(&self, painter: &egui::Painter, f: &Frame) {
        let t = &self.theme;
        let Some(layout) = self.pinned_layout() else { return };
        let painter = painter.with_clip_rect(Rect::from_min_max(layout.rect.min, f.rect.max));
        // A hidden one leaves its side as ground alone.
        painter.rect_filled(layout.rect, 0.0, t.bg);
        let pointer = f.below.filter(|_| matches!(self.press, Press::None));
        let state = |r: Rect| State::at(r, pointer, f.down);
        let section = self.monitor_section();
        for (row, monitor) in layout.rows() {
            painter.rect_filled(row.rect, 0.0, t.panel);
            let clip = painter.with_clip_rect(row.rect);
            let name = if monitor { "Monitor" } else { "Master" };
            let ink = if monitor && section.mute { t.dim } else { t.text };
            let held = matches!(self.press, Press::PinLevel(held) if held.monitor == monitor);
            let pointed = pointer.is_some_and(|p| row.level.contains(p));
            let level_state = match (held, pointed) {
                (true, _) => State::Press,
                (false, true) => State::Hover,
                _ => State::Rest,
            };
            let written = held || pointed;
            if !(monitor && written) {
                let mut job = egui::text::LayoutJob::simple_singleline(name.into(), kit::font::bold(12.0), ink);
                job.wrap = egui::text::TextWrapping::truncate_at_width((row.name.width() - 6.0).max(0.0));
                let galley = clip.layout_job(job);
                clip.galley(pos2(row.name.left(), row.name.center().y - galley.size().y * 0.5), galley, ink);
            }
            // The monitor has no meter, as its strip: one empty rail under its level.
            let (volume, shown) = match monitor {
                true => {
                    let floor = [crate::meter::FLOOR; 2];
                    let shown = level::Level { now: floor, hold: floor, rails: level::Rails::One, clip: false, volume: 0.0 };
                    (section.level_db, shown)
                }
                false => {
                    let m = self.master_meter();
                    (
                        self.master_level(),
                        level::Level { now: m.db, hold: m.hold, rails: level::Rails::Two, clip: m.clip, volume: 0.0 },
                    )
                }
            };
            level::draw(&clip, t, row.level, &level::Level { volume, ..shown }, level_state);
            if written {
                level::value(&clip, t, row.value.right_top(), volume, held);
            }
            if let Some(r) = row.fx {
                let chain = &self.session.project().props.master.fx;
                let runs = chain.iter().filter(|slot| !slot.bypass).count();
                let group = t.head_group(false);
                button::head_ground(&clip, r, group);
                let open = self.fx_list_owner() == Some(None);
                let look = match (open, state(r)) {
                    (false, State::Rest | State::NotNow) => Look::new(egui::Color32::TRANSPARENT, group.ink),
                    (on, state) => t.head_button(state, on, true),
                };
                button::head_ground(&clip, r, look);
                let ink = if runs == 0 && !chain.is_empty() { t.faint.gamma_multiply(0.45) } else { look.ink };
                fx_rack(&clip, r.center(), ink, runs.min(3));
            }
            let on = [section.dim, section.mono, section.swap, section.mute];
            if let Some(r) = row.mute {
                button::letter(&clip, r, "M", t.letter_button(state(r), on[MUTE].then_some(t.mute_fill)));
            }
            for (n, r) in row.words.iter().enumerate() {
                let Some(r) = *r else { continue };
                // On a faint ground at rest, as a header's groups: they read as buttons.
                let look = match (on[n], state(r)) {
                    (true, state) => t.head_lit(state, if n == 0 { t.solo } else { t.accent }),
                    (false, State::Rest | State::NotNow) => t.head_group(false),
                    (false, state) => t.head_button(state, false, true),
                };
                button::head_ground(&clip, r, look);
                let font = egui::FontId::proportional(11.0);
                clip.text(r.center(), egui::Align2::CENTER_CENTER, SWITCHES[n].0, font, look.ink);
            }
            if let Some((r, n)) = row.more {
                button::head_more(&clip, t, r, n, state(r));
            }
            if let Some(r) = row.reference {
                let look = match (self.reference_button().0, state(r)) {
                    (true, _) => Look::new(t.reference, egui::Color32::WHITE),
                    (false, State::Rest | State::NotNow) => t.head_group(false),
                    (false, state) => t.head_button(state, false, true),
                };
                button::head_ground(&clip, r, look);
                clip.text(r.center(), egui::Align2::CENTER_CENTER, "Ref", egui::FontId::proportional(11.0), look.ink);
            }
            if let Some(r) = row.phones {
                let (heard, gone, _) = self.phones_button();
                let look = match (heard, state(r)) {
                    (true, state) => t.head_lit(state, t.accent),
                    (false, State::Rest | State::NotNow) => t.head_group(false),
                    (false, state) => t.head_button(state, false, true),
                };
                button::head_ground(&clip, r, look);
                let ink = if gone && !heard { t.armed } else { look.ink };
                if gone {
                    button::edge(&clip, r, button::HEAD_R, t.armed);
                }
                clip.text(r.center(), egui::Align2::CENTER_CENTER, "Phones", egui::FontId::proportional(11.0), ink);
            }
        }
        // The line the tracks scroll under, and the one under this, as under a track's.
        let (top, bottom) = (layout.rect.top(), layout.rect.bottom());
        for y in [top, bottom - 1.0] {
            painter.rect_filled(Rect::from_min_max(pos2(layout.rect.left(), y), pos2(layout.rect.right(), y + 1.0)), 0.0, t.line);
        }
        // Between the headers and the lanes, as beside the tracks.
        let x = self.lanes.left() - 1.0;
        painter.rect_filled(Rect::from_min_max(pos2(x, top), pos2(x + 1.0, f.rect.bottom())), 0.0, t.line);
        if matches!(self.press, Press::None) {
            self.pinned_tips(&f.pointer_below, &layout);
        }
    }

    /// What the rows' controls are, after a rest on them.
    fn pinned_tips(&self, pointer: &Pointer, layout: &PinnedLayout) {
        if let Some(r) = layout.master.and_then(|row| row.fx).filter(|_| self.fx_list_owner() != Some(None)) {
            let says = match self.session.project().props.master.fx.len() {
                0 => "No fx on the master: add one".to_string(),
                n => format!("{n} fx on the master: open the chain"),
            };
            self.tip(pointer, r, says, "");
        }
        if let Some(master) = &layout.master {
            self.tip(pointer, master.level, "The master's volume and its level", "master.set_gain");
        }
        let Some(monitor) = &layout.monitor else { return };
        for (r, (_, action)) in [monitor.words[0], monitor.words[1], monitor.words[2], monitor.mute].into_iter().zip(SWITCHES) {
            if let Some(r) = r {
                self.tip_of(pointer, r, action);
            }
        }
        if let Some((r, _)) = monitor.more {
            self.tip(pointer, r, "More of the monitor's switches", "");
        }
        if let Some(r) = monitor.reference {
            self.tip(pointer, r, self.reference_button().1, crate::referencewindow::TOGGLE);
        }
        if let Some(r) = monitor.phones {
            self.tip(pointer, r, self.phones_button().2, crate::cuewindow::TOGGLE);
        }
        let says = "The monitor's level: what you hear, never what is rendered";
        self.tip(pointer, monitor.level, says, "");
    }
}
