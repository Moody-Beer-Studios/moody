//! Choosing the audio devices, from the lower zone's Audio panel and from the palette, and
//! the monitor section beside the master (X-8). Both are this machine's settings
//! (`machine.rs`): never the document, never an undo step, never in a render. Where a
//! track's outputs go (T-5) is the document's, set with `track.set_output`; what the
//! device has of them is said here.
//!
//! Real devices are opened on the engine's device thread, so choosing one never stalls
//! the window: the panel says "Opening…" until the engine says how it went.

use crate::app::App;
use crate::machine::MonitorSection;
use crate::mixer::{FLOOR_DB, db_text, fader_pos};
use crate::palette::Choice;
use crate::panel::{self, Lower, SETTING_H};
use crate::scroll::Spans;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Stroke, pos2, vec2};
use moody_engine::{BUFFERS, Choice as Devices, DeviceInfo, has_output, pick};
use moody_model::{Output, Track};
use serde_json::Value;

const GAP: f32 = 6.0;
const HEAD_H: f32 = 24.0;
const ROW_H: f32 = 22.0;
const LIST_W: f32 = 280.0;
const SETTINGS_W: f32 = 440.0;
/// The height of the monitor strip's buttons, and of its fx rows.
const BUTTON_H: f32 = 18.0;
const BUTTON_W: f32 = 40.0;
const LINE_H: f32 = 17.0;

/// The monitor strip's width, right of the master's.
pub(crate) const MONITOR_W: f32 = 72.0;

/// The Audio panel's own state: view state for the session.
pub(crate) struct AudioPanel {
    /// When the devices were last asked for while the panel shows.
    asked: f64,
    /// How far the outputs, the inputs and the MIDI ports are scrolled.
    scroll: [f32; 3],
}

impl Default for AudioPanel {
    fn default() -> Self {
        Self { asked: f64::NEG_INFINITY, scroll: [0.0; 3] }
    }
}

/// Where a panel's devices are listed, under its head.
fn device_list(panel: Rect) -> Rect {
    Rect::from_min_max(pos2(panel.left() + 4.0, panel.top() + HEAD_H), pos2(panel.right() - 4.0, panel.bottom() - 4.0))
}

/// Where everything in the Audio panel is.
#[derive(Clone, Debug)]
pub struct AudioLayout {
    pub zone: Rect,
    pub grip: Rect,
    pub outputs_panel: Rect,
    pub inputs_panel: Rect,
    pub settings_panel: Rect,
    /// The MIDI ports (I-1): a row each, the inputs then the outputs, by name, with
    /// whether it is an input. They are listed, not chosen: a track takes every port, or
    /// one it is given in its input menu.
    pub midi_panel: Rect,
    pub midi: Vec<(String, bool, Rect)>,
    /// A row per output device by name, the system's default first (`None`); a device
    /// chosen that is not there has one too.
    pub outputs: Vec<(Option<String>, Rect)>,
    pub inputs: Vec<(Option<String>, Rect)>,
    /// How tall the outputs' and the inputs' rows are all together: those that do not fit
    /// their panel scroll, and have no row here while out of sight.
    pub lists_h: [f32; 3],
    /// The rates and buffer sizes offered; `None` is the device's own.
    pub rates: Vec<(Option<u32>, Rect)>,
    pub buffers: Vec<(Option<u32>, Rect)>,
    /// Where the lines saying what runs are written.
    pub status: Rect,
}

impl AudioLayout {
    pub fn output(&self, name: Option<&str>) -> Option<Rect> {
        self.outputs.iter().find(|(n, _)| n.as_deref() == name).map(|(_, r)| *r)
    }

    pub fn input(&self, name: Option<&str>) -> Option<Rect> {
        self.inputs.iter().find(|(n, _)| n.as_deref() == name).map(|(_, r)| *r)
    }

    pub fn rate(&self, rate: Option<u32>) -> Option<Rect> {
        self.rates.iter().find(|(r, _)| *r == rate).map(|(_, r)| *r)
    }

    pub fn buffer(&self, frames: Option<u32>) -> Option<Rect> {
        self.buffers.iter().find(|(b, _)| *b == frames).map(|(_, r)| *r)
    }
}

/// The monitor strip, right of the master's (X-8).
#[derive(Clone, Debug)]
pub struct MonitorLayout {
    pub rect: Rect,
    /// Dim, Mono, Swap and Mute.
    pub buttons: [Rect; 4],
    pub fader: Rect,
    pub level: Rect,
    pub name: Rect,
    /// The monitor fx in sight, a row each, and the row that adds one; where they all are,
    /// the place in the chain of the first shown and how many are not shown.
    pub fx: Vec<(moody_model::FxId, Rect)>,
    pub fx_add: Rect,
    pub fx_area: Rect,
    pub fx_first: usize,
    pub fx_hidden: usize,
}

