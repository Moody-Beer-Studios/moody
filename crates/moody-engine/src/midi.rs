//! MIDI in the engine (I-1): what a plan gives each track's instrument, and the audio
//! thread's side of it.
//!
//! A track's instrument is the first fx of its chain that takes notes (`Fx::takes_notes`),
//! not bypassed. The plan holds the track's notes and controller events as heard (each
//! MIDI piece of its comp, cut by the piece, its velocities scaled by the item's gain), in
//! seconds and in order; the processor hands each block's share to the instrument with
//! the frame it falls on, sample-accurately, as the chain runs (`Fx::notes`).
//!
//! No note is left hanging: the processor keeps which notes it started on each instrument
//! (by its instance, so across plan swaps) and ends them at frame 0 of the next block it
//! runs after a start, stop, seek or loop, after a swap that changed what the track plays
//! (an edit, a mute), and at the end of a render's range. A start in the middle of the
//! song chases the controllers: the last value of every controller, the pitch bend, the
//! pressure and the program (with its bank) before the start are sent at frame 0. Notes
//! are not chased: one that began before the start is not heard (DESIGN §10 leaves it
//! open; a sustained pad is the case that would want it).
//!
//! Live input: the MIDI ports' events come in on a ring (`LiveIn`) and an armed track
//! that takes MIDI plays what it hears through its instrument, at frame 0 of the next
//! block ("thru"), whatever the monitoring setting: without it an instrument cannot be
//! played at all, and a synth is silent until it is played, so it cannot feed back as a
//! microphone does. Every event also goes out (`Heard`) with the transport position its
//! player heard when playing it, for recording and capture.

use crate::plan::PlanFx;
use moody_dsp::midi::{MidiEvent, Transport};
use moody_model::{ControlKind, LaneId, MidiIn, TempoMap, Track};
use std::sync::Arc;

/// A message the plan plays at `secs` on the transport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PlanEvent {
    pub secs: f64,
    pub bytes: [u8; 3],
}

/// What a track's instrument gets from the plan.
pub(crate) struct PlanMidi {
    /// The instrument's place in the track's chain as the plan has it.
    pub instrument: usize,
    pub events: Vec<PlanEvent>,
    /// Of `events`, so that a swap can tell whether what the track plays changed.
    pub hash: u64,
    /// What it hears of the live input, while armed.
    pub thru: Option<MidiIn>,
}

/// Messages at the same time: note-offs first, so that a note played again is played
/// again; then controllers, so that a note hears the controller set with it; then notes.
fn rank(bytes: [u8; 3]) -> u8 {
    match bytes[0] & 0xf0 {
        0x80 => 0,
        0x90 => 2,
        _ => 1,
    }
}

/// The messages of a controller event: a program with a bank selects it first.
fn control_bytes(c: &moody_model::Control) -> ([[u8; 3]; 3], usize) {
    let ch = c.ch & 15;
    let v = c.value;
    match c.kind {
        ControlKind::Cc(n) => ([[0xb0 | ch, n & 127, v.min(127) as u8], [0; 3], [0; 3]], 1),
        ControlKind::PitchBend => ([[0xe0 | ch, (v & 127) as u8, ((v >> 7) & 127) as u8], [0; 3], [0; 3]], 1),
        ControlKind::Pressure => ([[0xd0 | ch, v.min(127) as u8, 0], [0; 3], [0; 3]], 1),
        ControlKind::Program { bank: None } => ([[0xc0 | ch, v.min(127) as u8, 0], [0; 3], [0; 3]], 1),
        ControlKind::Program { bank: Some(b) } => {
            ([[0xb0 | ch, 0, ((b >> 7) & 127) as u8], [0xb0 | ch, 32, (b & 127) as u8], [0xc0 | ch, v.min(127) as u8, 0]], 3)
        }
    }
}

