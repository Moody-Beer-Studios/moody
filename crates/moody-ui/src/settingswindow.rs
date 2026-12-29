//! The settings window (A-13): the settings in their sections, the audio devices, the keys
//! and the open project's own settings, searched and changed in place. It lies over the
//! window as the palette does and holds no values of its own: every frame it shows what
//! the files, the engine and the project give, and a change is written where the palette
//! and the commands write it and read back from there. The files stay the truth.

use crate::app::App;
use crate::arrangements::ARRANGEMENT_LINE;
use crate::audio::rate_text;
use crate::commands::{COMMANDS, Entry};
use crate::field::TextField;
use crate::gestures::Kind as Gest;
use crate::gestures::overlays as places;
use crate::keymap::{self, Chord, is_modifier, plain};
use crate::kit::{State, form, tag};
use crate::midikeys::{Came, Message, MidiBind};
use crate::palette::Choice;
use crate::scroll::{self, Spans};
use crate::settings::{self, SECTIONS, SETTINGS, SettingDef, Shape};
use crate::switches::Stepped;
use crate::templates;
use crate::timeline::Press;
use crate::visibility::SET_LINE;
use eframe::egui::{self, Align2, FontId, Key, Modifiers, Rect, Stroke, pos2, vec2};
use moody_core::Context;
use moody_engine::{DeviceInfo, StopMode, pick};
use moody_model::Output;
use serde_json::{Value, json};

const WIDTH: f32 = 920.0;
const HEIGHT: f32 = 620.0;
const HEAD_H: f32 = 46.0;
/// The column of places at the left.
const SIDE_W: f32 = 172.0;
const PLACE_H: f32 = 28.0;
/// A place's heading: its name and where it is kept.
const HEADING_H: f32 = 56.0;
/// A line of the keys; a setting's is as tall as its explanation needs.
const ROW_H: f32 = 28.0;
/// A line of an open list of choices.
const CHOICE_H: f32 = 24.0;
/// The name of a group of a place's lines.
const GROUP_H: f32 = 26.0;
const FOOT_H: f32 = 26.0;
const PROBLEM_H: f32 = 18.0;
/// How many problems of the files are shown before "and n more".
const PROBLEMS: usize = 3;
const PAD: f32 = 16.0;
/// The room at the right of a line for its value and what puts it back.
const CONTROLS_W: f32 = 250.0;
/// The height of a box at the right of a line.
const BOX_H: f32 = 24.0;
/// Audio's column at the right: the pickers, the meters and the buffer sizes; a picker's
/// width elsewhere.
const AUDIO_W: f32 = 372.0;
const PICK_W: f32 = 190.0;
/// The least height of a line of Audio, and how many letters of its ports stand at the right.
const AUDIO_ROW_H: f32 = 38.0;
const PORTS_AT_RIGHT: usize = 55;
/// The meters under a device: how many to a line, how high a line is, the room for a
/// number and for the level of a lone one, and the least height with a button beside them.
const METERS_A_LINE: usize = 4;
const METER_LINE_H: f32 = 19.0;
const METER_NAME_W: f32 = 16.0;
const METER_LEVEL_W: f32 = 50.0;
const UNDER_H: f32 = 26.0;
/// The load's bar.
const LOAD_W: f32 = 120.0;
/// From this share on the load is drawn as too high.
const LOAD_HOT: f32 = 0.7;
/// The room a line that only tells keeps for its name.
const TOLD_NAME_W: f32 = 150.0;

/// A place of the settings window, as its left column lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A section of the settings, by its name.
    Section(&'static str),
    /// The connections to models (`assistant.rs`).
    Assistant,
    Audio,
    Keys,
    Project,
}

impl Place {
    /// All of them, in the order of the column.
    pub fn all() -> Vec<Place> {
        SECTIONS
            .iter()
            .map(|section| Place::Section(section))
            .chain([Place::Assistant, Place::Audio, Place::Keys, Place::Project])
            .collect()
    }

    pub fn name(self) -> &'static str {
        match self {
            Place::Section(name) => name,
            Place::Assistant => "Assistant",
            Place::Audio => "Audio",
            Place::Keys => "Keys",
            Place::Project => "Project",
        }
    }

    /// Whose it is and where it is kept: said under its heading.
    fn kept(self) -> &'static str {
        match self {
            Place::Section(_) => "Yours, in every project: kept in settings.toml",
            Place::Assistant => "Yours, on this computer: kept in assistant.toml, the keys in the system's keychain",
            Place::Audio => "Of this computer, the same in every project",
            Place::Keys => "Yours, in every project: kept in keymap.toml",
            Place::Project => "The open project's: saved with it, and every change is an undo step",
        }
    }

    /// The other names the palette finds its line by.
    fn also(self) -> &'static str {
        match self.name() {
            "Appearance" => "theme, dark mode, light mode, colours, track height, headers, look",
            "Timeline" => "snap, grid, crossfade, modifiers on drags, automation",
            "Playback" => "stop, return, playhead, hear edits, glide",
            "Recording" => "arm, pre-roll, post-roll, input monitoring, capture",
            "Voice" => "voice commands, microphone, listen, speech, say, words, hands free",
            "Plug-ins" => "plugins, fx, effects, settle, render",
            "Files" => "autosave, start, open, save",
            "Comments" => "your name, notes, author",
            "Reports" => "crash reports, sentry, bugs",
            "Updates" => "update, upgrade, new version, release notes, what's changed, version",
            "Assistant" => "model, ai, llm, connection, api key",
            "Audio" => {
                "audio settings, interface, device, sample rate, buffer size, latency, load, dropouts, render ahead, stop, tails"
            }
            "Keys" => "shortcuts, key bindings, keyboard, hotkeys, keymap, reaper",
            "Project" => "project settings, tempo, sample rate, this project",
            _ => "",
        }
    }
}

/// The id of the palette line that opens Settings at a place: this, then the place's name.
pub(crate) const PLACE_LINE: &str = "settings.open:";

/// Where the settings window was drawn last frame, and what it listed.
#[derive(Clone, Debug)]
pub struct SettingsLayout {
    pub frame: Rect,
    /// The column of places.
    pub places: Vec<PlaceTab>,
    /// The place shown; during a search, the one the highlight is in.
    pub place: Place,
    /// The headings in sight.
    pub heads: Vec<(Place, Rect)>,
    /// Everything listed, in its order: the keys of settings, the ids of actions, and the
    /// window's own names for the lines of Audio and Project (`audio.output`).
    pub found: Vec<(Place, &'static str)>,
    /// The lines in sight.
    pub rows: Vec<SettingsRow>,
    /// The open list of choices of a line: what each says, where.
    pub menu: Vec<(Rect, String)>,
    /// The problems of the files, as shown.
    pub problems: Vec<String>,
    /// On the heading of Keys: the button that finds what a key does, and while a key is
    /// found, the cross that shows every key again.
    pub find_key: Option<Rect>,
    pub find_clear: Option<Rect>,
}

/// A place in the column at the left.
#[derive(Clone, Debug)]
pub struct PlaceTab {
    pub place: Place,
    pub rect: Rect,
    /// During a search: how many of its lines match.
    pub found: Option<usize>,
}

impl SettingsLayout {
    /// Where the column has the place called `name`.
    pub fn place_rect(&self, name: &str) -> Option<Rect> {
        self.places.iter().find(|tab| tab.place.name() == name).map(|tab| tab.rect)
    }
}

/// A line of the settings window: a setting, an action with its key, or a line of Audio
/// or Project.
#[derive(Clone, Debug)]
pub struct SettingsRow {
    pub place: Place,
    pub id: &'static str,
    /// Its place in what was found.
    pub index: usize,
    pub rect: Rect,
    /// Its value, or an action's key ("" when it has none), as shown.
    pub value: String,
    /// Where the value is changed: a field to type in, the key, pressed to give another,
    /// a list to open or a button. Nothing for a line that only tells.
    pub control: Rect,
    /// What a setting of a few values can be, each to click.
    pub choices: Vec<(Rect, String)>,
    /// Other buttons of a line of Audio, by what they say.
    pub buttons: Vec<(Rect, String)>,
    /// A level of Audio's meters each, 0 to 1 as drawn: the outputs' or the inputs'.
    pub meters: Vec<f32>,
    /// Whether it differs from the default.
    pub changed: bool,
    /// Puts the default back: there when it differs.
    pub reset: Option<Rect>,
    /// Takes the key away: there when the action has one.
    pub remove: Option<Rect>,
    /// The tags of the footswitches and pads that run the action, by what they say.
    pub switches: Vec<(Rect, String)>,
}

pub(crate) struct SettingsWindow {
    place: Place,
    query: TextField,
    /// The highlighted line, as its place in what is found.
    selected: usize,
    scroll: f32,
    /// The highlight moved: the list scrolls to show it.
    reveal: bool,
    mode: Mode,
    /// What the window has to say about the last thing done in it.
    note: String,
    /// The status line as last seen, and whether what it says next answers something
    /// done here (a device that would not open, a latency measured): it is said here too.
    heard: String,
    listen: bool,
    /// When the devices were last asked for while Audio shows.
    asked: f64,
    /// The open list of choices as drawn: each with its place in the list.
    menu: Vec<(Rect, usize)>,
    /// The key Keys is narrowed to: only what it does is listed.
    by_key: Option<Chord>,
    layout: SettingsLayout,
}

enum Mode {
    Browse,
    /// Typing a setting's value.
    Edit {
        key: &'static str,
        field: TextField,
    },
    /// Waiting for the key or the switch to bind an action to. `taken` is a key that was
    /// pressed and already does something else: pressing it again moves it; `stepped` a switch.
    Bind {
        entry: Entry,
        taken: Option<Chord>,
        stepped: Option<Message>,
    },
    /// Waiting for a key, to list only what it does (Keys' "Find by key").
    Find,
    /// The list of what a line can be is open under it.
    Pick {
        id: &'static str,
        kind: Kind,
        choices: Vec<Choice>,
        /// The one highlighted, and the one in force.
        at: usize,
        current: Option<usize>,
        scroll: f32,
        /// The highlight moved: the list scrolls to show it.
        reveal: bool,
    },
}

/// What a line is, and so what Enter or a click on its value does.
#[derive(Clone, Copy)]
enum Kind {
    Setting,
    Key,
    /// An action with options, run by a switch: it has the switch's tag alone.
    Switched,
    /// One of a list the app gives: chosen by running `command` with it as `param` (and
    /// `with`, an argument that is always the same); `reset` is the value that puts the
    /// default back.
    Pick {
        command: &'static str,
        param: &'static str,
        reset: &'static str,
        with: Option<(&'static str, &'static str)>,
    },
    /// A value typed in a field and given to `command` as `param`; a `secret` one is
    /// shown as dots and starts empty.
    Typed {
        command: &'static str,
        param: &'static str,
        secret: bool,
    },
    /// A button that runs a command; `hint` is what the foot says Enter does.
    Run {
        command: &'static str,
        label: &'static str,
        hint: &'static str,
    },
    /// A button that shows the project's folder in the Finder.
    Reveal,
    /// It only tells.
    Told,
}

/// What another button of a line of Audio does.
#[derive(Clone, Copy)]
enum Act {
    /// Plays the test sound, or stops it.
    TestSound(bool),
    /// Opens the input until the window leaves Audio.
    CheckLevels,
    Buffer(u32),
}

/// A line as it is drawn, whichever place it is of.
#[derive(Clone)]
struct Line {
    place: Place,
    id: &'static str,
    /// Written small beside the name: a setting's key in the file, the id of the action,
    /// or of the command that does the same from the palette.
    tag: &'static str,
    title: &'static str,
    doc: String,
    /// Other words a search finds it under.
    also: &'static str,
    /// The group of its place it is of, named over the group's first line; "" for none.
    group: &'static str,
    value: String,
    /// The value as the command takes it, for a line that opens a list.
    raw: String,
    default: String,
    changed: bool,
    choices: &'static [&'static str],
    /// A setting whose value is typed as text, not a number: its field is wider.
    wide: bool,
    /// The key only works in the editor.
    editor: bool,
    /// The footswitches and pads that run the action, and what it is given by them.
    switches: Vec<MidiBind>,
    given: String,
    kind: Kind,
    /// What stands small in a list's box, before its mark, or left of what is told.
    note: String,
    aside: String,
    /// The explanation, the note and the aside say what is wrong.
    bad: bool,
    /// The width of a list's box.
    control_w: f32,
    /// A list of few choices, shown as buttons: what each says and is to the command.
    options: Vec<(String, String)>,
    /// Under the box: the peak of each channel, or what to say in their place.
    meters: Vec<f32>,
    idle: &'static str,
    /// A share, drawn as a bar.
    bar: Option<f32>,
    buttons: Vec<(String, Act)>,
}

impl Line {
    /// A line of Audio or Project, without a default to differ from.
    fn of(
        place: Place,
        id: &'static str,
        tag: &'static str,
        title: &'static str,
        doc: String,
        value: String,
        kind: Kind,
    ) -> Self {
        let also = COMMANDS.iter().find(|command| command.id == tag).map_or("", |command| command.also);
        Line { doc, also, value, ..Line::bare(place, id, tag, title, kind) }
    }