impl MonitorLayout {
    /// In `rect`, its fader beside the master's `fader`, lower when its `fx` need the room
    /// but never shorter than `min_fader`: what does not fit of the fx scrolls, by
    /// `scroll` points, a row at a time.
    pub(crate) fn new(
        rect: Rect,
        fader: Rect,
        (level_h, name_h, min_fader): (f32, f32, f32),
        fx: &[moody_model::FxId],
        scroll: f32,
    ) -> Self {
        let (left, right) = (rect.left() + 4.0, rect.right() - 4.0);
        let total = fx.len();
        let top = rect.top() + 6.0;
        let room = |buttons_h: f32| ((fader.bottom() - min_fader - 6.0 - (top + buttons_h + 2.0)) / BUTTON_H).floor();
        // A button a row; two a row when that leaves no room for a single fx.
        let paired = total > 0 && room(4.0 * (BUTTON_H + 4.0)) < 2.0;
        let buttons = [0, 1, 2, 3].map(|n| match paired {
            false => Rect::from_min_size(pos2(left, top + n as f32 * (BUTTON_H + 4.0)), vec2(right - left, BUTTON_H)),
            true => {
                let w = (right - left - 3.0) / 2.0;
                let at = pos2(left + (n % 2) as f32 * (w + 3.0), top + (n / 2) as f32 * (BUTTON_H + 4.0));
                Rect::from_min_size(at, vec2(w, BUTTON_H))
            }
        });
        let mut y = buttons[3].bottom() + 4.0 + 2.0;
        let rows = (((fader.bottom() - min_fader - 6.0 - y) / BUTTON_H).floor().max(1.0) as usize).min(total + 1);
        let shown = total.min(rows - 1);
        let first = ((scroll / BUTTON_H).round().max(0.0) as usize).min(total - shown);
        let row = |n: usize| {
            Rect::from_min_max(pos2(left - 2.0, y + n as f32 * BUTTON_H), pos2(right + 2.0, y + (n + 1) as f32 * BUTTON_H))
        };
        let fx_area = Rect::from_min_max(row(0).min, row(rows - 1).max);
        let fx_add = row(shown);
        let fx = fx[first..first + shown].iter().enumerate().map(|(n, id)| (*id, row(n))).collect();
        y = fx_area.bottom();
        let name = Rect::from_min_max(pos2(rect.left(), rect.bottom() - name_h), rect.max);
        let level = Rect::from_min_max(pos2(left, name.top() - 2.0 - level_h), pos2(right, name.top() - 2.0));
        let fader = Rect::from_min_max(pos2(left, fader.top().max(y + 6.0)), pos2(right, fader.bottom()));
        Self { rect, buttons, fader, level, name, fx, fx_add, fx_area, fx_first: first, fx_hidden: total - shown }
    }

    /// The cap's travel: its centre at the foot and at the top.
    pub fn travel(&self) -> (f32, f32) {
        (self.fader.bottom() - 8.0, self.fader.top() + 8.0)
    }

    /// How far the fx list scrolls, in points: to its last row, by the rows `new` lays out.
    pub(crate) fn fx_scroll_most(&self) -> f32 {
        self.fx_hidden as f32 * BUTTON_H
    }
}

/// How a rate is written on a button.
pub(crate) fn rate_text(rate: u32) -> String {
    let k = rate as f64 / 1000.0;
    if k.fract() == 0.0 { format!("{k:.0}") } else { format!("{k:.1}") }
}

/// A rate as typed: 48000, 48k, "48 kHz", 44.1.
fn parse_rate(text: &str) -> Option<u32> {
    let t = text.trim().to_lowercase();
    let t = t.trim_end_matches("hz").trim_end_matches('k').trim();
    let n: f64 = t.replace(',', ".").parse().ok()?;
    let hz = if n < 1000.0 { n * 1000.0 } else { n };
    (hz.is_finite() && hz > 0.0).then_some(hz.round() as u32)
}

/// What the window says of outputs a device does not have, for the track or master named.
fn not_there(name: &str, output: Output, device: &str, channels: u16, track: bool) -> String {
    let goes = if track { "it plays through the master" } else { "it plays on 1–2" };
    format!("{name}: outputs {} are not on {device} ({channels} outputs); {goes}", output.label())
}

impl App {
    /// Where the Audio panel is, while it shows.
    pub fn audio_layout(&self) -> Option<AudioLayout> {
        self.shown_zone(Lower::Audio).map(|zone| self.audio_layout_in(zone))
    }

    /// On the simulated devices, makes them stand for these (the first the system's
    /// default): to try choosing a device without hardware. Before the first frame.
    pub fn simulate_devices(&mut self, devices: Vec<moody_engine::SimSpec>) {
        self.engine.sim_set_devices(devices);
    }

    /// On the simulated devices: takes the device `name` away, as a cable pulled.
    pub fn simulate_removing(&mut self, name: &str) {
        self.engine.sim_remove(name);
    }

    /// On the simulated devices: plugs one in, or brings one back.
    pub fn simulate_adding(&mut self, device: moody_engine::SimSpec) {
        self.engine.sim_add(device);
    }

    /// Runs the simulated device (`Drive::Stepped`) on for `secs` and returns what every
    /// one of its outputs played, interleaved.
    pub fn hear_all_outputs(&mut self, secs: f64) -> Vec<f32> {
        self.engine.advance_heard_all(secs)
    }

    /// The devices chosen, as the engine has them.
    pub fn devices_chosen(&self) -> Devices {
        self.engine.choice().clone()
    }

    /// The output device that plays, and how many outputs it has.
    pub fn output_device_in_use(&self) -> Option<(String, u16)> {
        Some((self.engine.device()?.to_string(), self.engine.channels()?))
    }

    /// The monitor section as this machine has it.
    pub(crate) fn monitor_section(&self) -> MonitorSection {
        self.machine.monitor
    }

