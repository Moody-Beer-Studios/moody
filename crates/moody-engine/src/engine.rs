//! The engine as the app sees it: give it the project, tell it to play, and call `tick`
//! regularly. It follows the default output device, and when that device or its rate
//! changes it rebuilds for the new rate with the transport where it was (E-2). Or it runs
//! on the simulated device (`sim`), which never touches a real one.

use crate::Error;
use crate::device::{Input, Load, Output, Stats, observe, pick_output};
use crate::media::Media;
use crate::monitor::{self, Monitor};
use crate::plan::{KernelCache, Meters, Plan, RecordMute, compile_metered};
use crate::processor::{Cmd, Control, Processor, Scratch};
use crate::rack::{FxFactory, Rack};
use crate::recorder::{LiveTake, Recorder, Take, TakeSpec};
use crate::sim::{self, Drive, SimDevice};
use moody_dsp::resample::Quality;
use moody_model::{CompositionId, FxId, LaneId, Project, TrackId};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something `tick` noticed.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A stream is running on this device.
    Opened { device: String, rate: u32, channels: u16 },
    /// The device or its rate changed, or the stream died; the engine is reopening. The
    /// transport has been paused where the audio stopped, and stays paused once a device
    /// is back: nothing plays by itself on a reconnect (E-7).
    Changed,
    /// Opening failed; the engine keeps trying once a second.
    Failed(String),
    /// The input device went away; a recording in progress has stopped getting audio. The
    /// engine tries to open an input again once a second until `close_input`.
    InputLost,
    /// An input that was lost, or could not be opened, is open again.
    InputOpened { device: String, rate: u32, channels: u16 },
}

struct Doc {
    project: Project,
    composition: CompositionId,
    media: Media,
}

pub struct Engine {
    /// The system's audio; `None` on the simulated device, which must not touch it.
    host: Option<cpal::Host>,
    sim: Option<SimDevice>,
    control: Control,
    /// The processor while no stream is running; otherwise the stream has it.
    parked: Option<Processor>,
    output: Option<Output>,
    stats: Arc<Stats>,
    doc: Option<Doc>,
    /// The take lane being auditioned, if one is.
    audition: Option<LaneId>,
    /// Tracks being recorded over, silent there; never part of the document.
    record_mute: Vec<RecordMute>,
    /// Tracks that hear the input (R-8); never part of the document or a render.
    monitors: Vec<Monitor>,
    kernels: KernelCache,
    meters: Meters,
    /// The fx instances and delay lines the plans share, so that an edit resets none.
    rack: Rack,
    /// How many buses the audio thread has buffers for.
    buses: usize,
    want_rate: Option<u32>,
    buffer: Option<u32>,
    seen: (String, u32),
    last_poll: Instant,
    retry_at: Option<Instant>,
    /// Whether a stream is wanted: set by `open`, cleared by `close`.
    wanted: bool,
    /// The recording worker, started when an input is first opened.
    recorder: Option<Recorder>,
    input: Option<Input>,
    /// Whether an input is wanted: set by `open_input`, cleared by `close_input`. While
    /// it is wanted and not open, `tick` tries again once a second.
    input_wanted: bool,
    input_retry_at: Option<Instant>,
    recording: bool,
    round_trip: Option<f64>,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// An engine with no device open yet. Commands sent now take effect once `open` succeeds.
    pub fn new() -> Self {
        Self::with(Some(cpal::default_host()), None)
    }

    /// An engine on the simulated device pair (`sim`) instead of the system's. `open` and
    /// `open_input` start it as they would a real one; no real device is ever opened.
    pub fn simulated(drive: Drive) -> Self {
        let stats = Arc::new(Stats::default());
        let mut engine = Self::with(None, Some(SimDevice::new(drive, stats.clone())));
        engine.stats = stats;
        engine
    }