    fn bare(place: Place, id: &'static str, tag: &'static str, title: &'static str, kind: Kind) -> Self {
        Line {
            place,
            id,
            tag,
            title,
            doc: String::new(),
            also: "",
            group: "",
            value: String::new(),
            raw: String::new(),
            default: String::new(),
            changed: false,
            choices: &[],
            wide: true,
            editor: false,
            switches: Vec::new(),
            given: String::new(),
            kind,
            note: String::new(),
            aside: String::new(),
            bad: false,
            control_w: PICK_W,
            options: Vec::new(),
            meters: Vec::new(),
            idle: "",
            bar: None,
            buttons: Vec::new(),
        }
    }

    /// The height of what is under a device's box: its meters, and the button beside them.
    fn under(&self) -> f32 {
        if !matches!(self.kind, Kind::Pick { .. }) || (self.meters.is_empty() && self.buttons.is_empty()) {
            return 0.0;
        }
        (self.meters.len().div_ceil(METERS_A_LINE) as f32 * METER_LINE_H).max(UNDER_H) + 2.0
    }

    /// With the value its command takes, and the one that is the default.
    fn picked(self, raw: impl Into<String>, default: &str, changed: bool) -> Self {
        Line { raw: raw.into(), default: default.to_string(), changed, ..self }
    }
}

impl SettingsWindow {
    /// Shows a place, from its top.
    fn show(&mut self, place: Place) {
        if self.place != place {
            (self.place, self.selected, self.scroll) = (place, 0, 0.0);
            self.note.clear();
        }
    }
}

impl App {
    /// A palette line per place of the window: "Settings › Keys". Only lines a search finds,
    /// so the empty palette is not led by twelve of them.
    pub(crate) fn place_entries(&self) -> Vec<Entry> {
        let line = |place: Place| Entry {
            id: crate::plugins::keep(format!("{PLACE_LINE}{}", place.name())),
            title: crate::plugins::keep(format!("Settings › {}", place.name())),
            also: place.also(),
            params: &[],
            enabled: true,
            via: None,
        };
        Place::all().into_iter().map(line).collect()
    }

    /// Runs a line of `place_entries`; false when `id` is not one.
    pub(crate) fn open_place_line(&mut self, id: &str) -> bool {
        let Some(name) = id.strip_prefix(PLACE_LINE) else { return false };
        match Place::all().into_iter().find(|place| place.name() == name) {
            Some(place) => self.open_settings_at(place),
            None => self.message = format!("Settings has no {name}"),
        }
        true
    }

    /// Opens the settings window on `place`, or shows it there when it is open.
    pub(crate) fn open_settings_at(&mut self, place: Place) {
        self.open_settings();
        if let Some(window) = &mut self.settings_window {
            window.query = TextField::default();
            window.show(place);
        }
    }

    pub(crate) fn open_settings(&mut self) {
        if self.settings_window.is_some() {
            return;
        }
        self.session.commit_preview();
        self.press = Press::None;
        self.input_menu = None;
        self.close_fx_list();
        self.close_io_list();
        self.close_colour_picker();
        self.context = None;
        self.palette = None;
        self.about = None;
        self.feedback = None;
        self.sharing = None;
        self.engine.refresh_devices();
        let place = Place::all()[0];
        self.settings_window = Some(SettingsWindow {
            place,
            query: TextField::default(),
            selected: 0,
            scroll: 0.0,
            reveal: false,
            mode: Mode::Browse,
            note: String::new(),
            heard: self.message.clone(),
            listen: false,
            asked: f64::NEG_INFINITY,
            menu: Vec::new(),
            by_key: None,
            layout: SettingsLayout {
                frame: Rect::NOTHING,
                places: Vec::new(),
                place,
                heads: Vec::new(),
                found: Vec::new(),
                rows: Vec::new(),
                menu: Vec::new(),
                problems: Vec::new(),
                find_key: None,
                find_clear: None,
            },
        });
    }

    /// The actions, commands and macros `query` finds by title, id, another name or their
    /// key ("cmd+s"), best first: as `strict` reads it, not the palette's looser way.
    fn keys_found(&self, query: &str) -> Vec<Entry> {
        let listed = self
            .entries()
            .into_iter()
            .filter(|e| settings::by_id(e.id).is_none() && !e.id.starts_with(SET_LINE) && !e.id.starts_with(ARRANGEMENT_LINE));
        let entries: Vec<Entry> = listed.chain(self.entry_of("palette.open")).collect();
        if query.is_empty() {
            return entries;
        }
        let score = |entry: &Entry| {
            let key = self.keymap.shown(entry.id).map(|(chord, _)| chord.spec());
            // The key itself, typed whole, is what was meant.
            if key.as_deref() == Some(query) {
                return Some(EXACT);
            }
            // Part of a key only from three letters on: "s" is in most of them.
            let key = key.filter(|_| query.len() >= 3).unwrap_or_default();
            strict(query, entry.title, entry.id, &[entry.also, &key, &tags(&self.switches_of(entry.id, &Value::Null))])
        };
        let mut found: Vec<(i32, usize, Entry)> =
            entries.into_iter().enumerate().filter_map(|(n, entry)| Some((score(&entry)?, n, entry))).collect();
        found.sort_by_key(|(score, n, _)| (-score, *n));
        found.into_iter().map(|(_, _, entry)| entry).collect()
    }

