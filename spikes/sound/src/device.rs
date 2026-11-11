//! The audio device: an output stream that owns the processor while it runs, an input
//! stream that records, and the timestamp bookkeeping that places a recording on the timeline.

use crate::engine::Processor;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::error::Error;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

type Res<T> = Result<T, Box<dyn Error>>;

/// Counters written by the audio callbacks.
#[derive(Default)]
pub struct Stats {
    pub calls: AtomicU64,
    pub frames: AtomicU64,
    pub busy_ns: AtomicU64,
    pub max_ns: AtomicU64,
    pub max_frames: AtomicU32,
    pub errors: AtomicU32,
    pub lost: AtomicBool,
}

impl Stats {
    pub fn reset(&self) {
        for a in [&self.calls, &self.frames, &self.busy_ns, &self.max_ns] {
            a.store(0, Relaxed);
        }
        self.max_frames.store(0, Relaxed);
    }

    pub fn report(&self, rate: u32) -> String {
        let calls = self.calls.load(Relaxed).max(1);
        let frames = self.frames.load(Relaxed);
        let audio_ns = frames as f64 / rate as f64 * 1e9;
        let max_frames = self.max_frames.load(Relaxed);
        format!(
            "{} callbacks, largest buffer {} frames ({:.1} ms); engine load {:.1}% avg, worst callback {:.2} ms; {} stream errors",
            self.calls.load(Relaxed),
            max_frames,
            max_frames as f64 / rate as f64 * 1e3,
            self.busy_ns.load(Relaxed) as f64 / audio_ns.max(1.0) * 100.0,
            self.max_ns.load(Relaxed) as f64 / 1e6,
            self.errors.load(Relaxed),
        ) + &format!(" (avg {:.0} µs per callback)", self.busy_ns.load(Relaxed) as f64 / calls as f64 / 1e3)
    }
}

/// "The first frame of this output buffer is transport position `pos` and will be heard at
/// `playback_ns`." Sent from the output callback so recordings can be placed.
#[derive(Clone, Copy)]
pub struct SyncPoint {
    pub playback_ns: u64,
    pub pos: f64,
    pub playing: bool,
    /// Callback → playback, as the driver reports it.
    pub out_latency_ns: u64,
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

pub fn pick_output(host: &cpal::Host, want_rate: Option<u32>, buffer: Option<u32>) -> Res<(cpal::Device, cpal::StreamConfig)> {
    let device = host.default_output_device().ok_or("no output device")?;
    let default = device.default_output_config()?;
    if default.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!("the spike only handles f32 devices, this one is {}", default.sample_format()).into());
    }
    let mut config = default.config();
    if let Some(frames) = buffer {
        config.buffer_size = cpal::BufferSize::Fixed(frames);
    }
    if let Some(rate) = want_rate {
        let supported = device
            .supported_output_configs()?
            .any(|r| r.channels() == config.channels && r.sample_format() == cpal::SampleFormat::F32 && r.contains_rate(rate));
        if !supported {
            return Err(format!("the output device does not offer {rate} Hz").into());
        }
        config.sample_rate = rate;
    }
    Ok((device, config))
}

pub fn device_name(device: &cpal::Device) -> String {
    device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "?".into())
}

pub struct Output {
    stream: cpal::Stream,
    home: mpsc::Receiver<Processor>,
    pub rate: u32,
    pub channels: u16,
    pub name: String,
    pub id: String,
}

