//! Real recording and the metronome, as plain functions on buffers, so that all of it but
//! the devices can be tested. The devices are in `play.rs`.
//!
//! A recording is placed by the clocks of the two streams: cpal stamps each output buffer
//! with when it will be heard and each input buffer with when it was captured, on the same
//! host clock. What was captured at the instant project time `p` was heard was played to
//! `p`, so the first sample lies at `p + (capture - playback)`. That takes both latencies
//! as cpal reports them (on macOS: the buffer, the device's latency and its safety offset).

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

/// Seconds that takes are moved earlier on top of what the clocks say: the one place to
/// correct a constant that cpal does not report (an interface's converters, Bluetooth).
pub const EXTRA_LATENCY: f64 = 0.0;
/// Peaks per second of the recording that runs, for drawing it.
pub const LIVE_PEAKS: f64 = 100.0;
/// How long a tick of the metronome lasts, seconds.
pub const TICK: f64 = 0.03;
/// Within this much after a bar line, `[` while playing counts from that line, so that
/// repeated steps back walk back instead of landing on the same line (as in the application).
pub const GRACE: f64 = 0.3;

/// Linear interpolation from one rate to another, chunk by chunk, as if the chunks were
/// one signal.
#[derive(Clone, Debug)]
pub struct Resampler {
    /// Input samples per output sample.
    step: f64,
    /// Where the next output sample is, in the chunk to come; -1 is the last of the one before.
    pos: f64,
    last: f32,
}

impl Resampler {
    pub fn new(from: f64, to: f64) -> Self {
        Self { step: from / to, pos: 0.0, last: 0.0 }
    }

    pub fn feed(&mut self, x: &[f32], out: &mut Vec<f32>) {
        let n = x.len();
        if n == 0 {
            return;
        }
        while self.pos.floor() as i64 + 1 < n as i64 {
            let i = self.pos.floor() as i64;
            let a = if i < 0 { self.last } else { x[i as usize] };
            let b = x[(i + 1) as usize];
            out.push(a + (b - a) * (self.pos - i as f64) as f32);
            self.pos += self.step;
        }
        self.pos -= n as f64;
        self.last = x[n - 1];
    }
}

/// The first channel of interleaved frames: a guitar or a microphone on input 1.
pub fn first_channel(interleaved: &[f32], channels: usize, out: &mut Vec<f32>) {
    out.extend(interleaved.iter().step_by(channels.max(1)));
}

/// Project time of the first sample of a recording. `capture`: when the first sample was
/// captured, nanoseconds; `anchor`: when the output played the project time it names. With
/// either missing (no output device), the recording is taken to start where it was started.
pub fn place(capture: Option<u128>, anchor: Option<(u128, f64)>, started: f64) -> f64 {
    match (capture, anchor) {
        (Some(c), Some((played, at))) => at + (c as f64 - played as f64) / 1e9 - EXTRA_LATENCY,
        _ => started - EXTRA_LATENCY,
    }
}

/// The recording as a source on the project's timeline (sample 0 at time 0), as the
/// simulated ones are: silence before where it starts, its start cut if that is before 0.
pub fn on_timeline(samples: &[f32], rate: f64, first: f64) -> Vec<f32> {
    let lead = (first * rate).round() as i64;
    if lead >= 0 {
        let mut out = vec![0.0; lead as usize];
        out.extend_from_slice(samples);
        out
    } else {
        samples.get((-lead) as usize..).unwrap_or_default().to_vec()
    }
}

/// Nothing but zeros: what macOS delivers to a terminal without microphone permission.
pub fn is_silent(samples: &[f32]) -> bool {
    samples.iter().all(|s| *s == 0.0)
}

