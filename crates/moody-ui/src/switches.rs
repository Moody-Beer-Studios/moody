//! Binding a footswitch, a pad or a program change from the window (design page
//! `#midiactions`; what they then do is `midikeys.rs`). Where an action waits for its key, in
//! Settings › Keys and with ⌘B in the palette, a switch stepped on is taken as well. Its tag
//! stands beside the key; the tag's menu says when it runs, what it listens to, and takes it
//! off. A pad drawn in the controller's window is given its action by the palette.

use crate::app::App;
use crate::context::TICK;
use crate::keymap::{change_midi, plain, write_midi};
use crate::menu::MenuItem;
use crate::midikeys::{Came, Message, MidiBind, On, Trigger};
use crate::mixer::Heard;
use moody_core::Kind;
use moody_model::TRACKPAD_PORT;
use moody_model::board::Control;
use serde_json::{Value, json};

/// Changes how a `[[midi]]` listens, or takes it off: what its menu runs.
pub(crate) const SET: &str = "keymap.set_switch";

/// What came of a switch stepped on while an action waits.
pub(crate) enum Stepped {
    /// It runs something else already, which is said: stepped on again it moves.
    Asks(String),
    Bound(String),
    Failed(String),
}

impl On {
    /// "When pressed", as its menu has it.
    fn title(self) -> &'static str {
        match self {
            Self::Press => "When pressed",
            Self::Release => "When let go",
            Self::Both => "At each tap",
        }
    }
}

impl Trigger {
    /// What its tag says: "CC 64", "CC 66 each tap".
    pub fn tag(&self) -> String {
        let on = match self.on {
            On::Press => "",
            On::Release => " let go",
            On::Both => " each tap",
        };
        format!("{}{on}", self.message.text())
    }

    /// From where it is heard: "From MiniLab mkII, channel 1".
    fn from(&self) -> String {
        let input = self.input.as_deref().unwrap_or("any input");
        match (self.channel, self.input.is_some()) {
            (Some(channel), _) => format!("From {input}, channel {channel}"),
            (None, true) => format!("From {input}, any channel"),
            (None, false) => "From any input and channel".into(),
        }
    }
}

impl MidiBind {
    /// Whether it runs `action` with `args`.
    pub fn runs(&self, action: &str, args: &Value) -> bool {
        self.action == action && (self.args == *args || plain(&self.args) && plain(args))
    }
}

impl App {
    /// What `args` give the action `id`: "127", "4, Slow yes"; nothing where they give nothing.
    pub(crate) fn given_text(&self, id: &str, args: &Value) -> String {
        let params = self.params_of(id).unwrap_or_default();
        let one = params.len() == 1;
        let said = params.iter().filter_map(|p| {
            let value = args.get(p.name)?;
            Some(match (value, p.kind) {
                (Value::Bool(on), Kind::Bool) if !one => format!("{} {}", p.title(), if *on { "yes" } else { "no" }),
                (Value::Bool(on), _) => if *on { "yes" } else { "no" }.into(),
                (Value::String(text), _) => self.choice_title(id, p.name, args, text),
                // 127, whichever way the file has it.
                (value, _) => value.as_f64().map_or_else(|| value.to_string(), |n| n.to_string()),
            })
        });
        said.filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
    }

    /// What `bind` runs: "Record", "Set the tempo 127".
    pub(crate) fn runs_text(&self, action: &str, args: &Value) -> String {
        let given = self.given_text(action, args);
        let title = self.title_of(action);
        if given.is_empty() { title } else { format!("{title} {given}") }
    }

    // ---------- an action waits ----------

    /// Whether an action waits for its key or its switch.
    pub(crate) fn switch_waits(&self) -> bool {
        self.palette_binds() || self.settings_binds()
    }

