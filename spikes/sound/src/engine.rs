//! The real-time half: a compiled plan, a transport in seconds, and a block processor that
//! never allocates, locks or touches disk (checked in debug builds by assert_no_alloc).

use crate::clap_host::Plugin;
use crate::model::{Project, Source};
use crate::resample::{Kernel, Quality};
use assert_no_alloc::assert_no_alloc;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

pub const MAX_BLOCK: usize = 1024;

/// An immutable snapshot of the project, prepared for one engine rate. Built off the
/// real-time thread and swapped in whole.
pub struct Plan {
    pub rate: f64,
    pub end: f64,
    tracks: Vec<PlanTrack>,
}

struct PlanTrack {
    gain: f32,
    items: Vec<PlanItem>,
}

struct PlanItem {
    source: Arc<Source>,
    /// None when the source is already at the engine rate: the resampler is bypassed.
    kernel: Option<Arc<Kernel>>,
    start: f64,
    end: f64,
    offset: f64,
    gain: f32,
}

/// The first frame at or after a point `secs` ahead. A frame that lands within a millionth
/// of a frame of the point counts as on it, so rounding in the seconds arithmetic can
/// never open a one-frame gap or overlap between items that meet.
fn frames_until(secs: f64, rate: f64) -> u64 {
    (secs * rate - 1e-6).ceil().max(0.0) as u64
}

pub fn compile(project: &Project, rate: f64, quality: Quality) -> Plan {
    let mut kernels: HashMap<u32, Arc<Kernel>> = HashMap::new();
    let tracks = project
        .tracks
        .iter()
        .map(|t| PlanTrack {
            gain: t.gain,
            items: t
                .items
                .iter()
                .map(|i| PlanItem {
                    kernel: (i.source.rate as f64 != rate).then(|| {
                        kernels.entry(i.source.rate).or_insert_with(|| Arc::new(Kernel::new(i.source.rate as f64, rate, quality))).clone()
                    }),
                    source: i.source.clone(),
                    start: i.start,
                    end: i.start + i.len,
                    offset: i.offset,
                    gain: i.gain,
                })
                .collect(),
        })
        .collect();
    Plan { rate, end: project.end(), tracks }
}

pub enum Cmd {
    Play,
    Stop,
    Seek(f64),
    Loop(bool),
    Gain(f32),
    Plan(Arc<Plan>),
    FxOn(bool),
    Param(u32, f64),
}

/// What the rest of the app may read while the engine runs.
#[derive(Default)]
pub struct Shared {
    pos: AtomicU64,
    pub playing: AtomicBool,
    peak: AtomicU32,
}

impl Shared {
    pub fn pos(&self) -> f64 {
        f64::from_bits(self.pos.load(Relaxed))
    }
    /// Peak since the last call.
    pub fn take_peak(&self) -> f32 {
        f32::from_bits(self.peak.swap(0, Relaxed))
    }
}

/// The control side: commands in, retired plans out (so they are freed off the RT thread).
pub struct Control {
    pub cmds: rtrb::Producer<Cmd>,
    pub retired: rtrb::Consumer<Arc<Plan>>,
    pub shared: Arc<Shared>,
}

impl Control {
    pub fn send(&mut self, cmd: Cmd) {
        if self.cmds.push(cmd).is_err() {
            eprintln!("command queue full");
        }
    }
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
    looping: bool,
    gain: f32,
    fx: Option<Plugin>,
    fx_on: bool,
    l: Vec<f32>,
    r: Vec<f32>,
    cmds: rtrb::Consumer<Cmd>,
    retired: rtrb::Producer<Arc<Plan>>,
    shared: Arc<Shared>,
}