impl Output {
    /// Starts the stream. The processor lives in the callback until `close`. If the
    /// stream cannot be built the processor comes back in the error.
    pub fn start(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        processor: Processor,
        mut sync: rtrb::Producer<SyncPoint>,
        stats: Arc<Stats>,
    ) -> Result<Self, (Option<Processor>, Box<dyn Error>)> {
        let (home_tx, home) = mpsc::channel();
        let mut owned = Returner { processor: Some(processor), home: home_tx };
        let channels = config.channels as usize;
        let cb_stats = stats.clone();
        let data = move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
            let started = Instant::now();
            let p = owned.processor.as_mut().unwrap();
            let ts = info.timestamp();
            let _ = sync.push(SyncPoint {
                playback_ns: ts.playback.as_nanos() as u64,
                pos: p.pos(),
                playing: p.playing(),
                out_latency_ns: ts.playback.duration_since(ts.callback).as_nanos() as u64,
            });
            p.process(out, channels);
            let ns = started.elapsed().as_nanos() as u64;
            let frames = (out.len() / channels) as u64;
            cb_stats.calls.fetch_add(1, Relaxed);
            cb_stats.frames.fetch_add(frames, Relaxed);
            cb_stats.busy_ns.fetch_add(ns, Relaxed);
            cb_stats.max_ns.fetch_max(ns, Relaxed);
            cb_stats.max_frames.fetch_max(frames as u32, Relaxed);
        };
        let err_stats = stats.clone();
        let on_error = move |e: cpal::Error| {
            err_stats.errors.fetch_add(1, Relaxed);
            eprintln!("output stream: {e} at callback {}", err_stats.calls.load(Relaxed));
            // Anything but an xrun means the stream is gone or about to be.
            if e.kind() != cpal::ErrorKind::Xrun {
                err_stats.lost.store(true, Relaxed);
            }
        };
        let built = device.build_output_stream(config, data, on_error, None).and_then(|s| s.play().map(|_| s));
        match built {
            Ok(stream) => Ok(Self {
                stream,
                home,
                rate: config.sample_rate,
                channels: config.channels,
                name: device_name(device),
                id: device.id().map(|i| i.to_string()).unwrap_or_default(),
            }),
            Err(e) => Err((home.recv_timeout(Duration::from_secs(2)).ok(), e.into())),
        }
    }

    /// Stops the stream and returns the processor to the caller.
    pub fn close(self) -> Option<Processor> {
        drop(self.stream);
        self.home.recv_timeout(Duration::from_secs(2)).ok()
    }
}

/// Records channel 1 of the default input. Samples and per-callback capture times cross
/// to the main thread through lock-free rings; `pump` drains them.
pub struct Recorder {
    _stream: cpal::Stream,
    audio: rtrb::Consumer<f32>,
    meta: rtrb::Consumer<(u64, u32, u64)>,
    pub rate: u32,
    pub name: String,
    pub samples: Vec<f32>,
    /// (capture time of the chunk's first frame, index of that frame in `samples`)
    pub chunks: Vec<(u64, u64)>,
    in_latency_ns: u64,
    /// Frames in the most recent input callback.
    pub chunk_frames: u32,
    pub dropped: Arc<AtomicU32>,
}

impl Recorder {
    /// `channel` is the input channel to record, counted from 0.
    pub fn start(host: &cpal::Host, channel: usize, buffer: Option<u32>) -> Res<Self> {
        let device = host.default_input_device().ok_or("no input device")?;
        let default = device.default_input_config()?;
        if default.sample_format() != cpal::SampleFormat::F32 {
            return Err("the spike only handles f32 input devices".into());
        }
        let mut config = default.config();
        if let Some(frames) = buffer {
            config.buffer_size = cpal::BufferSize::Fixed(frames);
        }
        let channels = config.channels as usize;
        if channel >= channels {
            return Err(format!("\"{}\" has {} input channels; there is no channel {}", device_name(&device), channels, channel + 1).into());
        }
        let (mut audio_tx, audio) = rtrb::RingBuffer::new(config.sample_rate as usize * 4);
        let (mut meta_tx, meta) = rtrb::RingBuffer::new(4096);
        let dropped = Arc::new(AtomicU32::new(0));
        let cb_dropped = dropped.clone();
        let data = move |input: &[f32], info: &cpal::InputCallbackInfo| {
            let frames = input.len() / channels;
            if audio_tx.slots() < frames || meta_tx.is_full() {
                cb_dropped.fetch_add(1, Relaxed);
                return;
            }
            let ts = info.timestamp();
            let _ = meta_tx.push((ts.capture.as_nanos() as u64, frames as u32, ts.callback.duration_since(ts.capture).as_nanos() as u64));
            for frame in input.chunks_exact(channels) {
                let _ = audio_tx.push(frame[channel]);
            }
        };
        let stream = device.build_input_stream(config, data, |e: cpal::Error| eprintln!("input: {e}"), None)?;
        stream.play()?;
        Ok(Self {
            _stream: stream,
            audio,
            meta,
            rate: config.sample_rate,
            name: format!("{} ch {} of {}", device_name(&device), channel + 1, channels),
            samples: Vec::new(),
            chunks: Vec::new(),
            in_latency_ns: 0,
            chunk_frames: 0,
            dropped,
        })
    }