    /// `came` did `heard` while an action waits: a press is its switch.
    pub(crate) fn switch_heard(&mut self, came: Came, heard: Heard, now: f64) {
        // Moody's own keys and pads on the screen are not a footswitch.
        if came.2 == TRACKPAD_PORT {
            return;
        }
        if self.midi_actions.moved(came, heard, now).is_some_and(|moved| moved.on == On::Press) {
            self.palette_steps(came);
            self.settings_steps(came);
        }
    }

    /// `came` is to run `action` with `args`. One that runs something else asks first, unless it
    /// `asked` already.
    pub(crate) fn bind_switch(&mut self, came: Came, action: &str, args: &Value, asked: bool) -> Stepped {
        let (message, channel, input) = came;
        let trigger = Trigger { message, input: Some(input.into()), channel: Some(channel), on: On::Press };
        // The new one names its input and channel: one that names less would no longer answer
        // there, whichever way it goes.
        let gone = |t: &Trigger| t.hears(came) && (t.on.meets(On::Press) || t.names() != (true, true));
        let other = self.keymap.midi.iter().find(|b| gone(&b.trigger) && !b.runs(action, args));
        let name = message.text();
        if let (Some(other), false) = (other, asked) {
            let runs = self.runs_text(&other.action, &other.args);
            return Stepped::Asks(format!("{name} runs {runs}. Step on it again to move it here"));
        }
        let bind = MidiBind { trigger, action: action.into(), args: args.clone() };
        if let Err(why) = write_midi(&self.keymap_path, &bind, &gone) {
            return Stepped::Failed(why);
        }
        self.midi_actions.last.insert(message, (input.into(), channel));
        self.load_keymap();
        let runs = self.runs_text(action, args);
        let control = match message {
            Message::Cc(n) => Some(Control::Cc(n)),
            Message::Note(n) => Some(Control::Note(n)),
            Message::Program(_) => None,
        };
        // What plays a value of the project goes on doing that (`control_does`).
        let ties = control.map(|control| self.ties_heard(&(control, channel, input.into()))).unwrap_or_default();
        Stepped::Bound(match ties.first() {
            Some((fx, tie)) => {
                let value = self.tied_title(*fx, &tie.key, tie.with.is_some());
                format!("{name} runs {runs} from now on, but not in this project, where it plays {value}")
            }
            None => format!("{name} runs {runs} from now on: written to keymap.toml"),
        })
    }

    // ---------- the tag's menu ----------

    /// The switches that run `action` with `args`.
    pub(crate) fn switches_of(&self, action: &str, args: &Value) -> Vec<MidiBind> {
        self.keymap.midi.iter().filter(|b| b.runs(action, args)).cloned().collect()
    }

    /// The binding that the control `source` runs, however it moves.
    pub(crate) fn switch_of(&self, (control, channel, input): &crate::mixer::Source) -> Option<&MidiBind> {
        let came = (Message::of(*control), *channel, input.as_str());
        let heard = self.keymap.midi.iter().filter(|b| b.trigger.hears(came));
        // Of those as near, the first in the file.
        heard.rev().max_by_key(|b| b.trigger.names())
    }

    pub(crate) fn switch_heading(&self) -> Option<String> {
        let bind = self.midi_actions.menu.as_ref()?;
        Some(format!("{} · {}", bind.trigger.message.text(), self.runs_text(&bind.action, &bind.args)))
    }

