//! An fx's two settings and its matched level (the design page's `compare`): *A | B* in the bar
//! of its window, *Match* in the row of its level, and the listening behind it. The engine
//! measures what goes in and what comes out; here is decided of which fx, and what the level is
//! to be then (`Session::level_matched`).

use super::*;
use crate::gestures::mixer as places;
use crate::gestures::{Kind, Place};
use crate::kit::{State, param, twosettings};
use crate::menu::MenuItem;
use moody_core::twosettings::{LEVEL_MOST, level, measures};
use moody_dsp::fx::{own_auto, own_level};
use moody_model::{Match, Setting};
use std::collections::HashMap;

/// `B`: between the settings of the fx whose window is in front.
pub(crate) const GO_BETWEEN: &str = "fx.go_between";
const OTHER: &str = "fx.other_setting";
const MATCH: &str = "fx.match_level";
const SET_LEVEL: &str = "fx.set_level";

/// The level after an fx that has none of its own, as a row's value. No built-in has a value of
/// this name.
pub(super) const LEVEL: ParamDesc = ParamDesc::new(u32::MAX, "#level", "Level", -LEVEL_MOST, LEVEL_MOST, 0.0, Unit::Db);
/// How wide its row is under a pedal board, at most.
const FOOT_MOST_W: f32 = 236.0;
/// An fx with a dry part does not follow its level dB for dB: it is listened to again, this
/// often at most, while it is further off than this.
const CHECKS: u8 = 3;
const NEAR_DB: f64 = 0.5;

/// What is listened to.
#[derive(Default)]
pub(crate) struct Listening {
    of: HashMap<FxId, Heard>,
}

#[derive(Clone)]
struct Heard {
    /// The settings it had when that began.
    setting: Setting,
    checks: u8,
    /// The level it had when it was heard before, and how much louder it came out then, dB.
    last: Option<(f64, f64)>,
}

/// *A | B* of an fx: where its settings are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub two: bool,
    pub on_b: bool,
}

/// The level of an fx that has not its own on a row of its values.
#[derive(Clone, Copy, Debug)]
pub struct Foot {
    pub row: Rect,
    pub switch: Rect,
}

impl App {
    /// The settings of `fx`: none where there are not two, on the monitor and of what only
    /// measures.
    pub(crate) fn settings_of(&self, fx: FxId) -> Option<Settings> {
        let slot = self.session.slot(fx).filter(|s| !measures(s))?;
        Some(Settings { two: slot.other.is_some(), on_b: slot.on_b })
    }

    /// Whether the switch of the level of `fx` says *Auto*, which works it out from the
    /// settings, and not *Match*; none where its level is not to be matched.
    pub(super) fn auto_level(&self, fx: FxId) -> Option<bool> {
        if !self.session.can_match(fx) {
            return None;
        }
        Some(match &self.session.slot(fx)?.kind {
            FxKind::Builtin { name, version, params } => own_auto(name).is_some_and(|auto| {
                let set = params.get(auto).copied();
                let made = || moody_dsp::fx::builtin_at(name, *version)?.param(auto).map(|d| d.default);
                self.fx_auto_value(fx, auto).or(set).or_else(made).is_some_and(|v| v >= 0.5)
            }),
            FxKind::Plugin { .. } => false,
        })
    }

    /// Whether the level of `slot` has a row under those of its values: it has none of its own,
    /// or that is one of the many of a pedal board.
    pub(super) fn has_foot(&self, slot: &FxSlot) -> bool {
        self.session.can_match(slot.id)
            && match &slot.kind {
                FxKind::Builtin { name, .. } => own_level(name).is_none() || moody_core::board::is_board(slot),
                // Its panel says why there is nothing to set meanwhile.
                FxKind::Plugin { .. } => self.plugins.is_running(slot.id),
            }
    }

