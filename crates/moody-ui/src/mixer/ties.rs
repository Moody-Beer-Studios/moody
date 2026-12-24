//! A built-in's values played by MIDI (design page `#midilearn`): what learning ties, and what
//! a tied control does with its value.
//!
//! **Learning** is a state of one fx, begun by the MIDI button in its window's bar or by a
//! right click on a value. A press on a value picks it; the next controller moved or note
//! struck is tied to it (`fx.tie_midi`) and the next value without a tie waits. The control
//! just tied plays its value on: only another ties the next.
//!
//! **Playing** goes on whether or not a window is open. A controller moves the value over its
//! reach once it has passed where the value is (it catches), or at once where the tie says so;
//! a note turns a switch over or holds it, takes the next choice, and goes from one end of a
//! bar's reach to the other. The moves are a preview, one undo step once MIDI has rested a
//! moment, or written as automation the way a drag's are.

use super::detail::drum_row_title;
use super::*;
use crate::fxview::pair;
use crate::fxview::panel;
use crate::kit::tag::{self, Tag};
use crate::menu::MenuItem;
use moody_engine::{ControlIn, TiedNote};
use moody_model::board::{Board, Control, Tie};

/// The command that waits for the controller or note to tie a value to.
pub(crate) const LEARN: &str = "fx.learn_midi";
/// How long MIDI rests before what it moved is one undo step, seconds.
const REST: f64 = 0.4;
/// A control this near to its value has caught it, of the value's way.
const NEAR: f64 = 0.01;
/// A value this far from where its control left it was moved by something else.
const MOVED: f64 = 0.004;

/// What a control is learnt for: a value, or with `with` the two ends of a bar together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Goal {
    pub key: String,
    pub with: Option<String>,
}

impl Goal {
    fn of(key: &str) -> Self {
        Self { key: key.into(), with: None }
    }

    fn both(low: &str, high: &str) -> Self {
        Self { key: low.into(), with: Some(high.into()) }
    }

    fn is_tied(&self, ties: &[Tie]) -> bool {
        ties.iter().any(|t| t.plays(&self.key))
    }
}

/// A control as a tie names it: what, its channel from 1, its port.
pub(crate) type Source = (Control, u8, String);

/// The fx that learns.
pub(crate) struct Learning {
    fx: FxId,
    /// The value that waits for a control.
    at: Option<Goal>,
    /// What was asked for, from a right click; learning ends after the last of them.
    queue: Vec<Goal>,
    /// Every value of the panel in turn, until it is ended.
    all: bool,
    /// The control tied last: it plays on, and ties nothing more.
    last: Option<Source>,
}

/// Where the control of a value stands, along the value's way.
#[derive(Clone, Copy, Debug, Default)]
struct Knob {
    at: Option<f64>,
    /// Where it left the value.
    put: Option<f64>,
    caught: bool,
    /// The steps of one without ends that have not come to the next choice yet.
    steps: f64,
}

/// What MIDI, or the controller drawn on the screen, moved and has not let rest.
struct Moved {
    values: BTreeMap<(FxId, String), f64>,
    /// Those written into their lanes.
    written: Vec<(FxId, AutoTarget)>,
    last: f64,
}

#[derive(Default)]
pub(crate) struct Ties {
    learning: Option<Learning>,
    /// Whether the engine keeps what comes in.
    listening: bool,
    /// The notes the engine keeps from the armed tracks.
    notes: Vec<TiedNote>,
    moved: Option<Moved>,
    knobs: HashMap<(FxId, String), Knob>,
    /// A control is held on the screen: what it moves does not rest until it is let go.
    held: bool,
}

/// What a control did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Heard {
    /// To this part of its way, 0 to 1.
    Turned(f64),
    /// By this part of it: a knob without ends sends steps.
    By(f64),
    Struck,
    LetGo,
}

/// What a value of a controller says: of a knob without `ends` how many steps, up below 49, and
/// down either from 127 or from 64 (the two ways controllers count them).
fn turned(value: u8, ends: bool) -> Heard {
    let v = value as f64;
    match value {
        _ if ends => Heard::Turned(v / 127.0),
        0..=48 => Heard::By(v / 127.0),
        49..=79 => Heard::By((v - 64.0) / 127.0),
        _ => Heard::By((v - 128.0) / 127.0),
    }
}

fn heard(m: &ControlIn, ends: bool) -> Option<(Control, Heard)> {
    let [status, number, value] = m.bytes;
    match status & 0xf0 {
        0xb0 => Some((Control::Cc(number), turned(value, ends))),
        0x90 if value > 0 => Some((Control::Note(number), Heard::Struck)),
        0x80 | 0x90 => Some((Control::Note(number), Heard::LetGo)),
        _ => None,
    }
}