    /// The menu of the switch whose tag was pressed: when it runs, from where, and *Take it off*.
    pub(crate) fn switch_lines(&self) -> Vec<(MenuItem, Value)> {
        // Changed or taken out of the file meanwhile: there is nothing to say about it.
        let Some(bind) = self.midi_actions.menu.as_ref().filter(|b| self.keymap.midi.contains(b)) else { return Vec::new() };
        let is = &bind.trigger;
        let args = |to: &Trigger| {
            let was = trigger_args(is);
            json!({ "message": was.0, "input": was.1, "channel": was.2, "on": was.3,
                "to_input": to.input.clone().unwrap_or_default(), "to_channel": to.channel.unwrap_or(0), "to_on": to.on.key() })
        };
        let line = |title: String, args| (MenuItem::Action { id: SET, title, shortcut: None, enabled: true }, args);
        let choice = |to: &Trigger, title: &str| line(format!("{}{title}", if to == is { TICK } else { "" }), args(to));
        let mut lines = Vec::new();
        // A program change has no release.
        if !matches!(is.message, Message::Program(_)) {
            lines.extend(On::ALL.map(|on| choice(&Trigger { on, ..is.clone() }, on.title())));
            lines.push((MenuItem::Separator, Value::Null));
        }
        let any = Trigger { input: None, channel: None, ..is.clone() };
        let one = match is == &any {
            false => Some(is.clone()),
            // The one it was heard from last.
            true => (self.midi_actions.last.get(&is.message)).map(|(input, channel)| Trigger {
                input: Some(input.clone()),
                channel: Some(*channel),
                ..is.clone()
            }),
        };
        lines.extend(one.iter().chain([&any]).map(|to| choice(to, &to.from())));
        lines.push((MenuItem::Separator, Value::Null));
        let mut off = args(is);
        off["to_on"] = json!("off");
        lines.push(line("Take it off".into(), off));
        lines
    }

    /// `keymap.set_switch`: the `[[midi]]` that listens as `message`, `input`, `channel` and `on`
    /// say listens as the rest say from now on; `to_on` "off" takes it out.
    pub(crate) fn set_switch(&mut self, args: &Value) {
        let read = |input: &str, channel: &str, on: &str| {
            let text = |name: &str| args[name].as_str().unwrap_or_default();
            Some(Trigger {
                message: Message::parse(text("message"))?,
                input: Some(text(input).to_string()).filter(|i| !i.is_empty()),
                channel: args[channel].as_f64().map(|c| c as u8).filter(|c| (1..=16).contains(c)),
                on: On::ALL.into_iter().find(|o| o.key() == text(on))?,
            })
        };
        let was = read("input", "channel", "on");
        let Some(bind) = was.and_then(|was| self.keymap.midi.iter().find(|b| b.trigger == was)).cloned() else {
            return self.message = "no such switch is bound in the keymap file".into();
        };
        let (name, runs) = (bind.trigger.message.text(), self.runs_text(&bind.action, &bind.args));
        let to = match args["to_on"].as_str() {
            Some("off") => None,
            _ => match read("to_input", "to_channel", "to_on") {
                Some(to) => Some(to),
                None => return self.message = "a switch runs on \"press\", \"release\" or \"both\"".into(),
            },
        };
        if to.as_ref() == Some(&bind.trigger) {
            return;
        }
        // The file takes one binding for a message, the way it goes and where it is from.
        if let Some(to) = &to {
            let place = |t: &Trigger| (t.message, t.input.clone(), t.channel);
            let other =
                self.keymap.midi.iter().find(|b| **b != bind && place(&b.trigger) == place(to) && b.trigger.on.meets(to.on));
            if let Some(other) = other {
                let other = self.runs_text(&other.action, &other.args);
                return self.message = format!("{name} runs {other} then already: take that off first");
            }
        }
        if let Err(why) = change_midi(&self.keymap_path, &bind.trigger, to.as_ref()) {
            return self.message = why;
        }
        self.load_keymap();
        self.message = match to {
            None => format!("{name} no longer runs {runs}"),
            Some(to) if to.on != bind.trigger.on => format!("{name} runs {runs} {}", to.on.title().to_lowercase()),
            Some(to) => format!("{name} runs {runs} {}", to.from().replacen("From", "from", 1)),
        };
    }
}

/// How a trigger is named in the arguments of `SET`.
fn trigger_args(t: &Trigger) -> (String, String, u8, &'static str) {
    (t.message.text().to_lowercase(), t.input.clone().unwrap_or_default(), t.channel.unwrap_or(0), t.on.key())
}
