//! The fx instances and delay lines that a series of plans share. Each belongs to the id of
//! what it serves (an `FxId`, a track's output, a send), so that a plan compiled after an
//! edit runs the same instances as the one before it: a reverb's tail and a plug-in's
//! state survive the edit. Instances are made and dropped here, off the audio thread.

use crate::processor::MAX_BLOCK;
use moody_dsp::fx::{Fx, builtin};
use moody_model::{FxId, FxKind, FxSlot, SendId, TrackId};
use std::cell::UnsafeCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Makes the processor a slot asks for, or `None` when it cannot (an unknown built-in, a
/// missing plug-in): the slot then passes its input through.
pub type FxFactory = Arc<dyn Fn(&FxKind) -> Option<Box<dyn Fx>> + std::marker::Send + Sync>;

/// The factory of Moody's own processors.
pub fn builtins() -> FxFactory {
    Arc::new(|kind: &FxKind| match kind {
        FxKind::Builtin { name, .. } => builtin(name).map(|b| b.make()),
    })
}

/// State that only the audio thread touches once a plan holding it is published. The
/// main thread makes it and sets it up before it is published, and the last reference is
/// dropped off the audio thread (retired plans come back to be freed), so the two never
/// touch it at the same time; within a plan each cell appears once.
pub(crate) struct Rt<T>(UnsafeCell<T>);

// SAFETY: see the type's comment: one thread at a time, handed over through the command
// and garbage rings, which order the accesses.
unsafe impl<T: std::marker::Send> Sync for Rt<T> {}

impl<T> Rt<T> {
    fn new(value: T) -> Self {
        Self(UnsafeCell::new(value))
    }

    /// # Safety
    /// Only the thread that runs the plan holding this cell calls it, and never while
    /// another reference from it is alive.
    #[allow(clippy::mut_from_ref)]
    pub(crate) unsafe fn get(&self) -> &mut T {
        // SAFETY: the caller keeps to the contract above.
        unsafe { &mut *self.0.get() }
    }
}

pub(crate) type FxCell = Arc<Rt<Box<dyn Fx>>>;
pub(crate) type DelayCell = Arc<Rt<Delay>>;

/// A stereo delay line for plug-in delay compensation.
pub(crate) struct Delay {
    l: Vec<f32>,
    r: Vec<f32>,
    at: usize,
}

impl Delay {
    fn new(frames: usize) -> Self {
        let cap = (frames + 1).next_power_of_two();
        Self { l: vec![0.0; cap], r: vec![0.0; cap], at: 0 }
    }

    /// Delays `l` and `r` by `frames` in place; `frames` is below the capacity.
    pub fn run(&mut self, l: &mut [f32], r: &mut [f32], frames: usize) {
        let mask = self.l.len() - 1;
        for (x, y) in l.iter_mut().zip(r.iter_mut()) {
            self.l[self.at] = *x;
            self.r[self.at] = *y;
            let from = (self.at + self.l.len() - frames) & mask;
            *x = self.l[from];
            *y = self.r[from];
            self.at = (self.at + 1) & mask;
        }
    }

    pub fn clear(&mut self) {
        self.l.fill(0.0);
        self.r.fill(0.0);
    }
}

/// What a delay line sits on: a track's way out to its parent, or a send.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Edge {
    Out(TrackId),
    Send(SendId),
}

struct Instance {
    kind: FxKind,
    cell: FxCell,
    latency: usize,
}

/// A running instance as a plan uses it.
pub(crate) struct Made {
    pub cell: FxCell,
    pub latency: usize,
    pub params: Vec<(u32, f64)>,
}

pub struct Rack {
    factory: FxFactory,
    rate: f64,
    fx: HashMap<FxId, Instance>,
    /// Each line with the most frames it can delay by.
    delays: HashMap<Edge, (DelayCell, usize)>,
    used_fx: HashSet<FxId>,
    used_delays: HashSet<Edge>,
}

impl Default for Rack {
    fn default() -> Self {
        Self::new(builtins())
    }
}

impl Rack {
    pub fn new(factory: FxFactory) -> Self {
        Self {
            factory,
            rate: 0.0,
            fx: HashMap::new(),
            delays: HashMap::new(),
            used_fx: HashSet::new(),
            used_delays: HashSet::new(),
        }
    }

    /// Makes processors with `factory` from now on; the instances made so far go.
    pub fn set_factory(&mut self, factory: FxFactory) {
        self.factory = factory;
        self.fx.clear();
    }

    /// Starts a compile at `rate`. Instances prepared for another rate are dropped.
    pub(crate) fn begin(&mut self, rate: f64) {
        if rate != self.rate {
            self.fx.clear();
            self.delays.clear();
            self.rate = rate;
        }
        self.used_fx.clear();
        self.used_delays.clear();
    }

    /// Ends a compile: what it did not use goes.
    pub(crate) fn end(&mut self) {
        let (used_fx, used_delays) = (&self.used_fx, &self.used_delays);
        self.fx.retain(|id, _| used_fx.contains(id));
        self.delays.retain(|edge, _| used_delays.contains(edge));
    }

    /// The instance for `slot`: the one it had, or a new one, prepared and set up. A slot
    /// whose id was already used in this compile (a document that copied one) gets an
    /// instance of its own that is not kept.
    pub(crate) fn fx(&mut self, slot: &FxSlot) -> Option<Made> {
        let params = param_ids(&slot.kind);
        let twice = !self.used_fx.insert(slot.id);
        if !twice && let Some(instance) = self.fx.get(&slot.id).filter(|i| i.kind.name() == slot.kind.name()) {
            return Some(Made { cell: instance.cell.clone(), latency: instance.latency, params });
        }
        let mut fx = (self.factory)(&slot.kind)?;
        fx.prepare(self.rate, MAX_BLOCK);
        for (id, value) in &params {
            fx.set_param(*id, *value);
        }
        fx.reset();
        let latency = fx.latency();
        let cell = Arc::new(Rt::new(fx));
        if !twice {
            self.fx.insert(slot.id, Instance { kind: slot.kind.clone(), cell: cell.clone(), latency });
        }
        Some(Made { cell, latency, params })
    }

    /// The delay line on `edge`, long enough for `frames`; none when nothing is delayed.
    pub(crate) fn delay(&mut self, edge: Edge, frames: usize) -> Option<DelayCell> {
        if frames == 0 {
            return None;
        }
        self.used_delays.insert(edge);
        if self.delays.get(&edge).is_none_or(|(_, most)| *most < frames) {
            let line = Delay::new(frames);
            let most = line.l.len() - 1;
            self.delays.insert(edge, (Arc::new(Rt::new(line)), most));
        }
        self.delays.get(&edge).map(|(line, _)| line.clone())
    }
}

/// Every parameter of a processor as `set_param` takes it. A built-in Moody knows gets
/// all of its parameters, stored or default, so that one taken out of the document goes
/// back to its default. One it does not know (a test's) numbers its stored parameters in
/// name order.
pub(crate) fn param_ids(kind: &FxKind) -> Vec<(u32, f64)> {
    match kind {
        FxKind::Builtin { name, params } => match builtin(name) {
            Some(b) => b.params.iter().map(|p| (p.id, params.get(p.name).copied().unwrap_or(p.default))).collect(),
            None => params.values().enumerate().map(|(i, v)| (i as u32, *v)).collect(),
        },
    }
}
