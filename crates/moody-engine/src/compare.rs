//! Hearing an fx with and without it, equally loud (the design page's `#compare`). While
//! one is compared it runs whichever is heard. What goes into it is kept as late as the fx
//! makes what comes out, both are measured over the same passage (`moody_dsp::matching`),
//! and the plain sound is turned to be as loud as the fx's. The fx itself is never turned,
//! so what comes after it hears one level.
//!
//! It is the engine's alone: never the document's, and a render, whose rack is its own, has
//! none. One that ends while the plain sound is heard glides back first (`Engine::tick`).

use crate::processor::MAX_BLOCK;
use crate::rack::{Delay, Rt};
use moody_dsp::matching::Matching;
use moody_model::FxId;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// The most the plain sound is turned up or down, dB.
const MOST_DB: f64 = 24.0;
/// How fast its gain goes to a new reading, seconds.
const GLIDE_SECS: f64 = 0.3;

/// What the window says and reads.
pub(crate) struct Switch {
    /// Whether the plain sound is wanted.
    without: AtomicBool,
    /// How much of the plain sound is heard, 0 to 1 (f32 bits).
    reached: AtomicU32,
    /// What it is turned by to match, dB (f32 bits); not a number until it is known.
    gain_db: AtomicU32,
}

impl Switch {
    fn gain_db(&self) -> Option<f64> {
        Some(f32::from_bits(self.gain_db.load(Relaxed)) as f64).filter(|g| !g.is_nan())
    }
}

/// An fx compared, as the engine reads it back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Compared {
    pub fx: FxId,
    /// Whether it is heard without the fx.
    pub without: bool,
    /// What the plain sound is turned by to be as loud, dB; none until enough was heard.
    pub gain_db: Option<f64>,
}

pub(crate) type CompareCell = Arc<Rt<Side>>;

/// The plain sound beside an fx, as the audio thread keeps it.
pub(crate) struct Side {
    switch: Arc<Switch>,
    delay: Delay,
    l: Vec<f32>,
    r: Vec<f32>,
    matching: Matching<2>,
    /// The gain asked for, and where the gain and the switch have got to.
    to: f32,
    gain: f32,
    glide: f32,
    mix: f32,
}

impl Side {
    fn new(switch: Arc<Switch>, rate: f64, latency: usize) -> Self {
        // One made anew goes on from the gain and the side the one before it had.
        let gain = switch.gain_db().map_or(1.0, moody_dsp::db_to_gain);
        Self {
            delay: Delay::new(latency),
            l: vec![0.0; MAX_BLOCK],
            r: vec![0.0; MAX_BLOCK],
            matching: Matching::new(rate),
            to: gain,
            gain,
            glide: (1.0 - (-1.0 / (GLIDE_SECS * rate)).exp()) as f32,
            mix: f32::from_bits(switch.reached.load(Relaxed)),
            switch,
        }
    }

    /// Before the fx runs: keeps what goes into it, `latency` frames late. A mono track
    /// gives one channel.
    pub fn keep(&mut self, l: &[f32], r: Option<&[f32]>, latency: usize) {
        let n = l.len();
        self.l[..n].copy_from_slice(l);
        self.r[..n].copy_from_slice(r.unwrap_or(l));
        self.delay.run(&mut self.l[..n], &mut self.r[..n], latency);
    }

    /// After it ran: measures both and puts the one wanted in `l` and `r`, `step` a frame
    /// from the one to the other.
    pub fn choose(&mut self, l: &mut [f32], mut r: Option<&mut [f32]>, step: f32) {
        let to = if self.switch.without.load(Relaxed) { 1.0 } else { 0.0 };
        for i in 0..l.len() {
            let dry = [self.l[i], self.r[i]];
            let wet = [l[i], r.as_deref().map_or(l[i], |r| r[i])];
            if self.matching.tick([dry, wet])
                && let Some([dry, wet]) = self.matching.loudness()
            {
                let db = (wet - dry).clamp(-MOST_DB, MOST_DB);
                self.to = moody_dsp::db_to_gain(db);
                // The first is taken at once while nobody hears it.
                if self.switch.gain_db().is_none() && self.mix == 0.0 {
                    self.gain = self.to;
                }
                self.switch.gain_db.store((db as f32).to_bits(), Relaxed);
            }
            self.gain += (self.to - self.gain) * self.glide;
            self.mix = if self.mix < to { (self.mix + step).min(to) } else { (self.mix - step).max(to) };
            if self.mix > 0.0 {
                l[i] = wet[0] + self.mix * (self.gain * dry[0] - wet[0]);
                if let Some(r) = r.as_deref_mut() {
                    r[i] = wet[1] + self.mix * (self.gain * dry[1] - wet[1]);
                }
            }
        }
        self.switch.reached.store(self.mix.to_bits(), Relaxed);
    }

