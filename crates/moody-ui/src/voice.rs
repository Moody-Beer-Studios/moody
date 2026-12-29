//! Voice commands (`#voice`): a microphone listens for a fixed list of words
//! (`moody_analysis::voice`) while both hands are on the guitar, and what was said is done
//! as its key would do it. The sign beside record turns it on; the strip at the foot of the
//! lanes shows the words that count now, and for a moment the one that was heard.

use crate::app::App;
use crate::gestures::Kind;
use crate::gestures::overlays as places;
use crate::jobs;
use crate::kit;
use crate::kit::voice::Strip;
use crate::pointer::Part;
use crate::spoken::{Said, Spoken};
use eframe::egui::{self, Rect, pos2, vec2};
use moody_analysis::voice::{Command, Heard, Listener};
use moody_engine::Ear;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub(crate) const TOGGLE: &str = "voice.toggle";
/// The setting of the microphone, whose choices are the inputs there are.
pub(crate) const MICROPHONE: &str = "setting.voice_microphone";

/// What is said of every command in Settings: the words, what they do, and when.
pub(crate) const SAID: &[(&str, &str, &str)] = &[
    ("stop", "Stops. The take stays, and the word is not in it", "while recording too"),
    ("again, redo", "Drops this try and records again from the same place", "while recording too"),
    ("another take", "Keeps this one and records the next over it, on a lane of its own", "while recording too"),
    ("pause", "Stops here and stays here. The take stays", "while recording too"),
    ("take it back", "Brings back the try that “again” just dropped; else undo", "after “again”"),
    ("record", "Records from the playhead, or into the range, pre-roll first", ""),
    ("play", "Plays the take you just made, else from the playhead", ""),
    ("next track, previous track", "Arms that track in place of this one", ""),
    ("from 9 to 17", "Sets the range to record into, by bar numbers. “No range” clears it", ""),
    ("go back", "To where the last take began", ""),
    ("listen, next one, keep it, drop it", "Answers a result of Moody’s that waits to be heard", ""),
    ("Moody, …", "Anything else, in your own words: Moody does it or answers. On a Mac", "answered after the take"),
];

/// How long what was heard stays: while recording, stopped, when it is only asked about, and
/// when it does not count now.
const RECORDING_MS: u64 = 2200;
const STOPPED_MS: u64 = 3200;
const ASKED_MS: u64 = 2600;
const NOT_NOW_MS: u64 = 1600;
/// The room left before the word where a take ends, in seconds.
const BEFORE: f64 = 0.05;
/// How often the listening thread looks for sound.
const LOOK: Duration = Duration::from_millis(20);
/// The sound kept for a sentence that turns out to have begun, and how much of it from before
/// its first word, in seconds.
const KEPT: f64 = 3.0;
const LEAD: f64 = 0.25;

/// What the strip says for a moment.
pub(crate) struct Shown {
    words: String,
    did: String,
    asked: bool,
    until: Instant,
}

/// A microphone that is open, and who listens to it.
pub(crate) enum Hearing {
    /// A thread of its own: what it heard, and when it had heard it.
    Thread { heard: mpsc::Receiver<(Said, Instant)>, level: Arc<AtomicU32>, stop: Arc<AtomicBool>, lost: Arc<AtomicBool> },
    /// On the simulated devices that a test steps: heard in the frame.
    Here { ear: Ear, ears: Box<Ears>, level: f32 },
}

/// What to do with a sentence after "Moody", told to the listener by the window.
#[derive(Clone, Default)]
pub(crate) struct Writes {
    /// There is something that writes it out.
    pub able: Arc<AtomicBool>,
    /// One is being written out: its sound is handed on.
    pub open: Arc<AtomicBool>,
}

/// Listens for the commands, and for a "Moody" that a sentence follows.
pub(crate) struct Ears {
    listener: Listener,
    rate: f64,
    /// The last `KEPT` seconds, as a sentence begins before its "Moody" is known for one.
    kept: Vec<f32>,
    writes: Writes,
}

impl Ears {
    fn new(rate: f64, writes: Writes) -> Self {
        writes.open.store(false, Relaxed);
        Self { listener: Listener::new(rate), rate, kept: Vec::new(), writes }
    }

