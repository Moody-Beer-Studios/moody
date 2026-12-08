//! The real-time half: a transport in seconds and a block processor that never allocates,
//! locks or touches disk (B-5, checked in debug builds by assert_no_alloc).

use crate::auto::{Curve, ramp};
use crate::monitor::{Hear, MonitorIn};
use crate::plan::{Input, Plan, PlanContent, PlanFx, PlanItem, PlanOut, PlanTrack, Room};
use crate::pool::{Task, Workers};
use crate::recorder::Sync;
use assert_no_alloc::assert_no_alloc;
use moody_dsp::midi::{MOST_EVENTS, MidiEvent};
use moody_model::Fade;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Acquire, Ordering::Relaxed, Ordering::Release};
use std::time::Instant;

pub const MAX_BLOCK: usize = 1024;

/// A stopped transport lets the fx ring out (a reverb's tail, a delay's echoes, what the
/// graph still held): the graph runs on until it has given nothing above `QUIET` for
/// `QUIET_SECS`, long enough for the gap between two echoes, or for `RING_SECS` at most.
const QUIET: f32 = 1e-5;
const QUIET_SECS: f64 = 2.0;
const RING_SECS: f64 = 60.0;

/// How fast a gain changed by hand moves, in gain a second: a fader, a pan, a mute or a
/// solo goes from unity to silence in 10 ms, and an fx is switched in or out in as long,
/// so that neither clicks. Lanes are ramped by their own grid (`auto.rs`).
const SLEW: f32 = 100.0;

/// What a processor that a device plays through does at a start and a stop, so that
/// neither clicks in the middle of a sound: the items (not what is heard live, nor the fx)
/// fade in over the first, and play on fading out over the second while the transport is
/// already told as standing. A render does neither: its first and last frames are exact.
const START_SECS: f64 = 0.005;
const STOP_SECS: f64 = 0.010;
/// The fades either side of a jump from one stretch of a route to the next: as long as
/// the ramp a cut item gets (`plan.rs`), so that an arrangement plays as it would applied.
const JUMP_SECS: f64 = 0.0015;

/// The fades of a start and a stop, by the place in the song an item is read at and not
/// by when: a track is read as much later as the fx elsewhere make it wait, so every track
/// (and a track rendered in place as the same track live) comes in from the place the
/// transport started at and goes out at the place it stopped at, together at the output.
///
/// Only what the start cuts into fades in: an item, or a click, that begins at the start
/// or after it has its own beginning, and a note played from the playhead keeps its attack.
#[derive(Clone, Copy)]
struct Edge {
    /// Where the transport started: nothing before it sounds, and it fades in from there.
    rise: Option<f64>,
    /// Where the transport was stopped: it fades out from there.
    fall: Option<f64>,
    /// Whether the rise and the fall are those of a route's jump, which are short.
    rise_jump: bool,
    fall_jump: bool,
}

impl Edge {
    /// The start's fade for something that begins at `begins`, if the start cut into it.
    fn cuts(&self, begins: f64) -> Option<f64> {
        self.rise.filter(|from| begins < from - 1e-9)
    }

    fn rise(&self, from: f64, at: f64) -> f32 {
        let secs = if self.rise_jump { JUMP_SECS } else { START_SECS };
        ((at - from) / secs).clamp(0.0, 1.0) as f32
    }

    fn fall(&self, at: f64) -> f32 {
        let secs = if self.fall_jump { JUMP_SECS } else { STOP_SECS };
        self.fall.map_or(1.0, |from| (1.0 - (at - from) / secs).clamp(0.0, 1.0)) as f32
    }
}

/// Moves a gain from `from` toward `to` over the frames of `out`, by `step` a frame at
/// most. Returns where it got to.
fn glide(out: &mut [f32], from: f32, to: f32, step: f32) -> f32 {
    let mut g = from;
    for x in out {
        g = toward(g, to, step);
        *x = g;
    }
    g
}

/// `g` a step nearer `to`, landing on it exactly.
fn toward(g: f32, to: f32, step: f32) -> f32 {
    if (to - g).abs() <= step { to } else { g + step.copysign(to - g) }
}

/// What running a chain needs besides the chain: room for the signal before an fx while
/// the fx is switched in or out, how far the switch moves in a frame, and whether the
/// graph runs only to let a stopped transport ring out, when what only measures rests.
struct Dry<'a> {
    l: &'a mut [f32],
    r: &'a mut [f32],
    step: f32,
    ringing: bool,
}

/// The first frame at or after a point `secs` ahead. A frame that lands within a millionth
/// of a frame of the point counts as on it, so rounding in the seconds arithmetic can
/// never open a one-frame gap or overlap between items that meet.
fn frames_until(secs: f64, rate: f64) -> u64 {
    (secs * rate - 1e-6).ceil().max(0.0) as u64
}

fn curve(fade: &Fade, x: f64) -> f32 {
    fade.gain(x) as f32
}

pub enum Cmd {
    Play,
    Stop,
    Seek(f64),
    /// Repeat between two positions, or `None` to play straight on.
    Loop(Option<(f64, f64)>),
    /// Play these stretches one after another and stop after the last (O-4), or `None` to
    /// play the song as it lies. A loop comes before it.
    Route(Option<Box<Route>>),
    /// Which stretch of the route the transport is in, where a seek alone cannot say: one
    /// stretch may hold a place another holds too.
    Leg(usize),
    Plan(Arc<Plan>),
    /// The input to monitor from, or `None` once it is closed.
    Monitor(Option<Box<MonitorIn>>),
    /// Bus buffers for plans with more tracks than the ones there are; sent before such a
    /// plan.
    Scratch(Box<Scratch>),
    /// The audio threads that help with a block, or none to mix on the device's alone.
    Pool(Option<Arc<Workers>>),
    /// The monitor section (X-8): what the mix's own outputs hear, after the master.
    Listen(Listen),
    /// The live MIDI input, or `None` once its ports are closed (`midi.rs`).
    MidiIn(Option<Box<crate::midi::LiveIn>>),
    /// A note sounded from the window on a track (`midi::track_key`), for so many frames.
    Try {
        track: u64,
        bytes: [u8; 3],
        frames: u32,
    },
    /// The track the trackpad plays (`midi::track_key`), or 0 for none: it hears the
    /// Trackpad port armed or not.
    Trackpad(u64),
}

/// The monitor section as the audio thread applies it to the master's outputs, and to
/// nothing else: not to a track's outputs of its own, not to a render, not to the meters
/// (X-8). Its gain glides over a block, so that dim and mute do not click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listen {
    pub gain: f32,
    /// Left and right summed and halved, to both.
    pub mono: bool,
    /// Left to the right and right to the left.
    pub swap: bool,
}

impl Default for Listen {
    fn default() -> Self {
        Self { gain: 1.0, mono: false, swap: false }
    }
}

