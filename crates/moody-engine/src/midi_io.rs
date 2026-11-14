//! MIDI ports, recording and capture (I-1, R-1, R-7), on the main thread.
//!
//! The ports' events go on one ring to the audio thread (`midi::LiveIn`), which plays them
//! through armed instruments and passes each on with the transport position its player
//! heard (`midi::Heard`). Here those are taken in (`pump`, from `Engine::tick` and each
//! simulated step) and kept: for the recording in progress, from its start, and for
//! capture, the last `capture_secs` of each armed track's MIDI.
//!
//! Real ports go through `midir` (CoreMIDI, ALSA, WinMM), every input port opened when MIDI
//! is wanted and listed again once a second; an event is stamped with the time it came
//! in, on the clock the audio device stamps its buffers with (on macOS both are the host
//! clock: to be tried by hand). The simulated ports (`SimMidi`) stand for a keyboard and an
//! output; tests play them with timed messages on the simulated device's clock.

use crate::midi::{Heard, LiveIn, RawMidi};
use moody_model::{Control, ControlKind, MidiIn, Note, TrackId};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// The MIDI ports there are, by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MidiPorts {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

/// The simulated ports' names.
pub const SIM_INPUT: &str = "Simulated Keys";
pub const SIM_OUTPUT: &str = "Simulated MIDI Out";

/// Room on the ring to the audio thread.
const RING: usize = 4096;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The simulated ports, shared with the simulated device, which hands each message to the
/// audio thread's ring once its clock has passed the message's frame.
#[derive(Default)]
pub(crate) struct SimMidi {
    /// (frame, port, message), in order.
    queue: Mutex<Vec<(u64, u16, [u8; 3])>>,
    ring: Mutex<Option<rtrb::Producer<RawMidi>>>,
    /// The device's clock, frames.
    clock: AtomicU64,
}

impl SimMidi {
    /// At the start of a buffer at `clock`: what came in before it goes to the ring.
    pub(crate) fn release(&self, clock: u64, ns: impl Fn(u64) -> u64) {
        self.clock.store(clock, Relaxed);
        let mut queue = lock(&self.queue);
        let due = queue.partition_point(|(frame, ..)| *frame < clock);
        if due == 0 {
            return;
        }
        let mut ring = lock(&self.ring);
        for (frame, port, bytes) in queue.drain(..due) {
            if let Some(ring) = ring.as_mut() {
                let _ = ring.push(RawMidi { at_ns: ns(frame), port, bytes });
            }
        }
    }

    /// Where the device's clock is now, which `play` counts from.
    pub(crate) fn at(&self, clock: u64) {
        self.clock.store(clock, Relaxed);
    }

    fn play(&self, after_frames: u64, port: u16, bytes: [u8; 3]) {
        let frame = self.clock.load(Relaxed) + after_frames;
        let mut queue = lock(&self.queue);
        let at = queue.partition_point(|(f, ..)| *f <= frame);
        queue.insert(at, (frame, port, bytes));
    }
}

/// An open real input: its connections, one a port.
struct Real {
    /// Kept for as long as the ports are to be heard: dropping one closes it.
    _connections: Vec<midir::MidiInputConnection<()>>,
    names: Vec<String>,
}

/// One armed track's MIDI as capture keeps it.
struct Held {
    track: TrackId,
    input: MidiIn,
    events: VecDeque<Heard>,
}

/// A recording's MIDI for one track, as it came.
struct Taking {
    track: TrackId,
    input: MidiIn,
    events: Vec<Heard>,
}

/// What a track's MIDI recording, or a stretch of capture, brought: its notes (on, off and
/// the note) and controller events, in seconds on the timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct MidiTake {
    pub track: TrackId,
    pub notes: Vec<(f64, f64, Note)>,
    pub controls: Vec<(f64, Control)>,
    /// For a capture: where its first and last messages are, and whether the transport
    /// played; for a recording, where the recording began and ended.
    pub from: f64,
    pub until: f64,
    pub playing: bool,
}