    /// Whether the monitor section dims, makes mono, swaps or mutes, and its level.
    pub fn monitor_state(&self) -> (f64, [bool; 4]) {
        let m = self.machine.monitor;
        (m.level_db, [m.dim, m.mono, m.swap, m.mute])
    }

    /// Changes the monitor section: heard at once, kept for this machine when `keep`
    /// (not while its fader is being dragged).
    pub(crate) fn set_monitor(&mut self, change: impl FnOnce(&mut MonitorSection), keep: bool) {
        let mut monitor = self.machine.monitor;
        change(&mut monitor);
        self.engine.set_listen(monitor.listen());
        self.machine.monitor = monitor;
        if keep && let Err(e) = self.machine.set_monitor(monitor) {
            self.message = format!("the monitor section is not kept: {e}");
        }
    }

    /// Chooses devices, a rate or a buffer size: reopened at once (on the device thread
    /// for a real device), and kept for this machine. A new output device comes with the
    /// rate and buffer it was last used at.
    pub(crate) fn choose_devices(&mut self, change: impl FnOnce(&mut Devices)) {
        let mut choice = self.engine.choice().clone();
        let before = choice.output.clone();
        change(&mut choice);
        if choice.output != before {
            (choice.rate, choice.buffer) = choice.output.as_deref().map_or((None, None), |d| self.machine.device_settings(d));
        }
        match self.engine.choose(choice.clone()) {
            Ok(event) => {
                if let Some(event) = event {
                    self.note(&event);
                }
                let device = choice.output.clone().or_else(|| self.engine.device().map(str::to_string));
                if let Err(e) = self.machine.set_devices(self.engine.choice().clone(), device.as_deref()) {
                    self.message = format!("the devices chosen are not kept: {e}");
                }
            }
            Err(e) => self.message = format!("the audio devices stay as they are: {e}"),
        }
    }

    /// The output device that runs, or would: listed, with why it is not the one chosen.
    fn output_device(&self) -> Option<DeviceInfo> {
        let list = self.engine.devices()?;
        let choice = self.engine.choice();
        match self.engine.device() {
            Some(name) => list.outputs.iter().find(|d| d.name == name).cloned(),
            None => pick(&list.outputs, choice.output.as_deref(), None).map(|(d, _)| d.clone()),
        }
    }

    /// The outputs of the master and of top-level tracks that the device does not have:
    /// they play through the master, or on 1–2, and the window says so.
    pub fn outputs_not_there(&self) -> Vec<String> {
        let (Some(channels), Some(device)) = (self.engine.channels(), self.engine.device()) else { return Vec::new() };
        let project = self.session.project();
        let mut out = Vec::new();
        if let Some(o) = project.props.master.output.filter(|o| !has_output(*o, Some(channels))) {
            out.push(not_there("Master", o, device, channels, false));
        }
        for track in &project.tracks {
            if let Some(o) = track.props.output.filter(|o| !has_output(*o, Some(channels))) {
                out.push(not_there(&track.props.name, o, device, channels, true));
            }
        }
        out
    }

    /// What the status line says about the devices, besides a lost one: a device not the
    /// one chosen, and outputs it does not have.
    pub(crate) fn audio_notices(&self) -> Vec<String> {
        let mut out: Vec<String> = self.engine.fallback().map(str::to_string).into_iter().collect();
        let missing = self.outputs_not_there();
        match missing.len() {
            0 => {}
            1 => out.extend(missing),
            n => {
                out.push(format!("{n} outputs are not on {}; they play through the master", self.engine.device().unwrap_or("?")))
            }
        }
        out.extend(self.silent_midi_notices());
        out
    }

    /// How a strip names where it goes: the master, its folder, or device outputs, and
    /// whether the device lacks them.
    pub(crate) fn output_label(&self, track: Option<&Track>) -> (String, bool) {
        let channels = self.engine.channels();
        let missing = |o: Output| channels.is_some() && !has_output(o, channels);
        match track {
            None => {
                let o = self.session.project().props.master.output.unwrap_or(Output::MAIN);
                (format!("→ {}", o.label()), missing(o))
            }
            Some(track) => {
                let folder = self.session.project().slot_of(track.id).and_then(|slot| match slot.parent {
                    moody_model::Parent::Track(folder) => self.session.project().track(folder),
                    _ => None,
                });
                match (folder, track.props.output) {
                    (Some(folder), _) => (format!("→ {}", folder.props.name), false),
                    (None, Some(o)) => (format!("→ {}", o.label()), missing(o)),
                    // Its MIDI leaves for a port (I-5): that is where it goes.
                    (None, None) if track.props.midi_out.is_some() => {
                        let gone =
                            self.midi_open && track.props.midi_out.as_ref().is_some_and(|o| !self.midi_port_there(&o.port));
                        (crate::controllers::output_label(track.props.midi_out.as_ref()), gone)
                    }
                    (None, None) => ("→ Master".into(), false),
                }
            }
        }
    }

