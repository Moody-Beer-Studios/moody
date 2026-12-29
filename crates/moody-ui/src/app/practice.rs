//! Practising the range (`⇧L`; the design page, section `practice`): counted in, slower at
//! first and faster every few passes. The engine plays a song made for it
//! (`moody_core::practice`) in place of the document, which is not touched, so that stopping
//! has nothing to put back. The settings are the app's; their card hangs from the loop's
//! button, and a bar over the foot of the lanes says where the practice is.

use super::*;
use crate::kit::practice as kit;
use eframe::egui::{Rect, pos2};
use moody_core::practice::{Practice, Practising, SPEEDS, lay_out};
use moody_core::sound::Wants;

pub(crate) const TOGGLE: &str = "practice.toggle";
pub(crate) const SLOWER: &str = "practice.slower";
pub(crate) const FASTER: &str = "practice.faster";
pub(crate) const HOLD: &str = "practice.hold";

/// The settings of the card's lines: what a press on − or + adds, and the least and the most.
const STEPS: [(&str, f64, f64, f64); 4] = [
    ("practice_start", 5.0, 25.0, 150.0),
    ("practice_target", 5.0, 25.0, 150.0),
    ("practice_step", 1.0, 1.0, 25.0),
    ("practice_every", 1.0, 1.0, 16.0),
];
/// How long the stretching may take before the bar says that it is what is waited for.
const SAY_READY_AFTER: Duration = Duration::from_millis(300);

/// The practice that runs.
pub(super) struct Running {
    laid: Practice,
    /// The document it was laid out from, and what the settings and the range asked then.
    of: u64,
    asked: Practising,
    /// The speed it is at (an index into the laps), which pass of it, and how often it came
    /// round since: more than the passes while the speed is held.
    lap: usize,
    pass: usize,
    rounds: usize,
    held: bool,
    /// Seconds of the count-in left, in it.
    counting: Option<f64>,
    /// Where it was last, in the song that is played.
    last: f64,
    /// Since when it waits for the audio to be stretched.
    waits: Option<Instant>,
}

impl Running {
    fn speed(&self) -> f64 {
        self.laid.laps[self.lap].speed
    }

    fn song_secs(&self, pos: f64) -> f64 {
        if self.waits.is_some() { self.laid.how.from } else { self.laid.place(self.lap, pos).secs }
    }
}

/// The card and where the bar was drawn.
#[derive(Default)]
pub(crate) struct PracticeUi {
    /// The loop's button, while the card hangs from it.
    card: Option<Rect>,
    over: Option<egui::Pos2>,
    bar: Option<kit::BarLayout>,
}

fn percent(speed: f64) -> String {
    format!("{:.0}%", speed * 100.0)
}

impl App {
    pub(super) fn practice_command(&mut self, id: &str) {
        match id {
            TOGGLE => self.toggle_practice(),
            _ if self.practice.is_none() => self.message = "Nothing is being practised".into(),
            SLOWER => self.practice_step(-1.0),
            FASTER => self.practice_step(1.0),
            _ => self.hold_practice(),
        }
    }

    /// What the settings ask for the stretch from `from` to `to`.
    fn asked(&self, (from, to): (f64, f64)) -> Practising {
        let part = |key| self.settings.num(key) / 100.0;
        Practising {
            from,
            to,
            count_in: self.settings.num("practice_count_in").round() as u32,
            start: part("practice_start"),
            target: part("practice_target"),
            step: part("practice_step"),
            every: self.settings.num("practice_every").round().max(1.0) as u32,
        }
    }