impl Processor {
    pub fn new(plan: Arc<Plan>) -> (Self, Control) {
        let (cmd_tx, cmd_rx) = rtrb::RingBuffer::new(256);
        let (ret_tx, ret_rx) = rtrb::RingBuffer::new(64);
        let shared = Arc::new(Shared::default());
        let processor = Self {
            plan,
            anchor: 0.0,
            frames: 0,
            playing: false,
            looping: false,
            gain: 1.0,
            fx: None,
            fx_on: true,
            l: vec![0.0; MAX_BLOCK],
            r: vec![0.0; MAX_BLOCK],
            cmds: cmd_rx,
            retired: ret_tx,
            shared: shared.clone(),
        };
        (processor, Control { cmds: cmd_tx, retired: ret_rx, shared })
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

    pub fn fx(&self) -> Option<&Plugin> {
        self.fx.as_ref()
    }

    /// Main thread, engine stopped. Installs a plugin and prepares it for the current rate.
    pub fn set_fx(&mut self, mut plugin: Plugin) -> Result<(), String> {
        plugin.activate(self.plan.rate)?;
        self.fx = Some(plugin);
        Ok(())
    }

    /// Main thread, engine stopped (the device went away or changed rate). Installs a plan
    /// for the new rate, keeps the transport where it was in seconds, re-prepares the plugin.
    pub fn reconfigure(&mut self, plan: Arc<Plan>) -> Result<(), String> {
        self.anchor = self.pos();
        self.frames = 0;
        let rate_changed = plan.rate != self.plan.rate;
        self.plan = plan;
        if let (true, Some(fx)) = (rate_changed, self.fx.as_mut()) {
            fx.activate(self.plan.rate)?;
        }
        Ok(())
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
                    self.anchor = t.max(0.0);
                    self.frames = 0;
                }
                Cmd::Loop(on) => self.looping = on,
                Cmd::Gain(g) => self.gain = g,
                Cmd::FxOn(on) => self.fx_on = on,
                Cmd::Param(id, value) => {
                    if let Some(fx) = self.fx.as_mut() {
                        fx.queue_param(id, value);
                    }
                }
                Cmd::Plan(plan) => {
                    if plan.rate == self.plan.rate {
                        let old = std::mem::replace(&mut self.plan, plan);
                        let _ = self.retired.push(old);
                    } else {
                        let _ = self.retired.push(plan);
                    }
                }
            }
        }
    }

    fn process_inner(&mut self, out: &mut [f32], channels: usize) {
        self.drain_commands();
        let total = out.len() / channels;
        let mut done = 0;
        let mut peak = 0.0f32;
        while done < total {
            let mut n = (total - done).min(MAX_BLOCK);
            if self.playing {
                let left = self.plan.end - self.pos();
                if left <= 0.0 {
                    if self.looping && self.plan.end > 0.0 {
                        self.anchor = 0.0;
                        self.frames = 0;
                        continue;
                    }
                    self.playing = false;
                } else {
                    // End the block exactly at the project end so a loop is seamless.
                    n = n.min((frames_until(left, self.plan.rate) as usize).max(1));
                }
            }
            self.l[..n].fill(0.0);
            self.r[..n].fill(0.0);
            if self.playing {
                self.mix(n);
                self.frames += n as u64;
            }
            if let (true, Some(fx)) = (self.fx_on, self.fx.as_mut()) {
                fx.process(&mut self.l[..n], &mut self.r[..n]);
            }
            let frames = out[done * channels..(done + n) * channels].chunks_exact_mut(channels);
            for (i, frame) in frames.enumerate() {
                let (l, r) = (self.l[i] * self.gain, self.r[i] * self.gain);
                peak = peak.max(l.abs()).max(r.abs());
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
        let old = f32::from_bits(self.shared.peak.load(Relaxed));
        self.shared.peak.store(old.max(peak).to_bits(), Relaxed);
    }

    fn mix(&mut self, n: usize) {
        let rate = self.plan.rate;
        let t0 = self.pos();
        let t1 = t0 + n as f64 / rate;
        for track in &self.plan.tracks {
            for item in &track.items {
                if item.end <= t0 || item.start >= t1 {
                    continue;
                }
                // Frames of this block that fall inside the item.
                let a = (frames_until(item.start - t0, rate) as usize).min(n);
                let b = (frames_until(item.end - t0, rate) as usize).min(n);
                let src_rate = item.source.rate as f64;
                // Source position (in source samples) of block frame 0. This is the only
                // place seconds become samples.
                let base = (t0 - item.start + item.offset) * src_rate;
                let gain = item.gain * track.gain;
                let left = &item.source.ch[0];
                let right = item.source.ch.get(1).unwrap_or(left);
                match &item.kernel {
                    Some(kernel) => {
                        let step = src_rate / rate;
                        for i in a..b {
                            let p = base + i as f64 * step;
                            let l = kernel.sample(left, p);
                            self.l[i] += gain * l;
                            self.r[i] += gain * if item.source.ch.len() > 1 { kernel.sample(right, p) } else { l };
                        }
                    }
                    None => {
                        let first = base.round() as isize;
                        for i in a..b {
                            let p = first + i as isize;
                            if p >= 0 && (p as usize) < left.len() {
                                self.l[i] += gain * left[p as usize];
                                self.r[i] += gain * right[p as usize];
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Offline render: the same processor, driven as fast as it will go with the long kernel.
/// Returns interleaved stereo.
pub fn render(project: &Project, rate: u32, fx: Option<Plugin>, params: &[(u32, f64)]) -> Result<Vec<f32>, String> {
    let plan = Arc::new(compile(project, rate as f64, Quality::Offline));
    let frames = (plan.end * rate as f64).round() as usize;
    let (mut processor, mut control) = Processor::new(plan);
    if let Some(fx) = fx {
        processor.set_fx(fx)?;
    }
    for &(id, value) in params {
        control.send(Cmd::Param(id, value));
    }
    control.send(Cmd::Play);
    let mut out = vec![0.0f32; frames * 2];
    for block in out.chunks_mut(512 * 2) {
        processor.process(block, 2);
    }
    Ok(out)
}
