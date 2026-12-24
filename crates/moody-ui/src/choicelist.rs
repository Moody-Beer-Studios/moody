//! The list a choice opens (the design page's `fxpanels`): under a built-in's row, by the
//! name of an EQ's band or under a right click on its handle. It opens on the press; the
//! button let go on a line takes that line, else it stays open for a click. The line under
//! the pointer, or reached with the arrows, is heard and drawn as a preview; Enter or a click
//! keeps it, one undo step, and Escape or a press beside it gives back what was there.

use crate::app::App;
use crate::fxview::eqface;
use crate::gestures::overlays as places;
use crate::gestures::{Kind, mixer};
use crate::kit::pick::{self, Items, List};
use crate::mixer::MixPress;
use crate::panelwindow::Second;
use crate::pointer::Part;
use eframe::egui::{self, Key, Pos2, Rect};
use moody_dsp::fx::{ParamDesc, Unit, eq};
use moody_model::{AutoTarget, FxId};
use serde_json::json;

/// A press held this long and let go on a line takes it; let go sooner it was a click.
const SLIDE_SECS: f64 = 0.22;

/// The list open: of which value of which fx.
pub(crate) struct ChoiceList {
    fx: FxId,
    desc: ParamDesc,
    /// The EQ's band whose type it is.
    band: Option<usize>,
    /// It is the note of a time with a button for its own: Off is not in the list.
    pub timed: bool,
    /// What it hangs from. It stays there while a preview moves the handle.
    anchor: Rect,
    /// The button or row that opened it, which a second press closes it from. A right click
    /// has none.
    button: Option<Rect>,
    /// The window of the system it is drawn in; none for the main one.
    pub window: Option<Second>,
    screen: Rect,
    /// Where the pointer was last: the arrows' line stays lit until it moves.
    hover: Option<Pos2>,
    lit: Option<usize>,
    was: usize,
    /// Whether another line than `was` has been tried.
    tried: bool,
    pub since: f64,
    /// The press that opened it has been over a line.
    slid: bool,
}

/// An open list as a test finds it: its lines, by what they say.
#[derive(Clone, Debug)]
pub struct ChoiceListLayout {
    pub rect: Rect,
    pub lines: Vec<(String, Rect)>,
}

impl ChoiceList {
    fn names(&self) -> &'static [&'static str] {
        match self.desc.unit {
            Unit::Choice(names) => names,
            _ => &[],
        }
    }
}

impl App {
    /// Opens the list of `desc` of `fx` from `anchor`, of an EQ's `band` where it is that
    /// band's type, for a press on `button`; pressed again, closes it.
    pub(crate) fn open_choice_list(
        &mut self,
        fx: FxId,
        desc: ParamDesc,
        band: Option<usize>,
        (anchor, button): (Rect, Option<Rect>),
        now: f64,
    ) {
        let open = self.choice_list_of(fx, desc.name);
        self.close_choice_list();
        if open {
            return;
        }
        let was = self.choice_value(fx, &desc).round().max(0.0) as usize;
        self.choice_list = Some(ChoiceList {
            fx,
            desc,
            band,
            timed: false,
            anchor,
            button,
            window: None,
            screen: Rect::EVERYTHING,
            hover: None,
            lit: Some(was),
            was,
            tried: false,
            since: now,
            slid: false,
        });
    }

    /// Closes the list, what was there before it back.
    pub(crate) fn close_choice_list(&mut self) {
        self.untry_choice();
        self.choice_list = None;
    }

    /// Whether the list open is that of `param` of `fx`: its button is lit then.
    pub(crate) fn choice_list_of(&self, fx: FxId, param: &str) -> bool {
        self.choice_list.as_ref().is_some_and(|l| l.fx == fx && l.desc.name == param)
    }

    pub(crate) fn choice_value(&self, fx: FxId, desc: &ParamDesc) -> f64 {
        let set = || {
            let (_, slot) = self.find_fx(fx)?;
            crate::mixer::set_value(&slot, desc)
        };
        self.fx_auto_value(fx, desc.name).or_else(set).unwrap_or(desc.default)
    }

    fn choice_layout(&self) -> Option<(&ChoiceList, List)> {
        let list = self.choice_list.as_ref()?;
        Some((list, self.with_choices(list, |items| pick::list(items, list.anchor, list.screen))))
    }

    /// Hands `f` what the list holds.
    fn with_choices<T>(&self, list: &ChoiceList, f: impl FnOnce(&Items) -> T) -> T {
        let Some(band) = list.band else {
            let names: Vec<String> =
                list.names().iter().map(|n| if pick::asks(n) { format!("{n}…") } else { n.to_string() }).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            return f(&Items { names: &names, skip: list.timed as usize, ..Items::default() });
        };
        let works = self.find_fx(list.fx).and_then(|(_, slot)| crate::mixer::eq_bands(&slot)).is_none_or(|b| b[band].on);
        f(&eqface::items(&format!("Band {}", band + 1), works, self.monitor_slot(list.fx).is_none()))
    }

