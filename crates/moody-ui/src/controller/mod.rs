//! Your MIDI controller as a panel (design page `#controller`): a window that draws the
//! controller on the desk, says what each of its controls plays and where it stands, and plays
//! it from the screen. The ties are those of `#midilearn` (`mixer/ties.rs`), read and made from
//! the control's side; they are the project's. The drawing is this machine's.
//!
//! - `drawing.rs`: a drawing, its file, and what laying it out does to it.
//! - `panel.rs`: the window: where its parts are, its pointer and its keys.
//! - `draw.rs`: how it looks; the controls themselves are the kit's (`kit/control.rs`).
//! - Here: which controller is shown, its files and commands, and what is heard from it.
//!
//! Not to be taken for `controllers.rs`, the CC lanes of a MIDI item.

mod draw;
pub mod drawing;
mod panel;

use crate::app::App;
use crate::menu::MenuItem;
use crate::midikeys::{Message, On, Trigger};
use crate::mixer::{Heard, Source as Tied};
use crate::palette::Choice;
use crate::panel::Lower;
use drawing::{Asking, Drawing, Kind, Laying, Piece, Sends, Source};
use moody_engine::ControlIn;
use moody_model::board::{Control, Steps};
use moody_model::{FxId, TrackId};
pub(crate) use panel::SIZE;
pub use panel::{ControlAt, ControllerLayout};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Shows and hides the window.
pub(crate) const TOGGLE: &str = "view.controller";
pub(crate) const CHOOSE: &str = "controller.choose";
pub(crate) const NEW: &str = "controller.new";
pub(crate) const RENAME: &str = "controller.rename";
pub(crate) const SAVE: &str = "controller.save";
pub(crate) const OPEN: &str = "controller.open";
/// A control waits for a value to be pressed.
pub(crate) const TIE: &str = "controller.tie";

/// What a new one is called until something is heard from it.
const UNNAMED: &str = "My controller";
/// How long after a value moved its control says it, seconds.
const HOT: f64 = 1.4;

/// A drawing and its file.
struct Kept {
    drawing: Drawing,
    /// None until it is written the first time.
    path: Option<PathBuf>,
    /// The file as it was written last.
    written: String,
}

/// A control that waits for a value to be pressed.
struct Waiting {
    source: Source,
    /// Once it has one, the next knob without one waits.
    on: bool,
}

#[derive(Default)]
pub(crate) struct Controllers {
    list: Vec<Kept>,
    pub(crate) problems: Vec<String>,
    /// The one chosen, by its name; else the first that is connected is shown.
    chosen: Option<String>,
    /// The one shown is laid out.
    laying: Option<Laying>,
    waits: Option<Waiting>,
    /// Where the real controls stand, 0 to 1, by the port and what they send.
    stands: HashMap<(String, Source), f64>,
    /// Those down: struck on the real one, or pressed on the screen.
    down: BTreeSet<Source>,
    /// The control moved last, and when.
    hot: Option<(Source, f64)>,
    /// How far the octave buttons have moved the keys, semitones.
    octave: i32,
    held: panel::Held,
    /// The values lit in the effects' windows: those the control under the pointer plays, or
    /// the one its name is dragged to.
    lit: Vec<(FxId, String)>,
    /// Where the pointer that drags a name is in the main window.
    main_at: Option<eframe::egui::Pos2>,
    /// The control under the pointer.
    over: Option<usize>,
    /// The track the panel played last (`App::route_pad`).
    pub(crate) plays: Option<TrackId>,
    /// The last press was in the window: the arrows, ⌫ and ⌘Z are its.
    pub(crate) keys: bool,
    /// What the choosers of *Open…* and *Save…* gave.
    #[cfg(target_os = "macos")]
    opened: std::rc::Rc<std::cell::RefCell<Vec<PathBuf>>>,
    #[cfg(target_os = "macos")]
    saved: std::rc::Rc<std::cell::RefCell<Option<PathBuf>>>,
}

impl Controllers {
    fn named(&self, name: &str) -> Option<usize> {
        self.list.iter().position(|k| k.drawing.name == name)
    }