/// What a switch, a choice or a struck note makes of a value now at `now`; nothing where it
/// leaves it.
fn stepped(tie: &Tie, desc: &ParamDesc, now: f64, heard: Heard) -> Option<f64> {
    let at = |part: f64| desc.value_at(tie.low + (tie.high - tie.low) * part);
    match (desc.unit, heard) {
        (Unit::Toggle, Heard::Turned(v)) => Some(if v >= 0.5 { 1.0 } else { 0.0 }),
        (Unit::Toggle, Heard::By(by)) if by != 0.0 => Some(if by > 0.0 { 1.0 } else { 0.0 }),
        (Unit::Toggle, Heard::Struck) => Some(if tie.held || now < 0.5 { 1.0 } else { 0.0 }),
        (Unit::Toggle, Heard::LetGo) => tie.held.then_some(0.0),
        (_, Heard::LetGo) => None,
        (Unit::Choice(names), Heard::Turned(v)) => Some(at(v).round().clamp(0.0, names.len() as f64 - 1.0)),
        // The next one, round to the first.
        (Unit::Choice(names), Heard::Struck) => {
            let next = now.round() as usize + 1;
            Some(if next < names.len() { next as f64 } else { 0.0 })
        }
        (_, Heard::Turned(v)) => Some(at(v)),
        // From where it is, no further than its reach. Choices are counted where it is played.
        (Unit::Toggle | Unit::Choice(_), Heard::By(_)) => None,
        (_, Heard::By(by)) => {
            let (from, to) = (tie.low.min(tie.high), tie.low.max(tie.high));
            Some(desc.value_at((desc.position(now) + by * (tie.high - tie.low)).clamp(from, to)))
        }
        // From one end of its reach to the other.
        (_, Heard::Struck) => {
            let (low, high) = (at(0.0), at(1.0));
            Some(if (now - low).abs() <= (now - high).abs() { high } else { low })
        }
    }
}

/// Whether it is set along a bar: neither a switch nor a choice.
pub(super) fn is_bar(desc: &ParamDesc) -> bool {
    !matches!(desc.unit, Unit::Toggle | Unit::Choice(_))
}

impl Knob {
    /// The control goes to `to` while its value is at `here`: whether the value follows.
    fn turn(&mut self, to: f64, here: f64, catches: bool) -> bool {
        // Moved by something else since: caught again.
        if self.caught && self.put.is_some_and(|put| (put - here).abs() > MOVED) {
            self.caught = false;
        }
        let passed = self.at.is_some_and(|from| (from - here) * (to - here) <= 0.0);
        self.caught |= !catches || passed || (to - here).abs() <= NEAR;
        self.at = Some(to);
        self.caught
    }
}

/// The two ends a tie of both plays, or an end and the other it may not pass.
pub(super) fn cuts_of(slot: &FxSlot, key: &str) -> Option<(ParamDesc, ParamDesc)> {
    match Pair::of(slot_params(slot)?.0, key)? {
        Pair::Cuts { low, high } => Some((low, high?)),
        Pair::Time { .. } => None,
    }
}

impl App {
    /// The ties of `fx`; none of the monitor's, which is not in the project.
    pub(super) fn ties_of(&self, fx: FxId) -> Vec<Tie> {
        self.find_fx(fx).map(|(_, slot)| slot.ties().to_vec()).unwrap_or_default()
    }

    /// The tie of `fx` that plays `key`.
    pub(super) fn tie_of(&self, fx: FxId, key: &str) -> Option<Tie> {
        self.ties_of(fx).into_iter().find(|t| t.plays(key))
    }

    /// What a goal or a tie of `fx` is called.
    pub(crate) fn tied_title(&self, fx: FxId, key: &str, both: bool) -> String {
        if both {
            return "both ends".into();
        }
        let slot = self.find_fx(fx).map(|(_, slot)| slot);
        slot.and_then(|s| moody_core::ties::desc_of(&s, key).ok()).map_or_else(|| key.to_string(), |(_, title)| title)
    }

    fn goal_title(&self, fx: FxId, goal: &Goal) -> String {
        self.tied_title(fx, &goal.key, goal.with.is_some())
    }

    /// The value `key` of a slot as it is now, the note of a time that shows its note: its
    /// name, what it is and what it is set to.
    pub(super) fn tied_now(&self, slot: &FxSlot, key: &str) -> Option<(String, ParamDesc, f64)> {
        let now = |key: &str| {
            let (desc, set) = moody_core::ties::value(slot, key)?;
            Some((key.to_string(), *desc, self.fx_auto_value(slot.id, key).unwrap_or(set)))
        };
        if let Some((descs, _)) = slot_params(slot)
            && let Some(Pair::Time { note, own }) = Pair::of(descs, key)
            && key == own.name
        {
            return now(note.name).filter(|(.., v)| *v >= 0.5).or_else(|| now(key));
        }
        now(key)
    }

    // ---------- learning ----------

    /// Whether `fx` learns.
    pub(crate) fn fx_learns(&self, fx: FxId) -> bool {
        self.mixer.ties.learning.as_ref().is_some_and(|l| l.fx == fx)
    }

    /// Whether any fx does.
    pub(crate) fn learning(&self) -> bool {
        self.mixer.ties.learning.is_some()
    }

    /// The value of `fx` that waits for a control.
    pub(super) fn learnt_goal(&self, fx: FxId) -> Option<&Goal> {
        self.mixer.ties.learning.as_ref().filter(|l| l.fx == fx)?.at.as_ref()
    }

    /// `fx.learn_midi`: the next controller or note that comes in plays `key` of `fx`: both
    /// ends of its bar with `with`, or with `each` one for each of its parts.
    pub(crate) fn learn_midi(&mut self, args: &Value) {
        let fx = args["fx"].as_str().and_then(|f| f.parse::<FxId>().ok());
        let text = |name: &str| args[name].as_str().unwrap_or_default();
        let Some((_, slot)) = fx.and_then(|fx| self.find_fx(fx)) else {
            self.message = "that fx is not in the project".into();
            return;
        };
        let (key, with) = (text("key"), text("with"));
        let queue = match () {
            _ if args["each"].as_bool() == Some(true) => self.goals_with(&slot, key),
            _ if with.is_empty() => vec![Goal::of(key)],
            _ => vec![Goal::both(key, with)],
        };
        if let Err(e) = queue.iter().try_for_each(|g| moody_core::ties::desc_of(&slot, &g.key).map(|_| ())) {
            self.message = e.to_string();
            return;
        }
        self.begin_learning(slot.id, queue, false);
    }