    /// Where the list is and what its lines say, while it is open.
    pub fn choice_list_layout(&self) -> Option<ChoiceListLayout> {
        let (list, at) = self.choice_layout()?;
        let said = |items: &Items| {
            let all: Vec<&str> = items.names.iter().chain(items.extra).copied().collect();
            at.lines.iter().map(|(n, r)| (all[*n].to_string(), *r)).collect()
        };
        Some(ChoiceListLayout { rect: at.rect, lines: self.with_choices(list, said) })
    }

    /// Lights line `lit` and lets it be heard; none, or a line that is no choice, lets what
    /// was there be heard again.
    fn try_choice(&mut self, lit: Option<usize>) {
        let Some(list) = self.choice_list.as_mut().filter(|l| l.lit != lit) else { return };
        list.lit = lit;
        let (fx, desc, was) = (list.fx, list.desc, list.was);
        let Some(n) = lit.filter(|n| *n < list.names().len() && *n != was) else { return self.untry_choice() };
        // One that is automated is written into its lane, when it is chosen.
        if self.fx_auto_value(fx, desc.name).is_some() {
            return;
        }
        if let Some(list) = self.choice_list.as_mut() {
            list.tried = true;
        }
        self.preview("fx.set_param", json!({ "fx": fx.to_string(), "param": desc.name, "value": n }));
    }

    fn untry_choice(&mut self) {
        let Some(list) = self.choice_list.as_mut().filter(|l| l.tried) else { return };
        list.tried = false;
        let (fx, desc, was) = (list.fx, list.desc, list.was);
        if self.session.previewing() {
            self.session.cancel_preview();
        } else {
            // The monitor's are this machine's: set at once, with no preview to take back.
            self.preview("fx.set_param", json!({ "fx": fx.to_string(), "param": desc.name, "value": was }));
        }
    }

    /// Keeps line `n`, one undo step, and closes the list.
    fn take_choice(&mut self, n: usize) {
        let Some(list) = &self.choice_list else { return };
        let (fx, desc, band, was, names) = (list.fx, list.desc, list.band, list.was, list.names().len());
        self.close_choice_list();
        if n < names {
            // The file it plays is asked for; until there is one, it plays what it did.
            let asks = matches!(desc.unit, Unit::Choice(names) if pick::asks(names[n]));
            if asks && !self.ask_fx_file(fx, desc.name) {
                return;
            }
            if n != was {
                self.set_fx_value(fx, desc.name, n as f64);
            }
            return;
        }
        let Some(band) = band else { return };
        if n == names {
            let on = eqface::param(band, eq::ON);
            let works = self.find_fx(fx).and_then(|(_, slot)| crate::mixer::eq_bands(&slot)).is_some_and(|b| b[band].on);
            return self.set_fx_value(fx, on, if works { 0.0 } else { 1.0 });
        }
        if n > names + 1 {
            let args = json!({ "fx": fx.to_string(), "key": eqface::param(band, eq::FREQ), "each": true });
            return self.learn_midi(&args);
        }
        let values = eqface::flat(band, was).iter().map(|(name, v)| format!("{name}={v}")).collect::<Vec<_>>().join(" ");
        self.act("fx.set_params", json!({ "fx": fx.to_string(), "values": values }));
    }

    /// Sets `param` of `fx`, one undo step, or in its lane where it is automated.
    pub(crate) fn set_fx_value(&mut self, fx: FxId, param: &str, value: f64) {
        let target = AutoTarget::Param { fx, param: param.into() };
        if !self.automate_once(self.fx_owner(fx), &target, value) {
            self.act("fx.set_param", json!({ "fx": fx.to_string(), "param": param, "value": value }));
        }
    }

    /// Sets several values of `fx`, one undo step but for those that are automated.
    pub(crate) fn set_fx_values(&mut self, fx: FxId, values: &[(&str, f64)]) {
        let mut own = Vec::new();
        for (param, value) in values {
            let target = AutoTarget::Param { fx, param: (*param).into() };
            if !self.automate_once(self.fx_owner(fx), &target, *value) {
                own.push(format!("{param}={value}"));
            }
        }
        if !own.is_empty() {
            self.act("fx.set_params", json!({ "fx": fx.to_string(), "values": own.join(" ") }));
        }
    }

    /// The press that opened the list is held, at `p`: the line it is over is heard.
    pub(crate) fn choice_list_slide(&mut self, p: Pos2) {
        let Some((_, at)) = self.choice_layout() else { return };
        let on = at.at(p);
        let Some(list) = self.choice_list.as_mut() else { return };
        list.slid |= on.is_some();
        list.hover = Some(p);
        if list.slid {
            self.try_choice(on);
        }
    }

