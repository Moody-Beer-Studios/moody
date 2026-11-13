//! Moody's plug-in host: CLAP and VST3 bundles are scanned in a helper process (`moody-scan`)
//! so a bad one cannot take the app down, the results are cached, and a scanned plug-in is
//! hosted as an [`Fx`] with a main-thread [`PluginHandle`] beside it, whatever its format
//! (`handle.rs`). [`Plugins`] is what the app holds: the scan, the handles of the plug-ins in
//! the project, and the factory the engine makes them with. A plug-in's editor opens in a
//! window of Moody's (macOS only).

mod bundle;
mod editor;
mod handle;
mod host;
mod info;
mod load;
mod plugin;
mod plugins;
mod render;
mod scan;
mod vst3;
mod window;

pub use editor::Place;
pub use handle::{PluginFx, PluginHandle, describe_bundle, format_of};
pub use host::Waker;
pub use info::{ParamInfo, PluginInfo, PortInfo};
pub use load::{LoadStep, PluginLoad};
pub use moody_dsp::fx::Fx;
pub use moody_model::PluginFormat;
pub use plugin::{ParamChange, Tick};
pub use plugins::{Effect, Plugins};
pub use render::{Headless, RenderPlugins, RenderTask, headless};
pub use scan::{
    BundleScan, Outcome, Progress, SERVE_SCAN, Scan, ScanConfig, ScanReport, default_dirs, default_helper, find_bundles,
    load_cache, prime_cache, scan_and_exit, serve_scan_if_asked,
};
pub use window::keep_editors_off_screen;

/// Why a plug-in could not be loaded or did not do what was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginError(pub String);

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PluginError {}