/// What the audio thread has finished with, to be freed on the main thread.
pub(crate) enum Garbage {
    Route(#[allow(dead_code)] Box<Route>),
    Plan(#[allow(dead_code)] Arc<Plan>),
    Monitor(#[allow(dead_code)] Box<MonitorIn>),
    Scratch(#[allow(dead_code)] Box<Scratch>),
    MidiIn(#[allow(dead_code)] Box<crate::midi::LiveIn>),
    Pool(#[allow(dead_code)] Arc<Workers>),
}

/// The stretches of the song an arrangement plays, start and end in seconds, in order
/// (`moody_model::Arrangement::legs`): at the end of one the transport jumps to the start
/// of the next, and it stops at the end of the last.
pub struct Route(pub Vec<(f64, f64)>);

/// What a processor mixes in: left and right of a block for each bus and for each slot (a
/// connection from a track to a bus, `plan::Graph`), each instrument's events for the block,
/// and the counters and ready list by which the tracks are handed out to the threads.
pub struct Scratch {
    room: Room,
    buses: Vec<f32>,
    slots: Vec<f32>,
    events: Vec<MidiEvent>,
    counts: Vec<usize>,
    pending: Vec<AtomicU32>,
    queue: Vec<AtomicUsize>,
}

impl Scratch {
    pub(crate) fn new(room: Room) -> Self {
        Self {
            room,
            buses: vec![0.0; room.buses * 2 * MAX_BLOCK],
            slots: vec![0.0; room.slots * 2 * MAX_BLOCK],
            events: vec![MidiEvent { frame: 0, bytes: [0; 3] }; room.midi * MOST_EVENTS],
            counts: vec![0; room.midi],
            pending: (0..room.buses).map(|_| AtomicU32::new(0)).collect(),
            queue: (0..room.buses).map(|_| AtomicUsize::new(EMPTY)).collect(),
        }
    }

    pub(crate) fn room(&self) -> Room {
        self.room
    }
}

/// A place in the ready list that no track has been put in yet, and an instrument that gets
/// no events in a block.
const EMPTY: usize = usize::MAX;

/// The left and right of bus `index` of a run of buses.
fn bus(buses: &mut [f32], index: usize) -> (&mut [f32], &mut [f32]) {
    buses[index * 2 * MAX_BLOCK..(index + 1) * 2 * MAX_BLOCK].split_at_mut(MAX_BLOCK)
}

/// The fewest buses a processor starts with, so that small edits never wait for more.
const MIN_BUSES: usize = 16;

/// What the rest of the app may read while the engine runs.
#[derive(Default)]
pub struct Shared {
    pos: AtomicU64,
    playing: AtomicBool,
    peak: [AtomicU32; 2],
    /// The stretch of the route the transport is in, counted from 1; 0 for none.
    leg: AtomicU64,
    /// A callback panicked: the processor's state may be torn, so it plays silence from
    /// then on and the window says so.
    failed: AtomicBool,
    /// Frames mixed, and nanoseconds spent on the master's fx, since last read
    /// (`take_mixed`): what each track's `Meter::busy` is a share of.
    mixed: AtomicU64,
    master_busy: AtomicU64,
}

impl Shared {
    /// Where the song was heard to be at the last callback (`Processor::heard`).
    pub fn pos(&self) -> f64 {
        f64::from_bits(self.pos.load(Relaxed))
    }

    pub fn playing(&self) -> bool {
        self.playing.load(Relaxed)
    }

    /// The stretch of the route the transport was in at the last callback, counted from 0.
    pub fn leg(&self) -> Option<usize> {
        (self.leg.load(Relaxed) as usize).checked_sub(1)
    }

    /// Left and right output peak since the last call.
    pub fn take_peak(&self) -> [f32; 2] {
        [f32::from_bits(self.peak[0].swap(0, Relaxed)), f32::from_bits(self.peak[1].swap(0, Relaxed))]
    }

    /// Seconds of sound mixed, and seconds spent on the master, since the last call.
    pub fn take_mixed(&self, rate: f64) -> (f64, f64) {
        (self.mixed.swap(0, Relaxed) as f64 / rate.max(1.0), self.master_busy.swap(0, Relaxed) as f64 / 1e9)
    }

    /// Whether a callback panicked, after which the output is silent.
    pub fn failed(&self) -> bool {
        self.failed.load(Relaxed)
    }
}

/// The control side: commands in, retired plans out (so they are freed off the RT thread).
pub struct Control {
    cmds: rtrb::Producer<Cmd>,
    retired: rtrb::Consumer<Garbage>,
    pub shared: Arc<Shared>,
    /// Where the transport was at each stamped buffer, for the recorder to take.
    pub syncs: Option<rtrb::Consumer<Sync>>,
    /// The live MIDI as it was heard, for recording and capture.
    pub heard: Option<rtrb::Consumer<crate::midi::Heard>>,
    /// What goes to the hardware MIDI ports, each message with its time (`midi_out.rs`).
    pub midi_out: Option<crate::midi_out::Inbox>,
}

impl Control {
    /// Queues a command for the next block. Returns false if the queue is full.
    pub fn send(&mut self, cmd: Cmd) -> bool {
        self.cmds.push(cmd).is_ok()
    }

    /// Frees the plans the audio thread has finished with. Call it regularly.
    pub fn collect_garbage(&mut self) -> usize {
        let mut n = 0;
        while self.retired.pop().is_ok() {
            n += 1;
        }
        n
    }
}

pub struct Processor {
    plan: Arc<Plan>,
    /// Transport position = anchor + frames / rate. The anchor is in seconds, so a rate
    /// change only has to re-anchor.
    anchor: f64,
    frames: u64,
    playing: bool,
    /// Where the transport last began to run on: at a start, a seek or the loop's start.
    /// Nothing before it has been heard, however late the fx make the mix.
    started: f64,
    /// Stopped and ringing out: frames since the stop, and since the output went quiet.
    ring: Option<(u64, u64)>,
    /// The block being mixed runs for the ringing alone: nothing plays, nothing is heard
    /// live and no instrument waits to be played.
    ringing: bool,
    /// Whether starts and stops are faded (`START_SECS`): for a device, not for a render.
    soft: bool,
    /// Where the transport started, while a track may still read the fade in after it.
    rising: Option<f64>,
    /// A stop that is fading the items out: the frames still to come (what the fx hold,
    /// and the fade), where the transport stands once they are played, and where it was
    /// stopped. Until then it reads on.
    stopping: Option<(u32, f64, f64)>,
    looping: Option<(f64, f64)>,
    route: Option<Box<Route>>,
    /// The stretch of the route the transport is in; none while it is in none, and then
    /// it plays straight on.
    leg: Option<usize>,
    /// Whether `rising` is the fade after a route's jump.
    jumped: bool,
    l: Vec<f32>,
    r: Vec<f32>,
    /// What the device's thread mixes a track with; each worker has its own.
    lane: Lane,
    /// The threads that help with a block, and how long the tracks took in the last.
    pool: Option<Arc<Workers>>,
    work_ns: u64,
    cmds: rtrb::Consumer<Cmd>,
    retired: rtrb::Producer<Garbage>,
    shared: Arc<Shared>,
    syncs: rtrb::Producer<Sync>,
    /// When the device handed over the buffer about to be processed, and its latency.
    stamp: Option<(u64, u64)>,
    /// The input heard by monitoring tracks, while one is open (R-8).
    monitor: Option<Box<MonitorIn>>,
    scratch: Box<Scratch>,
    /// Offline only: what reaches the output (see `Tap`), and the time past which items
    /// are silent, so that a render of a stretch ends where it says and only fx ring on.
    tap: Tap,
    items_until: f64,
    /// Offline only: tracks (by their place in the plan) whose own output is kept besides,
    /// each as a stem render of it alone would hear it, and where (`stem`): so that the
    /// master and every stem of a range come from one pass.
    stems: Vec<usize>,
    stem_buf: Vec<f32>,
    listen: Listen,
    /// The monitor gain reached at the end of the last block, which the next glides on from.
    listen_gain: f32,
    /// Where the master's fader has got to, as a track's `Meter::gain`; unset as it is.
    master_gain: f32,
    /// What the instruments get, and which notes they have sounding (`midi.rs`).
    midi: crate::midi::MidiRt,
}

/// What a thread mixes a track with: per-frame item gain (level and fades), room for the
/// track's signal before an fx while it is switched in or out and for a delayed send, and
/// the per-frame gains of automation (X-7). Made once per thread.
pub struct Lane {
    g: Vec<f32>,
    tl: Vec<f32>,
    tr: Vec<f32>,
    ramps: Box<Ramps>,
}

impl Lane {
    pub(crate) fn new() -> Self {
        Self {
            g: vec![0.0; MAX_BLOCK],
            tl: vec![0.0; MAX_BLOCK],
            tr: vec![0.0; MAX_BLOCK],
            ramps: Box::new(Ramps { gain: [[0.0; MAX_BLOCK]; 2], mute: [[0.0; MAX_BLOCK]; 1], send: [[0.0; MAX_BLOCK]; 1] }),
        }
    }
}

/// Per-frame gains automation is ramped into: left and right of a fader and pan, a mute,
/// and a send's level.
struct Ramps {
    gain: [[f32; MAX_BLOCK]; 2],
    mute: [[f32; MAX_BLOCK]; 1],
    send: [[f32; MAX_BLOCK]; 1],
}

/// Where a block is on the transport, for automation: `frames` from where it was placed
/// at `anchor` seconds.
#[derive(Clone, Copy)]
struct Clock {
    anchor: f64,
    frames: u64,
    rate: f64,
}

impl Clock {
    /// The transport time of frame `i` of the block.
    fn at(&self, i: usize) -> f64 {
        self.anchor + (self.frames + i as u64) as f64 / self.rate
    }

    /// `value` at the grid nodes, ramped frame by frame into `out`.
    fn ramp<const C: usize>(&self, out: &mut [[f32; MAX_BLOCK]; C], n: usize, value: impl Fn(f64) -> [f32; C]) {
        ramp(out, n, self.anchor, self.frames, self.rate, value);
    }
}

/// What a render hears: the master as played, or one track's output alone (a stem), sent
/// straight to the master bus while every other way to it is shut, then through the
/// master's fx and fader or not. Everything else still runs, so that what the track
/// receives (from sends, from children) is as in the mix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tap {
    /// The track by its place in the plan's processing order; `None` is the whole mix.
    pub track: Option<usize>,
    pub master: bool,
}

impl Tap {
    pub const MASTER: Tap = Tap { track: None, master: true };
}

impl Processor {
    pub fn new(plan: Arc<Plan>) -> (Self, Control) {
        let (cmd_tx, cmd_rx) = rtrb::RingBuffer::new(256);
        let (ret_tx, ret_rx) = rtrb::RingBuffer::new(64);
        let (sync_tx, sync_rx) = rtrb::RingBuffer::new(1024);
        let shared = Arc::new(Shared::default());
        let scratch = Box::new(Scratch::new(plan.room().max(Room { buses: MIN_BUSES, ..Room::default() })));
        let (midi, heard, midi_out) = crate::midi::MidiRt::new();
        let processor = Self {
            plan,
            anchor: 0.0,
            frames: 0,
            playing: false,
            started: 0.0,
            ring: None,
            ringing: false,
            soft: false,
            rising: None,
            stopping: None,
            looping: None,
            route: None,
            leg: None,
            jumped: false,
            l: vec![0.0; MAX_BLOCK],
            r: vec![0.0; MAX_BLOCK],
            lane: Lane::new(),
            pool: None,
            work_ns: 0,
            cmds: cmd_rx,
            retired: ret_tx,
            shared: shared.clone(),
            syncs: sync_tx,
            stamp: None,
            monitor: None,
            scratch,
            tap: Tap::MASTER,
            items_until: f64::INFINITY,
            stems: Vec::new(),
            stem_buf: Vec::new(),
            listen: Listen::default(),
            listen_gain: 1.0,
            master_gain: f32::NAN,
            midi,
        };
        let control =
            Control { cmds: cmd_tx, retired: ret_rx, shared, syncs: Some(sync_rx), heard: Some(heard), midi_out: Some(midi_out) };
        (processor, control)
    }

    pub fn pos(&self) -> f64 {
        self.anchor + self.frames as f64 / self.plan.rate
    }

    /// Seconds the fx delay the mix by: the transport is that far ahead of what leaves
    /// the graph.
    fn late(&self) -> f64 {
        self.plan.latency as f64 / self.plan.rate
    }

    /// Where the song is for whoever listens: the transport while it stands, and what
    /// leaves the graph while it plays, which the fx's latency keeps behind the transport.
    /// The playhead, a recording and what is written of automation all go by this.
    pub fn heard(&self) -> f64 {
        match self.playing {
            true => (self.pos() - self.late()).max(self.started.min(self.pos())),
            false => self.standing(),
        }
    }

    /// Where a stopped transport stands, also while its stop still fades out.
    fn standing(&self) -> f64 {
        self.stopping.map_or_else(|| self.pos(), |(_, at, _)| at)
    }

    /// Fades starts and stops from now on: for the processor a device plays through.
    pub fn soften(&mut self) {
        self.soft = true;
    }

    /// Main thread: mixes with these threads from now on, or on the calling thread alone.
    pub(crate) fn set_pool(&mut self, pool: Option<Arc<Workers>>) {
        self.pool = pool;
    }

    /// Stops the transport where it was heard, so that the playhead stays where the
    /// listener was when it stopped. The items end there, faded out when it is `soft`; the
    /// fx ring out.
    fn stand(&mut self) {
        if self.playing {
            let at = self.heard();
            self.ring = Some((0, 0));
            match self.soft {
                true => {
                    let frames = ((self.late() + STOP_SECS) * self.plan.rate).ceil() as u32;
                    self.stopping = Some((frames.max(1), at, self.pos()));
                }
                false => (self.anchor, self.frames) = (at, 0),
            }
        }
        self.playing = false;
    }

    /// Ends a stop that still fades out: the transport is where it stands.
    fn settle(&mut self) {
        if let Some((_, at, _)) = self.stopping.take() {
            (self.anchor, self.frames, self.rising) = (at, 0, None);
        }
    }

    /// The fades the items are read through now, if a start or a stop is still fading, or
    /// the stretch of the route the transport is in ends within `secs`.
    fn edge(&self, secs: f64) -> Option<Edge> {
        let stop = self.stopping.map(|(.., from)| from);
        let jump = self.leg_end().map(|end| end - JUMP_SECS).filter(|from| stop.is_none() && self.pos() + secs > *from);
        let fall = stop.or(jump);
        let edge = Edge { rise: self.rising, fall, rise_jump: self.jumped, fall_jump: jump.is_some() };
        (self.rising.is_some() || fall.is_some()).then_some(edge)
    }

    /// Where the stretch of the route being played ends. A loop comes before the route.
    fn leg_end(&self) -> Option<f64> {
        let route = self.route.as_ref().filter(|_| self.playing && self.looping.is_none())?;
        self.leg.and_then(|n| route.0.get(n)).map(|(_, end)| *end)
    }

    /// Finds the stretch of the route that holds `t`: the one the transport is in, else
    /// the next that does, else the first.
    fn find_leg(&mut self, t: f64) {
        let Some(route) = &self.route else {
            self.leg = None;
            return;
        };
        let holds = |n: &usize| route.0.get(*n).is_some_and(|(a, b)| t >= a - 1e-9 && t < b - 1e-9);
        let from = self.leg.unwrap_or(0).min(route.0.len());
        self.leg = (from..route.0.len()).chain(0..from).find(holds);
    }

    /// Stops at `at`, the end of the route: as `stand`, but the transport stands at the
    /// end of what was played rather than where it was last heard.
    fn arrive(&mut self, at: f64) {
        self.ring = Some((0, 0));
        match self.soft {
            true => {
                let frames = ((self.late() + STOP_SECS) * self.plan.rate).ceil() as u32;
                // The items have faded out by `at` already: nothing after it is read in.
                self.stopping = Some((frames.max(1), at, at - STOP_SECS));
            }
            false => (self.anchor, self.frames) = (at, 0),
        }
        self.playing = false;
        self.midi.jumped();
        // It is no longer in the last stretch: played again it is in whichever holds it.
        self.leg = None;
        self.find_leg(at);
    }

    /// Counts a block of `n` frames that peaked at `peak` towards the end of the ringing.
    fn rung(&mut self, n: usize, peak: f32) {
        let Some((run, quiet)) = self.ring else { return };
        let (run, quiet) = (run + n as u64, if peak < QUIET { quiet + n as u64 } else { 0 });
        let rate = self.plan.rate;
        self.ring = (quiet as f64 <= QUIET_SECS * rate && run as f64 <= RING_SECS * rate).then_some((run, quiet));
    }

    pub fn rate(&self) -> f64 {
        self.plan.rate
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    /// Main thread, engine stopped (the device went away or changed rate). Installs a plan
    /// for the new rate and keeps the transport where it was in seconds.
    pub fn reconfigure(&mut self, plan: Arc<Plan>) {
        drop(self.replace_plan(plan));
    }

    /// As `reconfigure`, handing back the plan it held, for whoever must drop it.
    pub(crate) fn replace_plan(&mut self, plan: Arc<Plan>) -> Arc<Plan> {
        self.settle();
        self.anchor = self.pos();
        self.frames = 0;
        if !self.scratch.room().fits(plan.room()) {
            *self.scratch = Scratch::new(self.scratch.room().grown(plan.room()));
        }
        // Instances it shares with the plan before may have been set since.
        if plan.rate == self.plan.rate {
            tune(&self.plan, &plan);
        }
        self.midi.swapped(&self.plan, &plan);
        std::mem::replace(&mut self.plan, plan)
    }

    /// Offline: starts a render at `from` seconds that hears `tap`, its items silent from
    /// `until` on. Every fx and delay line starts afresh, as at a seek.
    pub(crate) fn start_render(&mut self, from: f64, until: f64, tap: Tap) {
        self.anchor = from;
        self.frames = 0;
        self.started = from;
        self.playing = true;
        self.looping = None;
        (self.route, self.leg, self.rising, self.jumped) = (None, None, None, false);
        self.tap = tap;
        self.items_until = until;
        self.stems.clear();
        self.midi.jumped();
        self.reset_graph();
    }

    /// Offline: as `start_render` with `tap`, keeping besides the own output of each track
    /// of `stems` (by its place in the plan): what it gives its bus after its fader, and
    /// what it sends straight to the master, which is what a stem of it alone hears without
    /// the master. The mix is not changed by it. Read with `stem` after each block.
    pub(crate) fn start_render_stems(&mut self, from: f64, until: f64, tap: Tap, stems: &[usize]) {
        self.start_render(from, until, tap);
        self.stems = stems.to_vec();
        self.stem_buf = vec![0.0; stems.len() * 2 * MAX_BLOCK];
    }

    /// The `n` frames of the last block of the `k`th of the stems kept.
    pub(crate) fn stem(&self, k: usize, n: usize) -> (&[f32], &[f32]) {
        let (l, r) = self.stem_buf[k * 2 * MAX_BLOCK..(k + 1) * 2 * MAX_BLOCK].split_at(MAX_BLOCK);
        (&l[..n], &r[..n])
    }

    /// Offline, after `start_render`: the render follows `route` from its first stretch
    /// (an arrangement as it plays, O-9), jumping as playback does; after the last the
    /// items are silent and only the fx ring on. Nothing for an empty route.
    pub(crate) fn start_route(&mut self, route: &[(f64, f64)]) {
        let Some((from, _)) = route.first() else { return };
        self.route = Some(Box::new(Route(route.to_vec())));
        self.leg = Some(0);
        (self.anchor, self.frames, self.started) = (*from, 0, *from);
        self.items_until = f64::INFINITY;
    }

    /// Offline: how many frames the next block may have, `max` at most, so that it ends
    /// where the route jumps or ends.
    pub(crate) fn until_turn(&self, max: usize) -> usize {
        let left = self.leg_end().map(|end| frames_until(end - self.pos(), self.plan.rate) as usize);
        left.map_or(max, |frames| frames.clamp(1, max))
    }

    /// Offline: the next `l.len()` frames (at most `MAX_BLOCK`) of a render. A block that
    /// ends where the route does (`until_turn`) is followed by the jump.
    pub(crate) fn render_block(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(MAX_BLOCK);
        let turn = self.leg_end().filter(|end| frames_until(end - self.pos(), self.plan.rate) as usize <= n);
        let edge = self.edge(n as f64 / self.plan.rate);
        let _ = self.mix(n, true, false, edge);
        l[..n].copy_from_slice(&self.l[..n]);
        r[..n].copy_from_slice(&self.r[..n]);
        self.frames += n as u64;
        self.rising = self.rising.filter(|from| self.pos() - self.late() < from + START_SECS);
        let Some(end) = turn else { return };
        let next = self.leg.map_or(0, |n| n + 1);
        match self.route.as_ref().and_then(|r| r.0.get(next)).map(|(start, _)| *start) {
            Some(start) => {
                (self.anchor, self.frames, self.started) = (start, 0, start);
                self.leg = Some(next);
                (self.rising, self.jumped) = (Some(start), true);
                self.midi.jumped();
            }
            // The transport runs on for the tail with nothing to play.
            None => {
                (self.route, self.leg) = (None, None);
                self.items_until = end;
            }
        }
    }

    /// Offline, after `start_render`: runs `blocks` silent blocks of `n` frames through every
    /// fx that runs, with the transport stopped where the render starts, so that its first
    /// block is not the first it processes. A hosted instrument just activated plays the
    /// notes of its first blocks late (EZdrummer 3: a hit on the render's first frame came
    /// 1024 frames late; one that had been playing was on time). The position does not move.
    pub(crate) fn warm(&mut self, blocks: usize, n: usize) {
        let n = n.min(MAX_BLOCK);
        let transport = crate::midi::transport(&self.plan.tempo, self.pos(), false, None);
        let (l, r) = (&mut self.l[..n], &mut self.r[..n]);
        for _ in 0..blocks {
            let tracks = self.plan.tracks.iter().map(|t| (&t.fx, t.mono));
            for (chain, mono) in tracks.chain([(&self.plan.master.fx, false)]) {
                for fx in chain.iter().filter(|fx| !fx.bypass) {
                    // SAFETY: the processor's thread runs the plan, one cell at a time.
                    let instance = unsafe { fx.cell.get() };
                    instance.transport(&transport);
                    l.fill(0.0);
                    r.fill(0.0);
                    match mono {
                        true => instance.process_mono(l, r),
                        false => instance.process(l, r),
                    }
                }
            }
        }
        l.fill(0.0);
        r.fill(0.0);
    }

    /// What the processor has room for.
    pub(crate) fn room(&self) -> Room {
        self.scratch.room()
    }

    /// Main thread, engine stopped. Mixes one block at the current position and throws it
    /// away, so the first real callback does not pay for cold memory, then forgets what
    /// the fx heard.
    pub fn prime(&mut self) {
        let _ = self.mix(MAX_BLOCK, true, false, None);
        self.reset_graph();
    }

    /// Clears the state of every fx and delay line, as a seek or a start does: what plays
    /// next owes nothing to what played before.
    fn reset_graph(&mut self) {
        let t = self.pos();
        for fx in self.plan.fx() {
            // SAFETY: the processor's thread runs the plan, one cell at a time.
            let instance = unsafe { fx.cell.get() };
            // An automated parameter starts where its lane is (the reset ends a built-in's
            // glide), so a render from inside a curve is the song's render from there.
            for auto in &fx.autos {
                if let Some(v) = auto.curve.at(t) {
                    auto.sent.store(v.to_bits(), Relaxed);
                    instance.set_param(auto.id, v);
                }
            }
            instance.reset();
            fx.wet.forget();
        }
        for delay in self.plan.delays() {
            // SAFETY: as above.
            unsafe { delay.get() }.clear();
        }
        // What plays next starts at the levels asked for: nothing glides in from before.
        for track in &self.plan.tracks {
            track.meter.gain.forget();
        }
        self.master_gain = f32::NAN;
    }

    /// Main thread, engine stopped because the device went away (E-7): takes in what was
    /// sent so far, then stops the transport where it is, so that nothing plays by itself
    /// when a device is back.
    pub fn halt(&mut self) {
        self.drain_commands();
        self.stand();
        self.settle();
        self.shared.playing.store(false, Relaxed);
        self.shared.pos.store(self.pos().to_bits(), Relaxed);
    }

    /// Says when the device handed over the next buffer to be processed (any clock the
    /// input shares) and the output device's latency, so recordings can be placed.
    pub fn stamp(&mut self, at_ns: u64, latency_ns: u64) {
        self.stamp = Some((at_ns, latency_ns));
    }

    /// Fills an interleaved buffer. Real-time safe.
    pub fn process(&mut self, out: &mut [f32], channels: usize) {
        if channels == 0 {
            return;
        }
        self.guarded(out, |p, out| assert_no_alloc(|| p.process_inner(out, channels)));
    }

    /// Runs `block`, and keeps a panic in it from unwinding into the device's callback,
    /// which would abort the app with the project unsaved. The block is silenced, and so
    /// is every one after. (A debug build still aborts: the panic allocates under
    /// `assert_no_alloc`.)
    fn guarded(&mut self, out: &mut [f32], block: impl FnOnce(&mut Self, &mut [f32])) {
        if self.shared.failed() {
            out.fill(0.0);
            return;
        }
        let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| block(self, &mut *out)));
        if done.is_err() {
            out.fill(0.0);
            self.shared.failed.store(true, Relaxed);
        }
    }

    fn drain_commands(&mut self) {
        // A plan swap needs room to hand the old plan back, so stop reading when there is none.
        while !self.retired.is_full() {
            let Ok(cmd) = self.cmds.pop() else { break };
            match cmd {
                Cmd::Play => {
                    self.settle();
                    if !self.playing {
                        self.reset_graph();
                        self.midi.jumped();
                        self.started = self.pos();
                        self.ring = None;
                        self.rising = self.soft.then(|| self.pos());
                        self.jumped = false;
                    }
                    self.playing = true;
                }
                Cmd::Stop => {
                    if self.playing {
                        self.midi.jumped();
                    }
                    self.stand();
                }
                Cmd::Seek(t) => {
                    let t = if t.is_finite() { t.max(0.0) } else { 0.0 };
                    self.find_leg(t);
                    // A stop that still fades out goes on fading: the transport stands
                    // at the new place once it has.
                    if let Some((left, _, from)) = self.stopping {
                        self.stopping = Some((left, t, from));
                        self.started = t;
                        self.midi.jumped();
                        continue;
                    }
                    self.anchor = t;
                    self.frames = 0;
                    self.started = self.anchor;
                    self.midi.jumped();
                    // A stopped transport that is moved leaves the fx ringing (Space puts
                    // the playhead back): they start afresh when it plays.
                    if self.playing {
                        self.reset_graph();
                        self.rising = self.soft.then_some(self.anchor);
                        self.jumped = false;
                    }
                }
                Cmd::Loop(range) => self.looping = range.filter(|(a, b)| *a >= 0.0 && b - a >= 0.001),
                Cmd::Route(route) => {
                    let route = route.filter(|r| !r.0.is_empty() && r.0.iter().all(|(a, b)| *a >= 0.0 && b - a >= 0.001));
                    if let Some(old) = std::mem::replace(&mut self.route, route) {
                        let _ = self.retired.push(Garbage::Route(old));
                    }
                    self.leg = None;
                    self.find_leg(self.standing());
                }
                Cmd::Leg(n) => {
                    if self.route.as_ref().is_some_and(|r| n < r.0.len()) {
                        self.leg = Some(n);
                    }
                }
                Cmd::Plan(plan) => {
                    // A plan for another rate was compiled for a device that is gone.
                    let old = if plan.rate == self.plan.rate {
                        tune(&self.plan, &plan);
                        self.midi.swapped(&self.plan, &plan);
                        std::mem::replace(&mut self.plan, plan)
                    } else {
                        plan
                    };
                    let _ = self.retired.push(Garbage::Plan(old));
                }
                Cmd::Scratch(scratch) => {
                    let old = std::mem::replace(&mut self.scratch, scratch);
                    let _ = self.retired.push(Garbage::Scratch(old));
                }
                Cmd::Pool(pool) => {
                    if let Some(old) = std::mem::replace(&mut self.pool, pool) {
                        let _ = self.retired.push(Garbage::Pool(old));
                    }
                }
                Cmd::Monitor(monitor) => {
                    if let Some(old) = std::mem::replace(&mut self.monitor, monitor) {
                        let _ = self.retired.push(Garbage::Monitor(old));
                    }
                }
                Cmd::Listen(listen) => self.listen = listen,
                Cmd::MidiIn(input) => {
                    if let Some(old) = self.midi.set_input(input) {
                        let _ = self.retired.push(Garbage::MidiIn(old));
                    }
                }
                Cmd::Try { track, bytes, frames } => self.midi.try_note(track, bytes, frames),
                Cmd::Trackpad(track) => self.midi.set_pad(track),
            }
        }
    }

    fn process_inner(&mut self, out: &mut [f32], channels: usize) {
        self.drain_commands();
        let stamp = self.stamp.take();
        // What the fx delay the mix by comes on top of the output's latency: a recording is
        // placed by when its player heard the song, so the transport is told as reaching
        // the device that much later, and a note as played that much earlier in the song.
        let late = self.late();
        let late_ns = (late * 1e9).round() as u64;
        if let Some((at_ns, latency_ns)) = stamp {
            let at_ns = at_ns + late_ns;
            let _ = self.syncs.push(Sync { at_ns, latency_ns, pos: self.standing(), playing: self.playing, looped: None });
        }
        self.midi.take_input(stamp, self.standing() - if self.playing { late } else { 0.0 }, self.playing);
        let total = out.len() / channels;
        let mut done = 0;
        let mut peak = [0.0f32; 2];
        while done < total {
            let mut n = (total - done).min(MAX_BLOCK);
            // End the block exactly on the loop end so the repeat is seamless.
            let mut wrap_to = None;
            // The same at the end of a stretch of the route: the next one's start, or the
            // end of it all.
            let mut turn = None;
            if let (true, Some((start, end))) = (self.playing, self.looping) {
                let left = end - self.pos();
                if left > 0.0 {
                    let frames = (frames_until(left, self.plan.rate) as usize).max(1);
                    if frames <= n {
                        n = frames;
                        wrap_to = Some(start);
                    }
                }
            } else if let Some(end) = self.leg_end() {
                let frames = (frames_until(end - self.pos(), self.plan.rate) as usize).max(1);
                if frames <= n {
                    n = frames;
                    let next = self.leg.map_or(0, |n| n + 1);
                    turn = Some((end, self.route.as_ref().and_then(|r| r.0.get(next)).map(|(start, _)| (next, *start))));
                }
            }
            // When the listener hears this block's first frame: the buffer's time, the
            // output's latency, the frames before it and what the fx delay the mix by.
            let rate = self.plan.rate;
            let ahead = |frames: usize| (frames as f64 * 1e9 / rate).round() as u64;
            self.midi.set_clock(stamp.map(|(at, latency)| (at, at + latency + ahead(done + self.plan.latency))));
            // The input is read whether or not a track hears it, so that it stays fresh.
            let live = match &mut self.monitor {
                Some(monitor) => {
                    monitor.read(n, self.plan.rate);
                    self.plan.monitoring
                }
                None => false,
            };
            // An instrument plays while the transport stands: what comes in when armed, and
            // what is clicked in its window.
            self.ringing = !(self.playing || live || self.plan.thru || self.plan.instruments);
            // A stop that fades out plays its items on for those frames.
            let reading = self.playing || self.stopping.is_some();
            let mixed = if !self.ringing || self.ring.is_some() {
                let mixed = self.mix(n, reading, live, self.edge(n as f64 / self.plan.rate));
                self.midi.live_given();
                mixed
            } else {
                self.l[..n].fill(0.0);
                self.r[..n].fill(0.0);
                for fx in self.plan.fx() {
                    // SAFETY: the processor's thread runs the plan, one cell at a time.
                    unsafe { fx.cell.get() }.idle();
                }
                // Nothing plays to the ports while the transport stands.
                self.midi.end_ports(true);
                false
            };
            if reading {
                self.frames += n as u64;
            }
            if let Some((left, at, from)) = self.stopping {
                self.stopping = Some((left.saturating_sub(n as u32), at, from));
                if left as usize <= n {
                    self.settle();
                }
            }
            // Past the fade in on every track, the latest read `late` behind the transport.
            self.rising = self.rising.filter(|from| self.pos() - self.late() < from + START_SECS);
            match turn {
                Some((_, Some((next, start)))) => {
                    // What the fx hold rings on over the jump; only what goes in jumps.
                    self.anchor = start;
                    self.frames = 0;
                    self.started = start;
                    self.leg = Some(next);
                    self.rising = Some(start);
                    self.jumped = true;
                    self.midi.jumped();
                    if let Some((at_ns, latency_ns)) = stamp {
                        let at_ns = at_ns + late_ns + ((done + n) as f64 * 1e9 / self.plan.rate) as u64;
                        let _ = self.syncs.push(Sync { at_ns, latency_ns, pos: start, playing: true, looped: None });
                    }
                }
                Some((end, None)) => self.arrive(end),
                None => {}
            }
            if let Some(start) = wrap_to {
                let passed =
                    (self.pos(), stamp.map_or(0, |(at_ns, _)| at_ns + ((done + n) as f64 * 1e9 / self.plan.rate) as u64));
                self.anchor = start;
                self.frames = 0;
                self.started = start;
                self.midi.looped(passed.0, passed.1);
                // The jump back is inside the buffer: capture places what was played by it.
                if let Some((at_ns, latency_ns)) = stamp {
                    let at_ns = at_ns + late_ns + ((done + n) as f64 * 1e9 / self.plan.rate) as u64;
                    let _ = self.syncs.push(Sync { at_ns, latency_ns, pos: start, playing: true, looped: Some(passed.0) });
                }
            }
            // The master's meter reads the mix before the monitor section, as a render has it.
            let mut here = [0.0f32; 2];
            for (l, r) in self.l[..n].iter().zip(&self.r[..n]) {
                here = [here[0].max(l.abs()), here[1].max(r.abs())];
            }
            peak = [peak[0].max(here[0]), peak[1].max(here[1])];
            let mut loudest = here[0].max(here[1]);
            self.listen_gain = listen(self.listen, self.listen_gain, &mut self.l[..n], &mut self.r[..n]);
            if mixed {
                let step = SLEW / self.plan.rate as f32;
                let dry = &mut Dry { l: &mut self.lane.tl, r: &mut self.lane.tr, step, ringing: self.ringing };
                run_chain(&self.plan.listen_fx, &mut self.l[..n], &mut self.r[..n], None, dry);
            }
            let block = &mut out[done * channels..(done + n) * channels];
            block.fill(0.0);
            put(block, channels, self.plan.master.out, &self.l[..n], &self.r[..n]);
            if mixed {
                // The tracks with outputs of their own, from their buses after the master's.
                let first = self.plan.tracks.len() + 1;
                for (k, to) in self.plan.hardware.iter().enumerate() {
                    let (l, r) = bus(&mut self.scratch.buses, first + k);
                    put(block, channels, *to, &l[..n], &r[..n]);
                    loudest = l[..n].iter().chain(&r[..n]).fold(loudest, |a, x| a.max(x.abs()));
                }
            }
            if !self.playing {
                self.rung(n, loudest);
            }
            done += n;
        }
        self.midi.set_clock(None);
        self.shared.pos.store(self.heard().to_bits(), Relaxed);
        self.shared.playing.store(self.playing, Relaxed);
        self.shared.leg.store(self.leg.map_or(0, |n| n as u64 + 1), Relaxed);
        for (slot, now) in self.shared.peak.iter().zip(peak) {
            let old = f32::from_bits(slot.load(Relaxed));
            slot.store(old.max(now).to_bits(), Relaxed);
        }
    }

    /// Mixes `n` frames from the current position into `l` and `r`: the items when
    /// `items`, and the monitored input when `live`. Each track sums what feeds it in its
    /// bus, is processed and writes what it gives each bus to a slot of its own, on the
    /// device's thread or, when the last block was worth it, on several (`run_track`);
    /// the master last. Whether the buses hold this block, the device outputs' among them.
    /// The items are read through `edge`, the fades of a start or a stop.
    fn mix(&mut self, n: usize, items: bool, live: bool, edge: Option<Edge>) -> bool {
        let t0 = self.pos();
        let playing = self.playing;
        let (tap, until) = (self.tap, self.items_until);
        let clock = Clock { anchor: self.anchor, frames: self.frames, rate: self.plan.rate };
        let looping = self.looping;
        let ringing = self.ringing;
        let Self {
            plan,
            l: out_l,
            r: out_r,
            lane,
            pool,
            work_ns,
            monitor,
            scratch,
            midi,
            master_gain,
            stems,
            stem_buf,
            shared,
            ..
        } = self;
        shared.mixed.fetch_add(n as u64, Relaxed);
        let step = SLEW / plan.rate as f32;
        let jumped = midi.begin_block();
        midi.end_ports(false);
        let transport = crate::midi::transport(&plan.tempo, t0, playing, looping);
        for fx in plan.fx() {
            // SAFETY: the processor's thread runs the plan, one cell at a time.
            unsafe { fx.cell.get() }.transport(&transport);
        }
        out_l[..n].fill(0.0);
        out_r[..n].fill(0.0);
        let count = plan.tracks.len();
        if !scratch.room().fits(plan.room()) {
            // A plan sent without room for it: silence rather than a fault.
            return false;
        }
        let input = monitor.as_deref().filter(|_| live);
        for chunk in stem_buf.as_chunks_mut::<MAX_BLOCK>().0 {
            chunk[..n].fill(0.0);
        }
        let Scratch { buses, slots, events, counts, pending, queue, .. } = &mut **scratch;
        // What each instrument and port gets is gathered first, in the tracks' order, so
        // that the tracks can then run on any thread.
        for (index, track) in plan.tracks.iter().enumerate() {
            if let Some((m, port)) = track.midi.as_ref().and_then(|m| Some((m, m.port?))) {
                midi.feed_port(m, port, t0, n, plan.rate, items && playing, jumped);
            }
            let Some(k) = plan.graph.midi[index] else { continue };
            counts[k] = EMPTY;
            let Some(m) = track.midi.as_ref() else { continue };
            let Some(key) = crate::midi::instrument_key(track, m) else { continue };
            let got = midi.feed(m, key, t0 - track.shift, n, plan.rate, items && playing, until, jumped);
            let got = &got[..got.len().min(MOST_EVENTS)];
            events[k * MOST_EVENTS..k * MOST_EVENTS + got.len()].copy_from_slice(got);
            counts[k] = got.len();
        }
        let mem = Mem {
            buses: buses.as_mut_ptr(),
            slots: slots.as_mut_ptr(),
            stems: stem_buf.as_mut_ptr(),
            events: events.as_ptr(),
            counts: counts.as_ptr(),
        };
        let block = Block { plan, n, t0, items, until, playing, input, edge, clock, step, ringing, tap, stems, mem };
        match pool.as_deref().filter(|w| count >= 2 && w.worth(*work_ns)) {
            Some(workers) => {
                let graph = &plan.graph;
                for (i, deps) in graph.deps.iter().enumerate() {
                    pending[i].store(*deps, Relaxed);
                    queue[i].store(EMPTY, Relaxed);
                }
                let tracks = Tracks {
                    block,
                    pending: &pending[..count],
                    queue: &queue[..count],
                    head: AtomicUsize::new(0),
                    tail: AtomicUsize::new(0),
                    done: AtomicUsize::new(0),
                    failed: AtomicBool::new(false),
                    work: AtomicU64::new(0),
                };
                for (i, deps) in graph.deps.iter().enumerate() {
                    if *deps == 0 {
                        tracks.ready(i);
                    }
                }
                workers.run(&tracks, lane, || tracks.done.load(Acquire) == count);
                *work_ns = tracks.work.load(Relaxed);
                if tracks.failed.load(Relaxed) {
                    panic!("a track's fx panicked on an audio thread");
                }
            }
            None => {
                let mut work = 0;
                for index in 0..count {
                    // SAFETY: one thread, the tracks in their order: every track after
                    // those that feed it.
                    work += unsafe { run_track(index, &block, lane) };
                }
                *work_ns = work;
            }
        }
        let Lane { tl, tr, ramps, .. } = lane;
        // The device outputs of the tracks with outputs of their own, and the master.
        for k in 0..plan.hardware.len() {
            let (l, r) = bus(buses, count + 1 + k);
            let (l, r) = (&mut l[..n], &mut r[..n]);
            l.fill(0.0);
            r.fill(0.0);
            // SAFETY: every track is done.
            unsafe { mem.pull(&plan.graph.inputs[count + 1 + k], tap.track, l, r) };
        }
        let (l, r) = bus(buses, count);
        let (l, r) = (&mut l[..n], &mut r[..n]);
        l.fill(0.0);
        r.fill(0.0);
        // SAFETY: as above.
        unsafe { mem.pull_master(plan, tap.track, l, r) };
        if !tap.master {
            out_l[..n].copy_from_slice(l);
            out_r[..n].copy_from_slice(r);
            return true;
        }
        let started = Instant::now();
        run_chain_at(&plan.master.fx, l, r, clock, None, &mut Dry { l: tl, r: tr, step, ringing });
        shared.master_busy.fetch_add(started.elapsed().as_nanos() as u64, Relaxed);
        let gain = plan.master.gain;
        match &plan.master.auto {
            None if *master_gain == gain || master_gain.is_nan() => {
                for i in 0..n {
                    out_l[i] = gain * l[i];
                    out_r[i] = gain * r[i];
                }
                *master_gain = gain;
            }
            auto => {
                match auto {
                    Some(curve) => clock.ramp(&mut ramps.send, n, |t| [level(curve, t, gain)]),
                    // Changed by hand since the last block: it glides there.
                    None => _ = glide(&mut ramps.send[0][..n], *master_gain, gain, step),
                }
                for i in 0..n {
                    let g = ramps.send[0][i];
                    out_l[i] = g * l[i];
                    out_r[i] = g * r[i];
                }
                if n > 0 {
                    *master_gain = ramps.send[0][n - 1];
                }
            }
        }
        true
    }
}

/// The buffers the tracks of a block write: each track only its own bus, its own slots and
/// its own stem, and reads the slots of those that feed it once they are done. Pointers, so
/// that several threads can hold them; `run_track` cuts out the parts of one track.
#[derive(Clone, Copy)]
struct Mem {
    buses: *mut f32,
    slots: *mut f32,
    stems: *mut f32,
    events: *const MidiEvent,
    counts: *const usize,
}

impl Mem {
    /// The first `n` frames of buffer `index` of the run at `base`.
    ///
    /// # Safety
    /// The buffer is in the run, and nothing else holds it.
    unsafe fn pair<'a>(base: *mut f32, index: usize, n: usize) -> (&'a mut [f32], &'a mut [f32]) {
        // SAFETY: as the caller says.
        unsafe {
            let at = base.add(index * 2 * MAX_BLOCK);
            (std::slice::from_raw_parts_mut(at, n), std::slice::from_raw_parts_mut(at.add(MAX_BLOCK), n))
        }
    }

    /// Adds into `l` and `r` what comes in through `inputs`, in their order, but for the way
    /// out of the tapped track, which a render sends to the master instead.
    ///
    /// # Safety
    /// Every track `inputs` come from is done.
    unsafe fn pull(&self, inputs: &[Input], tap: Option<usize>, l: &mut [f32], r: &mut [f32]) {
        for input in inputs.iter().filter(|i| !(i.out && Some(i.from) == tap)) {
            // SAFETY: done, so nobody writes the slot.
            let (from_l, from_r) = unsafe { Self::pair(self.slots, input.slot, l.len()) };
            add(l, from_l, 1.0);
            add(r, from_r, 1.0);
        }
    }

    /// As `pull`, for the master: with a tapped track only its way out reaches the master,
    /// in its place among the tracks, and the sends to the master as ever.
    ///
    /// # Safety
    /// Every track is done.
    unsafe fn pull_master(&self, plan: &Plan, tap: Option<usize>, l: &mut [f32], r: &mut [f32]) {
        let count = plan.tracks.len();
        let inputs = &plan.graph.inputs[count];
        let Some(t) = tap else {
            // SAFETY: as the caller says.
            return unsafe { self.pull(inputs, None, l, r) };
        };
        let out = Input { from: t, slot: plan.graph.base[t] + plan.tracks[t].sends.len(), out: true };
        let mut placed = false;
        let mut take = |input: &Input| {
            // SAFETY: as the caller says.
            let (from_l, from_r) = unsafe { Self::pair(self.slots, input.slot, l.len()) };
            add(l, from_l, 1.0);
            add(r, from_r, 1.0);
        };
        for input in inputs {
            if !placed && input.from > t {
                take(&out);
                placed = true;
            }
            if input.out {
                if input.from == t {
                    take(input);
                    placed = true;
                }
                continue;
            }
            take(input);
        }
        if !placed {
            take(&out);
        }
    }
}

/// What every track's part of a block needs that is the same for all of them.
struct Block<'a> {
    plan: &'a Plan,
    n: usize,
    t0: f64,
    items: bool,
    until: f64,
    playing: bool,
    input: Option<&'a MonitorIn>,
    edge: Option<Edge>,
    clock: Clock,
    step: f32,
    ringing: bool,
    tap: Tap,
    stems: &'a [usize],
    mem: Mem,
}

/// A block's tracks handed out to threads: a track is put on the ready list once every track
/// that feeds it is done, and each thread takes the next place on it until all are taken.
struct Tracks<'a> {
    block: Block<'a>,
    /// For each track, how many of those that feed it are still to be done.
    pending: &'a [AtomicU32],
    queue: &'a [AtomicUsize],
    /// The next place to take, and the next to fill.
    head: AtomicUsize,
    tail: AtomicUsize,
    done: AtomicUsize,
    /// An fx panicked: the block is silenced once all of it is done (`Processor::guarded`).
    failed: AtomicBool,
    work: AtomicU64,
}

// SAFETY: each track is run by one thread, after those that feed it (`Tracks::run`), and
// touches only what is its own (`run_track`); the plan's cells are the track's.
unsafe impl std::marker::Sync for Tracks<'_> {}

impl Tracks<'_> {
    fn ready(&self, track: usize) {
        let at = self.tail.fetch_add(1, Relaxed);
        self.queue[at].store(track, Release);
    }
}