    /// The settings of `section`, in the order of the registry.
    fn section_lines(&self, section: &'static str) -> Vec<Line> {
        let line = |def: &'static SettingDef| {
            let value = self.settings.get(def.key).map_or_else(String::new, |value| value.show());
            let default = settings::Value::of(def.default).show();
            Line {
                doc: def.doc.to_string(),
                changed: value != default,
                value,
                default,
                choices: match def.shape {
                    Shape::Choice(choices) => choices,
                    _ => &[],
                },
                wide: matches!(def.shape, Shape::Text),
                ..Line::bare(Place::Section(section), def.key, def.key, def.title(), Kind::Setting)
            }
        };
        // The template to start from is chosen from those there are, not typed.
        let line = |def: &'static SettingDef| match def.id {
            templates::START_TEMPLATE => {
                let line = line(def);
                let raw = line.value.clone();
                let value = if raw.is_empty() { templates::ASK_WHICH.to_string() } else { raw.clone() };
                let kind = Kind::Pick { command: def.id, param: "value", reset: "", with: None };
                Line { value, raw, default: templates::ASK_WHICH.into(), kind, ..line }
            }
            crate::voice::MICROPHONE => {
                let line = line(def);
                let raw = line.value.clone();
                let own = "The computer’s own".to_string();
                let value = if raw.is_empty() { own.clone() } else { raw.clone() };
                let there = raw.is_empty() || self.voice_microphone().is_some_and(|m| m == raw);
                let note = if there { String::new() } else { "not connected".into() };
                let kind = Kind::Pick { command: def.id, param: "value", reset: "", with: None };
                Line { value, raw, default: own, note, bad: !there, kind, ..line }
            }
            _ => line(def),
        };
        SETTINGS.iter().filter(|def| def.section == section).map(line).collect()
    }

    /// Voice: its settings, and every word with what it does.
    fn voice_lines(&self) -> Vec<Line> {
        let place = Place::Section("Voice");
        let said = crate::voice::SAID.iter().map(|(id, does, when)| {
            let line = Line::of(place, id, "", id, does.to_string(), when.to_string(), Kind::Told);
            Line { group: "What you can say", also: "words, say, command", ..line }
        });
        self.section_lines("Voice").into_iter().chain(said).collect()
    }

    /// Updates: the version this is (and why it can't install updates, when it can't), the
    /// settings, and when Moody last looked, with Look now.
    fn update_lines(&self) -> Vec<Line> {
        let place = Place::Section("Updates");
        let (version, why, last) = self.update_told();
        let doc = if why.is_empty() { "The version running".to_string() } else { why };
        let mut lines = vec![Line::of(place, "updates.version", "", "Version", doc, version, Kind::Told)];
        lines.extend(self.section_lines("Updates"));
        lines.push(Line::of(
            place,
            "updates.last",
            crate::updates::CHECK,
            "Last looked",
            "When Moody last asked GitHub for the newest version".into(),
            last,
            Kind::Run { command: crate::updates::CHECK, label: "Look now", hint: "Enter looks now" },
        ));
        lines
    }

    /// The actions and their keys that `query` finds; with `by_key`, only those that key
    /// runs, in the timeline or in the editor.
    fn key_lines(&self, query: &str, by_key: Option<Chord>) -> Vec<Line> {
        let defaults = self.keymap.defaults();
        let shown = |key: Option<(Chord, Option<Context>)>| key.map(|(chord, _)| chord.to_string());
        let line = |entry: Entry| {
            let (now, default) = (self.keymap.shown(entry.id), defaults.shown(entry.id));
            Line {
                value: shown(now).unwrap_or_default(),
                default: shown(default).unwrap_or_else(|| "no key".into()),
                changed: now != default,
                wide: false,
                editor: now.is_some_and(|(_, context)| context == Some(Context::MidiEditor)),
                switches: self.switches_of(entry.id, &Value::Null),
                ..Line::bare(Place::Keys, entry.id, entry.id, entry.title, Kind::Key)
            }
        };
        let runs: Vec<&str> = by_key
            .map(|chord| {
                let found = [Context::Timeline, Context::MidiEditor].map(|context| self.keymap.lookup(chord, context));
                found.into_iter().flatten().map(|bind| bind.action.as_str()).collect()
            })
            .unwrap_or_default();
        let keys = self.keys_found(query).into_iter().filter(|entry| by_key.is_none() || runs.contains(&entry.id)).map(line);
        let reaper = self
            .reaper_lines()
            .into_iter()
            .filter(|l| by_key.is_none() && (query.is_empty() || strict(query, l.title, l.tag, &[&l.doc]).is_some()));
        let mut lines: Vec<Line> = reaper.collect();
        let group = if lines.is_empty() { "" } else { "Every action" };
        lines.extend(keys.map(|l| Line { group, ..l }));
        for line in self.switched_lines(query).into_iter().filter(|_| by_key.is_none()) {
            // After the action without options, and after those with others.
            let after = lines.iter().rposition(|l| l.id == line.id).map_or(lines.len(), |n| n + 1);
            lines.insert(after, Line { group, ..line });
        }
        lines
    }

    /// A line for each action that switches run with options (`Set the tempo 127`), of those that
    /// `query` finds.
    fn switched_lines(&self, query: &str) -> Vec<Line> {
        let mut lines: Vec<Line> = Vec::new();
        for bind in self.keymap.midi.iter().filter(|b| !plain(&b.args)) {
            if let Some(line) = lines.iter_mut().find(|l| l.switches[0].runs(&bind.action, &bind.args)) {
                line.switches.push(bind.clone());
                continue;
            }
            let Some(entry) = self.entry_of(&bind.action) else { continue };
            lines.push(Line {
                switches: vec![bind.clone()],
                given: self.given_text(entry.id, &bind.args),
                ..Line::bare(Place::Keys, entry.id, entry.id, entry.title, Kind::Switched)
            });
        }
        lines.retain(|l| query.is_empty() || strict(query, l.title, l.tag, &[&l.given, &tags(&l.switches)]).is_some());
        lines
    }

    /// The top of Keys, for someone who knows REAPER (the design page's `reaper`): its script,
    /// its keys, what came of them, and its modifiers on drags.
    fn reaper_lines(&self) -> Vec<Line> {
        use crate::reaper::{FROM_REAPER, SAVE_SCRIPT};
        let group = "Coming from REAPER?";
        let line = |id, tag, title, doc: &str, value: String, kind| Line {
            group,
            ..Line::of(Place::Keys, id, tag, title, doc.to_string(), value, kind)
        };
        let script = line(
            "keys.reaper_script",
            SAVE_SCRIPT,
            "The script that lists REAPER's keys",
            "Saved on the Desktop; run it once in REAPER (Actions, New action, Load ReaScript) and it writes them there",
            String::new(),
            Kind::Run { command: SAVE_SCRIPT, label: "Save", hint: "Enter saves it on the Desktop" },
        );
        let came = match &self.reaper_import {
            Some(o) => format!("{} bound · {} left", o.written.len(), o.left.len()),
            None => String::new(),
        };
        let bring = line(
            "keys.from_reaper",
            FROM_REAPER,
            "Bring keys over from REAPER",
            "Reads REAPER keys for Moody.txt from the Desktop and binds every key whose action Moody has; from-reaper.txt beside keymap.toml lists the keys left",
            came,
            Kind::Run { command: FROM_REAPER, label: "Bring over", hint: "Enter brings them over" },
        );
        let mut lines = vec![script, bring];
        if let Some(def) = settings::def("modifiers") {
            let value = self.settings.get(def.key).map_or_else(String::new, |value| value.show());
            let default = settings::Value::of(def.default).show();
            lines.push(Line {
                group,
                changed: value != default,
                value,
                default,
                choices: match def.shape {
                    Shape::Choice(choices) => choices,
                    _ => &[],
                },
                wide: false,
                kind: Kind::Setting,
                ..Line::of(Place::Keys, def.key, def.key, def.title(), def.doc.to_string(), String::new(), Kind::Setting)
            });
        }
        lines
    }

    /// The audio place, laid out as the design page has it (`#audioset`): a row a device with
    /// what it does now, what a buffer size costs, and how takes are placed. Each choice is
    /// changed by running its `audio.` command.
    fn audio_lines(&self) -> Vec<Line> {
        self.device_lines().into_iter().chain(self.delay_lines()).chain(self.playback_lines()).chain(self.port_lines()).collect()
    }

    /// The output, the input and the rate, with their meters.
    fn device_lines(&self) -> Vec<Line> {
        let choice = self.engine.choice().clone();
        let list = self.engine.devices().unwrap_or_default();
        let line = |id, tag, title, doc: String, value: String, param, reset| Line {
            group: "Devices",
            ..Line::of(Place::Audio, id, tag, title, doc, value, Kind::Pick { command: tag, param, reset, with: None })
        };
        let khz = |rate: u32| format!("{} kHz", rate_text(rate));
        let count = |n: u16, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        // A device's row: the one chosen, or the one the system's default is, and what is
        // the matter when it is not the one in use.
        let row = |line: Line, chosen: &Option<String>, there: &[DeviceInfo], used: Option<&str>, missing: bool, input: bool| {
            let default = there.iter().find(|d| d.default).or(there.first()).map(|d| d.name.clone());
            let value = chosen.clone().or(default).unwrap_or_else(|| "None".into());
            let listed = there.iter().any(|d| d.name == value);
            let lost = chosen.is_some() && !there.is_empty() && used.map_or(!listed, |used| used != value);
            let note = match (lost || missing, chosen.is_some()) {
                (true, _) if listed => "could not be opened",
                (true, _) => "not connected",
                (false, true) => "",
                (false, false) => "system default",
            };
            let doc = match (lost, used) {
                // Another input is not recorded from in its place (`inputs.rs`).
                (true, _) if input => "Nothing can be recorded until it is back".into(),
                (true, Some(used)) => format!("Playing on {used} until it is back"),
                _ if missing => "Moody waits for it".into(),
                _ => line.doc.clone(),
            };
            Line { value, doc, note: note.into(), bad: lost || missing, control_w: AUDIO_W, ..line }.picked(
                chosen.clone().unwrap_or_else(|| "default".into()),
                "System default",
                chosen.is_some(),
            )
        };

        let mut says = match (self.engine.rate(), self.engine.channels()) {
            (Some(rate), Some(channels)) => format!("{} · {}", khz(rate), count(channels, "output")),
            _ if self.engine.opening() => "Opening…".into(),
            _ => String::new(),
        };
        // Where the project goes that the device has no outputs for.
        for missing in self.outputs_not_there().into_iter().chain(self.cues_not_there()) {
            says = format!("{says}\n{missing}");
        }
        let output = line("audio.output", "audio.choose_output", "Output", says, String::new(), "device", "default");
        let missing = self.engine.output_missing();
        let mut output = row(output, &choice.output, &list.outputs, self.engine.device(), missing, false);
        output.also = "interface, speakers, headphones, playback, sound card, output device, test sound";
        if self.engine.rate().is_some() {
            output.meters = self.device_levels[0].clone();
            let playing = self.engine.testing_sound();
            output.buttons.push((if playing { "Playing…" } else { "Test sound" }.into(), Act::TestSound(!playing)));
        }

        // The input as it is, or as it would be opened: the page itself does not open it.
        let open = self.engine.input().map(|(name, rate, channels)| (name.to_string(), rate, channels));
        let would = || pick(&list.inputs, choice.input.as_deref(), None).map(|(d, _)| (d.name.clone(), d.rate, d.channels));
        let input = open.clone().or_else(would);
        let says = input.as_ref().map_or_else(String::new, |(_, rate, n)| format!("{} · {}", khz(*rate), count(*n, "input")));
        let used = input.as_ref().map(|(name, ..)| name.as_str());
        let input = line("audio.input", "audio.choose_input", "Input", says, String::new(), "device", "default");
        let mut input = row(input, &choice.input, &list.inputs, used, self.engine.input_missing(), true);
        input.also = "interface, microphone, recording, sound card, input device, level, meter";
        if input.bad {
            // The levels of what stands in for it would pass for its own.
        } else if open.is_some() {
            input.meters = self.device_levels[1].clone();
        } else if used.is_some() {
            input.idle = "Closed until a track is armed";
            input.buttons.push(("Check the levels".into(), Act::CheckLevels));
        }

        let own = self.output_device().map(|d| d.rate);
        let rate = self.engine.rate().or(choice.rate).or(own).map_or_else(|| "None".into(), khz);
        let rate = Line {
            control_w: AUDIO_W,
            note: if choice.rate.is_none() { "device's own".into() } else { String::new() },
            ..line("audio.rate", "audio.set_rate", "Sample rate", String::new(), rate, "rate", "own")
        };
        let raw = choice.rate.map_or_else(|| "own".to_string(), |rate| rate.to_string());
        vec![output, input, rate.picked(raw, "Device's own", choice.rate.is_some())]
    }

    /// What a buffer size costs and brings: the delay, the load and the dropouts.
    fn delay_lines(&self) -> Vec<Line> {
        let told = |id, title, doc: &str, value: String, also| Line {
            group: "Delay and dropouts",
            also,
            ..Line::of(Place::Audio, id, "", title, doc.into(), value, Kind::Told)
        };
        let load = self.engine.load();
        let chosen = self.engine.choice().buffer;
        let mut sizes = self.buffers();
        if let Some(own) = chosen.filter(|frames| !sizes.contains(frames)) {
            sizes.push(own);
            sizes.sort_unstable();
        }
        let own = self.own_buffer().map_or_else(|| "Own".to_string(), |frames| format!("Own · {frames}"));
        let value = chosen.map_or_else(|| own.clone(), |frames| frames.to_string());
        let options =
            std::iter::once((own.clone(), "own".to_string())).chain(sizes.iter().map(|b| (b.to_string(), b.to_string())));
        let buffer = Line {
            group: "Delay and dropouts",
            options: options.collect(),
            control_w: AUDIO_W,
            ..Line::of(
                Place::Audio,
                "audio.buffer",
                "audio.set_buffer",
                "Buffer size",
                "Smaller: you hear yourself sooner. Larger: fewer dropouts".into(),
                value,
                Kind::Pick { command: "audio.set_buffer", param: "frames", reset: "own", with: None },
            )
        };
        let raw = chosen.map_or_else(|| "own".to_string(), |frames| frames.to_string());
        let buffer = buffer.picked(raw, "Device's own", chosen.is_some());

        let (measured, reported) = self.trips_said();
        let frames = chosen.or(Some(load.buffer).filter(|frames| *frames > 0));
        let delay = match (measured.or(reported), frames, self.engine.rate()) {
            (Some(trip), Some(frames), Some(rate)) => Ok(trip + 2.0 * frames as f64 / rate as f64 + moody_engine::MONITOR_MARGIN),
            _ => Err(self.trip_unknown()),
        };
        let delay = Line {
            aside: delay.as_ref().err().copied().unwrap_or_default().into(),
            ..told(
                "audio.delay",
                "From playing to hearing it",
                "Through Moody, on a track that is monitored",
                delay.map_or_else(|_| String::new(), |secs| format!("about {}", about_ms(secs))),
                "latency, monitoring, delay, hear yourself",
            )
        };

        let share = self.load_now();
        let doc = if load.xruns > 0 { "Gaps in the sound since the device was opened" } else { "" };
        let mut costs = Line {
            aside: match load.xruns {
                0 => "no dropouts".into(),
                1 => "1 dropout".into(),
                n => format!("{n} dropouts"),
            },
            bad: load.xruns > 0,
            bar: Some(share as f32),
            ..told(
                "audio.load",
                "Load",
                doc,
                format!("{:.0}%", share * 100.0),
                "cpu, dsp, dropouts, xruns, clicks, crackles, glitches, gaps",
            )
        };
        if self.engine.rate().is_none() {
            (costs.aside, costs.value, costs.bar) = ("no audio output".into(), String::new(), None);
        }
        let larger = sizes.into_iter().find(|size| frames.is_some_and(|frames| *size > frames));
        if let Some(larger) = larger.filter(|_| load.xruns > 0) {
            costs.buttons.push((format!("Use {larger}"), Act::Buffer(larger)));
        }
        vec![buffer, delay, costs]
    }

    /// The round trips as `round_trips` has them, none while the input is not there.
    fn trips_said(&self) -> (Option<f64>, Option<f64>) {
        if matches!(self.input_device, Some(Err(_))) { (None, None) } else { self.round_trips() }
    }

    /// Why no round trip is known, where one would be said.
    fn trip_unknown(&self) -> &'static str {
        match self.engine.input_channels() {
            _ if matches!(self.input_device, Some(Err(_))) => "needs an input",
            None => "needs an input",
            Some(_) if self.engine.rate().is_none() => "needs an output",
            Some(_) => "known once the input is open",
        }
    }

    /// The MIDI ports: listed, not chosen. A track takes every port, or the one its input
    /// menu names.
    fn port_lines(&self) -> Vec<Line> {
        let ports = self.engine.midi_ports();
        let line = |id, title, ports: &[String]| {
            let names = match (ports.is_empty(), self.midi_open) {
                (false, _) => ports.join(" · "),
                (true, true) => "none found".to_string(),
                (true, false) => "opened when a track takes MIDI".to_string(),
            };
            // More than there is room for at the right goes under the name, where it wraps.
            let (doc, aside) =
                if names.chars().count() > PORTS_AT_RIGHT { (names, String::new()) } else { (String::new(), names) };
            Line { group: "MIDI", aside, ..Line::of(Place::Audio, id, "", title, doc, String::new(), Kind::Told) }
        };
        vec![line("audio.midi_inputs", "MIDI inputs", &ports.inputs), line("audio.midi_outputs", "MIDI outputs", &ports.outputs)]
    }

    /// How a take is placed, and how playback renders ahead (ARCHITECTURE §7): this machine's.
    fn playback_lines(&self) -> Vec<Line> {
        let line = |id, title, doc: &str, value: String, kind| Line {
            group: "Recording and playback",
            ..Line::of(Place::Audio, id, id, title, doc.into(), value, kind)
        };
        let (measured, reported) = self.trips_said();
        let ms = |secs: f64| format!("{:.1} ms", secs * 1e3);
        let (value, aside) = match (self.round_trip_now().1, measured, reported) {
            (true, ..) => (String::new(), "listening for the noise…".to_string()),
            (false, Some(secs), Some(told)) => (ms(secs), format!("measured · the devices report {:.1}", told * 1e3)),
            (false, Some(secs), None) => (ms(secs), "measured".into()),
            (false, None, Some(told)) => (ms(told), "as the devices report".into()),
            (false, None, None) => (String::new(), self.trip_unknown().into()),
        };
        let measure = Kind::Run {
            command: "audio.measure_latency",
            label: if measured.is_some() { "Measure again" } else { "Measure" },
            hint: "Enter plays bursts of noise: the input must hear them, by a cable or a microphone near the speakers",
        };
        let trip = Line {
            id: "audio.latency",
            also: "round-trip latency, delay, calibrate, compensation, loopback, measure",
            aside,
            ..line("audio.measure_latency", "Round trip", "A take is moved back by this, to where you played it", value, measure)
        };
        let (chosen, own) = (self.machine.render_ahead, self.engine.own_anticipate());
        let ahead = line(
            "audio.render_ahead",
            "Render ahead",
            "Gives a small buffer room for a big song. Changes to effects are heard this much later",
            crate::audio::ahead_text(chosen.unwrap_or(own)),
            Kind::Pick { command: "audio.render_ahead", param: "ms", reset: "default", with: None },
        );
        let ring_out = self.machine.stop_mode == StopMode::RingOut;
        let mut stop = line(
            "audio.when_stopped",
            "When playback stops",
            "",
            crate::audio::stop_text(self.machine.stop_mode).to_string(),
            Kind::Pick { command: "audio.when_stopped", param: "mode", reset: "at_once", with: None },
        );
        stop.options = [(StopMode::Instant, "at_once"), (StopMode::RingOut, "ring_out")]
            .map(|(mode, raw)| (crate::audio::stop_text(mode).to_string(), raw.to_string()))
            .to_vec();
        vec![
            trip,
            ahead.picked(
                chosen.map_or_else(|| "default".to_string(), |ms| if ms == 0 { "off".into() } else { ms.to_string() }),
                &crate::audio::ahead_text(own),
                chosen.is_some(),
            ),
            stop.picked(if ring_out { "ring_out" } else { "at_once" }, crate::audio::stop_text(StopMode::Instant), ring_out),
        ]
    }

    /// What the document holds as settings of the project, not as its content.
    fn project_lines(&self) -> Vec<Line> {
        let project = self.session.project();
        let line = |id, tag, title, doc: String, value: String, kind| Line::of(Place::Project, id, tag, title, doc, value, kind);
        let place = self.project_place();
        let name = place.as_ref().map_or_else(|| "Not saved yet".to_string(), |(name, _)| name.clone());
        let name = line("project.name", "", "Name", "The name of its folder".into(), name, Kind::Told);
        let folder = match &place {
            Some((_, dir)) => line("project.folder", "", "Folder", dir.display().to_string(), String::new(), Kind::Reveal),
            None => {
                let told = "It gets a folder among the ideas once there is something in it; Save asks where to keep it";
                line("project.folder", "", "Folder", told.into(), String::new(), Kind::Told)
            }
        };
        let now = rate_text(moody_engine::render::project_rate(project));
        let rate = line(
            "project.rate",
            "project.set_rate",
            "Sample rate",
            format!(
                "The rate the project is rendered at when a render names no other. Left to the audio files it is the rate \
                 most of them have, or 48 kHz: {now} kHz now"
            ),
            project.record_rate.map_or_else(|| "As the audio files".to_string(), |rate| format!("{} kHz", rate_text(rate))),
            Kind::Pick { command: "project.set_rate", param: "rate", reset: "files", with: None },
        );
        let output = project.props.master.output;
        let missing = self.outputs_not_there().into_iter().find(|said| said.starts_with("Master:"));
        let told = "The device outputs the master plays on. A track is given outputs of its own in the mixer";
        let master = line(
            "project.master",
            "track.set_output",
            "Master outputs",
            [told.to_string()].into_iter().chain(missing).collect::<Vec<_>>().join("\n"),
            output.unwrap_or(Output::MAIN).label(),
            Kind::Pick { command: "track.set_output", param: "to", reset: "master", with: Some(("track", "master")) },
        );
        let kept = project.props.keep_history;
        let history = line(
            "project.history",
            "project.keep_history",
            "Undo history",
            "How many undo steps are kept with the project, beside it in its folder, so that undo reaches back past \
             closing it. Written at each save; the newest are kept"
                .into(),
            match kept {
                Some(0) => "Not kept".to_string(),
                n => format!("The last {}", steps_text(n.map_or(moody_core::KEPT_STEPS, |n| n as usize))),
            },
            Kind::Pick { command: "project.keep_history", param: "steps", reset: "default", with: None },
        );
        vec![
            name,
            folder,
            history.picked(kept.map_or_else(|| "default".to_string(), |n| n.to_string()), "The last 2 000", kept.is_some()),
            rate.picked(
                project.record_rate.map_or_else(|| "files".to_string(), |rate| rate.to_string()),
                "As the audio files",
                project.record_rate.is_some(),
            ),
            master.picked(output.map_or_else(|| "master".to_string(), Output::label), &Output::MAIN.label(), output.is_some()),
        ]
    }

    /// The assistant's connections: which one is shown and which is in use, a new one, and
    /// the one shown, each of its values a line.
    fn assistant_lines(&self) -> Vec<Line> {
        let assistant = &self.assistant;
        let line = |group, id, tag, title, doc: String, value: String, kind| Line {
            group,
            ..Line::of(Place::Assistant, id, tag, title, doc, value, kind)
        };
        let pick = |command, param| Kind::Pick { command, param, reset: "", with: None };
        let typed = |command, param, secret| Kind::Typed { command, param, secret };
        let new = line(
            "Connections",
            "assistant.new",
            "assistant.new",
            "New connection",
            "From a place Moody knows, with its address filled in, or from an address of your own".into(),
            "Choose where it is".into(),
            pick("assistant.new", "at"),
        );
        let Some(c) = assistant.shown() else {
            let none =
                "None yet. @Moody needs one: a model on this computer (Ollama, LM Studio, llama.cpp, vLLM) or a hosted one";
            return vec![line("Connections", "assistant.none", "", "Connections", none.into(), String::new(), Kind::Told), new];
        };
        let in_use = if assistant.is_used(&c.id) { " · in use" } else { "" };
        let shown = line(
            "Connections",
            "assistant.connection",
            "assistant.show",
            "Connection",
            "The one in use is the one @Moody asks".into(),
            format!("{}{in_use}", c.name),
            pick("assistant.show", "connection"),
        )
        .picked(c.id.clone(), "", false);
        const SHOWN: &str = "The connection shown";
        let used = match assistant.is_used(&c.id) {
            true => line(SHOWN, "assistant.used", "assistant.use", "In use", String::new(), "@Moody asks it".into(), Kind::Told),
            false => line(
                SHOWN,
                "assistant.used",
                "assistant.use",
                "In use",
                String::new(),
                "Not in use".into(),
                Kind::Run { command: "assistant.use", label: "Use it", hint: "Enter makes it the one @Moody asks" },
            ),
        };
        let name = line(
            SHOWN,
            "assistant.name",
            "assistant.rename",
            "Name",
            String::new(),
            c.name.clone(),
            typed("assistant.rename", "name", false),
        )
        .picked(c.name.clone(), "", false);
        let format = line(
            SHOWN,
            "assistant.format",
            "assistant.set_format",
            "Format",
            match c.format {
                moody_assistant::Format::OpenAi => "Chat completions: the local servers and most hosted ones",
                moody_assistant::Format::Anthropic => "The Messages API, for Claude",
            }
            .into(),
            c.format.label().into(),
            pick("assistant.set_format", "format"),
        )
        .picked(c.format.key(), "", false);
        let reach = match (c.address.is_empty(), c.is_local()) {
            (true, _) => "Where the service answers".to_string(),
            (false, true) => "On this computer or network: nothing asked of it leaves".to_string(),
            (false, false) => {
                format!("Hosted at {}: it asks before it is first sent anything, and then sends only text", c.host())
            }
        };
        let path = match c.format {
            moody_assistant::Format::OpenAi => "Up to where /chat/completions is added",
            moody_assistant::Format::Anthropic => "The host: /v1/messages is added to it",
        };
        let address = line(
            SHOWN,
            "assistant.address",
            "assistant.set_address",
            "Address",
            format!("{reach}. {path}"),
            if c.address.is_empty() { "None".into() } else { c.address.clone() },
            typed("assistant.set_address", "address", false),
        )
        .picked(c.address.clone(), "", false);
        let listed = assistant.models.get(&c.id).filter(|models| !models.is_empty());
        let model_doc = match (c.no_tools, listed) {
            (true, _) => "It refused tools: it answers from what it is sent, without proposals".to_string(),
            (false, Some(models)) => format!("One of the {} it lists", models.len()),
            (false, None) => "As the service lists it: Test asks for the list".into(),
        };
        let model_kind = match listed {
            Some(_) => pick("assistant.set_model", "model"),
            None => typed("assistant.set_model", "model", false),
        };
        let model = line(
            SHOWN,
            "assistant.model",
            "assistant.set_model",
            "Model",
            model_doc,
            if c.model.is_empty() { "None chosen".into() } else { c.model.clone() },
            model_kind,
        )
        .picked(c.model.clone(), "", false);
        let key = line(
            SHOWN,
            "assistant.key",
            "",
            "Key",
            "Kept in the system's keychain, never in a file, and read from it only to be sent (Test reads it). A local server needs none"
                .into(),
            assistant.key_shown(&c.id),
            typed("assistant.set_key", "key", true),
        );
        let tested = assistant.tested.get(&c.id).cloned().unwrap_or_default();
        let test = line(
            SHOWN,
            "assistant.test",
            "assistant.test",
            "Test",
            "Asks the service for the models it has".into(),
            tested,
            Kind::Run { command: "assistant.test", label: "Test", hint: "Enter asks the service for its models" },
        );
        let remove = line(
            SHOWN,
            "assistant.remove",
            "assistant.remove",
            "Remove",
            "Takes it away, and its key from the keychain".into(),
            String::new(),
            Kind::Run { command: "assistant.remove", label: "Remove", hint: "Enter removes it" },
        );
        vec![shown, new, used, name, format, address, model, key, test, remove]
    }

    /// The lines of `place` that `query` finds by name, by what is written beside it, in
    /// their explanation or by the name of the place, best first (`strict`); all of them
    /// in their own order when nothing is typed.
    fn place_lines(&self, place: Place, query: &str, by_key: Option<Chord>) -> Vec<Line> {
        let lines = match place {
            Place::Keys => return self.key_lines(query, by_key),
            Place::Section("Updates") => self.update_lines(),
            Place::Section("Voice") => self.voice_lines(),
            Place::Section(section) => self.section_lines(section),
            Place::Assistant => self.assistant_lines(),
            Place::Audio => self.audio_lines(),
            Place::Project => self.project_lines(),
        };
        if query.is_empty() {
            return lines;
        }
        // "audio" finds all of Audio.
        let placed = if query.len() >= 3 { place.name() } else { "" };
        let score = |line: &Line| strict(query, line.title, line.tag, &[line.also, &line.doc, placed]);
        let mut found: Vec<(i32, usize, Line)> =
            lines.into_iter().enumerate().filter_map(|(n, line)| Some((score(&line)?, n, line))).collect();
        found.sort_by_key(|(score, n, _)| (-score, *n));
        found.into_iter().map(|(_, _, line)| line).collect()
    }

    /// What the window lists now: a place, or what the search finds in all of them, place
    /// by place.
    fn settings_lines(&self, window: &SettingsWindow) -> Vec<Line> {
        let query = window.query.text().trim().to_lowercase();
        match query.is_empty() {
            true => self.place_lines(window.place, "", window.by_key),
            false => Place::all().into_iter().flat_map(|place| self.place_lines(place, &query, window.by_key)).collect(),
        }
    }

    /// What an action is called, for a note.
    pub(crate) fn title_of(&self, id: &str) -> String {
        self.entry_of(id).map_or_else(|| id.to_string(), |entry| entry.title.trim_end_matches('…').to_string())
    }

    /// Enter or a click on a line's value: a setting of a few values takes the next, any
    /// other opens its field, an action waits for its key, a line of Audio or Project
    /// opens its list or runs its command.
    fn settings_change(&mut self, window: &mut SettingsWindow, line: &Line) {
        match line.kind {
            Kind::Key => {
                let Some(entry) = self.entry_of(line.id) else { return };
                match entry.asks(&serde_json::Value::Null) {
                    true => {
                        let title = self.title_of(line.id);
                        window.note = format!("{title} needs options: choose them in the palette, and bind it there");
                    }
                    false => {
                        window.note.clear();
                        window.mode = Mode::Bind { entry, taken: None, stepped: None };
                    }
                }
            }
            Kind::Switched => {
                let row = window.layout.rows.iter().find(|row| row.index == window.selected);
                let tag = row.and_then(|row| row.switches.first()).map(|(rect, _)| *rect);
                if let (Some(rect), Some(bind)) = (tag, line.switches.first()) {
                    self.open_switch_menu(window, rect, bind);
                }
            }
            Kind::Setting => {
                let Some(def) = settings::def(line.id) else { return };
                let current = self.settings.get(def.key).map_or_else(String::new, |value| value.show());
                match def.shape {
                    Shape::Choice(choices) => {
                        let next = choices.iter().position(|choice| *choice == current).map_or(0, |at| (at + 1) % choices.len());
                        self.settings_set(window, def.key, &json!(choices[next]));
                    }
                    _ => {
                        window.note.clear();
                        window.mode = Mode::Edit { key: def.key, field: TextField::selected(current) };
                    }
                }
            }
            Kind::Typed { secret, .. } => {
                window.note.clear();
                let current = if secret { String::new() } else { line.raw.clone() };
                window.mode = Mode::Edit { key: line.id, field: TextField::selected(current) };
            }
            Kind::Pick { command, param, .. } => {
                // The list the palette gives for the same command.
                let choices = (self.audio_choices(command, param))
                    .or_else(|| self.assistant_choices(command, param))
                    .or_else(|| self.template_name_choices(command, param))
                    .unwrap_or_default();
                let current = choices.iter().position(|choice| choice.value == line.raw);
                window.note.clear();
                window.mode = Mode::Pick {
                    id: line.id,
                    kind: line.kind,
                    choices,
                    at: current.unwrap_or(0),
                    current,
                    scroll: 0.0,
                    reveal: true,
                };
            }
            Kind::Run { command, .. } => self.settings_run(window, command, json!({})),
            Kind::Reveal => {
                if let Some((_, dir)) = self.project_place() {
                    window.note = dir.display().to_string();
                    self.reveal(dir);
                }
            }
            Kind::Told => {}
        }
    }

    /// What was typed in the field of the line `id`: a setting written, or the command of a
    /// typed line run. Returns whether the field can close.
    fn settings_typed(&mut self, window: &mut SettingsWindow, id: &str, typed: &str) -> bool {
        let kind = self.settings_lines(window).into_iter().find(|line| line.id == id).map(|line| line.kind);
        match kind {
            Some(Kind::Typed { command, param, .. }) => {
                self.settings_run(window, command, json!({ param: typed }));
                true
            }
            _ => self.settings_set(window, id, &json!(typed)),
        }
    }

    /// Writes a setting to the file. Returns whether it could.
    fn settings_set(&mut self, window: &mut SettingsWindow, key: &str, value: &Value) -> bool {
        let done = self.set_setting(key, value);
        let ok = done.is_ok();
        window.note = match done {
            Ok(said) | Err(said) => said,
        };
        ok
    }

    /// Runs a command for a line of Audio or Project, as the palette would. What the
    /// status line says of it is said here too, now and when the answer comes later (a
    /// device that would not open, a latency measured).
    fn settings_run(&mut self, window: &mut SettingsWindow, command: &str, args: Value) {
        let before = std::mem::take(&mut self.message);
        self.run_command(command, args);
        window.note = self.message.clone();
        if self.message.is_empty() {
            self.message = before;
        }
        window.heard = self.message.clone();
        window.listen = true;
    }

    /// What another button of a line of Audio does.
    fn settings_act(&mut self, window: &mut SettingsWindow, act: Option<Act>) {
        window.note.clear();
        match act {
            Some(Act::TestSound(on)) => {
                if let Err(e) = self.engine.test_sound(on) {
                    window.note = e.to_string();
                }
            }
            Some(Act::CheckLevels) => {
                self.check_levels = true;
                // An input that does not open is said here.
                window.listen = true;
            }
            Some(Act::Buffer(frames)) => {
                self.settings_run(window, "audio.set_buffer", pick_args("frames", &frames.to_string(), None))
            }
            None => {}
        }
    }

    /// Takes a choice of the open list.
    fn settings_pick(&mut self, window: &mut SettingsWindow, index: usize) {
        let Mode::Pick { kind, choices, .. } = std::mem::replace(&mut window.mode, Mode::Browse) else { return };
        if let (Kind::Pick { command, param, with, .. }, Some(choice)) = (kind, choices.get(index)) {
            self.settings_run(window, command, pick_args(param, &choice.value, with));
        }
    }

    /// Puts a line back to its default: a setting's value, an action's key, or what a
    /// line of Audio or Project is when nothing is chosen.
    fn settings_reset(&mut self, window: &mut SettingsWindow, line: &Line) {
        let id = line.id;
        match line.kind {
            Kind::Setting => {
                self.settings_set(window, id, &Value::Null);
            }
            Kind::Key => {
                let keys = self.keymap.default_keys(id);
                window.note = match keymap::reset_binds(&self.keymap_path, id, &keys) {
                    Ok(()) => {
                        self.load_keymap();
                        match self.keymap.shown(id) {
                            Some((chord, _)) => format!("{} is {chord} again", self.title_of(id)),
                            None => format!("{} has no key again", self.title_of(id)),
                        }
                    }
                    Err(why) => why,
                };
            }
            // Only when it differs: choosing a device again would open it again.
            Kind::Pick { command, param, reset, with } if line.changed => {
                self.settings_run(window, command, pick_args(param, reset, with))
            }
            _ => {}
        }
    }

    /// Takes the key an action shows away from it.
    fn settings_unbind(&mut self, window: &mut SettingsWindow, id: &'static str) {
        let Some((chord, context)) = self.keymap.shown(id) else {
            window.note = format!("{} has no key", self.title_of(id));
            return;
        };
        // A key of the file goes with its line; a built-in one is turned off in the file.
        let off = !self.keymap.in_file(chord, context);
        window.note = match keymap::remove_bind(&self.keymap_path, chord, context, off) {
            Ok(()) => {
                self.load_keymap();
                match self.keymap.shown(id) {
                    Some((left, _)) => format!("{chord} no longer runs {}; {left} still does", self.title_of(id)),
                    None => format!("{chord} no longer runs {}", self.title_of(id)),
                }
            }
            Err(why) => why,
        };
    }

    /// Opens the menu of the switch `bind` under its tag; what it changes is said in the foot.
    fn open_switch_menu(&mut self, window: &mut SettingsWindow, tag: Rect, bind: &MidiBind) {
        window.note.clear();
        (window.heard, window.listen) = (self.message.clone(), true);
        self.midi_actions.menu = Some(bind.clone());
        self.open_context_on(tag.left_bottom(), crate::context::Target::Switch);
    }

    /// Whether an action waits here for its key or its switch.
    pub(crate) fn settings_binds(&self) -> bool {
        self.settings_window.as_ref().is_some_and(|window| matches!(window.mode, Mode::Bind { .. }))
    }

    /// `came` was stepped on: the action that waits is run by it.
    pub(crate) fn settings_steps(&mut self, came: Came) {
        let Some(mut window) = self.settings_window.take() else { return };
        if let Mode::Bind { entry, stepped, .. } = &mut window.mode {
            window.note = match self.bind_switch(came, entry.id, &Value::Null, *stepped == Some(came.0)) {
                Stepped::Asks(said) => {
                    *stepped = Some(came.0);
                    said
                }
                Stepped::Bound(said) | Stepped::Failed(said) => {
                    window.mode = Mode::Browse;
                    said
                }
            };
        }
        self.settings_window = Some(window);
    }

    /// Goes to a place: shows it, or during a search moves the highlight to the first of
    /// what was found in it.
    fn settings_go(&mut self, window: &mut SettingsWindow, place: Place) {
        if window.query.text().trim().is_empty() {
            return window.show(place);
        }
        match self.settings_lines(window).iter().position(|line| line.place == place) {
            Some(at) => {
                (window.selected, window.reveal) = (at, true);
                window.note.clear();
            }
            None => window.note = format!("Nothing in {} matches", place.name()),
        }
    }

    /// Tab: the next place, or the one before; during a search, of those with something
    /// found in them.
    fn settings_step(&mut self, window: &mut SettingsWindow, back: bool) {
        let (places, current) = match window.query.text().trim().is_empty() {
            true => (Place::all(), Some(window.place)),
            false => {
                let lines = self.settings_lines(window);
                let mut places: Vec<Place> = lines.iter().map(|line| line.place).collect();
                places.dedup();
                (places, lines.get(window.selected).map(|line| line.place))
            }
        };
        let Some(at) = current.and_then(|current| places.iter().position(|place| *place == current)) else { return };
        let next = places[(at + if back { places.len() - 1 } else { 1 }) % places.len()];
        self.settings_go(window, next);
    }

    /// While the settings window is open, all typing goes to it.
    pub(crate) fn settings_input(&mut self, events: &[egui::Event]) {
        let Some(mut window) = self.settings_window.take() else { return };
        // A key pressed to be bound, or in an open list, also arrives as the letter it
        // types: not for the search.
        let taken = matches!(window.mode, Mode::Bind { .. } | Mode::Pick { .. } | Mode::Find);
        for event in events {
            let open = match event {
                egui::Event::Text(_) if taken => true,
                egui::Event::Text(text) | egui::Event::Paste(text) => {
                    let text = text.replace(['\n', '\r'], " ");
                    match &mut window.mode {
                        Mode::Browse => {
                            window.query.insert(&text);
                            (window.selected, window.scroll) = (0, 0.0);
                        }
                        Mode::Edit { field, .. } => field.insert(&text),
                        Mode::Bind { .. } | Mode::Pick { .. } | Mode::Find => {}
                    }
                    window.note.clear();
                    window.listen = false;
                    true
                }
                egui::Event::Key { key, physical_key, pressed: true, repeat, modifiers } => {
                    self.settings_key(&mut window, physical_key.unwrap_or(*key), *modifiers, *repeat)
                }
                _ => true,
            };
            if !open {
                return;
            }
        }
        self.settings_window = Some(window);
    }

    /// A key pressed in the settings window. Returns whether it stays open.
    fn settings_key(&mut self, window: &mut SettingsWindow, key: Key, modifiers: Modifiers, repeat: bool) -> bool {
        match &mut window.mode {
            Mode::Browse => {
                let lines = self.settings_lines(window);
                let line = lines.get(window.selected);
                match (key, line) {
                    (Key::R, Some(line)) if modifiers.command => self.settings_reset(window, line),
                    (Key::U, Some(line)) if modifiers.command && matches!(line.kind, Kind::Key) => {
                        self.settings_unbind(window, line.id)
                    }
                    _ => {
                        let typed = window.query.text().len();
                        if window.query.key(key, modifiers) {
                            if window.query.text().len() != typed {
                                (window.selected, window.scroll) = (0, 0.0);
                            }
                            return true;
                        }
                        match (key, line) {
                            // A key found is let go first; then the window closes.
                            (Key::Escape, _) if window.by_key.is_some() => Self::unfind_key(window),
                            (Key::Escape, _) => return false,
                            (Key::ArrowDown, _) => {
                                window.selected = (window.selected + 1).min(lines.len().saturating_sub(1));
                                window.reveal = true;
                            }
                            (Key::ArrowUp, _) => {
                                window.selected = window.selected.saturating_sub(1);
                                window.reveal = true;
                            }
                            (Key::Tab, _) => self.settings_step(window, modifiers.shift),
                            (Key::Enter, Some(line)) => self.settings_change(window, line),
                            _ => {}
                        }
                    }
                }
            }
            Mode::Edit { key: setting, field } => {
                if field.key(key, modifiers) {
                    return true;
                }
                match key {
                    Key::Escape => window.mode = Mode::Browse,
                    Key::Enter => {
                        let (setting, typed) = (*setting, field.text().to_string());
                        if self.settings_typed(window, setting, &typed) {
                            window.mode = Mode::Browse;
                        }
                    }
                    _ => {}
                }
            }
            Mode::Pick { choices, at, reveal, .. } => match key {
                Key::Escape => window.mode = Mode::Browse,
                Key::ArrowDown => (*at, *reveal) = ((*at + 1).min(choices.len().saturating_sub(1)), true),
                Key::ArrowUp => (*at, *reveal) = (at.saturating_sub(1), true),
                Key::Enter => {
                    let at = *at;
                    self.settings_pick(window, at);
                }
                _ => {}
            },
            Mode::Find => {
                if key == Key::Escape {
                    window.note.clear();
                    window.mode = Mode::Browse;
                } else if !repeat && !is_modifier(key) {
                    self.find_key(window, Chord::of(modifiers, key));
                }
            }
            Mode::Bind { entry, taken, .. } => {
                if key == Key::Escape {
                    window.note.clear();
                    window.mode = Mode::Browse;
                } else if !repeat && !is_modifier(key) {
                    let chord = Chord::of(modifiers, key);
                    // A binding of the file is the key's everywhere: what it does in the
                    // editor is lost with what it does in the timeline, and said with it.
                    match self.key_does(chord, Some(entry.id)) {
                        // The key does something else: say so, and take it only when it is
                        // pressed a second time.
                        Some(does) if *taken != Some(chord) => {
                            *taken = Some(chord);
                            window.note = format!("{chord} is {does}. Press it again to move it here, or another key");
                        }
                        _ => {
                            let entry = *entry;
                            let done = keymap::write_bind(&self.keymap_path, chord, entry.id, &Value::Null);
                            self.load_keymap();
                            // A binding the file limits to the editor is still above it there.
                            let kept = self.keymap.lookup(chord, Context::MidiEditor).filter(|bind| bind.action != entry.id);
                            window.note = match (done, kept.map(|bind| self.title_of(&bind.action))) {
                                (Ok(()), Some(kept)) => {
                                    format!("{chord} is now {}; in the editor it stays {kept}", self.title_of(entry.id))
                                }
                                (Ok(()), None) => format!("{chord} is now {}", self.title_of(entry.id)),
                                (Err(why), _) => why,
                            };
                            window.mode = Mode::Browse;
                        }
                    }
                }
            }
        }
        true
    }

    /// What `chord` runs, in the timeline and in the editor, leaving out `except`: "Show or
    /// hide all lanes", "Split notes in the editor".
    fn key_does(&self, chord: Chord, except: Option<&str>) -> Option<String> {
        let does = |context| {
            let bind = self.keymap.lookup(chord, context).filter(|bind| Some(bind.action.as_str()) != except);
            bind.map(|bind| self.title_of(&bind.action))
        };
        let other = does(Context::Timeline);
        let editor = does(Context::MidiEditor).filter(|title| Some(title) != other.as_ref());
        match (other, editor) {
            (Some(other), Some(editor)) => Some(format!("{other} and, in the editor, {editor}")),
            (Some(other), None) => Some(other),
            (None, Some(editor)) => Some(format!("{editor} in the editor")),
            (None, None) => None,
        }
    }

    /// Keys lists only what `chord` runs, and the note says it.
    fn find_key(&self, window: &mut SettingsWindow, chord: Chord) {
        window.by_key = Some(chord);
        window.mode = Mode::Browse;
        window.query = TextField::default();
        window.show(Place::Keys);
        (window.selected, window.scroll) = (0, 0.0);
        window.note = match self.key_does(chord, None) {
            Some(does) => format!("{chord} is {does}"),
            None => format!("{chord} does nothing yet: press an action's key to give it {chord}"),
        };
    }

    /// Every key is listed again.
    fn unfind_key(window: &mut SettingsWindow) {
        window.by_key = None;
        window.note.clear();
        (window.selected, window.scroll) = (0, 0.0);
    }

    /// A press in the window, on what the last frame drew.
    fn settings_press(&mut self, window: &mut SettingsWindow, p: egui::Pos2) {
        window.listen = false;
        // A click on a choice of the open list takes it; one anywhere else only closes it.
        if matches!(window.mode, Mode::Pick { .. }) {
            match window.menu.iter().find(|(rect, _)| rect.contains(p)).map(|(_, index)| *index) {
                Some(index) => {
                    self.did(places::SET_CHOICE, Gest::Click);
                    self.settings_pick(window, index);
                }
                None => {
                    self.did(places::SET_BESIDE_LIST, Gest::Click);
                    window.mode = Mode::Browse;
                }
            }
            return;
        }
        // What was being typed is kept, as far as it can be, by a press elsewhere; a key
        // being waited for is not waited for any longer.
        let finding = matches!(window.mode, Mode::Find);
        match std::mem::replace(&mut window.mode, Mode::Browse) {
            Mode::Edit { key, field } => {
                if window.layout.rows.iter().any(|row| row.id == key && row.control.contains(p)) {
                    self.press_on(places::SET_TYPED);
                    window.mode = Mode::Edit { key, field };
                    return;
                }
                self.settings_typed(window, key, field.text());
            }
            Mode::Bind { .. } | Mode::Find => window.note.clear(),
            Mode::Browse | Mode::Pick { .. } => {}
        }
        // Find by key: waits for a key, or stops waiting; its cross lists every key again.
        if window.layout.find_clear.is_some_and(|r| r.contains(p)) {
            self.did(places::SET_FIND_CLEAR, Gest::Click);
            return Self::unfind_key(window);
        }
        if window.layout.find_key.is_some_and(|r| r.contains(p)) {
            self.did(places::SET_FIND_KEY, Gest::Click);
            if !finding {
                window.mode = Mode::Find;
                window.note = "Press the key to find what it does".into();
            }
            return;
        }
        if let Some(place) = window.layout.places.iter().find(|tab| tab.rect.contains(p)).map(|tab| tab.place) {
            self.did(places::SET_PLACE, Gest::Click);
            return self.settings_go(window, place);
        }
        let Some(row) = window.layout.rows.iter().find(|row| row.rect.contains(p)).cloned() else {
            return self.did(places::SET_REST, Gest::Click);
        };
        // What the press is on in the row, by what the row's value is.
        let on_value = match self.settings_lines(window).get(row.index).filter(|line| line.id == row.id).map(|line| line.kind) {
            _ if row.reset.is_some_and(|reset| reset.contains(p)) => places::SET_RESET,
            _ if row.remove.is_some_and(|remove| remove.contains(p)) => places::SET_REMOVE,
            _ if row.buttons.iter().any(|(rect, _)| rect.contains(p)) => places::SET_RUN,
            _ if row.switches.iter().any(|(rect, _)| rect.contains(p)) => places::SET_SWITCH,
            _ if !row.control.contains(p) => places::SET_ROW,
            _ if !row.choices.is_empty() => places::SET_CHOICES,
            Some(Kind::Setting | Kind::Typed { .. }) => places::SET_TYPED,
            Some(Kind::Key) => places::SET_KEY,
            Some(Kind::Pick { .. }) => places::SET_LISTED,
            Some(Kind::Run { .. } | Kind::Reveal) => places::SET_RUN,
            Some(Kind::Told | Kind::Switched) | None => places::SET_ROW,
        };
        self.did(on_value, Gest::Click);
        window.selected = row.index;
        let lines = self.settings_lines(window);
        let Some(line) = lines.get(row.index).filter(|line| line.id == row.id) else { return };
        if row.reset.is_some_and(|reset| reset.contains(p)) {
            self.settings_reset(window, line);
        } else if row.remove.is_some_and(|remove| remove.contains(p)) {
            self.settings_unbind(window, row.id);
        } else if let Some(at) = row.switches.iter().position(|(rect, _)| rect.contains(p)) {
            if let Some(bind) = line.switches.get(at) {
                self.open_switch_menu(window, row.switches[at].0, bind);
            }
        } else if let Some(at) = row.buttons.iter().position(|(rect, _)| rect.contains(p)) {
            let act = line.buttons.get(at).map(|(_, act)| *act);
            self.settings_act(window, act);
        } else if let Some(at) = row.choices.iter().position(|(rect, _)| rect.contains(p)) {
            match (line.kind, line.options.get(at)) {
                // Only another: choosing a device's settings again would open it again.
                (Kind::Pick { command, param, with, .. }, Some((_, raw))) if *raw != line.raw => {
                    self.settings_run(window, command, pick_args(param, raw, with))
                }
                (Kind::Pick { .. }, _) => {}
                _ => {
                    self.settings_set(window, row.id, &json!(row.choices[at].1));
                }
            }
        } else if row.control.contains(p) {
            self.settings_change(window, line);
        }
    }

    /// Draws the settings window over the window and takes the clicks on it. A click
    /// anywhere else closes it.
    pub(crate) fn settings_ui(&mut self, ctx: &egui::Context) {
        let Some(mut window) = self.settings_window.take() else { return };
        let pointer = self.pointer_in(crate::pointer::Part::Settings, ctx.content_rect());
        let (wheel, now) = (scroll::wheel(&self.turned(&pointer)), pointer.now);
        if let Some(p) = pointer.press() {
            if !window.layout.frame.is_positive() {
                // Not drawn yet: there is nothing to press.
                self.press_on(places::SET_REST);
            } else if !window.layout.frame.contains(p) {
                self.did(places::SET_BESIDE, Gest::Click);
                return;
            } else {
                self.settings_press(&mut window, p);
            }
        }
        if wheel.y != 0.0 {
            let list = matches!(window.mode, Mode::Pick { .. });
            self.did(if list { places::SET_LIST_OPEN } else { places::SET_OPEN }, Gest::Wheel);
        }
        if self.message != window.heard {
            window.heard = self.message.clone();
            if window.listen {
                window.note = window.heard.clone();
            }
        }

        let t = self.theme.clone();
        let screen = ctx.content_rect();
        let frame =
            Rect::from_center_size(screen.center(), vec2(WIDTH.min(screen.width() - 32.0), HEIGHT.min(screen.height() - 64.0)));
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("settings-window")));
        painter.rect_filled(screen, 0.0, t.scrim);
        painter.rect_filled(frame, 8.0, t.panel);
        painter.rect_stroke(frame, 8.0, Stroke::new(1.0, t.line), egui::StrokeKind::Outside);
        let painter = painter.with_clip_rect(frame);
        let (body, small, mono) = (FontId::proportional(13.0), FontId::proportional(11.0), FontId::monospace(10.0));
        let width_of = |text: &str, font: &FontId| painter.layout_no_wrap(text.to_string(), font.clone(), t.text).size().x;
        // The column of places, then the list: its text starts at `left`.
        let side = frame.left() + SIDE_W;
        let (left, right) = (side + PAD, frame.right() - PAD);

        // The head: the window's name over the places, then the search.
        let head_y = frame.top() + HEAD_H * 0.5;
        painter.text(pos2(frame.left() + 18.0, head_y), Align2::LEFT_CENTER, "Settings", crate::kit::font::bold(14.0), t.text);
        let search = Rect::from_min_max(pos2(left, head_y - 13.0), pos2(right, head_y + 13.0));
        // Edged quietly while browsing too: the search has the keys whenever nothing else does.
        form::field_box(&painter, &t, search, false);
        let at = pos2(search.left() + 10.0, head_y);
        let browsing = matches!(window.mode, Mode::Browse);
        if window.query.is_empty() {
            painter.text(at, Align2::LEFT_CENTER, "Search every setting, device and key", body.clone(), t.faint);
            if browsing {
                painter
                    .line_segment([pos2(at.x - 2.0, head_y - 8.0), pos2(at.x - 2.0, head_y + 8.0)], Stroke::new(1.0, t.accent));
            }
        } else if browsing {
            window.query.paint(&painter, at, body.clone(), t.text, t.accent, t.selection());
        } else {
            painter.text(at, Align2::LEFT_CENTER, window.query.text(), body.clone(), t.text);
        }
        painter.line_segment(
            [pos2(frame.left(), frame.top() + HEAD_H), pos2(frame.right(), frame.top() + HEAD_H)],
            Stroke::new(1.0, t.line),
        );

        // The problems of the files stand above the foot, whichever place is shown.
        let mut problems = self.config_problems();
        if problems.len() > PROBLEMS {
            let more = problems.len() - (PROBLEMS - 1);
            problems.truncate(PROBLEMS - 1);
            problems.push(format!("and {more} more in the files"));
        }
        let band_h = if problems.is_empty() { 0.0 } else { problems.len() as f32 * PROBLEM_H + 8.0 };
        let foot = frame.bottom() - FOOT_H;
        let list = Rect::from_min_max(pos2(side + 1.0, frame.top() + HEAD_H + 1.0), pos2(frame.right(), foot - band_h));
        painter.line_segment([pos2(side, list.top()), pos2(side, list.bottom())], Stroke::new(1.0, t.line));

        let lines = self.settings_lines(&window);
        let searching = !window.query.text().trim().is_empty();
        window.selected = window.selected.min(lines.len().saturating_sub(1));
        // The devices stay fresh while they are looked at: one plugged in shows up.
        if lines.iter().any(|line| line.place == Place::Audio) {
            if now - window.asked >= 1.0 {
                window.asked = now;
                self.engine.refresh_devices();
            }
            let moving = self.engine.testing_sound() || self.playing;
            ctx.request_repaint_after(std::time::Duration::from_millis(if moving { 33 } else { 500 }));
        } else {
            // The input opened for its levels is let go with them.
            self.check_levels = false;
        }

        // A heading over each place's lines, each as tall as it needs, scrolled by points.
        let mut blocks = Vec::new();
        if !searching {
            blocks.push(Block::Head(window.place));
        }
        for (n, line) in lines.iter().enumerate() {
            if searching && (n == 0 || lines[n - 1].place != line.place) {
                blocks.push(Block::Head(line.place));
            }
            // A place's groups are named while it shows whole, not among what was found.
            if !searching && !line.group.is_empty() && (n == 0 || lines[n - 1].group != line.group) {
                blocks.push(Block::Group(line.group));
            }
            blocks.push(Block::Line(n));
        }
        let audio = |line: &Line| line.place == Place::Audio;
        let text_w = |line: &Line| list.width() - 2.0 * PAD - if audio(line) { AUDIO_W } else { CONTROLS_W } - 12.0;
        let docs: Vec<Option<std::sync::Arc<egui::Galley>>> = lines
            .iter()
            .map(|line| {
                let ink = if line.bad { t.armed } else { t.dim };
                (!line.doc.is_empty()).then(|| painter.layout(line.doc.clone(), small.clone(), ink, text_w(line)))
            })
            .collect();
        let heights = blocks.iter().map(|block| match block {
            Block::Head(_) => HEADING_H,
            Block::Group(_) => GROUP_H,
            // Under the explanation as much room as over the name: the name's glyphs sit low in
            // their line, the explanation's last line has only its descenders below.
            Block::Line(n) => {
                let line = &lines[*n];
                let least = if audio(line) { AUDIO_ROW_H } else { ROW_H };
                let told = docs[*n].as_ref().map_or(least, |doc| 10.0 + 18.0 + doc.size().y + 15.0);
                if audio(line) { told.max(BOX_H + line.under() + 16.0) } else { told }
            }
        });
        let spans = Spans::stacked(heights, 0.0, 0.0);
        let room = list.height();
        // The wheel is the open list's while there is one.
        let picking = match &window.mode {
            Mode::Pick { id, .. } => Some(*id),
            _ => None,
        };
        let turned = if picking.is_some() { 0.0 } else { wheel.y };
        window.scroll = (window.scroll - turned).clamp(0.0, spans.most(room));
        if std::mem::take(&mut window.reveal)
            && let Some(at) = blocks.iter().position(|block| matches!(block, Block::Line(n) if *n == window.selected))
        {
            let (mut start, end) = spans.spans[at];
            // The heading over a place's first line comes into sight with it.
            if at > 0 && matches!(blocks[at - 1], Block::Head(_)) {
                start = spans.spans[at - 1].0;
            }
            window.scroll = spans.reveal(room, window.scroll, start, end);
        }
        let binding = match &window.mode {
            Mode::Bind { entry, .. } => Some(entry.id),
            _ => None,
        };
        let (mut rows, mut heads) = (Vec::new(), Vec::new());
        let p_over = pointer.over.unwrap_or(pos2(f32::NEG_INFINITY, f32::NEG_INFINITY));
        let (mut find_key, mut find_clear) = (None, None);
        // The lines are cut by the list's edges, and only what is in sight of one is clicked.
        let outer = painter.clone();
        let painter = scroll::view(&outer, list, scroll::Axis::Down);
        for (b, place) in spans.place(room, window.scroll).into_iter().enumerate() {
            let Some(y) = place else { continue };
            let rect =
                Rect::from_min_size(pos2(list.left(), list.top() + y), vec2(list.width(), spans.spans[b].1 - spans.spans[b].0));
            let n = match blocks[b] {
                Block::Head(place) => {
                    if b > 0 {
                        painter.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, t.line));
                    }
                    painter.text(
                        pos2(left + 6.0, rect.top() + 24.0),
                        Align2::LEFT_CENTER,
                        place.name(),
                        crate::kit::font::bold(15.0),
                        t.text,
                    );
                    painter.text(pos2(left + 6.0, rect.top() + 43.0), Align2::LEFT_CENTER, place.kept(), small.clone(), t.dim);
                    if place == Place::Keys {
                        // Find by key, at the heading's right: what a key does, found by
                        // pressing it rather than by spelling it in the search.
                        let mid = rect.top() + 24.0;
                        let finding = matches!(window.mode, Mode::Find);
                        let label = match (finding, window.by_key) {
                            (true, _) => "Press a key".to_string(),
                            (false, Some(chord)) => format!("Key {chord}"),
                            (false, None) => "Find by key".to_string(),
                        };
                        let w = width_of(&label, &small) + 20.0;
                        let mut end = right - 6.0;
                        if window.by_key.is_some() && !finding {
                            let cross = Rect::from_center_size(pos2(end - 9.0, mid), vec2(18.0, 18.0));
                            crate::kit::button::close(&painter, &t, cross, crate::kit::State::hovered(cross, pointer.over));
                            find_clear = Some(cross.intersect(list));
                            end = cross.left() - 2.0;
                        }
                        let button = Rect::from_min_max(pos2(end - w, mid - 11.0), pos2(end, mid + 11.0));
                        let on = finding || window.by_key.is_some();
                        crate::kit::button::text(
                            &painter,
                            &t,
                            button,
                            &label,
                            crate::kit::State::hovered(button, pointer.over),
                            on,
                        );
                        find_key = Some(button.intersect(list));
                    }
                    heads.push((place, rect.intersect(list)));
                    continue;
                }
                Block::Group(name) => {
                    let foot = rect.bottom() - 1.0;
                    let at = Rect::from_min_max(pos2(left + 6.0, foot - 18.0), pos2(right - 6.0, foot));
                    crate::kit::menu::heading_at(&painter, at, name, t.faint);
                    painter.line_segment([at.left_bottom(), at.right_bottom()], Stroke::new(1.0, t.line));
                    continue;
                }
                Block::Line(n) => n,
            };
            let line = &lines[n];
            if n == window.selected {
                painter.rect_filled(rect.shrink2(vec2(6.0, 1.0)), 5.0, t.line);
            }
            // The value and what puts it back, from the right edge leftwards.
            let mid = if line.doc.is_empty() { rect.center().y } else { rect.top() + 20.0 };
            let edge = right - 6.0;
            let (mut choices, mut buttons) = (Vec::new(), Vec::new());
            let boxed = |control: Rect, lit: bool| form::field_box(&painter, &t, control, lit);
            let control = if !line.choices.is_empty() || !line.options.is_empty() {
                let named: Vec<&str> = match line.options.is_empty() {
                    true => line.choices.to_vec(),
                    false => line.options.iter().map(|(label, _)| label.as_str()).collect(),
                };
                let mut widths: Vec<f32> = named.iter().map(|choice| width_of(choice, &small) + 18.0).collect();
                // The buffer sizes fill their column, each as much wider or narrower.
                if line.control_w > PICK_W {
                    let more = (line.control_w - widths.iter().sum::<f32>()) / widths.len() as f32;
                    widths.iter_mut().for_each(|width| *width += more);
                }
                let control = Rect::from_min_max(pos2(edge - widths.iter().sum::<f32>(), mid - 12.0), pos2(edge, mid + 12.0));
                let mut x = control.left();
                for (choice, width) in named.into_iter().zip(widths) {
                    let part = Rect::from_min_max(pos2(x, control.top()), pos2(x + width, control.bottom()));
                    let button = part.shrink2(vec2(form::CHOICE_GAP / 2.0, 0.0));
                    let state = State::hovered(button, pointer.over);
                    form::choice(&painter, &t, button, choice, choice == line.value, state);
                    choices.push((part, choice.to_string()));
                    x += width;
                }
                control
            } else {
                match line.kind {
                    Kind::Key => {
                        let waiting = binding == Some(line.id);
                        let (label, ink) = match (waiting, line.value.is_empty()) {
                            (true, _) => ("Press a key, or step on a switch", t.text),
                            (false, true) => ("no key", t.faint),
                            (false, false) => (line.value.as_str(), t.text),
                        };
                        let control = Rect::from_min_max(
                            pos2(edge - (width_of(label, &small) + 18.0).max(40.0), mid - 11.0),
                            pos2(edge, mid + 11.0),
                        );
                        boxed(control, waiting);
                        painter.text(control.center(), Align2::CENTER_CENTER, label, small.clone(), ink);
                        control
                    }
                    Kind::Setting | Kind::Typed { .. } => {
                        let width = match line.kind {
                            Kind::Typed { .. } => 230.0,
                            _ if line.wide => 170.0,
                            _ => 110.0,
                        };
                        let control = Rect::from_min_max(pos2(edge - width, mid - 12.0), pos2(edge, mid + 12.0));
                        let at = pos2(control.left() + 9.0, mid);
                        match &window.mode {
                            Mode::Edit { key, field } if *key == line.id => {
                                boxed(control, true);
                                let masked;
                                let field = match line.kind {
                                    Kind::Typed { secret: true, .. } => {
                                        masked = field.masked();
                                        &masked
                                    }
                                    _ => field,
                                };
                                field.paint(
                                    &painter.with_clip_rect(control.shrink(2.0)),
                                    at,
                                    body.clone(),
                                    t.text,
                                    t.accent,
                                    t.selection(),
                                );
                            }
                            _ => {
                                boxed(control, false);
                                painter.galley(
                                    at - vec2(0.0, 8.0),
                                    scroll::fitted(&painter, &line.value, body.clone(), t.text, control.width() - 18.0),
                                    t.text,
                                );
                            }
                        }
                        control
                    }
                    Kind::Pick { .. } => {
                        let control = Rect::from_min_max(pos2(edge - line.control_w, mid - 12.0), pos2(edge, mid + 12.0));
                        boxed(control, picking == Some(line.id));
                        let ink = if line.bad { t.armed } else { t.faint };
                        let note = pos2(control.right() - 26.0, mid);
                        let note = painter.text(note, Align2::RIGHT_CENTER, &line.note, small.clone(), ink);
                        let room = note.left() - control.left() - 17.0;
                        let value = scroll::fitted(&painter, &line.value, body.clone(), t.text, room);
                        painter.galley(pos2(control.left() + 9.0, mid - 8.0), value, t.text);
                        // The mark of a list, drawn: not every font has one.
                        form::list_mark(&painter, &t, control);
                        control
                    }
                    Kind::Run { .. } | Kind::Reveal => {
                        let label = match line.kind {
                            Kind::Run { label, .. } => label,
                            _ => "Reveal",
                        };
                        let control =
                            Rect::from_min_max(pos2(edge - width_of(label, &small) - 24.0, mid - 11.0), pos2(edge, mid + 11.0));
                        form::push(&painter, &t, control, label, State::Rest);
                        control
                    }
                    Kind::Told | Kind::Switched => Rect::NOTHING,
                }
            };
            let mut x = if control.is_positive() { control.left() - 8.0 } else { edge };
            let mut push = |label: &str, right: f32, y: f32| {
                let rect = Rect::from_min_max(pos2(right - width_of(label, &small) - 24.0, y - 11.0), pos2(right, y + 11.0));
                form::push(&painter, &t, rect, label, State::hovered(rect, pointer.over));
                buttons.push((rect, label.to_string()));
                rect.left()
            };
            if line.under() > 0.0 {
                // The meters of a device under its box, a button at their right.
                let area = Rect::from_min_size(control.left_bottom() + vec2(0.0, 4.0), vec2(control.width(), line.under() - 2.0));
                let mut end = area.right();
                for (label, _) in &line.buttons {
                    end = push(label, end, area.center().y) - 14.0;
                }
                let area = area.with_max_x(end);
                draw_meters(&painter, &t, area, line);
            } else {
                for (label, _) in &line.buttons {
                    x = push(label, x, mid) - 10.0;
                }
            }
            // What a line only tells, or tells beside its button.
            if matches!(line.kind, Kind::Run { .. } | Kind::Told) && !line.value.is_empty() {
                // What is only told has the line to itself, but for its name.
                let told = matches!(line.kind, Kind::Told);
                let room = if told { right - left - TOLD_NAME_W } else { CONTROLS_W - 80.0 };
                let value = scroll::fitted(&painter, &line.value, body.clone(), t.text, room);
                let at = pos2(x - 2.0 - value.size().x, mid - value.size().y * 0.5);
                painter.galley(at, value, t.text);
                x = at.x - 8.0;
            }
            if let Some(share) = line.bar {
                let bar = Rect::from_min_max(pos2(x - LOAD_W, mid - 2.5), pos2(x, mid + 2.5));
                crate::kit::meter::across(&painter, &t, bar, share, share > LOAD_HOT);
                x = bar.left() - 10.0;
            }
            if !line.aside.is_empty() {
                let ink = if line.bad { t.armed } else { t.dim };
                x = painter.text(pos2(x, mid), Align2::RIGHT_CENTER, &line.aside, small.clone(), ink).left() - 8.0;
            }
            // Beside the key, the switches that run it too.
            let mut switches = Vec::new();
            for bind in line.switches.iter().rev() {
                let tag = tag::Tag { text: bind.trigger.tag(), both: false };
                let at = tag::before(x, mid, &tag);
                tag::draw(&painter, &t, at, &tag, State::hovered(at.rect, pointer.over));
                switches.insert(0, (at.rect, tag.text));
                x = at.rect.left() - 4.0;
            }
            // A small button left of the value: what it says, where it is.
            let mut button = |label: &str| {
                let rect = Rect::from_min_max(pos2(x - width_of(label, &small) - 14.0, mid - 10.0), pos2(x, mid + 10.0));
                form::quiet_push(&painter, &t, rect, label, State::Rest);
                x = rect.left() - 6.0;
                rect
            };
            let remove = (matches!(line.kind, Kind::Key) && !line.value.is_empty()).then(|| button("Remove"));
            // Audio's column leaves no room for it: its lists have the default, and the key puts it back.
            let reset = (line.changed && !audio(line)).then(|| button("Reset"));
            if line.editor {
                let said = painter.text(pos2(x - 2.0, mid), Align2::RIGHT_CENTER, "in the editor", small.clone(), t.faint);
                x = said.left() - 6.0;
            }

            // The name, what is written beside it and its explanation, never under what
            // is at the right.
            let names = painter.with_clip_rect(Rect::from_min_max(rect.min, pos2(x - 4.0, rect.bottom())).intersect(frame));
            let at = pos2(left + 6.0, mid);
            if line.changed {
                painter.circle_filled(pos2(left - 3.0, mid), 2.5, t.accent);
            }
            let title = names.text(at, Align2::LEFT_CENTER, line.title, body.clone(), t.text);
            let mut after = title.right();
            if !line.given.is_empty() {
                let at = pos2(after + 5.0, mid);
                after = names.text(at, Align2::LEFT_CENTER, &line.given, body.clone(), t.accent).right();
            }
            // What it is called in the files and the palette: only on the row being looked at.
            let looked = n == window.selected || (list.contains(p_over) && rect.contains(p_over));
            if looked && !line.tag.is_empty() {
                after = names.text(pos2(after + 10.0, mid + 1.0), Align2::LEFT_CENTER, line.tag, mono.clone(), t.faint).right();
            }
            if line.changed && !audio(line) {
                let default = format!("default: {}", line.default);
                names.text(pos2(after + 10.0, mid), Align2::LEFT_CENTER, default, small.clone(), t.dim);
            }
            if let Some(doc) = &docs[n] {
                painter.galley(pos2(at.x, rect.top() + 31.0), doc.clone(), t.dim);
            }
            rows.push(SettingsRow {
                place: line.place,
                id: line.id,
                index: n,
                rect: rect.intersect(list),
                value: line.value.clone(),
                control,
                choices,
                buttons,
                meters: line.meters.iter().map(|peak| level_part(*peak)).collect(),
                changed: line.changed,
                reset,
                remove,
                switches,
            });
        }
        let painter = outer;
        if lines.is_empty() && searching {
            painter.text(list.center(), Align2::CENTER_CENTER, "Nothing matches", body.clone(), t.faint);
        } else if let Some(chord) = window.by_key.filter(|_| !lines.iter().any(|line| line.place == Place::Keys)) {
            let free = format!("{chord} runs no action");
            painter.text(list.center(), Align2::CENTER_CENTER, free, body.clone(), t.faint);
        }
        let track =
            Rect::from_min_max(pos2(frame.right() - 6.0, list.top() + 3.0), pos2(frame.right() - 3.0, list.bottom() - 3.0));
        scroll::draw_bar(&painter, &t, track, room, spans.total, spans.offset(room, window.scroll));

        // The places: the one shown is lit; during a search each says how many of its
        // lines were found, and the one the highlight is in is lit.
        let current = match searching {
            true => lines.get(window.selected).map(|line| line.place),
            false => Some(window.place),
        };
        let mut places = Vec::new();
        let mut y = list.top() + 10.0;
        for place in Place::all() {
            // The settings' sections stand apart from what follows them.
            if place == Place::Audio {
                y += 10.0;
            }
            let rect = Rect::from_min_max(pos2(frame.left() + 8.0, y), pos2(side - 8.0, y + PLACE_H));
            let found = searching.then(|| lines.iter().filter(|line| line.place == place).count());
            let lit = current == Some(place);
            if lit {
                painter.rect_filled(rect, 5.0, t.selected);
            }
            let ink = match (lit, found) {
                (true, _) | (false, Some(1..)) => t.text,
                (false, Some(0)) => t.faint,
                (false, None) => t.dim,
            };
            painter.text(pos2(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, place.name(), body.clone(), ink);
            if let Some(found @ 1..) = found {
                let at = pos2(rect.right() - 10.0, rect.center().y);
                painter.text(at, Align2::RIGHT_CENTER, found.to_string(), small.clone(), t.dim);
            }
            places.push(PlaceTab { place, rect, found });
            y += PLACE_H + 2.0;
        }

        // The open list of choices, over the lines, under the value it is of; it scrolls
        // when it is longer than the window has room for.
        let mut menu = Vec::new();
        window.menu.clear();
        let mut gone = false;
        if let Mode::Pick { id, choices, at, current, scroll, reveal, .. } = &mut window.mode {
            match rows.iter().find(|row| row.id == *id) {
                None => gone = true,
                Some(row) => {
                    let wide = |choice: &Choice| {
                        let note = if choice.note.is_empty() { 0.0 } else { width_of(&choice.note, &small) + 16.0 };
                        width_of(&choice.title, &body) + note
                    };
                    let width =
                        choices.iter().map(wide).fold(row.control.width() - 34.0, f32::max).min(list.width() - 80.0) + 34.0;
                    let spans = Spans::stacked(std::iter::repeat_n(CHOICE_H, choices.len()), 0.0, 0.0);
                    let most = ((list.height() - 20.0) / CHOICE_H).floor().max(1.0);
                    let room = CHOICE_H * (choices.len() as f32).min(most);
                    *scroll = (*scroll - wheel.y).clamp(0.0, spans.most(room));
                    if std::mem::take(reveal)
                        && let Some((start, end)) = spans.spans.get(*at).copied()
                    {
                        *scroll = spans.reveal(room, *scroll, start, end);
                    }
                    let top = (row.control.bottom() + 3.0).min(list.bottom() - room - 14.0).max(list.top() + 4.0);
                    let ground = Rect::from_min_size(pos2(row.control.right() - width, top), vec2(width, room + 8.0));
                    painter.rect_filled(ground, 6.0, t.bg);
                    painter.rect_stroke(ground, 6.0, Stroke::new(1.0, t.faint), egui::StrokeKind::Outside);
                    let view = Rect::from_min_size(ground.min + vec2(0.0, 4.0), vec2(width, room));
                    let painter = scroll::view(&painter, view, scroll::Axis::Down);
                    for (n, place) in spans.place(room, *scroll).into_iter().enumerate() {
                        let Some(y) = place else { continue };
                        let rect =
                            Rect::from_min_size(pos2(ground.left() + 4.0, ground.top() + 4.0 + y), vec2(width - 8.0, CHOICE_H));
                        if n == *at {
                            painter.rect_filled(rect, 4.0, t.line);
                        }
                        // A dot before the one in force.
                        if *current == Some(n) {
                            painter.circle_filled(pos2(rect.left() + 9.0, rect.center().y), 2.5, t.accent);
                        }
                        let choice = &choices[n];
                        let note = painter.text(
                            pos2(rect.right() - 8.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            &choice.note,
                            small.clone(),
                            t.faint,
                        );
                        let title =
                            scroll::fitted(&painter, &choice.title, body.clone(), t.text, note.left() - 8.0 - rect.left() - 18.0);
                        painter.galley(pos2(rect.left() + 18.0, rect.center().y - title.size().y * 0.5), title, t.text);
                        menu.push((rect.intersect(view), choice.title.clone()));
                        window.menu.push((rect.intersect(view), n));
                    }
                    let track = Rect::from_min_max(pos2(ground.right() - 4.0, ground.top() + 4.0), ground.max - vec2(2.0, 4.0));
                    scroll::draw_bar(&painter, &t, track, room, spans.total, spans.offset(room, *scroll));
                }
            }
        }
        // The line it was of is out of sight (the file changed under it): it closes.
        if gone {
            window.mode = Mode::Browse;
        }

        if !problems.is_empty() {
            let top = foot - band_h;
            painter.line_segment([pos2(frame.left(), top), pos2(frame.right(), top)], Stroke::new(1.0, t.line));
            for (n, problem) in problems.iter().enumerate() {
                let line = scroll::fitted(&painter, problem, small.clone(), t.muted, frame.width() - 2.0 * PAD);
                painter.galley(pos2(frame.left() + PAD, top + 5.0 + n as f32 * PROBLEM_H), line, t.muted);
            }
        }

        // The foot: what was just done, else what the keys do here.
        painter.line_segment([pos2(frame.left(), foot), pos2(frame.right(), foot)], Stroke::new(1.0, t.line));
        let cmd = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
        let hint = match &window.mode {
            Mode::Browse => {
                let kind = lines.get(window.selected).map(|line| line.kind);
                let enter = match kind {
                    Some(Kind::Setting | Kind::Typed { .. }) => "Enter changes",
                    Some(Kind::Key) => "Enter binds a key or a switch",
                    Some(Kind::Switched) => "Enter opens its switch’s menu",
                    Some(Kind::Pick { .. }) => "Enter opens the list",
                    Some(Kind::Run { hint, .. }) => hint,
                    Some(Kind::Reveal) => "Enter shows the folder",
                    Some(Kind::Told) | None => "",
                };
                let remove = matches!(kind, Some(Kind::Key)).then(|| format!("{cmd}U takes it away"));
                let reset = matches!(kind, Some(Kind::Setting | Kind::Key | Kind::Pick { .. }))
                    .then(|| format!("{cmd}R puts back the default"));
                let enter = (!enter.is_empty()).then(|| enter.to_string());
                let esc = if window.by_key.is_some() { "Esc lists every key" } else { "Esc closes" };
                let rest = ["Tab goes to the next place".to_string(), esc.to_string()];
                enter.into_iter().chain(remove).chain(reset).chain(rest).collect::<Vec<_>>().join(" · ")
            }
            Mode::Edit { .. } => "Enter keeps · Esc goes back".to_string(),
            Mode::Pick { .. } => "↑ ↓ and Enter choose · Esc goes back".to_string(),
            Mode::Bind { entry, .. } => {
                format!("Press the key, or step on the switch, for {} · Esc goes back", self.title_of(entry.id))
            }
            Mode::Find => "Press the key to find what it does · Esc goes back".to_string(),
        };
        let (said, ink) = match window.note.is_empty() {
            true => (hint, t.faint),
            false if binding.is_some() => (format!("{} · Esc goes back", window.note), t.text),
            false => (window.note.clone(), t.text),
        };
        let count = match searching {
            false => String::new(),
            true => format!("{} found", lines.len()),
        };
        let count = painter.text(pos2(right, foot + FOOT_H * 0.5), Align2::RIGHT_CENTER, count, small.clone(), t.faint);
        let from = frame.left() + PAD;
        let said = scroll::fitted(&painter, said, small.clone(), ink, count.left() - 12.0 - from);
        painter.galley(pos2(from, foot + FOOT_H * 0.5 - said.size().y * 0.5), said, ink);

        window.layout = SettingsLayout {
            frame,
            places,
            place: current.unwrap_or(window.place),
            heads,
            found: lines.iter().map(|line| (line.place, line.id)).collect(),
            rows,
            menu,
            problems,
            find_key,
            find_clear,
        };
        self.settings_window = Some(window);
    }

    /// Where the open settings window was drawn, and what it lists.
    pub fn settings_layout(&self) -> Option<&SettingsLayout> {
        self.settings_window.as_ref().map(|window| &window.layout)
    }

    /// What the open settings window last had to say.
    pub fn settings_note(&self) -> &str {
        self.settings_window.as_ref().map_or("", |window| &window.note)
    }

    /// What is typed in the open settings window: in the field of the setting being
    /// changed, else in its search; with whether all of it is selected.
    pub fn settings_field(&self) -> Option<(&str, bool)> {
        let window = self.settings_window.as_ref()?;
        let field = match &window.mode {
            Mode::Edit { field, .. } => field,
            _ => &window.query,
        };
        Some((field.text(), field.is_selected()))
    }
}