    /// The values learnt together with `key`: the two ends of its bar, or an EQ's band.
    fn goals_with(&self, slot: &FxSlot, key: &str) -> Vec<Goal> {
        if let Some((low, high)) = cuts_of(slot, key) {
            return vec![Goal::of(low.name), Goal::of(high.name)];
        }
        let band = eq_bands(slot).zip(eq::PARAMS.iter().find(|d| d.name == key));
        let Some((bands, desc)) = band else { return vec![Goal::of(key)] };
        let band = (desc.id / eq::PER_BAND) as usize;
        let fields = [eq::FREQ, eq::GAIN, eq::Q].into_iter().filter(|f| *f != eq::GAIN || eq::has_gain(bands[band].kind));
        fields.map(|f| Goal::of(crate::fxview::eqface::param(band, f))).collect()
    }

    fn begin_learning(&mut self, fx: FxId, queue: Vec<Goal>, all: bool) {
        self.close_tie_panel();
        self.close_choice_list();
        self.stop_waiting();
        self.finish_level_edit(true);
        if self.monitor_slot(fx).is_some() {
            self.message = "the monitor's fx are not played by MIDI: they are this computer's, not the project's".into();
            return;
        }
        let at = queue.first().cloned();
        self.mixer.ties.learning = Some(Learning { fx, at, queue, all, last: None });
        self.say_learning();
    }

    fn say_learning(&mut self) {
        let Some(learning) = &self.mixer.ties.learning else { return };
        self.message = match &learning.at {
            Some(goal) => {
                format!("Turn a knob or strike a pad for {}; Escape stops", self.goal_title(learning.fx, goal))
            }
            None => "Press a value, then turn a knob for it; Escape stops".into(),
        };
    }

    /// The MIDI button in a window's bar: begins to learn, or ends it.
    pub(super) fn toggle_learning(&mut self, fx: FxId) {
        if self.fx_learns(fx) {
            self.stop_learning();
        } else {
            self.begin_learning(fx, Vec::new(), true);
        }
    }

    /// Ends learning; what was tied stays. Whether an fx learnt.
    pub(crate) fn stop_learning(&mut self) -> bool {
        let stopped = self.mixer.ties.learning.take().is_some();
        if stopped {
            self.message = "Learning stopped; what was tied stays".into();
        }
        stopped
    }

    /// A press on `goal` while `fx` learns: it waits for the next control.
    pub(super) fn pick_goal(&mut self, fx: FxId, goal: Goal) {
        if let Some(learning) = self.mixer.ties.learning.as_mut().filter(|l| l.fx == fx) {
            (learning.at, learning.all, learning.last) = (Some(goal), true, None);
            self.say_learning();
        }
    }

    /// `source` moved or was struck while an fx learns: it plays the value that waits, and
    /// the next one without a tie waits for another.
    fn learn(&mut self, source: Source, heard: Heard) {
        let Some(Learning { fx, at: Some(goal), .. }) = &self.mixer.ties.learning else { return };
        let (fx, goal) = (*fx, goal.clone());
        let Some((_, slot)) = self.find_fx(fx) else { return };
        let (control, channel, port) = &source;
        let before = slot.ties().to_vec();
        let too = before.iter().find(|t| t.hears(*control, *channel, port) && !t.plays(&goal.key));
        let too = too.map(|t| format!(", and {} as before", self.tied_title(fx, &t.key, t.with.is_some())));
        self.tie_goal(fx, &goal, &source, if let Heard::Turned(at) = heard { Some(at) } else { None });
        let said = format!("{} plays {}{}", control.text(), self.goal_title(fx, &goal), too.unwrap_or_default());
        let ties = self.ties_of(fx);
        let Some(all) = self.mixer.ties.learning.as_ref().map(|l| l.all) else { return };
        let list = match (&self.mixer.ties.learning, all) {
            (Some(learning), false) => learning.queue.clone(),
            _ => self.goals(fx),
        };
        let done = list.iter().rposition(|g| g.key == goal.key || goal.with.as_ref() == Some(&g.key));
        let next = list.into_iter().skip(done.map_or(0, |n| n + 1)).find(|g| !g.is_tied(&ties));
        self.message = match &next {
            Some(next) => format!("{said}. Next: {}", self.goal_title(fx, next)),
            None if all => format!("{said}. Press another value, or Escape"),
            None => said,
        };
        let ends = next.is_none() && !all;
        if let Some(learning) = &mut self.mixer.ties.learning {
            (learning.at, learning.last) = (next, Some(source));
        }
        if ends {
            self.mixer.ties.learning = None;
        }
    }

    /// `source` plays `goal` of `fx` from here on, in place of what played it. Where the control
    /// `stands` is known, the value waits for it to pass.
    pub(super) fn tie_goal(&mut self, fx: FxId, goal: &Goal, (control, channel, port): &Source, stands: Option<f64>) {
        self.rest_ties();
        // The Stutter's Hold is held for as long as its pad is.
        let held = goal.key == "hold" || goal.key.ends_with(".hold");
        let args = json!({
            "fx": fx.to_string(), "key": goal.key, "with": goal.with.clone().unwrap_or_default(), "held": held,
            "control": control.text().to_lowercase(), "channel": channel, "port": port,
        });
        self.act("fx.tie_midi", args);
        for key in [Some(&goal.key), goal.with.as_ref()].into_iter().flatten() {
            self.mixer.ties.knobs.remove(&(fx, key.clone()));
        }
        let Some((_, slot)) = self.find_fx(fx) else { return };
        if let (Some(at), Some(here)) = (stands, self.goal_place(&slot, goal)) {
            self.mixer.ties.knobs.entry((fx, goal.key.clone())).or_default().turn(at, here, true);
        }
    }

