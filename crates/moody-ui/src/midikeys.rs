//! Actions run by MIDI: a footswitch that records, a pad that goes to the next section, a
//! program change that chooses an arrangement. They are lines of the keymap file, beside the
//! keys and as much this computer's:
//!
//! ```toml
//! [[midi]]
//! message = "cc 64"
//! action = "transport.toggle_record"
//! input = "MiniLab mkII"
//! channel = 1
//! on = "press"
//! ```
//!
//! **A tap runs its action once.** A note is pressed when it is struck and released when it is
//! let go; a controller is pressed when it comes to 64 or more and released when it goes under
//! it, so a pedal's way down or a knob's turn is one press. A switch that sends 127 at each tap
//! and nothing between is pressed by each. One that stays down until the next tap sends 127 and
//! 0 in turn: `on = "both"` runs the action at each. A program change has no release.
//!
//! **One binding answers**: the one that names the input before one that does not, then the one
//! that names the channel. A control that plays a value of the open project (`mixer/ties.rs`)
//! plays that and runs nothing. What is bound is kept from the armed tracks, so that a
//! footswitch is neither heard nor recorded; everything else reaches them as before. While a
//! value is learnt or a controller is laid out, no action runs.

use crate::app::App;
use crate::keymap::{Check, read_args};
use crate::mixer::Heard;
use moody_engine::{TakenKind, TakenMidi, TakenPort};
use moody_model::TRACKPAD_PORT;
use moody_model::board::Control;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use toml_edit::{ArrayOfTables, Item, Table};

/// From here on a controller is down.
const DOWN: u8 = 64;
/// The same value of a controller again within this many seconds is the same tap, sent twice.
const TWICE: f64 = 0.1;

/// What a binding listens to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Message {
    Cc(u8),
    Note(u8),
    Program(u8),
}

impl Message {
    pub fn of(control: Control) -> Self {
        match control {
            Control::Cc(n) => Self::Cc(n),
            Control::Note(n) => Self::Note(n),
        }
    }

    /// "CC 64", "Note 36", "Program 5".
    pub fn text(self) -> String {
        match self {
            Self::Cc(n) => Control::Cc(n).text(),
            Self::Note(n) => Control::Note(n).text(),
            Self::Program(n) => format!("Program {n}"),
        }
    }

    /// Reads "cc 64", "note 36" or "program 5".
    pub fn parse(text: &str) -> Option<Self> {
        if let Some(control) = Control::parse(text) {
            return Some(Self::of(control));
        }
        let (kind, n) = text.trim().split_once(' ')?;
        let n = n.trim().parse().ok().filter(|n| *n < 128)?;
        kind.eq_ignore_ascii_case("program").then_some(Self::Program(n))
    }
}

/// Which way a control goes for the action to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum On {
    Press,
    Release,
    Both,
}

impl On {
    pub const ALL: [Self; 3] = [Self::Press, Self::Release, Self::Both];

    /// As the file has it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Press => "press",
            Self::Release => "release",
            Self::Both => "both",
        }
    }

    pub fn meets(self, other: Self) -> bool {
        self == other || self == Self::Both || other == Self::Both
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Trigger {
    pub message: Message,
    /// None is any but Moody's own.
    pub input: Option<String>,
    /// From 1; none is any.
    pub channel: Option<u8>,
    pub on: On,
}

/// A message as it came: what, its channel from 1, its input.
pub(crate) type Came<'a> = (Message, u8, &'a str);

impl Trigger {
    /// The trigger of a `[[midi]]`, when it can be read.
    pub fn of(table: &Table) -> Option<Self> {
        read(table, &|_, _| Ok(())).ok().map(|bind| bind.trigger)
    }

    pub fn hears(&self, (message, channel, input): Came) -> bool {
        self.message == message
            && self.channel.is_none_or(|c| c == channel)
            && self.input.as_deref().map_or(input != TRACKPAD_PORT, |i| i == input)
    }

    /// The more it names, the sooner it answers.
    pub fn names(&self) -> (bool, bool) {
        (self.input.is_some(), self.channel.is_some())
    }

