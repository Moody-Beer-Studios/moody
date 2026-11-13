//! Processors in a chain. Built-ins and hosted plug-ins implement the same trait, so the
//! engine does not care which it runs (ARCHITECTURE §8). Built-ins also describe their
//! parameters, so that Moody can draw them.

/// A stereo processor. The engine owns it on the audio thread once it is in a plan.
pub trait Fx: Send {
    /// Off the audio thread, before first use and when the rate changes.
    fn prepare(&mut self, rate: f64, max_block: usize);
    /// Stereo, in place. Never allocates, locks or blocks.
    fn process(&mut self, l: &mut [f32], r: &mut [f32]);
    /// Frames of delay the processor adds.
    fn latency(&self) -> usize {
        0
    }
    /// Seconds it keeps sounding after its input ends.
    fn tail(&self) -> f64 {
        0.0
    }
    fn reset(&mut self);
    /// Safe on the audio thread.
    fn set_param(&mut self, id: u32, value: f64);
    /// On the audio thread in place of `process` while the graph does not run, so that a
    /// hosted plug-in still takes in parameters set from its window or a strip.
    fn idle(&mut self) {}
}

/// What a parameter's number means, for drawing it and its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Db,
    Percent,
    /// 0 is off, 1 is on.
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamDesc {
    /// What `Fx::set_param` takes.
    pub id: u32,
    /// What the document stores it under; stable.
    pub name: &'static str,
    /// Shown.
    pub title: &'static str,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub unit: Unit,
}

/// A built-in processor: what the document calls it and what it can be set to.
#[derive(Clone, Copy, Debug)]
pub struct Builtin {
    pub name: &'static str,
    pub title: &'static str,
    pub params: &'static [ParamDesc],
    make: fn() -> Box<dyn Fx>,
}

impl Builtin {
    /// A new instance, with every parameter at its default.
    pub fn make(&self) -> Box<dyn Fx> {
        (self.make)()
    }

    pub fn param(&self, name: &str) -> Option<&'static ParamDesc> {
        self.params.iter().find(|p| p.name == name)
    }
}

pub const BUILTINS: &[Builtin] =
    &[Builtin { name: "utility", title: "Utility", params: utility::PARAMS, make: || Box::new(utility::Utility::default()) }];

pub fn builtin(name: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|b| b.name == name)
}

/// How long a level change takes, so that moving a fader does not click.
const GLIDE_SECS: f64 = 0.02;

/// A value that moves to where it is set in equal steps over `GLIDE_SECS`.
#[derive(Clone, Copy, Debug, Default)]
struct Glide {
    now: f32,
    target: f32,
    step: f32,
    steps: u32,
    len: u32,
}

impl Glide {
    fn new(value: f32) -> Self {
        Self { now: value, target: value, step: 0.0, steps: 0, len: 1 }
    }

    fn prepare(&mut self, rate: f64) {
        self.len = ((GLIDE_SECS * rate) as u32).max(1);
    }

    fn set(&mut self, value: f32) {
        self.target = value;
        self.steps = self.len;
        self.step = (value - self.now) / self.len as f32;
    }

    fn snap(&mut self) {
        self.now = self.target;
        self.steps = 0;
    }

    fn next(&mut self) -> f32 {
        if self.steps > 0 {
            self.steps -= 1;
            self.now = if self.steps == 0 { self.target } else { self.now + self.step };
        }
        self.now
    }

    fn still(&self) -> bool {
        self.steps == 0
    }
}

pub mod utility {
    //! Gain, width, mono and polarity per channel (DESIGN §11).

    use super::{Fx, Glide, ParamDesc, Unit};
    use crate::db_to_gain;

    pub const GAIN: u32 = 0;
    pub const WIDTH: u32 = 1;
    pub const MONO: u32 = 2;
    pub const PHASE_LEFT: u32 = 3;
    pub const PHASE_RIGHT: u32 = 4;

    pub const PARAMS: &[ParamDesc] = &[
        ParamDesc { id: GAIN, name: "gain", title: "Gain", min: -60.0, max: 24.0, default: 0.0, unit: Unit::Db },
        ParamDesc { id: WIDTH, name: "width", title: "Width", min: 0.0, max: 200.0, default: 100.0, unit: Unit::Percent },
        ParamDesc { id: MONO, name: "mono", title: "Mono", min: 0.0, max: 1.0, default: 0.0, unit: Unit::Toggle },
        ParamDesc {
            id: PHASE_LEFT,
            name: "phase_left",
            title: "Invert left",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: Unit::Toggle,
        },
        ParamDesc {
            id: PHASE_RIGHT,
            name: "phase_right",
            title: "Invert right",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: Unit::Toggle,
        },
    ];

    /// Polarity first, then width (mid and side, where mono is width 0), then gain. Gain
    /// and width glide; mono and polarity switch at once.
    pub struct Utility {
        gain: Glide,
        width: Glide,
        mono: bool,
        flip: [bool; 2],
    }

    impl Default for Utility {
        fn default() -> Self {
            Self { gain: Glide::new(1.0), width: Glide::new(1.0), mono: false, flip: [false; 2] }
        }
    }

    impl Fx for Utility {
        fn prepare(&mut self, rate: f64, _max_block: usize) {
            self.gain.prepare(rate);
            self.width.prepare(rate);
        }

        fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
            let sign = |flip: bool| if flip { -1.0 } else { 1.0 };
            let (sl, sr) = (sign(self.flip[0]), sign(self.flip[1]));
            let unit = self.gain.still() && self.width.still() && self.gain.now == 1.0 && self.width.now == 1.0;
            if unit && !self.mono {
                if sl < 0.0 {
                    l.iter_mut().for_each(|x| *x = -*x);
                }
                if sr < 0.0 {
                    r.iter_mut().for_each(|x| *x = -*x);
                }
                return;
            }
            for (x, y) in l.iter_mut().zip(r.iter_mut()) {
                let (a, b) = (sl * *x, sr * *y);
                let (gain, width) = (self.gain.next(), self.width.next());
                let width = if self.mono { 0.0 } else { width };
                let (mid, side) = (0.5 * (a + b), 0.5 * (a - b) * width);
                *x = gain * (mid + side);
                *y = gain * (mid - side);
            }
        }

        fn reset(&mut self) {
            self.gain.snap();
            self.width.snap();
        }

        fn set_param(&mut self, id: u32, value: f64) {
            match id {
                GAIN => self.gain.set(db_to_gain(value)),
                WIDTH => self.width.set((value / 100.0).max(0.0) as f32),
                MONO => self.mono = value >= 0.5,
                PHASE_LEFT => self.flip[0] = value >= 0.5,
                PHASE_RIGHT => self.flip[1] = value >= 0.5,
                _ => {}
            }
        }
    }
}