    /// What the palette and the settings window offer for an argument of the audio
    /// commands, of `track.set_output` and of `project.set_rate`.
    pub(crate) fn audio_choices(&self, id: &str, param: &str) -> Option<Vec<Choice>> {
        let list = self.engine.devices();
        let in_use = |name: &str, current: Option<&str>| if current == Some(name) { " · in use" } else { "" };
        match (id, param) {
            ("audio.choose_output" | "audio.choose_input", "device") => {
                let outputs = id == "audio.choose_output";
                let devices = list.map(|l| if outputs { l.outputs } else { l.inputs }).unwrap_or_default();
                let current = if outputs { self.engine.device() } else { self.engine.input().map(|i| i.0) };
                let default = devices.iter().find(|d| d.default).map_or(String::new(), |d| d.name.clone());
                let mut choices = vec![Choice { title: "System default".into(), note: default, value: "default".into() }];
                let what = if outputs { "outputs" } else { "inputs" };
                choices.extend(devices.iter().map(|d| Choice {
                    title: d.name.clone(),
                    note: format!("{} {what}{}", d.channels, in_use(&d.name, current)),
                    value: d.name.clone(),
                }));
                Some(choices)
            }
            ("audio.set_rate", "rate") => {
                let rates = self.output_device().map(|d| d.rates).unwrap_or_default();
                let mut choices = vec![Choice::new("The device's own", "own")];
                choices.extend(rates.iter().map(|r| Choice::new(format!("{} kHz", rate_text(*r)), r.to_string())));
                Some(choices)
            }
            ("audio.set_buffer", "frames") => {
                let rate = self.engine.rate().unwrap_or(48_000) as f64;
                let mut choices = vec![Choice::new("The device's own", "own")];
                choices.extend(self.buffers().into_iter().map(|b| Choice {
                    title: format!("{b} frames"),
                    note: format!("{:.1} ms", b as f64 / rate * 1000.0),
                    value: b.to_string(),
                }));
                Some(choices)
            }
            ("project.set_rate", "rate") => {
                let own = rate_text(moody_engine::render::project_rate(self.session.project()));
                let mut choices = vec![Choice::new("As the audio files", "files").noted(&format!("{own} kHz"))];
                let rates = [44_100u32, 48_000, 88_200, 96_000, 176_400, 192_000];
                choices.extend(rates.iter().map(|r| Choice::new(format!("{} kHz", rate_text(*r)), r.to_string())));
                Some(choices)
            }
            ("track.set_output", "to") => {
                let channels = self.engine.channels().unwrap_or(8).max(2);
                let mut choices =
                    vec![Choice { title: "Master".into(), note: "the master itself: 1–2".into(), value: "master".into() }];
                let pairs = (1..channels).step_by(2).map(|first| Output::pair(first).label());
                choices.extend(pairs.map(|label| Choice::new(format!("Outputs {label}"), label)));
                choices.extend((1..=channels).map(|n| Choice {
                    title: format!("Output {n}"),
                    note: "one".into(),
                    value: n.to_string(),
                }));
                Some(choices)
            }
            _ => None,
        }
    }

    /// The buffer sizes the device allows, of those offered.
    fn buffers(&self) -> Vec<u32> {
        let range = self.output_device().and_then(|d| d.buffers);
        BUFFERS.iter().copied().filter(|b| range.is_none_or(|(lo, hi)| (lo..=hi).contains(b))).collect()
    }

    /// The window's commands for devices and the monitor section.
    pub(crate) fn audio_command(&mut self, id: &str, args: &Value) {
        let text = |name: &str| args[name].as_str().unwrap_or("").trim().to_string();
        let device = |name: String| (!name.is_empty() && name != "default").then_some(name);
        match id {
            "audio.panel" => {
                self.toggle_lower(Lower::Audio);
                self.engine.refresh_devices();
            }
            "audio.choose_output" => {
                let name = device(text("device"));
                self.choose_devices(|c| c.output = name);
            }
            "audio.choose_input" => {
                let name = device(text("device"));
                self.choose_devices(|c| c.input = name);
            }
            "audio.set_rate" => match text("rate").as_str() {
                "" | "own" => self.choose_devices(|c| c.rate = None),
                typed => match parse_rate(typed) {
                    Some(rate) => self.choose_devices(|c| c.rate = Some(rate)),
                    None => self.message = format!("not a sample rate: \"{typed}\""),
                },
            },
            "audio.set_buffer" => match text("frames").as_str() {
                "" | "own" => self.choose_devices(|c| c.buffer = None),
                typed => match typed.parse::<u32>().ok().filter(|b| (16..=8192).contains(b)) {
                    Some(frames) => self.choose_devices(|c| c.buffer = Some(frames)),
                    None => self.message = format!("a buffer is 16 to 8192 frames, not \"{typed}\""),
                },
            },
            "monitor.toggle_dim" => self.set_monitor(|m| m.dim = !m.dim, true),
            "monitor.toggle_mono" => self.set_monitor(|m| m.mono = !m.mono, true),
            "monitor.toggle_swap" => self.set_monitor(|m| m.swap = !m.swap, true),
            "monitor.toggle_mute" => self.set_monitor(|m| m.mute = !m.mute, true),
            "monitor.set_level" => match args["db"].as_f64() {
                Some(db) => {
                    self.set_monitor(|m| m.level_db = db.clamp(FLOOR_DB, crate::mixer::TOP_DB), true);
                }
                None => self.message = "the monitor level is a number of dB".into(),
            },
            _ => {}
        }
    }

