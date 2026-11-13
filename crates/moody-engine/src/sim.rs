//! A simulated device pair, so that playback, meters and recording can be tried and
//! tested without hardware. It goes through the same code as a real device: the output
//! stamps and processes buffers, and the input pushes into the recorder's feed, both on
//! one virtual clock. It runs only when stepped by hand (`Drive::Stepped`, for tests) or
//! on a thread that keeps up with the wall clock (`Drive::RealTime`, for the app).
//!
//! The input plays a known signal (`signal`), and both sides have a fixed latency, so a
//! recording has something to compensate for.

use crate::device::Stats;
use crate::processor::Processor;
use crate::recorder::Feed;
use assert_no_alloc::assert_no_alloc;
use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const NAME: &str = "Simulated";
pub const RATE: u32 = 48_000;
/// The buffer size unless the engine is asked for another.
pub const BUFFER: usize = 256;
pub const OUTPUTS: u16 = 2;
pub const INPUTS: u16 = 2;
/// The output's own latency, without the buffer: 7 ms, a whole number of frames.
pub const OUTPUT_LATENCY_NS: u64 = 7_000_000;
/// The input's own latency, without the buffer: 5 ms, a whole number of frames.
pub const INPUT_LATENCY_NS: u64 = 5_000_000;
const INPUT_LATENCY_FRAMES: i64 = (INPUT_LATENCY_NS * RATE as u64 / 1_000_000_000) as i64;

/// The peak of each input channel's plucks: −6 and −18 dBFS.
pub const LEVELS: [f32; 2] = [0.501_187_2, 0.125_892_54];
pub const PLUCK_HZ: f64 = 220.0;
/// A pluck starts every `PLUCK_EVERY` seconds and dies away over `PLUCK_LEN`.
pub const PLUCK_EVERY: f64 = 0.5;
pub const PLUCK_LEN: f64 = 0.4;

/// How the simulated device is run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    /// Only when `Engine::advance` is called, on the caller's thread.
    Stepped,
    /// On a thread of its own, as fast as the wall clock goes.
    RealTime,
}

/// What input `channel` captured at frame `frame` of the virtual clock (frame 0 is when
/// the clock started; before that there is silence).
pub fn signal(channel: usize, frame: i64) -> f32 {
    let Some(level) = LEVELS.get(channel) else { return 0.0 };
    if frame < 0 {
        return 0.0;
    }
    let t = (frame as f64 / RATE as f64) % PLUCK_EVERY;
    if t >= PLUCK_LEN {
        return 0.0;
    }
    let decay = (1.0 - t / PLUCK_LEN).powi(3);
    (level * (decay * (TAU * PLUCK_HZ * t).sin()) as f32).clamp(-1.0, 1.0)
}

/// The virtual clock in nanoseconds at a frame.
fn ns(frame: u64) -> u64 {
    (frame as u128 * 1_000_000_000 / RATE as u128) as u64
}

/// The two callbacks and what they own.
struct Core {
    processor: Option<Processor>,
    feed: Option<Feed>,
    /// Frames since the clock started.
    clock: u64,
    buffer: usize,
    out: Vec<f32>,
    input: Vec<f32>,
    stats: Arc<Stats>,
    /// Unplugged: no more callbacks until the device is started again.
    gone: Arc<AtomicBool>,
    /// The input alone unplugged: the output runs on, the input gives nothing.
    input_gone: Arc<AtomicBool>,
}

impl Core {
    fn new(stats: Arc<Stats>, gone: Arc<AtomicBool>, input_gone: Arc<AtomicBool>) -> Self {
        let (out, input) = (Vec::new(), Vec::new());
        let mut core = Self { processor: None, feed: None, clock: 0, buffer: 0, out, input, stats, gone, input_gone };
        core.resize(BUFFER);
        core
    }

