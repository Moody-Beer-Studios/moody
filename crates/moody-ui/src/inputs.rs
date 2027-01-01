//! Whether the input a track records from is there (the design page, `#inputs`). A track
//! keeps its input as a number, so the device that is open may lack it, or the device chosen
//! may not be connected; a MIDI port goes with its keyboard. One answer, `App::away`, which
//! the header, the status line, the record button, the menu of inputs and `R` go by.

use crate::app::{App, InputChoice};
use moody_model::{Input, TRACKPAD_PORT, Track, TrackId};
use std::time::{Duration, Instant};

/// How long one flash of the tracks in the way of `R` is, and how many there are.
const FLASH: Duration = Duration::from_millis(220);
const FLASHES: u32 = 2;

/// Why the input of a track is not there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Away {
    /// The device chosen is not connected.
    Device(String),
    /// It is, and could not be opened.
    Shut(String),
    /// There is no input device at all.
    NoDevice,
    /// The device has fewer inputs.
    Channel { input: Input, device: String, has: u16 },
    /// The MIDI port is not connected.
    Port(String),
}

/// The device a recording would come from: its name and how many inputs it has, or why there is none.
pub(crate) type InputDevice = Result<(String, u16), Away>;

pub(crate) fn count(n: u16) -> String {
    if n == 1 { "1 input".into() } else { format!("{n} inputs") }
}

/// "5", "7–8".
fn figures(input: Input) -> String {
    crate::timeline::header::input_short(input)
}

impl Away {
    /// The whole reason, for a tip.
    pub(crate) fn says(&self) -> String {
        match self {
            Away::Device(name) | Away::Port(name) => format!("{name} is not connected"),
            Away::Shut(name) => format!("{name} could not be opened"),
            Away::NoDevice => "there is no input device".into(),
            Away::Channel { input, device, has } => format!("{device} has {}, not input {}", count(*has), figures(*input)),
        }
    }

    /// As much of it as stands beside the input's name.
    pub(crate) fn in_short(&self) -> &'static str {
        match self {
            Away::Shut(_) => "not available",
            Away::Channel { .. } => "no such input",
            _ => "not connected",
        }
    }
}

impl App {
    /// Looks up the input device once a frame: every header asks for it.
    pub(crate) fn look_up_input(&mut self) {
        self.input_device = self.find_input_device();
    }

    /// The open input device, or the one that would open; `None` while it is not known.
    fn find_input_device(&self) -> Option<InputDevice> {
        if !self.has_sound() {
            return None;
        }
        let wanted = self.engine.choice().input.clone();
        let gone = |wanted: Option<String>| {
            let Some(name) = wanted else { return Some(Err(Away::NoDevice)) };
            let listed = self.engine.devices().is_some_and(|list| list.inputs.iter().any(|d| d.name == name));
            Some(Err(if listed { Away::Shut(name) } else { Away::Device(name) }))
        };
        if self.engine.input_missing() {
            return gone(wanted);
        }
        if let Some((name, _, channels)) = self.engine.input() {
            // The engine falls back on another device: its input 1 is not the one meant.
            return match wanted {
                Some(wanted) if wanted != name => gone(Some(wanted)),
                _ => Some(Ok((name.to_string(), channels))),
            };
        }
        let list = self.engine.devices()?;
        let there = match &wanted {
            Some(wanted) => list.inputs.iter().find(|d| d.name == *wanted),
            None => moody_engine::pick(&list.inputs, None, None).map(|(d, _)| d),
        };
        there.map_or_else(|| gone(wanted.clone()), |d| Some(Ok((d.name.clone(), d.channels))))
    }

    /// Why the input of `track` is not there; `None` while it is, while that is not known, and
    /// for a track that records nothing by choice.
    pub(crate) fn away(&self, track: &Track) -> Option<Away> {
        if !crate::app::can_arm(track) {
            return None;
        }
        if track.takes_midi() {
            let midi = track.props.midi_in.as_ref().filter(|midi| self.midi_open && midi.track.is_none())?;
            let port = midi.port.as_ref().filter(|p| *p != TRACKPAD_PORT)?;
            return (!self.engine.midi_ports().inputs.contains(port)).then(|| Away::Port(port.clone()));
        }
        let input = track.props.input.unwrap_or(crate::app::DEFAULT_INPUT);
        match self.input_device.as_ref()? {
            Err(away) => Some(away.clone()),
            Ok((device, has)) if input.first + input.count > has + 1 => {
                Some(Away::Channel { input, device: device.clone(), has: *has })
            }
            Ok(_) => None,
        }
    }