    fn hear(&mut self, sound: &[f32]) -> Vec<Said> {
        let mut said: Vec<Said> = self.listener.hear(sound).into_iter().map(Said::Command).collect();
        let called = self.listener.called();
        if self.writes.open.load(Relaxed) {
            if !sound.is_empty() {
                said.push(Said::Sound(sound.to_vec()));
            }
            self.kept.clear();
            return said;
        }
        self.kept.extend_from_slice(sound);
        let most = (KEPT * self.rate) as usize;
        self.kept.drain(..self.kept.len().saturating_sub(most));
        if let Some(ago) = called.filter(|_| self.writes.able.load(Relaxed)) {
            let from = self.kept.len().saturating_sub(((ago + LEAD) * self.rate) as usize);
            said.push(Said::Called { sound: self.kept[from..].to_vec(), rate: self.rate });
            self.writes.open.store(true, Relaxed);
        }
        said
    }
}

impl Drop for Hearing {
    fn drop(&mut self) {
        if let Hearing::Thread { stop, .. } = self {
            stop.store(true, Relaxed);
        }
    }
}

#[derive(Default)]
pub(crate) struct Voice {
    pub on: bool,
    /// The input asked to listen, and once it is open what hears it.
    pub device: Option<String>,
    pub hearing: Option<Hearing>,
    /// When it is asked for again after it went away or did not open.
    again: Option<Instant>,
    pub shown: Option<Shown>,
    /// The microphone's level, falling slowly enough to see.
    level: f32,
    /// Where the strip and its *All words* were drawn.
    pub strip: Option<(Rect, Option<Rect>)>,
    pub writes: Writes,
    /// The sentence being said to Moody, and its answer.
    pub spoken: Spoken,
}

fn hear(mut ear: Ear, ctx: egui::Context, writes: Writes) -> Hearing {
    let (tx, heard) = mpsc::channel();
    let (level, stop, lost): (Arc<AtomicU32>, Arc<AtomicBool>, Arc<AtomicBool>) = Default::default();
    let (its_level, its_stop, its_lost) = (level.clone(), stop.clone(), lost.clone());
    let listen = move || {
        let mut ears = Ears::new(ear.rate as f64, writes);
        let mut sound = Vec::new();
        while !its_stop.load(Relaxed) {
            sound.clear();
            ear.take(&mut sound);
            its_level.store(peak(&sound).to_bits(), Relaxed);
            for heard in ears.hear(&sound) {
                if tx.send((heard, Instant::now())).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
            if ear.lost() {
                its_lost.store(true, Relaxed);
                ctx.request_repaint();
                return;
            }
            std::thread::sleep(LOOK);
        }
    };
    if std::thread::Builder::new().name("moody-voice".into()).spawn(listen).is_err() {
        lost.store(true, Relaxed);
    }
    Hearing::Thread { heard, level, stop, lost }
}

fn peak(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |m, s| m.max(s.abs()))
}

impl App {
    /// `⇧⌘V`, or a click on the sign.
    pub(crate) fn toggle_voice(&mut self) {
        self.voice.on = !self.voice.on;
        self.voice.shown = None;
        self.voice.again = None;
        self.may_write_out();
        self.message = match (self.voice.on, self.voice_microphone()) {
            (false, _) => "no longer listening for your voice".into(),
            (true, _) if !self.audio => "cannot listen: audio is off".into(),
            (true, None) => "listening once there is a microphone".into(),
            (true, Some(name)) if self.voice_wanted() => format!("listening for your voice commands on {name}"),
            (true, Some(name)) => format!("listens on {name} once a track is armed"),
        };
    }

    /// The input that listens, or would: the one chosen while it is there, else the computer's
    /// own microphone.
    pub(crate) fn voice_microphone(&self) -> Option<String> {
        let list = self.engine.devices().unwrap_or_default();
        let chosen = self.settings.text("voice_microphone");
        if list.inputs.iter().any(|d| d.name == chosen) {
            return Some(chosen.to_string());
        }
        let records = self.engine.input().map(|(name, ..)| name.to_string()).or_else(|| self.engine.choice().input.clone());
        moody_engine::own_microphone(&list.inputs, records.as_deref()).map(|d| d.name.clone())
    }

    fn voice_wanted(&self) -> bool {
        let armed = || self.recording() || !self.armed().is_empty() || !self.armed_midi().is_empty();
        self.voice.on && self.has_sound() && (self.settings.text("voice_listen") == "always" || armed())
    }

    /// The microphone went with the rest of the sound (`songs.rs`): asked for again once it is
    /// back.
    pub(crate) fn forget_voice(&mut self) {
        (self.voice.hearing, self.voice.device, self.voice.level) = (None, None, 0.0);
    }

    /// Whether the microphone is open and heard.
    pub fn voice_hears(&self) -> bool {
        self.voice.hearing.is_some()
    }