impl Task for Tracks<'_> {
    fn run(&self, lane: &mut Lane) -> usize {
        let count = self.queue.len();
        let mut did = 0;
        loop {
            let at = self.head.fetch_add(1, Relaxed);
            if at >= count {
                return did;
            }
            did += 1;
            // Every place is filled in the end: the tracks before it are being run.
            let track = loop {
                let track = self.queue[at].load(Acquire);
                if track != EMPTY {
                    break track;
                }
                std::hint::spin_loop();
            };
            // SAFETY: taken by this thread alone, once all that feed it are done. A panic is
            // caught so that the tracks it feeds are still handed out and the block ends.
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { run_track(track, &self.block, lane) }));
            match ran {
                Ok(ns) => _ = self.work.fetch_add(ns, Relaxed),
                Err(_) => self.failed.store(true, Relaxed),
            }
            for &to in &self.block.plan.graph.feeds[track] {
                if self.pending[to].fetch_sub(1, std::sync::atomic::Ordering::AcqRel) == 1 {
                    self.ready(to);
                }
            }
            self.done.fetch_add(1, Release);
        }
    }
}

/// One track's part of a block: what feeds it summed into its bus, its own items and input,
/// its instrument's notes, polarity and chain, its sends and fader, its meter, and what it
/// gives each bus written to its slots. The nanoseconds it took.
///
/// # Safety
/// Only one thread runs a track in a block, and only once every track that feeds it is done.
unsafe fn run_track(index: usize, b: &Block, lane: &mut Lane) -> u64 {
    let Block { plan, n, t0, clock, step, ringing, .. } = *b;
    let track = &plan.tracks[index];
    let graph = &plan.graph;
    // What the track costs, for the window: two reads of the clock a track a block.
    let started = Instant::now();
    let count = plan.tracks.len();
    let kept = b.stems.iter().position(|s| *s == index);
    // SAFETY: the track's own bus, stem and slots, as the caller says.
    let (l, r) = unsafe { Mem::pair(b.mem.buses, index, n) };
    let stem = || kept.map(|k| unsafe { Mem::pair(b.mem.stems, k, n) }).map(|(l, r)| (l, r, count));
    l.fill(0.0);
    r.fill(0.0);
    // SAFETY: those that feed it are done.
    unsafe { b.mem.pull(&graph.inputs[index], b.tap.track, l, r) };
    let Lane { g, tl, tr, ramps } = lane;
    // A track silenced by hand since it last played (a mute, another's solo) plays on until
    // its gain has glided down.
    let fading = || {
        let reached = track.meter.gain.get();
        track.auto.is_none() && track.gain == [0.0; 2] && !reached[0].is_nan() && reached != [0.0; 2]
    };
    let own_items = b.items && (track.own || fading());
    own(track, l, r, g, plan.rate, t0, n, own_items, b.until, b.playing, b.input, b.edge);
    let notes = graph.midi[index].and_then(|k| {
        // SAFETY: gathered before the tracks ran, and only read since.
        let got = unsafe { *b.mem.counts.add(k) };
        let events = (got != EMPTY).then(|| unsafe { std::slice::from_raw_parts(b.mem.events.add(k * MOST_EVENTS), got) })?;
        Some((track.midi.as_ref()?.instrument?, events))
    });
    if track.mono {
        // One channel through the fx, `r` their spare, then on both sides for the pan.
        for (a, b) in l.iter_mut().zip(r.iter()) {
            *a = 0.5 * (*a + *b);
        }
        if track.phase {
            l.iter_mut().for_each(|x| *x = -*x);
        }
        run_chain_mono_at(&track.fx, l, r, clock, notes, &mut Dry { l: tl, r: tr, step, ringing });
        r.copy_from_slice(l);
    } else {
        if track.phase {
            l.iter_mut().chain(r.iter_mut()).for_each(|x| *x = -*x);
        }
        run_chain_at(&track.fx, l, r, clock, notes, &mut Dry { l: tl, r: tr, step, ringing });
    }
    if own_items && !track.post.is_empty() {
        // Rendered through the fx already (D-12): after them, still one channel on a mono
        // track (`l` and `r` are alike here, so their mean is that channel).
        play(&track.post, track.post_shift, l, r, g, plan.rate, t0, n, b.until, b.edge);
        if track.mono {
            for (a, b) in l.iter_mut().zip(r.iter_mut()) {
                *a = 0.5 * (*a + *b);
                *b = *a;
            }
        }
    }
    let slots = (b.mem.slots, graph.base[index]);
    match &track.auto {
        None => {
            send(track, true, l, r, tl, tr, slots, (clock, &mut ramps.send, None), stem());
            let [gain_l, gain_r] = track.gain;
            let from = track.meter.gain.get();
            if from == track.gain || from[0].is_nan() {
                if track.gain != [1.0, 1.0] {
                    l.iter_mut().for_each(|x| *x *= gain_l);
                    r.iter_mut().for_each(|x| *x *= gain_r);
                }
                if from[0].is_nan() {
                    track.meter.gain.set(track.gain);
                }
            } else {
                // Changed by hand since the last block: it glides there.
                let [gl, gr] = &mut ramps.gain;
                let end = [glide(&mut gl[..n], from[0], gain_l, step), glide(&mut gr[..n], from[1], gain_r, step)];
                l.iter_mut().zip(&gl[..n]).for_each(|(x, g)| *x *= g);
                r.iter_mut().zip(&gr[..n]).for_each(|(x, g)| *x *= g);
                track.meter.gain.set(end);
            }
        }
        Some(auto) => {
            // A mute lane silences the sends before the fader too.
            let gate = match auto.mute.is_some() {
                true => {
                    clock.ramp(&mut ramps.mute, n, |t| [auto.unmuted(t)]);
                    Some(&ramps.mute[0][..n])
                }
                false => None,
            };
            send(track, true, l, r, tl, tr, slots, (clock, &mut ramps.send, gate), stem());
            clock.ramp(&mut ramps.gain, n, |t| auto.gains(t));
            let [gl, gr] = &ramps.gain;
            l.iter_mut().zip(&gl[..n]).for_each(|(x, g)| *x *= g);
            r.iter_mut().zip(&gr[..n]).for_each(|(x, g)| *x *= g);
            if n > 0 {
                track.meter.gain.set([gl[n - 1], gr[n - 1]]);
            }
        }
    }
    send(track, false, l, r, tl, tr, slots, (clock, &mut ramps.send, None), stem());
    let peak = l.iter().zip(r.iter()).fold([0.0f32; 2], |[a, b], (x, y)| [a.max(x.abs()), b.max(y.abs())]);
    track.meter.raise(peak);
    if let Some((delay, frames)) = &track.out_delay {
        // SAFETY: the track's own delay line, run by this thread alone.
        unsafe { delay.get() }.run(l, r, *frames);
    }
    if let Some((stem_l, stem_r, _)) = stem() {
        add(stem_l, l, 1.0);
        add(stem_r, r, 1.0);
    }
    // Its way out, for the bus it goes to (or the master, in a render of it alone).
    // SAFETY: the track's own slot.
    let (out_l, out_r) = unsafe { Mem::pair(b.mem.slots, graph.base[index] + track.sends.len(), n) };
    out_l.copy_from_slice(l);
    out_r.copy_from_slice(r);
    let spent = started.elapsed().as_nanos() as u64;
    track.meter.spend(spent);
    spent
}