/// What `track` gives its instrument, if its chain has one: its MIDI pieces when `heard`
/// (not muted away, not frozen), and the live input while armed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plan(
    track: &Track,
    fx: &[PlanFx],
    heard: bool,
    audition: Option<LaneId>,
    mutes: &[crate::plan::RecordMute],
    tempo: &TempoMap,
) -> Option<PlanMidi> {
    let instrument = fx.iter().position(|f| f.notes && !f.bypass)?;
    let mut events = Vec::new();
    if heard {
        // What plays is the model's to say (`Track::played_midi`): the comp across takes,
        // cut and chased at its boundaries, velocities scaled.
        let played = match mutes.iter().find(|m| m.track == track.id) {
            Some(m) => track.played_midi_silent(audition, m.from, m.until, tempo),
            None => track.played_midi(audition, tempo),
        };
        for n in &played.notes {
            let (ch, pitch) = (n.note.ch & 15, n.note.pitch);
            events.push(PlanEvent { secs: n.on, bytes: [0x90 | ch, pitch, n.vel] });
            events.push(PlanEvent { secs: n.off, bytes: [0x80 | ch, pitch, n.note.off_vel] });
        }
        for c in &played.controls {
            let (bytes, count) = control_bytes(&c.control);
            events.extend(bytes[..count].iter().map(|b| PlanEvent { secs: c.at, bytes: *b }));
        }
    }
    events.sort_by(|a, b| a.secs.total_cmp(&b.secs).then(rank(a.bytes).cmp(&rank(b.bytes))));
    // FNV-1a over what plays.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for e in &events {
        for byte in e.secs.to_bits().to_le_bytes().into_iter().chain(e.bytes) {
            hash = (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    let thru = track.props.midi_in.clone().filter(|_| track.props.armed && track.props.freeze.is_none());
    Some(PlanMidi { instrument, events, hash, thru })
}

/// The transport as a plug-in is told it at `secs`.
pub(crate) fn transport(tempo: &TempoMap, secs: f64, playing: bool, looping: Option<(f64, f64)>) -> Transport {
    let beat = tempo.beat_at(secs);
    let (bar, within) = tempo.bar_at(beat);
    let sig = tempo.signature_at_bar(bar);
    Transport {
        playing,
        bpm: tempo.bpm_at(beat),
        beat,
        secs,
        bar_beat: beat - within,
        bar,
        signature: (sig.beats_per_bar, sig.beat_unit),
        looping: looping.map(|(a, b)| (tempo.beat_at(a), tempo.beat_at(b))),
    }
}

/// A message from a MIDI input port, taken at `at_ns` on the clock the audio device
/// stamps its buffers with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawMidi {
    pub at_ns: u64,
    /// The port's place in `LiveIn::ports`.
    pub port: u16,
    pub bytes: [u8; 3],
}

/// The live input as the audio thread holds it: the ring the ports fill, and their names.
pub struct LiveIn {
    pub(crate) events: rtrb::Consumer<RawMidi>,
    pub(crate) ports: Vec<String>,
}

/// A message as the audio thread passed it on: where the transport was for whoever
/// played it (the position they heard, the output latency taken off), whether it was
/// playing, and which run of the transport it was in (a start, a stop, a seek or a loop
/// going round begins another).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub at_ns: u64,
    pub pos: f64,
    pub playing: bool,
    pub run: u64,
    pub port: u16,
    pub bytes: [u8; 3],
}

/// Not a message of any port: the end of a pass of the loop, with where it ended (`Heard`).
pub(crate) const PASS_END: [u8; 3] = [0xff, 0, 0];

/// The notes an instrument has sounding: those the plan started and those played live.
struct Sounding {
    /// `Arc::as_ptr` of the instance's cell.
    key: usize,
    played: [u128; 16],
    live: [u128; 16],
    flush_played: bool,
    flush_live: bool,
}

/// Instruments whose notes are followed; more are played but not followed.
const MOST: usize = 128;
/// Messages to an instrument in one block, at most.
const EVENTS: usize = 8192;
/// Live messages taken in one callback, at most.
const LIVE: usize = 1024;
/// The chase's slots per channel: 128 controllers, pitch bend, pressure, program.
const CHASE: usize = 131;

/// The audio thread's MIDI: made off it, never allocating on it.
pub(crate) struct MidiRt {
    input: Option<Box<LiveIn>>,
    heard: rtrb::Producer<Heard>,
    live: Vec<(u16, [u8; 3])>,
    sounding: Vec<Sounding>,
    buf: Vec<MidiEvent>,
    chase: Box<[u16; 16 * CHASE]>,
    /// A start, stop, seek or loop since the last block was mixed.
    jump: bool,
    run: u64,
}

impl MidiRt {
    pub(crate) fn new() -> (Self, rtrb::Consumer<Heard>) {
        let (heard, out) = rtrb::RingBuffer::new(8192);
        let rt = Self {
            input: None,
            heard,
            live: Vec::with_capacity(LIVE),
            sounding: Vec::with_capacity(MOST),
            buf: Vec::with_capacity(EVENTS),
            chase: Box::new([u16::MAX; 16 * CHASE]),
            jump: true,
            run: 0,
        };
        (rt, out)
    }

