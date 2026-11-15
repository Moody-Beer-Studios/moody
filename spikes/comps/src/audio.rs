//! The audio of the spike: sources (synthetic, or the owner's WAV files), their peaks for
//! drawing, and the mixer, which plays `Span`s and knows nothing else about the model.
//!
//! Stretch here is a linear-interpolating resampler: pitch follows speed, like tape. It is
//! there to hear where things land, not how the application's stretch sounds.

use crate::model::Span;
use std::path::Path;

/// Peaks per second at the finest level.
const PEAK_RATE: f64 = 1000.0;
pub const BEAT: f64 = 0.5;
pub const BAR: f64 = 2.0;
/// The rate of the synthetic takes, and of a real recording in the bank.
pub const RATE: f64 = 48_000.0;

#[derive(Clone)]
pub struct Source {
    pub name: String,
    pub rate: f64,
    pub samples: Vec<f32>,
    /// Min/max pyramid; level n has `PEAK_RATE / 2^n` peaks per second.
    mips: Vec<Vec<(f32, f32)>>,
}

impl Source {
    pub fn new(name: &str, rate: f64, samples: Vec<f32>) -> Self {
        let per = (rate / PEAK_RATE).max(1.0);
        let n = (samples.len() as f64 / per).ceil() as usize;
        let base: Vec<(f32, f32)> = (0..n)
            .map(|i| {
                let a = (i as f64 * per) as usize;
                let b = (((i + 1) as f64 * per) as usize).max(a + 1).min(samples.len());
                samples[a..b].iter().fold((0.0f32, 0.0f32), |(lo, hi), s| (lo.min(*s), hi.max(*s)))
            })
            .collect();
        let mut mips = vec![base];
        while mips.last().unwrap().len() > 8 {
            let next = mips
                .last()
                .unwrap()
                .chunks(2)
                .map(|c| (c.iter().map(|p| p.0).fold(0.0, f32::min), c.iter().map(|p| p.1).fold(0.0, f32::max)))
                .collect();
            mips.push(next);
        }
        Self { name: name.to_string(), rate, samples, mips }
    }

    pub fn len(&self) -> f64 {
        self.samples.len() as f64 / self.rate
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Min and max between two source times, from the coarsest level that resolves them.
    pub fn range(&self, t0: f64, t1: f64) -> (f32, f32) {
        let (t0, t1) = (t0.min(t1), t0.max(t1));
        if t1 < 0.0 || t0 > self.len() || self.mips[0].is_empty() {
            return (0.0, 0.0);
        }
        let t0 = t0.max(0.0);
        let per_col = (t1 - t0).max(1e-9) * PEAK_RATE;
        let level = (per_col.log2().floor().max(0.0) as usize).min(self.mips.len() - 1);
        let rate = PEAK_RATE / (1u64 << level) as f64;
        let m = &self.mips[level];
        let i0 = ((t0 * rate) as usize).min(m.len() - 1);
        let i1 = ((t1 * rate) as usize).min(m.len() - 1).max(i0);
        m[i0..=i1].iter().fold((0.0f32, 0.0f32), |(lo, hi), p| (lo.min(p.0), hi.max(p.1)))
    }

    /// The source at `t` seconds, between samples by a straight line; silence outside.
    pub fn at(&self, t: f64) -> f32 {
        let p = t * self.rate;
        if p < 0.0 {
            return 0.0;
        }
        let i = p as usize;
        let Some(a) = self.samples.get(i) else { return 0.0 };
        let b = self.samples.get(i + 1).copied().unwrap_or(0.0);
        let f = (p - i as f64) as f32;
        a + (b - a) * f
    }
}

/// Cloned (samples and all) when a recording lands: the player keeps the old one until
/// it is handed the new.
#[derive(Clone)]
pub struct Bank {
    pub sources: Vec<Source>,
}

impl Bank {
    pub fn lens(&self) -> Vec<f64> {
        self.sources.iter().map(Source::len).collect()
    }

    pub fn add(&mut self, source: Source) -> usize {
        self.sources.push(source);
        self.sources.len() - 1
    }

    /// Eight synthetic takes of the same two-bar idea at 120 bpm, each with a rhythm, a
    /// shape and a pitch of its own, so that the take that plays can be seen and heard.
    pub fn synthetic(secs: f64) -> Self {
        Self { sources: (0..8).map(|k| synth(k, secs)).collect() }
    }

    /// Eight sung takes of one verse: every two bars a line of five words, a word being a
    /// burst of tone with silence around it, so that words can be seen, cut between, moved
    /// and levelled. The takes differ in pitch and a little in timing, word by word.
    pub fn vocal(secs: f64) -> Self {
        Self { sources: (0..8).map(|k| sung(k, secs)).collect() }
    }

