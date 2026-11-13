//! What Moody knows about a plug-in without hosting it: the scan's results, which are cached and
//! cross the helper process as JSON.

use std::path::PathBuf;

use moody_model::PluginFormat;
use serde::{Deserialize, Serialize};

/// One plug-in in a bundle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginInfo {
    /// Scans cached before VST3 was hosted have only CLAP plug-ins.
    #[serde(default = "clap")]
    pub format: PluginFormat,
    /// The `.clap` or `.vst3` bundle (or file) it lives in.
    pub bundle: PathBuf,
    /// CLAP's id, or a VST3 class id as 32 hex digits.
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub description: String,
    /// CLAP feature tags such as `audio-effect`, `instrument`, `reverb`; VST3
    /// sub-categories such as `Fx`, `Instrument`, `Reverb`.
    pub features: Vec<String>,
    /// Empty for a VST3 plug-in until it is loaded: its scan does not instantiate it.
    pub audio_inputs: Vec<PortInfo>,
    pub audio_outputs: Vec<PortInfo>,
    pub note_inputs: u32,
    pub note_outputs: u32,
    /// Why it cannot be used as an effect yet, if it cannot.
    pub not_an_effect: Option<String>,
}

impl PluginInfo {
    /// Whether it can be put in an effect chain: it has audio out, and it is not an instrument
    /// without a main audio input.
    pub fn is_effect(&self) -> bool {
        self.not_an_effect.is_none()
    }

    fn is_instrument(&self) -> bool {
        self.features.iter().any(|f| f.eq_ignore_ascii_case("instrument"))
    }

    pub(crate) fn judge(&mut self) {
        self.not_an_effect = if self.audio_outputs.is_empty() {
            Some("it has no audio output".into())
        } else if !self.audio_inputs.iter().any(|p| p.main) && (self.note_inputs > 0 || self.is_instrument()) {
            // An instrument may take audio on a side port (Surge XT does); without a main input
            // it is still an instrument.
            Some("it is an instrument, and instruments are not hosted yet".into())
        } else {
            None
        };
    }

    /// What a VST3 scan can tell without making an instance: its sub-categories. One that
    /// says it is an instrument and not an effect is taken at its word; whether the rest
    /// have the buses an effect needs is found when one is loaded.
    pub(crate) fn judge_by_category(&mut self) {
        let fx = self.features.iter().any(|f| f.eq_ignore_ascii_case("fx"));
        self.not_an_effect =
            (self.is_instrument() && !fx).then(|| "it is an instrument, and instruments are not hosted yet".into());
    }
}

fn clap() -> PluginFormat {
    PluginFormat::Clap
}

/// An audio port.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortInfo {
    pub name: String,
    pub channels: u32,
    /// The main port carries the signal; others are side-chains or extra outputs.
    pub main: bool,
    /// `mono`, `stereo` or another layout the plug-in names.
    pub port_type: Option<String>,
}

/// A parameter as the plug-in describes it. Values are in `min..=max`, and linear there as
/// the plug-in sees them, so that a control can drag across the range evenly and step by 1
/// when stepped: CLAP's plain values; for VST3 the normalised value, times the step count
/// when it has steps. What a value means is the plug-in's to say (`param_text`).
#[derive(Debug, Clone, PartialEq)]
pub struct ParamInfo {
    pub id: u32,
    pub name: String,
    /// What VST3 shows after its value, such as `dB`; empty for CLAP, whose text has it.
    pub units: String,
    /// A path like `Oscillators/Osc 1` that groups parameters; empty when flat.
    pub module: String,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub stepped: bool,
    pub hidden: bool,
    pub read_only: bool,
    pub bypass: bool,
    pub automatable: bool,
    pub is_enum: bool,
}