    fn toggle_practice(&mut self) {
        if self.practice.is_some() {
            return self.stop(true);
        }
        if self.recording.is_some() {
            return self.message = "Not while recording".into();
        }
        let Some(range) = self.session.view().range else {
            return self.message = "Select what to practise first".into();
        };
        if self.measuring.is_some() {
            return;
        }
        if self.render_borrows() {
            return self.message = LENT.into();
        }
        if self.output_missing() {
            return self.message = WAITING.into();
        }
        // One thing at a time in the song's place.
        self.hear_mix(false);
        self.end_hearing(true);
        let asked = self.asked(range);
        let laid = match lay_out(self.session.project(), asked) {
            Ok(laid) => laid,
            Err(e) => return self.message = e.to_string(),
        };
        if !self.sound_for(Wants::Play, Some(TOGGLE)) {
            return;
        }
        // Playing already, it goes back to where that began.
        let origin = self.play_origin.filter(|_| self.playing).unwrap_or(self.cursor());
        self.stop(false);
        self.practice_ui.card = None;
        self.message = format!("Practising {}: the song itself stays as it is", self.bars_of(range));
        self.practice = Some(Running {
            laid,
            of: self.session.revision(),
            asked,
            lap: 0,
            pass: 0,
            rounds: 0,
            held: false,
            counting: None,
            last: 0.0,
            waits: None,
        });
        self.play_origin = Some(origin);
        self.playing = true;
        self.follow = true;
        self.practise_lap_anew(0);
    }

    /// From the count-in of `lap` once what is laid out can be played: the engine may not have
    /// it yet, nor its audio stretched.
    fn practise_lap_anew(&mut self, lap: usize) {
        self.engine.stop();
        self.synced = None;
        let Some(p) = &mut self.practice else { return };
        (p.lap, p.pass, p.rounds, p.counting, p.waits) = (lap, 0, 0, None, Some(Instant::now()));
        self.session.view_mut().cursor = p.laid.how.from;
    }

    /// Goes to the count-in of `lap`, of what the engine has.
    fn go_to_lap(&mut self, lap: usize) {
        let Some(p) = &mut self.practice else { return };
        let (leg, at) = (p.laid.leg_of(lap), p.laid.laps[lap].counts);
        (p.lap, p.pass, p.rounds, p.last) = (lap, 0, 0, at);
        if p.waits.is_none() {
            self.practice_seek(leg, at);
        }
    }

    fn practice_seek(&mut self, leg: usize, at: f64) {
        self.stale = Some(self.engine.pos());
        self.engine.seek_leg(leg, at);
        self.heard = (at, Instant::now());
        self.hold_until = (!self.engine.stepped()).then(|| Instant::now() + Duration::from_millis(80));
    }

    /// Once a frame, after the engine was given the project: starts what waited for it.
    pub(super) fn start_practice(&mut self, ctx: &egui::Context) {
        let Some(p) = self.practice.as_mut().filter(|p| p.waits.is_some()) else { return };
        ctx.request_repaint_after(Duration::from_millis(15));
        if self.engine.planning() {
            return;
        }
        p.waits = None;
        let lap = p.lap;
        self.go_to_lap(lap);
        self.engine.play();
        self.engine_played = false;
    }

    /// Once a frame, before the engine is given anything: the practice ends when playback
    /// does, and an edit, another range or other settings are practised from here on.
    pub(super) fn follow_practice_changes(&mut self) {
        let Some(p) = &self.practice else { return };
        if !self.playing {
            return self.end_practice();
        }
        if self.session.previewing() || self.hand.holding() {
            return;
        }
        let range = self.session.view().range.unwrap_or((p.laid.how.from, p.laid.how.to));
        let asked = self.asked(range);
        if p.of == self.session.revision() && p.asked == asked {
            return;
        }
        // A speed chosen on the bar stays through another range, not through other settings.
        let same = Practising { from: asked.from, to: asked.to, ..p.asked } == asked;
        let how = if same { Practising { from: asked.from, to: asked.to, ..p.laid.how } } else { asked };
        if let Err(why) = self.lay_practice(how, p.speed()) {
            self.stop(true);
            self.message = why;
        } else if let Some(p) = &mut self.practice {
            p.asked = asked;
        }
    }

