//! Moody's plug-in host: CLAP bundles are scanned in a helper process (`moody-scan`) so a bad
//! one cannot take the app down, the results are cached, and a scanned plug-in is hosted as an
//! [`Fx`] with a main-thread [`PluginHandle`] beside it.

mod bundle;
mod host;
mod info;
mod plugin;
pub mod process;
mod scan;

pub use info::{ParamInfo, PluginInfo, PortInfo};
pub use plugin::{ClapFx, ParamChange, PluginHandle, Tick, describe_bundle};
pub use process::Fx;
pub use scan::{
    BundleScan, Outcome, Progress, Scan, ScanConfig, ScanReport, default_dirs, default_helper, find_bundles, load_cache,
};

/// Why a plug-in could not be loaded or did not do what was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginError(pub String);

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PluginError {}