    /// A start or a seek: what was kept is of another place. The gain stays.
    pub fn jump(&mut self) {
        self.delay.clear();
        self.matching.jump();
        self.mix = if self.switch.without.load(Relaxed) { 1.0 } else { 0.0 };
        self.switch.reached.store(self.mix.to_bits(), Relaxed);
    }
}

struct Entry {
    fx: FxId,
    switch: Arc<Switch>,
    /// It has ended, and goes once the fx is heard whole.
    ending: bool,
    cell: Option<CompareCell>,
    /// The most frames the cell can be late by.
    most: usize,
    /// It has its place in the plan being compiled.
    placed: bool,
}

/// The fx compared, in the rack whose plans play it.
#[derive(Default)]
pub(crate) struct Comparing {
    entries: Vec<Entry>,
}

impl Comparing {
    /// Compares `fx`, or nothing any more. Whether the plans must be compiled again.
    pub fn set(&mut self, fx: Option<FxId>) -> bool {
        if self.now().map(|c| c.fx) == fx {
            return false;
        }
        for entry in &mut self.entries {
            entry.ending = true;
            entry.switch.without.store(false, Relaxed);
        }
        if let Some(fx) = fx {
            match self.entries.iter_mut().find(|e| e.fx == fx) {
                Some(entry) => entry.ending = false,
                None => {
                    let switch = Switch {
                        without: AtomicBool::new(false),
                        reached: AtomicU32::new(0f32.to_bits()),
                        gain_db: AtomicU32::new(f32::NAN.to_bits()),
                    };
                    self.entries.push(Entry { fx, switch: Arc::new(switch), ending: false, cell: None, most: 0, placed: false });
                }
            }
        }
        true
    }

    pub fn without(&self, without: bool) {
        if let Some(entry) = self.entries.iter().find(|e| !e.ending) {
            entry.switch.without.store(without, Relaxed);
        }
    }

    pub fn now(&self) -> Option<Compared> {
        let entry = self.entries.iter().find(|e| !e.ending)?;
        Some(Compared { fx: entry.fx, without: entry.switch.without.load(Relaxed), gain_db: entry.switch.gain_db() })
    }

    /// Lets go of those that ended and glided back, or that nothing plays (`resting`).
    /// Whether any went: then the plans must be compiled again.
    pub fn let_go(&mut self, resting: bool) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| !e.ending || (!resting && f32::from_bits(e.switch.reached.load(Relaxed)) > 0.0));
        self.entries.len() != before
    }

    /// Whether `fx` is compared: then it runs, bypassed in the document or not.
    pub fn runs(&self, fx: FxId) -> bool {
        self.entries.iter().any(|e| e.fx == fx && !e.ending)
    }

    /// A compile begins.
    pub fn begin(&mut self) {
        self.entries.iter_mut().for_each(|e| e.placed = false);
    }

    /// The cell for `fx`, whose output comes `latency` frames late, if it is compared. Once a
    /// compile: of a document that copied an id, the first slot is.
    pub fn cell(&mut self, fx: FxId, rate: f64, latency: usize) -> Option<(CompareCell, usize)> {
        let entry = self.entries.iter_mut().find(|e| e.fx == fx && !e.placed)?;
        entry.placed = true;
        if entry.cell.is_none() || entry.most < latency {
            let side = Side::new(entry.switch.clone(), rate, latency);
            entry.most = side.delay.most();
            entry.cell = Some(Arc::new(Rt::new(side)));
        }
        entry.cell.clone().map(|cell| (cell, latency))
    }

    /// The rate changes: the cells made for the old one go.
    pub fn forget_cells(&mut self) {
        self.entries.iter_mut().for_each(|e| e.cell = None);
    }
}