    /// How far along its bar the value of `goal` is; none for a choice or a switch, which wait
    /// for nothing.
    fn goal_place(&self, slot: &FxSlot, goal: &Goal) -> Option<f64> {
        if let Some((low, high)) = goal.with.as_deref().and(cuts_of(slot, &goal.key)) {
            let ends = (self.choice_value(slot.id, &low), self.choice_value(slot.id, &high));
            return Some(pair::both_at(&low, &high, ends));
        }
        let (_, desc, value) = self.tied_now(slot, &goal.key)?;
        is_bar(&desc).then(|| desc.position(value))
    }

    /// The values of the panel of `fx`, from the first row to the last, those scrolled out of
    /// sight too.
    fn goals(&self, fx: FxId) -> Vec<Goal> {
        const TALL: f32 = 20_000.0;
        let windowed = self.fx_window(fx).is_some();
        let w = if windowed { self.fx_window_w(fx) } else { self.panel_w(fx) };
        let params = self.params_layout_at(fx, Rect::from_min_size(Pos2::ZERO, vec2(w, TALL)), 0.0, windowed);
        let Some((_, slot)) = self.find_fx(fx) else { return Vec::new() };
        let Some((descs, _, kind)) = detail::panel_params(&slot, &params) else { return Vec::new() };
        let big = params.big.iter().map(|(name, _)| Goal::of(name));
        let rows = params.rows.iter().filter_map(|(name, _)| descs.iter().find(|d| d.name == *name));
        big.chain(rows.flat_map(|desc| self.row_goals(&params, descs, kind, desc))).collect()
    }

    /// The values in the row of `desc`, in their order.
    pub(super) fn row_goals(&self, params: &ParamsLayout, descs: &[ParamDesc], kind: &str, desc: &ParamDesc) -> Vec<Goal> {
        match params.pair_of(descs, desc.name) {
            Some(Pair::Cuts { low, high }) => {
                return [Some(low), high].into_iter().flatten().map(|d| Goal::of(d.name)).collect();
            }
            Some(Pair::Time { own, .. }) => return vec![Goal::of(own.name)],
            None => {}
        }
        match params.switches_of(kind, desc) {
            Some(s) if s.beside => {
                let auto = fxview::rows::pressed(kind, desc.name, 0, &|_| 0.0).map(|(name, _)| Goal::of(name));
                [Some(Goal::of(desc.name)), auto].into_iter().flatten().collect()
            }
            // Heads are one choice; the phases a switch each.
            Some(s) if desc.name != "heads" => (0..s.names.len())
                .filter_map(|n| fxview::rows::pressed(kind, desc.name, n, &|_| 0.0))
                .map(|(name, _)| Goal::of(name))
                .collect(),
            _ => vec![Goal::of(desc.name)],
        }
    }

    /// The value a press at `p` in a panel is on.
    pub(super) fn goal_at(&self, params: &ParamsLayout, p: Pos2) -> Option<Goal> {
        let (_, slot) = self.find_fx(params.fx)?;
        if is_plugin(&slot) {
            return None;
        }
        if let Some(board) = &params.board {
            if let Some(node) = board.nodes.iter().find(|n| n.light.is_some_and(|l| l.expand(2.0).contains(p))) {
                return Some(Goal::of(&Board::value_key(node.id, "on")));
            }
            if let Some((key, _)) = board.marks.iter().find(|(_, r)| r.contains(p)) {
                return Some(Goal::of(key));
            }
        }
        if let Some((name, _)) = params.big.filter(|(_, r)| r.contains(p)) {
            return Some(Goal::of(name));
        }
        if let Some((_, band)) = self.eq_handle_in(params, p) {
            return Some(Goal::of(crate::fxview::eqface::param(band, eq::FREQ)));
        }
        if let Some(desc) = self.grip_in(params, p) {
            return Some(Goal::of(desc.name));
        }
        if !params.list.contains(p) {
            return None;
        }
        let (name, row) = params.rows.iter().find(|(_, r)| r.contains(p))?;
        let (descs, _, kind) = detail::panel_params(&slot, params)?;
        let desc = descs.iter().find(|d| d.name == *name)?;
        if let Some(Pair::Cuts { low, high: Some(high) }) = params.pair_of(descs, name) {
            let now = (self.choice_value(params.fx, &low), self.choice_value(params.fx, &high));
            return Some(match pair::end_at(*row, &low, Some(&high), now, p.x) {
                End::Low => Goal::of(low.name),
                End::High => Goal::of(high.name),
                End::Both => Goal::both(low.name, high.name),
            });
        }
        let goals = self.row_goals(params, descs, kind, desc);
        let on = params.switches_of(kind, desc).and_then(|s| {
            let n = s.rects(*row).iter().position(|r| r.contains(p))?;
            Some(if s.beside { 1 } else { n })
        });
        on.and_then(|n| goals.get(n)).or(goals.first()).cloned()
    }

    // ---------- playing ----------