    /// Practises as `how` says, at the speed of it nearest `speed`: from its count-in, or where
    /// only the music changed, from where it is.
    fn lay_practice(&mut self, how: Practising, speed: f64) -> Result<(), String> {
        let laid = lay_out(self.session.project(), how).map_err(|e| e.to_string())?;
        let Some(p) = &mut self.practice else { return Ok(()) };
        let stays = p.laid.how == how && p.laid.laps == laid.laps;
        let off = |n: &usize| (laid.laps[*n].speed - speed).abs();
        let lap = (0..laid.laps.len()).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(0);
        (p.laid, p.of) = (laid, self.session.revision());
        self.synced = None;
        if !stays {
            self.practise_lap_anew(lap);
        }
        Ok(())
    }

    /// A step slower (-1) or faster (1), from the count-in: to the next speed on the way, or
    /// past its ends by as much as it steps.
    fn practice_step(&mut self, by: f64) {
        let Some(p) = &self.practice else { return };
        let (how, speed) = (p.laid.how, p.speed());
        let next = |n: &usize| (p.laid.laps[*n].speed - speed) * by > 1e-6;
        let near = |n: &usize| (p.laid.laps[*n].speed - speed).abs();
        if let Some(lap) = (0..p.laid.laps.len()).filter(next).min_by(|a, b| near(a).total_cmp(&near(b))) {
            return self.go_to_lap(lap);
        }
        let to = (speed + by * how.step).clamp(*SPEEDS.start(), *SPEEDS.end());
        if (to - speed).abs() < 1e-6 {
            return self.message = format!("{} is as far as it goes", percent(speed));
        }
        // Past the speed it goes to, or where that is the only one, it stays.
        let past = (how.target - how.start) * by >= -1e-6;
        let how = Practising { start: to, target: if past { to } else { how.target }, ..how };
        if let Err(why) = self.lay_practice(how, to) {
            self.message = why;
        }
    }

    fn hold_practice(&mut self) {
        let Some(p) = &mut self.practice else { return };
        p.held = !p.held;
        let way = p.laid.how.target - p.speed();
        self.message = match (p.held, way) {
            (true, _) => format!("Stays at {}", percent(p.speed())),
            (false, w) if w > 1e-6 => "Goes on getting faster".into(),
            (false, w) if w < -1e-6 => "Goes on getting slower".into(),
            _ => format!("Goes on at {}", percent(p.speed())),
        };
    }

    /// Lets go of the practice: the engine gets the song back.
    pub(super) fn end_practice(&mut self) {
        // What was written goes where it was heard, which only the practice knows.
        self.end_automation_passes();
        if let Some(p) = self.practice.take() {
            self.message = format!("Practice stopped at {}", percent(p.speed()));
            self.synced = None;
        }
    }

    /// The song the engine plays instead of the document while it is practised.
    pub(super) fn practised(&self) -> Option<&Project> {
        self.practice.as_ref().map(|p| &p.laid.project)
    }

    pub(super) fn practice_route(&self) -> Option<Vec<(f64, f64)>> {
        self.practice.as_ref().map(|p| p.laid.route())
    }

    /// The speed held is a loop of the engine's, which comes before the route.
    pub(super) fn practice_loop(&self) -> Option<(f64, f64)> {
        let p = self.practice.as_ref().filter(|p| p.held)?;
        let lap = p.laid.laps[p.lap];
        Some((lap.counts, lap.to))
    }

    pub fn practising(&self) -> bool {
        self.practice.is_some()
    }

    /// The speed the song is heard at: 1 but while it is practised.
    pub fn practice_speed(&self) -> f64 {
        self.practice.as_ref().map_or(1.0, Running::speed)
    }

    /// Where in the song the engine is.
    pub(crate) fn song_pos(&self) -> f64 {
        let pos = self.engine.pos();
        self.practice.as_ref().map_or(pos, |p| p.song_secs(pos))
    }