    /// One buffer of `frames` on both sides, the output first, as a device whose two
    /// callbacks come at the same moment.
    /// Returns whether the device made the callbacks.
    fn step(&mut self, frames: usize) -> bool {
        if self.gone.load(Relaxed) {
            return false;
        }
        let Some(processor) = &mut self.processor else { return false };
        let at = ns(self.clock);
        let started = Instant::now();
        processor.stamp(at, OUTPUT_LATENCY_NS);
        processor.process(&mut self.out[..frames * OUTPUTS as usize], OUTPUTS as usize);
        self.stats.count(frames as u64, started.elapsed().as_nanos() as u64);
        if let Some(feed) = self.feed.as_mut().filter(|_| !self.input_gone.load(Relaxed)) {
            // The first frame was captured one input latency before it is handed over.
            let first = self.clock as i64 - INPUT_LATENCY_FRAMES;
            let input = &mut self.input[..frames * INPUTS as usize];
            assert_no_alloc(|| {
                for (i, frame) in input.as_chunks_mut::<{ INPUTS as usize }>().0.iter_mut().enumerate() {
                    for (c, s) in frame.iter_mut().enumerate() {
                        *s = signal(c, first + i as i64);
                    }
                }
                feed.push(input, at, INPUT_LATENCY_NS);
            });
        }
        self.clock += frames as u64;
        true
    }

    fn resize(&mut self, buffer: usize) {
        self.buffer = buffer.max(1);
        self.out = vec![0.0; self.buffer * OUTPUTS as usize];
        self.input = vec![0.0; self.buffer * INPUTS as usize];
    }
}

enum ToThread {
    Feed(Option<Feed>),
    Stop,
}

enum State {
    Here(Box<Core>),
    Away {
        tx: mpsc::Sender<ToThread>,
        thread: JoinHandle<Box<Core>>,
    },
    /// Only while changing between the two.
    Moving,
}