    fn with(host: Option<cpal::Host>, sim: Option<SimDevice>) -> Self {
        let (processor, control) = Processor::new(Arc::new(Plan::empty(48_000.0)));
        Self {
            host,
            sim,
            control,
            parked: Some(processor),
            output: None,
            stats: Arc::new(Stats::default()),
            doc: None,
            audition: None,
            record_mute: Vec::new(),
            monitors: Vec::new(),
            kernels: KernelCache::default(),
            meters: Meters::default(),
            rack: Rack::default(),
            buses: 0,
            want_rate: None,
            buffer: None,
            seen: (String::new(), 0),
            last_poll: Instant::now(),
            retry_at: None,
            wanted: false,
            recorder: None,
            input: None,
            input_wanted: false,
            input_retry_at: None,
            recording: false,
            round_trip: None,
        }
    }

    fn compile(&mut self, rate: f64) -> Arc<Plan> {
        Arc::new(match &self.doc {
            Some(doc) => compile_metered(
                &doc.project,
                doc.composition,
                &doc.media,
                rate,
                Quality::Realtime,
                &mut self.kernels,
                self.audition,
                &self.record_mute,
                &self.monitors,
                &mut self.meters,
                &mut self.rack,
            ),
            None => Plan::empty(rate),
        })
    }

    /// Compiles for the running stream, if there is one, and hands the plan over, with
    /// room for its buses first when the audio thread has too little. Whether it compiled.
    fn recompile(&mut self) -> bool {
        let Some(rate) = self.rate() else { return false };
        let plan = self.compile(rate as f64);
        if plan.buses() > self.buses {
            let buses = plan.buses().max(2 * self.buses);
            if self.control.send(Cmd::Scratch(Box::new(Scratch::new(buses)))) {
                self.buses = buses;
            }
        }
        self.control.send(Cmd::Plan(plan));
        true
    }

    /// Makes fx with `factory` from now on (the built-ins are the default). Every
    /// instance is made again.
    pub fn set_fx_factory(&mut self, factory: FxFactory) {
        self.rack.set_factory(factory);
        self.recompile();
    }

    /// Compiles again, as `set_project` does: for fx that could not be made before and
    /// may be now (a plug-in a scan has just found, or one that has loaded). Whether it
    /// compiled, which it does while a stream runs: then every fx of the plan was asked for.
    pub fn rebuild(&mut self) -> bool {
        self.recompile()
    }

    /// Prepares the instance of `id` again, for a plug-in that asked to be restarted or
    /// whose latency changed. The audio thread must not be inside it meanwhile, so it is
    /// first left out of the plan (its slot passes its input through) and prepared only
    /// once the audio thread has given back every plan that held it; then it goes back
    /// in with the latency it reports now. Call it until it returns true: each call
    /// takes what the audio thread gave back.
    pub fn restart_fx(&mut self, id: FxId) -> bool {
        self.control.collect_garbage();
        let held = self.rack.holding(id);
        if self.rack.restart(id) {
            if held {
                self.install();
            }
            return true;
        }
        if held {
            return false;
        }
        self.install();
        // With no stream running, the plan that held it is already gone.
        self.restart_fx(id)
    }

    /// Compiles and puts the plan where it plays: sent to the running stream, or into
    /// the parked processor at its rate when the rack has made fx for that rate.
    fn install(&mut self) {
        if self.rate().is_some() {
            self.recompile();
            return;
        }
        let Some(rate) = self.parked.as_ref().map(Processor::rate).filter(|r| self.doc.is_some() && self.rack.rate() == *r)
        else {
            return;
        };
        let plan = self.compile(rate);
        if let Some(processor) = &mut self.parked {
            processor.reconfigure(plan);
        }
    }

    /// Opens the default output device and starts the stream.
    pub fn open(&mut self) -> Result<Event, Error> {
        self.shut();
        self.wanted = true;
        if self.sim.is_some() {
            return self.open_sim();
        }
        let host = self.host.as_ref().ok_or_else(|| Error("there is no audio host".into()))?;
        let (device, config) = pick_output(host, self.want_rate, self.buffer)?;
        let plan = self.compile(config.sample_rate as f64);
        let Some(mut processor) = self.parked.take() else {
            return Err(Error("the processor did not come back from the audio thread".into()));
        };
        processor.reconfigure(plan);
        processor.prime();
        self.buses = processor.buses();
        self.stats.reset();
        match Output::start(&device, config, processor, self.stats.clone()) {
            Ok(output) => {
                let event = Event::Opened { device: output.name.clone(), rate: output.rate, channels: output.channels };
                self.output = Some(output);
                self.seen = self.host.as_ref().map(observe).unwrap_or_default();
                self.retry_at = None;
                Ok(event)
            }
            Err((processor, e)) => {
                self.parked = processor;
                Err(e)
            }
        }
    }

