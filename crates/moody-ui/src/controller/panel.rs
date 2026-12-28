//! The controller's window: where its parts are, what its pointer does and its keys. Played, a
//! drag turns a control and a press strikes it, a control's name says what it plays; laid out,
//! the pointer moves the controls over the grid.

use super::drawing::{Asking, H, Kind, Sends, Source, W};
use super::*;
use crate::finer::Finer;
use crate::gestures::Kind as Gesture;
use crate::gestures::controller as places;
use crate::kit::control::{self, Parts, STEP};
use crate::kit::pick::about_width;
use crate::pointer::Pointer;
use eframe::egui::{self, CursorIcon, Painter, Pos2, Rect, Vec2, pos2, vec2};

const BAR_H: f32 = 34.0;
pub(super) const FOOT_H: f32 = 38.0;
const MARGIN: f32 = 12.0;
const EDGE: f32 = 10.0;
const GAP: f32 = 6.0;
const BUTTON_H: f32 = 22.0;
const FONT: f32 = 11.0;
/// The window's size the first time: a step of the grid is `STEP` points then.
pub(crate) const SIZE: Vec2 =
    vec2(W as f32 * STEP + 2.0 * MARGIN, H as f32 * STEP + 2.0 * MARGIN + BAR_H + FOOT_H + crate::titlebar::HEIGHT);
/// How far a drag turns a knob from one end to the other, points; with `⇧` this much finer.
const TRAVEL: f32 = 160.0;
const FINE: f32 = 160.0 / 1200.0;
/// How far the pointer goes before a press is a drag.
const DRAGS: f32 = 3.0;
const NAME_DRAGS: f32 = 5.0;

/// A button of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Does {
    Names,
    Tie,
    Lay,
    Stop,
    /// The pad that waits runs an action: the palette asks which.
    Act,
    /// Ends asking for the keys or for a knob's press.
    Cancel,
    Row,
    Keys,
    Add(Kind),
    Make(Kind),
    Ends(bool),
    Press,
    InRow,
    Remove,
}

/// Buttons and what they say.
type Labelled = Vec<(Does, String)>;

/// What the button is held on.
#[derive(Clone, Debug, Default)]
pub(crate) enum Held {
    #[default]
    None,
    /// A knob, fader or strip: from where, and where it is now.
    Turn { n: usize, from: f64, finer: Finer, at: Pos2, moved: bool },
    /// A pad, a button, a key: what it sends.
    Strike { source: Source, taken: bool },
    /// A name, which may be dragged to a value: where it hangs from.
    Name { n: usize, press: Pos2, at: Pos2, dragged: bool },
    /// The controls chosen, moved by whole steps.
    Carry { press: Pos2, by: (i32, i32), clash: bool, moved: bool },
    /// The corner of the one chosen: its size, and whether it may be that.
    Size { n: usize, press: Pos2, size: (i32, i32), fits: bool },
    /// A frame drawn around controls, beside those chosen before.
    Around { press: Pos2, at: Pos2, before: BTreeSet<usize> },
}

/// A control where it is drawn, and its parts.
#[derive(Clone, Debug)]
pub struct ControlAt {
    pub rect: Rect,
    pub kind: Kind,
    /// What it sends: "CC 21", "Note 36", "Pitch bend", "C3 to C5".
    pub says: String,
    /// What is turned or struck; the whole of keys.
    pub control: Rect,
    /// Its name and its effect's; nothing for keys and the pitch bend.
    pub label: Rect,
}

/// Where the window's parts are, for drawing, the pointer, and tests.
#[derive(Clone, Debug)]
pub struct ControllerLayout {
    pub zone: Rect,
    pub board: Rect,
    /// A step of the grid, points.
    pub step: f32,
    pub controls: Vec<ControlAt>,
    pub foot: Rect,
    pub(super) buttons: Vec<(Does, String, Rect)>,
    /// Where the words of the bar and of the foot begin, and where they end.
    pub(super) state: Rect,
    pub(super) says: Rect,
}

impl ControllerLayout {
    /// The control that sends `says`.
    pub fn control(&self, says: &str) -> Option<&ControlAt> {
        self.controls.iter().find(|c| c.says == says)
    }

    /// The button that says `label`.
    pub fn button(&self, label: &str) -> Option<Rect> {
        self.buttons.iter().find(|(_, l, _)| l == label).map(|(.., r)| *r)
    }

    pub(super) fn scale(&self) -> f32 {
        self.step / STEP
    }

    /// `rect` of the grid's steps, on the screen.
    fn placed(&self, x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect::from_min_size(self.board.min + vec2(x as f32, y as f32) * self.step, vec2(w as f32, h as f32) * self.step)
    }

    /// How many whole steps the way from `a` to `b` is.
    fn steps(&self, a: Pos2, b: Pos2) -> (i32, i32) {
        let d = (b - a) / self.step;
        (d.x.round() as i32, d.y.round() as i32)
    }
}