    fn audio_layout_in(&self, zone: Rect) -> AudioLayout {
        let grip = panel::grip_rect(zone);
        let inner = panel::inner(zone);
        let column = |x: f32, w: f32| Rect::from_min_max(pos2(x, inner.top()), pos2((x + w).min(inner.right()), inner.bottom()));
        let outputs_panel = column(inner.left(), LIST_W);
        let inputs_panel = column(outputs_panel.right() + GAP, LIST_W);
        let settings_panel = column(inputs_panel.right() + GAP, SETTINGS_W);
        let midi_panel = column(settings_panel.right() + GAP, LIST_W);
        let list = self.engine.devices().unwrap_or_default();
        let choice = self.engine.choice();
        // A row per device, those in sight: the list scrolls a whole row at a time.
        let rows = |panel: Rect, devices: &[DeviceInfo], chosen: &Option<String>, scroll: f32| {
            let mut names: Vec<Option<String>> = vec![None];
            names.extend(devices.iter().map(|d| Some(d.name.clone())));
            if chosen.as_ref().is_some_and(|c| devices.iter().all(|d| &d.name != c)) {
                names.push(chosen.clone());
            }
            let spans = Spans::stacked(std::iter::repeat_n(ROW_H, names.len()), 0.0, 0.0);
            let list = device_list(panel);
            let places = spans.place(list.height(), scroll);
            let rows = names.into_iter().zip(places).filter_map(|(name, at)| {
                at.map(|at| (name, Rect::from_min_size(pos2(list.left(), list.top() + at), vec2(list.width(), ROW_H))))
            });
            (rows.collect::<Vec<_>>(), spans.total)
        };
        let (outputs, outputs_h) = rows(outputs_panel, &list.outputs, &choice.output, self.devices_panel.scroll[0]);
        let (inputs, inputs_h) = rows(inputs_panel, &list.inputs, &choice.input, self.devices_panel.scroll[1]);
        let line = |y: f32| panel::setting_row(settings_panel, y);
        let buttons = |r: Rect, values: Vec<Option<u32>>| {
            // As wide as a number needs, not as wide as the panel.
            let rects = panel::setting_buttons(r, values.len(), BUTTON_W);
            values.into_iter().zip(rects).collect::<Vec<_>>()
        };
        let top = settings_panel.top() + HEAD_H;
        let device_rates = self.output_device().map(|d| d.rates).unwrap_or_default();
        let rates = buttons(line(top), [None].into_iter().chain(device_rates.into_iter().map(Some)).collect());
        let buffers =
            buttons(line(top + SETTING_H + 6.0), [None].into_iter().chain(self.buffers().into_iter().map(Some)).collect());
        let status = Rect::from_min_max(
            pos2(settings_panel.left() + 8.0, top + 2.0 * (SETTING_H + 6.0) + 4.0),
            settings_panel.max - vec2(8.0, 4.0),
        );
        let ports = self.engine.midi_ports();
        let names = ports.inputs.iter().map(|p| (p.clone(), true)).chain(ports.outputs.iter().map(|p| (p.clone(), false)));
        let names: Vec<(String, bool)> = names.collect();
        let spans = Spans::stacked(std::iter::repeat_n(ROW_H, names.len()), 0.0, 0.0);
        let list = device_list(midi_panel);
        let places = spans.place(list.height(), self.devices_panel.scroll[2]);
        let midi = names
            .into_iter()
            .zip(places)
            .filter_map(|((name, input), at)| {
                at.map(|at| (name, input, Rect::from_min_size(pos2(list.left(), list.top() + at), vec2(list.width(), ROW_H))))
            })
            .collect();
        let lists_h = [outputs_h, inputs_h, spans.total];
        AudioLayout {
            zone,
            grip,
            outputs_panel,
            inputs_panel,
            settings_panel,
            midi_panel,
            midi,
            outputs,
            inputs,
            lists_h,
            rates,
            buffers,
            status,
        }
    }