    fn open_sim(&mut self) -> Result<Event, Error> {
        if self.sim.as_ref().is_some_and(|s| !s.plugged().0) {
            return Err(Error("the simulated device is unplugged".into()));
        }
        if let Some(rate) = self.want_rate.filter(|r| *r != sim::RATE) {
            return Err(Error(format!("the simulated device offers only {} Hz, not {rate}", sim::RATE)));
        }
        let plan = self.compile(sim::RATE as f64);
        let Some(mut processor) = self.parked.take() else {
            return Err(Error("the processor did not come back from the audio thread".into()));
        };
        processor.reconfigure(plan);
        processor.prime();
        self.buses = processor.buses();
        self.stats.reset();
        let buffer = self.buffer.map_or(sim::BUFFER, |b| b as usize);
        if let Some(sim) = &mut self.sim {
            sim.start(processor, buffer);
        }
        self.retry_at = None;
        Ok(Event::Opened { device: sim::NAME.into(), rate: sim::RATE, channels: sim::OUTPUTS })
    }

    /// Whether an output stream is running.
    fn running(&self) -> bool {
        self.output.is_some() || self.sim.as_ref().is_some_and(SimDevice::running)
    }

    /// The simulated device, stepped by hand: runs `secs` of output and input on this
    /// thread, rounded to whole frames, and waits until the recorder has taken in what the
    /// input gave. Does nothing on a real device, on a simulated one that runs in real
    /// time, or while the output is closed.
    pub fn advance(&mut self, secs: f64) {
        self.step(secs, None);
    }

    /// As `advance`, and returns what the output played meanwhile: interleaved stereo at
    /// the simulated rate, nothing for the stretches it was unplugged or closed.
    pub fn advance_heard(&mut self, secs: f64) -> Vec<f32> {
        let mut heard = Vec::new();
        self.step(secs, Some(&mut heard));
        heard
    }

    fn step(&mut self, secs: f64, mut heard: Option<&mut Vec<f32>>) {
        let Some(sim) = self.sim.as_mut().filter(|s| s.drive() == Drive::Stepped) else { return };
        let mut left = (secs.max(0.0) * sim::RATE as f64).round() as u64;
        // The recorder's rings hold two seconds; empty them well before that.
        let slice = sim::RATE as u64 / 4;
        while left > 0 {
            let n = left.min(slice);
            sim.advance(n, heard.as_deref_mut());
            left -= n;
            if let Some(recorder) = &self.recorder {
                recorder.pump();
            }
        }
    }

    /// Pulls the plug on the simulated device, as a device error would on a real one:
    /// `tick` then reports the input lost and the output changed, and keeps failing to
    /// open them until `sim_plug` (E-7).
    pub fn sim_unplug(&mut self) {
        if let Some(sim) = &mut self.sim {
            sim.unplug(true, true);
        }
    }

    /// Pulls the plug on the simulated input alone; the output plays on.
    pub fn sim_unplug_input(&mut self) {
        if let Some(sim) = &mut self.sim {
            sim.unplug(false, true);
        }
    }

    /// Plugs the simulated device back in: `tick` opens what is wanted again.
    pub fn sim_plug(&mut self) {
        if let Some(sim) = &mut self.sim {
            sim.plug();
        }
    }

    /// Whether the simulated device is unplugged, wholly or its input.
    pub fn sim_unplugged(&self) -> bool {
        self.sim.as_ref().is_some_and(|s| s.plugged() != (true, true))
    }

    /// Whether the engine runs on the simulated device.
    pub fn simulating(&self) -> bool {
        self.sim.is_some()
    }

    /// Whether the device runs only when `advance` is called: then a command sent now
    /// has taken effect by the next `advance`, and no older position can still arrive.
    pub fn stepped(&self) -> bool {
        self.sim.as_ref().is_some_and(|s| s.drive() == Drive::Stepped)
    }