    /// That press is let go: on a line it slid to, the line is taken; beside the list it
    /// slid over, nothing is. A click leaves the list open.
    pub(crate) fn choice_list_let_go(&mut self, p: Option<Pos2>, now: f64) {
        let Some((list, at)) = self.choice_layout() else { return };
        if !list.slid || now - list.since < SLIDE_SECS {
            return;
        }
        self.does(Kind::Drag);
        match p.and_then(|p| at.at(p)) {
            Some(n) => self.take_choice(n),
            None => self.close_choice_list(),
        }
    }

    /// The keys that are the list's while it is open, taken out of `events`: the arrows go
    /// along its lines, Enter keeps the one lit, Escape gives back what was there. The
    /// others do what they do, so that Space plays.
    pub(crate) fn choice_list_keys(&mut self, events: &mut Vec<egui::Event>) {
        if self.choice_list.is_none() {
            return;
        }
        let sideways = self.choice_layout().is_some_and(|(_, at)| at.sideways());
        let mut keys = Vec::new();
        events.retain(|event| match event {
            egui::Event::Key { key, pressed: true, modifiers, .. }
                if modifiers.is_none()
                    && (matches!(key, Key::ArrowUp | Key::ArrowDown | Key::Enter | Key::Escape)
                        || sideways && matches!(key, Key::ArrowLeft | Key::ArrowRight)) =>
            {
                keys.push(*key);
                false
            }
            _ => true,
        });
        for key in keys {
            let Some((list, at)) = self.choice_layout() else { return };
            let (lit, was) = (list.lit, list.was);
            match (key, lit) {
                (Key::Escape, _) | (Key::Enter, None) => {
                    if self.hand.holding() && matches!(self.mixer.press, MixPress::Choosing) {
                        self.does(Kind::Escape);
                    }
                    self.close_choice_list();
                }
                (Key::Enter, Some(n)) => self.take_choice(n),
                (_, lit) => self.try_choice(Some(at.step(lit.unwrap_or(was), key))),
            }
        }
    }

    /// Takes the pointer over the list, before the parts of `window` it lies over.
    pub(crate) fn choice_list_pointer(&mut self, ctx: &egui::Context, window: Option<Second>) {
        let Some(list) = self.choice_list.as_mut().filter(|l| l.window == window) else { return };
        list.screen = ctx.content_rect();
        let (fx, button, before) = (list.fx, list.button, list.hover);
        // It goes with its fx, and leaves the window to what opens over it.
        if self.palette.is_some() || self.context.is_some() || self.find_fx(fx).is_none() {
            return self.close_choice_list();
        }
        let Some((_, at)) = self.choice_layout() else { return };
        let pointer = self.pointer_in(Part::ChoiceList, at.rect);
        if matches!(self.mixer.press, MixPress::Choosing) {
            return;
        }
        if pointer.over.is_some() && pointer.secondary {
            return self.did(places::CHOICE_LIST_REST, Kind::Right);
        }
        if let Some(p) = pointer.press() {
            match at.at(p) {
                Some(n) => {
                    self.did(places::CHOICE_LINE, Kind::Click);
                    self.take_choice(n);
                }
                None => self.press_on(places::CHOICE_LIST_REST),
            }
            return;
        }
        // A press beside it closes it and goes on to what it lands on; one on its button
        // leaves that to do.
        if pointer.pressed && !pointer.hover.zip(button).is_some_and(|(p, button)| button.contains(p)) {
            return self.close_choice_list();
        }
        if pointer.over != before {
            if let Some(list) = self.choice_list.as_mut() {
                list.hover = pointer.over;
            }
            // Off the list the last line lit by the arrows stays, one lit by the pointer goes.
            if pointer.over.is_some() || before.is_some_and(|p| at.rect.contains(p)) {
                self.try_choice(pointer.over.and_then(|p| at.at(p)));
            }
        }
    }

    /// Draws the list over what is in `window`.
    pub(crate) fn choice_list_ui(&self, ctx: &egui::Context, window: Option<Second>) {
        let Some((list, at)) = self.choice_layout().filter(|(l, _)| l.window == window) else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("choice-list")));
        let curve: Option<&dyn Fn(usize, f64) -> f32> = if list.band.is_some() { Some(&eqface::curve_level) } else { None };
        self.with_choices(list, |items| pick::draw(&painter, &self.theme, &at, items, list.was, list.lit, curve));
    }

    /// A right click on the handle of an EQ's `band` at `p`: the list of its types.
    pub(crate) fn right_on_band(&mut self, fx: FxId, band: usize, p: Pos2, now: f64) {
        self.did(mixer::EQ_POINT, Kind::Right);
        self.close_choice_list();
        self.hold_band(fx, band);
        let desc = eq::PARAMS[band * eq::PER_BAND as usize + eq::TYPE as usize];
        self.open_choice_list(fx, desc, Some(band), (Rect::from_center_size(p, egui::vec2(1.0, 8.0)), None), now);
    }
}
