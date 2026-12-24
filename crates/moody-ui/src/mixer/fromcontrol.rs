//! The ties seen from the controller's side (design page `#controller`): what a control of
//! the panel that draws it plays (`controller/`), and a control that waits for a value to be
//! pressed, or is dropped on one.

use super::ties::{Goal, Source, is_bar};
use super::*;
use crate::fxview::pair;
use moody_model::board::Tie;

/// What a control plays, as the panel says and shows it.
#[derive(Clone, Debug)]
pub(crate) struct Plays {
    /// The value's name and its effect's; how many more it plays.
    pub name: String,
    pub effect: String,
    pub more: usize,
    /// The value in words.
    pub value: String,
    /// Where it is along the control's way, 0 to 1.
    pub at: f64,
    /// It is set along a bar, and waits for the control to pass.
    pub bar: bool,
    /// It is a switch that is on.
    pub on: bool,
    /// Its track's colour; none on the master.
    pub colour: Option<egui::Color32>,
}

impl App {
    /// What the first tie of `source` plays, and how many more there are.
    pub(crate) fn control_plays(&self, source: &Source) -> Option<Plays> {
        let ties = self.ties_heard(source);
        let (fx, tie) = ties.first()?;
        let (chain, slot) = self.find_fx(*fx)?;
        let (at, bar, on, value) = self.tie_place(&slot, tie)?;
        let reach = tie.high - tie.low;
        let part = if reach.abs() < 1e-6 { 0.0 } else { (at - tie.low) / reach };
        let title = match tie.with {
            Some(_) => "Cuts, both ends".into(),
            None => self.tied_title(*fx, &tie.key, false),
        };
        Some(Plays {
            name: title,
            effect: slot_title(&slot),
            more: ties.len() - 1,
            value,
            at: part.clamp(0.0, 1.0),
            bar,
            on,
            colour: self.fx_place_colour(chain),
        })
    }

    /// Where the value of `tie` is along its own way; whether that is a bar, whether it is a
    /// switch that is on, and the value in words.
    fn tie_place(&self, slot: &FxSlot, tie: &Tie) -> Option<(f64, bool, bool, String)> {
        if let Some((low, high)) = tie.with.as_deref().and(super::ties::cuts_of(slot, &tie.key)) {
            let ends = (self.choice_value(slot.id, &low), self.choice_value(slot.id, &high));
            return Some((pair::both_at(&low, &high, ends), true, false, pair::cuts_text(ends)));
        }
        let (key, desc, value) = self.tied_now(slot, &tie.key)?;
        let builtin = board::key_builtin(slot, &key).or(builtin_name(slot)).unwrap_or_default();
        Some((desc.position(value), is_bar(&desc), desc.unit == Unit::Toggle && value >= 0.5, desc.text(builtin, value)))
    }

    /// Whether a press on a value of `fx` picks it, instead of moving it: while the fx learns,
    /// or a control of the panel waits for a value. Not of the monitor's, which MIDI does not play.
    pub(super) fn picks_values(&self, fx: FxId) -> bool {
        self.fx_learns(fx) || self.controller_waits().is_some() && self.monitor_slot(fx).is_none()
    }

    /// A press on `goal` while values are picked: the control that waits plays it, or it waits
    /// for a control itself.
    pub(super) fn goal_pressed(&mut self, fx: FxId, goal: Goal) {
        match self.controller_waits() {
            Some(source) => {
                let said = self.control_takes(&source, fx, &goal);
                self.controller_tied(&source, said);
            }
            None => self.pick_goal(fx, goal),
        }
    }

    /// `source` plays `goal` of `fx`: what to say of it.
    fn control_takes(&mut self, source: &Source, fx: FxId, goal: &Goal) -> String {
        let was = self.tie_of(fx, &goal.key).map(|t| t.control.text()).filter(|was| *was != source.0.text());
        self.tie_goal(fx, goal, source, self.control_stands(source), self.sends_steps(source));
        let instead = was.map_or(String::new(), |was| format!(", in place of {was}"));
        let effect = fx_title(self, fx).unwrap_or_default();
        format!("{} plays the {effect}’s {}{instead}", source.0.text(), self.tied_title(fx, &goal.key, goal.with.is_some()))
    }

    /// The panels of the effects that are open in the main window, the topmost first.
    fn open_panels(&self) -> Vec<ParamsLayout> {
        let windows = self.fx_windows().into_iter().rev().filter(|fx| !self.mixer.windows.is_out(*fx));
        let mut panels: Vec<ParamsLayout> = windows.filter_map(|fx| self.fx_window(fx)).map(|w| w.params).collect();
        panels.extend(self.mixer_layout().and_then(|l| l.params).filter(|_| self.lower_zone().is_some()));
        panels
    }

    /// The value at `p` of the main window, in an effect's window or the mixer's column.
    fn value_at(&self, p: Pos2) -> Option<(FxId, Goal)> {
        let panel = self.open_panels().into_iter().find(|params| params.rect.contains(p))?;
        self.monitor_slot(panel.fx).is_none().then(|| self.goal_at(&panel, p)).flatten().map(|goal| (panel.fx, goal))
    }

    /// The value a name dragged to `p` would be let go on.
    pub(crate) fn value_under(&self, p: Pos2) -> Option<(FxId, String)> {
        self.value_at(p).map(|(fx, goal)| (fx, goal.key))
    }

    /// The name of `source` was let go at `p` of the main window: it plays what is there.
    /// Whether anything is.
    pub(crate) fn drop_control(&mut self, source: &Source, p: Pos2) -> bool {
        let Some((fx, goal)) = self.value_at(p) else { return false };
        let said = self.control_takes(source, fx, &goal);
        self.controller_tied(source, said);
        true
    }

    /// The control that plays the value under the pointer in an effect's panel.
    pub(crate) fn control_of_pointed(&self) -> Option<Tie> {
        let panels = self.open_panels();
        let (fx, p) = panels.iter().find_map(|params| self.pointer_in_panel(params).map(|p| (params.fx, p)))?;
        let params = panels.iter().find(|params| params.fx == fx)?;
        if self.ties_of(fx).is_empty() {
            return None;
        }
        self.tie_of(fx, &self.goal_at(params, p)?.key)
    }

    /// Opens the panel of the tie of `key`, its effect's window first, under `anchor`.
    pub(crate) fn show_tie(&mut self, fx: FxId, key: &str, anchor: Rect) {
        if !self.mixer.windows.is_open(fx) && self.mixer.open_fx != Some(fx) {
            self.open_fx_window(fx);
        }
        self.open_tie_panel(fx, key, anchor);
    }
}