fn button_w(label: &str) -> f32 {
    about_width(label, FONT) + 16.0
}

impl App {
    /// Where the parts of the controller's window are, while it is shown.
    pub fn controller_layout(&self) -> Option<ControllerLayout> {
        self.shown_zone(Lower::Controller).map(|zone| self.controller_layout_in(zone))
    }

    fn controller_layout_in(&self, zone: Rect) -> ControllerLayout {
        let drawing = self.drawing();
        let c = &self.controllers;
        let bar = Rect::from_min_size(zone.min, vec2(zone.width(), BAR_H));
        let foot = Rect::from_min_max(pos2(zone.left(), zone.bottom() - FOOT_H), zone.max);
        let room = Rect::from_min_max(pos2(zone.left(), bar.bottom()), pos2(zone.right(), foot.top())).shrink(MARGIN);
        let step = (room.width() / W as f32).min(room.height() / H as f32).max(2.0);
        let size = vec2(W as f32, H as f32) * step;
        let board = Rect::from_min_size(pos2(room.center().x - size.x / 2.0, room.center().y - size.y / 2.0), size);

        let mut buttons = Vec::new();
        let tall = |line: Rect, x: f32, w: f32| Rect::from_min_size(pos2(x, line.center().y - BUTTON_H / 2.0), vec2(w, BUTTON_H));
        let name = tall(bar, bar.left() + EDGE - 4.0, about_width(&drawing.name, 12.0) + 34.0);
        let mut right = bar.right() - EDGE;
        let ends =
            if c.laying.is_some() { vec![(Does::Lay, "Done")] } else { vec![(Does::Lay, "Lay out"), (Does::Tie, "Tie knobs")] };
        for (does, label) in ends {
            let w = button_w(label);
            buttons.push((does, label.to_string(), tall(bar, right - w, w)));
            right -= w + GAP;
        }
        let name = name.intersect(Rect::from_min_max(bar.min, pos2(right - 20.0, bar.bottom())));
        buttons.push((Does::Names, drawing.name.clone(), name));
        let state = Rect::from_min_max(pos2(name.right() + 8.0, bar.top()), pos2(right, bar.bottom()));

        // The foot's: some after its words, some at its end.
        let (words, near, far) = self.controller_foot();
        let mut left = foot.left() + EDGE;
        if !words.is_empty() {
            left += about_width(&words, FONT) + 8.0;
        }
        let mut last = None;
        for (does, label) in near {
            let w = button_w(&label);
            // A group's stand together, and apart from the next.
            let group = std::mem::discriminant(&does);
            left += if last.is_some_and(|l| l != group) { GAP } else { 0.0 };
            last = Some(group);
            buttons.push((does, label, tall(foot, left, w)));
            left += w + 2.0;
        }
        let mut right = foot.right() - EDGE;
        for (does, label) in far.into_iter().rev() {
            let w = button_w(&label);
            buttons.push((does, label, tall(foot, right - w, w)));
            right -= w + GAP;
        }
        let says = Rect::from_min_max(pos2(foot.left() + EDGE, foot.top()), pos2(right, foot.bottom()));

        let mut layout = ControllerLayout { zone, board, step, controls: Vec::new(), foot, buttons, state, says };
        let s = layout.scale();
        layout.controls = (drawing.pieces.iter())
            .map(|p| {
                let rect = layout.placed(p.x, p.y, p.w, p.h);
                let parts = match p.kind {
                    Kind::Knob => control::knob(rect, s),
                    Kind::Fader | Kind::Strip => control::slide(rect, !self.springs(p), s),
                    Kind::Pad | Kind::Button => control::pad(rect, s),
                    Kind::Keys => Parts { control: rect, label: Rect::NOTHING },
                };
                ControlAt { rect, kind: p.kind, says: p.says(), control: parts.control, label: parts.label }
            })
            .collect();
        layout
    }

    /// Whether `piece` is a pitch bend, which springs back and is tied to nothing.
    pub(super) fn springs(&self, piece: &Piece) -> bool {
        piece.sends.is_some_and(|s| s.sends == Sends::Bend)
    }