    /// Every frame: listens for MIDI while a value is tied or being learnt, ties what learning
    /// waits for, and plays the tied values.
    pub(crate) fn follow_ties(&mut self, now: f64) {
        if let Some(fx) = self.mixer.ties.learning.as_ref().map(|l| l.fx) {
            let column = self.mixer.open_fx == Some(fx) && self.mixer_layout().is_some_and(|l| l.params.is_some());
            if self.find_fx(fx).is_none() || !column && !self.mixer.windows.is_open(fx) {
                self.stop_learning();
            }
        }
        self.follow_controller();
        let tied = self.tied_slots();
        let note = |t: &Tie| match t.control {
            Control::Note(pitch) => Some(TiedNote { port: t.port.clone(), ch: t.channel.saturating_sub(1), pitch }),
            Control::Cc(_) => None,
        };
        let notes: Vec<TiedNote> = tied.iter().flat_map(|(_, ties)| ties.iter().filter_map(note)).collect();
        if notes != self.mixer.ties.notes {
            self.engine.set_tied_notes(notes.clone());
            self.mixer.ties.notes = notes;
        }
        let want = self.mixer.ties.learning.is_some() || !tied.is_empty() || self.controller_shown();
        if want != self.mixer.ties.listening {
            self.engine.listen_controls(want);
            self.mixer.ties.listening = want;
        }
        if self.mixer.ties.moved.as_ref().is_some_and(|m| now - m.last > REST) && !self.mixer.ties.held {
            self.rest_ties();
        }
        if !want {
            return self.mixer.ties.knobs.clear();
        }
        self.mixer.ties.knobs.retain(|(fx, key), _| tied.iter().any(|(f, ties)| f == fx && ties.iter().any(|t| t.plays(key))));
        for m in self.engine.controls() {
            // The panel that draws the controller hears it first; while it is laid out nothing
            // else does.
            if self.controller_hears(&m, now) {
                continue;
            }
            let ends = !self.sends_steps(&m);
            let Some((control, heard)) = heard(&m, ends) else { continue };
            self.control_does((control, m.ch + 1, m.port), heard, false, now);
        }
    }

    /// `source` did `heard`: it is learnt, or plays what is tied to it. One turned on the
    /// `screen` is not where the real one is: nothing waits for it, and the real one has to
    /// catch the value again.
    pub(crate) fn control_does(&mut self, source: Source, heard: Heard, screen: bool, now: f64) {
        if let Some(learning) = &self.mixer.ties.learning
            && learning.last.as_ref() != Some(&source)
        {
            if !matches!(heard, Heard::LetGo | Heard::By(0.0)) {
                self.learn(source, heard);
            }
            return;
        }
        for (fx, ties) in self.tied_slots() {
            for tie in ties.iter().filter(|t| t.hears(source.0, source.1, &source.2)) {
                self.play_tie(fx, tie, heard, screen, now);
            }
        }
    }

    /// The real control of the ties `source` has stands at `stands` while it is turned on the
    /// screen: their values wait for it to pass.
    pub(crate) fn let_wait(&mut self, source: &Source, stands: Option<f64>) {
        for (fx, tie) in self.ties_heard(source) {
            let at = stands.map(|at| tie.low + (tie.high - tie.low) * at);
            self.mixer.ties.knobs.insert((fx, tie.key.clone()), Knob { at, ..Knob::default() });
        }
    }

    /// The ties `source` plays, and their fx, in the project's order.
    pub(crate) fn ties_heard(&self, source: &Source) -> Vec<(FxId, Tie)> {
        let all = self.tied_slots().into_iter().flat_map(|(fx, ties)| ties.into_iter().map(move |t| (fx, t)));
        all.filter(|(_, t)| t.hears(source.0, source.1, &source.2)).collect()
    }

    /// The fx with values tied to MIDI, and their ties.
    fn tied_slots(&self) -> Vec<(FxId, Vec<Tie>)> {
        let project = self.session.project();
        let tracks = project.tracks_flat();
        let chains = tracks.iter().map(|(t, _)| &t.props.fx).chain([&project.props.master.fx]);
        chains.flatten().filter(|s| !s.ties().is_empty()).map(|s| (s.id, s.ties().to_vec())).collect()
    }

    /// Moves `tie`'s value as its control says.
    fn play_tie(&mut self, fx: FxId, tie: &Tie, heard: Heard, screen: bool, now: f64) {
        let Some((_, slot)) = self.find_fx(fx) else { return };
        if let Some(high) = tie.with.as_deref().and(cuts_of(&slot, &tie.key)) {
            return self.play_both(fx, tie, high, heard, screen, now);
        }
        let Some((key, desc, value)) = self.tied_now(&slot, &tie.key) else { return };
        let to = match (desc.unit, heard) {
            (Unit::Choice(names), Heard::By(by)) => self.counted(fx, tie, by, value, names.len()),
            _ => stepped(tie, &desc, value, heard),
        };
        let Some(mut to) = to else { return };
        // A time's note goes round without its Off, which is the time of its own.
        if key != tie.key && to < 0.5 {
            to = 1.0;
        }
        let bar = is_bar(&desc);
        if let (true, false, Heard::Turned(v)) = (bar, screen, heard) {
            let at = tie.low + (tie.high - tie.low) * v;
            if !self.turned_to(fx, tie, at, desc.position(value)) {
                return self.message = self.waits_text(fx, tie, &desc.text("", value));
            }
        }
        // The ends of a bar do not cross.
        if let Some((low, high)) = cuts_of(&slot, &key) {
            let of = |d: &ParamDesc| self.tied_now(&slot, d.name).map_or(d.default, |(.., v)| v);
            to = if key == low.name { to.min(of(&high)) } else { to.max(of(&low)) };
        }
        if self.put_tied(fx, &[(&key, to)], now) && bar && !screen {
            self.left_at(fx, tie, desc.position(to));
        }
    }