    /// The level's row at `top` of a panel in `rect`.
    pub(super) fn foot_at(&self, rect: Rect, top: f32) -> Foot {
        let left = rect.left() + 8.0;
        let right = (rect.right() - 8.0).min(left + FOOT_MOST_W);
        let row = Rect::from_min_size(pos2(left, top + twosettings::FOOT_H - param::HEIGHT), vec2(right - left, param::HEIGHT));
        Foot { row, switch: param::switch_rect(row, LEVEL.title, "Match") }
    }

    /// The level of `fx`, dB.
    pub(crate) fn fx_level(&self, fx: FxId) -> f64 {
        self.session.slot(fx).map_or(0.0, level)
    }

    pub(crate) fn is_matched(&self, fx: FxId) -> bool {
        self.session.slot(fx).is_some_and(|s| !s.matched.is_off())
    }

    /// What is said in the place of the level of `fx` while it is not known yet.
    pub(crate) fn match_says(&self, fx: FxId) -> Option<&'static str> {
        let slot = self.session.slot(fx).filter(|s| s.matched == Match::Due)?;
        let track = self.find_fx(fx)?.0.and_then(|id| self.session.project().track(id));
        let bypassed = track.map_or(slot.bypass, |t| t.props.fx_out(slot));
        Some(match (bypassed, self.playing) {
            (true, _) => "bypassed",
            (_, true) => "listening…",
            (_, false) => "play to match",
        })
    }

    /// A press on the switch of a level: *Auto* gives way to *Match*, and that to neither.
    pub(super) fn press_match(&mut self, fx: FxId) {
        self.act(MATCH, json!({ "fx": fx.to_string() }));
    }

    pub(super) fn set_fx_level(&mut self, fx: FxId, db: f64) {
        self.act(SET_LEVEL, json!({ "fx": fx.to_string(), "db": db }));
    }

    pub(crate) fn drag_fx_level(&mut self, fx: FxId, db: f64) {
        self.preview(SET_LEVEL, json!({ "fx": fx.to_string(), "db": db }));
    }

    pub(super) fn draw_foot(&self, painter: &Painter, params: &ParamsLayout) {
        let Some(foot) = params.foot else { return };
        let t = &self.theme;
        let line = foot.row.top() - 4.0;
        painter.hline(params.rect.x_range().shrink(1.0), line, Stroke::new(1.0, t.line));
        let hover = self.pointer_in_panel(params);
        let held = matches!(&self.mixer.press, MixPress::Param { fx, desc, .. } if *fx == params.fx && desc.name == LEVEL.name);
        let typed = self.mixer.edit.as_ref().filter(|e| e.param.is_some_and(|(fx, d)| fx == params.fx && d.name == LEVEL.name));
        let (db, says) = (self.fx_level(params.fx), self.match_says(params.fx));
        let text = LEVEL.text("", db);
        let look = param::Param {
            name: LEVEL.title,
            value: (typed.is_none() && says.is_none()).then_some(text.as_str()),
            at: LEVEL.position(db) as f32,
            home: 0.5,
            steps: None,
        };
        param::row(painter, t, foot.row, &look, if held { State::Press } else { State::hovered(foot.row, hover) });
        twosettings::switch(painter, t, foot.switch, "Match", State::hovered(foot.switch, hover), self.is_matched(params.fx));
        match typed {
            Some(edit) => detail::typed_over(painter, t, foot.row, edit),
            None => says.iter().for_each(|says| twosettings::says(painter, t, foot.row, says)),
        }
    }

    /// The place of a press at `p` on the level's row.
    pub(super) fn foot_place(&self, params: &ParamsLayout, p: Pos2) -> Option<Place> {
        let foot = params.foot.filter(|f| f.row.contains(p))?;
        Some(match () {
            _ if foot.switch.contains(p) => places::ROW_SWITCH,
            _ if value_rect(foot.row).contains(p) => places::PARAM_VALUE,
            _ => places::PARAM_ROW,
        })
    }

    pub(super) fn press_foot(&mut self, params: &ParamsLayout, foot: Foot, p: Pos2, now: f64) {
        let fx = params.fx;
        if foot.switch.contains(p) {
            self.does(Kind::Click);
            return self.press_match(fx);
        }
        if self.double(Clicked::Param(fx, LEVEL.name), now) {
            self.does(Kind::Double);
            self.finish_level_edit(false);
            return self.set_fx_level(fx, LEVEL.default);
        }
        let on_value = value_rect(foot.row).contains(p);
        let (orig, span) = (self.fx_level(fx), foot.row.width());
        self.mixer.press = MixPress::Param { fx, desc: LEVEL, at: p.x, orig, span, on_value };
    }

    /// A press on A or B of `fx`: that one is heard, B for the first time as a copy of A.
    pub(crate) fn press_setting(&mut self, fx: FxId, b: bool) {
        if self.settings_of(fx).is_some_and(|s| s.on_b != b) {
            self.act(OTHER, json!({ "fx": fx.to_string() }));
        }
    }

    /// `B`: the fx whose window is in front goes to its other setting.
    pub(crate) fn go_between(&mut self) {
        let editors = self.plugins.open_editors().into_iter().map(|(fx, _)| fx);
        let open = self.fx_windows().into_iter().rev().chain(editors);
        let fx = open.into_iter().find(|fx| self.settings_of(*fx).is_some_and(|s| s.two));
        match fx {
            Some(fx) => self.act(OTHER, json!({ "fx": fx.to_string() })),
            None => self.message = "no effect’s window is open that has a setting B: press B in its bar to make one".into(),
        }
    }

    pub(super) fn settings_tips(&self, pointer: &crate::pointer::Pointer, layout: &window::FxWindowLayout) {
        let (Some(rect), Some(settings)) = (layout.settings, self.settings_of(layout.fx)) else { return };
        for ((name, b), cell) in [("A", false), ("B", true)].into_iter().zip(twosettings::cells(rect)) {
            let says = match () {
                _ if settings.on_b == b => format!("Setting {name}: the one in the song"),
                _ if settings.two => format!("Go to setting {name}"),
                _ => "A second setting, to begin with a copy of this one".into(),
            };
            self.tip(pointer, cell, says, GO_BETWEEN);
        }
    }

    /// The menu of *A | B*.
    pub(crate) fn two_settings_lines(&self, fx: FxId) -> Vec<(MenuItem, Value)> {
        let Some(settings) = self.settings_of(fx) else { return Vec::new() };
        let line = |id: &'static str, title: String| {
            (MenuItem::Action { id, title, shortcut: None, enabled: true }, json!({ "fx": fx.to_string() }))
        };
        let (own, other) = if settings.on_b { ("B", "A") } else { ("A", "B") };
        match settings.two {
            false => vec![line(OTHER, "New setting B, a copy of this one".into())],
            true => vec![
                line("fx.copy_setting", format!("Copy {own} to {other}")),
                line("fx.forget_setting", format!("Forget {other}")),
            ],
        }
    }

    /// Before `fx` goes to its other setting: a plug-in whose settings the song has not yet, as it
    /// was never changed, has them written down, so that there is something to go back to.
    pub(crate) fn keep_whole(&mut self, fx: &str) {
        let Some(slot) = fx.trim().parse().ok().and_then(|fx| self.session.slot(fx)) else { return };
        let bare: Vec<FxId> = slot.plugins().iter().filter(|(_, state)| state.is_none()).map(|(id, _)| *id).collect();
        self.plugins.write_down(&bare);
    }

    /// Each frame: listens to the fx whose level is to be matched, and sets it once enough was
    /// heard. A level stands until a setting changes, so a song's dynamics stay.
    pub(crate) fn tick_matching(&mut self) {
        let project = self.session.project();
        let slots = project.all_tracks().into_iter().flat_map(|t| &t.props.fx).chain(&project.props.master.fx);
        let mut wanted = HashMap::new();
        let mut anew = Vec::new();
        for slot in slots.filter(|s| !s.matched.is_off() && !s.bypass) {
            let setting = Setting { matched: Match::Off, ..slot.setting() };
            match self.mixer.listening.of.get(&slot.id) {
                Some(heard) if heard.setting == setting => {
                    wanted.insert(slot.id, heard.clone());
                }
                _ if slot.matched == Match::Due => {
                    anew.push(slot.id);
                    wanted.insert(slot.id, Heard { setting, checks: CHECKS, last: None });
                }
                _ => {}
            }
        }
        if wanted.is_empty() && self.mixer.listening.of.is_empty() {
            return;
        }
        self.mixer.listening.of = wanted;
        let mut ids: Vec<FxId> = self.mixer.listening.of.keys().copied().collect();
        ids.sort_unstable();
        self.engine.listen_to(&ids);
        for fx in anew {
            self.engine.listen_anew(fx);
        }
        if self.session.previewing() {
            return;
        }
        for fx in ids {
            let Some(louder) = self.engine.louder(fx) else { continue };
            let Some(slot) = self.session.slot(fx) else { continue };
            let (first, whole, now) = (slot.matched == Match::Due, all_of_it(slot), level(slot));
            let Some(heard) = self.mixer.listening.of.get(&fx).cloned() else { continue };
            let off = louder.abs() > NEAR_DB;
            if first || off {
                self.session.level_matched(fx, wanted_level(heard.last, (now, louder)));
            }
            let again = !whole && heard.checks > 0 && (first || off);
            match self.session.slot(fx).filter(|_| again) {
                Some(slot) => {
                    let setting = Setting { matched: Match::Off, ..slot.setting() };
                    let next = Heard { setting, checks: heard.checks - 1, last: Some((now, louder)) };
                    self.mixer.listening.of.insert(fx, next);
                    self.engine.listen_anew(fx);
                }
                None => {
                    self.mixer.listening.of.remove(&fx);
                }
            }
        }
    }
}