    /// What the engine keeps from the tracks for it.
    pub fn taken(&self) -> TakenMidi {
        TakenMidi {
            port: self.input.clone().map_or(TakenPort::Real, TakenPort::Named),
            ch: self.channel.map(|c| c - 1),
            what: match self.message {
                Message::Cc(n) => TakenKind::Cc(n),
                Message::Note(n) => TakenKind::Note(n),
                Message::Program(n) => TakenKind::Program(n),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MidiBind {
    pub trigger: Trigger,
    pub action: String,
    pub args: Value,
}

/// One `[[midi]]` of the file.
fn read(table: &Table, check: Check) -> Result<MidiBind, String> {
    const PARTS: [&str; 6] = ["message", "input", "channel", "on", "action", "args"];
    if let Some((unknown, _)) = table.iter().find(|(name, _)| !PARTS.contains(name)) {
        return Err(format!("\"{unknown}\" is not part of a MIDI binding ({})", PARTS.join(", ")));
    }
    let text = |name: &str| match table.get(name) {
        Some(item) => item.as_str().map(Some).ok_or(format!("{name} must be text")),
        None => Ok(None),
    };
    let message = Message::parse(text("message")?.ok_or("there is no message")?)
        .ok_or("a message is \"cc 64\", \"note 36\" or \"program 5\", its number 0 to 127")?;
    let channel = match table.get("channel") {
        Some(item) => {
            let channel = item.as_integer().and_then(|n| u8::try_from(n).ok()).filter(|n| (1..=16).contains(n));
            Some(channel.ok_or("channel must be 1 to 16")?)
        }
        None => None,
    };
    let on = match text("on")? {
        None | Some("press") => On::Press,
        Some("release") => On::Release,
        Some("both") => On::Both,
        Some(other) => return Err(format!("on is press, release or both, not \"{other}\"")),
    };
    if matches!(message, Message::Program(_)) && on != On::Press {
        return Err("a program change is only pressed: it has no release".into());
    }
    let action = text("action")?.ok_or("there is no action")?.to_string();
    if action == crate::commands::GLIDE {
        return Err(format!("{action} goes on while a key is held, which MIDI cannot do"));
    }
    let args = read_args(table)?;
    check(&action, &args)?;
    let input = text("input")?.filter(|i| !i.trim().is_empty()).map(str::to_string);
    Ok(MidiBind { trigger: Trigger { message, input, channel, on }, action, args })
}

/// Reads every `[[midi]]` into `binds`, and what could not be used into `problems`.
pub(crate) fn read_all(tables: &ArrayOfTables, check: Check, binds: &mut Vec<MidiBind>, problems: &mut Vec<String>) {
    for (n, table) in tables.iter().enumerate() {
        let said = table.get("message").and_then(Item::as_str).unwrap_or("no message");
        let mut problem = |why: String| problems.push(format!("midi {} ({said}): {why}", n + 1));
        match read(table, check) {
            Ok(bind) => {
                let t = &bind.trigger;
                let same = |b: &&MidiBind| {
                    let o = &b.trigger;
                    (o.message, &o.input, o.channel) == (t.message, &t.input, t.channel) && o.on.meets(t.on)
                };
                match binds.iter().find(same) {
                    Some(first) => problem(format!("the message is bound twice; it stays {}", first.action)),
                    None => binds.push(bind),
                }
            }
            Err(why) => problem(why),
        }
    }
}

/// How a control was moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Moved {
    /// The way it went.
    pub on: On,
    /// Where it was is not known: for a switch that stays down either way is a tap.
    first: bool,
}

/// Where the controllers of the bindings stand.
#[derive(Default)]
struct Stands(HashMap<(String, u8, u8), (u8, f64)>);

impl Stands {
    /// Controller `cc` of `channel` and `input` comes to `value` at `now`: whether it is
    /// pressed or released by it.
    fn moved(&mut self, (cc, channel, input): (u8, u8, &str), value: u8, now: f64) -> Option<Moved> {
        let was = self.0.insert((input.to_string(), channel, cc), (value, now));
        let down = value >= DOWN;
        let on = if down { On::Press } else { On::Release };
        match was {
            None => Some(Moved { on, first: true }),
            Some((was, _)) if (was >= DOWN) != down => Some(Moved { on, first: false }),
            Some((was, at)) if down && was == value && now - at > TWICE => Some(Moved { on, first: false }),
            Some(_) => None,
        }
    }
}

/// The actions MIDI asked for.
#[derive(Default)]
pub(crate) struct MidiActions {
    stands: Stands,
    /// Run with the next frame's keys.
    asked: Vec<(String, Value)>,
    /// Whether a message wakes the window.
    wakes: bool,
    /// Where what is bound came from last: its input and channel.
    pub last: HashMap<Message, (String, u8)>,
    /// The binding whose menu is open (`switches.rs`).
    pub menu: Option<MidiBind>,
}

impl MidiActions {
    /// Whether `came`, doing `heard`, is a press or a release.
    pub fn moved(&mut self, came: Came, heard: Heard, now: f64) -> Option<Moved> {
        let value = match heard {
            Heard::Sent(value) => Some(value),
            Heard::Turned(at) => Some((at * 127.0).round() as u8),
            Heard::Struck | Heard::LetGo => None,
        };
        match (came.0, value) {
            (Message::Cc(cc), Some(value)) => self.stands.moved((cc, came.1, came.2), value, now),
            _ => Some(Moved { on: if heard == Heard::LetGo { On::Release } else { On::Press }, first: false }),
        }
    }
}

impl App {
    /// The binding that answers `came`, going `moved`.
    fn action_of(&self, came: Came, moved: Moved) -> Option<&crate::midikeys::MidiBind> {
        let heard = self.keymap.midi.iter().filter(|b| b.trigger.hears(came));
        // The release of one whose press was not seen (learnt, or held as Moody started).
        let goes = |on: On| on == On::Both || on == moved.on && !(moved.first && moved.on == On::Release);
        // Which names the most is chosen before which way it goes: an input's own switch
        // that acts on its release does not also run what every input's press does.
        let most = heard.clone().map(|b| b.trigger.names()).max()?;
        heard.filter(|b| b.trigger.names() == most).find(|b| goes(b.trigger.on))
    }

    /// Whether `control` on its channel of its input runs an action.
    pub(crate) fn runs_action(&self, (control, channel, input): &crate::mixer::Source) -> bool {
        self.keymap.midi.iter().any(|b| b.trigger.hears((Message::of(*control), *channel, input)))
    }

    /// `came` did `heard`: what is bound to it runs with the next frame's keys.
    pub(crate) fn action_heard(&mut self, came: Came, heard: Heard, now: f64) {
        if !self.keymap.midi.iter().any(|b| b.trigger.hears(came)) {
            return;
        }
        self.midi_actions.last.insert(came.0, (came.2.to_string(), came.1));
        if let Some(bind) = self.midi_actions.moved(came, heard, now).and_then(|moved| self.action_of(came, moved)) {
            let asked = (bind.action.clone(), bind.args.clone());
            self.midi_actions.asked.push(asked);
        }
    }

    /// Runs what MIDI asked for since the last frame. A dialog or a field with the keys does
    /// not stop it: whoever steps on a switch has their hands elsewhere.
    pub(crate) fn run_midi_actions(&mut self) {
        for (id, args) in std::mem::take(&mut self.midi_actions.asked) {
            let Some(args) = self.complete_args(&id, args) else { continue };
            match self.range_key_refused(&id) {
                Some(why) => self.message = why,
                None => self.run_command(&id, args),
            }
        }
    }

    /// While messages are bound, one that comes in wakes the window, which otherwise comes
    /// round four times a second, and less behind another app; and what was asked for runs at once.
    pub(crate) fn wake_for_actions(&mut self, ctx: &eframe::egui::Context, bound: bool) {
        if bound != self.midi_actions.wakes {
            self.midi_actions.wakes = bound;
            let ctx = ctx.clone();
            let waker: moody_engine::MidiWaker = Arc::new(move || ctx.request_repaint());
            self.engine.set_midi_waker(bound.then_some(waker));
        }
        if !self.midi_actions.asked.is_empty() {
            ctx.request_repaint();
        } else if bound && self.engine.midi_stirred() {
            // It comes through the audio thread, a buffer later.
            ctx.request_repaint_after(Duration::from_millis(5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_text(text: &str) -> (Vec<MidiBind>, Vec<String>) {
        let doc = text.parse::<toml_edit::DocumentMut>().unwrap();
        let known = |action: &str, args: &Value| match action {
            "cursor.move_by_bars" if args.get("bars").is_none() => Err("bars is needed".to_string()),
            "transport.toggle_record" | "cursor.move_by_bars" | "cursor.glide" => Ok(()),
            _ => Err(format!("there is no action \"{action}\"")),
        };
        let (mut binds, mut problems) = (Vec::new(), Vec::new());
        read_all(doc["midi"].as_array_of_tables().unwrap(), &known, &mut binds, &mut problems);
        (binds, problems)
    }

    #[test]
    fn a_binding_names_its_message_and_may_name_its_input_and_channel() {
        let (binds, problems) = read_text(
            "[[midi]]\nmessage = \"CC 64\"\naction = \"transport.toggle_record\"\n\n\
             [[midi]]\nmessage = \"program 5\"\ninput = \"Helix\"\nchannel = 2\naction = \"cursor.move_by_bars\"\nargs = { bars = 4 }\n",
        );
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(binds[0].trigger, Trigger { message: Message::Cc(64), input: None, channel: None, on: On::Press });
        assert!(binds[0].trigger.hears((Message::Cc(64), 7, "Any")) && !binds[0].trigger.hears((Message::Note(64), 7, "Any")));
        assert!(!binds[0].trigger.hears((Message::Cc(64), 1, TRACKPAD_PORT)), "Moody's own port is not a footswitch");
        assert!(
            binds[1].trigger.hears((Message::Program(5), 2, "Helix"))
                && !binds[1].trigger.hears((Message::Program(5), 1, "Helix"))
        );
        assert_eq!(binds[1].args["bars"], 4);
    }

    #[test]
    fn what_cannot_be_used_is_reported_by_its_place_and_message() {
        let record = "action = \"transport.toggle_record\"";
        let (binds, problems) = read_text(&format!(
            "[[midi]]\nmessage = \"cc 200\"\n{record}\n[[midi]]\nmessage = \"cc 1\"\nchannel = 17\n{record}\n\
             [[midi]]\nmessage = \"program 1\"\non = \"release\"\n{record}\n[[midi]]\nmessage = \"cc 2\"\naction = \"cursor.move_by_bars\"\n\
             [[midi]]\nmessage = \"cc 3\"\non = \"both\"\n{record}\n[[midi]]\nmessage = \"cc 3\"\n{record}\n\
             [[midi]]\nmessage = \"cc 4\"\naction = \"cursor.glide\"\n[[midi]]\nmessage = \"cc 5\"\nchanel = 1\n{record}\n"
        ));
        assert_eq!(binds.len(), 1);
        let expected = [
            "midi 1 (cc 200): a message is \"cc 64\", \"note 36\" or \"program 5\", its number 0 to 127",
            "midi 2 (cc 1): channel must be 1 to 16",
            "midi 3 (program 1): a program change is only pressed: it has no release",
            "midi 4 (cc 2): bars is needed",
            "midi 6 (cc 3): the message is bound twice; it stays transport.toggle_record",
            "midi 7 (cc 4): cursor.glide goes on while a key is held, which MIDI cannot do",
            "midi 8 (cc 5): \"chanel\" is not part of a MIDI binding (message, input, channel, on, action, args)",
        ];
        assert_eq!(problems, expected);
    }

    #[test]
    fn a_controller_is_pressed_once_a_tap() {
        let mut stands = Stands::default();
        let mut go = |value, now| stands.moved((64, 1, "Helix"), value, now).map(|m| (m.on, m.first));
        // A pedal's way down and up.
        assert_eq!(go(10, 0.0), Some((On::Release, true)));
        assert_eq!([go(63, 0.01), go(64, 0.02), go(90, 0.03), go(127, 0.04)], [None, Some((On::Press, false)), None, None]);
        assert_eq!([go(80, 1.0), go(20, 1.01), go(0, 1.02)], [None, Some((On::Release, false)), None]);
        // A switch that sends 127 alone: each is a press, but for one sent twice.
        assert_eq!([go(127, 2.0), go(127, 2.01), go(127, 3.0)], [Some((On::Press, false)), None, Some((On::Press, false))]);
    }
}