/// Runs the monitor section over the master's `l` and `r`, its gain gliding from `from`
/// to the gain asked for across the block. Returns where the gain ended.
fn listen(listen: Listen, from: f32, l: &mut [f32], r: &mut [f32]) -> f32 {
    if listen.mono {
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            let m = 0.5 * (*a + *b);
            (*a, *b) = (m, m);
        }
    }
    if listen.swap {
        l.swap_with_slice(r);
    }
    let to = listen.gain;
    if from == to {
        if to != 1.0 {
            l.iter_mut().chain(r.iter_mut()).for_each(|x| *x *= to);
        }
        return to;
    }
    let step = (to - from) / l.len().max(1) as f32;
    for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
        let g = from + step * (i + 1) as f32;
        *a *= g;
        *b *= g;
    }
    to
}

/// Adds `l` and `r` to the device channels `to` of an interleaved block of `channels`: as
/// they are to a pair, halved and summed to one channel. Channels the device does not
/// have are left out.
fn put(block: &mut [f32], channels: usize, to: PlanOut, l: &[f32], r: &[f32]) {
    let (a, b) = (to.first, to.first + 1);
    let pair = to.count >= 2 && b < channels;
    for (i, frame) in block.chunks_exact_mut(channels).enumerate() {
        let (x, y) = (l[i], r[i]);
        if pair {
            frame[a] += x;
            frame[b] += y;
        } else if a < channels {
            frame[a] += 0.5 * (x + y);
        }
    }
}