    /// The playhead from `pos`, where the engine is in what it plays.
    pub(super) fn follow_practice(&mut self, pos: f64) -> f64 {
        let leg = self.engine.leg();
        let Some(p) = &mut self.practice else { return pos };
        if p.waits.is_some() {
            return p.laid.how.from;
        }
        let lap = p.laid.laps.iter().rposition(|l| pos >= l.counts - 1e-6).unwrap_or(0);
        if lap != p.lap {
            (p.lap, p.pass, p.rounds) = (lap, 0, 0);
        } else if pos < p.last - 0.1 {
            p.rounds += 1;
        }
        if let Some((_, pass)) = leg.map(|leg| p.laid.pass(leg)).filter(|(of, _)| *of == lap) {
            p.pass = pass;
        }
        p.last = pos;
        let place = p.laid.place(lap, pos);
        p.counting = place.counting;
        let engine = self.engine.playing();
        self.engine_played |= engine;
        if self.engine_played && !engine {
            self.stop(true);
        }
        place.secs
    }

    /// A jump of the playhead while practising: to there in this pass, or beside what is
    /// practised, from the count-in.
    pub(super) fn practice_jump(&mut self, secs: f64) {
        let Some(p) = &mut self.practice else { return };
        let (how, lap) = (p.laid.how, p.laid.laps[p.lap]);
        let inside = secs > how.from + 1e-6 && secs < how.to - 1e-6;
        let at = if inside { lap.from + (secs - how.from) / lap.speed } else { lap.counts };
        let leg = p.laid.leg_of(p.lap) + p.pass;
        p.last = at;
        let shown = if inside { secs } else { how.from };
        let waits = p.waits.is_some();
        self.session.view_mut().cursor = if waits { how.from } else { shown };
        if !waits {
            self.practice_seek(leg, at);
        }
    }

    /// What the position says while it counts in: the beat of the bar, from 1.
    pub fn counting_in(&self) -> Option<u32> {
        let p = self.practice.as_ref()?;
        let left = p.counting?;
        let tempo = self.tempo();
        let beat = tempo.beat_at(p.laid.how.from);
        let signature = tempo.signature_at_bar(tempo.bar_at(beat + 1e-6).0);
        let secs = 60.0 / (tempo.bpm_at(beat) * p.speed()) * 4.0 / signature.beat_unit as f64;
        let left = (left / secs - 1e-6).ceil().max(1.0) as u32;
        Some(signature.beats_per_bar - (left - 1) % signature.beats_per_bar)
    }

    fn bars_of(&self, (from, to): (f64, f64)) -> String {
        let tempo = self.tempo();
        let (a, b) = (tempo.bar_at_secs(from + 1e-6).floor() as u32 + 1, tempo.bar_at_secs(to - 1e-6).ceil() as u32);
        if a >= b { format!("bar {a}") } else { format!("bars {a}–{b}") }
    }

    /// How long until it is at the speed it goes to.
    fn practice_sum(&self) -> Result<String, String> {
        let range = self.session.view().range.ok_or("Select a range first: it is what comes round.")?;
        let how = self.asked(range);
        let speeds = how.speeds().map_err(|e| {
            let why = e.to_string();
            let mut letters = why.chars();
            letters.next().map_or_else(String::new, |c| c.to_uppercase().collect::<String>() + letters.as_str() + ".")
        })?;
        let target = percent(how.target);
        if speeds.len() == 1 {
            return Ok(format!("Round and round at {target}, until you stop."));
        }
        let tempo = self.tempo();
        let beat = tempo.beat_at(how.from);
        let bar = tempo.signature_at_bar(tempo.bar_at(beat + 1e-6).0).bar_beats() * 60.0 / tempo.bpm_at(beat);
        let pass = how.to - how.from + how.count_in as f64 * bar;
        let passes = (speeds.len() - 1) * how.every as usize;
        let secs: f64 = speeds[..speeds.len() - 1].iter().map(|s| pass / s * how.every as f64).sum();
        let about = match secs {
            s if s < 90.0 => format!("{:.0} seconds", (s / 10.0).round().max(1.0) * 10.0),
            s => format!("{:.0} minutes", s / 60.0),
        };
        let count = if passes == 1 { "1 pass".into() } else { format!("{passes} passes") };
        Ok(format!("At {target} after {count}, about {about}. Then it goes on until you stop."))
    }