/// What a key typed whole scores: above any name.
const EXACT: i32 = 1000;

/// What the tags of `switches` say, for a search: "CC 64, Note 36".
fn tags(switches: &[MidiBind]) -> String {
    switches.iter().map(|b| b.trigger.tag()).collect::<Vec<_>>().join(", ")
}

/// How well `query` (lower case) finds a line. Every word of it must stand somewhere as
/// it is typed, letter after letter: at the start of a word of the name is best, then
/// elsewhere in the name, then in the id, then at the start of a word of `others` (other
/// names, the explanation). The palette's letters-in-order found "rate" in "Group tracks
/// recorded together"; inside a word of an explanation it is still in "calibrate".
fn strict(query: &str, name: &str, id: &str, others: &[&str]) -> Option<i32> {
    let (name, id) = (name.to_lowercase(), id.to_lowercase());
    let others: Vec<String> = others.iter().map(|other| other.to_lowercase()).collect();
    let starts = |text: &str, word: &str| {
        text.match_indices(word).any(|(at, _)| text[..at].chars().next_back().is_none_or(|before| !before.is_alphanumeric()))
    };
    let word = |word: &str| {
        if starts(&name, word) {
            Some(4)
        } else if name.contains(word) {
            Some(3)
        } else if id.contains(word) {
            Some(2)
        } else {
            others.iter().any(|other| starts(other, word)).then_some(1)
        }
    };
    let mut words = query.split_whitespace().peekable();
    words.peek()?;
    words.map(word).sum()
}

