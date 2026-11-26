//! A delay: a line per side read between its samples (cubic Hermite), with a low cut and a
//! high cut inside the repeats, so that each comes back thinner or darker than the last. Its
//! time is a note value at the tempo where it plays, or milliseconds; a change of time
//! glides like tape rather than jumping, which would click. Ping-pong feeds the sum into
//! the left line and crosses the repeats, so that they take turns from left to right.

use super::svf::{Coefs, FilterKind, Svf};
use super::{Fx, Glide, ParamDesc, Readout, Unit, flush};
use crate::midi::Transport;
use std::sync::Arc;

pub const NOTE: u32 = 0;
pub const TIME: u32 = 1;
pub const FEEDBACK: u32 = 2;
pub const MIX: u32 = 3;
pub const MODE: u32 = 4;
pub const LOW_CUT: u32 = 5;
pub const HIGH_CUT: u32 = 6;

pub const NOTES: &[&str] =
    &["Off", "1/32", "1/16 T", "1/16", "1/16 D", "1/8 T", "1/8", "1/8 D", "1/4 T", "1/4", "1/4 D", "1/2", "1/1"];
/// Each note's length in quarter notes, by its place in `NOTES` (0 for Off).
const QUARTERS: [f64; 13] = [0.0, 0.125, 1.0 / 6.0, 0.25, 0.375, 1.0 / 3.0, 0.5, 0.75, 2.0 / 3.0, 1.0, 1.5, 2.0, 4.0];
pub const MODES: &[&str] = &["Stereo", "Ping-pong", "Mono"];

/// The filters inside the repeats are off at these ends.
pub const LOW_CUT_OFF_HZ: f64 = 20.0;
pub const HIGH_CUT_OFF_HZ: f64 = 20_000.0;
/// The longest time, seconds: a whole note at 60 bpm.
pub const MOST_SECS: f64 = 4.0;
/// How a change of time arrives: as a critically damped spring of this time constant, so
/// that the speed of the tape starts and ends smoothly, and never faster than `FASTEST`
/// frames a frame (a pitch of the repeats at most this much off, up or down).
const GLIDE_SECS: f64 = 0.05;
const FASTEST: f64 = 0.5;

pub const PARAMS: &[ParamDesc] = &[
    ParamDesc::new(NOTE, "note", "Note", 0.0, 12.0, 7.0, Unit::Choice(NOTES)),
    ParamDesc::new(TIME, "time", "Time", 1.0, MOST_SECS * 1000.0, 375.0, Unit::Ms),
    ParamDesc::new(FEEDBACK, "feedback", "Feedback", 0.0, 95.0, 35.0, Unit::Percent),
    ParamDesc::new(MIX, "mix", "Mix", 0.0, 100.0, 25.0, Unit::Percent),
    ParamDesc::new(MODE, "mode", "Mode", 0.0, 2.0, 0.0, Unit::Choice(MODES)),
    ParamDesc::new(LOW_CUT, "low_cut", "Low cut", LOW_CUT_OFF_HZ, 2000.0, LOW_CUT_OFF_HZ, Unit::Hz),
    ParamDesc::new(HIGH_CUT, "high_cut", "High cut", 1000.0, HIGH_CUT_OFF_HZ, 6000.0, Unit::Hz),
];

/// The readout's value: the time it is set to now, milliseconds (the note's at the tempo).
pub const TIME_MS: usize = 0;

/// The time of `note` (a place in `NOTES`) at `bpm`, or `ms` when the note is Off, in
/// milliseconds and held to what the line holds.
pub fn time_ms(note: f64, ms: f64, bpm: f64) -> f64 {
    let quarters = QUARTERS[(note.round().max(0.0) as usize).min(QUARTERS.len() - 1)];
    let ms = if quarters > 0.0 { quarters * 60_000.0 / bpm.max(1.0) } else { ms };
    ms.clamp(1.0, MOST_SECS * 1000.0)
}

/// How much of the dry sound and of the repeats a mix gives: the dry stays whole up to
/// 50 %, so that a little delay on a track adds repeats without taking from the sound; at
/// 100 % it is repeats only, for a send.
pub fn mix_gains(mix: f64) -> (f32, f32) {
    let mix = mix.clamp(0.0, 1.0);
    ((2.0 * (1.0 - mix)).min(1.0) as f32, (2.0 * mix).min(1.0) as f32)
}

pub struct Delay {
    rate: f64,
    note: f64,
    ms: f64,
    bpm: f64,
    mode: usize,
    low_hz: f64,
    high_hz: f64,
    lines: [Vec<f32>; 2],
    at: usize,
    /// The delay now, where it is going and how fast it moves, frames.
    now: f64,
    target: f64,
    speed: f64,
    /// The spring's angular frequency, a frame.
    spring: f64,
    feedback: Glide,
    dry: Glide,
    wet: Glide,
    low: Coefs,
    high: Coefs,
    filters: [Svf; 4],
    readout: Arc<Readout>,
}

impl Default for Delay {
    fn default() -> Self {
        let value = |id: u32| PARAMS[id as usize].default;
        let (dry, wet) = mix_gains(value(MIX) / 100.0);
        let mut d = Self {
            rate: 48_000.0,
            note: value(NOTE),
            ms: value(TIME),
            bpm: 120.0,
            mode: 0,
            low_hz: value(LOW_CUT),
            high_hz: value(HIGH_CUT),
            lines: [Vec::new(), Vec::new()],
            at: 0,
            now: 0.0,
            target: 0.0,
            speed: 0.0,
            spring: 0.0,
            feedback: Glide::new((value(FEEDBACK) / 100.0) as f32),
            dry: Glide::new(dry),
            wet: Glide::new(wet),
            low: Coefs::THROUGH,
            high: Coefs::THROUGH,
            filters: [Svf::default(); 4],
            readout: Arc::new(Readout::new(1, 0)),
        };
        d.prepare(48_000.0, 0);
        d
    }
}

