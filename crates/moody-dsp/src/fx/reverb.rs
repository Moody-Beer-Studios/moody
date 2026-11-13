//! An algorithmic reverb: a feedback delay network of eight lines after Jot and Chaigne,
//! "Digital delay networks for designing artificial reverberators" (AES 90th convention,
//! 1991): the lines mixed through a Hadamard matrix (lossless), each line's loss set from
//! its length so that every path decays at the same rate (RT60), and a one-pole lowpass in
//! each line (Jot's absorption filter, as derived in J. O. Smith, "Physical Audio Signal
//! Processing", §FDN reverberation) so that highs die sooner by the damping. Before the
//! network, Schroeder allpasses per channel thicken the first echoes; after it, a low and
//! a high cut, width and mix.
//!
//! Size scales the line lengths, gliding (read between samples while it moves, so no
//! click); values that small are taken as zero in every loop, so a tail ends in true
//! silence and never in slow subnormal numbers.

use super::svf::{Coefs, FilterKind, Svf};
use super::{Fx, Glide, ParamDesc, Unit, flush};

pub const SIZE: u32 = 0;
pub const DECAY: u32 = 1;
pub const PREDELAY: u32 = 2;
pub const DAMPING: u32 = 3;
pub const LOW_CUT: u32 = 4;
pub const HIGH_CUT: u32 = 5;
pub const WIDTH: u32 = 6;
pub const MIX: u32 = 7;

pub const PARAMS: &[ParamDesc] = &[
    ParamDesc::new(SIZE, "size", "Size", 0.0, 100.0, 50.0, Unit::Percent),
    ParamDesc::new(DECAY, "decay", "Decay", 0.2, 20.0, 2.0, Unit::Seconds),
    ParamDesc::new(PREDELAY, "predelay", "Pre-delay", 0.0, 250.0, 10.0, Unit::Ms),
    ParamDesc::new(DAMPING, "damping", "Damping", 0.0, 100.0, 50.0, Unit::Percent),
    ParamDesc::new(LOW_CUT, "low_cut", "Low cut", 20.0, 1000.0, 100.0, Unit::Hz),
    ParamDesc::new(HIGH_CUT, "high_cut", "High cut", 1000.0, 20_000.0, 8000.0, Unit::Hz),
    ParamDesc::new(WIDTH, "width", "Width", 0.0, 100.0, 100.0, Unit::Percent),
    ParamDesc::new(MIX, "mix", "Mix", 0.0, 100.0, 30.0, Unit::Percent),
];

const LINES: usize = 8;
/// The lines' lengths at size 100 %, ms: no two with a common factor in samples worth
/// hearing, spread so the echoes do not bunch.
const LINE_MS: [f64; LINES] = [31.7, 37.1, 41.3, 43.9, 47.9, 53.3, 59.3, 67.1];
/// Size 0 to 100 % scales them from this to 1.
const SMALLEST: f64 = 0.3;
/// The input allpasses of each channel, ms, and their gain.
const DIFFUSE_MS: [[f64; 4]; 2] = [[4.77, 3.59, 12.73, 9.31], [5.13, 3.31, 11.87, 9.89]];
const DIFFUSE_GAIN: f32 = 0.6;
const MOST_PREDELAY_SECS: f64 = 0.25;
/// How fast size and pre-delay glide, and how often the coefficients follow.
const GLIDE_SECS: f64 = 0.06;
const CHUNK: usize = 32;
/// Damping 100 % makes the highs die this much sooner than the lows.
const MOST_DAMPING: f64 = 0.85;
/// The wet signal's level: the sum of four lines.
const WET: f32 = 0.6;

/// A delay line of a fixed capacity, read at a length that may fall between samples.
struct Line {
    buf: Vec<f32>,
    at: usize,
}

impl Line {
    fn new(most: usize) -> Self {
        Self { buf: vec![0.0; most.next_power_of_two().max(2)], at: 0 }
    }

    fn read(&self, len: f64) -> f32 {
        let mask = self.buf.len() - 1;
        let whole = len.floor();
        let frac = (len - whole) as f32;
        let i = (self.at + self.buf.len() - whole as usize) & mask;
        if frac == 0.0 {
            return self.buf[i];
        }
        let j = (i + self.buf.len() - 1) & mask;
        self.buf[i] + (self.buf[j] - self.buf[i]) * frac
    }

    fn write(&mut self, x: f32) {
        self.at = (self.at + 1) & (self.buf.len() - 1);
        self.buf[self.at] = x;
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
    }
}

/// Schroeder's allpass: y = −g·x + d, d' = x + g·y, around a line of fixed length.
struct Allpass {
    line: Line,
    len: f64,
}

impl Allpass {
    fn tick(&mut self, x: f32) -> f32 {
        let delayed = self.line.read(self.len - 1.0);
        let v = flush(x + DIFFUSE_GAIN * delayed);
        self.line.write(v);
        delayed - DIFFUSE_GAIN * v
    }
}

