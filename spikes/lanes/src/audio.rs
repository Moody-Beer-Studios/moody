//! The audio of the spike: synthetic sources, their peaks for drawing, and the mixer, which
//! plays `Span`s and knows nothing else about the model.
//!
//! Stretch here is a linear-interpolating resampler: pitch follows speed, like tape. It is
//! there to hear where things land, not how the application's stretch sounds.

use crate::model::Span;
use std::sync::Arc;

/// Peaks per second at the finest level.
const PEAK_RATE: f64 = 1000.0;
pub const BEAT: f64 = 0.5;
pub const BAR: f64 = 2.0;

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

/// The sources: every one is a whole performance on the project's own timeline, so a
/// recording made at some time shows the source from that same time on.
#[derive(Clone)]
pub struct Bank {
    pub sources: Vec<Arc<Source>>,
}

/// The sample rate of the synthetic sources and of a flatten: enough to see and to place.
pub const RATE: f64 = 24_000.0;
/// Guitar performances, vocal performances, and the double of the vocal.
pub const GUITARS: (usize, usize) = (0, 4);
pub const VOCALS: (usize, usize) = (4, 10);
pub const DOUBLE: usize = 10;
/// Bar 1 is at two seconds, so that a recording can start before it.
pub const SONG: f64 = BAR;
/// A vocal line is two bars of four words; these are where each starts and ends in it.
pub const WORDS: [(f64, f64); 4] = [(0.15, 0.85), (1.1, 1.8), (2.15, 2.8), (3.1, 3.75)];
/// What the singer gets wrong in every take, and the double has right: in the second line
/// of each verse (bars 3-4) the third word comes early and the fourth stops short.
pub const EARLY: f64 = 0.12;
pub const SHORT: f64 = 0.3;

impl Bank {
    pub fn lens(&self) -> Vec<f64> {
        self.sources.iter().map(|s| s.len()).collect()
    }

    pub fn synthetic(secs: f64) -> Self {
        let mut sources: Vec<Arc<Source>> = (GUITARS.0..GUITARS.1).map(|k| Arc::new(guitar(k, secs))).collect();
        sources.extend((0..VOCALS.1 - VOCALS.0).map(|k| Arc::new(vocal(Some(k), secs))));
        sources.push(Arc::new(vocal(None, secs)));
        Self { sources }
    }

    pub fn add(&mut self, source: Source) -> usize {
        self.sources.push(Arc::new(source));
        self.sources.len() - 1
    }
}

fn noise(seed: &mut u64) -> f32 {
    *seed ^= *seed >> 12;
    *seed ^= *seed << 25;
    *seed ^= *seed >> 27;
    (seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

/// A guitar part played through: each performance has a rhythm and a pitch of its own, so
/// that the one that plays can be seen and heard.
fn guitar(kind: usize, secs: f64) -> Source {
    let pitch = [220.0, 261.63, 329.63, 392.0][kind % 4];
    let mut seed = (kind as u64 + 3).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let samples = (0..(secs * RATE) as usize)
        .map(|i| {
            let t = i as f64 / RATE;
            let beat = (t / BEAT) as usize;
            let ph = ((t / BEAT) % 1.0) as f32;
            let ph2 = ((t / (BEAT / 2.0)) % 1.0) as f32;
            let a = match kind % 4 {
                0 => (-ph * 6.0).exp(),
                1 => 0.75 * (-ph2 * 5.0).exp(),
                2 => 0.8 * (1.0 - ph).powi(3) * if beat % 4 == 3 { 0.2 } else { 1.0 },
                _ => {
                    if beat % 2 == 1 {
                        0.9 * (-ph * 3.0).exp()
                    } else {
                        0.25 * (-ph2 * 5.0).exp()
                    }
                }
            };
            let w = (t * pitch * std::f64::consts::TAU).sin() as f32;
            let w2 = (t * pitch * 2.0 * std::f64::consts::TAU).sin() as f32;
            a * (0.75 * w + 0.2 * w2 + 0.05 * noise(&mut seed)) * 0.7
        })
        .collect();
    Source::new(&format!("guitar {}", kind + 1), RATE, samples)
}

/// Where word `w` of a line starts and ends in the line, as take `take` sang it (`None`:
/// the double, which is on the nominal times).
pub fn word(take: Option<usize>, line: usize, w: usize) -> (f64, f64) {
    let (mut a, mut b) = WORDS[w];
    if let Some(k) = take {
        // A few hundredths of timing of its own for every word of every take.
        let j = ((k * 31 + line * 17 + w * 7) % 5) as f64 * 0.01 - 0.02;
        a += j;
        b += j;
        if line % 4 == 1 && w == 2 {
            a -= EARLY;
            b -= EARLY;
        }
        if line % 4 == 1 && w == 3 {
            b -= SHORT;
        }
    }
    (a, b)
}

/// A sung verse, over and over: four lines of four words with silence between the words,
/// so that words can be seen, cut between and moved.
fn vocal(take: Option<usize>, secs: f64) -> Source {
    let kind = take.map_or(6, |k| k % 6);
    let base = [330.0, 392.0, 440.0, 494.0, 523.0, 294.0, 165.0][kind];
    let mut seed = (kind as u64 + 11).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let samples = (0..(secs * RATE) as usize)
        .map(|i| {
            let t = i as f64 / RATE;
            let hiss = 0.004 * noise(&mut seed);
            if t < SONG {
                return hiss;
            }
            let line = ((t - SONG) / (2.0 * BAR)) as usize;
            let at = (t - SONG) % (2.0 * BAR);
            let Some(w) = (0..4).find(|w| {
                let (a, b) = word(take, line, *w);
                at >= a && at < b
            }) else {
                return hiss;
            };
            let (a, b) = word(take, line, w);
            let x = ((at - a) / (b - a)) as f32;
            // The shape of a word is what tells the takes apart in a waveform.
            let shape = match kind {
                0 => 1.0 - 0.6 * x,
                1 => 0.4 + 0.6 * x,
                2 => 0.55 + 0.45 * (x * 25.0).sin().abs(),
                3 => (x * std::f32::consts::PI).sin().max(0.3),
                4 => {
                    if x < 0.5 {
                        1.0
                    } else {
                        0.45
                    }
                }
                5 => 0.7,
                _ => 0.85,
            };
            let edge = ((at - a) / 0.04).min((b - at) / 0.07).clamp(0.0, 1.0) as f32;
            let pitch = base * [1.0, 1.125, 1.25, 1.125][(line + w) % 4];
            let v = (t * pitch * std::f64::consts::TAU).sin() as f32;
            let v2 = (t * pitch * 3.0 * std::f64::consts::TAU).sin() as f32;
            hiss + 0.75 * shape * edge * (0.8 * v + 0.2 * v2)
        })
        .collect();
    let name = take.map_or("double".to_string(), |k| format!("vocal {}", k + 1));
    Source::new(&name, RATE, samples)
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
