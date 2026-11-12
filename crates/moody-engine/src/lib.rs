//! Moody's audio engine. A composition is compiled into an immutable plan for one sample
//! rate; a processor plays the plan on the audio thread, or renders it offline. Positions
//! are seconds until the last moment, so no rate is special (E-1, E-2).

mod click;
mod device;
mod engine;
mod latency;
mod media;
mod plan;
mod processor;
mod recorder;

pub use device::Load;
pub use engine::{Engine, Event};
pub use latency::{Probe, probe, round_trip};
pub use media::{Audio, Media, save_wav};
pub use moody_dsp::resample::Quality;
pub use plan::{KernelCache, Plan, RecordMute, compile, compile_auditioning, compile_with};
pub use processor::{Cmd, Control, MAX_BLOCK, Processor, Shared, render};
pub use recorder::{Feed, Recorder, Sync, Take, TakeSpec};

use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct Error(pub String);

impl Error {
    pub(crate) fn from_display(e: impl fmt::Display) -> Self {
        Error(e.to_string())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}