    /// The foot's words, the buttons after them, and those at its end.
    pub(super) fn controller_foot(&self) -> (String, Labelled, Labelled) {
        let button = |does, label: &str| (does, label.to_string());
        let drawing = self.drawing();
        let Some(laying) = &self.controllers.laying else {
            if self.controllers.waits.as_ref().is_some_and(|w| self.is_struck(w.source)) {
                let says = "Press a setting in an effect’s window, or";
                return (says.into(), vec![button(Does::Act, "Run an action…")], vec![button(Does::Stop, "Stop")]);
            }
            if self.controllers.waits.is_some() {
                let says = "Press a setting in an effect’s window, or touch another control";
                return (says.into(), Vec::new(), vec![button(Does::Stop, "Stop")]);
            }
            let plays = |p: &Piece| p.sends.and_then(|s| self.tied(s)).is_some_and(|t| !self.ties_heard(&t).is_empty());
            let tied = drawing.pieces.iter().filter(|p| p.kind != Kind::Keys && plays(p)).count();
            let free = drawing.pieces.iter().filter(|p| p.kind == Kind::Knob && !plays(p)).count();
            let s = |n: usize| if n == 1 { "" } else { "s" };
            let play = if tied == 1 { "plays" } else { "play" };
            let says = format!("{tied} control{} {play} this project · {free} knob{} free", s(tied), s(free));
            return (says, Vec::new(), Vec::new());
        };
        let cancel = vec![button(Does::Cancel, "Cancel")];
        match laying.asking {
            Asking::Lowest => return ("Press the lowest key".into(), Vec::new(), cancel),
            Asking::Highest(_) => return ("Now the highest".into(), Vec::new(), cancel),
            Asking::Press => return ("Press the real knob".into(), Vec::new(), cancel),
            Asking::Nothing => {}
        }
        let remove = button(Does::Remove, "Remove");
        if let Some(piece) = laying.one().map(|n| &drawing.pieces[n]) {
            let mut near = Vec::new();
            // A note is struck; a CC may be sent by anything.
            let kinds: &[Kind] = match piece.sends.map(|s| s.sends) {
                _ if piece.kind == Kind::Keys => &[],
                Some(Sends::Note(_)) => &[Kind::Pad, Kind::Button],
                Some(Sends::Bend) => &[Kind::Fader, Kind::Strip],
                Some(Sends::Cc(_)) => &[Kind::Knob, Kind::Fader, Kind::Strip, Kind::Pad, Kind::Button],
                None if piece.kind.turns() => &[Kind::Knob, Kind::Fader, Kind::Strip],
                None => &[Kind::Pad, Kind::Button],
            };
            near.extend(kinds.iter().map(|k| button(Does::Make(*k), k.title())));
            if piece.kind == Kind::Knob {
                near.extend([button(Does::Ends(true), "Has ends"), button(Does::Ends(false), "Turns on and on")]);
                near.push(button(Does::Press, "Press…"));
            }
            return (piece.says(), near, vec![remove]);
        }
        if !laying.chosen.is_empty() {
            let says = format!("{} controls", laying.chosen.len());
            return (says, Vec::new(), vec![button(Does::InRow, "In one row"), remove]);
        }
        let keys = button(Does::Keys, "Keys…");
        if laying.last.is_some() {
            let says = if laying.row { "Touch the next one: it starts a row" } else { "Touch the next one" };
            return (says.into(), Vec::new(), vec![button(Does::Row, "New row ⏎"), keys]);
        }
        let add = Kind::BY_HAND.iter().map(|k| button(Does::Add(*k), k.title())).collect();
        ("Add by hand".into(), add, vec![keys])
    }

    /// Whether a button is lit: what it says holds.
    pub(super) fn controller_lit(&self, does: Does) -> bool {
        let c = &self.controllers;
        let one = c.laying.as_ref().and_then(|l| l.one()).map(|n| &self.drawing().pieces[n]);
        match does {
            Does::Tie => c.waits.as_ref().is_some_and(|w| w.on),
            Does::Lay => c.laying.is_some(),
            Does::Row => c.laying.as_ref().is_some_and(|l| l.row),
            Does::Make(kind) => one.is_some_and(|p| p.kind == kind),
            Does::Ends(ends) => one.is_some_and(|p| p.steps != ends),
            Does::Press => one.is_some_and(|p| p.press.is_some()),
            _ => false,
        }
    }