impl Delay {
    fn update(&mut self) {
        let ms = time_ms(self.note, self.ms, self.bpm);
        self.readout.set(TIME_MS, ms as f32);
        self.target = ms / 1000.0 * self.rate;
        let q = std::f64::consts::FRAC_1_SQRT_2;
        self.low = if self.low_hz > LOW_CUT_OFF_HZ + 0.5 {
            Coefs::new(FilterKind::Highpass, self.low_hz, q, 0.0, self.rate)
        } else {
            Coefs::THROUGH
        };
        self.high = if self.high_hz < HIGH_CUT_OFF_HZ - 0.5 {
            Coefs::new(FilterKind::Lowpass, self.high_hz, q, 0.0, self.rate)
        } else {
            Coefs::THROUGH
        };
    }

    /// Line `c` as it was `delay` frames before the sample about to be written, between
    /// samples.
    fn read(&self, c: usize, delay: f64) -> f32 {
        let line = &self.lines[c];
        let len = line.len();
        let back = delay.clamp(2.0, (len - 4) as f64);
        let whole = back.floor() as usize;
        let t = (back - whole as f64) as f32;
        // Four samples around the point, newest first: `whole - 1` back to `whole + 2`.
        let at = |k: usize| line[(self.at + 1 + len - k) % len];
        let (y0, y1, y2, y3) = (at(whole - 1), at(whole), at(whole + 1), at(whole + 2));
        // Hermite between y1 and y2, going back in time with t.
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * t + c2) * t + c1) * t + y1
    }
}

impl Fx for Delay {
    fn prepare(&mut self, rate: f64, _max_block: usize) {
        self.rate = rate;
        let len = (MOST_SECS * rate) as usize + 8;
        for line in &mut self.lines {
            line.clear();
            line.resize(len, 0.0);
        }
        self.at = 0;
        self.spring = 1.0 / (GLIDE_SECS * rate);
        self.feedback.prepare(rate);
        self.dry.prepare(rate);
        self.wet.prepare(rate);
        self.update();
        self.now = self.target;
        self.speed = 0.0;
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let len = self.lines[0].len();
        let filtered = (self.low != Coefs::THROUGH, self.high != Coefs::THROUGH);
        for (x, y) in l.iter_mut().zip(r.iter_mut()) {
            if self.speed != 0.0 || self.now != self.target {
                let w = self.spring;
                self.speed += w * w * (self.target - self.now) - 2.0 * w * self.speed;
                self.speed = self.speed.clamp(-FASTEST, FASTEST);
                self.now += self.speed;
                if (self.target - self.now).abs() < 1e-6 && self.speed.abs() < 1e-9 {
                    (self.now, self.speed) = (self.target, 0.0);
                }
            }
            let a = self.read(0, self.now);
            let b = if self.mode == 2 { a } else { self.read(1, self.now) };
            let (dry, wet, fb) = (self.dry.next(), self.wet.next(), self.feedback.next());
            let (mut ka, mut kb) = (a, b);
            if filtered.0 {
                ka = self.filters[0].tick(&self.low, ka);
                kb = self.filters[1].tick(&self.low, kb);
            }
            if filtered.1 {
                ka = self.filters[2].tick(&self.high, ka);
                kb = self.filters[3].tick(&self.high, kb);
            }
            let (into_l, into_r) = match self.mode {
                0 => (*x + fb * ka, *y + fb * kb),
                // Ping-pong: the sum goes in on the left, and each side's repeat comes
                // back on the other.
                1 => (0.5 * (*x + *y) + fb * kb, fb * ka),
                _ => (0.5 * (*x + *y) + fb * ka, 0.0),
            };
            self.at = (self.at + 1) % len;
            self.lines[0][self.at] = flush(into_l);
            self.lines[1][self.at] = flush(into_r);
            *x = dry * *x + wet * a;
            *y = dry * *y + wet * b;
        }
    }

    fn tail(&self) -> f64 {
        let fb = (self.feedback.now as f64).clamp(0.0, 0.95);
        let secs = time_ms(self.note, self.ms, self.bpm) / 1000.0;
        // Repeats until they are 60 dB down, and one more for a ping-pong's other side.
        let repeats = if fb > 0.0 { (0.001f64.ln() / fb.ln()).ceil() + 1.0 } else { 1.0 };
        (secs * (repeats + 1.0)).min(60.0)
    }

    fn reset(&mut self) {
        for line in &mut self.lines {
            line.fill(0.0);
        }
        self.filters = [Svf::default(); 4];
        self.now = self.target;
        self.speed = 0.0;
        self.feedback.snap();
        self.dry.snap();
        self.wet.snap();
    }

    fn set_param(&mut self, id: u32, value: f64) {
        match id {
            NOTE => self.note = value,
            TIME => self.ms = value,
            FEEDBACK => self.feedback.set((value / 100.0).clamp(0.0, 0.95) as f32),
            MIX => {
                let (dry, wet) = mix_gains(value / 100.0);
                self.dry.set(dry);
                self.wet.set(wet);
            }
            MODE => self.mode = (value.round().max(0.0) as usize).min(2),
            LOW_CUT => self.low_hz = value,
            HIGH_CUT => self.high_hz = value,
            _ => return,
        }
        self.update();
    }

    fn transport(&mut self, transport: &Transport) {
        if transport.bpm != self.bpm && transport.bpm > 0.0 {
            self.bpm = transport.bpm;
            if self.note.round() > 0.0 {
                self.update();
            }
        }
    }

    fn readout(&self) -> Option<Arc<Readout>> {
        Some(self.readout.clone())
    }
}