    /// The choice a knob without ends has come to from `now`, `STEPS` of its steps to each.
    fn counted(&mut self, fx: FxId, tie: &Tie, by: f64, now: f64, names: usize) -> Option<f64> {
        const STEPS: f64 = 4.0;
        let turned = by * 127.0 * if tie.low > tie.high { -1.0 } else { 1.0 };
        let knob = self.mixer.ties.knobs.entry((fx, tie.key.clone())).or_default();
        // Turned the other way it begins to count again.
        knob.steps = if knob.steps * turned < 0.0 { turned } else { knob.steps + turned };
        let whole = (knob.steps / STEPS).trunc();
        knob.steps -= whole * STEPS;
        (whole != 0.0).then(|| (now + whole).round().clamp(0.0, names as f64 - 1.0))
    }

    /// Moves both ends of a bar, as wide apart as they are.
    fn play_both(
        &mut self,
        fx: FxId,
        tie: &Tie,
        (low, high): (ParamDesc, ParamDesc),
        heard: Heard,
        screen: bool,
        now: f64,
    ) {
        let ends = (self.choice_value(fx, &low), self.choice_value(fx, &high));
        let here = pair::both_at(&low, &high, ends);
        let part = match heard {
            Heard::Turned(v) => tie.low + (tie.high - tie.low) * v,
            Heard::By(by) => (here + by * (tie.high - tie.low)).clamp(tie.low.min(tie.high), tie.low.max(tie.high)),
            Heard::Struck if (here - tie.low).abs() <= (here - tie.high).abs() => tie.high,
            Heard::Struck => tie.low,
            Heard::LetGo => return,
        };
        if matches!(heard, Heard::Turned(_)) && !screen && !self.turned_to(fx, tie, part, here) {
            return self.message = self.waits_text(fx, tie, &pair::cuts_text(ends));
        }
        let to = pair::both_to(&low, &high, ends, part);
        if self.put_tied(fx, &[(low.name, to.0), (high.name, to.1)], now) && !screen {
            self.left_at(fx, tie, pair::both_at(&low, &high, to));
        }
    }

    fn waits_text(&self, fx: FxId, tie: &Tie, value: &str) -> String {
        let title = self.tied_title(fx, &tie.key, tie.with.is_some());
        format!("{}: turn it to {value} to catch {title}", tie.control.text())
    }

    fn turned_to(&mut self, fx: FxId, tie: &Tie, to: f64, here: f64) -> bool {
        self.mixer.ties.knobs.entry((fx, tie.key.clone())).or_default().turn(to, here, tie.catch)
    }

    fn left_at(&mut self, fx: FxId, tie: &Tie, at: f64) {
        self.mixer.ties.knobs.entry((fx, tie.key.clone())).or_default().put = Some(at);
    }

    /// The knobs of `fx` are caught again: what they reach has changed.
    pub(super) fn forget_knob(&mut self, fx: FxId, key: &str) {
        self.mixer.ties.knobs.remove(&(fx, key.to_string()));
    }

    /// Sets `values` of `fx` as MIDI moves them: written where they are automated, else in the
    /// preview of what it moved. Whether it could.
    fn put_tied(&mut self, fx: FxId, values: &[(&str, f64)], now: f64) -> bool {
        // A drag of something is under way: MIDI waits for it.
        if !matches!(self.mixer.press, MixPress::None) || self.session.previewing() && self.mixer.ties.moved.is_none() {
            return false;
        }
        let owner = self.fx_owner(fx);
        let mut moved =
            self.mixer.ties.moved.take().unwrap_or(Moved { values: BTreeMap::new(), written: Vec::new(), last: now });
        moved.last = now;
        let mut own = false;
        for (key, value) in values {
            let target = AutoTarget::Param { fx, param: key.to_string() };
            if !self.automate(owner, &target, *value) {
                own = true;
                moved.values.insert((fx, key.to_string()), *value);
            } else if !moved.written.iter().any(|(_, t)| *t == target) {
                moved.written.push((fx, target));
            }
        }
        if own {
            // One step for all that moved, of one fx or several.
            let one = moved.values.keys().all(|(f, _)| *f == fx);
            let says = |((f, k), v): (&(FxId, String), &f64)| if one { format!("{k}={v}") } else { format!("{f}/{k}={v}") };
            let values = moved.values.iter().map(says).collect::<Vec<_>>().join(" ");
            match one {
                true => self.preview("fx.set_params", json!({ "fx": fx.to_string(), "values": values })),
                false => self.preview("fx.set_values", json!({ "values": values })),
            }
        }
        self.mixer.ties.moved = Some(moved);
        true
    }

    /// MIDI rests: what it moved is one undo step, and what it wrote is let go.
    pub(crate) fn rest_ties(&mut self) {
        let Some(moved) = self.mixer.ties.moved.take() else { return };
        for (fx, target) in &moved.written {
            self.let_go(self.fx_owner(*fx), target);
        }
        if !moved.values.is_empty() {
            self.session.commit_preview();
        }
    }

    /// A control is held on the screen, or let go.
    pub(crate) fn hold_ties(&mut self, held: bool) {
        self.mixer.ties.held = held;
    }

    /// What was moved and has not rested goes back to where it was.
    pub(crate) fn take_back_ties(&mut self) {
        let Some(moved) = self.mixer.ties.moved.take() else { return };
        for (fx, target) in &moved.written {
            self.let_go(self.fx_owner(*fx), target);
        }
        if !moved.values.is_empty() {
            self.session.cancel_preview();
        }
    }