    /// A right click on the loop's button: its card, or away with it.
    pub(crate) fn toggle_practice_card(&mut self, button: Rect) {
        self.practice_ui.card = if self.practice_ui.card.is_some() { None } else { Some(button) };
    }

    pub(crate) fn close_practice_card(&mut self) -> bool {
        self.practice_ui.card.take().is_some()
    }

    /// Where the parts of the card are, while it is open.
    pub fn practice_card(&self) -> Option<kit::CardLayout> {
        let button = self.practice_ui.card?;
        let right = self.window.right() - 6.0 - kit::CARD_W;
        Some(kit::lay_card(pos2((button.left() - 20.0).min(right).max(self.window.left() + 6.0), button.bottom() + 8.0)))
    }

    /// Where the parts of the bar are, while a section is practised.
    pub fn practice_bar(&self) -> Option<&kit::BarLayout> {
        self.practice_ui.bar.as_ref()
    }

    pub(super) fn practice_card_pointer(&mut self) {
        let Some(at) = self.practice_card() else { return };
        if self.above(Part::Practice).is_some() {
            self.practice_ui.card = None;
            return;
        }
        let pointer = self.pointer_in(Part::Practice, at.rect);
        self.practice_ui.over = pointer.over;
        let Some(p) = pointer.press() else {
            if pointer.pressed {
                self.practice_ui.card = None;
            }
            return;
        };
        if let Some(n) = at.counts.iter().position(|r| r.contains(p)) {
            self.did(places::PRACTICE_CHOICE, Kind::Click);
            self.set_practice("practice_count_in", n as f64);
        } else if let Some((n, plus)) =
            at.steps.iter().enumerate().find_map(|(n, b)| Some((n, b.iter().position(|r| r.contains(p))? == 1)))
        {
            self.did(places::PRACTICE_CHOICE, Kind::Click);
            let (key, step, least, most) = STEPS[n];
            let to = self.settings.num(key) + if plus { step } else { -step };
            self.set_practice(key, to.clamp(least, most));
        } else if at.go.contains(p) {
            self.did(places::PRACTICE_GO, Kind::Click);
            self.run_command(TOGGLE, Value::Null);
        } else {
            self.press_on(places::PRACTICE_REST);
        }
    }

    fn set_practice(&mut self, key: &str, to: f64) {
        if let Err(why) = self.set_setting(key, &json!(to)) {
            self.message = why;
        }
    }

