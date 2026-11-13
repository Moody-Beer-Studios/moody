//! What Moody knows about a plug-in without hosting it: the scan's results, which are cached and
//! cross the helper process as JSON.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// One plug-in in a bundle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginInfo {
    /// The `.clap` bundle (or file) it lives in.
    pub bundle: PathBuf,
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub description: String,
    /// CLAP feature tags such as `audio-effect`, `instrument`, `reverb`.
    pub features: Vec<String>,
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

    pub(crate) fn judge(&mut self) {
        self.not_an_effect = if self.audio_outputs.is_empty() {
            Some("it has no audio output".into())
        } else if !self.audio_inputs.iter().any(|p| p.main)
            && (self.note_inputs > 0 || self.features.iter().any(|f| f == "instrument"))
        {
            // An instrument may take audio on a side port (Surge XT does); without a main input
            // it is still an instrument.
            Some("it is an instrument, and instruments are not hosted yet".into())
        } else {
            None
        };
    }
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

/// A parameter as the plug-in describes it. Values are plain, in `min..=max`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamInfo {
    pub id: u32,
    pub name: String,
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