    /// Stops the stream. The transport keeps its position.
    pub fn close(&mut self) {
        self.wanted = false;
        self.retry_at = None;
        self.shut();
    }

    fn shut(&mut self) {
        if let Some(output) = self.output.take() {
            self.parked = output.close();
        }
        if let Some(sim) = self.sim.as_mut().filter(|s| s.running()) {
            self.parked = sim.stop();
        }
    }

    /// Whether an output is wanted but none is running: it was lost, or could not be
    /// opened, and the engine is waiting for one (E-7).
    pub fn output_missing(&self) -> bool {
        self.wanted && !self.running()
    }

    /// Whether an input is wanted but none is open: it was lost, or could not be opened,
    /// and the engine is waiting for one.
    pub fn input_missing(&self) -> bool {
        self.input_wanted && self.input().is_none()
    }

    /// How long to wait before trying a device again: a second, or not at all on a stepped
    /// simulated device, whose tests tick far faster than the wall clock.
    fn retry_delay(&self) -> Duration {
        if self.stepped() { Duration::ZERO } else { Duration::from_secs(1) }
    }

    fn input_lost(&self) -> bool {
        self.input.as_ref().is_some_and(Input::lost) || self.sim.as_ref().is_some_and(SimDevice::input_lost)
    }

    /// Housekeeping: call it a few times a second or more. Frees what the audio thread
    /// has retired and follows device changes.
    pub fn tick(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        self.control.collect_garbage();
        if self.input_lost() {
            self.drop_input();
            self.input_retry_at = Some(Instant::now() + self.retry_delay());
            events.push(Event::InputLost);
        }
        if let Some(at) = self.retry_at {
            if Instant::now() >= at {
                // Whatever rate was asked for belonged to the device that went away.
                self.want_rate = None;
                match self.open() {
                    Ok(event) => events.push(event),
                    Err(e) => {
                        self.retry_at = Some(Instant::now() + self.retry_delay());
                        events.push(Event::Failed(e.to_string()));
                    }
                }
            }
        } else if self.running() && (self.stats.lost() || self.default_changed()) {
            self.shut();
            // Paused where the audio stopped: a device coming back must not start playing.
            if let Some(processor) = &mut self.parked {
                processor.halt();
            }
            self.retry_at = Some(Instant::now());
            events.push(Event::Changed);
        } else if !self.running() && self.wanted {
            // An open that failed: keep trying.
            self.retry_at = Some(Instant::now() + self.retry_delay());
        }
        if self.input_missing() {
            match self.input_retry_at {
                Some(at) if Instant::now() >= at => {
                    self.input_retry_at = Some(Instant::now() + self.retry_delay());
                    if self.open_input().is_ok()
                        && let Some((device, rate, channels)) = self.input()
                    {
                        events.push(Event::InputOpened { device: device.into(), rate, channels });
                    }
                }
                Some(_) => {}
                None => self.input_retry_at = Some(Instant::now() + self.retry_delay()),
            }
        }
        events
    }

    /// Whether the default output or its rate changed, asked twice a second.
    fn default_changed(&mut self) -> bool {
        let Some(host) = self.host.as_ref().filter(|_| self.output.is_some()) else { return false };
        if self.last_poll.elapsed() <= Duration::from_millis(500) {
            return false;
        }
        self.last_poll = Instant::now();
        observe(host) != self.seen
    }

    /// Makes this state of the project what plays. Call it after every change to the
    /// document; playback continues across the swap.
    pub fn set_project(&mut self, project: &Project, composition: CompositionId, media: &Media) {
        self.doc = Some(Doc { project: project.clone(), composition, media: media.clone() });
        self.recompile();
    }

    /// Lets these tracks hear the input (R-8); an empty list ends it. Only the plan
    /// changes, never the document, and a render never hears it.
    pub fn set_monitors(&mut self, monitors: Vec<Monitor>) {
        if monitors == self.monitors {
            return;
        }
        self.monitors = monitors;
        self.recompile();
    }

    /// Why monitoring cannot be heard though the devices are open: the input and output
    /// run at different rates, and the monitor path does not convert rates yet.
    pub fn monitor_problem(&self) -> Option<String> {
        let (_, input, _) = self.input()?;
        let output = self.rate()?;
        (input != output).then(|| format!("monitoring is off: the input runs at {input} Hz, the output at {output} Hz"))
    }

