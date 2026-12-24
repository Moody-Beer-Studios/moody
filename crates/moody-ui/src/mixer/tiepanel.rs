//! How a control plays its value (design page `#midilearn`): the panel a click on a tag opens,
//! under it. How far a knob reaches, a bar with two ends; which way it turns; whether the
//! value waits for it (catch) or jumps to it; whether the knob has ends; whether a pad turns a switch over or holds it;
//! another control instead, or none. It lies over the windows and the mixer. Escape and a
//! press beside it close it.

use super::*;
use crate::gestures::Kind;
use crate::gestures::overlays as places;
use crate::kit::{State, button, menu, param, pick, span};
use crate::panelwindow::Second;
use egui::Vec2;
use moody_model::board::{Control, Steps, Tie};

/// The command that opens it: on a value's menu, which names the value.
pub(crate) const TIE_PANEL: &str = "fx.midi_panel";

const W: f32 = 250.0;
const PAD: f32 = 10.0;
const HEAD_H: f32 = 22.0;
const ROW_H: f32 = 22.0;
const BUTTON_H: f32 = 22.0;
/// The ends of the reach stay this far apart.
const LEAST: f64 = 0.02;

const TURNED: [&str; 2] = ["Up", "Down"];
const ELSEWHERE: [&str; 2] = ["Catch", "Jump"];
const TURNS: [&str; 2] = ["Has ends", "Endless"];
const PRESSED: [&str; 2] = ["Turns it over", "While held"];

pub(crate) struct TiePanel {
    fx: FxId,
    key: String,
    /// What it hangs from.
    anchor: Rect,
    /// The window of the system it is drawn in; none for the main one.
    pub window: Option<Second>,
    screen: Rect,
    hover: Option<Pos2>,
    /// The end of the reach held.
    held: Option<End>,
    /// The frame it was opened in.
    pub since: u64,
}