/// Adds `gain` times `from` to `to`.
fn add(to: &mut [f32], from: &[f32], gain: f32) {
    for (to, from) in to.iter_mut().zip(from) {
        *to += gain * from;
    }
}

/// A level from a lane in dB at `t`, or `otherwise` as a factor.
fn level(curve: &Curve, t: f64, otherwise: f32) -> f32 {
    curve.at(t).map_or(otherwise, moody_dsp::db_to_gain)
}

/// Runs a chain whose fx may have automated parameters: a stretch between grid nodes at a
/// time, each fx given its values for the stretch before it runs it.
/// The instrument of a chain (its place) and its MIDI for the block, frames from its start.
type Notes<'a> = Option<(usize, &'a [MidiEvent])>;

fn run_chain_at(chain: &[PlanFx], l: &mut [f32], r: &mut [f32], clock: Clock, notes: Notes, dry: &mut Dry) {
    if chain.iter().all(|fx| fx.autos.is_empty()) {
        return run_chain(chain, l, r, notes.map(|(i, e)| (i, e, 0)), dry);
    }
    for (a, b) in crate::auto::cuts(l.len(), clock.frames) {
        set_autos(chain, clock.at(a));
        run_chain(chain, &mut l[a..b], &mut r[a..b], notes.map(|(i, e)| (i, e, a as u32)), dry);
    }
}