/// The level at which an fx that came out `now.1` dB louder at the level `now.0` is as loud as
/// what goes in. Heard at another level before, that tells how much of it does not go through the
/// level, as its dry part: that stays as it is, and the rest makes up for it.
fn wanted_level(before: Option<(f64, f64)>, now: (f64, f64)) -> f64 {
    let gain = |db: f64| 10f64.powf(db / 20.0);
    let straight = now.0 - now.1;
    let Some(before) = before.filter(|b| (b.0 - now.0).abs() > 0.05) else { return straight };
    let through = (gain(now.1) - gain(before.1)) / (gain(now.0) - gain(before.0));
    let beside = gain(now.1) - through * gain(now.0);
    let level = 20.0 * ((1.0 - beside) / through).log10();
    if through > 0.0 && level.is_finite() { level } else { straight }
}

/// Whether all that comes out of `slot` goes through its level: none of it is dry beside it.
fn all_of_it(slot: &FxSlot) -> bool {
    let FxKind::Builtin { name, params, .. } = &slot.kind else { return true };
    let is = |name: &str, whole: f64| params.get(name).is_none_or(|v| *v == whole);
    own_level(name).is_none() || is("mix", 100.0) && is("clean", 0.0) && is("dry", 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dry_part_beside_the_level_is_reckoned_with_from_the_second_time_on() {
        // Four tenths dry, and a tenth of the sound through the level.
        let louder = |level: f64| 20.0 * (0.4 + 0.1 * 10f64.powf(level / 20.0)).log10();
        let first = wanted_level(None, (0.0, louder(0.0)));
        assert!((first + louder(0.0)).abs() < 1e-9);
        let second = wanted_level(Some((0.0, louder(0.0))), (first, louder(first)));
        assert!(louder(second).abs() < 1e-6, "{second}");
        // What makes no sense falls back on the plain step.
        assert_eq!(wanted_level(Some((0.0, -3.0)), (3.0, -4.0)), 7.0);
    }
}
