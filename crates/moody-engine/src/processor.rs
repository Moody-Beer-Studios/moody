//! The real-time half: a transport in seconds and a block processor that never allocates,
//! locks or touches disk (B-5, checked in debug builds by assert_no_alloc).

use crate::monitor::{Hear, MonitorIn};
use crate::plan::{Plan, PlanContent};
use crate::recorder::Sync;
use assert_no_alloc::assert_no_alloc;
use moody_model::Fade;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

pub const MAX_BLOCK: usize = 1024;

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
    Plan(Arc<Plan>),
    /// The input to monitor from, or `None` once it is closed.
    Monitor(Option<Box<MonitorIn>>),
}

/// What the audio thread has finished with, to be freed on the main thread.
pub(crate) enum Garbage {
    Plan(#[allow(dead_code)] Arc<Plan>),
    Monitor(#[allow(dead_code)] Box<MonitorIn>),
}

/// What the rest of the app may read while the engine runs.
#[derive(Default)]
pub struct Shared {
    pos: AtomicU64,
    playing: AtomicBool,
    peak: [AtomicU32; 2],
}

impl Shared {
    pub fn pos(&self) -> f64 {
        f64::from_bits(self.pos.load(Relaxed))
    }

    pub fn playing(&self) -> bool {
        self.playing.load(Relaxed)
    }

    /// Left and right output peak since the last call.
    pub fn take_peak(&self) -> [f32; 2] {
        [f32::from_bits(self.peak[0].swap(0, Relaxed)), f32::from_bits(self.peak[1].swap(0, Relaxed))]
    }
}

/// The control side: commands in, retired plans out (so they are freed off the RT thread).
pub struct Control {
    cmds: rtrb::Producer<Cmd>,
    retired: rtrb::Consumer<Garbage>,
    pub shared: Arc<Shared>,
    /// Where the transport was at each stamped buffer, for the recorder to take.
    pub syncs: Option<rtrb::Consumer<Sync>>,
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
    looping: Option<(f64, f64)>,
    l: Vec<f32>,
    r: Vec<f32>,
    /// Per-frame item gain (level and fades) for the item being mixed.
    g: Vec<f32>,
    /// The track being mixed, kept apart to take its level before it joins `l` and `r`.
    tl: Vec<f32>,
    tr: Vec<f32>,
    cmds: rtrb::Consumer<Cmd>,
    retired: rtrb::Producer<Garbage>,
    shared: Arc<Shared>,
    syncs: rtrb::Producer<Sync>,
    /// When the device handed over the buffer about to be processed, and its latency.
    stamp: Option<(u64, u64)>,
    /// The input heard by monitoring tracks, while one is open (R-8).
    monitor: Option<Box<MonitorIn>>,
}

impl Processor {
    pub fn new(plan: Arc<Plan>) -> (Self, Control) {
        let (cmd_tx, cmd_rx) = rtrb::RingBuffer::new(256);
        let (ret_tx, ret_rx) = rtrb::RingBuffer::new(64);
        let (sync_tx, sync_rx) = rtrb::RingBuffer::new(1024);
        let shared = Arc::new(Shared::default());
        let processor = Self {
            plan,
            anchor: 0.0,
            frames: 0,
            playing: false,
            looping: None,
            l: vec![0.0; MAX_BLOCK],
            r: vec![0.0; MAX_BLOCK],
            g: vec![0.0; MAX_BLOCK],
            tl: vec![0.0; MAX_BLOCK],
            tr: vec![0.0; MAX_BLOCK],
            cmds: cmd_rx,
            retired: ret_tx,
            shared: shared.clone(),
            syncs: sync_tx,
            stamp: None,
            monitor: None,
        };
        (processor, Control { cmds: cmd_tx, retired: ret_rx, shared, syncs: Some(sync_rx) })
    }

    pub fn pos(&self) -> f64 {
        self.anchor + self.frames as f64 / self.plan.rate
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
        self.anchor = self.pos();
        self.frames = 0;
        self.plan = plan;
    }

    /// Main thread, engine stopped. Mixes one block at the current position and throws it
    /// away, so the first real callback does not pay for cold memory.
    pub fn prime(&mut self) {
        self.mix(MAX_BLOCK, true, false);
    }

    /// Main thread, engine stopped because the device went away (E-7): takes in what was
    /// sent so far, then stops the transport where it is, so that nothing plays by itself
    /// when a device is back.
    pub fn halt(&mut self) {
        self.drain_commands();
        self.playing = false;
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
        assert_no_alloc(|| self.process_inner(out, channels))
    }

    fn drain_commands(&mut self) {
        // A plan swap needs room to hand the old plan back, so stop reading when there is none.
        while !self.retired.is_full() {
            let Ok(cmd) = self.cmds.pop() else { break };
            match cmd {
                Cmd::Play => self.playing = true,
                Cmd::Stop => self.playing = false,
                Cmd::Seek(t) => {
                    self.anchor = if t.is_finite() { t.max(0.0) } else { 0.0 };
                    self.frames = 0;
                }
                Cmd::Loop(range) => self.looping = range.filter(|(a, b)| *a >= 0.0 && b - a >= 0.001),
                Cmd::Plan(plan) => {
                    // A plan for another rate was compiled for a device that is gone.
                    let old = if plan.rate == self.plan.rate { std::mem::replace(&mut self.plan, plan) } else { plan };
                    let _ = self.retired.push(Garbage::Plan(old));
                }
                Cmd::Monitor(monitor) => {
                    if let Some(old) = std::mem::replace(&mut self.monitor, monitor) {
                        let _ = self.retired.push(Garbage::Monitor(old));
                    }
                }
            }
        }
    }

    fn process_inner(&mut self, out: &mut [f32], channels: usize) {
        self.drain_commands();
        if let Some((at_ns, latency_ns)) = self.stamp.take() {
            let _ = self.syncs.push(Sync { at_ns, latency_ns, pos: self.pos(), playing: self.playing });
        }
        let total = out.len() / channels;
        let mut done = 0;
        let mut peak = [0.0f32; 2];
        while done < total {
            let mut n = (total - done).min(MAX_BLOCK);
            // End the block exactly on the loop end so the repeat is seamless.
            let mut wrap_to = None;
            if let (true, Some((start, end))) = (self.playing, self.looping) {
                let left = end - self.pos();
                if left > 0.0 {
                    let frames = (frames_until(left, self.plan.rate) as usize).max(1);
                    if frames <= n {
                        n = frames;
                        wrap_to = Some(start);
                    }
                }
            }
            // The input is read whether or not a track hears it, so that it stays fresh.
            let live = match &mut self.monitor {
                Some(monitor) if monitor.rate() as f64 == self.plan.rate => {
                    monitor.read(n);
                    self.plan.monitoring
                }
                _ => false,
            };
            if self.playing || live {
                self.mix(n, self.playing, live);
            } else {
                self.l[..n].fill(0.0);
                self.r[..n].fill(0.0);
            }
            if self.playing {
                self.frames += n as u64;
            }
            if let Some(start) = wrap_to {
                self.anchor = start;
                self.frames = 0;
            }
            let frames = out[done * channels..(done + n) * channels].chunks_exact_mut(channels);
            for (i, frame) in frames.enumerate() {
                let (l, r) = (self.l[i], self.r[i]);
                peak = [peak[0].max(l.abs()), peak[1].max(r.abs())];
                if channels == 1 {
                    frame[0] = 0.5 * (l + r);
                } else {
                    frame[0] = l;
                    frame[1] = r;
                    frame[2..].fill(0.0);
                }
            }
            done += n;
        }
        self.shared.pos.store(self.pos().to_bits(), Relaxed);
        self.shared.playing.store(self.playing, Relaxed);
        for (slot, now) in self.shared.peak.iter().zip(peak) {
            let old = f32::from_bits(slot.load(Relaxed));
            slot.store(old.max(now).to_bits(), Relaxed);
        }
    }

    /// Mixes `n` frames from the current position into `l` and `r`: the items when
    /// `items`, and the monitored input when `live`.
    fn mix(&mut self, n: usize, items: bool, live: bool) {
        let t0 = self.pos();
        let playing = self.playing;
        let Self { plan, l: out_l, r: out_r, g, tl: l, tr: r, monitor, .. } = self;
        let rate = plan.rate;
        let t1 = t0 + n as f64 / rate;
        out_l[..n].fill(0.0);
        out_r[..n].fill(0.0);
        let input = monitor.as_deref().filter(|_| live);
        for track in &plan.tracks {
            l[..n].fill(0.0);
            r[..n].fill(0.0);
            if let (Some(m), Some(input)) = (track.monitor, input) {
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
                    let [gain_l, gain_r] = track.gain;
                    for i in a..b {
                        let x = input.buf[i * ch + m.first];
                        let y = if m.stereo { input.buf[i * ch + m.first + 1] } else { x };
                        l[i] += gain_l * x;
                        r[i] += gain_r * y;
                    }
                }
            }
            for item in track.items.iter().filter(|_| items) {
                if item.end <= t0 || item.start >= t1 {
                    continue;
                }
                // Frames of this block that fall inside the item.
                let a = (frames_until(item.start - t0, rate) as usize).min(n);
                let b = (frames_until(item.end - t0, rate) as usize).min(n);
                let (fade_in, fade_out) = (item.fade_in, item.fade_out);
                let (in_end, out_start) = (item.start + fade_in.len, item.end - fade_out.len);
                // The comp's fades, when this block reaches into them.
                let outer = item.outer.filter(|o| {
                    (o.fade_in.len > 0.0 && t0 < o.start + o.fade_in.len) || (o.fade_out.len > 0.0 && t1 > o.end - o.fade_out.len)
                });
                if (fade_in.len > 0.0 && t0 < in_end) || (fade_out.len > 0.0 && t1 > out_start) || outer.is_some() {
                    for (i, gain) in g.iter_mut().enumerate().take(b).skip(a) {
                        let t = t0 + i as f64 / rate;
                        *gain = item.gain;
                        if fade_in.len > 0.0 && t < in_end {
                            *gain *= curve(&fade_in, (t - item.start) / fade_in.len);
                        }
                        if fade_out.len > 0.0 && t > out_start {
                            *gain *= curve(&fade_out, (item.end - t) / fade_out.len);
                        }
                        if let Some(o) = &outer {
                            if o.fade_in.len > 0.0 && t < o.start + o.fade_in.len {
                                *gain *= curve(&o.fade_in, (t - o.start) / o.fade_in.len);
                            }
                            if o.fade_out.len > 0.0 && t > o.end - o.fade_out.len {
                                *gain *= curve(&o.fade_out, (o.end - t) / o.fade_out.len);
                            }
                        }
                    }
                } else {
                    g[a..b].fill(item.gain);
                }
                let [gain_l, gain_r] = track.gain;
                let (audio, kernel, offset) = match &item.content {
                    PlanContent::Audio { audio, kernel, offset } => (audio, kernel, *offset),
                    PlanContent::Click { clicks, sound } => {
                        // The first click still sounding at the block's start.
                        let tail = sound.secs();
                        let first = clicks.partition_point(|c| c.secs + tail <= t0);
                        for click in clicks[first..].iter().take_while(|c| c.secs < t1) {
                            let samples = if click.accent { &sound.accent } else { &sound.plain };
                            // Sample of the click at block frame 0, counted from the
                            // transport so that block sizes do not move it.
                            let base = ((t0 - click.secs) * rate).round() as isize;
                            for i in a..b {
                                let p = base + i as isize;
                                if p >= 0 && (p as usize) < samples.len() {
                                    let x = g[i] * click.level * samples[p as usize];
                                    l[i] += gain_l * x;
                                    r[i] += gain_r * x;
                                }
                            }
                        }
                        continue;
                    }
                };
                let src_rate = audio.rate as f64;
                // Source position (in source samples) of block frame 0. This is the only
                // place seconds become samples.
                let base = (t0 - item.start + offset) * src_rate;
                let Some(left) = audio.channels.first() else { continue };
                let right = audio.channels.get(1);
                match kernel {
                    Some(kernel) => {
                        let step = src_rate / rate;
                        for i in a..b {
                            let p = base + i as f64 * step;
                            let x = kernel.sample(left, p);
                            let y = right.map_or(x, |right| kernel.sample(right, p));
                            l[i] += g[i] * gain_l * x;
                            r[i] += g[i] * gain_r * y;
                        }
                    }
                    None => {
                        let first = base.round() as isize;
                        for i in a..b {
                            let p = first + i as isize;
                            if p >= 0 && (p as usize) < left.len() {
                                let x = left[p as usize];
                                let y = right.map_or(x, |right| right[p as usize]);
                                l[i] += g[i] * gain_l * x;
                                r[i] += g[i] * gain_r * y;
                            }
                        }
                    }
                }
            }
            let mut peak = [0.0f32; 2];
            for i in 0..n {
                peak = [peak[0].max(l[i].abs()), peak[1].max(r[i].abs())];
                out_l[i] += l[i];
                out_r[i] += r[i];
            }
            track.meter.raise(peak);
        }
    }
}

/// Offline render of the stretch from `from` to `to` seconds: the same processor, driven
/// as fast as it will go. Returns interleaved stereo at the plan's rate.
pub fn render(plan: Arc<Plan>, from: f64, to: f64) -> Vec<f32> {
    let frames = ((to - from).max(0.0) * plan.rate).round() as usize;
    let (mut processor, mut control) = Processor::new(plan);
    control.send(Cmd::Seek(from));
    control.send(Cmd::Play);
    let mut out = vec![0.0f32; frames * 2];
    for block in out.chunks_mut(512 * 2) {
        processor.process(block, 2);
    }
    out
}