/// An open panel: its parts, those that the tie has.
#[derive(Clone, Debug)]
pub struct TiePanelLayout {
    pub rect: Rect,
    pub head: Rect,
    pub reach: Option<Rect>,
    /// Rows of two buttons: their title, what they say and which is on.
    pub rows: Vec<(&'static str, &'static [&'static str], usize, Rect)>,
    /// What a press on a pad does, where there is nothing to choose.
    pub says: Option<(&'static str, Rect)>,
    pub again: Rect,
    pub off: Rect,
}

impl App {
    /// `fx.midi_panel`, chosen from the menu that hung from `at`.
    pub(crate) fn tie_panel_command(&mut self, args: &Value, at: Pos2) {
        let fx = args["fx"].as_str().and_then(|f| f.parse::<FxId>().ok());
        let key = args["key"].as_str().unwrap_or_default();
        let Some(fx) = fx.filter(|fx| self.tie_of(*fx, key).is_some()) else {
            self.message = "nothing plays that value by MIDI".into();
            return;
        };
        self.open_tie_panel(fx, key, Rect::from_center_size(at, Vec2::ZERO));
    }

    pub(super) fn open_tie_panel(&mut self, fx: FxId, key: &str, anchor: Rect) {
        self.close_choice_list();
        let since = self.frames;
        let (key, screen) = (key.to_string(), Rect::EVERYTHING);
        self.tie_panel = Some(TiePanel { fx, key, anchor, window: None, screen, hover: None, held: None, since });
    }

    pub(crate) fn close_tie_panel(&mut self) {
        if let Some(panel) = self.tie_panel.take()
            && panel.held.is_some()
        {
            self.session.cancel_preview();
        }
    }

    /// A click on a tag: its panel under it, or closed when it is open.
    pub(super) fn toggle_tie_panel(&mut self, fx: FxId, key: &str, tag: Rect) {
        let open = self.tie_panel.as_ref().is_some_and(|p| p.fx == fx && p.key == key);
        self.close_tie_panel();
        if !open {
            self.open_tie_panel(fx, key, tag);
        }
    }

    fn tie_panel_shown(&self) -> Option<(&TiePanel, Tie, ParamDesc, TiePanelLayout)> {
        let panel = self.tie_panel.as_ref()?;
        let tie = self.tie_of(panel.fx, &panel.key)?;
        let (_, slot) = self.find_fx(panel.fx)?;
        let desc = self.tied_now(&slot, &tie.key).map(|(_, desc, _)| desc)?;
        let bar = ties::is_bar(&desc);
        let note = matches!(tie.control, Control::Note(_));
        let (w, mut y) = (W - 2.0 * PAD, PAD - 2.0);
        let mut part = |h: f32| {
            let at = Rect::from_min_size(pos2(PAD, y), vec2(w, h));
            y += h;
            at
        };
        let head = part(HEAD_H);
        let reach = (bar && !note && tie.with.is_none()).then(|| part(param::HEIGHT + 4.0));
        let (mut rows, mut says) = (Vec::new(), None);
        if note && desc.unit == Unit::Toggle {
            rows.push(("A press", &PRESSED[..], tie.held as usize, part(ROW_H)));
        } else if note {
            let what = if bar { "from one end to the other" } else { "the next one" };
            says = Some((what, part(ROW_H)));
        } else if bar {
            rows.push(("Turned right", &TURNED[..], (tie.low > tie.high) as usize, part(ROW_H)));
            // One without ends is never elsewhere.
            if tie.steps.is_none() {
                rows.push(("Knob elsewhere", &ELSEWHERE[..], !tie.catch as usize, part(ROW_H)));
            }
        }
        if !note {
            rows.push(("Knob", &TURNS[..], tie.steps.is_some() as usize, part(ROW_H)));
        }
        part(5.0);
        let foot = part(BUTTON_H);
        let half = (w - 6.0) * 0.5;
        let again = Rect::from_min_size(foot.min, vec2(half, BUTTON_H));
        let off = Rect::from_min_size(pos2(foot.right() - half, foot.top()), vec2(half, BUTTON_H));
        // Under what it hangs from, or over it where there is no room.
        let size = vec2(W, y + PAD);
        let below = panel.anchor.bottom() + 4.0;
        let top = if below + size.y <= panel.screen.bottom() { below } else { panel.anchor.top() - 4.0 - size.y };
        let left = panel.anchor.left().min(panel.screen.right() - W - 4.0).max(panel.screen.left() + 4.0);
        let by = vec2(left, top.max(panel.screen.top()));
        let rows = rows.into_iter().map(|(title, names, on, at)| (title, names, on, at.translate(by))).collect();
        let layout = TiePanelLayout {
            rect: Rect::from_min_size(by.to_pos2(), size),
            head: head.translate(by),
            reach: reach.map(|r| r.translate(by)),
            rows,
            says: says.map(|(what, r)| (what, r.translate(by))),
            again: again.translate(by),
            off: off.translate(by),
        };
        Some((panel, tie, desc, layout))
    }

    /// Where the panel is, while it is open.
    pub fn tie_panel_layout(&self) -> Option<TiePanelLayout> {
        self.tie_panel_shown().map(|(.., layout)| layout)
    }

    /// Escape closes it, the reach held as it was. The other keys do what they do.
    pub(crate) fn tie_panel_keys(&mut self, events: &mut Vec<egui::Event>) {
        if self.tie_panel.is_none() {
            return;
        }
        let mut close = false;
        events.retain(|event| {
            let escape = matches!(event, egui::Event::Key { key: egui::Key::Escape, pressed: true, .. });
            close |= escape;
            !escape
        });
        if close {
            if self.hand.holding() && self.tie_panel.as_ref().is_some_and(|p| p.held.is_some()) {
                self.does(Kind::Escape);
            }
            self.close_tie_panel();
        }
    }

    /// Takes the pointer over the panel, before the parts of `window` it lies over.
    pub(crate) fn tie_panel_pointer(&mut self, ctx: &egui::Context, window: Option<Second>) {
        let Some(panel) = self.tie_panel.as_mut().filter(|p| p.window == window) else { return };
        panel.screen = ctx.content_rect();
        let (fx, key, held) = (panel.fx, panel.key.clone(), panel.held);
        if self.palette.is_some() || self.context.is_some() {
            return self.close_tie_panel();
        }
        // It goes with its tie, and its tie with its fx.
        let Some((_, tie, _, at)) = self.tie_panel_shown() else { return self.close_tie_panel() };
        let pointer = self.pointer_in(Part::TiePanel, at.rect);
        if let Some(panel) = self.tie_panel.as_mut() {
            panel.hover = pointer.hover;
        }
        if let (Some(end), Some(reach)) = (held, at.reach) {
            if pointer.released {
                self.session.commit_preview();
                self.tie_panel.as_mut().expect("open").held = None;
            } else if let Some(p) = pointer.hover.filter(|_| pointer.down) {
                self.drag_reach(fx, &key, &tie, end, reach, p);
            }
            return;
        }
        if pointer.over.is_some() && pointer.secondary {
            return self.did(places::TIE_REST, Kind::Right);
        }
        if let Some(p) = pointer.press() {
            return self.press_tie_panel(fx, &key, &tie, &at, p, pointer.now);
        }
        // A press beside it closes it and goes on to what it lands on; one on its tag leaves
        // that to do.
        if pointer.pressed && !pointer.hover.is_some_and(|p| self.tie_panel.as_ref().is_some_and(|l| l.anchor.contains(p))) {
            self.close_tie_panel();
        }
    }

    fn press_tie_panel(&mut self, fx: FxId, key: &str, tie: &Tie, at: &TiePanelLayout, p: Pos2, now: f64) {
        let of = |more: Value| {
            let mut args = json!({ "fx": fx.to_string(), "key": key });
            args.as_object_mut().expect("an object").extend(more.as_object().cloned().unwrap_or_default());
            args
        };
        if let Some(reach) = at.reach.filter(|r| r.contains(p)) {
            self.press_on(places::TIE_REACH);
            if self.double(Clicked::Reach(fx), now) {
                self.does(Kind::Double);
                let (low, high) = if tie.low > tie.high { (100.0, 0.0) } else { (0.0, 100.0) };
                self.forget_knob(fx, key);
                return self.act("fx.set_midi_range", of(json!({ "low": low, "high": high })));
            }
            let x = |part: f64| reach.left() + reach.width() * part as f32;
            let (low, high) = (x(tie.low.min(tie.high)), x(tie.low.max(tie.high)));
            let near = if (p.x - low).abs() < (p.x - high).abs() || p.x < low { End::Low } else { End::High };
            self.tie_panel.as_mut().expect("open").held = Some(near);
            return;
        }
        for (title, names, on, row) in &at.rows {
            let buttons = pick::sides(*row, title, 0.0, names).unwrap_or_default();
            let Some(n) = buttons.iter().position(|r| r.contains(p)) else { continue };
            self.did(places::TIE_CHOICE, Kind::Click);
            if n == *on {
                return;
            }
            self.forget_knob(fx, key);
            return match *title {
                "Turned right" => self.act("fx.set_midi_range", of(json!({ "low": tie.high * 100.0, "high": tie.low * 100.0 }))),
                "Knob elsewhere" => self.act("fx.set_midi_play", of(json!({ "catch": n == 0, "held": tie.held }))),
                // Which steps it sends is found out as it is turned.
                "Knob" => {
                    let steps = if n == 1 { Steps::Around64.key() } else { "" };
                    self.act("fx.set_midi_steps", of(json!({ "steps": steps })))
                }
                _ => self.act("fx.set_midi_play", of(json!({ "catch": tie.catch, "held": n == 1 }))),
            };
        }
        if at.again.contains(p) {
            self.did(places::TIE_BUTTON, Kind::Click);
            self.close_tie_panel();
            let with = tie.with.clone().unwrap_or_default();
            return self.learn_midi(&of(json!({ "with": with })));
        }
        if at.off.contains(p) {
            self.did(places::TIE_BUTTON, Kind::Click);
            let title = self.tied_title(fx, key, tie.with.is_some());
            self.close_tie_panel();
            self.rest_ties();
            self.act("fx.untie_midi", of(Value::Null));
            self.message = format!("{} no longer plays {title}", tie.control.text());
            return;
        }
        self.press_on(places::TIE_REST);
    }

    /// The end held of the reach goes to the pointer; the ends stay in their order.
    fn drag_reach(&mut self, fx: FxId, key: &str, tie: &Tie, end: End, reach: Rect, p: Pos2) {
        let at = ((p.x - reach.left()) / reach.width()).clamp(0.0, 1.0) as f64;
        let (from, to) = (tie.low.min(tie.high), tie.low.max(tie.high));
        let (from, to) = match end {
            End::Low => (at.min(to - LEAST), to),
            _ => (from, at.max(from + LEAST)),
        };
        let (low, high) = if tie.low > tie.high { (to, from) } else { (from, to) };
        if (low, high) == (tie.low, tie.high) {
            return;
        }
        self.does(Kind::Drag);
        self.forget_knob(fx, key);
        let args = json!({ "fx": fx.to_string(), "key": key, "low": low * 100.0, "high": high * 100.0 });
        self.preview("fx.set_midi_range", args);
    }

    pub(crate) fn tie_panel_ui(&self, ctx: &egui::Context, window: Option<Second>) {
        let Some((panel, tie, desc, at)) = self.tie_panel_shown().filter(|(p, ..)| p.window == window) else { return };
        let t = &self.theme;
        let painter = &ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("tie-panel")));
        menu::frame(painter, t, at.rect);
        // The control in the accent, what it plays, and its channel at the end.
        let small = |size: f32| FontId::proportional(size);
        let y = at.head.center().y;
        let control = painter.text(pos2(at.head.left(), y), Align2::LEFT_CENTER, tie.control.text(), small(12.0), t.accent);
        let channel = format!("channel {}", tie.channel);
        let channel = painter.text(pos2(at.head.right(), y), Align2::RIGHT_CENTER, channel, small(10.5), t.dim);
        let plays = format!("plays {}", self.tied_title(panel.fx, &tie.key, tie.with.is_some()));
        let from = control.right() + 5.0;
        let plays = crate::scroll::fitted(painter, plays, small(12.0), t.text, channel.left() - 6.0 - from);
        painter.galley(pos2(from, y - plays.size().y * 0.5), plays, t.text);
        let hover = panel.hover.filter(|_| panel.held.is_none());
        if let Some(reach) = at.reach {
            let builtin = self
                .find_fx(panel.fx)
                .and_then(|(_, s)| board::key_builtin(&s, &tie.key).or(builtin_name(&s)))
                .unwrap_or_default();
            let (from, to) = (tie.low.min(tie.high), tie.low.max(tie.high));
            let says = |part: f64| desc.text(builtin, desc.value_at(part));
            let value = format!("{} – {}", says(from), says(to));
            let state = if panel.held.is_some() { State::Press } else { State::hovered(reach, hover) };
            let lit = (panel.held == Some(End::Low), panel.held == Some(End::High));
            let home = (0.0, Some(1.0));
            let look = span::Span { name: "Reach", value: Some(&value), from: from as f32, to: Some(to as f32), home, lit };
            span::row(painter, t, reach, &look, state);
        }
        for (title, names, on, row) in &at.rows {
            pick::row(painter, t, *row, (title, 0.0), names, *on, hover, false);
        }
        if let Some((what, row)) = at.says {
            param::name(painter, row, "A press", row.right(), t.dim);
            painter.text(pos2(row.right(), row.top() + param::LINE), Align2::RIGHT_CENTER, what, small(11.0), t.text);
        }
        for (rect, says) in [(at.again, "Another control…"), (at.off, "Take it off")] {
            button::text(painter, t, rect, says, State::hovered(rect, hover), false);
        }
    }
}
