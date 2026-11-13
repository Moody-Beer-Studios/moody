//! The output device: a stream that owns the processor while it runs and hands it back
//! when it stops.

use crate::Error;
use crate::processor::Processor;
use crate::recorder::{Feed, Recorder};
use assert_no_alloc::assert_no_alloc;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Counters written by the audio callback.
#[derive(Default)]
pub struct Stats {
    calls: AtomicU64,
    frames: AtomicU64,
    busy_ns: AtomicU64,
    max_ns: AtomicU64,
    max_frames: AtomicU32,
    xruns: AtomicU32,
    lost: AtomicBool,
}

/// A reading of the counters since the stream started.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Load {
    pub callbacks: u64,
    /// The largest buffer the device asked for, in frames.
    pub buffer: u32,
    /// Share of real time spent in the callback, 0 to 1.
    pub average: f64,
    /// The slowest callback, seconds.
    pub worst: f64,
    pub xruns: u32,
}

impl Stats {
    pub(crate) fn reset(&self) {
        for a in [&self.calls, &self.frames, &self.busy_ns, &self.max_ns] {
            a.store(0, Relaxed);
        }
        self.max_frames.store(0, Relaxed);
        self.xruns.store(0, Relaxed);
        self.lost.store(false, Relaxed);
    }

    pub(crate) fn lost(&self) -> bool {
        self.lost.load(Relaxed)
    }

    /// What a device error does: the stream is gone.
    pub(crate) fn lose(&self) {
        self.lost.store(true, Relaxed);
    }

    /// Counts one callback of `frames` that took `ns`.
    pub(crate) fn count(&self, frames: u64, ns: u64) {
        self.calls.fetch_add(1, Relaxed);
        self.frames.fetch_add(frames, Relaxed);
        self.busy_ns.fetch_add(ns, Relaxed);
        self.max_ns.fetch_max(ns, Relaxed);
        self.max_frames.fetch_max(frames as u32, Relaxed);
    }

    pub fn load(&self, rate: u32) -> Load {
        let audio_ns = self.frames.load(Relaxed) as f64 / rate.max(1) as f64 * 1e9;
        Load {
            callbacks: self.calls.load(Relaxed),
            buffer: self.max_frames.load(Relaxed),
            average: self.busy_ns.load(Relaxed) as f64 / audio_ns.max(1.0),
            worst: self.max_ns.load(Relaxed) as f64 / 1e9,
            xruns: self.xruns.load(Relaxed),
        }
    }
}

/// How long a buffer of `frames` lasts. cpal's capture and playback times are the callback
/// time with one buffer and the device latency added; taking the buffer off again leaves
/// the latency, which does not change with the buffer size (see the M0 sound spike).
fn buffer_ns(frames: usize, rate: u32) -> u64 {
    frames as u64 * 1_000_000_000 / rate.max(1) as u64
}

/// Hands the processor back to the main thread when the stream that owned it is dropped.
struct Returner {
    processor: Option<Processor>,
    home: mpsc::Sender<Processor>,
}

impl Drop for Returner {
    fn drop(&mut self) {
        if let Some(p) = self.processor.take() {
            let _ = self.home.send(p);
        }
    }
}

/// The default output device with its current settings, or with `want_rate` and a
/// `buffer` size in frames when given.
pub(crate) fn pick_output(
    host: &cpal::Host,
    want_rate: Option<u32>,
    buffer: Option<u32>,
) -> Result<(cpal::Device, cpal::StreamConfig), Error> {
    let device = host.default_output_device().ok_or_else(|| Error("there is no output device".into()))?;
    let default = device.default_output_config().map_err(Error::from_display)?;
    if default.sample_format() != cpal::SampleFormat::F32 {
        return Err(Error(format!("only 32-bit float devices are supported so far; this one is {}", default.sample_format())));
    }
    let mut config = default.config();
    if let Some(frames) = buffer {
        config.buffer_size = cpal::BufferSize::Fixed(frames);
    }
    if let Some(rate) = want_rate {
        let supported = device
            .supported_output_configs()
            .map_err(Error::from_display)?
            .any(|r| r.channels() == config.channels && r.sample_format() == cpal::SampleFormat::F32 && r.contains_rate(rate));
        if !supported {
            return Err(Error(format!("the output device does not offer {rate} Hz")));
        }
        config.sample_rate = rate;
    }
    Ok((device, config))
}