pub(crate) struct MidiIo {
    pub(crate) sim: Option<Arc<SimMidi>>,
    real: Option<Real>,
    pub(crate) ports: MidiPorts,
    wanted: bool,
    heard: Option<rtrb::Consumer<Heard>>,
    /// The port names the audio thread was given, in its order.
    open: Vec<String>,
    recording: Option<Vec<Taking>>,
    capture_secs: f64,
    held: Vec<Held>,
    /// Where the window's playhead stands, which MIDI played while stopped lands at, and a
    /// count of its moves while stopped (each begins another stretch).
    playhead: f64,
    moves: u64,
    /// The run and playhead move of the last message, and where a standing stretch began.
    last: Option<(u64, u64)>,
    stand: Option<(u64, f64)>,
}

impl MidiIo {
    pub(crate) fn new(sim: Option<Arc<SimMidi>>) -> Self {
        Self {
            sim,
            real: None,
            ports: MidiPorts::default(),
            wanted: false,
            heard: None,
            open: Vec::new(),
            recording: None,
            capture_secs: crate::CAPTURE_SECS,
            held: Vec::new(),
            playhead: 0.0,
            moves: 0,
            last: None,
            stand: None,
        }
    }

    pub(crate) fn set_heard(&mut self, heard: Option<rtrb::Consumer<Heard>>) {
        self.heard = heard;
    }

    /// The ports there are now: the simulated ones, or the system's.
    fn list(&self) -> MidiPorts {
        if self.sim.is_some() {
            return MidiPorts { inputs: vec![SIM_INPUT.into()], outputs: vec![SIM_OUTPUT.into()] };
        }
        let inputs = midir::MidiInput::new("Moody").map(|m| m.ports().iter().filter_map(|p| m.port_name(p).ok()).collect());
        let outputs = midir::MidiOutput::new("Moody").map(|m| m.ports().iter().filter_map(|p| m.port_name(p).ok()).collect());
        MidiPorts { inputs: inputs.unwrap_or_default(), outputs: outputs.unwrap_or_default() }
    }

    /// Opens every input port, or again those there are now; the audio thread gets them.
    /// Whether the ports it hears changed (and `live` is to be sent).
    pub(crate) fn open(&mut self) -> Option<Box<LiveIn>> {
        self.wanted = true;
        self.ports = self.list();
        if self.ports.inputs == self.open && (self.real.is_some() || self.sim.as_ref().is_some_and(|s| lock(&s.ring).is_some())) {
            return None;
        }
        let (producer, consumer) = rtrb::RingBuffer::new(RING);
        self.open = self.ports.inputs.clone();
        match &self.sim {
            Some(sim) => *lock(&sim.ring) = Some(producer),
            None => self.real = Some(connect(&self.open, producer)),
        }
        if let Some(real) = &self.real {
            self.open = real.names.clone();
        }
        Some(Box::new(LiveIn { events: consumer, ports: self.open.clone() }))
    }

    /// Lists the ports again (about once a second while MIDI is wanted, for real ones) and
    /// opens what came or went; what the audio thread should hear then.
    pub(crate) fn refresh(&mut self) -> Option<Box<LiveIn>> {
        if !self.wanted || self.sim.is_some() {
            return None;
        }
        let now = self.list();
        if now.inputs == self.open {
            self.ports = now;
            return None;
        }
        self.real = None;
        self.open()
    }

    pub(crate) fn wanted(&self) -> bool {
        self.wanted
    }

    /// Plays `bytes` on the simulated input port `port`, `after` frames of the device's
    /// clock from now.
    pub(crate) fn sim_play(&self, port: &str, after: u64, bytes: [u8; 3]) -> bool {
        let (Some(sim), Some(index)) = (&self.sim, self.open.iter().position(|p| p == port)) else { return false };
        sim.play(after, index as u16, bytes);
        true
    }

    pub(crate) fn set_playhead(&mut self, secs: f64) {
        if (secs - self.playhead).abs() > 1e-9 {
            self.playhead = secs;
            self.moves += 1;
        }
    }