    /// The transport jumped or started or stopped: what the plan started ends.
    pub(crate) fn jumped(&mut self) {
        self.jump = true;
        self.run += 1;
    }

    /// A loop went round at `end`, at `at_ns` on the device's clock: what the plan started
    /// ends, and whoever records or captures is told where the pass ended, so that a note
    /// held across the loop point ends with its pass (C-7).
    pub(crate) fn looped(&mut self, end: f64, at_ns: u64) {
        let _ = self.heard.push(Heard { at_ns, pos: end, playing: true, run: self.run, port: u16::MAX, bytes: PASS_END });
        self.jumped();
    }

    /// Puts in another live input, handing back the one it had.
    pub(crate) fn set_input(&mut self, input: Option<Box<LiveIn>>) -> Option<Box<LiveIn>> {
        for s in &mut self.sounding {
            s.flush_live = true;
        }
        std::mem::replace(&mut self.input, input)
    }

    /// Takes in what the ports sent since the last callback and passes it on with the
    /// positions it was heard at: `pos` is the transport at this buffer's start, which the
    /// device handed over at `stamp`'s time (with its output latency).
    pub(crate) fn take_input(&mut self, stamp: Option<(u64, u64)>, pos: f64, playing: bool) {
        self.live.clear();
        let Some(input) = &mut self.input else { return };
        while let Ok(raw) = input.events.pop() {
            if self.live.len() < LIVE {
                self.live.push((raw.port, raw.bytes));
            }
            // A time more than a second off this buffer's is of another clock: taken as now.
            let heard_at = match (playing, stamp) {
                (true, Some((at_ns, latency_ns))) if (raw.at_ns as f64 - at_ns as f64).abs() < 1e9 => {
                    pos + (raw.at_ns as f64 - latency_ns as f64 - at_ns as f64) / 1e9
                }
                _ => pos,
            };
            let _ = self.heard.push(Heard {
                at_ns: raw.at_ns,
                pos: heard_at,
                playing,
                run: self.run,
                port: raw.port,
                bytes: raw.bytes,
            });
        }
    }

    /// After the first block of a callback: the live messages are given once.
    pub(crate) fn live_given(&mut self) {
        self.live.clear();
    }

    /// Whether the jump flag is up, lowering it: once per mixed block, before the tracks.
    pub(crate) fn begin_block(&mut self) -> bool {
        std::mem::take(&mut self.jump)
    }

    /// A plan was swapped in for `old`: an instrument whose track plays something else
    /// now ends the notes the plan started; one that no longer hears the input ends those
    /// played live; one no longer in the plan is forgotten.
    pub(crate) fn swapped(&mut self, old: &crate::plan::Plan, new: &crate::plan::Plan) {
        fn find(plan: &crate::plan::Plan, key: usize) -> Option<&PlanMidi> {
            plan.tracks.iter().find_map(|t| {
                let midi = t.midi.as_ref()?;
                (instrument_key(t, midi)? == key).then_some(midi)
            })
        }
        for s in &mut self.sounding {
            let (before, after) = (find(old, s.key), find(new, s.key));
            match (before, after) {
                (_, None) => s.key = 0,
                (Some(b), Some(a)) => {
                    s.flush_played |= a.hash != b.hash;
                    s.flush_live |= a.thru.is_none();
                }
                (None, Some(a)) => s.flush_live |= a.thru.is_none(),
            }
        }
        self.sounding.retain(|s| s.key != 0);
    }

