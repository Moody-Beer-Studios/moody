//! The engine as the app sees it: give it the project, tell it to play, and call `tick`
//! regularly. It follows the default output device, and when that device or its rate
//! changes it rebuilds for the new rate with the transport where it was (E-2).

use crate::Error;
use crate::device::{Load, Output, Stats, observe, pick_output};
use crate::media::Media;
use crate::plan::{KernelCache, Plan, compile};
use crate::processor::{Cmd, Control, Processor};
use moody_dsp::resample::Quality;
use moody_model::{CompositionId, Project};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something `tick` noticed.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A stream is running on this device.
    Opened { device: String, rate: u32, channels: u16 },
    /// The device or its rate changed, or the stream died; the engine is reopening.
    Changed,
    /// Opening failed; the engine keeps trying once a second.
    Failed(String),
}

struct Doc {
    project: Project,
    composition: CompositionId,
    media: Media,
}

pub struct Engine {
    host: cpal::Host,
    control: Control,
    /// The processor while no stream is running; otherwise the stream has it.
    parked: Option<Processor>,
    output: Option<Output>,
    stats: Arc<Stats>,
    doc: Option<Doc>,
    kernels: KernelCache,
    want_rate: Option<u32>,
    buffer: Option<u32>,
    seen: (String, u32),
    last_poll: Instant,
    retry_at: Option<Instant>,
    /// Whether a stream is wanted: set by `open`, cleared by `close`.
    wanted: bool,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// An engine with no device open yet. Commands sent now take effect once `open` succeeds.
    pub fn new() -> Self {
        let (processor, control) = Processor::new(Arc::new(Plan::empty(48_000.0)));
        Self {
            host: cpal::default_host(),
            control,
            parked: Some(processor),
            output: None,
            stats: Arc::new(Stats::default()),
            doc: None,
            kernels: KernelCache::default(),
            want_rate: None,
            buffer: None,
            seen: (String::new(), 0),
            last_poll: Instant::now(),
            retry_at: None,
            wanted: false,
        }
    }

    fn compile(&mut self, rate: f64) -> Arc<Plan> {
        Arc::new(match &self.doc {
            Some(doc) => compile(&doc.project, doc.composition, &doc.media, rate, Quality::Realtime, &mut self.kernels),
            None => Plan::empty(rate),
        })
    }

    /// Opens the default output device and starts the stream.
    pub fn open(&mut self) -> Result<Event, Error> {
        self.shut();
        self.wanted = true;
        let (device, config) = pick_output(&self.host, self.want_rate, self.buffer)?;
        let plan = self.compile(config.sample_rate as f64);
        let Some(mut processor) = self.parked.take() else {
            return Err(Error("the processor did not come back from the audio thread".into()));
        };
        processor.reconfigure(plan);
        processor.prime();
        self.stats.reset();
        match Output::start(&device, config, processor, self.stats.clone()) {
            Ok(output) => {
                let event = Event::Opened { device: output.name.clone(), rate: output.rate, channels: output.channels };
                self.output = Some(output);
                self.seen = observe(&self.host);
                self.retry_at = None;
                Ok(event)
            }
            Err((processor, e)) => {
                self.parked = processor;
                Err(e)
            }
        }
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
    }

    /// Housekeeping: call it a few times a second or more. Frees what the audio thread
    /// has retired and follows device changes.
    pub fn tick(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        self.control.collect_garbage();
        if let Some(at) = self.retry_at {
            if Instant::now() >= at {
                // Whatever rate was asked for belonged to the device that went away.
                self.want_rate = None;
                match self.open() {
                    Ok(event) => events.push(event),
                    Err(e) => {
                        self.retry_at = Some(Instant::now() + Duration::from_secs(1));
                        events.push(Event::Failed(e.to_string()));
                    }
                }
            }
        } else if self.output.is_some() && self.last_poll.elapsed() > Duration::from_millis(500) {
            self.last_poll = Instant::now();
            if self.stats.lost() || observe(&self.host) != self.seen {
                self.shut();
                self.retry_at = Some(Instant::now());
                events.push(Event::Changed);
            }
        } else if self.output.is_none() && self.wanted {
            // An open that failed: keep trying.
            self.retry_at = Some(Instant::now() + Duration::from_secs(1));
        }
        events
    }

    /// Makes this state of the project what plays. Call it after every change to the
    /// document; playback continues across the swap.
    pub fn set_project(&mut self, project: &Project, composition: CompositionId, media: &Media) {
        self.doc = Some(Doc { project: project.clone(), composition, media: media.clone() });
        if let Some(rate) = self.rate() {
            let plan = self.compile(rate as f64);
            self.control.send(Cmd::Plan(plan));
        }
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

    /// Left and right output peak since the last call.
    pub fn take_peak(&self) -> [f32; 2] {
        self.control.shared.take_peak()
    }

    /// The rate of the running stream.
    pub fn rate(&self) -> Option<u32> {
        self.output.as_ref().map(|o| o.rate)
    }

    pub fn device(&self) -> Option<&str> {
        self.output.as_ref().map(|o| o.name.as_str())
    }

    /// How hard the audio callback is working, since the stream started.
    pub fn load(&self) -> Load {
        self.stats.load(self.rate().unwrap_or(0))
    }
}