    /// The lower zone, when it shows the Audio panel: takes the pointer, then draws.
    pub(crate) fn audio_panel(&mut self, ui: &mut egui::Ui, painter: &Painter, zone: Rect) {
        // The list stays fresh while it is looked at: a device plugged in shows up.
        let now = ui.input(|i| i.time);
        if now - self.devices_panel.asked >= 1.0 {
            self.devices_panel.asked = now;
            self.engine.refresh_devices();
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        self.audio_pointer(ui, zone);
        let layout = self.audio_layout_in(zone);
        self.draw_audio(painter, &layout);
    }

    fn audio_pointer(&mut self, ui: &mut egui::Ui, zone: Rect) {
        let pointer = self.pointer_in(ui, zone);
        let over = pointer.over;
        let layout = self.audio_layout_in(zone);
        if let Some(p) = pointer.press()
            && !self.press_zone_grip(layout.grip, p, pointer.now)
        {
            self.audio_press(p, &layout);
        }
        self.follow_zone_grip(pointer);
        // The wheel scrolls the list of devices under it.
        let panels = [layout.outputs_panel, layout.inputs_panel, layout.midi_panel];
        for (n, panel) in panels.into_iter().enumerate() {
            let scroll = &mut self.devices_panel.scroll[n];
            if over.is_some_and(|p| panel.contains(p)) {
                *scroll -= ui.input(|i| crate::scroll::wheel(&i.events)).y;
            }
            *scroll = scroll.clamp(0.0, (layout.lists_h[n] - device_list(panel).height()).max(0.0));
        }
        let clickable = |p: Pos2| {
            let rows = layout.outputs.iter().chain(&layout.inputs).map(|(_, r)| r);
            let buttons = layout.rates.iter().chain(&layout.buffers).map(|(_, r)| r);
            rows.chain(buttons).any(|r| r.contains(p))
        };
        if self.zone.grip.held() || over.is_some_and(|p| layout.grip.contains(p)) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        } else if over.is_some_and(clickable) {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }

    fn audio_press(&mut self, p: Pos2, layout: &AudioLayout) {
        if let Some((name, _)) = layout.outputs.iter().find(|(_, r)| r.contains(p)) {
            let name = name.clone();
            self.choose_devices(|c| c.output = name);
        } else if let Some((name, _)) = layout.inputs.iter().find(|(_, r)| r.contains(p)) {
            let name = name.clone();
            self.choose_devices(|c| c.input = name);
        } else if let Some((rate, _)) = layout.rates.iter().find(|(_, r)| r.contains(p)) {
            let rate = *rate;
            self.choose_devices(|c| c.rate = rate);
        } else if let Some((frames, _)) = layout.buffers.iter().find(|(_, r)| r.contains(p)) {
            let frames = *frames;
            self.choose_devices(|c| c.buffer = frames);
        }
    }

    /// The lines under the settings: what runs, what the input is, why either is not
    /// what was chosen.
    pub fn audio_status(&self) -> Vec<(String, bool)> {
        let mut lines = Vec::new();
        let load = self.engine.load();
        let output = match (self.engine.device(), self.engine.rate(), self.engine.channels()) {
            (Some(name), Some(rate), Some(channels)) => {
                let buffer = if load.buffer > 0 { format!(" · buffer {}", load.buffer) } else { String::new() };
                (format!("Playing on {name} · {rate} Hz · {channels} outputs{buffer}"), false)
            }
            _ if self.engine.opening() => ("Opening the output…".into(), false),
            _ if self.engine.output_missing() => ("No audio output — waiting for a device".into(), true),
            _ => ("No audio output".into(), false),
        };
        lines.push(output);
        lines.push(match self.engine.input() {
            Some((name, rate, channels)) => (format!("Recording from {name} · {rate} Hz · {channels} inputs"), false),
            None => ("The input opens when a track is armed".into(), false),
        });
        lines.extend(self.audio_notices().into_iter().map(|n| (n, true)));
        let monitoring = match self.settings.text("monitoring") {
            "off" => "Input monitoring is off: listen to the interface's own direct output".to_string(),
            mode => format!("Input monitoring: {mode}"),
        };
        lines.push((monitoring, false));
        lines
    }

    fn draw_audio(&self, painter: &Painter, layout: &AudioLayout) {
        let t = &self.theme;
        let zone = layout.zone;
        panel::draw_ground(painter, t, zone, self.zone.grip.held());
        for panel in [layout.outputs_panel, layout.inputs_panel, layout.settings_panel, layout.midi_panel] {
            if panel.width() > 0.0 {
                painter.rect_filled(panel, 4.0, t.strip);
            }
        }
        let small = FontId::proportional(10.0);
        let body = FontId::proportional(11.0);
        let head = |panel: Rect, text: &str| {
            painter.text(pos2(panel.left() + 8.0, panel.top() + HEAD_H * 0.5), Align2::LEFT_CENTER, text, body.clone(), t.dim);
        };
        head(layout.outputs_panel, "Output device");
        head(layout.inputs_panel, "Input device");
        head(layout.settings_panel, "Sample rate and buffer");
        self.draw_midi_ports(painter, layout);
        let list = self.engine.devices().unwrap_or_default();
        let choice = self.engine.choice();
        let in_use_in = self.engine.input().map(|i| i.0.to_string());
        let lists = [
            (
                layout.outputs_panel,
                &layout.outputs,
                &list.outputs,
                &choice.output,
                self.engine.device().map(str::to_string),
                "out",
            ),
            (layout.inputs_panel, &layout.inputs, &list.inputs, &choice.input, in_use_in, "in"),
        ];
        for (n, (panel, rows, devices, chosen, in_use, what)) in lists.into_iter().enumerate() {
            let clip = painter.with_clip_rect(panel);
            let list = device_list(panel);
            let track = Rect::from_min_max(pos2(panel.right() - 4.0, list.top()), pos2(panel.right() - 2.0, list.bottom()));
            crate::scroll::draw_bar(painter, t, track, list.height(), layout.lists_h[n], self.devices_panel.scroll[n]);
            let default = devices.iter().find(|d| d.default).map(|d| d.name.clone());
            for (name, row) in rows.iter() {
                let picked = name == chosen;
                let info = name.as_ref().and_then(|n| devices.iter().find(|d| &d.name == n));
                if picked {
                    clip.rect_filled(*row, 3.0, t.line);
                }
                // A filled dot: the device that plays (or records) now.
                let running = name.as_deref().is_some_and(|n| in_use.as_deref() == Some(n));
                let dot = pos2(row.left() + 8.0, row.center().y);
                match running {
                    true => clip.circle_filled(dot, 3.0, t.meter),
                    false => clip.circle_stroke(dot, 2.5, Stroke::new(1.0, t.faint)),
                };
                let (title, note, ink) = match (name, info) {
                    (None, _) => ("System default".to_string(), default.clone().unwrap_or_default(), t.text),
                    (Some(n), Some(d)) => (n.clone(), format!("{} {what}", d.channels), t.text),
                    (Some(n), None) => (n.clone(), "not connected".to_string(), t.dim),
                };
                let ink = if picked { t.accent } else { ink };
                let note_ink = if info.is_none() && name.is_some() { t.armed } else { t.faint };
                let note_w = clip.layout_no_wrap(note.clone(), small.clone(), note_ink).size().x;
                let room = (row.width() - 20.0 - note_w - 10.0).max(10.0);
                let galley = crate::scroll::fitted(&clip, title, body.clone(), ink, room);
                clip.galley(pos2(row.left() + 18.0, row.center().y - galley.size().y * 0.5), galley, ink);
                clip.text(pos2(row.right() - 6.0, row.center().y), Align2::RIGHT_CENTER, note, small.clone(), note_ink);
            }
            if devices.is_empty() {
                let at = pos2(panel.left() + 8.0, panel.top() + HEAD_H + ROW_H * 1.5);
                let text = if self.engine.devices().is_none() { "Listing the devices…" } else { "None found" };
                clip.text(at, Align2::LEFT_CENTER, text, small.clone(), t.faint);
            }
        }
        // The rate and the buffer, as rows of buttons like the Render panel's.
        let s = &layout.settings_panel;
        let painter = &painter.with_clip_rect(*s);
        let button = |r: Rect, text: &str, on: bool| panel::setting_button(painter, t, r, text, on);
        let label = |r: Option<&(Option<u32>, Rect)>, text: &str| {
            if let Some((_, r)) = r {
                panel::setting_label(painter, t, *s, r.center().y, text);
            }
        };
        label(layout.rates.first(), "Rate kHz");
        for (rate, r) in &layout.rates {
            button(*r, &rate.map_or("Own".into(), rate_text), *rate == choice.rate);
        }
        label(layout.buffers.first(), "Buffer");
        for (frames, r) in &layout.buffers {
            button(*r, &frames.map_or("Own".into(), |f| f.to_string()), *frames == choice.buffer);
        }
        // The lines that fit, whole: the first say what runs, which matters most.
        let mut y = layout.status.top() + LINE_H * 0.5;
        for (line, notice) in self.audio_status() {
            let ink = if notice { t.armed } else { t.dim };
            let mut job = egui::text::LayoutJob::simple(line, small.clone(), ink, layout.status.width());
            job.wrap.max_rows = 2;
            let galley = painter.layout_job(job);
            let h = galley.size().y;
            let top = y - LINE_H * 0.5 + 2.0;
            if top + h > layout.status.bottom() {
                break;
            }
            painter.galley(pos2(layout.status.left(), top), galley, ink);
            y += h.max(LINE_H - 4.0) + 4.0;
        }
    }

    /// The MIDI ports: a filled dot on an input the tracks hear, `in` or `out` beside each.
    fn draw_midi_ports(&self, painter: &Painter, layout: &AudioLayout) {
        let (t, panel) = (&self.theme, layout.midi_panel);
        if panel.width() <= 0.0 {
            return;
        }
        let (small, body) = (FontId::proportional(10.0), FontId::proportional(11.0));
        let clip = painter.with_clip_rect(panel);
        clip.text(pos2(panel.left() + 8.0, panel.top() + HEAD_H * 0.5), Align2::LEFT_CENTER, "MIDI ports", body.clone(), t.dim);
        let list = device_list(panel);
        let track = Rect::from_min_max(pos2(panel.right() - 4.0, list.top()), pos2(panel.right() - 2.0, list.bottom()));
        crate::scroll::draw_bar(painter, t, track, list.height(), layout.lists_h[2], self.devices_panel.scroll[2]);
        for (name, input, row) in &layout.midi {
            let dot = pos2(row.left() + 8.0, row.center().y);
            match *input && self.midi_open {
                true => clip.circle_filled(dot, 3.0, t.meter),
                false => clip.circle_stroke(dot, 2.5, Stroke::new(1.0, t.faint)),
            };
            let note = if *input { "in" } else { "out" };
            let galley = crate::scroll::fitted(&clip, name.clone(), body.clone(), t.text, row.width() - 50.0);
            clip.galley(pos2(row.left() + 18.0, row.center().y - galley.size().y * 0.5), galley, t.text);
            clip.text(pos2(row.right() - 6.0, row.center().y), Align2::RIGHT_CENTER, note, small.clone(), t.faint);
        }
        if layout.midi.is_empty() && layout.lists_h[2] == 0.0 {
            let at = pos2(panel.left() + 8.0, panel.top() + HEAD_H + ROW_H * 0.5);
            let text = if self.midi_open { "None found" } else { "Opened when a track takes MIDI" };
            let galley = crate::scroll::fitted(&clip, text, small.clone(), t.faint, panel.width() - 16.0);
            clip.galley(pos2(at.x, at.y - galley.size().y * 0.5), galley, t.faint);
        }
    }

    /// The monitor strip: Dim, Mono, Swap and Mute, the monitor level on the faders' law,
    /// and its name. Lit buttons say that what is heard is not the mix as rendered.
    pub(crate) fn draw_monitor(&self, painter: &Painter, m: &MonitorLayout, held: bool) {
        let t = &self.theme;
        let small = FontId::proportional(10.0);
        let section = self.machine.monitor;
        painter.rect_filled(m.rect, 4.0, t.strip);
        let states = [
            ("Dim", section.dim, t.solo),
            ("Mono", section.mono, t.accent),
            ("Swap", section.swap, t.accent),
            ("Mute", section.mute, t.muted),
        ];
        for (r, (text, on, lit)) in m.buttons.iter().zip(states) {
            painter.rect_filled(*r, 3.0, if on { lit } else { t.line });
            painter.text(r.center(), Align2::CENTER_CENTER, text, small.clone(), if on { t.bg } else { t.dim });
        }
        // The monitor fx: a switch that bypasses and the name, as on a strip; "+ fx" adds.
        for (id, row) in &m.fx {
            let Some(slot) = self.monitor_slot(*id) else { continue };
            let open = self.mixer.open_fx == Some(*id);
            if open {
                painter.rect_filled(*row, 3.0, t.line);
            }
            let dot = pos2(row.left() + 6.0, row.center().y);
            match slot.bypass {
                true => painter.circle_stroke(dot, 2.5, Stroke::new(1.0, t.faint)),
                false => painter.circle_filled(dot, 3.0, t.meter),
            };
            let ink = if slot.bypass {
                t.faint
            } else if open {
                t.accent
            } else {
                t.text
            };
            let name = crate::scroll::fitted(painter, crate::mixer::slot_title(slot), small.clone(), ink, row.width() - 15.0);
            painter.galley(pos2(row.left() + 13.0, row.center().y - name.size().y * 0.5), name, ink);
        }
        // More than fit: "+" and how many are out of sight, and where the list is scrolled.
        if m.fx_hidden > 0 {
            let r = m.fx_add;
            painter.text(pos2(r.left() + 6.0, r.center().y), Align2::LEFT_CENTER, "+", small.clone(), t.faint);
            let more = format!("{} more", m.fx_hidden);
            painter.text(pos2(r.right() - 2.0, r.center().y), Align2::RIGHT_CENTER, more, small.clone(), t.faint);
            let track = Rect::from_min_max(pos2(m.rect.right() - 3.0, m.fx_area.top()), pos2(m.rect.right() - 1.5, r.top()));
            let all = m.fx.len() + m.fx_hidden;
            crate::scroll::draw_bar(painter, t, track, m.fx.len() as f32, all as f32, m.fx_first as f32);
        } else {
            painter.text(m.fx_add.center(), Align2::CENTER_CENTER, "+ fx", small.clone(), t.faint);
        }
        let (foot, top) = m.travel();
        let y_of = |db: f64| foot - (foot - top) * fader_pos(db) as f32;
        let x = m.fader.center().x + 8.0;
        let mut labelled: Vec<f32> = Vec::new();
        for (db, text) in [(FLOOR_DB, "∞"), (0.0, "0"), (-24.0, "24"), (-12.0, "12"), (6.0, "6"), (-40.0, "40")] {
            let y = y_of(db);
            let long = if db == 0.0 { 8.0 } else { 4.0 };
            painter.line_segment([pos2(x - 13.0 - long, y), pos2(x - 13.0, y)], Stroke::new(1.0, t.faint));
            if labelled.iter().all(|other| (y - other).abs() >= 11.0) {
                painter.text(pos2(x - 22.0, y), Align2::RIGHT_CENTER, text, FontId::proportional(9.0), t.faint);
                labelled.push(y);
            }
        }
        let groove = Rect::from_min_max(pos2(x - 2.0, top), pos2(x + 2.0, foot));
        painter.rect_filled(groove, 2.0, t.groove);
        let y = y_of(section.level_db);
        let cap = Rect::from_center_size(pos2(x, y), vec2(26.0, 12.0));
        painter.rect_filled(cap, 2.0, if held { t.accent } else { t.cap });
        painter.line_segment([pos2(cap.left() + 3.0, y), pos2(cap.right() - 3.0, y)], Stroke::new(1.0, t.groove));
        let level = format!("{} dB", db_text(section.level_db));
        painter.text(m.level.center(), Align2::CENTER_CENTER, level, FontId::monospace(11.0), t.text);
        let band = Rect::from_min_max(pos2(m.name.left(), m.name.bottom() - 3.0), m.name.max);
        // Not the mix: its band is quiet unless the section changes what is heard.
        let fx = self.monitor_fx().iter().any(|s| !s.bypass);
        let changed = section.dim || section.mono || section.swap || section.mute || section.level_db != 0.0 || fx;
        let ink: Color32 = if changed { t.solo } else { t.faint };
        painter.rect_filled(band, egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, ink);
        let words = Rect::from_min_max(m.name.min, pos2(m.name.right(), band.top()));
        painter.text(
            words.center(),
            Align2::CENTER_CENTER,
            "Monitor",
            FontId::proportional(11.0),
            if changed { t.solo } else { t.dim },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_are_read_as_typed_and_written_short() {
        assert_eq!(parse_rate("48000"), Some(48_000));
        assert_eq!(parse_rate("44.1"), Some(44_100));
        assert_eq!(parse_rate("96k"), Some(96_000));
        assert_eq!(parse_rate("88,2 kHz"), Some(88_200));
        assert_eq!(parse_rate("fast"), None);
        assert_eq!((rate_text(44_100), rate_text(48_000)), ("44.1".to_string(), "48".to_string()));
    }
}
