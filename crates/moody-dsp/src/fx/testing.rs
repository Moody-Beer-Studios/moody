//! A built-in with two versions, for the tests of versions while no real one has a second. Only
//! with the feature `testing`, which only tests turn on; it is not in `BUILTINS`, so nothing
//! offers it.

use super::{Builtin, Fx, ParamDesc, Unit, Version};

pub const TWO: &str = "test.two";

const GAIN: ParamDesc = ParamDesc::new(0, "gain", "Gain", -24.0, 24.0, 0.0, Unit::Db);
const SHAPE: ParamDesc = ParamDesc::new(1, "shape", "Shape", 0.0, 100.0, 35.0, Unit::Percent);

/// Version 2: plays what it hears at its gain, and has a value the first has not.
pub(super) const NEWEST: Builtin =
    Builtin { name: TWO, title: "Two", params: &[GAIN, SHAPE], make: || Box::new(Level { whole: 1.0, gain: 1.0 }) };

/// Version 1: half as loud.
const FIRST: Builtin = Builtin { name: TWO, title: "Two", params: &[GAIN], make: || Box::new(Level { whole: 0.5, gain: 1.0 }) };

pub(super) const VERSIONS: &[Version] = &[
    Version { number: 2, moody: "0.2.0", news: "Twice as loud; Shape is new", before: None },
    Version { number: 1, moody: "0.1.0-alpha.3", news: "The first", before: Some(FIRST) },
];

struct Level {
    whole: f32,
    gain: f32,
}

impl Fx for Level {
    fn prepare(&mut self, _rate: f64, _max_block: usize) {}
    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        l.iter_mut().chain(r).for_each(|x| *x *= self.whole * self.gain);
    }
    fn reset(&mut self) {}
    fn set_param(&mut self, id: u32, value: f64) {
        if id == GAIN.id {
            self.gain = 10f64.powf(value / 20.0) as f32;
        }
    }
}