    /// The window's zone: takes the pointer, then draws.
    pub(crate) fn controller_panel(&mut self, ui: &mut egui::Ui, painter: &Painter, zone: Rect) {
        let pointer = self.pointer_in(self.part_of(Lower::Controller), zone);
        let layout = self.controller_layout_in(zone);
        if let Some(p) = pointer.press() {
            self.controllers.keys = true;
            self.press_controller(&layout, p, &pointer);
        } else if pointer.pressed || self.hand.went_down() {
            self.controllers.keys = false;
        }
        if let Some(p) = pointer.over.filter(|_| pointer.secondary) {
            self.right_on_drawn(&layout, p);
        }
        if let (true, Some(p)) = (pointer.down, pointer.hover) {
            self.drag_controller(ui, &layout, p, &pointer);
        }
        if pointer.released {
            self.release_controller(&layout);
        }
        // What the pointer rests on: its values light up in the effects' windows.
        let layout = self.controller_layout_in(zone);
        let over = pointer.over.filter(|_| !pointer.down);
        self.controllers.over = over.and_then(|p| self.control_under(&layout, p));
        self.light_values();
        if let Some(p) = over {
            self.controller_cursor(ui, &layout, p);
            self.controller_tips(&layout, p, &pointer);
        }
        self.draw_controller(painter, &layout, pointer.hover.filter(|_| !pointer.down));
        if self.controllers.hot.is_some() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// The topmost control at `p`: none lie on each other.
    fn control_under(&self, layout: &ControllerLayout, p: Pos2) -> Option<usize> {
        layout.controls.iter().position(|c| c.rect.contains(p))
    }

    fn light_values(&mut self) {
        let source = self.controllers.over.and_then(|n| self.drawing().pieces.get(n)?.sends);
        let source = source.filter(|_| self.controllers.laying.is_none() && matches!(self.controllers.held, Held::None));
        let ties = source.and_then(|s| self.tied(s)).map(|t| self.ties_heard(&t)).unwrap_or_default();
        if !matches!(self.controllers.held, Held::Name { dragged: true, .. }) {
            self.controllers.lit = ties.into_iter().map(|(fx, t)| (fx, t.key)).collect();
        }
    }

    fn controller_cursor(&self, ui: &egui::Ui, layout: &ControllerLayout, p: Pos2) {
        let on_button = layout.buttons.iter().any(|(.., r)| r.contains(p));
        let at = self.control_under(layout, p).map(|n| &layout.controls[n]);
        let icon = match at {
            _ if on_button => CursorIcon::PointingHand,
            _ if self.on_corner(layout, p) => CursorIcon::ResizeNwSe,
            Some(_) if self.controllers.laying.is_some() => CursorIcon::Move,
            Some(c) if c.label.contains(p) => CursorIcon::PointingHand,
            Some(c) if c.control.contains(p) && c.kind.turns() => CursorIcon::ResizeVertical,
            Some(c) if c.control.contains(p) => CursorIcon::PointingHand,
            _ => return,
        };
        ui.ctx().set_cursor_icon(icon);
    }

    fn controller_tips(&self, layout: &ControllerLayout, p: Pos2, pointer: &Pointer) {
        if let Some((does, _, rect)) = layout.buttons.iter().find(|(.., r)| r.contains(p)) {
            let says = match does {
                Does::Tie => "Knob after knob: each press on a setting ties it to the knob that waits",
                Does::Lay if self.controllers.laying.is_none() => "Touch the real one to add to it, or drag what is here",
                Does::Keys => "Press the lowest key, then the highest",
                Does::Ends(true) => "It sends where it stands, and its values wait for it to pass",
                Does::Ends(false) => "It sends steps: it never has to catch, and has no place of its own",
                Does::Press => "What pressing the real knob sends: then press it",
                _ => return,
            };
            return self.tip(pointer, *rect, says, "");
        }
        let Some((n, at)) = self.control_under(layout, p).map(|n| (n, &layout.controls[n])) else { return };
        let piece = &self.drawing().pieces[n];
        if self.controllers.laying.is_some() {
            return self.tip(pointer, at.rect, piece.says(), "");
        }
        let plays = piece.sends.and_then(|s| self.tied(s)).and_then(|t| self.control_plays(&t));
        let runs = piece.sends.and_then(|s| self.action_drawn(s));
        let (rect, says) = match &plays {
            _ if piece.kind == Kind::Keys => return,
            None if runs.is_some() && at.label.contains(p) => {
                let runs = runs.map(|b| self.runs_text(&b.action, &b.args)).unwrap_or_default();
                (at.label, format!("{} runs {runs}. Click for when, and to take it off", at.says))
            }
            Some(plays) if at.label.contains(p) => {
                let more = if plays.more > 0 { format!(", and {} more", plays.more) } else { String::new() };
                let says = format!(
                    "{} plays {}: {}, {}{more}. Click for how far, and to take it off",
                    at.says, plays.effect, plays.name, plays.value
                );
                (at.label, says)
            }
            None if at.label.contains(p) => (
                at.label,
                format!("{}: press here, then press a setting, and it plays that. Or drag this name onto the setting", at.says),
            ),
            _ if !at.control.contains(p) => return,
            _ if self.springs(piece) => (at.control, "Pitch bend: springs back".into()),
            _ if piece.press.is_some() => {
                (at.control, format!("{}: drag up or down. A click presses it, as the real one", at.says))
            }
            _ if piece.kind.turns() => (at.control, format!("{}: drag up or down", at.says)),
            _ => return,
        };
        self.tip(pointer, rect, says, "");
    }

    fn on_corner(&self, layout: &ControllerLayout, p: Pos2) -> bool {
        let one = self.controllers.laying.as_ref().and_then(|l| l.one());
        one.is_some_and(|n| control::corner(layout.controls[n].rect).expand(4.0).contains(p))
    }

    // ---------- a press ----------

    fn press_controller(&mut self, layout: &ControllerLayout, p: Pos2, pointer: &Pointer) {
        if let Some((does, _, rect)) = layout.buttons.iter().find(|(.., r)| r.contains(p)) {
            if *does == Does::Names {
                self.did(places::NAME, Gesture::Click);
                return self.open_context_on(rect.left_bottom(), crate::context::Target::Controllers);
            }
            self.did(places::BUTTON, Gesture::Click);
            return self.controller_button(*does);
        }
        if self.controllers.laying.is_some() {
            return self.press_laid_out(layout, p, pointer.mods.shift);
        }
        let Some(n) = self.control_under(layout, p) else { return self.press_on(places::REST) };
        let (at, piece) = (&layout.controls[n], self.drawing().pieces[n].clone());
        if at.label.contains(p) && piece.sends.is_some() {
            self.press_on(places::PLAYS);
            self.controllers.held = Held::Name { n, press: p, at: p, dragged: false };
            return;
        }
        if !at.control.contains(p) {
            return self.press_on(places::REST);
        }
        match piece.sends {
            _ if piece.kind.turns() => {
                self.press_on(places::TURNED);
                let from = self.stands_drawn(&piece);
                let finer = Finer::new(p, pointer.mods.shift);
                self.controllers.held = Held::Turn { n, from, finer, at: p, moved: false };
            }
            Some(source) => {
                let key = match piece.kind {
                    Kind::Keys => {
                        let keys = control::keys(at.rect, keys_from(&piece, self.controllers.octave), piece.keys, layout.scale());
                        control::key_at(&keys, p)
                    }
                    _ => None,
                };
                let source = match key {
                    Some(note) => Source { sends: Sends::Note(note), ..source },
                    None if piece.kind == Kind::Keys => return self.press_on(places::REST),
                    None => source,
                };
                self.did(places::STRUCK, Gesture::Click);
                self.strike(source);
            }
            None => self.press_on(places::REST),
        }
    }

    /// Where `piece` is drawn: at the value it plays, else where the real one stands.
    pub(super) fn stands_drawn(&self, piece: &Piece) -> f64 {
        let Some(source) = piece.sends else { return 0.5 };
        if let Some(plays) = self.tied(source).and_then(|t| self.control_plays(&t)) {
            return plays.at;
        }
        let rest = if source.sends == Sends::Cc(1) { 0.0 } else { 0.5 };
        self.controllers.stands.get(&(self.drawing().port.clone(), source)).copied().unwrap_or(rest)
    }

    /// A pad, a button or a key goes down on the screen: it plays its values, or the armed
    /// track as the real one would.
    fn strike(&mut self, source: Source) {
        let taken = self.is_taken(source);
        self.controllers.down.insert(source);
        self.controllers.held = Held::Strike { source, taken };
        self.struck(source, taken, true);
    }

    fn struck(&mut self, source: Source, taken: bool, down: bool) {
        match (source.sends, taken) {
            (Sends::Note(_), true) => self.screen_plays(source, if down { Heard::Struck } else { Heard::LetGo }),
            (Sends::Cc(_), true) => self.screen_plays(source, Heard::Turned(if down { 1.0 } else { 0.0 })),
            (Sends::Note(note), false) => {
                self.play_armed(if down { [0x90, note, 100] } else { [0x80, note, 0] });
            }
            (Sends::Cc(cc), false) => _ = self.play_armed([0xb0, cc, if down { 127 } else { 0 }]),
            (Sends::Bend, _) => {}
        }
    }

    fn press_laid_out(&mut self, layout: &ControllerLayout, p: Pos2, add: bool) {
        if self.on_corner(layout, p) {
            self.press_on(places::CORNER);
            let Some(n) = self.controllers.laying.as_ref().and_then(|l| l.one()) else { return };
            let piece = &self.drawing().pieces[n];
            self.controllers.held = Held::Size { n, press: p, size: (piece.w, piece.h), fits: true };
            return;
        }
        let under = self.control_under(layout, p);
        self.press_on(if under.is_some() { places::LOOSE } else { places::GRID });
        let Some(laying) = &mut self.controllers.laying else { return };
        laying.asking = Asking::Nothing;
        match under {
            Some(n) => {
                match (add, laying.chosen.contains(&n)) {
                    (true, true) => _ = laying.chosen.remove(&n),
                    (true, false) => _ = laying.chosen.insert(n),
                    (false, true) => {}
                    (false, false) => laying.chosen = BTreeSet::from([n]),
                }
                self.controllers.held = Held::Carry { press: p, by: (0, 0), clash: false, moved: false };
            }
            None => {
                if !add {
                    laying.chosen.clear();
                }
                self.controllers.held = Held::Around { press: p, at: p, before: laying.chosen.clone() };
            }
        }
    }

    fn controller_button(&mut self, does: Does) {
        match does {
            Does::Names => {}
            Does::Tie => self.tie_knobs(),
            Does::Lay => self.lay_out(self.controllers.laying.is_none()),
            Does::Stop => _ = self.stop_waiting(),
            Does::Act => self.ask_action(),
            Does::Cancel => self.lay(|_, l| l.asking = Asking::Nothing),
            Does::Row => self.lay(|_, l| l.row = !l.row),
            Does::Keys => self.lay(|_, l| (l.asking, l.chosen) = (Asking::Lowest, BTreeSet::new())),
            Does::Add(kind) => self.message = self.lay(|d, l| d.add(l, kind)),
            Does::Make(kind) => self.lay(|d, l| d.make(l, kind)),
            Does::Ends(ends) => {
                self.lay(|d, l| {
                    if let Some(n) = l.one() {
                        d.change(l, n, |p| p.steps = !ends);
                    }
                });
            }
            Does::Press => self.lay(|_, l| l.asking = Asking::Press),
            Does::InRow => {
                if !self.lay(|d, l| d.in_a_row(l)) {
                    self.message = "No room for them in one row there".into();
                }
            }
            Does::Remove => self.lay(|d, l| d.remove(l)),
        }
    }

    /// Begins to lay the drawing out, or ends it.
    fn lay_out(&mut self, on: bool) {
        self.leave_controller();
        self.controllers.laying = on.then(Laying::default);
        self.message = match on {
            true if !self.drawing().pieces.is_empty() => {
                "Drag to move, drag around several to choose them. Touch the real one to find a control, or to add it".into()
            }
            _ => String::new(),
        };
    }

    /// A right click on a control: what it plays, as a click on its name.
    fn right_on_drawn(&mut self, layout: &ControllerLayout, p: Pos2) {
        let Some(n) = self.control_under(layout, p) else { return };
        let Some(piece) = self.drawing().pieces.get(n).cloned() else { return };
        if self.controllers.laying.is_some() || !layout.controls[n].label.is_positive() || piece.sends.is_none() {
            return;
        }
        self.did(places::PLAYS, Gesture::Right);
        self.controllers.waits = None;
        self.name_clicked(layout, n);
    }

    /// The name of the control `n` was clicked: what it plays, or it waits for a value.
    fn name_clicked(&mut self, layout: &ControllerLayout, n: usize) {
        let label = layout.controls[n].label;
        let Some(source) = self.drawing().pieces[n].sends else { return };
        let Some(tied) = self.tied(source) else { return };
        let ties = self.ties_heard(&tied);
        if let ([], None, Some(bind)) = (&ties[..], &self.controllers.waits, self.action_drawn(source)) {
            self.midi_actions.menu = Some(bind.clone());
            return self.open_context_on(label.left_bottom(), crate::context::Target::Switch);
        }
        match (&ties[..], self.controllers.waits.as_ref().map(|w| w.source)) {
            (_, Some(waits)) if waits == source => _ = self.stop_waiting(),
            ([], _) | (_, Some(_)) => self.wait_for_value(source, false),
            ([(fx, tie)], None) => self.show_tie(*fx, &tie.key, label),
            _ => self.open_context_on(label.left_bottom(), crate::context::Target::Control(source)),
        }
    }

    // ---------- a drag ----------

    fn drag_controller(&mut self, ui: &egui::Ui, layout: &ControllerLayout, p: Pos2, pointer: &Pointer) {
        let mut held = std::mem::take(&mut self.controllers.held);
        match &mut held {
            Held::Turn { n, from, finer, at, moved } => {
                let gone = finer.moved(p, pointer.mods.shift, FINE);
                *moved |= (p - *at).length() >= DRAGS || gone.length() >= DRAGS;
                if let (true, Some(piece)) = (*moved, self.drawing().pieces.get(*n).cloned()) {
                    self.does_live(Gesture::Drag, crate::gestures::SHIFT);
                    let part = match piece.kind {
                        Kind::Knob => (gone.x - gone.y) / TRAVEL,
                        _ => -gone.y / control::slide_travel(layout.controls[*n].control),
                    };
                    self.turned_on_screen(&piece, (*from + part as f64).clamp(0.0, 1.0));
                }
            }
            Held::Name { press, at, dragged, .. } => {
                *at = p;
                if !*dragged && (p - *press).length() >= NAME_DRAGS {
                    *dragged = true;
                    self.controllers.waits = None;
                    self.stop_learning();
                }
                if *dragged {
                    self.does(Gesture::Drag);
                    self.controllers.lit =
                        self.in_main_window(ui.ctx(), p).and_then(|p| self.value_under(p)).into_iter().collect();
                }
            }
            Held::Carry { press, by, clash, moved } => {
                *moved |= (p - *press).length() >= DRAGS;
                if *moved {
                    self.does(Gesture::Drag);
                    let (dx, dy) = layout.steps(*press, p);
                    let chosen = self.controllers.laying.as_ref().map(|l| l.chosen.clone()).unwrap_or_default();
                    let (dx, dy, on) = self.drawing().carried(&chosen, dx, dy);
                    (*by, *clash) = ((dx, dy), on);
                }
            }
            Held::Size { n, press, size, fits } => {
                if p != *press {
                    self.does(Gesture::Drag);
                }
                let (dx, dy) = layout.steps(*press, p);
                if let Some(piece) = self.drawing().pieces.get(*n) {
                    let (w, h, free) = self.drawing().sized(*n, piece.w + dx, piece.h + dy);
                    (*size, *fits) = ((w, h), free);
                }
            }
            Held::Around { press, at, before } => {
                *at = p;
                if (p - *press).length() >= DRAGS {
                    self.does(Gesture::Drag);
                    let around = Rect::from_two_pos(*press, p);
                    let inside = layout.controls.iter().enumerate().filter(|(_, c)| c.rect.intersects(around));
                    let mut chosen = before.clone();
                    chosen.extend(inside.map(|(n, _)| n));
                    if let Some(laying) = &mut self.controllers.laying {
                        laying.chosen = chosen;
                    }
                }
            }
            Held::Strike { .. } | Held::None => {}
        }
        self.controllers.held = held;
    }

    /// `piece` goes to `at` on the screen: its values follow at once, and the real one has to
    /// catch them.
    fn turned_on_screen(&mut self, piece: &Piece, at: f64) {
        let Some(source) = piece.sends else {
            return self.message = piece.says();
        };
        let port = self.drawing().port.clone();
        if self.is_taken(source) {
            self.hold_ties(true);
            if !self.learning()
                && let Some(tied) = self.tied(source)
            {
                self.let_wait(&tied, self.control_stands(&tied));
            }
            self.screen_plays(source, Heard::Turned(at));
            self.controllers.hot = Some((source, self.window_time));
            if let Some(plays) = self.tied(source).and_then(|t| self.control_plays(&t)) {
                self.message = format!("{} {}", plays.name, plays.value);
            }
            return;
        }
        self.controllers.stands.insert((port, source), at);
        match source.sends {
            Sends::Bend => {
                let bend = (at * 16383.0).round() as u16;
                self.play_armed([0xe0, (bend & 127) as u8, (bend >> 7) as u8]);
            }
            Sends::Cc(1) => _ = self.play_armed([0xb0, 1, (at * 127.0).round() as u8]),
            _ => self.message = format!("{} plays nothing yet: press its name to tie it", source.text()),
        }
    }

    fn release_controller(&mut self, layout: &ControllerLayout) {
        match std::mem::take(&mut self.controllers.held) {
            Held::Turn { n, moved, .. } => {
                let Some(piece) = self.drawing().pieces.get(n).cloned() else { return };
                self.end_turn(&piece);
                if !moved && let Some(press) = piece.press {
                    self.does(Gesture::Click);
                    let taken = self.is_taken(press);
                    if taken {
                        self.struck(press, true, true);
                        self.struck(press, true, false);
                    } else {
                        self.message = "The knob’s press plays nothing yet".into();
                        self.wait_for_value(press, false);
                    }
                }
            }
            Held::Strike { source, taken } => {
                self.controllers.down.remove(&source);
                self.struck(source, taken, false);
            }
            Held::Name { n, at, dragged, .. } => {
                if n >= self.drawing().pieces.len() {
                    return;
                }
                if !dragged {
                    self.does(Gesture::Click);
                    return self.name_clicked(layout, n);
                }
                self.controllers.lit.clear();
                let source = self.drawing().pieces[n].sends.and_then(|s| self.tied(s));
                let at = self.controllers.main_at.take().or((!self.out.windows).then_some(at));
                if !source.zip(at).is_some_and(|(source, p)| self.drop_control(&source, p)) {
                    self.message = "Let go on a setting to tie it".into();
                }
            }
            Held::Carry { by, moved, .. } => {
                if !moved {
                    self.does(Gesture::Click);
                } else if by != (0, 0)
                    && let Some(said) = self.lay(|d, l| d.drop_at(l, by.0, by.1))
                {
                    self.message = said.into();
                }
            }
            Held::Size { n, size, fits, .. } => match fits {
                true => self.lay(|d, l| d.resize(l, n, size)),
                false => self.message = "There is something there already".into(),
            },
            Held::Around { .. } => {}
            Held::None => {}
        }
    }

    /// A control turned on the screen is let go: what it moved is one undo step, and a bend
    /// springs back.
    fn end_turn(&mut self, piece: &Piece) {
        self.hold_ties(false);
        self.rest_ties();
        if self.springs(piece)
            && let Some(source) = piece.sends
        {
            self.controllers.stands.insert((self.drawing().port.clone(), source), 0.5);
            self.play_armed([0xe0, 0, 64]);
            self.message.clear();
        }
    }

    /// What is held is let go where it is: the window closes, or shows another.
    pub(super) fn let_go_of_control(&mut self) {
        let held = std::mem::take(&mut self.controllers.held);
        match held {
            Held::Turn { n, .. } => {
                if let Some(piece) = self.drawing().pieces.get(n).cloned() {
                    self.end_turn(&piece);
                }
            }
            Held::Strike { source, taken } => self.struck(source, taken, false),
            _ => {}
        }
    }

    // ---------- the keys ----------

    /// Escape: a drag goes back, a control no longer waits, then what is asked or chosen in the
    /// drawing goes, then laying out ends. Whether it was the window's.
    pub(crate) fn controller_escape(&mut self) -> bool {
        match std::mem::take(&mut self.controllers.held) {
            Held::None => {}
            Held::Turn { .. } => {
                self.hold_ties(false);
                self.take_back_ties();
                return true;
            }
            held @ Held::Strike { .. } => {
                self.controllers.held = held;
                self.let_go_of_control();
                return true;
            }
            _ => {
                self.controllers.lit.clear();
                return true;
            }
        }
        if self.stop_waiting() {
            return true;
        }
        if !self.controllers.keys {
            return false;
        }
        let Some(laying) = &mut self.controllers.laying else { return false };
        match idle(laying) {
            true => self.lay_out(false),
            false => (laying.chosen, laying.asking) = (BTreeSet::new(), Asking::Nothing),
        }
        true
    }

    /// The keys of the window while it is laid out and was pressed last: the arrows move what
    /// is chosen, ⏎ starts a row, ⌫ takes away, ⌘A chooses all, ⌘Z and ⇧⌘Z go back and
    /// forward in what was laid out. What is left is for the rest.
    pub(crate) fn controller_keys(&mut self, events: &mut Vec<egui::Event>) {
        if self.controllers.laying.is_none() || !self.controllers.keys || self.palette.is_some() || self.context.is_some() {
            return;
        }
        let own = std::mem::take(events);
        for event in own {
            let egui::Event::Key { key, pressed, modifiers, .. } = &event else {
                events.push(event);
                continue;
            };
            let arrow = match key {
                egui::Key::ArrowLeft => Some((-1, 0)),
                egui::Key::ArrowRight => Some((1, 0)),
                egui::Key::ArrowUp => Some((0, -1)),
                egui::Key::ArrowDown => Some((0, 1)),
                _ => None,
            };
            let plain = modifiers.is_none();
            let command = modifiers.command && !modifiers.alt;
            match (key, arrow) {
                (_, Some(by)) if plain => {
                    if *pressed {
                        self.lay(|d, l| {
                            if let (dx, dy, false) = d.carried(&l.chosen, by.0, by.1)
                                && !l.chosen.is_empty()
                            {
                                d.drop_at(l, dx, dy);
                            }
                        });
                    }
                }
                (egui::Key::Enter, _) if plain => {
                    if *pressed {
                        self.lay(|d, l| l.row = !d.pieces.is_empty());
                    }
                }
                (egui::Key::Backspace | egui::Key::Delete, _) if plain => {
                    if *pressed {
                        self.lay(|d, l| d.remove(l));
                    }
                }
                (egui::Key::A, _) if command && !modifiers.shift => {
                    if *pressed {
                        self.lay(|d, l| l.chosen = (0..d.pieces.len()).collect());
                    }
                }
                (egui::Key::Z, _) if command => {
                    if *pressed && !self.lay(|d, l| d.step_back(l, modifiers.shift)) {
                        let way = if modifiers.shift { "forward" } else { "back" };
                        self.message = format!("No step {way} in what was laid out; Done, and ⌘Z is the project’s again");
                    }
                }
                _ => events.push(event),
            }
        }
    }

    // ---------- a name dragged into another window ----------

    /// Where `p` of the window that runs now is in the main one; none where the system does not
    /// say where windows are.
    fn in_main_window(&mut self, ctx: &egui::Context, p: Pos2) -> Option<Pos2> {
        let at = if self.out.windows {
            let here = ctx.input(|i| i.viewport().inner_rect);
            let main = ctx.input_for(egui::ViewportId::ROOT, |i| i.viewport().inner_rect);
            here.zip(main).map(|(here, main)| p + (here.min - main.min))
        } else {
            Some(p)
        };
        self.controllers.main_at = at;
        at
    }

    /// The line from a name to the pointer over the main window: from the name itself where
    /// the panel is drawn there, else from the pointer's way in.
    pub(crate) fn name_line_ui(&self, ctx: &egui::Context) {
        let Held::Name { n, press, at, dragged: true } = &self.controllers.held else { return };
        let Some(to) = self.controllers.main_at else { return };
        let from = match self.controller_layout().and_then(|l| l.controls.get(*n).map(|c| c.label.center_top())) {
            Some(label) => label + (to - *at),
            None => *press + (to - *at),
        };
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("a control's name dragged"));
        draw::name_line(&ctx.layer_painter(layer), &self.theme, from, to);
    }
}
