//! Listening to what goes into an fx and what comes out of it, so that its level can be set to
//! make the two as loud (the design page's `#compare`). What goes in is kept as late as the fx
//! makes what comes out, and both are measured over the same passage (`moody_dsp::matching`).
//! What comes out has the fx's level in it already.
//!
//! It is the engine's alone: never the document's, and a render, whose rack is its own, has
//! none. What it hears changes nothing.

use crate::processor::MAX_BLOCK;
use crate::rack::{Delay, Rt};
use moody_dsp::matching::Matching;
use moody_model::FxId;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

/// What the window asks and reads.
struct Reading {
    /// Goes up to have it listen anew.
    turn: AtomicU32,
    /// The turn a reading is of, and how much louder the fx comes out than what goes in, dB (f32
    /// bits), as one; not a number until enough was heard.
    louder: AtomicU64,
}

fn packed(turn: u32, db: f32) -> u64 {
    (turn as u64) << 32 | db.to_bits() as u64
}

pub(crate) type ListenCell = Arc<Rt<Listener>>;

/// What goes into an fx beside what comes out, as the audio thread keeps it.
pub(crate) struct Listener {
    reading: Arc<Reading>,
    turn: u32,
    delay: Delay,
    l: Vec<f32>,
    r: Vec<f32>,
    matching: Matching<2>,
}

impl Listener {
    fn new(reading: Arc<Reading>, rate: f64, latency: usize) -> Self {
        Self {
            turn: reading.turn.load(Relaxed),
            reading,
            delay: Delay::new(latency),
            l: vec![0.0; MAX_BLOCK],
            r: vec![0.0; MAX_BLOCK],
            matching: Matching::new(rate),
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

    /// After it ran: measures what came out against what was kept.
    pub fn hear(&mut self, l: &[f32], r: Option<&[f32]>) {
        let turn = self.reading.turn.load(Relaxed);
        if turn != self.turn {
            self.turn = turn;
            self.matching.clear();
        }
        let r = r.unwrap_or(l);
        for i in 0..l.len() {
            if self.matching.tick([[self.l[i], self.r[i]], [l[i], r[i]]])
                && let Some([dry, wet]) = self.matching.loudness()
            {
                self.reading.louder.store(packed(turn, (wet - dry) as f32), Relaxed);
            }
        }
    }

    /// A start or a seek: what was kept is of another place.
    pub fn jump(&mut self) {
        self.delay.clear();
        self.matching.jump();
    }
}

struct Entry {
    fx: FxId,
    reading: Arc<Reading>,
    cell: Option<ListenCell>,
    /// The most frames the cell can be late by.
    most: usize,
    /// It has its place in the plan being compiled.
    placed: bool,
}

/// The fx listened to, in the rack whose plans play them.
#[derive(Default)]
pub(crate) struct Listening {
    entries: Vec<Entry>,
}

impl Listening {
    /// Listens to these fx and no others; those it listens to already go on. Whether the plans
    /// must be compiled again.
    pub fn set(&mut self, fx: &[FxId]) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| fx.contains(&e.fx));
        let mut changed = self.entries.len() != before;
        for fx in fx {
            if self.entries.iter().all(|e| e.fx != *fx) {
                let reading = Reading { turn: AtomicU32::new(0), louder: AtomicU64::new(packed(0, f32::NAN)) };
                self.entries.push(Entry { fx: *fx, reading: Arc::new(reading), cell: None, most: 0, placed: false });
                changed = true;
            }
        }
        changed
    }

    /// Forgets what was heard of `fx`, whose settings changed.
    pub fn anew(&self, fx: FxId) {
        if let Some(entry) = self.entries.iter().find(|e| e.fx == fx) {
            entry.reading.turn.fetch_add(1, Relaxed);
        }
    }

    pub fn louder(&self, fx: FxId) -> Option<f64> {
        let reading = &self.entries.iter().find(|e| e.fx == fx)?.reading;
        let packed = reading.louder.load(Relaxed);
        let db = f32::from_bits(packed as u32);
        ((packed >> 32) as u32 == reading.turn.load(Relaxed) && !db.is_nan()).then_some(db as f64)
    }

    /// A compile begins.
    pub fn begin(&mut self) {
        self.entries.iter_mut().for_each(|e| e.placed = false);
    }

    /// The cell for `fx`, whose output comes `latency` frames late, if it is listened to. Once a
    /// compile: of a document that copied an id, the first slot is.
    pub fn cell(&mut self, fx: FxId, rate: f64, latency: usize) -> Option<(ListenCell, usize)> {
        let entry = self.entries.iter_mut().find(|e| e.fx == fx && !e.placed)?;
        entry.placed = true;
        if entry.cell.is_none() || entry.most < latency {
            let listener = Listener::new(entry.reading.clone(), rate, latency);
            entry.most = listener.delay.most();
            entry.cell = Some(Arc::new(Rt::new(listener)));
        }
        entry.cell.clone().map(|cell| (cell, latency))
    }

    /// The rate changes: the cells made for the old one go.
    pub fn forget_cells(&mut self) {
        self.entries.iter_mut().for_each(|e| e.cell = None);
    }
}