    pub fn pump(&mut self) {
        while let Ok((capture_ns, frames, latency_ns)) = self.meta.pop() {
            self.chunks.push((capture_ns, self.samples.len() as u64));
            self.in_latency_ns = latency_ns;
            self.chunk_frames = frames;
            let mut got = 0;
            let waiting_since = Instant::now();
            while got < frames && waiting_since.elapsed() < Duration::from_millis(50) {
                if let Ok(s) = self.audio.pop() {
                    self.samples.push(s);
                    got += 1;
                }
            }
        }
    }

    /// Capture → callback, as the driver reports it.
    pub fn in_latency_ns(&self) -> u64 {
        self.in_latency_ns
    }

    /// Where on the timeline the first recorded sample belongs: for each input chunk, find
    /// what the transport position was at its capture time (from the output's sync points)
    /// and step back to sample 0; take the median over all chunks.
    pub fn placement(&self, syncs: &[SyncPoint]) -> Option<f64> {
        let playing: Vec<&SyncPoint> = syncs.iter().filter(|s| s.playing).collect();
        if playing.is_empty() {
            return None;
        }
        let mut estimates: Vec<f64> = self
            .chunks
            .iter()
            .map(|&(capture_ns, index)| {
                let k = playing.partition_point(|s| s.playback_ns < capture_ns).min(playing.len() - 1);
                let s = playing[k];
                let pos_at_capture = s.pos + (capture_ns as f64 - s.playback_ns as f64) / 1e9;
                pos_at_capture - index as f64 / self.rate as f64
            })
            .collect();
        estimates.sort_by(|a, b| a.total_cmp(b));
        estimates.get(estimates.len() / 2).copied()
    }
}

/// How far `recorded` lags `reference` (both mono at `rate`), searched within ±`window`
/// seconds. Returns (lag in samples, with sub-sample interpolation; peak-to-next ratio as a
/// confidence figure). Only the non-silent reference samples are multiplied, which keeps it
/// cheap for sparse click references.
pub fn lag(reference: &[f32], recorded: &[f32], rate: u32, window: f64) -> (f64, f64) {
    let active: Vec<(usize, f32)> = reference.iter().copied().enumerate().filter(|(_, v)| v.abs() > 1e-4).collect();
    let max = (window * rate as f64) as isize;
    let corr: Vec<f64> = (-max..=max)
        .map(|lag| {
            active
                .iter()
                .map(|&(i, v)| {
                    let j = i as isize + lag;
                    if j >= 0 && (j as usize) < recorded.len() { (v * recorded[j as usize]) as f64 } else { 0.0 }
                })
                .sum()
        })
        .collect();
    let best = (0..corr.len()).max_by(|&a, &b| corr[a].abs().total_cmp(&corr[b].abs())).unwrap_or(0);
    let peak = corr[best].abs();
    let guard = (rate / 1000) as usize;
    let next = corr.iter().enumerate().filter(|(i, _)| i.abs_diff(best) > guard).map(|(_, v)| v.abs()).fold(1e-12, f64::max);
    let mut frac = 0.0;
    if best > 0 && best + 1 < corr.len() {
        let (a, b, c) = (corr[best - 1].abs(), peak, corr[best + 1].abs());
        let denom = a - 2.0 * b + c;
        if denom.abs() > 1e-12 {
            frac = 0.5 * (a - c) / denom;
        }
    }
    (best as f64 - max as f64 + frac, peak / next)
}