/// Keeps up with the wall clock in whole buffers until told to stop, then hands the
/// callbacks back.
fn run(mut core: Box<Core>, inbox: mpsc::Receiver<ToThread>) -> Box<Core> {
    let began = Instant::now();
    let base = core.clock;
    loop {
        loop {
            match inbox.try_recv() {
                Ok(ToThread::Feed(feed)) => core.feed = feed,
                Ok(ToThread::Stop) | Err(mpsc::TryRecvError::Disconnected) => return core,
                Err(mpsc::TryRecvError::Empty) => break,
            }
        }
        let due = base + (began.elapsed().as_secs_f64() * RATE as f64) as u64;
        // More than a second behind (the machine slept): drop it, as a device would.
        if due > core.clock + RATE as u64 {
            core.clock = due - core.buffer as u64;
        }
        while core.clock + core.buffer as u64 <= due {
            core.step(core.buffer);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The simulated device pair as the engine holds it.
pub(crate) struct SimDevice {
    drive: Drive,
    state: State,
    stats: Arc<Stats>,
    gone: Arc<AtomicBool>,
    input_gone: Arc<AtomicBool>,
    input_lost: Arc<AtomicBool>,
    /// Unplugged until plugged back in: opening fails meanwhile.
    output_out: bool,
    input_out: bool,
    /// The input is open (its feed is with the callbacks).
    pub input_open: bool,
    running: bool,
}

impl SimDevice {
    pub fn new(drive: Drive, stats: Arc<Stats>) -> Self {
        let gone = Arc::new(AtomicBool::new(false));
        let input_gone = Arc::new(AtomicBool::new(false));
        let core = Core::new(stats.clone(), gone.clone(), input_gone.clone());
        Self {
            drive,
            state: State::Here(Box::new(core)),
            stats,
            gone,
            input_gone,
            output_out: false,
            input_out: false,
            input_lost: Arc::new(AtomicBool::new(false)),
            input_open: false,
            running: false,
        }
    }

    pub fn drive(&self) -> Drive {
        self.drive
    }

    pub fn running(&self) -> bool {
        self.running
    }

    /// Starts the output with this processor and buffer size.
    pub fn start(&mut self, processor: Processor, buffer: usize) {
        self.stop();
        self.gone.store(false, Relaxed);
        let State::Here(mut core) = std::mem::replace(&mut self.state, State::Moving) else { unreachable!() };
        core.processor = Some(processor);
        if core.buffer != buffer.max(1) {
            core.resize(buffer);
        }
        self.state = match self.drive {
            Drive::Stepped => State::Here(core),
            Drive::RealTime => {
                let (tx, inbox) = mpsc::channel();
                let thread = std::thread::Builder::new().name("moody-sim".into()).spawn(move || run(core, inbox));
                match thread {
                    Ok(thread) => State::Away { tx, thread },
                    Err(e) => panic!("cannot start the simulated device: {e}"),
                }
            }
        };
        self.running = true;
    }

    /// Stops the output and hands its processor back. The input stays open.
    pub fn stop(&mut self) -> Option<Processor> {
        self.running = false;
        if let State::Away { .. } = self.state {
            let State::Away { tx, thread } = std::mem::replace(&mut self.state, State::Moving) else { unreachable!() };
            let _ = tx.send(ToThread::Stop);
            // A thread that panicked took its callbacks with it; start from nothing.
            let fresh = || Box::new(Core::new(self.stats.clone(), self.gone.clone(), self.input_gone.clone()));
            let core = thread.join().unwrap_or_else(|_| fresh());
            self.state = State::Here(core);
        }
        match &mut self.state {
            State::Here(core) => core.processor.take(),
            _ => None,
        }
    }

    /// Connects the recorder's feed to the input callback, or disconnects it.
    pub fn set_feed(&mut self, feed: Option<Feed>) {
        self.input_open = feed.is_some();
        if self.input_open {
            self.input_lost.store(false, Relaxed);
        }
        match &mut self.state {
            State::Here(core) => core.feed = feed,
            State::Away { tx, .. } => {
                let _ = tx.send(ToThread::Feed(feed));
            }
            State::Moving => {}
        }
    }

    pub fn input_lost(&self) -> bool {
        self.input_open && self.input_lost.load(Relaxed)
    }

    /// Runs `frames` of output and input on this thread, in buffers of the set size, and
    /// adds what the output played to `heard` (interleaved stereo) when given. Does nothing
    /// unless the device is stepped and its output started.
    pub fn advance(&mut self, frames: u64, mut heard: Option<&mut Vec<f32>>) {
        let State::Here(core) = &mut self.state else { return };
        let mut left = frames;
        while left > 0 {
            let n = left.min(core.buffer as u64);
            if core.step(n as usize)
                && let Some(heard) = heard.as_deref_mut()
            {
                heard.extend_from_slice(&core.out[..n as usize * OUTPUTS as usize]);
            }
            left -= n;
        }
    }

    /// Pulls the plug of the output (which takes the input with it: they share a clock),
    /// or of the input alone, as a device error would: the streams report themselves lost
    /// and their callbacks stop. They stay away until `plug`.
    pub fn unplug(&mut self, output: bool, input: bool) {
        if output {
            self.output_out = true;
            self.gone.store(true, Relaxed);
            self.stats.lose();
        }
        if output || input {
            self.input_out = true;
            self.input_gone.store(true, Relaxed);
            self.input_lost.store(true, Relaxed);
        }
    }

    /// Plugs both back in: they can be opened again.
    pub fn plug(&mut self) {
        self.output_out = false;
        self.input_out = false;
        self.input_gone.store(false, Relaxed);
    }

    /// Whether the output, and the input, can be opened.
    pub fn plugged(&self) -> (bool, bool) {
        (!self.output_out, !self.input_out)
    }
}

impl Drop for SimDevice {
    fn drop(&mut self) {
        self.stop();
    }
}