    /// Each frame: opens and closes the microphone as it is wanted, and does what was said.
    pub(crate) fn follow_voice(&mut self, ctx: &egui::Context) {
        let wanted = self.voice_wanted().then(|| self.voice_microphone()).flatten();
        let lost = matches!(&self.voice.hearing, Some(Hearing::Thread { lost, .. }) if lost.load(Relaxed));
        if lost {
            self.voice.hearing = None;
            self.voice.device = None;
            self.voice.again = Some(Instant::now() + Duration::from_secs(1));
        }
        let waits = self.voice.again.is_some_and(|at| Instant::now() < at);
        if wanted != self.voice.device && !waits {
            self.voice.hearing = None;
            self.voice.level = 0.0;
            self.voice.again = None;
            self.engine.listen(wanted.as_deref());
            self.voice.device = wanted;
        }
        if let Some(ear) = self.engine.take_ear() {
            self.voice.hearing = Some(match self.engine.stepped() {
                true => {
                    let ears = Box::new(Ears::new(ear.rate as f64, self.voice.writes.clone()));
                    Hearing::Here { ear, ears, level: 0.0 }
                }
                false => hear(ear, ctx.clone(), self.voice.writes.clone()),
            });
        }
        let mut said: Vec<Said> = Vec::new();
        let level = match &mut self.voice.hearing {
            None => 0.0,
            Some(Hearing::Thread { heard, level, .. }) => {
                // As long ago as it was, and the time it waited for this frame.
                let late = |(said, at): (Said, Instant)| match said {
                    Said::Command(heard) => Said::Command(Heard { ago: heard.ago + at.elapsed().as_secs_f64(), ..heard }),
                    said => said,
                };
                said.extend(heard.try_iter().map(late));
                f32::from_bits(level.load(Relaxed))
            }
            Some(Hearing::Here { ear, ears, level }) => {
                let mut sound = Vec::new();
                ear.take(&mut sound);
                said = ears.hear(&sound);
                *level = peak(&sound);
                *level
            }
        };
        self.voice.level = level.max(self.voice.level * 0.9);
        // To take the microphone once it is open, and to show its level.
        if self.voice.device.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        for said in said {
            match said {
                Said::Command(heard) => {
                    // "Moody, stop" is no sentence to write out.
                    if heard.named || self.voice.spoken.only_called() {
                        self.drop_sentence();
                    }
                    self.voice_said(heard);
                }
                said => self.spoken_sound(said),
            }
        }
        self.follow_spoken(ctx);
        if let Some(shown) = &self.voice.shown {
            match shown.until.checked_duration_since(Instant::now()) {
                Some(left) => ctx.request_repaint_after(left),
                None => self.voice.shown = None,
            }
        }
    }

    /// The microphone could not be opened: tried again in a while.
    pub(crate) fn voice_failed(&mut self) {
        self.voice.device = None;
        self.voice.again = Some(Instant::now() + Duration::from_secs(5));
    }

    /// Whether a command needs "Moody" before it: always, never, or as it comes while the
    /// microphone that listens is one that a track records, whose singer may sing "stop".
    fn voice_needs_name(&self) -> bool {
        match self.settings.text("voice_name") {
            "always" => true,
            "never" => false,
            _ => {
                !self.armed().is_empty()
                    && self.engine.input().is_some_and(|(name, ..)| Some(name) == self.voice.device.as_deref())
            }
        }
    }

    /// Whether `command` counts while recording: fewer words, fewer mistakes.
    fn counts_while_recording(&self, command: Command) -> bool {
        match command {
            Command::Stop | Command::Pause | Command::Again | Command::AnotherTake => true,
            Command::TakeItBack => self.has_dropped(),
            _ => false,
        }
    }

    fn voice_said(&mut self, heard: Heard) {
        let command = heard.command;
        // Those answer a result of Moody's that waits to be heard (`jobs.rs`), if there is one.
        if matches!(command, Command::Listen | Command::NextOne | Command::KeepIt | Command::DropIt) && !self.result_waits() {
            return;
        }
        if self.voice_needs_name() && !heard.named {
            return;
        }
        let recording = self.recording();
        let (did, asked, ms) = if recording && !self.counts_while_recording(command) {
            ("Not while recording".to_string(), false, NOT_NOW_MS)
        } else if !heard.sure {
            ("Say it again?".to_string(), true, ASKED_MS)
        } else {
            let did = self.voice_does(command, heard.ago);
            if self.settings.text("voice_tone") != "off" {
                self.engine.try_click(moody_model::ClickSound::default(), Some(7), 0.5, -12.0);
            }
            self.message = format!("“{}”: {did}", command.said());
            // About a result that is shown: its line says what came of it.
            if self.spoken_answered(command) {
                return;
            }
            (did, false, if recording || self.recording() { RECORDING_MS } else { STOPPED_MS })
        };
        let until = Instant::now() + Duration::from_millis(ms);
        self.voice.shown = Some(Shown { words: command.said(), did, asked, until });
    }