    /// Silences each track from `from` to `until` (to the end when `None`) while it is
    /// recorded over; an empty list ends it. Only the plan changes, never the document.
    pub fn set_record_mute(&mut self, mutes: Vec<RecordMute>) {
        if mutes == self.record_mute {
            return;
        }
        self.record_mute = mutes;
        self.recompile();
    }

    /// Plays only the lane `audition` on its track, whole, until it is given `None` (C-6).
    pub fn set_audition(&mut self, audition: Option<LaneId>) {
        self.audition = audition;
        self.recompile();
    }

    /// Asks the device for a sample rate, or with `None` for whatever it is set to.
    /// If the device refuses, the engine reopens at the device's own rate.
    pub fn set_rate(&mut self, rate: Option<u32>) -> Result<Event, Error> {
        self.want_rate = rate;
        self.open().or_else(|e| {
            self.want_rate = None;
            self.open().and(Err(e))
        })
    }

    /// Asks for a device buffer size in frames, or with `None` for the device's own.
    pub fn set_buffer(&mut self, frames: Option<u32>) -> Result<Event, Error> {
        self.buffer = frames;
        self.open()
    }

    pub fn play(&mut self) {
        self.control.send(Cmd::Play);
    }

    pub fn stop(&mut self) {
        self.control.send(Cmd::Stop);
    }

    pub fn seek(&mut self, secs: f64) {
        self.control.send(Cmd::Seek(secs));
    }

    pub fn set_loop(&mut self, range: Option<(f64, f64)>) {
        self.control.send(Cmd::Loop(range));
    }

    /// The transport position as of the last audio callback, seconds.
    pub fn pos(&self) -> f64 {
        self.control.shared.pos()
    }

    pub fn playing(&self) -> bool {
        self.control.shared.playing()
    }

    /// Left and right output peak since the last call: the master's meter.
    pub fn take_peak(&self) -> [f32; 2] {
        self.control.shared.take_peak()
    }

    /// Each track's left and right peak since the last call, after its fx, fader, pan and
    /// mute, for every track of the composition in the order of the track tree. A folder
    /// is a bus: it gives the level of its sum. A track that plays nothing gives 0, as
    /// does everything while the transport is stopped, but for the input of a track that
    /// monitors it. The master's level is `take_peak`.
    pub fn take_track_peaks(&self) -> Vec<(TrackId, [f32; 2])> {
        self.meters.take()
    }

    /// What the running instance of the fx `id` measures for the window (a gain
    /// reduction, a spectrum, a loudness): None for one with nothing to show, a plug-in, or
    /// one not running. The same while the instance lives, across edits.
    pub fn fx_readout(&self, id: FxId) -> Option<std::sync::Arc<moody_dsp::fx::Readout>> {
        self.rack.readout(id)
    }

    /// The rate of the running stream.
    pub fn rate(&self) -> Option<u32> {
        match &self.output {
            Some(output) => Some(output.rate),
            None => self.sim.as_ref().filter(|s| s.running()).map(|_| sim::RATE),
        }
    }

    pub fn device(&self) -> Option<&str> {
        match &self.output {
            Some(output) => Some(output.name.as_str()),
            None => self.sim.as_ref().filter(|s| s.running()).map(|_| sim::NAME),
        }
    }

    /// How hard the audio callback is working, since the stream started.
    pub fn load(&self) -> Load {
        self.stats.load(self.rate().unwrap_or(0))
    }