    // ---------- what is seen of it ----------

    /// The ties that play any of `keys`, and their tags; `short` where only the number fits.
    pub(super) fn tags_of(&self, fx: FxId, keys: &[&str]) -> Vec<(String, Tag)> {
        let ties = self.ties_of(fx);
        let plays = ties.into_iter().filter(|t| keys.iter().any(|k| t.plays(k)));
        let mut tags: Vec<(String, Tag)> =
            plays.map(|t| (t.key.clone(), Tag { text: t.control.text(), both: t.with.is_some() })).collect();
        tags.sort_by_key(|(key, _)| keys.iter().position(|k| k == key));
        tags
    }

    /// The tag under `p` in a panel: of which value, and where it is.
    pub(super) fn tag_at(&self, params: &ParamsLayout, p: Pos2) -> Option<(String, Rect)> {
        let (_, slot) = self.find_fx(params.fx)?;
        if slot.ties().is_empty() {
            return None;
        }
        let (descs, values, kind) = detail::panel_params(&slot, params)?;
        if let Some((name, rect)) = params.big.filter(|(_, r)| r.contains(p)) {
            let tags = self.tags_of(params.fx, &[name]);
            let at = big_tag(rect, &tags)?;
            return at.contains(p).then(|| (tags[0].0.clone(), at));
        }
        if !params.list.contains(p) {
            return None;
        }
        let (name, row) = params.rows.iter().find(|(_, r)| r.contains(p))?;
        let desc = descs.iter().find(|d| d.name == *name)?;
        let (tags, placed) = self.row_tags(params, &slot, (descs, values.as_ref(), kind), desc, *row);
        let n = placed.iter().position(|at| at.rect.contains(p))?;
        Some((tags[n].0.clone(), placed[n].rect))
    }

    /// The tags of the row of `desc`, and where they stand: for its drawing and its presses.
    pub(super) fn row_tags(
        &self,
        params: &ParamsLayout,
        slot: &FxSlot,
        (descs, values, kind): (&[ParamDesc], &BTreeMap<String, f64>, &str),
        desc: &ParamDesc,
        row: Rect,
    ) -> (Vec<(String, Tag)>, Vec<tag::Placed>) {
        let goals = self.row_goals(params, descs, kind, desc);
        let keys: Vec<&str> = goals.iter().map(|g| g.key.as_str()).collect();
        let tags = self.tags_of(params.fx, &keys);
        if tags.is_empty() {
            return (tags, Vec::new());
        }
        let only: Vec<Tag> = tags.iter().map(|(_, t)| t.clone()).collect();
        let (state, hover) = (crate::kit::State::Rest, None);
        if let Some(pair) = params.pair_of(descs, desc.name) {
            let (first, second) = pair.members();
            let values = (self.choice_value(params.fx, &first), second.map_or(0.0, |d| self.choice_value(params.fx, &d)));
            let (typing, held, open) = (false, None, false);
            let look = panel::PairRow { builtin: kind, pair, values, bpm: 120.0, state, typing, hover, held, open, tags: &only };
            let placed = look.tags_in(row);
            return (tags, placed);
        }
        if let Some(switches) = params.switches_of(kind, desc).filter(|s| !s.beside) {
            let after = row.left() + crate::kit::pick::about_width(switches.title, crate::kit::param::NAME_FONT);
            let end = switches.rects(row).first().map_or(row.right(), |r| r.left()) - 4.0;
            let placed = tag::place(row, after, end, &only);
            return (tags, placed);
        }
        let value =
            self.fx_auto_value(params.fx, desc.name).unwrap_or_else(|| values.get(desc.name).copied().unwrap_or(desc.default));
        let look = panel::Row {
            builtin: board::key_builtin(slot, desc.name).unwrap_or(kind),
            title: drum_row_title(slot, desc),
            desc,
            value,
            state,
            typing: false,
            hover,
            open: false,
            alone: !params.pairs(),
            tags: &only,
        };
        let placed = look.tags_in(row);
        (tags, placed)
    }

    /// Where the knobs that a row's bar waits for stand along it.
    pub(super) fn waiting_knobs(&self, params: &ParamsLayout, descs: &[ParamDesc], desc: &ParamDesc) -> Vec<f32> {
        let ties = self.ties_of(params.fx);
        let pair = params.pair_of(descs, desc.name);
        let keys = match pair {
            Some(Pair::Cuts { low, high }) => vec![Some(low), high],
            Some(Pair::Time { note, own }) if self.choice_value(params.fx, &note) < 0.5 => vec![Some(own)],
            Some(Pair::Time { .. }) => return Vec::new(),
            None => vec![Some(*desc)],
        };
        let place = |d: ParamDesc| {
            // One of both ends has no place on the bar of its own.
            ties.iter().find(|t| t.key == d.name && t.with.is_none())?;
            let knob = self.mixer.ties.knobs.get(&(params.fx, d.name.to_string())).filter(|k| !k.caught)?;
            let at = knob.at?;
            Some(if matches!(pair, Some(Pair::Cuts { .. })) { pair::at(d.value_at(at)) } else { at } as f32)
        };
        keys.into_iter().flatten().filter_map(place).collect()
    }

    // ---------- the menu of a value ----------