fn run_chain_mono_at(chain: &[PlanFx], x: &mut [f32], spare: &mut [f32], clock: Clock, notes: Notes, dry: &mut Dry) {
    if chain.iter().all(|fx| fx.autos.is_empty()) {
        return run_chain_mono(chain, x, spare, notes.map(|(i, e)| (i, e, 0)), dry);
    }
    for (a, b) in crate::auto::cuts(x.len(), clock.frames) {
        set_autos(chain, clock.at(a));
        run_chain_mono(chain, &mut x[a..b], &mut spare[a..b], notes.map(|(i, e)| (i, e, a as u32)), dry);
    }
}

/// Gives the instrument its MIDI before it runs: the events of the stretch from `from`.
fn give_notes(fx: &mut dyn moody_dsp::fx::Fx, place: usize, notes: Option<(usize, &[MidiEvent], u32)>) {
    if let Some((instrument, events, from)) = notes
        && instrument == place
    {
        fx.notes(events, from);
    }
}

/// Gives each fx of `chain` the values of its automated parameters at `t` that moved.
fn set_autos(chain: &[PlanFx], t: f64) {
    for fx in chain.iter().filter(|fx| !fx.autos.is_empty()) {
        // SAFETY: the processor's thread runs the plan, one cell at a time.
        let instance = unsafe { fx.cell.get() };
        for auto in &fx.autos {
            if let Some(v) = auto.due(t) {
                instance.set_param(auto.id, v);
            }
        }
    }
}