    /// Opens the default input device, so that it can be recorded. Opening it for the
    /// first time is when the system asks the user for access to the microphone.
    /// While it is wanted and cannot be opened, or is lost, `tick` keeps trying.
    pub fn open_input(&mut self) -> Result<(), Error> {
        self.input_wanted = true;
        if self.input().is_some() {
            return Ok(());
        }
        if self.recorder.is_none() {
            self.recorder = self.control.syncs.take().map(Recorder::spawn);
        }
        let recorder = self.recorder.as_ref().ok_or_else(|| Error("the recorder could not be started".into()))?;
        // The recorder's feed, tapped so that the output can monitor the input.
        let mut monitor = None;
        let mut feed = |rate, channels| {
            let mut feed = recorder.open(rate, channels);
            let (out, input) = monitor::ring(rate, channels);
            feed.tap(out);
            monitor = Some(Box::new(input));
            feed
        };
        if let Some(sim) = &mut self.sim {
            if !sim.plugged().1 {
                return Err(Error("the simulated input is unplugged".into()));
            }
            sim.set_feed(Some(feed(sim::RATE, sim::INPUTS)));
        } else {
            let host = self.host.as_ref().ok_or_else(|| Error("there is no audio host".into()))?;
            self.input = Some(Input::start(host, recorder, feed)?);
        }
        self.control.send(Cmd::Monitor(monitor));
        Ok(())
    }

    /// Closes the input, and stops waiting for one.
    pub fn close_input(&mut self) {
        self.input_wanted = false;
        self.drop_input();
    }

    fn drop_input(&mut self) {
        let sim_open = self.sim.as_ref().is_some_and(|s| s.input_open);
        if let Some(sim) = self.sim.as_mut().filter(|_| sim_open) {
            sim.set_feed(None);
        }
        if self.input.take().is_some() || sim_open {
            self.control.send(Cmd::Monitor(None));
            if let Some(recorder) = &self.recorder {
                recorder.close();
            }
        }
    }

    /// The open input: its name, rate and channel count.
    pub fn input(&self) -> Option<(&str, u32, u16)> {
        if let Some(sim) = &self.sim {
            return sim.input_open.then_some((sim::NAME, sim::RATE, sim::INPUTS));
        }
        self.input.as_ref().map(|i| (i.name.as_str(), i.rate, i.channels))
    }

    /// How many channels there are to record from: those of the open input, or of the
    /// default input device when none is open. Asking does not open the device.
    pub fn input_channels(&self) -> Option<u16> {
        use cpal::traits::{DeviceTrait, HostTrait};
        if self.sim.is_some() {
            return Some(sim::INPUTS);
        }
        match &self.input {
            Some(input) => Some(input.channels),
            None => Some(self.host.as_ref()?.default_input_device()?.default_input_config().ok()?.channels()),
        }
    }

    /// The input peak over all channels since the last call.
    pub fn take_input_peak(&self) -> f32 {
        self.recorder.as_ref().map_or(0.0, Recorder::take_peak)
    }

    /// The peak of each channel of the open input since the last call, counted from 0
    /// (a track's `Input { first, count }` counts from 1). Empty before an input is opened.
    pub fn take_input_peaks(&self) -> Vec<f32> {
        self.recorder.as_ref().map(Recorder::take_peaks).unwrap_or_default()
    }

    /// The round trip to compensate for when placing recordings, in seconds: a measured
    /// one, or `None` for what the devices report.
    pub fn set_round_trip(&mut self, secs: Option<f64>) {
        self.round_trip = secs;
    }

    /// Starts writing the input to these files, from now. The transport is not touched.
    pub fn record(&mut self, takes: Vec<TakeSpec>) -> Result<(), Error> {
        self.open_input()?;
        let recorder = self.recorder.as_ref().ok_or_else(|| Error("the recorder could not be started".into()))?;
        recorder.start(takes, self.round_trip);
        if self.stepped() {
            // Recording begins with the next buffer stepped, not whenever the worker wakes.
            recorder.pump();
        }
        self.recording = true;
        Ok(())
    }

    /// What the recording in progress has written so far, one entry per take in the order
    /// given to `record`, to draw the takes as they grow; empty when nothing is recorded.
    /// Bins before `from` are left out: pass how many the caller already has (and 0 when
    /// `LiveTake::recording` changed).
    pub fn live_takes(&self, from: usize) -> Vec<LiveTake> {
        self.recorder.as_ref().map(|r| r.live(from)).unwrap_or_default()
    }

    pub fn recording(&self) -> bool {
        self.recording
    }

    /// Ends the recording and returns its files, in the order they were asked for.
    pub fn finish(&mut self) -> Vec<Result<Take, Error>> {
        if !std::mem::take(&mut self.recording) {
            return Vec::new();
        }
        self.recorder.as_ref().map(Recorder::stop).unwrap_or_default()
    }
}