    /// The armed tracks whose input is not there: nothing would be recorded on them.
    fn stuck(&self) -> Vec<(&Track, Away)> {
        let tracks = self.session.project().tracks_flat();
        tracks.into_iter().filter(|(t, _)| t.props.armed).filter_map(|(t, _)| Some((t, self.away(t)?))).collect()
    }

    /// What stands in the way of recording, for the status line, or `None`. What is missing
    /// comes first: the line is cut at its end.
    pub(crate) fn stuck_says(&self) -> Option<String> {
        let stuck = self.stuck();
        let (first, why) = stuck.first()?;
        let who = match stuck.len() {
            1 => format!("“{}”", first.props.name),
            n => format!("{n} armed tracks"),
        };
        let lacking: Vec<Input> =
            stuck.iter().filter_map(|(_, why)| if let Away::Channel { input, .. } = why { Some(*input) } else { None }).collect();
        if let (Away::Channel { device, has, .. }, true) = (why, lacking.len() == stuck.len()) {
            let mut inputs: Vec<String> = Vec::new();
            for input in lacking.into_iter().map(figures) {
                if !inputs.contains(&input) {
                    inputs.push(input);
                }
            }
            return Some(format!("No input {} for {who}: {device} has {has}", inputs.join(", ")));
        }
        let mut names: Vec<String> = Vec::new();
        for (_, why) in &stuck {
            let name = match why {
                Away::Device(name) | Away::Shut(name) | Away::Port(name) => name.clone(),
                Away::NoDevice => "Input device".into(),
                Away::Channel { input, .. } => format!("Input {}", figures(*input)),
            };
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let shut = stuck.iter().any(|(_, why)| matches!(why, Away::Shut(_)));
        let how = if shut { "not available" } else { "not connected" };
        Some(format!("{} {how}: {who} cannot record", names.join(" and ")))
    }

    /// Refuses `R` while an armed track could not record. The status line says why already, so
    /// the tracks in the way flash instead.
    pub(crate) fn refuse_stuck(&mut self) -> bool {
        self.look_up_input();
        let Some(says) = self.stuck_says() else { return false };
        log::info!("said: cannot record: {says}");
        self.message.clear();
        self.input_flash = Some(Instant::now());
        true
    }

    /// Whether the tracks in the way are lit by a flash now; asks for the frames it takes.
    pub(crate) fn flash_lit(&mut self, ctx: &eframe::egui::Context) {
        let since = self.input_flash.map(|at| at.elapsed());
        let Some(since) = since.filter(|s| *s < FLASH * FLASHES) else {
            self.input_flash = None;
            self.input_lit = false;
            return;
        };
        self.input_lit = since.as_millis() % FLASH.as_millis() < FLASH.as_millis() * 2 / 3;
        ctx.request_repaint_after(Duration::from_millis(30));
    }

    /// What the menu of inputs of an audio track has around the inputs there are: before them
    /// the device and the track's own input when it is not there; after them the connected
    /// devices that do have it, and the settings.
    pub(crate) fn around_inputs(&self, track: TrackId) -> (Vec<InputChoice>, Vec<InputChoice>) {
        let after = |devices: Vec<InputChoice>| {
            std::iter::once(InputChoice::Separator).chain(devices).chain([InputChoice::Settings]).collect()
        };
        let Some(track) = self.session.project().track(track) else { return Default::default() };
        let away = self.away(track);
        let heading = match &self.input_device {
            Some(Ok((name, has))) => format!("{name} · {}", count(*has)),
            Some(Err(why @ (Away::Device(name) | Away::Shut(name)))) => {
                format!("{name} · {}", if matches!(why, Away::Shut(_)) { "not available" } else { "not connected" })
            }
            Some(Err(_)) => "No input device".into(),
            None => return (Vec::new(), after(Vec::new())),
        };
        let mut before = vec![InputChoice::Heading(heading)];
        let Some(why) = away else { return (before, after(Vec::new())) };
        before.push(InputChoice::Away(why));
        let input = track.props.input.unwrap_or(crate::app::DEFAULT_INPUT);
        let now = self.input_device.as_ref().and_then(|d| d.as_ref().ok()).map(|(name, _)| name.as_str());
        let refused = self.engine.choice().input.clone();
        let list = self.engine.devices().unwrap_or_default().inputs;
        let has = list.into_iter().filter(|d| d.channels + 1 >= input.first + input.count);
        let others = has.filter(|d| Some(d.name.as_str()) != now && (now.is_some() || Some(&d.name) != refused.as_ref()));
        (before, after(others.map(|d| InputChoice::Device(d.name, d.channels)).collect()))
    }
}