    /// Every WAV file of a folder, by name. Mixed to mono, kept at its own rate.
    pub fn from_folder(dir: &Path) -> Result<Self, String> {
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav")))
            .collect();
        paths.sort();
        let mut sources = Vec::new();
        for path in paths {
            let mut reader = hound::WavReader::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let spec = reader.spec();
            let flat: Vec<f32> = match spec.sample_format {
                hound::SampleFormat::Float => reader.samples::<f32>().filter_map(Result::ok).collect(),
                hound::SampleFormat::Int => {
                    let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
                    reader.samples::<i32>().filter_map(Result::ok).map(|s| s as f32 * scale).collect()
                }
            };
            let ch = spec.channels.max(1) as usize;
            let mono: Vec<f32> = flat.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect();
            let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if !mono.is_empty() {
                sources.push(Source::new(&name, spec.sample_rate as f64, mono));
            }
        }
        if sources.is_empty() {
            return Err(format!("{}: no WAV files", dir.display()));
        }
        Ok(Self { sources })
    }
}

fn synth(kind: usize, secs: f64) -> Source {
    // A minor pentatonic, one note per take.
    let pitch = [220.0, 261.63, 293.66, 329.63, 392.0, 440.0, 523.25, 587.33][kind % 8];
    let n = (secs * RATE) as usize;
    let mut seed = (kind as u64 + 3).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut noise = move || {
        seed ^= seed >> 12;
        seed ^= seed << 25;
        seed ^= seed >> 27;
        (seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 23) as f32 - 1.0
    };
    let samples = (0..n)
        .map(|i| {
            let t = i as f64 / RATE;
            let beat = (t / BEAT) as usize;
            let ph = ((t / BEAT) % 1.0) as f32;
            let ph2 = ((t / (BEAT / 2.0)) % 1.0) as f32;
            let bar = ((t / BAR) % 1.0) as f32;
            // The loudness over time is what tells the takes apart in a waveform.
            let a = match kind % 8 {
                0 => (-ph * 6.0).exp(),
                1 => 0.75 * (-ph2 * 5.0).exp(),
                2 => 0.15 + 0.7 * (bar * std::f32::consts::PI).sin().powi(2),
                3 => {
                    if beat % 2 == 1 {
                        0.9 * (-ph * 3.0).exp()
                    } else {
                        0.05
                    }
                }
                4 => 0.8 * (1.0 - ph).powi(3) * if beat % 4 == 3 { 0.2 } else { 1.0 },
                5 => 0.3 + 0.5 * ph,
                6 => {
                    if ((t / (BEAT / 2.0)) as usize).is_multiple_of(3) {
                        0.85 * (-ph2 * 4.0).exp()
                    } else {
                        0.04
                    }
                }
                _ => 0.5 * (1.0 - bar),
            };
            let w = (t * pitch * std::f64::consts::TAU).sin() as f32;
            let w2 = (t * pitch * 2.0 * std::f64::consts::TAU).sin() as f32;
            a * (0.75 * w + 0.2 * w2 + 0.05 * noise()) * 0.7
        })
        .collect();
    Source::new(&format!("synth {}", kind + 1), RATE, samples)
}

/// When word `n` of a line (of five) starts and how long it is, in seconds from the line.
pub const WORDS: [(f64, f64); 5] = [(0.1, 0.5), (0.8, 0.45), (1.5, 0.6), (2.35, 0.4), (3.0, 0.7)];

fn sung(kind: usize, secs: f64) -> Source {
    let pitch = [196.0, 220.0, 246.94, 261.63, 293.66, 329.63, 174.61, 207.65][kind % 8];
    let n = (secs * RATE) as usize;
    let line = 2.0 * BAR;
    let samples = (0..n)
        .map(|i| {
            let t = i as f64 / RATE;
            let (in_line, nth) = (t % line, (t / line) as usize);
            let mut a = 0.0f64;
            for (w, (at, len)) in WORDS.iter().enumerate() {
                // A singer is never twice in the same place: up to 40 ms either way.
                let late = (((kind * 7 + w * 3 + nth * 5) % 9) as f64 - 4.0) * 0.01;
                let x = (in_line - at - late) / len;
                if (0.0..1.0).contains(&x) {
                    a = (x * 14.0).min(1.0) * ((1.0 - x) * 5.0).min(1.0) * (0.55 + 0.25 * ((w + kind) % 3) as f64);
                }
            }
            let vibrato = 1.0 + 0.004 * (t * 5.5 * std::f64::consts::TAU).sin();
            let w = (t * pitch * vibrato * std::f64::consts::TAU).sin() + 0.3 * (t * pitch * 2.0 * std::f64::consts::TAU).sin();
            (a * w * 0.6) as f32
        })
        .collect();
    Source::new(&format!("vocal {}", kind + 1), RATE, samples)
}

/// Adds what `spans` play from `t0` on into `out`, one value per frame at `rate`.
pub fn render_into(spans: &[Span], bank: &Bank, rate: f64, t0: f64, out: &mut [f32]) {
    let t1 = t0 + out.len() as f64 / rate;
    for s in spans {
        if s.out_end <= t0 || s.out_start >= t1 {
            continue;
        }
        let Some(src) = bank.sources.get(s.source) else { continue };
        // The frames whose time lies in [out_start, out_end).
        let a = (((s.out_start - t0) * rate).ceil().max(0.0)) as usize;
        let b = ((((s.out_end - t0) * rate).ceil()).max(0.0) as usize).min(out.len());
        for (n, o) in out.iter_mut().enumerate().take(b).skip(a) {
            let t = t0 + n as f64 / rate;
            *o += src.at(s.src_at(t)) * s.amp(t);
        }
    }
}

pub fn render(spans: &[Span], bank: &Bank, rate: f64, t0: f64, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0; frames];
    render_into(spans, bank, rate, t0, &mut out);
    out
}