    pub(super) fn practice_card_ui(&mut self, ctx: &egui::Context) {
        let Some(at) = self.practice_card() else { return };
        let num = |key: &str| self.settings.num(key);
        let (start, target) = (num("practice_start"), num("practice_target"));
        let range = self.session.view().range;
        let tempo = self.tempo();
        let bpm = tempo.bpm_at(tempo.beat_at(range.map_or(self.cursor(), |r| r.0)));
        let bpm = |part: f64| format!("{:.0} bpm", bpm * part / 100.0);
        let part = |v: f64| format!("{v:.0}%");
        let (from, to) = (bpm(start), bpm(target));
        let (start_at, go_to, by) = (part(start), part(target), part(num("practice_step")));
        let every = num("practice_every").round();
        let step = |title, value, note, works| kit::StepRow { title, value, note, works };
        let ramps = start != target;
        let every_text = format!("{every:.0}");
        let sum = self.practice_sum();
        let (what, can) = (range.map_or("no range".into(), |r| self.bars_of(r)), sum.is_ok() || self.practising());
        let card = kit::Card {
            title: "Practise",
            what: &what,
            count_in: Some(num("practice_count_in").round() as usize),
            steps: [
                step("Start at", &start_at, &from, true),
                step("Go to", &go_to, &to, true),
                step(if target < start { "Slower by" } else { "Faster by" }, &by, "", ramps),
                step("Every", &every_text, if every == 1.0 { "pass" } else { "passes" }, ramps),
            ],
            sum: match &sum {
                Ok(text) | Err(text) => text,
            },
            go: if self.practising() { "Stop" } else { "Practise" },
            can,
        };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("practice-card")));
        kit::card(&painter, &self.theme, &at, &card, self.practice_ui.over);
    }

    /// The bar over the foot of the lanes while a section is practised.
    pub(super) fn practice_bar_ui(&mut self, ui: &egui::Ui) {
        self.practice_ui.bar = None;
        let Some(p) = &self.practice else { return };
        if self.above(Part::Timeline).is_some() {
            return;
        }
        let how = p.laid.how;
        let next = p.laid.laps.get(p.lap + 1).filter(|_| !p.held);
        let tempo = self.tempo();
        let bpm = tempo.bpm_at(tempo.beat_at(self.cursor())) * p.speed();
        let slow = p.waits.is_some_and(|since| since.elapsed() > SAY_READY_AFTER);
        let next_text = match next {
            _ if slow => "getting ready…".into(),
            Some(next) => format!("then {}", percent(next.speed)),
            None => format!("pass {}", p.rounds + 1),
        };
        let (what, speed, bpm) = (self.bars_of((how.from, how.to)), percent(p.speed()), format!("{bpm:.0} bpm"));
        let passes = next.filter(|_| !slow).map(|_| (p.pass as u32, how.every));
        let says = kit::Bar { what: &what, speed: &speed, bpm: &bpm, passes, next: &next_text, held: p.held };
        let lanes = self.layout().lanes;
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("practice-bar")));
        let mut at = kit::lay_bar(&painter, &says, lanes.center().x, lanes.bottom() - kit::BAR_MARGIN);
        // Over the words to say, where the lanes are too narrow for both.
        let strip = self.voice.strip.map(|(strip, _)| strip).or(self.spoken_layout().map(|(spoken, ..)| *spoken));
        if let Some(strip) = strip.filter(|s| s.expand(kit::BAR_MARGIN).intersects(at.rect)) {
            at = kit::lay_bar(&painter, &says, lanes.center().x, strip.top() - kit::BAR_MARGIN);
        }
        let tip = passes.map(|(pass, of)| format!("Pass {} of {of}, {next_text}", pass + 1));
        let pointer = self.pointer_in(Part::PracticeBar, at.rect);
        kit::bar(&painter, &self.theme, &at, &says, pointer.over);
        let buttons = [
            (at.slower, SLOWER, "Slower, from the count-in"),
            (at.faster, FASTER, "Faster, from the count-in"),
            (at.hold, HOLD, "Stay at this speed"),
            (at.stop, TOGGLE, "Stop practising: the song is as it was"),
        ];
        for (rect, id, says) in buttons {
            crate::kit::tooltip(ui, &self.theme, &pointer, rect, (says, self.key_label(id).as_deref(), id));
        }
        if let Some(tip) = tip {
            crate::kit::tooltip(ui, &self.theme, &pointer, at.passes(), (&tip, None, ""));
        }
        let pressed = pointer.press();
        let button = pressed.and_then(|p| buttons.iter().find(|(rect, ..)| rect.contains(p)));
        self.practice_ui.bar = Some(at);
        if let Some((_, id, _)) = button {
            self.did(places::PRACTICE_BUTTON, Kind::Click);
            self.run_command(id, Value::Null);
        } else if pressed.is_some() {
            self.press_on(places::PRACTICE_BAR);
        }
    }
}