/// How much of `fx` is heard as the block begins and where that is going: 1 for one that
/// runs, 0 for one bypassed. One whose bypass was switched since its last block is on its
/// way from one to the other.
fn switching(fx: &PlanFx) -> (f32, f32) {
    let to = if fx.bypass { 0.0 } else { 1.0 };
    let [wet] = fx.wet.get();
    if wet.is_nan() {
        fx.wet.set([to]);
        return (to, to);
    }
    (wet, to)
}

/// Crossfades `x`, which an fx has run over, with `dry`, what went into it: frame by frame
/// from `wet` of the fx toward `to`. Returns where it got to.
fn crossfade(x: &mut [f32], dry: &[f32], wet: f32, to: f32, step: f32) -> f32 {
    let mut m = wet;
    for (x, dry) in x.iter_mut().zip(dry) {
        m = toward(m, to, step);
        *x = dry + m * (*x - dry);
    }
    m
}

/// Ends a block in which `fx` was switched in or out at `wet`. One that is out now starts
/// afresh when it comes back: what it rang with then is long past.
fn switched(fx: &PlanFx, instance: &mut dyn moody_dsp::fx::Fx, wet: f32) {
    fx.wet.set([wet]);
    if wet == 0.0 {
        instance.reset();
    }
}

fn run_chain(chain: &[PlanFx], l: &mut [f32], r: &mut [f32], notes: Option<(usize, &[MidiEvent], u32)>, dry: &mut Dry) {
    let n = l.len();
    for (place, fx) in chain.iter().enumerate() {
        let (wet, to) = switching(fx);
        if wet == to && fx.bypass {
            continue;
        }
        // SAFETY: the processor's thread runs the plan, one cell at a time.
        let instance = unsafe { fx.cell.get() };
        if fx.meter && dry.ringing {
            instance.idle();
            continue;
        }
        give_notes(instance.as_mut(), place, notes);
        if wet == to {
            instance.process(l, r);
            continue;
        }
        dry.l[..n].copy_from_slice(l);
        dry.r[..n].copy_from_slice(r);
        instance.process(l, r);
        crossfade(l, &dry.l[..n], wet, to, dry.step);
        let wet = crossfade(r, &dry.r[..n], wet, to, dry.step);
        switched(fx, instance.as_mut(), wet);
    }
}

fn run_chain_mono(chain: &[PlanFx], x: &mut [f32], spare: &mut [f32], notes: Option<(usize, &[MidiEvent], u32)>, dry: &mut Dry) {
    let n = x.len();
    for (place, fx) in chain.iter().enumerate() {
        let (wet, to) = switching(fx);
        if wet == to && fx.bypass {
            continue;
        }
        // SAFETY: the processor's thread runs the plan, one cell at a time.
        let instance = unsafe { fx.cell.get() };
        if fx.meter && dry.ringing {
            instance.idle();
            continue;
        }
        give_notes(instance.as_mut(), place, notes);
        if wet == to {
            instance.process_mono(x, spare);
            continue;
        }
        dry.l[..n].copy_from_slice(x);
        instance.process_mono(x, spare);
        let wet = crossfade(x, &dry.l[..n], wet, to, dry.step);
        switched(fx, instance.as_mut(), wet);
    }
}

/// Writes what the track sends before the fader (`pre`) or after it, through their delay
/// lines, to the sends' slots (`slots`: where they are and the track's first), which the
/// buses they go to sum. A send with a lane, or under a mute lane (`gate`, frame by frame),
/// is ramped frame by frame in `ramp`.
#[allow(clippy::too_many_arguments)]
fn send(
    track: &PlanTrack,
    pre: bool,
    l: &[f32],
    r: &[f32],
    tl: &mut [f32],
    tr: &mut [f32],
    (slots, first): (*mut f32, usize),
    (clock, ramp, gate): (Clock, &mut [[f32; MAX_BLOCK]; 1], Option<&[f32]>),
    mut stem: Option<(&mut [f32], &mut [f32], usize)>,
) {
    let n = l.len();
    for (k, send) in track.sends.iter().enumerate().filter(|(_, s)| s.pre == pre) {
        // SAFETY: the send's slot is the track's own, and the track is run by one thread.
        let (to_l, to_r) = unsafe { Mem::pair(slots, first + k, n) };
        let ramped = match (&send.auto, gate) {
            (None, None) => None,
            (Some(curve), _) => {
                clock.ramp(ramp, n, |t| [level(curve, t, send.gain)]);
                Some(&mut ramp[0][..n])
            }
            (None, Some(_)) => {
                ramp[0][..n].fill(send.gain);
                Some(&mut ramp[0][..n])
            }
        };
        let gains = ramped.map(|gains| {
            if let Some(gate) = gate {
                gains.iter_mut().zip(gate).for_each(|(g, m)| *g *= m);
            }
            &*gains
        });
        let (from_l, from_r) = match &send.delay {
            Some((delay, frames)) => {
                let (tl, tr) = (&mut tl[..n], &mut tr[..n]);
                tl.copy_from_slice(l);
                tr.copy_from_slice(r);
                // SAFETY: the processor's thread runs the plan, one cell at a time.
                unsafe { delay.get() }.run(tl, tr, *frames);
                (&*tl, &*tr)
            }
            None => (l, r),
        };
        // A stem kept holds what goes straight to the master, added as the master's bus has it.
        let stem = stem.as_mut().filter(|(.., master)| send.to == *master);
        match gains {
            Some(gains) => {
                set_ramped(to_l, from_l, gains);
                set_ramped(to_r, from_r, gains);
                if let Some((stem_l, stem_r, _)) = stem {
                    add_ramped(stem_l, from_l, gains);
                    add_ramped(stem_r, from_r, gains);
                }
            }
            None => {
                set(to_l, from_l, send.gain);
                set(to_r, from_r, send.gain);
                if let Some((stem_l, stem_r, _)) = stem {
                    add(stem_l, from_l, send.gain);
                    add(stem_r, from_r, send.gain);
                }
            }
        }
    }
}

/// `from` times `gain` into `to`: what `add` would have added to a bus, kept apart until
/// the bus sums it.
fn set(to: &mut [f32], from: &[f32], gain: f32) {
    for (to, from) in to.iter_mut().zip(from) {
        *to = gain * from;
    }
}

/// As `set`, each frame times its gain.
fn set_ramped(to: &mut [f32], from: &[f32], gains: &[f32]) {
    for ((to, from), g) in to.iter_mut().zip(from).zip(gains) {
        *to = g * from;
    }
}

/// Adds `from` to `to`, each frame times its gain.
fn add_ramped(to: &mut [f32], from: &[f32], gains: &[f32]) {
    for ((to, from), g) in to.iter_mut().zip(from).zip(gains) {
        *to += g * from;
    }
}

/// Gives each fx of `new` the parameters that differ from what it had in `old`, or all of
/// them when it was not in `old`. On the audio thread, as the plan is swapped in.
fn tune(old: &Plan, new: &Plan) {
    for fx in new.fx() {
        let before = old.fx().find(|o| Arc::ptr_eq(&o.cell, &fx.cell));
        // SAFETY: the processor's thread runs the plans, one cell at a time.
        let instance = unsafe { fx.cell.get() };
        for &(id, value) in &fx.params {
            let had = before.and_then(|b| b.params.iter().find(|(i, _)| *i == id)).map(|(_, v)| *v);
            if had != Some(value) {
                instance.set_param(id, value);
            }
        }
    }
}

/// Adds what `track` plays itself into `l` and `r`: its items, read `track.shift` late,
/// when `items`, and its monitored input when there is `input`.
#[allow(clippy::too_many_arguments)]
fn own(
    track: &PlanTrack,
    l: &mut [f32],
    r: &mut [f32],
    g: &mut [f32],
    rate: f64,
    now: f64,
    n: usize,
    items: bool,
    until: f64,
    playing: bool,
    input: Option<&MonitorIn>,
    edge: Option<Edge>,
) {
    if let (Some(m), Some(input)) = (track.monitor, input) {
        let t0 = now;
        // The frames of this block in which the track hears its input.
        let (a, b) = match m.when {
            Hear::Always => (0, n),
            Hear::Stopped if !playing => (0, n),
            Hear::Between { from, until } if playing => (
                (frames_until(from - t0, rate) as usize).min(n),
                until.map_or(n, |u| (frames_until(u - t0, rate) as usize).min(n)),
            ),
            _ => (0, 0),
        };
        let ch = input.channels();
        let b = b.min(input.frames);
        if m.first + if m.stereo { 1 } else { 0 } < ch {
            for i in a..b {
                let x = input.buf[i * ch + m.first];
                let y = if m.stereo { input.buf[i * ch + m.first + 1] } else { x };
                l[i] += x;
                r[i] += y;
            }
        }
    }
    if items {
        play(&track.items, track.shift, l, r, g, rate, now, n, until, edge);
    }
}