    /// Does what was said `ago` seconds ago, and says what it did.
    fn voice_does(&mut self, command: Command, ago: f64) -> String {
        let recording = self.recording();
        self.message.clear();
        match command {
            Command::Stop | Command::Pause if recording => {
                let (at, end) = (self.recording_at(), self.keep_until(ago + BEFORE));
                self.act("cursor.set", json!({ "seconds": if command == Command::Stop { at } else { end } }));
                let stands =
                    if command == Command::Pause { format!(", still at bar {}", self.bar_of(end)) } else { String::new() };
                self.kept_text() + &stands
            }
            Command::Stop | Command::Pause => {
                if self.playing() {
                    self.stop(command == Command::Stop && self.settings.text("stop_returns") != "off");
                }
                format!("Stopped at bar {}", self.bar_of(self.cursor()))
            }
            Command::Again => {
                let took_back = recording || self.can_retry();
                if took_back {
                    self.retry();
                } else {
                    self.record_from(self.last_start());
                }
                let dropped = if took_back { format!("Dropped. Try {}", self.tries()) } else { "Recording".into() };
                self.recording_from(dropped)
            }
            Command::AnotherTake => {
                let at = self.last_start();
                if recording {
                    self.keep_until(ago + BEFORE);
                }
                self.record_from(at);
                self.recording_from("Another take".into())
            }
            Command::Record => {
                self.run_command("transport.toggle_record", Value::Null);
                self.recording_from("Recording".into())
            }
            Command::Play => {
                if !self.playing() {
                    self.act("cursor.set", json!({ "seconds": self.last_start() }));
                    self.toggle_play();
                }
                if self.playing() { format!("Playing from bar {}", self.bar_of(self.cursor())) } else { self.message.clone() }
            }
            Command::NextTrack | Command::PreviousTrack => {
                let next = command == Command::NextTrack;
                self.act(if next { "track.select_next" } else { "track.select_previous" }, Value::Null);
                self.arm_only_selected()
            }
            Command::Range(from, to) => {
                let tempo = self.tempo();
                let start = |bar: u32| tempo.bar_start_secs(bar - 1);
                self.act("range.set", json!({ "start": start(from), "end": start(to) }));
                self.act("cursor.set", json!({ "seconds": start(from) }));
                format!("Bars {from} to {to}. Say “record”")
            }
            Command::NoRange => {
                self.act("range.clear", Value::Null);
                "No range".into()
            }
            Command::GoBack => {
                self.act("cursor.set", json!({ "seconds": self.last_start() }));
                format!("At bar {}", self.bar_of(self.cursor()))
            }
            Command::TakeItBack if self.has_dropped() => {
                self.bring_back();
                "The dropped try is back".into()
            }
            Command::TakeItBack => match self.session.undo_title().map(String::from) {
                Some(title) => {
                    self.act("edit.undo", Value::Null);
                    format!("Undone: {title}")
                }
                None => "Nothing to undo".into(),
            },
            Command::Listen => self.answers(jobs::LISTEN),
            Command::NextOne => self.answers(jobs::NEXT),
            Command::KeepIt => self.answers(jobs::KEEP),
            Command::DropIt => self.answers(jobs::DROP),
        }
    }

    fn result_waits(&self) -> bool {
        self.job_meant(0).is_some()
    }

    /// Runs one of the commands on the result that waits, and gives what it said.
    fn answers(&mut self, action: &str) -> String {
        self.job_command(action, &Value::Null);
        self.message.clone()
    }

    /// The bar of a time, as it is counted: from 1.
    fn bar_of(&self, secs: f64) -> u32 {
        let tempo = self.tempo();
        // A playhead put on a bar line is in the bar it begins.
        tempo.bar_at(tempo.beat_at(secs) + 1e-6).0 + 1
    }

    /// `what`, and from where; or why nothing is being recorded.
    fn recording_from(&self, what: String) -> String {
        match self.recording() {
            true => format!("{what}, from bar {}", self.bar_of(self.last_start())),
            false => self.message.clone(),
        }
    }

    /// Selects nothing new, but arms the selected track alone; says which it is.
    fn arm_only_selected(&mut self) -> String {
        let selected = self.session.view().selection.tracks.clone();
        let tracks: Vec<_> =
            self.session.project().tracks_flat().into_iter().map(|(t, _)| (t.id, t.props.name.clone())).collect();
        let arms: Vec<_> = tracks.iter().map(|(id, _)| (*id, selected.contains(id))).collect();
        self.session.set_armed(&arms);
        let named = tracks.into_iter().find(|(id, _)| selected.contains(id)).map(|(_, name)| name);
        named.map_or_else(|| "No track there".into(), |name| format!("{name} is armed"))
    }

