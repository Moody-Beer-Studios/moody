//! Holding the mix against a finished recording, equally loud (the design page's
//! `#reference`). A passage of it is read into memory at the engine's rate, off the audio
//! thread, and measured there. While it is heard it takes the mix's place between the
//! master and the monitor section: past the master's fx, through the monitor's. The mix is
//! measured as it plays (`moody_dsp::matching`), and only the reference is turned.
//!
//! It is the device's processor's alone: never the document's, never in a render.

use crate::Audio;
use moody_dsp::loudness::Loudness;
use moody_dsp::matching::Matching;
use moody_dsp::resample::{Kernel, Quality};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// The shortest passage, seconds: less has no loudness to go by.
const LEAST_SECS: f64 = 0.5;
/// The fades at a passage's ends, so that it repeats without a click, seconds.
const ENDS_SECS: f64 = 0.005;
/// Turned up, its true peak stays under this, dBTP.
const CEILING: f64 = -1.0;
/// How many stretches of 100 ms the mix's loudness goes by: the last 20 s of it.
const MIX_KEPT: usize = 200;

/// A passage of a recording, ready to be heard at one sample rate.
pub struct Reference {
    rate: u32,
    l: Vec<f32>,
    r: Vec<f32>,
    loudness: f64,
    true_peak: f64,
}

impl Reference {
    /// The passage of `audio` between two places, seconds, for an engine at `rate`: all of
    /// it in memory, 8 bytes a frame. It takes a while: never call it on the audio thread, nor
    /// where the window waits. None where less than half a second is left of it.
    pub fn new(audio: &Audio, from: f64, to: f64, rate: u32) -> Option<Self> {
        let (from, to) = (from.max(0.0), to.min(audio.secs()));
        let left = audio.channels.first()?;
        if rate == 0 || to.is_nan() || from.is_nan() || to - from < LEAST_SECS {
            return None;
        }
        let frames = ((to - from) * rate as f64) as usize;
        let start = from * audio.rate as f64;
        let ends = ENDS_SECS * rate as f64;
        let kernel = (audio.rate != rate).then(|| Kernel::new(audio.rate as f64, rate as f64, Quality::Realtime));
        let read = |x: &[f32]| -> Vec<f32> {
            let at = |i: usize| match &kernel {
                Some(kernel) => kernel.sample(x, start + i as f64 * audio.rate as f64 / rate as f64),
                None => x.get(start.round() as usize + i).copied().unwrap_or(0.0),
            };
            (0..frames).map(|i| at(i) * (i.min(frames - 1 - i) as f64 / ends).min(1.0) as f32).collect()
        };
        let l = read(left);
        let r = audio.channels.get(1).map_or_else(|| l.clone(), |x| read(x));
        let mut meter = Loudness::new(rate as f64);
        meter.add(&l, &r);
        // One sample that stands out reads lower between the samples than it is.
        let most = l.iter().chain(&r).fold(0.0f32, |m, x| m.max(x.abs()));
        let true_peak = meter.true_peak().max(20.0 * (most as f64).log10());
        Some(Self { rate, loudness: meter.integrated(), true_peak, l, r })
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn secs(&self) -> f64 {
        self.l.len() as f64 / self.rate as f64
    }

    /// Its integrated loudness, LUFS; minus infinity when it is silent.
    pub fn loudness(&self) -> f64 {
        self.loudness
    }

    pub fn true_peak(&self) -> f64 {
        self.true_peak
    }

    /// What it is turned by to be as loud as a mix of `mix` LUFS, dB: up only as far as
    /// its peaks have room.
    pub fn gain_db(&self, mix: f64) -> f64 {
        self.wanted(mix).min((CEILING - self.true_peak).max(0.0))
    }

    /// Whether its peaks keep it from being as loud as a mix of `mix` LUFS.
    pub fn held_back(&self, mix: f64) -> bool {
        self.wanted(mix) > self.gain_db(mix)
    }

    fn wanted(&self, mix: f64) -> f64 {
        if self.loudness.is_finite() && mix.is_finite() { mix - self.loudness } else { 0.0 }
    }

    /// As it is while the mix is not known.
    pub(crate) fn gain(&self, mix: Option<f64>) -> f32 {
        mix.map_or(1.0, |mix| 10f64.powf(self.gain_db(mix) / 20.0) as f32)
    }
}

/// The reference as the engine reads it back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Referred {
    /// Whether it is heard, in the mix's place.
    pub heard: bool,
    pub running: bool,
    /// Where in the passage it is, seconds.
    pub secs: f64,
    /// How loud the mix was over the last 20 s that it played, LUFS; none before 1.5 s of it.
    pub mix: Option<f64>,
    /// What the reference is turned by, dB; none while the mix's loudness is not known,
    /// and then it is heard as it is.
    pub gain_db: Option<f64>,
    /// Its peaks keep it from being as loud as the mix.
    pub held_back: bool,
}