    /// A right click in a panel: on an EQ's handle the list of what its band can be, on a
    /// Drum machine's pad its menu, on a value the menu that ties it.
    pub(super) fn right_in_panel(&mut self, params: &ParamsLayout, p: Pos2, now: f64) {
        if let Some((fx, band)) = self.eq_handle_in(params, p) {
            return self.right_on_band(fx, band, p, now);
        }
        if let Some((fx, pad)) = self.pad_in(params, p) {
            self.did(crate::gestures::mixer::PAD, crate::gestures::Kind::Right);
            self.select_pad(fx, pad);
            return self.open_context_on(p, crate::context::Target::Pad(fx, pad));
        }
        let Some(goal) = self.goal_at(params, p) else { return };
        self.close_tie_panel();
        self.close_choice_list();
        // Between a row's buttons is its row.
        let place = match self.detail_place(params, p) {
            crate::gestures::mixer::LIST_REST => crate::gestures::mixer::PARAM_ROW,
            place => place,
        };
        self.did(place, crate::gestures::Kind::Right);
        self.open_context_on(p, crate::context::Target::Value(params.fx, crate::plugins::keep(goal.key)));
    }

    /// The menu of the value `key` of `fx`: what can be learnt for it, what plays it now, and
    /// a pedal board's own lines.
    pub(crate) fn value_lines(&self, fx: FxId, key: &str) -> Vec<(MenuItem, Value)> {
        let Some((_, slot)) = self.find_fx(fx) else { return Vec::new() };
        let of = fx.to_string();
        let line =
            |id: &'static str, title: String, args: Value| (MenuItem::Action { id, title, shortcut: None, enabled: true }, args);
        if self.monitor_slot(fx).is_some() {
            let title = "The monitor’s fx are not played by MIDI".to_string();
            return vec![(MenuItem::Action { id: LEARN, title, shortcut: None, enabled: false }, Value::Null)];
        }
        let cuts = cuts_of(&slot, key);
        let (mut lines, keys) = match &cuts {
            Some((low, high)) => {
                let end = if key == high.name { "high" } else { "low" };
                let lines = vec![
                    line(LEARN, format!("Control the {end} end by MIDI…"), json!({ "fx": of, "key": key })),
                    line(LEARN, "Both ends, a knob each…".into(), json!({ "fx": of, "key": low.name, "each": true })),
                    line(LEARN, "Both ends together, one knob…".into(), json!({ "fx": of, "key": low.name, "with": high.name })),
                ];
                (lines, vec![low.name, high.name])
            }
            None => (vec![line(LEARN, "Control by MIDI…".into(), json!({ "fx": of, "key": key }))], vec![key]),
        };
        let ties: Vec<Tie> = slot.ties().iter().filter(|t| keys.iter().any(|k| t.plays(k))).cloned().collect();
        if !ties.is_empty() {
            lines.push((MenuItem::Separator, Value::Null));
        }
        for t in ties {
            let title = format!("{}: {}…", t.control.text(), self.tied_title(fx, &t.key, t.with.is_some()));
            lines.push(line(TIE_PANEL, title, json!({ "fx": of, "key": t.key })));
        }
        if moody_core::board::is_board(&slot) {
            lines.push((MenuItem::Separator, Value::Null));
        }
        lines
    }
}

/// Where the tag of the big button in `rect` is.
pub(super) fn big_tag(rect: Rect, tags: &[(String, Tag)]) -> Option<Rect> {
    big_placed(rect, tags).map(|at| at.rect)
}

pub(super) fn big_placed(rect: Rect, tags: &[(String, Tag)]) -> Option<tag::Placed> {
    let first = [tags.first()?.1.clone()];
    tag::place(rect, rect.right() - tag::room(&first) - 8.0, rect.right() - 2.0, &first).pop()
}

#[cfg(test)]
mod tests {
    use super::*;
    use moody_dsp::fx::delay;

    #[test]
    fn a_knob_catches_when_it_passes_the_value_or_comes_near_and_loses_it_when_it_is_moved() {
        let mut knob = Knob::default();
        assert!(!knob.turn(0.8, 0.5, true), "it is elsewhere, and where it came from is not known");
        assert!(!knob.turn(0.6, 0.5, true));
        assert!(knob.turn(0.4, 0.5, true), "past it");
        knob.put = Some(0.4);
        assert!(knob.turn(0.7, 0.4, true), "it follows");
        knob.put = Some(0.7);
        assert!(!knob.turn(0.72, 0.2, true), "moved since");
        assert!(knob.turn(0.205, 0.2, true));
        assert!(Knob::default().turn(0.9, 0.1, false), "one that jumps");
    }

    #[test]
    fn a_note_takes_the_next_choice_round_to_the_first_and_holds_a_switch() {
        let tie = |held| Tie {
            key: "x".into(),
            with: None,
            port: String::new(),
            channel: 1,
            control: Control::Note(36),
            low: 0.0,
            high: 1.0,
            catch: true,
            held,
        };
        let modes = ParamDesc { unit: Unit::Choice(&["A", "B", "C"]), ..delay::PARAMS[0] };
        let to = |now, heard| stepped(&tie(false), &modes, now, heard);
        assert_eq!((to(0.0, Heard::Struck), to(2.0, Heard::Struck), to(1.0, Heard::LetGo)), (Some(1.0), Some(0.0), None));
        let switch = ParamDesc { unit: Unit::Toggle, ..delay::PARAMS[0] };
        assert_eq!(stepped(&tie(false), &switch, 1.0, Heard::Struck), Some(0.0));
        assert_eq!(stepped(&tie(true), &switch, 1.0, Heard::Struck), Some(1.0));
        assert_eq!(stepped(&tie(true), &switch, 1.0, Heard::LetGo), Some(0.0));
        assert_eq!(stepped(&tie(false), &switch, 1.0, Heard::LetGo), None);
    }
}