/// The meters of a device's channels in `area`, four to a line, each after its number; a lone
/// one with its level in dB. Without any, what the line says in their place.
fn draw_meters(painter: &egui::Painter, t: &crate::theme::Theme, area: Rect, line: &Line) {
    let count = line.meters.len();
    if count == 0 {
        painter.text(area.left_center(), Align2::LEFT_CENTER, line.idle, FontId::proportional(11.0), t.dim);
        return;
    }
    let mono = FontId::monospace(10.0);
    let across = count.min(METERS_A_LINE);
    let (gap, down) = (12.0, count.div_ceil(METERS_A_LINE));
    let w = (area.width() - gap * (across - 1) as f32) / across as f32;
    let top = area.center().y - down as f32 * METER_LINE_H * 0.5;
    for (n, peak) in line.meters.iter().enumerate() {
        let x = area.left() + (n % METERS_A_LINE) as f32 * (w + gap);
        let y = top + ((n / METERS_A_LINE) as f32 + 0.5) * METER_LINE_H;
        let full = level_part(*peak);
        let ink = if full > 0.0 { t.text } else { t.faint };
        painter.text(pos2(x, y), Align2::LEFT_CENTER, (n + 1).to_string(), mono.clone(), ink);
        let mut end = x + w;
        if count == 1 {
            let db = 20.0 * peak.max(1e-6).log10();
            let level = if full > 0.0 { format!("{db:.0} dB").replace('-', "−") } else { "−∞ dB".into() };
            painter.text(pos2(end, y), Align2::RIGHT_CENTER, level, mono.clone(), t.dim);
            end -= METER_LEVEL_W;
        }
        let bar = Rect::from_min_max(pos2(x + METER_NAME_W, y - 2.5), pos2(end, y + 2.5));
        crate::kit::meter::across(painter, t, bar, full, false);
    }
}

/// How far up its meter a peak stands, 0 to 1.
fn level_part(peak: f32) -> f32 {
    crate::kit::meter::part(20.0 * peak.max(1e-6).log10())
}

/// A delay as it is said when it is only about right: 9.7 ms, 57 ms.
fn about_ms(secs: f64) -> String {
    let ms = secs * 1e3;
    if ms < 9.95 { format!("{ms:.1} ms") } else { format!("{ms:.0} ms") }
}

/// A heading, the name of a group or a line of the list.
enum Block {
    Head(Place),
    Group(&'static str),
    Line(usize),
}

/// The arguments a line's command is run with for `value`.
fn pick_args(param: &str, value: &str, with: Option<(&str, &str)>) -> Value {
    let mut args = json!({ param: value });
    if let Some((name, always)) = with {
        args[name] = json!(always);
    }
    args
}

/// A number of steps as the settings say it: `2 000 steps`.
pub(crate) fn steps_text(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    format!("{out} step{}", if n == 1 { "" } else { "s" })
}