    /// Takes in what the audio thread passed on.
    pub(crate) fn pump(&mut self) {
        let Some(heard) = &mut self.heard else { return };
        while let Ok(e) = heard.pop() {
            // The end of a pass of the loop: kept by every track that played in the pass,
            // as where it ended.
            if e.bytes == crate::midi::PASS_END {
                let in_pass = |last: Option<&Heard>| last.is_some_and(|l| l.run == e.run && l.playing);
                for take in self.recording.iter_mut().flatten().filter(|t| in_pass(t.events.last())) {
                    take.events.push(e);
                }
                for held in self.held.iter_mut().filter(|h| in_pass(h.events.back())) {
                    held.events.push_back(e);
                }
                continue;
            }
            let port = self.open.get(e.port as usize).map_or("", String::as_str);
            let ch = e.bytes[0] & 15;
            // Played while stopped: at the playhead, a stretch from the first message.
            let key = (e.run, self.moves);
            let e = if e.playing {
                e
            } else {
                if self.last.is_none_or(|k| k != key) || self.stand.is_none() {
                    self.stand = Some((e.at_ns, self.playhead));
                }
                let (first, at) = self.stand.expect("set above");
                Heard { pos: at + (e.at_ns.saturating_sub(first)) as f64 / 1e9, ..e }
            };
            self.last = Some(key);
            let mut taken: Vec<TrackId> = Vec::new();
            if let Some(takes) = &mut self.recording {
                for take in takes.iter_mut().filter(|t| t.input.hears(port, ch)) {
                    take.events.push(e);
                    taken.push(take.track);
                }
            }
            for held in self.held.iter_mut().filter(|h| h.input.hears(port, ch) && !taken.contains(&h.track)) {
                held.events.push_back(e);
                let oldest = e.at_ns.saturating_sub((self.capture_secs * 1e9) as u64);
                while held.events.front().is_some_and(|f| f.at_ns < oldest) {
                    held.events.pop_front();
                }
            }
        }
    }

    /// Keeps the last `secs` of these tracks' MIDI from now; a track no longer listed lets
    /// go of what it held.
    pub(crate) fn set_capture(&mut self, secs: f64, tracks: Vec<(TrackId, MidiIn)>) {
        if secs != self.capture_secs {
            self.held.clear();
            self.capture_secs = secs;
        }
        self.held.retain(|h| tracks.iter().any(|(t, i)| *t == h.track && *i == h.input));
        for (track, input) in tracks {
            if !self.held.iter().any(|h| h.track == track) {
                self.held.push(Held { track, input, events: VecDeque::new() });
            }
        }
    }

    /// Seconds of MIDI capture holds, of the track holding most: from its first message
    /// to its last.
    pub(crate) fn capture_held(&self) -> f64 {
        let span = |h: &Held| match (h.events.front(), h.events.back()) {
            (Some(a), Some(b)) => (b.at_ns - a.at_ns) as f64 / 1e9,
            _ => 0.0,
        };
        self.held.iter().map(span).fold(0.0, f64::max)
    }

    /// Hands out what capture holds, a take per stretch and track, oldest first, and
    /// forgets it. A stretch is a run of the transport, or a stand at one place.
    pub(crate) fn capture(&mut self) -> Vec<MidiTake> {
        let mut out = Vec::new();
        for held in &mut self.held {
            let events: Vec<Heard> = held.events.drain(..).collect();
            let mut start = 0;
            for i in 1..=events.len() {
                let split = i == events.len() || events[i].run != events[i - 1].run || events[i].playing != events[i - 1].playing;
                if split {
                    let run = &events[start..i];
                    if run.iter().any(|e| e.bytes[0] & 0xf0 == 0x90 || (0xb0..0xf0).contains(&(e.bytes[0] & 0xf0))) {
                        let (from, until) = (run[0].pos, run[run.len() - 1].pos);
                        out.push((run[0].at_ns, take(held.track, run, from, until, run[0].playing)));
                    }
                    start = i;
                }
            }
        }
        // By when they were played, not where: of a loop's passes the last one played is
        // the last take, which the comp plays.
        out.sort_by_key(|(at_ns, _)| *at_ns);
        out.into_iter().map(|(_, take)| take).collect()
    }

    /// Starts keeping what these tracks hear, from now.
    pub(crate) fn record(&mut self, tracks: Vec<(TrackId, MidiIn)>) {
        self.recording = Some(tracks.into_iter().map(|(track, input)| Taking { track, input, events: Vec::new() }).collect());
    }