/// Adds `items`, read `shift` late, into `l` and `r`; `g` is room for their gains. A
/// render's range ends at `until`: items are cut there, but frozen and rendered audio
/// that has begun plays on with the fx tails in it. They are read through `edge` while
/// the transport fades a start or a stop.
#[allow(clippy::too_many_arguments)]
fn play(
    items: &[PlanItem],
    shift: f64,
    l: &mut [f32],
    r: &mut [f32],
    g: &mut [f32],
    rate: f64,
    now: f64,
    n: usize,
    until: f64,
    edge: Option<Edge>,
) {
    let t0 = now - shift;
    let t1 = t0 + n as f64 / rate;
    for item in items {
        let end = if item.frozen && item.start < until { item.end } else { item.end.min(until) };
        if end <= t0 || item.start >= t1 || item.start >= end {
            continue;
        }
        // Frames of this block that fall inside the item.
        let a = (frames_until(item.start - t0, rate) as usize).min(n);
        let b = (frames_until(end - t0, rate) as usize).min(n);
        let (fade_in, fade_out) = (item.fade_in, item.fade_out);
        let (in_end, out_start) = (item.start + fade_in.len, item.end - fade_out.len);
        if (fade_in.len > 0.0 && t0 < in_end) || (fade_out.len > 0.0 && t1 > out_start) {
            for (i, gain) in g.iter_mut().enumerate().take(b).skip(a) {
                let t = t0 + i as f64 / rate;
                *gain = item.gain;
                if fade_in.len > 0.0 && t < in_end {
                    *gain *= curve(&fade_in, (t - item.start) / fade_in.len);
                }
                if fade_out.len > 0.0 && t > out_start {
                    *gain *= curve(&fade_out, (item.end - t) / fade_out.len);
                }
            }
        } else {
            g[a..b].fill(item.gain);
        }
        if let Some(line) = &item.gain_line {
            for (i, gain) in g.iter_mut().enumerate().take(b).skip(a) {
                *gain *= line.gain_at(t0 + i as f64 / rate);
            }
        }
        // A click track's item is cut into by nearly every start: its clicks are what begin.
        let click_track = matches!(item.content, PlanContent::Click { .. });
        if let Some(edge) = edge {
            let rise = edge.cuts(item.start).filter(|_| !click_track);
            for (i, gain) in g.iter_mut().enumerate().take(b).skip(a) {
                let at = t0 + i as f64 / rate;
                *gain *= edge.fall(at) * rise.map_or(1.0, |from| edge.rise(from, at));
            }
        }
        let (audio, kernel, offset, reversed, warp, speed, tune) = match &item.content {
            PlanContent::Audio { audio, kernel, offset, reversed, warp, speed, tune } => {
                (audio, kernel, *offset, *reversed, warp, speed, tune)
            }
            PlanContent::Click { clicks, sound } => {
                // The first click still sounding at the block's start.
                let tail = sound.secs();
                let first = clicks.partition_point(|c| c.secs + tail <= t0);
                for click in clicks[first..].iter().take_while(|c| c.secs < t1) {
                    let samples = if click.accent { &sound.accent } else { &sound.plain };
                    let rise = edge.and_then(|e| e.cuts(click.secs));
                    // Sample of the click at block frame 0, counted from the
                    // transport so that block sizes do not move it.
                    let base = ((t0 - click.secs) * rate).round() as isize;
                    for i in a..b {
                        let p = base + i as isize;
                        if p >= 0 && (p as usize) < samples.len() {
                            let rise = rise.map_or(1.0, |from| edge.map_or(1.0, |e| e.rise(from, t0 + i as f64 / rate)));
                            let x = rise * g[i] * click.level * samples[p as usize];
                            l[i] += x;
                            r[i] += x;
                        }
                    }
                }
                continue;
            }
        };
        let src_rate = audio.rate as f64;
        // Source position (in source samples) of block frame 0. This is the only
        // place seconds become samples. Reversed, the item's last frame reads where the
        // stretch starts and each frame before it a frame's step on: the forward reading,
        // backwards (at one rate, the stretch's last sample first).
        let (base, dir) = match reversed {
            false => ((t0 - item.start + offset) * src_rate, 1.0),
            true => ((offset + item.end - t0) * src_rate - src_rate / rate, -1.0),
        };
        let Some(left) = audio.channels.first() else { continue };
        let right = audio.channels.get(1);
        if let Some(tune) = tune {
            let read =
                Read { kernel: kernel.as_deref(), left, right: right.map(Vec::as_slice), base, step: dir * src_rate / rate };
            play_tuned(tune, warp.as_ref(), speed.as_ref(), &read, src_rate, (a, b), g, l, r);
            continue;
        }
        if let Some(warp) = warp {
            play_warped(
                warp,
                kernel.as_deref(),
                left,
                right.map(Vec::as_slice),
                base,
                dir * src_rate / rate,
                src_rate,
                (a, b),
                g,
                l,
                r,
            );
            continue;
        }
        if let Some(speed) = speed {
            // Varispeed: every frame reads the source where the map puts it, so the pitch
            // goes with the speed.
            let (step, mut hint) = (dir * src_rate / rate, 0);
            for i in a..b {
                let (s, kernel) = speed.at((base + i as f64 * step) / src_rate, &mut hint);
                let p = s * src_rate;
                let x = kernel.sample(left, p);
                let y = right.map_or(x, |right| kernel.sample(right, p));
                l[i] += g[i] * x;
                r[i] += g[i] * y;
            }
            continue;
        }
        match kernel {
            Some(kernel) => {
                let step = dir * src_rate / rate;
                for i in a..b {
                    let p = base + i as f64 * step;
                    let x = kernel.sample(left, p);
                    let y = right.map_or(x, |right| kernel.sample(right, p));
                    l[i] += g[i] * x;
                    r[i] += g[i] * y;
                }
            }
            None => {
                let (first, dir) = (base.round() as isize, dir as isize);
                for i in a..b {
                    let p = first + dir * i as isize;
                    if p >= 0 && (p as usize) < left.len() {
                        let x = left[p as usize];
                        let y = right.map_or(x, |right| right[p as usize]);
                        l[i] += g[i] * x;
                        r[i] += g[i] * y;
                    }
                }
            }
        }
    }
}

/// Adds a warped item's frames `a..b` into `l` and `r` (D-10): frame `i` is what its grains
/// hear at `(base + i * step) / src_rate` of its unwarped frame, each grain read at its own
/// pitch from `left` and `right`, through the resampler when there is a `kernel`. Where two
/// grains read alike (unity) the sum is the source itself, to the bit.
#[allow(clippy::too_many_arguments)]
fn play_warped(
    warp: &crate::warp::PlanWarp,
    kernel: Option<&moody_dsp::resample::Kernel>,
    left: &[f32],
    right: Option<&[f32]>,
    base: f64,
    step: f64,
    src_rate: f64,
    (a, b): (usize, usize),
    g: &[f32],
    l: &mut [f32],
    r: &mut [f32],
) {
    let mut hint = 0;
    let direct = |data: &[f32], p: f64| {
        let p = p as isize;
        if p >= 0 && (p as usize) < data.len() { data[p as usize] } else { 0.0 }
    };
    for i in a..b {
        let p = base + i as f64 * step;
        let Some(read) = warp.grains.at(warp.x(p, src_rate), &mut hint) else { continue };
        let (x, y) = match kernel {
            Some(k) => {
                let (qa, qb) = (warp.frame(p, read.a, src_rate), warp.frame(p, read.b, src_rate));
                let mix = |data: &[f32]| {
                    let first = k.sample(data, qa);
                    if read.weight == 0.0 { first } else { first + read.weight * (k.sample(data, qb) - first) }
                };
                let x = mix(left);
                (x, right.map_or(x, mix))
            }
            None => {
                let p = p.round();
                let mix = |data: &[f32]| {
                    let first = direct(data, p + read.a);
                    if read.weight == 0.0 { first } else { first + read.weight * (direct(data, p + read.b) - first) }
                };
                let x = mix(left);
                (x, right.map_or(x, mix))
            }
        };
        l[i] += g[i] * x;
        r[i] += g[i] * y;
    }
}

/// How an audio item reads its source in a block: through the resampler when there is a
/// `kernel`, from `base` (source frames, at block frame 0) by `step` a frame.
struct Read<'a> {
    kernel: Option<&'a moody_dsp::resample::Kernel>,
    left: &'a [f32],
    right: Option<&'a [f32]>,
    base: f64,
    step: f64,
}

/// Adds a tuned item's frames `a..b` into `l` and `r` (16a): as the item is played
/// otherwise (through its warp's grains, at its varispeed, or straight), each frame of the
/// source it reads read from the shifted sound instead. Where the shift is 0 that is the
/// source's own sample, so the frames are those an untuned item gives, to the bit: the
/// positions are worked out here as they are there.
#[allow(clippy::too_many_arguments)]
fn play_tuned(
    tune: &crate::tune::Tune,
    warp: Option<&crate::warp::PlanWarp>,
    speed: Option<&crate::plan::PlanSpeed>,
    read: &Read,
    src_rate: f64,
    (a, b): (usize, usize),
    g: &[f32],
    l: &mut [f32],
    r: &mut [f32],
) {
    let Read { kernel, left, right, base, step } = *read;
    let (mut hint, mut first, mut second) = (0, 0, 0);
    let first_frame = base.round() as isize;
    for i in a..b {
        let p = base + i as f64 * step;
        let (x, y) = if let Some(warp) = warp {
            let Some(at) = warp.grains.at(warp.x(p, src_rate), &mut hint) else { continue };
            let p = if kernel.is_some() { p } else { p.round() };
            let (qa, qb) = (warp.frame(p, at.a, src_rate), warp.frame(p, at.b, src_rate));
            let ta = tune.grains.taps(qa, &mut first);
            let tb = (at.weight != 0.0).then(|| tune.grains.taps(qb, &mut second));
            let mix = |data: &[f32]| {
                let one = tune.read(&ta, qa, data, kernel);
                match &tb {
                    None => one,
                    Some(tb) => one + at.weight * (tune.read(tb, qb, data, kernel) - one),
                }
            };
            let x = mix(left);
            (x, right.map_or(x, mix))
        } else if let Some(speed) = speed {
            let (s, k) = speed.at(p / src_rate, &mut hint);
            let q = s * src_rate;
            let taps = tune.grains.taps(q, &mut first);
            let x = tune.read(&taps, q, left, Some(k));
            (x, right.map_or(x, |right| tune.read(&taps, q, right, Some(k))))
        } else {
            let q = match kernel {
                Some(_) => p,
                None => (first_frame + step as isize * i as isize) as f64,
            };
            let taps = tune.grains.taps(q, &mut first);
            let x = tune.read(&taps, q, left, kernel);
            (x, right.map_or(x, |right| tune.read(&taps, q, right, kernel)))
        };
        l[i] += g[i] * x;
        r[i] += g[i] * y;
    }
}

/// Offline render of the stretch from `from` to `to` seconds: the same processor, driven
/// as fast as it will go. Returns interleaved stereo at the plan's rate, aligned: the
/// graph's latency is rendered on past `to` and dropped from the start.
pub fn render(plan: Arc<Plan>, from: f64, to: f64) -> Vec<f32> {
    let frames = ((to - from).max(0.0) * plan.rate).round() as usize;
    let latency = plan.latency;
    let (mut processor, mut control) = Processor::new(plan);
    control.send(Cmd::Seek(from));
    control.send(Cmd::Play);
    let mut out = vec![0.0f32; (frames + latency) * 2];
    for block in out.chunks_mut(512 * 2) {
        processor.process(block, 2);
    }
    out.drain(..latency * 2);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_in_a_block_silences_it_and_every_one_after_instead_of_unwinding_into_the_device() {
        let (mut processor, control) = Processor::new(Arc::new(Plan::empty(48_000.0)));
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let mut out = [0.5f32; 8];
        processor.guarded(&mut out, |_, out| {
            out[0] = 1.0;
            panic!("a bug in an fx");
        });
        std::panic::set_hook(hook);
        assert_eq!(out, [0.0; 8]);
        assert!(control.shared.failed());
        let mut out = [0.5f32; 8];
        processor.guarded(&mut out, |_, out| out.fill(1.0));
        assert_eq!(out, [0.0; 8], "a torn processor plays nothing more");
    }

    #[test]
    fn a_device_with_no_channels_is_not_a_division_by_zero() {
        let (mut processor, control) = Processor::new(Arc::new(Plan::empty(48_000.0)));
        processor.process(&mut [], 0);
        assert!(!control.shared.failed());
    }
}