/// `[` and `]`: the playhead `bars` bars on, from bar lines `bar` apart starting at
/// `origin`. From inside a bar a step back lands on its start, a step on on the next line.
pub fn step_bars(t: f64, bars: i32, bar: f64, origin: f64, grace: f64) -> f64 {
    let at = |t: f64| (t - origin) / bar;
    let snapped = if bars < 0 { (at(t - grace) - 1e-9).ceil() } else { (at(t) + 1e-9).floor() };
    (origin + (snapped + bars as f64) * bar).max(0.0)
}

/// Adds the metronome from project time `t0` on into `out`, one value per frame at `rate`:
/// a tick on every beat, higher and louder on the first beat of a bar.
pub fn click_into(out: &mut [f32], rate: f64, t0: f64, beat: f64, per_bar: usize, origin: f64) {
    for (n, o) in out.iter_mut().enumerate() {
        let t = t0 + n as f64 / rate - origin;
        let k = (t / beat).floor();
        let ph = t - k * beat;
        if ph >= TICK {
            continue;
        }
        let accent = (k as i64).rem_euclid(per_bar.max(1) as i64) == 0;
        let (pitch, level) = if accent { (1760.0, 0.5) } else { (1320.0, 0.3) };
        let env = (1.0 - ph / TICK).powi(2);
        *o += (level * env * (ph * pitch * std::f64::consts::TAU).sin()) as f32;
    }
}

/// Where a recording is written as it is made: `<dir>/<seconds since 1970>-<track>-<n>.wav`.
pub fn wav_path(dir: &Path, track: &str, n: usize) -> PathBuf {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let name: String = track.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    dir.join(format!("{secs}-{name}-{n}.wav"))
}

/// The recording that runs: the input as it comes, at the project's rate for the bank,
/// and at the device's own rate in a WAV file, so that a crash does not lose the take.
pub struct Take {
    pub rate: f64,
    resampler: Resampler,
    pub samples: Vec<f32>,
    /// Min and max per `1 / LIVE_PEAKS` seconds, for drawing.
    pub peaks: Vec<(f32, f32)>,
    wav: Option<hound::WavWriter<BufWriter<File>>>,
    pub path: Option<PathBuf>,
    /// Why the file could not be written, if it could not.
    pub error: Option<String>,
}

impl Take {
    pub fn new(device_rate: f64, rate: f64, path: Option<PathBuf>) -> Self {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: device_rate.round() as u32,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let opened = path.as_ref().map(|p| {
            p.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(|e| e.to_string())?;
            hound::WavWriter::create(p, spec).map_err(|e| e.to_string())
        });
        let (wav, error) = match opened {
            Some(Ok(w)) => (Some(w), None),
            Some(Err(e)) => (None, Some(e)),
            None => (None, None),
        };
        Self { rate, resampler: Resampler::new(device_rate, rate), samples: Vec::new(), peaks: Vec::new(), wav, path, error }
    }

    /// Mono samples at the device's rate.
    pub fn feed(&mut self, chunk: &[f32]) {
        self.resampler.feed(chunk, &mut self.samples);
        if let Some(w) = &mut self.wav {
            // Flushed every chunk: the header then always says how long the file is.
            let wrote = chunk.iter().try_for_each(|s| w.write_sample(*s)).and_then(|_| w.flush());
            if let Err(e) = wrote {
                self.error = Some(e.to_string());
                self.wav = None;
            }
        }
        let per = (self.rate / LIVE_PEAKS).max(1.0) as usize;
        while (self.peaks.len() + 1) * per <= self.samples.len() {
            let a = self.peaks.len() * per;
            let peak = self.samples[a..a + per].iter().fold((0.0f32, 0.0f32), |(lo, hi), s| (lo.min(*s), hi.max(*s)));
            self.peaks.push(peak);
        }
    }

    /// The samples at the project's rate; the file is closed.
    pub fn finish(mut self) -> (Vec<f32>, Option<PathBuf>, Option<String>) {
        if let Some(w) = self.wav.take()
            && let Err(e) = w.finalize()
        {
            self.error = Some(e.to_string());
        }
        (self.samples, self.path, self.error)
    }
}