pub struct Reverb {
    rate: f64,
    size: f64,
    decay: f64,
    damping: f64,
    predelay_ms: f64,
    low_cut: f64,
    high_cut: f64,
    width: Glide,
    mix: Glide,
    /// Size as a factor of the longest lengths, and pre-delay in samples, gliding.
    factor: f64,
    predelay: f64,
    lines: Vec<Line>,
    len: [f64; LINES],
    gain: [f32; LINES],
    pole: [f32; LINES],
    damp: [f32; LINES],
    pre: [Line; 2],
    diffuse: Vec<Allpass>,
    cuts: [Coefs; 2],
    cut_state: [[Svf; 2]; 2],
    since: usize,
}

impl Default for Reverb {
    fn default() -> Self {
        let value = |id: u32| PARAMS[id as usize].default;
        let mut reverb = Self {
            rate: 0.0,
            size: value(SIZE),
            decay: value(DECAY),
            damping: value(DAMPING),
            predelay_ms: value(PREDELAY),
            low_cut: value(LOW_CUT),
            high_cut: value(HIGH_CUT),
            width: Glide::new(1.0),
            mix: Glide::new((value(MIX) / 100.0) as f32),
            factor: 1.0,
            predelay: 0.0,
            lines: Vec::new(),
            len: [1.0; LINES],
            gain: [0.0; LINES],
            pole: [0.0; LINES],
            damp: [0.0; LINES],
            pre: [Line::new(2), Line::new(2)],
            diffuse: Vec::new(),
            cuts: [Coefs::THROUGH; 2],
            cut_state: Default::default(),
            since: 0,
        };
        reverb.prepare(48_000.0, 0);
        reverb
    }
}

impl Reverb {
    fn target_factor(&self) -> f64 {
        SMALLEST + (1.0 - SMALLEST) * (self.size / 100.0).clamp(0.0, 1.0)
    }

    fn target_predelay(&self) -> f64 {
        (self.predelay_ms / 1000.0).clamp(0.0, MOST_PREDELAY_SECS) * self.rate
    }

    /// Lengths, losses and damping for where the glide is now (Jot's absorption filter:
    /// a line of `m` samples loses `g = 10^(−3m / (T60·rate))`, and its lowpass pole is
    /// `b = ln10/4 · log10 g · (1 − 1/α²)` for highs that last `α` as long).
    #[allow(clippy::needless_range_loop)] // the lines' arrays side by side
    fn update(&mut self) {
        let alpha = 1.0 - MOST_DAMPING * (self.damping / 100.0).clamp(0.0, 1.0);
        for i in 0..LINES {
            let len = (LINE_MS[i] / 1000.0 * self.rate * self.factor).max(2.0);
            self.len[i] = len;
            let g = 10f64.powf(-3.0 * len / (self.decay.max(0.05) * self.rate));
            let b = (std::f64::consts::LN_10 / 4.0) * g.log10() * (1.0 - 1.0 / (alpha * alpha));
            let b = b.clamp(0.0, 0.99);
            self.gain[i] = (g * (1.0 - b)) as f32;
            self.pole[i] = b as f32;
        }
    }

    fn update_cuts(&mut self) {
        let q = std::f64::consts::FRAC_1_SQRT_2;
        let nyquist = 0.45 * self.rate;
        self.cuts[0] =
            if self.low_cut > 20.5 { Coefs::new(FilterKind::Highpass, self.low_cut, q, 0.0, self.rate) } else { Coefs::THROUGH };
        self.cuts[1] = if self.high_cut < 19_999.0 && self.high_cut < nyquist {
            Coefs::new(FilterKind::Lowpass, self.high_cut, q, 0.0, self.rate)
        } else {
            Coefs::THROUGH
        };
    }

    /// Moves size and pre-delay on by `n` samples; true while they still move.
    fn glide(&mut self, n: usize) -> bool {
        let follow = 1.0 - (-(n as f64) / (GLIDE_SECS * self.rate)).exp();
        let (factor, predelay) = (self.target_factor(), self.target_predelay());
        let mut moving = false;
        if self.factor != factor {
            self.factor += (factor - self.factor) * follow;
            if (self.factor - factor).abs() < 1e-5 {
                self.factor = factor;
            }
            moving = true;
        }
        if self.predelay != predelay {
            self.predelay += (predelay - self.predelay) * follow;
            if (self.predelay - predelay).abs() < 0.01 {
                self.predelay = predelay;
            }
        }
        moving
    }

    /// Whole samples once a glide has settled, so that no read falls between samples.
    fn settle(&mut self) {
        for len in &mut self.len {
            *len = len.round();
        }
        self.predelay = self.predelay.round();
    }