/// What the engine keeps on the main thread.
#[derive(Default)]
pub(crate) struct Referring {
    pub reference: Option<Arc<Reference>>,
    pub heard: bool,
    pub running: bool,
    /// The song played when the reference took over.
    pub resume: bool,
    /// The song was started again and is not yet told of as playing.
    pub resumed: bool,
}

/// What the audio thread tells.
#[derive(Default)]
pub(crate) struct Said {
    /// The mix's loudness (f64 bits), 0 before there is one.
    mix: AtomicU64,
    secs: AtomicU64,
}

impl Said {
    pub fn mix(&self) -> Option<f64> {
        Some(self.mix.load(Relaxed)).filter(|bits| *bits != 0).map(f64::from_bits)
    }

    pub fn secs(&self) -> f64 {
        f64::from_bits(self.secs.load(Relaxed))
    }
}

/// A passage and the gain that makes it as loud as the mix.
pub(crate) type Matched = (Arc<Reference>, f32);

/// The audio thread's side.
pub(crate) struct Playing {
    now: Option<Matched>,
    /// What takes its place once it has faded out.
    next: Option<Option<Matched>>,
    heard: bool,
    running: bool,
    at: usize,
    /// How much of the mix and of the reference is heard, 0 to 1, and the gain reached.
    mix: f32,
    level: f32,
    gain: f32,
    /// Frames for which the monitor's fx still ring on what they were given.
    rest: usize,
    rate: f64,
    loudness: Matching<1, MIX_KEPT>,
}

impl Playing {
    pub fn new(rate: f64) -> Self {
        Self {
            now: None,
            next: None,
            heard: false,
            running: false,
            at: 0,
            mix: 1.0,
            level: 0.0,
            gain: 1.0,
            rest: 0,
            rate,
            loudness: Matching::new(rate),
        }
    }

    /// Hands back one that was offered and never taken up.
    pub fn offer(&mut self, next: Option<Matched>) -> Option<Matched> {
        self.next.replace(next).flatten()
    }

    pub fn refer(&mut self, heard: bool, running: bool, gain: f32) {
        (self.heard, self.running) = (heard, running);
        if let Some((_, to)) = self.next.as_mut().map_or(self.now.as_mut(), Option::as_mut) {
            *to = gain;
        }
    }

    /// The device is gone: nothing goes on by itself when one is back.
    pub fn halt(&mut self) {
        (self.running, self.level) = (false, 0.0);
    }

    /// The mix starts or jumps.
    pub fn jump(&mut self) {
        self.loudness.jump();
    }

    /// Takes in the mix as it plays, at the master's outputs.
    pub fn measure(&mut self, l: &[f32], r: &[f32], said: &Said) {
        if self.heard || self.mix < 1.0 {
            return;
        }
        for (l, r) in l.iter().zip(r) {
            if self.loudness.tick([[*l, *r]])
                && let Some([mix]) = self.loudness.loudness()
            {
                said.mix.store(mix.to_bits(), Relaxed);
            }
        }
    }

    /// Takes up what was offered once the one before is silent, and hands that back.
    pub fn swap(&mut self) -> Option<Matched> {
        if self.level > 0.0 {
            return None;
        }
        let next = self.next.take()?;
        self.at = 0;
        std::mem::replace(&mut self.now, next)
    }

    /// Fades `l` and `r` over to the reference or back, by `step` a frame. Whether the
    /// monitor's fx have it, or its tail, to run on.
    pub fn play(&mut self, l: &mut [f32], r: &mut [f32], step: f32, rate: f64) -> bool {
        if rate != self.rate {
            (self.rate, self.loudness) = (rate, Matching::new(rate));
        }
        let now = self.now.as_ref().filter(|(r, _)| r.rate as f64 == rate);
        let mix = if self.heard { 0.0 } else { 1.0 };
        let level = if self.heard && self.running && self.next.is_none() && now.is_some() { 1.0 } else { 0.0 };
        if self.mix == 1.0 && mix == 1.0 && self.level == 0.0 && level == 0.0 {
            let ringing = self.rest > 0;
            self.rest = self.rest.saturating_sub(l.len());
            return ringing;
        }
        self.rest = rate as usize;
        if let Some((_, gain)) = now.filter(|_| self.level == 0.0) {
            self.gain = *gain;
        }
        for (l, r) in l.iter_mut().zip(r) {
            self.mix = crate::processor::toward(self.mix, mix, step);
            self.level = crate::processor::toward(self.level, level, step);
            (*l, *r) = (*l * self.mix, *r * self.mix);
            let Some((x, gain)) = now.filter(|_| self.level > 0.0) else { continue };
            self.gain = crate::processor::toward(self.gain, *gain, step);
            let g = self.level * self.gain;
            *l += x.l[self.at] * g;
            *r += x.r[self.at] * g;
            self.at = (self.at + 1) % x.l.len();
        }
        true
    }

    pub fn say(&self, said: &Said) {
        said.secs.store((self.at as f64 / self.rate).to_bits(), Relaxed);
    }
}