    /// The words that count now, as the strip shows them.
    fn voice_words(&self) -> Vec<&'static str> {
        match (self.recording(), self.has_dropped()) {
            (true, false) => vec!["stop", "again", "another take", "pause"],
            (true, true) => vec!["stop", "again", "another take", "pause", "take it back"],
            _ if self.result_waits() => vec!["listen", "next one", "keep it", "drop it"],
            _ if self.playing() => vec!["stop", "again", "another take", "next track"],
            _ if self.can_retry() => vec!["play", "again", "another take", "take it back", "next track"],
            _ => vec!["record", "play", "from 9 to 17", "next track"],
        }
    }

    /// The strip over the foot of the lanes, while it listens.
    pub(crate) fn voice_ui(&mut self, ui: &egui::Ui) {
        self.voice.strip = None;
        let foot = self.spoken_ui(ui);
        if !self.voice.on || self.voice.hearing.is_none() || foot || self.above(Part::Timeline).is_some() {
            return;
        }
        let words = self.voice_words();
        // Held apart while the pointer is asked for.
        let shown = self.voice.shown.take();
        let what = match &shown {
            Some(s) => Strip::Heard { words: &s.words, did: &s.did, asked: s.asked },
            None => Strip::Words(&words),
        };
        let lanes = self.layout().lanes;
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("voice-strip")));
        let size = kit::voice::size(&painter, &what);
        let left = lanes.left() + kit::voice::MARGIN;
        let rect = Rect::from_min_size(pos2(left, lanes.bottom() - kit::voice::MARGIN - size.y), vec2(size.x, size.y));
        let pointer = self.pointer_in(Part::Voice, rect);
        let all = kit::voice::strip(&painter, &self.theme, rect, &what, self.recording(), pointer.over);
        self.voice.strip = Some((rect, all));
        self.voice.shown = shown;
        if let Some(p) = pointer.press() {
            if all.is_some_and(|all| all.contains(p)) {
                self.did(places::VOICE_ALL, Kind::Click);
                self.open_settings_at(crate::settingswindow::Place::Section("Voice"));
            } else {
                self.did(places::VOICE_STRIP, Kind::Click);
            }
        }
    }

    /// Where the strip or what is said to Moody lies over the foot of the lanes, the higher.
    pub(crate) fn words_at_foot(&self) -> Option<Rect> {
        let spoken = self.spoken_layout().map(|(r, ..)| *r);
        let strip = self.voice.strip.map(|(r, _)| r);
        spoken.into_iter().chain(strip).reduce(|a, b| a.union(b))
    }

    /// The microphone's level, 0 to 1 as the sign draws it.
    pub(crate) fn voice_level(&self) -> f32 {
        let db = 20.0 * self.voice.level.max(1e-6).log10();
        ((db + 60.0) / 60.0).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moody_engine::{Drive, Engine};

    #[test]
    fn a_thread_of_its_own_hears_a_command_and_ends_when_the_microphone_goes() {
        let mut engine = Engine::simulated(Drive::Stepped);
        engine.open().expect("the simulated device opens");
        let name = engine.devices().unwrap_or_default().inputs[0].name.clone();
        engine.listen(Some(&name));
        let hearing = hear(engine.take_ear().expect("it is open"), egui::Context::default(), Writes::default());
        let Hearing::Thread { heard, lost, .. } = &hearing else { panic!("not in a thread") };
        let clip = concat!(env!("CARGO_MANIFEST_DIR"), "/../moody-analysis/tests/files/voice/next-track.wav");
        let bytes = std::fs::read(clip).expect("the clip is there");
        let said = bytes[44..].as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b) as f32 / 32_768.0);
        // From the clip's 16 kHz to the device's 48, each sample three times: rough, and understood.
        engine.sim_say(&said.flat_map(|x| [x; 3]).collect::<Vec<_>>());
        engine.advance(1.9);
        let (heard, _) = heard.recv_timeout(Duration::from_secs(20)).expect("something is heard");
        let Said::Command(heard) = heard else { panic!("not a command") };
        assert_eq!((heard.command, heard.sure), (Command::NextTrack, true));
        engine.listen(None);
        let until = Instant::now() + Duration::from_secs(20);
        while !lost.load(Relaxed) && Instant::now() < until {
            std::thread::sleep(LOOK);
        }
        assert!(lost.load(Relaxed), "it says so, and is asked for again");
    }
}