/// The id and current rate of the default output, to notice changes made elsewhere.
pub(crate) fn observe(host: &cpal::Host) -> (String, u32) {
    match host.default_output_device() {
        Some(d) => {
            (d.id().map(|i| i.to_string()).unwrap_or_default(), d.default_output_config().map(|c| c.sample_rate()).unwrap_or(0))
        }
        None => (String::new(), 0),
    }
}

pub(crate) struct Output {
    stream: cpal::Stream,
    home: mpsc::Receiver<Processor>,
    pub rate: u32,
    pub channels: u16,
    pub name: String,
}

impl Output {
    /// Starts the stream. The processor lives in the callback until `close`. If the
    /// stream cannot be built the processor comes back with the error.
    #[allow(clippy::result_large_err)]
    pub fn start(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        processor: Processor,
        stats: Arc<Stats>,
    ) -> Result<Self, (Option<Processor>, Error)> {
        let (home_tx, home) = mpsc::channel();
        let mut owned = Returner { processor: Some(processor), home: home_tx };
        let channels = config.channels as usize;
        let cb_stats = stats.clone();
        let rate = config.sample_rate;
        let data = move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
            let started = Instant::now();
            if let Some(p) = owned.processor.as_mut() {
                let ts = info.timestamp();
                let ahead = ts.playback.duration_since(ts.callback).as_nanos() as u64;
                p.stamp(ts.callback.as_nanos() as u64, ahead.saturating_sub(buffer_ns(out.len() / channels, rate)));
                p.process(out, channels);
            }
            cb_stats.count((out.len() / channels) as u64, started.elapsed().as_nanos() as u64);
        };
        let on_error = move |e: cpal::Error| {
            if e.kind() == cpal::ErrorKind::Xrun {
                stats.xruns.fetch_add(1, Relaxed);
            } else {
                // Anything else means the stream is gone or about to be.
                stats.lose();
            }
        };
        let built = device.build_output_stream(config, data, on_error, None).and_then(|s| s.play().map(|_| s));
        match built {
            Ok(stream) => Ok(Self {
                stream,
                home,
                rate: config.sample_rate,
                channels: config.channels,
                name: device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "?".into()),
            }),
            Err(e) => Err((home.recv_timeout(Duration::from_secs(2)).ok(), Error::from_display(e))),
        }
    }

    /// Stops the stream and returns the processor to the caller.
    pub fn close(self) -> Option<Processor> {
        drop(self.stream);
        self.home.recv_timeout(Duration::from_secs(2)).ok()
    }
}

/// The default input device, feeding the recorder while it is open.
pub(crate) struct Input {
    _stream: cpal::Stream,
    lost: Arc<AtomicBool>,
    pub rate: u32,
    pub channels: u16,
    pub name: String,
}

impl Input {
    /// Starts the default input. `feed` makes the feed for its rate and channel count:
    /// the recorder's, tapped for monitoring as on the simulated device.
    pub fn start(host: &cpal::Host, recorder: &Recorder, feed: impl FnOnce(u32, u16) -> Feed) -> Result<Self, Error> {
        let device = host.default_input_device().ok_or_else(|| Error("there is no input device".into()))?;
        let default = device.default_input_config().map_err(Error::from_display)?;
        if default.sample_format() != cpal::SampleFormat::F32 {
            return Err(Error(format!(
                "only 32-bit float devices are supported so far; this one is {}",
                default.sample_format()
            )));
        }
        let config = default.config();
        let (rate, channels) = (config.sample_rate, config.channels);
        let mut feed = feed(rate, channels);
        let data = move |input: &[f32], info: &cpal::InputCallbackInfo| {
            let ts = info.timestamp();
            let behind = ts.callback.duration_since(ts.capture).as_nanos() as u64;
            let latency = behind.saturating_sub(buffer_ns(input.len() / channels as usize, rate));
            assert_no_alloc(|| feed.push(input, ts.callback.as_nanos() as u64, latency));
        };
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        let on_error = move |e: cpal::Error| {
            if e.kind() != cpal::ErrorKind::Xrun {
                flag.store(true, Relaxed);
            }
        };
        let built = device.build_input_stream(config, data, on_error, None).and_then(|s| s.play().map(|_| s));
        match built {
            Ok(stream) => Ok(Self {
                _stream: stream,
                lost,
                rate,
                channels,
                name: device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "?".into()),
            }),
            Err(e) => {
                recorder.close();
                Err(Error::from_display(e))
            }
        }
    }

    pub fn lost(&self) -> bool {
        self.lost.load(Relaxed)
    }
}