    /// The messages for `midi`'s instrument (the instance `key`) in a block of `n` frames
    /// whose first is at `t0` on the transport (its content read as late as the track's
    /// shift), the plan's events when `playing`; none past `until`, where what sounds ends.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn feed(
        &mut self,
        midi: &PlanMidi,
        key: usize,
        t0: f64,
        n: usize,
        rate: f64,
        playing: bool,
        until: f64,
        jumped: bool,
    ) -> &[MidiEvent] {
        let Self { buf, live, input, chase, sounding, .. } = self;
        buf.clear();
        let ports = input.as_ref().map(|i| i.ports.as_slice()).unwrap_or(&[]);
        let blank = || Sounding { key, played: [0; 16], live: [0; 16], flush_played: false, flush_live: false };
        if !sounding.iter().any(|s| s.key == key) && sounding.len() < MOST {
            sounding.push(blank());
        }
        let mut untracked = blank();
        let s = match sounding.iter_mut().find(|s| s.key == key) {
            Some(s) => s,
            None => &mut untracked,
        };
        if jumped || s.flush_played {
            offs(buf, &mut s.played, 0);
            s.flush_played = false;
        }
        if s.flush_live || midi.thru.is_none() {
            offs(buf, &mut s.live, 0);
            s.flush_live = false;
        }
        let v = |secs: f64| ((secs - t0) * rate - 1e-6).ceil();
        let first = midi.events.partition_point(|e| v(e.secs) < 0.0);
        if jumped && playing {
            chase_into(buf, chase, &midi.events[..first]);
        }
        if let Some(thru) = &midi.thru {
            for (port, bytes) in live.iter() {
                let name = ports.get(*port as usize).map_or("", String::as_str);
                if thru.hears(name, bytes[0] & 15) && buf.len() < EVENTS {
                    let e = MidiEvent { frame: 0, bytes: *bytes };
                    mark(&mut s.live, e);
                    buf.push(e);
                }
            }
        }
        if playing {
            let end = v(until);
            for e in &midi.events[first..] {
                let at = v(e.secs);
                if at >= n as f64 || at >= end {
                    break;
                }
                if buf.len() < EVENTS {
                    let e = MidiEvent { frame: at as u32, bytes: e.bytes };
                    mark(&mut s.played, e);
                    buf.push(e);
                }
            }
            // A render's range ends here: so does every note it began.
            if (0.0..n as f64).contains(&end) {
                offs(buf, &mut s.played, end as u32);
            }
        }
        buf
    }
}

/// What tells an instrument's notes apart across plans: its instance.
pub(crate) fn instrument_key(track: &crate::plan::PlanTrack, midi: &PlanMidi) -> Option<usize> {
    track.fx.get(midi.instrument).map(|f| Arc::as_ptr(&f.cell) as *const () as usize)
}

/// Notes as sounding or not, by their messages.
fn mark(bits: &mut [u128; 16], e: MidiEvent) {
    let (ch, pitch) = (e.channel() as usize, e.bytes[1] & 127);
    if e.is_note_on() {
        bits[ch] |= 1 << pitch;
    } else if e.is_note_off() {
        bits[ch] &= !(1u128 << pitch);
    }
}

/// Note-offs at `frame` for every note of `bits`, which are then none.
fn offs(buf: &mut Vec<MidiEvent>, bits: &mut [u128; 16], frame: u32) {
    for (ch, set) in bits.iter_mut().enumerate() {
        let mut left = *set;
        while left != 0 && buf.len() < EVENTS {
            let pitch = left.trailing_zeros() as u8;
            left &= left - 1;
            buf.push(MidiEvent::note_off(frame, ch as u8, pitch, 0));
        }
        *set = 0;
    }
}

/// The last value of every controller, the bend, the pressure and the program in
/// `before`, at frame 0: the controllers first, so that a bank comes before its program.
fn chase_into(buf: &mut Vec<MidiEvent>, chase: &mut [u16; 16 * CHASE], before: &[PlanEvent]) {
    chase.fill(u16::MAX);
    for e in before {
        let ch = (e.bytes[0] & 15) as usize;
        let slot = match e.bytes[0] & 0xf0 {
            0xb0 => e.bytes[1] as usize & 127,
            0xe0 => 128,
            0xd0 => 129,
            0xc0 => 130,
            _ => continue,
        };
        let value = if slot == 128 {
            e.bytes[1] as u16 | (e.bytes[2] as u16) << 7
        } else {
            e.bytes[if slot < 128 { 2 } else { 1 }] as u16
        };
        chase[ch * CHASE + slot] = value;
    }
    for ch in 0..16u8 {
        for slot in 0..CHASE {
            let value = chase[ch as usize * CHASE + slot];
            if value == u16::MAX || buf.len() >= EVENTS {
                continue;
            }
            let bytes = match slot {
                0..=127 => [0xb0 | ch, slot as u8, value as u8],
                128 => [0xe0 | ch, (value & 127) as u8, (value >> 7) as u8],
                129 => [0xd0 | ch, value as u8, 0],
                _ => [0xc0 | ch, value as u8, 0],
            };
            buf.push(MidiEvent { frame: 0, bytes });
        }
    }
}