    /// `name`, or with a number after it when there is one of that name already.
    fn free_name(&self, name: &str) -> String {
        let numbered = (2..).map(|n| format!("{name} {n}"));
        std::iter::once(name.to_string()).chain(numbered).find(|n| self.named(n).is_none()).unwrap_or_default()
    }
}

/// `name` as a file's, without what a file's name cannot have.
fn file_name(name: &str) -> String {
    let safe: String = name.chars().map(|c| if "/\\:*?\"<>|".contains(c) || c.is_control() { '-' } else { c }).collect();
    format!("{}.toml", safe.trim_start_matches('.').trim())
}

/// What a message is of: the control, and where it went. Of a note let go nothing is said.
fn source_of(m: &ControlIn) -> Option<(Source, Did)> {
    let [status, number, value] = m.bytes;
    let (sends, did) = match status & 0xf0 {
        0xb0 => (Sends::Cc(number), Did::At(value as f64 / 127.0)),
        0xe0 => (Sends::Bend, Did::At(((value as u16) << 7 | number as u16) as f64 / 16383.0)),
        0x90 if value > 0 => (Sends::Note(number), Did::Struck),
        0x80 | 0x90 => (Sends::Note(number), Did::LetGo),
        _ => return None,
    };
    Some((Source { sends, channel: m.ch + 1 }, did))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Did {
    At(f64),
    Struck,
    LetGo,
}

impl App {
    fn controllers_dir(&self) -> PathBuf {
        self.config_dir().join("controllers")
    }

    /// Reads the drawings, one a file.
    pub(crate) fn load_controllers(&mut self) {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(self.controllers_dir())
            .map(|dir| dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml")).collect())
            .unwrap_or_default();
        paths.sort();
        for path in paths {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let (mut drawing, problems) = Drawing::read(&text);
            let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            self.controllers.problems.extend(problems.iter().map(|p| format!("controllers/{file}: {p}")));
            if drawing.pieces.is_empty() {
                continue;
            }
            if drawing.name.is_empty() {
                drawing.name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            }
            drawing.name = self.controllers.free_name(&drawing.name);
            self.controllers.list.push(Kept { written: drawing.write(), drawing, path: Some(path) });
        }
    }

    /// Writes the drawing `n` where it changed; one without controls is not kept.
    fn keep_controller(&mut self, n: usize) {
        let dir = self.controllers_dir();
        let kept = &mut self.controllers.list[n];
        let text = kept.drawing.write();
        if kept.written == text {
            return;
        }
        let done = match (&kept.path, kept.drawing.pieces.is_empty()) {
            (None, true) => return,
            (Some(path), true) => {
                kept.written.clear();
                std::fs::remove_file(path)
            }
            (path, false) => {
                let path = path.clone().unwrap_or_else(|| free_file(&dir, &file_name(&kept.drawing.name)));
                let done = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, &text));
                (kept.path, kept.written) = (Some(path), text);
                done
            }
        };
        if let Err(e) = done {
            self.message = format!("the drawing of the controller could not be written: {e}");
        }
    }

    // ---------- which one is shown ----------

    /// Whether the window is shown.
    pub fn controller_shown(&self) -> bool {
        self.panel_shown(Lower::Controller)
    }

    fn is_connected(&self, port: &str) -> bool {
        !port.is_empty() && self.engine.midi_ports().inputs.iter().any(|p| p == port)
    }

    /// The one shown: the one chosen, else the first connected, else the first.
    fn shown_controller(&self) -> Option<usize> {
        let c = &self.controllers;
        let connected = || c.list.iter().position(|k| self.is_connected(&k.drawing.port));
        c.chosen.as_deref().and_then(|name| c.named(name)).or_else(connected).or((!c.list.is_empty()).then_some(0))
    }

    /// The drawing shown; one is begun when there is none.
    fn drawing(&self) -> &Drawing {
        const NONE: &Drawing = &Drawing { name: String::new(), port: String::new(), pieces: Vec::new() };
        self.shown_controller().map_or(NONE, |n| &self.controllers.list[n].drawing)
    }

    /// Changes the drawing shown, and how it is laid out; nothing while it is not.
    fn lay<R: Default>(&mut self, change: impl FnOnce(&mut Drawing, &mut Laying) -> R) -> R {
        let Some(n) = self.shown_controller() else { return R::default() };
        let c = &mut self.controllers;
        let Some(laying) = &mut c.laying else { return R::default() };
        let done = change(&mut c.list[n].drawing, laying);
        self.keep_controller(n);
        done
    }

    fn choose_controller(&mut self, name: &str) {
        if self.controllers.named(name).is_none() {
            return self.message = format!("there is no controller \"{name}\"");
        }
        self.leave_controller();
        self.controllers.chosen = Some(name.into());
    }

    /// A new one, laid out from nothing.
    fn new_controller(&mut self) {
        self.leave_controller();
        let name = self.controllers.free_name(UNNAMED);
        let drawing = Drawing { name: name.clone(), ..Drawing::default() };
        self.controllers.list.push(Kept { written: String::new(), drawing, path: None });
        self.controllers.chosen = Some(name);
        self.controllers.laying = Some(Laying::default());
    }

    /// What belongs to the one shown ends: another is, or none.
    fn leave_controller(&mut self) {
        self.let_go_of_control();
        let c = &mut self.controllers;
        (c.laying, c.waits, c.hot, c.octave, c.over) = (None, None, None, 0, None);
        c.down.clear();
        c.lit.clear();
        c.list.retain(|k| !k.drawing.pieces.is_empty());
    }

    /// Every frame, before MIDI is read: what is closed or gone is let go.
    pub(crate) fn follow_controller(&mut self) {
        #[cfg(target_os = "macos")]
        self.take_chosen_drawings();
        if !self.controller_shown() {
            if self.controllers.laying.is_some() || self.controllers.waits.is_some() || self.controllers.over.is_some() {
                self.leave_controller();
            }
            self.controllers.keys = false;
            return;
        }
        if self.controllers.list.is_empty() {
            self.new_controller();
        }
        if self.controllers.hot.is_some_and(|(_, at)| self.window_time - at > HOT) {
            self.controllers.hot = None;
        }
    }

    // ---------- hearing it ----------

    /// How the control writes its steps where a drawing has it turn on and on: the first way
    /// there is, which what it sends puts right (`Steps::read`).
    pub(crate) fn drawn_steps(&self, (control, channel, port): &Tied) -> Option<Steps> {
        let source = Source::of(*control, *channel);
        let of = self.controllers.list.iter().filter(|k| k.drawing.port == *port);
        of.flat_map(|k| &k.drawing.pieces).any(|p| p.steps && p.sends == Some(source)).then_some(Steps::Around64)
    }

    /// How it does by its ties, or by its drawing.
    pub(crate) fn sends_steps(&self, source: &Tied) -> Option<Steps> {
        self.ties_heard(source).iter().find_map(|(_, t)| t.steps).or_else(|| self.drawn_steps(source))
    }

    /// The panel hears `m`, while it is shown; whether nothing else is to.
    pub(crate) fn controller_hears(&mut self, m: &ControlIn, now: f64) -> bool {
        // What it plays itself comes back on Moody's own port.
        if !self.controller_shown() || m.port == moody_model::TRACKPAD_PORT {
            return false;
        }
        let Some((source, did)) = source_of(m) else { return false };
        if self.controllers.laying.is_some() {
            self.hears_laying(m, source, did);
            return true;
        }
        if m.port != self.drawing().port {
            return false;
        }
        self.show_done(m, source, did, now);
        if did != Did::LetGo
            && let Some(waits) = &mut self.controllers.waits
            && waits.source != source
            && source.control().is_some()
        {
            // Another one touched while one waits: that is the one meant.
            let found = self.drawing().find(source).filter(|n| self.drawing().pieces[*n].kind != Kind::Keys);
            if found.is_some() || self.drawing().pressed(source).is_some() {
                self.wait_for_value(source, self.controllers.waits.as_ref().is_some_and(|w| w.on));
            }
        }
        false
    }

    /// Where the real one is now, for the drawing.
    fn show_done(&mut self, m: &ControlIn, source: Source, did: Did, now: f64) {
        let steps = self.tied(source).is_some_and(|t| self.sends_steps(&t).is_some());
        let c = &mut self.controllers;
        match did {
            Did::At(_) if steps => c.hot = Some((source, now)),
            Did::At(at) => {
                c.stands.insert((m.port.clone(), source), at);
                c.hot = Some((source, now));
            }
            Did::Struck => {
                c.down.insert(source);
                self.follow_octave(source);
            }
            Did::LetGo => _ = c.down.remove(&source),
        }
    }

    /// A note outside the keys drawn: the octave buttons moved them, and the drawing follows.
    fn follow_octave(&mut self, source: Source) {
        let drawing = self.drawing();
        let Sends::Note(note) = source.sends else { return };
        if drawing.pieces.iter().any(|p| p.kind != Kind::Keys && p.is(source)) || drawing.pressed(source).is_some() {
            return;
        }
        let keys = drawing.pieces.iter().find(|p| p.kind == Kind::Keys);
        let Some((Source { sends: Sends::Note(low), channel }, keys)) = keys.and_then(|p| Some((p.sends?, p.keys as i32))) else {
            return;
        };
        let (note, low) = (note as i32, low as i32);
        if channel != source.channel {
            return;
        }
        let mut octave = self.controllers.octave;
        while note < low + octave {
            octave -= 12;
        }
        while note >= low + octave + keys.max(12) {
            octave += 12;
        }
        self.controllers.octave = octave;
    }

    /// Heard while the drawing is laid out: it is drawn, or chosen where it is drawn.
    fn hears_laying(&mut self, m: &ControlIn, source: Source, did: Did) {
        if did == Did::LetGo {
            return;
        }
        let Some(n) = self.shown_controller() else { return };
        // The hand went from the real one to the keyboard: ⏎ is the window's without a click in it.
        self.controllers.keys = true;
        let port = self.controllers.list[n].drawing.port.clone();
        if port != m.port {
            // One drawn from another input that is still there is another controller.
            if self.is_connected(&port) {
                self.message = format!("That is {}. This is the drawing of {port}", m.port);
                return;
            }
            let drawing = &self.controllers.list[n].drawing;
            let unnamed = port.is_empty() && drawing.name.starts_with(UNNAMED);
            let name = if unnamed { self.controllers.free_name(&m.port) } else { drawing.name.clone() };
            let drawing = &mut self.controllers.list[n].drawing;
            (drawing.port, drawing.name) = (m.port.clone(), name.clone());
            self.controllers.chosen = Some(name);
        }
        if let Did::At(at) = did {
            self.controllers.stands.insert((m.port.clone(), source), at);
        }
        let sent = matches!(source.sends, Sends::Cc(_)).then_some(m.bytes[2]);
        if let Some(said) = self.lay(|drawing, laying| {
            let new = drawing.find(source).is_none();
            let said = drawing.touch(laying, source);
            if new {
                laying.telling = sent.map(|_| (source, Vec::new()));
            }
            // What it sends first tells whether it has ends.
            sent.and_then(|v| drawing.tell(laying, source, v)).or(said)
        }) {
            self.message = said;
        }
    }

    // ---------- its controls as the ties name them ----------

    fn tied(&self, source: Source) -> Option<Tied> {
        Some((source.control()?, source.channel, self.drawing().port.clone()))
    }

    /// Where the real control stands; none while it is away, has not been touched yet, or has
    /// no place of its own.
    pub(crate) fn control_stands(&self, tied: &Tied) -> Option<f64> {
        let (control, channel, port) = tied;
        if !self.is_connected(port) || self.sends_steps(tied).is_some() {
            return None;
        }
        let source = Source::of(*control, *channel);
        self.controllers.stands.get(&(port.clone(), source)).copied()
    }

    // ---------- tying ----------

    /// The control that waits for a value to be pressed.
    pub(crate) fn controller_waits(&self) -> Option<Tied> {
        self.tied(self.controllers.waits.as_ref()?.source)
    }

    /// `source` waits for a value; with `on`, the next knob after it too.
    fn wait_for_value(&mut self, source: Source, on: bool) {
        self.stop_learning();
        self.controllers.waits = Some(Waiting { source, on });
        self.message = format!("{} waits: press a setting in an effect’s window; Escape stops", source.text());
    }

    pub(crate) fn stop_waiting(&mut self) -> bool {
        let stopped = self.controllers.waits.take().is_some();
        if stopped {
            self.message.clear();
        }
        stopped
    }

    /// Whether `source` is struck, not turned: a pad, a button, a knob's press.
    fn is_struck(&self, source: Source) -> bool {
        let drawing = self.drawing();
        drawing.pressed(source).is_some() || drawing.find(source).is_some_and(|n| !drawing.pieces[n].kind.turns())
    }

    /// The binding that runs an action where `source` plays no value of the project.
    fn action_drawn(&self, source: Source) -> Option<&crate::midikeys::MidiBind> {
        let tied = self.tied(source)?;
        self.switch_of(&tied).filter(|_| self.ties_heard(&tied).is_empty())
    }

    /// *Run an action…*: the palette asks what the pad that waits does.
    fn ask_action(&mut self) {
        let Some((control, channel, port)) = self.controller_waits() else { return };
        self.stop_waiting();
        self.open_palette_for(Trigger {
            message: Message::of(control),
            input: Some(port),
            channel: Some(channel),
            on: On::Press,
        });
    }

    /// *Tie knobs*: the first knob that plays nothing waits, and once it has a value the next;
    /// pressed again it stops.
    fn tie_knobs(&mut self) {
        if self.controllers.waits.as_ref().is_some_and(|w| w.on) {
            self.stop_waiting();
            return;
        }
        match self.next_free(None) {
            Some(source) => self.wait_for_value(source, true),
            None if self.drawing().pieces.iter().any(|p| p.kind == Kind::Knob) => {
                self.message = "Every knob plays something already".into()
            }
            None => self.message = "There is no knob in this drawing: press a control’s name to tie it".into(),
        }
    }

    /// The first control that plays nothing after `after`, of its kind, or the first knob: from
    /// left to right, row by row.
    fn next_free(&self, after: Option<Source>) -> Option<Source> {
        let drawing = self.drawing();
        let order = drawing.in_order();
        let from = after.and_then(|a| drawing.find(a));
        let kind = from.map_or(Kind::Knob, |n| drawing.pieces[n].kind);
        let skip = from.and_then(|n| order.iter().position(|o| *o == n)).map_or(0, |at| at + 1);
        let mut free = order.into_iter().skip(skip).map(|n| &drawing.pieces[n]).filter(|p| p.kind == kind);
        free.find_map(|p| p.sends.filter(|s| self.tied(*s).is_some_and(|t| self.ties_heard(&t).is_empty())))
    }

    /// `source` got the value it waited for, or its name was dropped on one: `said` of it, and
    /// the next that waits.
    pub(crate) fn controller_tied(&mut self, (control, channel, _): &Tied, said: String) {
        let source = Source::of(*control, *channel);
        let on = self.controllers.waits.take().is_some_and(|w| w.on);
        self.controllers.hot = Some((source, self.window_time));
        let next = on.then(|| self.next_free(Some(source))).flatten();
        self.message = match next {
            Some(next) => format!("{said}. {} waits", next.text()),
            None => said,
        };
        self.controllers.waits = next.map(|source| Waiting { source, on });
    }

    /// Whether anything is lit in the effects' windows from here.
    pub(crate) fn controller_lights(&self) -> bool {
        !self.controllers.lit.is_empty()
    }

    /// Whether one of `keys` of `fx` is.
    pub(crate) fn lit_by_control(&self, fx: FxId, keys: &[&str]) -> bool {
        self.controllers.lit.iter().any(|(f, key)| *f == fx && keys.contains(&key.as_str()))
    }

    // ---------- played on the screen ----------

    /// `source` did `heard` on the screen, for its ties.
    fn screen_plays(&mut self, source: Source, heard: Heard) {
        if let Some(tied) = self.tied(source) {
            self.control_does(tied, heard, self.window_time);
        }
    }

    /// Whether `source` plays a value or runs an action, or would be learnt.
    fn is_taken(&self, source: Source) -> bool {
        self.learning() || self.tied(source).is_some_and(|t| !self.ties_heard(&t).is_empty() || self.runs_action(&t))
    }

    /// Plays `bytes` on the armed track that hears the controller, as the real one would;
    /// whether there is one.
    fn play_armed(&mut self, bytes: [u8; 3]) -> bool {
        let port = self.drawing().port.clone();
        let armed = self.armed_midi();
        let hears = armed.iter().find(|(_, from)| from.port.as_ref().is_none_or(|p| *p == port)).or(armed.first());
        let Some((track, _)) = hears else {
            self.message = "Arm a track that takes MIDI to hear it".into();
            return false;
        };
        self.controllers.plays = Some(*track);
        self.mixer.piano_face = None;
        self.play_own_port(bytes)
    }

    // ---------- commands and menus ----------

    pub(crate) fn controller_command(&mut self, id: &str, args: &Value) {
        let given = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_string();
        match id {
            CHOOSE => self.choose_controller(&given("name")),
            NEW => {
                self.new_controller();
                self.open_task(Lower::Controller);
            }
            RENAME => self.rename_controller(&given("name")),
            SAVE => self.save_controller(&given("path")),
            OPEN => self.open_controller(&given("path")),
            TIE => {
                let source = Control::parse(&given("control")).map(|control| {
                    let channel = args.get("channel").and_then(Value::as_f64).unwrap_or(1.0).clamp(1.0, 16.0) as u8;
                    Source::of(control, channel)
                });
                match source.filter(|s| self.drawing().find(*s).is_some() || self.drawing().pressed(*s).is_some()) {
                    Some(source) if self.controller_shown() => self.wait_for_value(source, false),
                    _ => self.message = "that control is not in the controller’s window".into(),
                }
            }
            _ => {}
        }
    }

    fn rename_controller(&mut self, name: &str) {
        let Some(n) = self.shown_controller() else { return self.message = "there is no controller drawn yet".into() };
        if name.is_empty() {
            return self.message = "a controller needs a name".into();
        }
        if self.controllers.named(name).is_some_and(|at| at != n) {
            return self.message = format!("there is a controller called {name} already");
        }
        self.controllers.list[n].drawing.name = name.into();
        self.controllers.chosen = Some(name.into());
        self.keep_controller(n);
    }

    fn save_controller(&mut self, path: &str) {
        if self.drawing().pieces.is_empty() {
            return self.message = "there is nothing drawn yet to save".into();
        }
        let name = file_name(&self.drawing().name);
        if path.is_empty() {
            #[cfg(target_os = "macos")]
            if self.finder
                && let Some(ctx) = self.projects.ctx.clone()
                && crate::picker::choose_place(
                    &ctx,
                    "Where is the drawing to be saved? Another computer opens it from there",
                    "Save",
                    &name,
                    &std::env::home_dir().unwrap_or_default(),
                    self.controllers.saved.clone(),
                )
            {
                return;
            }
            return self.message = format!("say where: controller.save with a path, such as {name} in a folder of yours");
        }
        self.message = match std::fs::write(path, self.drawing().write()) {
            Ok(()) => format!("Saved the drawing: {path}"),
            Err(e) => format!("{path}: {e}"),
        };
    }

    fn open_controller(&mut self, path: &str) {
        if path.is_empty() {
            #[cfg(target_os = "macos")]
            if self.finder
                && let Some(ctx) = self.projects.ctx.clone()
                && crate::picker::choose_files(
                    &ctx,
                    "Choose the drawing of a controller, saved from Moody",
                    "Open",
                    &["toml"],
                    self.controllers.opened.clone(),
                )
            {
                return;
            }
            return self.message = "say which file: controller.open with its path".into();
        }
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => return self.message = format!("{path}: {e}"),
        };
        let (mut drawing, problems) = Drawing::read(&text);
        if drawing.pieces.is_empty() {
            let why = problems.first().map_or("there is no controller drawn in it".to_string(), |p| p.clone());
            return self.message = format!("{path}: {why}");
        }
        self.leave_controller();
        if drawing.name.is_empty() {
            drawing.name = Path::new(path).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        }
        drawing.name = self.controllers.free_name(&drawing.name);
        let name = drawing.name.clone();
        self.controllers.list.push(Kept { written: String::new(), drawing, path: None });
        self.controllers.chosen = Some(name.clone());
        self.message = match problems.len() {
            0 => format!("Opened {name}"),
            n => format!("Opened {name}; {n} of its controls could not be used, the first at {}", problems[0]),
        };
        self.keep_controller(self.controllers.list.len() - 1);
        self.open_task(Lower::Controller);
    }

    /// What the choosers gave since the last frame.
    #[cfg(target_os = "macos")]
    fn take_chosen_drawings(&mut self) {
        let opened = std::mem::take(&mut *self.controllers.opened.borrow_mut());
        for path in opened {
            self.open_controller(&path.to_string_lossy());
        }
        let saved = self.controllers.saved.borrow_mut().take();
        if let Some(path) = saved {
            let path = if path.extension().is_none() { path.with_extension("toml") } else { path };
            self.save_controller(&path.to_string_lossy());
        }
    }

    /// What the palette offers for a controller an action asks for.
    pub(crate) fn drawn_choices(&self, id: &str, param: &str) -> Option<Vec<Choice>> {
        let line = |k: &Kept| {
            let note = if self.is_connected(&k.drawing.port) { "connected" } else { "" };
            Choice::new(k.drawing.name.clone(), k.drawing.name.clone()).noted(note)
        };
        ((id, param) == (CHOOSE, "name")).then(|| self.controllers.list.iter().map(line).collect())
    }

    /// The menu under the controller's name: those drawn, a new one, and files.
    pub(crate) fn controller_lines(&self) -> Vec<(MenuItem, Value)> {
        let action = |id, title: String, args| (MenuItem::Action { id, title, shortcut: None, enabled: true }, args);
        let shown = self.shown_controller();
        let mut lines: Vec<_> = (self.controllers.list.iter().enumerate())
            .map(|(n, k)| {
                let name = &k.drawing.name;
                let title = if shown == Some(n) { format!("✓ {name}") } else { name.clone() };
                action(CHOOSE, title, json!({ "name": name }))
            })
            .collect();
        lines.push(action(NEW, "A new controller…".into(), Value::Null));
        lines.push((MenuItem::Separator, Value::Null));
        lines.push(action(RENAME, "Rename…".into(), Value::Null));
        lines.push(action(SAVE, "Save as a file…".into(), Value::Null));
        lines.push(action(OPEN, "Open a file…".into(), Value::Null));
        lines
    }

    /// The menu of a control that plays several values: a line each, and one more.
    pub(crate) fn control_lines(&self, source: Source) -> Vec<(MenuItem, Value)> {
        let action = |id, title: String, args| (MenuItem::Action { id, title, shortcut: None, enabled: true }, args);
        let Some(tied) = self.tied(source) else { return Vec::new() };
        let ties = self.ties_heard(&tied);
        let mut lines: Vec<_> = (ties.iter())
            .map(|(fx, tie)| {
                let effect = crate::mixer::fx_title(self, *fx).unwrap_or_default();
                let title = format!("{effect}: {}…", self.tied_title(*fx, &tie.key, tie.with.is_some()));
                action(crate::mixer::TIE_PANEL, title, json!({ "fx": fx.to_string(), "key": tie.key }))
            })
            .collect();
        lines.push((MenuItem::Separator, Value::Null));
        let args = json!({ "control": tied.0.text().to_lowercase(), "channel": source.channel });
        lines.push(action(TIE, "Play another setting too…".into(), args));
        lines
    }

    pub(crate) fn control_heading(&self, source: Source) -> String {
        source.text()
    }
}

/// `name` in `dir`, or with a number where there is such a file already.
fn free_file(dir: &Path, name: &str) -> PathBuf {
    let stem = name.trim_end_matches(".toml");
    let numbered = (2..).map(|n| dir.join(format!("{stem} {n}.toml")));
    std::iter::once(dir.join(name)).chain(numbered).find(|p| !p.exists()).unwrap_or_else(|| dir.join(name))
}

/// Whether nothing is chosen, asked for or typed that a key would act on.
fn idle(laying: &Laying) -> bool {
    laying.chosen.is_empty() && laying.asking == Asking::Nothing
}

/// The keys of a drawing as they sound now, the lowest first.
fn keys_from(piece: &Piece, octave: i32) -> u8 {
    match piece.sends {
        Some(Source { sends: Sends::Note(low), .. }) => (low as i32 + octave).clamp(0, 127) as u8,
        _ => 0,
    }
}