    #[allow(clippy::needless_range_loop)] // the lines' arrays side by side
    fn wet(&mut self, a: f32, b: f32) -> (f32, f32) {
        let pre = [self.pre[0].read(self.predelay), self.pre[1].read(self.predelay)];
        self.pre[0].write(a);
        self.pre[1].write(b);
        let (mut a, mut b) = (pre[0], pre[1]);
        for k in 0..4 {
            a = self.diffuse[k].tick(a);
            b = self.diffuse[4 + k].tick(b);
        }
        // Read every line, through its loss and damping.
        let mut v = [0.0f32; LINES];
        for i in 0..LINES {
            let x = self.lines[i].read(self.len[i]);
            self.damp[i] = flush(self.gain[i] * x + self.pole[i] * self.damp[i]);
            v[i] = self.damp[i];
        }
        let left = v[0] - v[2] + v[4] - v[6];
        let right = v[1] - v[3] + v[5] - v[7];
        // The Hadamard matrix of order 8, normalised: lossless, every line feeds every one.
        let mut h = 1;
        while h < LINES {
            for i in (0..LINES).step_by(2 * h) {
                for j in i..i + h {
                    let (x, y) = (v[j], v[j + h]);
                    v[j] = x + y;
                    v[j + h] = x - y;
                }
            }
            h *= 2;
        }
        let norm = (1.0 / (LINES as f64).sqrt()) as f32;
        for (i, line) in self.lines.iter_mut().enumerate() {
            let input = if i % 2 == 0 { a } else { b };
            line.write(flush(v[i] * norm + input));
        }
        let mut out = [left * WET * 0.5, right * WET * 0.5];
        for (c, x) in out.iter_mut().enumerate() {
            for (s, coefs) in self.cuts.iter().enumerate() {
                if *coefs != Coefs::THROUGH {
                    *x = self.cut_state[s][c].tick(coefs, *x);
                }
            }
        }
        (out[0], out[1])
    }
}

impl Fx for Reverb {
    fn prepare(&mut self, rate: f64, _max_block: usize) {
        self.rate = rate;
        let longest = LINE_MS.iter().copied().fold(0.0, f64::max) / 1000.0 * rate;
        self.lines = (0..LINES).map(|_| Line::new(longest as usize + 4)).collect();
        let pre = (MOST_PREDELAY_SECS * rate) as usize + 4;
        self.pre = [Line::new(pre), Line::new(pre)];
        self.diffuse = DIFFUSE_MS
            .iter()
            .flatten()
            .map(|ms| {
                let len = (ms / 1000.0 * rate).round().max(2.0);
                Allpass { line: Line::new(len as usize + 2), len }
            })
            .collect();
        self.width.prepare(rate);
        self.mix.prepare(rate);
        self.update_cuts();
        self.reset();
    }

    fn tail(&self) -> f64 {
        // From −0 to about −144 dB: well under what anyone hears.
        self.predelay_ms / 1000.0 + self.decay * 2.4
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        if self.mix.still() && self.mix.now == 0.0 {
            return;
        }
        let n = l.len().min(r.len());
        for i in 0..n {
            if self.since == 0 {
                if self.glide(CHUNK) {
                    self.update();
                } else if self.len.iter().any(|len| len.fract() != 0.0) || self.predelay.fract() != 0.0 {
                    self.update();
                    self.settle();
                }
            }
            self.since = (self.since + 1) % CHUNK;
            let (dry_l, dry_r) = (l[i], r[i]);
            let (wl, wr) = self.wet(dry_l, dry_r);
            let (width, mix) = (self.width.next(), self.mix.next());
            let (mid, side) = (0.5 * (wl + wr), 0.5 * (wl - wr) * width);
            l[i] = dry_l * (1.0 - mix) + (mid + side) * mix;
            r[i] = dry_r * (1.0 - mix) + (mid - side) * mix;
        }
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(Line::clear);
        self.pre.iter_mut().for_each(Line::clear);
        self.diffuse.iter_mut().for_each(|a| a.line.clear());
        self.damp = [0.0; LINES];
        self.cut_state = Default::default();
        self.factor = self.target_factor();
        self.predelay = self.target_predelay();
        self.update();
        self.settle();
        self.width.snap();
        self.mix.snap();
        self.since = 0;
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            SIZE => self.size = value,
            DECAY => self.decay = value.max(0.05),
            PREDELAY => self.predelay_ms = value.max(0.0),
            DAMPING => self.damping = value,
            LOW_CUT => self.low_cut = value,
            HIGH_CUT => self.high_cut = value,
            WIDTH => self.width.set((value / 100.0).clamp(0.0, 1.0) as f32),
            MIX => self.mix.set((value / 100.0).clamp(0.0, 1.0) as f32),
            _ => return,
        }
        if matches!(id, LOW_CUT | HIGH_CUT) {
            self.update_cuts();
        } else {
            self.update();
        }
    }
}
