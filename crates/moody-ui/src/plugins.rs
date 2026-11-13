//! The window's side of plug-ins. The host (`moody_plugins::Plugins`) does the work; here it
//! is started, run each frame, has its states written into the document before an action
//! or a save, and offers its effects in the palette, one line each, which run `fx.add`.

use crate::app::App;
use crate::commands::Entry;
use moody_model::FxId;
use moody_plugins::{Plugins, ScanConfig};
use serde_json::json;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// What the id of a palette line that adds an effect starts with; the effect's key follows.
pub(crate) const EFFECT: &str = "effect:";

/// The host, with the scan of `dirs` starting in the background and its cache in
/// `cache_dir`, beside the peaks.
pub(crate) fn start(dirs: Vec<PathBuf>, cache_dir: &Path) -> Plugins {
    Plugins::new(ScanConfig::new(dirs, cache_dir))
}

/// `text` for as long as the process runs, kept once: the palette's lines are `'static`,
/// and the effects are few and change only with a scan.
fn keep(text: String) -> &'static str {
    static KEPT: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let kept = kept.get_or_insert_with(HashSet::new);
    if let Some(text) = kept.get(text.as_str()) {
        return text;
    }
    let text: &'static str = Box::leak(text.into_boxed_str());
    kept.insert(text);
    text
}

impl App {
    /// The plug-ins: what can be added, the running ones' parameters, whether a slot's is
    /// missing.
    pub fn plugins(&self) -> &Plugins {
        &self.plugins
    }

    pub fn plugins_mut(&mut self) -> &mut Plugins {
        &mut self.plugins
    }

    /// Each frame, after the engine's tick.
    pub(crate) fn tick_plugins(&mut self) {
        let messages = self.plugins.tick(&mut self.session, &mut self.engine);
        if let Some(last) = messages.into_iter().last() {
            self.message = last;
        }
    }

    /// Before an action runs or the project is saved: what the plug-ins hold now goes into
    /// the document, so that a duplicate, a copy or the file has it.
    pub(crate) fn store_plugin_states(&mut self) {
        self.plugins.store_states(&mut self.session);
    }

    /// A palette line for every effect there is to add: "Add Test Gain (Moody)".
    pub(crate) fn effect_entries(&self) -> Vec<Entry> {
        let enabled = !self.session.view().selection.tracks.is_empty();
        self.plugins
            .effects()
            .into_iter()
            .map(|e| Entry {
                id: keep(format!("{EFFECT}{}", e.key)),
                title: keep(format!("Add {} ({})", e.name, e.vendor)),
                also: keep(format!("fx, effect, plug-in, insert, {}", e.vendor)),
                params: &[],
                enabled,
                via: None,
            })
            .collect()
    }

    /// Opens the editor window of the plug-in in slot `fx`; false when it has none to open.
    /// No editor yet: this is where the window lands.
    pub fn open_plugin_editor(&mut self, _fx: FxId) -> bool {
        false
    }

    /// Opens the plug-in's editor, or says why it did not open.
    pub(crate) fn open_editor_of(&mut self, fx: FxId) {
        if !self.open_plugin_editor(fx) {
            let name = crate::mixer::fx_title(self, fx).unwrap_or_else(|| "the plug-in".into());
            self.message = format!("“{name}” has no editor window to open");
        }
    }

    /// Runs a palette line of `effect_entries`; false when `id` is not one.
    pub(crate) fn add_effect(&mut self, id: &str) -> bool {
        let Some(kind) = id.strip_prefix(EFFECT) else { return false };
        self.act("fx.add", json!({ "kind": kind }));
        true
    }
}