    pub(crate) fn recording(&self) -> bool {
        self.recording.is_some()
    }

    /// Ends the recording: each track's notes and events, the notes still held ended at
    /// `until`, between `from` and `until`.
    pub(crate) fn finish(&mut self, from: f64, until: f64) -> Vec<MidiTake> {
        self.pump();
        let takes = self.recording.take().unwrap_or_default();
        takes.into_iter().map(|t| take(t.track, &t.events, from, until, true)).collect()
    }
}

/// The notes and events of `events`, a note-on paired with the next note-off of its key
/// (one still held ends at `until`; an off whose on came before is passed over).
fn take(track: TrackId, events: &[Heard], from: f64, until: f64, playing: bool) -> MidiTake {
    let mut notes = Vec::new();
    let mut controls = Vec::new();
    let mut open: Vec<(u8, u8, f64, u8)> = Vec::new();
    let mut bank: [Option<(u8, u8)>; 16] = [None; 16];
    for e in events {
        let [status, a, b] = e.bytes;
        let ch = status & 15;
        match status & 0xf0 {
            0x90 if b > 0 => open.push((ch, a, e.pos, b)),
            0x80 | 0x90 => {
                if let Some(i) = open.iter().position(|o| o.0 == ch && o.1 == a) {
                    let (_, pitch, on, vel) = open.remove(i);
                    let off_vel = if status & 0xf0 == 0x80 { b } else { moody_model::midi::OFF_VELOCITY };
                    notes.push((on, e.pos.max(on), Note { ch, off_vel, ..Note::new(0, 1, pitch, vel) }));
                }
            }
            0xb0 if a == 0 || a == 32 => {
                let (msb, lsb) = bank[ch as usize].unwrap_or((0, 0));
                bank[ch as usize] = Some(if a == 0 { (b, lsb) } else { (msb, b) });
            }
            0xb0 => controls.push((e.pos, Control { at: 0, ch, kind: ControlKind::Cc(a), value: b as u16 })),
            0xe0 => {
                controls.push((e.pos, Control { at: 0, ch, kind: ControlKind::PitchBend, value: a as u16 | (b as u16) << 7 }))
            }
            0xd0 => controls.push((e.pos, Control { at: 0, ch, kind: ControlKind::Pressure, value: a as u16 })),
            0xc0 => {
                let bank = bank[ch as usize].map(|(m, l)| m as u16 * 128 + l as u16);
                controls.push((e.pos, Control { at: 0, ch, kind: ControlKind::Program { bank }, value: a as u16 }));
            }
            _ => {}
        }
    }
    let end = until.max(from);
    for (ch, pitch, on, vel) in open {
        notes.push((on, end.max(on), Note { ch, ..Note::new(0, 1, pitch, vel) }));
    }
    notes.sort_by(|a, b| a.0.total_cmp(&b.0));
    MidiTake { track, notes, controls, from, until, playing }
}

/// Connects every input port named, each message pushed on the ring with the time it came.
fn connect(names: &[String], producer: rtrb::Producer<RawMidi>) -> Real {
    let producer = Arc::new(Mutex::new(producer));
    let mut connections = Vec::new();
    let mut open = Vec::new();
    for name in names {
        let Ok(input) = midir::MidiInput::new("Moody") else { continue };
        let Some(port) = input.ports().into_iter().find(|p| input.port_name(p).ok().as_deref() == Some(name)) else { continue };
        let index = open.len() as u16;
        let ring = producer.clone();
        let callback = move |stamp_us: u64, message: &[u8], _: &mut ()| {
            // System messages (clock, sysex) are not played.
            let (Some(&status), true) = (message.first(), message.len() <= 3) else { return };
            if !(0x80..0xf0).contains(&status) {
                return;
            }
            let mut bytes = [0u8; 3];
            bytes[..message.len()].copy_from_slice(message);
            let _ = lock(&ring).push(RawMidi { at_ns: stamp_us.saturating_mul(1000), port: index, bytes });
        };
        if let Ok(connection) = input.connect(&port, "Moody", callback, ()) {
            connections.push(connection);
            open.push(name.clone());
        }
    }
    Real { _connections: connections, names: open }
}
