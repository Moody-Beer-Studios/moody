//! The plug-ins of a running Moody, held on its main thread (the window's, or a test's): the
//! scan, a handle for every plug-in the engine runs, and the factories that make instances
//! for the engine and for renders. It needs no window.
//!
//! Where a plug-in's settings live: while its slot runs, in the running instance. The slot's
//! `state` in the document is a copy, written by `store_states` before the project is saved
//! and before every action (so that a duplicate or a copy carries it), and read when an
//! instance is made. Undo never changes a plug-in's settings: a tweak is not an undo step,
//! and a document an undo brings back with older state gets the running state again at the
//! next `store_states`. A slot that leaves the plan (removed, or in a composition not being
//! played) keeps the state its instance had when it went, so an undo or a switch back finds
//! it as it was.
//!
//! The editor window (`clap.gui`) belongs here too: it needs the handle (`with_handle`) on
//! this thread, and its timers and fds driven from `tick`.

use crate::scan::{Scan, ScanConfig, ScanReport, load_cache};
use crate::{ParamChange, ParamInfo, PluginHandle, PluginInfo, Progress};
use moody_core::{InstalledPlugin, Session};
use moody_dsp::fx::{BUILTINS, Fx};
use moody_engine::{Engine, FxFactory, KernelCache, Media, Quality, Rack, compile_in, make_builtin, render};
use moody_model::{CompositionId, FxId, FxKind, FxSlot, PluginFormat, Project, base64};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

/// Something that can go in a chain: one of Moody's own, or a scanned plug-in.
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    /// What `fx.add` takes as its `kind`.
    pub key: String,
    pub name: String,
    pub vendor: String,
    /// What the scan found out about it; none for a built-in.
    pub plugin: Option<PluginInfo>,
}

/// See the module's comment.
pub struct Plugins {
    inner: Rc<RefCell<Inner>>,
    config: ScanConfig,
    scan: Option<Scan>,
    /// Whether the user asked for the scan that runs, so its end is worth a word.
    asked: bool,
    /// What `fx.add` offers, as last worked out from a scan.
    installed: Vec<InstalledPlugin>,
    /// The slots whose missing plug-in the user has been told about.
    told: HashSet<FxId>,
}

struct Inner {
    report: ScanReport,
    live: HashMap<FxId, Live>,
    /// Handles whose slot has a newer instance, kept until their audio half is gone.
    dying: Vec<PluginHandle>,
    /// The state (base64) a slot's instance had when it went.
    kept: HashMap<FxId, String>,
    /// Why a slot's plug-in could not be made. Not tried again until the next scan.
    missing: HashMap<FxId, String>,
    /// The document revision `store_states` last brought up to date.
    stored_at: Option<u64>,
}

/// A running plug-in.
struct Live {
    handle: PluginHandle,
    /// The parameters a user can change: a change to one is a change of settings.
    settable: HashSet<u32>,
    /// Its settings changed since its state was last taken.
    dirty: bool,
    /// Its state as last taken or read (base64): what the document should hold.
    written: Option<String>,
    /// It asked for a restart, which the engine has not finished yet.
    restarting: bool,
    /// Set from here (`set_param`) since the last `tick`.
    set: bool,
}

fn settable(handle: &PluginHandle) -> HashSet<u32> {
    handle.params().iter().filter(|p| !p.read_only).map(|p| p.id).collect()
}

impl Inner {
    /// The instance for `slot`, with the newest settings there are: a running instance's
    /// (when the engine makes one again, at a new rate), else those of the one that went,
    /// else the document's.
    fn make(&mut self, slot: &FxSlot) -> Option<Box<dyn Fx>> {
        let FxKind::Plugin { format: PluginFormat::Clap, id, name, state: stored } = &slot.kind else {
            return make_builtin(&slot.kind);
        };
        if self.missing.contains_key(&slot.id) {
            return None;
        }
        let info = match self.report.find(id) {
            Some(info) if info.is_effect() => info.clone(),
            Some(info) => {
                let why = info.not_an_effect.clone().unwrap_or_default();
                return self.miss(slot.id, format!("“{name}” cannot be used as an effect: {why}"));
            }
            None => return self.miss(slot.id, format!("“{name}” ({id}) is not installed; its slot passes the sound through")),
        };
        let written = match self.live.remove(&slot.id) {
            Some(old) => {
                let state = old.handle.save_state().ok().map(|b| base64::encode(&b)).or(old.written);
                self.dying.push(old.handle);
                state
            }
            None => self.kept.remove(&slot.id).or_else(|| stored.clone()),
        };
        let mut handle = match PluginHandle::open(&info) {
            Ok(handle) => handle,
            Err(e) => return self.miss(slot.id, format!("“{name}” could not be loaded: {e}")),
        };
        if let Some(bytes) = written.as_deref().map(base64::decode) {
            // A state it cannot read is kept in the document as it is, for a version of the
            // plug-in that can.
            if let Err(e) = bytes.map_err(|e| e.to_string()).and_then(|b| handle.load_state(&b).map_err(|e| e.0)) {
                eprintln!("“{name}” starts with its own settings: {e}");
            }
        }
        let fx = handle.take_fx()?;
        let settable = settable(&handle);
        self.live.insert(slot.id, Live { handle, settable, dirty: false, written, restarting: false, set: false });
        Some(Box::new(fx))
    }

    fn miss(&mut self, id: FxId, why: String) -> Option<Box<dyn Fx>> {
        self.missing.insert(id, why);
        None
    }
}

/// Every plug-in slot of the project and the state it holds.
fn stored_states(project: &Project) -> HashMap<FxId, Option<&String>> {
    let mut out = HashMap::new();
    for composition in &project.compositions {
        let tracks = composition.tracks_flat();
        let chains = tracks.iter().map(|(t, _)| &t.props.fx).chain([&composition.props.master.fx]);
        for slot in chains.flatten() {
            if let FxKind::Plugin { state, .. } = &slot.kind {
                out.insert(slot.id, state.as_ref());
            }
        }
    }
    out
}

impl Plugins {
    /// What the last scan found, at once from the cache, while a new scan starts in the
    /// background.
    pub fn new(config: ScanConfig) -> Plugins {
        let report = load_cache(&config.cache_dir).unwrap_or_default();
        let inner = Inner {
            report,
            live: HashMap::new(),
            dying: Vec::new(),
            kept: HashMap::new(),
            missing: HashMap::new(),
            stored_at: None,
        };
        let mut plugins = Plugins {
            inner: Rc::new(RefCell::new(inner)),
            scan: Some(Scan::start(config.clone())),
            config,
            asked: false,
            installed: Vec::new(),
            told: HashSet::new(),
        };
        plugins.installed = plugins.list_installed();
        plugins
    }

    /// Scans again, opening the bundles that failed last time too.
    pub fn rescan(&mut self) {
        let mut config = self.config.clone();
        config.retry_bad = true;
        self.scan = Some(Scan::start(config));
        self.asked = true;
    }

    /// How far the scan has got, while one runs.
    pub fn scanning(&mut self) -> Option<Progress> {
        self.scan.as_mut().map(|s| s.poll().clone())
    }

    /// Whether a scan runs, or has finished and `tick` has not taken it in yet: what is
    /// offered may still grow.
    pub fn is_scanning(&self) -> bool {
        self.scan.is_some()
    }

    /// Waits for the scan that runs, for tests and tools; the next `tick` takes in what it
    /// found.
    pub fn wait_for_scan(&mut self) {
        while self.scan.as_mut().is_some_and(|s| !s.poll().finished) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn finish(&mut self, report: ScanReport) {
        let mut inner = self.inner.borrow_mut();
        inner.report = report;
        inner.missing.clear();
        drop(inner);
        self.installed = self.list_installed();
    }

    fn list_installed(&self) -> Vec<InstalledPlugin> {
        let inner = self.inner.borrow();
        let mut seen = HashSet::new();
        let effects = inner.report.plugins().filter(|p| p.is_effect() && seen.insert(p.id.clone()));
        effects
            .map(|p| InstalledPlugin {
                format: PluginFormat::Clap,
                id: p.id.clone(),
                name: p.name.clone(),
                vendor: p.vendor.clone(),
            })
            .collect()
    }

    /// Everything that can go in a chain: Moody's own, then the plug-ins by name.
    pub fn effects(&self) -> Vec<Effect> {
        let inner = self.inner.borrow();
        let own =
            BUILTINS.iter().map(|b| Effect { key: b.name.into(), name: b.title.into(), vendor: "Moody".into(), plugin: None });
        let mut plugins: Vec<Effect> = self
            .installed
            .iter()
            .map(|p| Effect {
                key: FxKind::plugin(p.format, &p.id, "").key(),
                name: p.name.clone(),
                vendor: p.vendor.clone(),
                plugin: inner.report.find(&p.id).cloned(),
            })
            .collect();
        plugins.sort_by_key(|e| (e.name.to_lowercase(), e.vendor.to_lowercase()));
        own.chain(plugins).collect()
    }

    /// What the engine makes fx with: Moody's own, and the plug-ins, whose handles stay
    /// here. Give it to `Engine::set_fx_factory`.
    pub fn factory(&self) -> FxFactory {
        let inner = Rc::downgrade(&self.inner);
        Rc::new(move |slot: &FxSlot| match &slot.kind {
            FxKind::Builtin { .. } => make_builtin(&slot.kind),
            FxKind::Plugin { .. } => inner.upgrade()?.borrow_mut().make(slot),
        })
    }

    /// A factory for a render: a fresh instance of every plug-in, with the settings the
    /// running one has now, so that the render owes nothing to what played before and the
    /// running instances are not touched. Its instances are made, activated and dropped on
    /// this thread, which the factory not being `Send` holds it to.
    pub fn render_factory(&self) -> FxFactory {
        let inner = self.inner.borrow();
        let report = inner.report.clone();
        let mut states: HashMap<FxId, Vec<u8>> = HashMap::new();
        for (id, live) in &inner.live {
            states.extend(live.handle.save_state().ok().map(|s| (*id, s)));
        }
        for (id, kept) in &inner.kept {
            states.extend(base64::decode(kept).ok().map(|s| (*id, s)));
        }
        Rc::new(move |slot: &FxSlot| {
            let FxKind::Plugin { format: PluginFormat::Clap, id, .. } = &slot.kind else { return make_builtin(&slot.kind) };
            let mut handle = PluginHandle::open(report.find(id).filter(|i| i.is_effect())?).ok()?;
            let state = states.get(&slot.id).cloned().or_else(|| slot.kind.plugin_state().and_then(Result::ok));
            if let Some(state) = state {
                let _ = handle.load_state(&state);
            }
            handle.take_fx().map(|fx| Box::new(fx) as Box<dyn Fx>)
        })
    }

    /// Renders `composition` from `from` to `to` seconds offline, plug-ins included (see
    /// `render_factory`): interleaved stereo at `rate`.
    pub fn render(
        &self,
        project: &Project,
        composition: CompositionId,
        media: &Media,
        rate: f64,
        from: f64,
        to: f64,
    ) -> Vec<f32> {
        let mut rack = Rack::new(self.render_factory());
        let mut kernels = KernelCache::default();
        let plan = compile_in(project, composition, media, rate, Quality::Offline, &mut kernels, &mut rack);
        render(Arc::new(plan), from, to)
    }

    /// Call every frame, after `Engine::tick`. Takes in a finished scan (and has the engine
    /// try again the plug-ins it could not make), tells `session` what can be added and
    /// that the project changed when a plug-in's settings did, restarts the plug-ins that
    /// ask for it, and lets go of those whose slots are gone. Returns what the user should
    /// be told.
    pub fn tick(&mut self, session: &mut Session, engine: &mut Engine) -> Vec<String> {
        let mut messages = Vec::new();
        let mut rebuild = false;
        if let Some(report) = self.scan.as_mut().and_then(|s| s.report().cloned()) {
            self.scan = None;
            if std::mem::take(&mut self.asked) {
                let bad = report.bad().count();
                let effects = report.plugins().filter(|p| p.is_effect()).count();
                let s = |n: usize| if n == 1 { "" } else { "s" };
                messages.push(match bad {
                    0 => format!("Found {effects} plug-in effect{}", s(effects)),
                    _ => format!("Found {effects} plug-in effect{}; {bad} bundle{} could not be loaded", s(effects), s(bad)),
                });
            }
            self.finish(report);
            rebuild = true;
        }
        if session.installed() != self.installed.as_slice() {
            session.set_installed(self.installed.clone());
        }
        let mut restarts = Vec::new();
        let mut touched = false;
        {
            let inner = &mut *self.inner.borrow_mut();
            for (id, live) in inner.live.iter_mut() {
                let tick = live.handle.tick();
                if tick.params_changed {
                    live.settable = settable(&live.handle);
                }
                live.restarting |= tick.restart;
                if live.restarting {
                    restarts.push(*id);
                }
                let set =
                    tick.param_changes.iter().any(|c| matches!(c, ParamChange::Value { id, .. } if live.settable.contains(id)));
                if tick.state_dirty || set || std::mem::take(&mut live.set) {
                    live.dirty = true;
                    touched = true;
                }
            }
            // An instance whose audio half is gone has left every plan: its slot is gone,
            // or not played. What it held is kept for when it comes back.
            let gone: Vec<FxId> = inner.live.iter().filter(|(_, l)| !l.handle.audio_alive()).map(|(id, _)| *id).collect();
            for id in gone {
                let live = inner.live.remove(&id).expect("just found");
                if let Some(state) = live.handle.save_state().ok().map(|b| base64::encode(&b)).or(live.written) {
                    inner.kept.insert(id, state);
                }
            }
            inner.dying.retain(PluginHandle::audio_alive);
            if self.scan.is_none() {
                for (id, why) in &inner.missing {
                    if self.told.insert(*id) {
                        messages.push(why.clone());
                    }
                }
            }
        }
        if touched {
            session.touch();
        }
        for id in restarts {
            if engine.restart_fx(id)
                && let Some(live) = self.inner.borrow_mut().live.get_mut(&id)
            {
                live.restarting = false;
            }
        }
        if rebuild {
            engine.rebuild();
        }
        messages
    }

    /// Writes the state of every plug-in whose settings the document does not have yet
    /// into its slot (`Session::store_fx_state`). Call it before saving, and before an
    /// action runs, so that what it copies is current. Not during a drag.
    pub fn store_states(&mut self, session: &mut Session) {
        if session.previewing() {
            return;
        }
        let inner = &mut *self.inner.borrow_mut();
        if !inner.live.values().any(|l| l.dirty) && inner.stored_at == Some(session.revision()) {
            return;
        }
        for live in inner.live.values_mut().filter(|l| l.dirty) {
            if let Ok(bytes) = live.handle.save_state() {
                live.written = Some(base64::encode(&bytes));
            }
            live.dirty = false;
        }
        let stored = stored_states(session.project());
        let live = inner.live.iter().filter_map(|(id, l)| Some((*id, l.written.as_ref()?)));
        let writes: Vec<(FxId, String)> = live
            .chain(inner.kept.iter().map(|(id, s)| (*id, s)))
            .filter(|(id, state)| stored.get(id).is_some_and(|now| *now != Some(*state)))
            .map(|(id, state)| (id, state.clone()))
            .collect();
        for (id, state) in writes {
            session.store_fx_state(id, Some(state));
        }
        inner.stored_at = Some(session.revision());
    }

    /// Why the plug-in of `slot` does not run, if it cannot: not installed, not an effect,
    /// failed to load. `None` for one that runs or can, and for a built-in Moody has.
    pub fn why_missing(&self, slot: &FxSlot) -> Option<String> {
        let (id, name) = match &slot.kind {
            FxKind::Builtin { name, .. } => {
                return make_builtin(&slot.kind).is_none().then(|| format!("this Moody has no built-in “{name}”"));
            }
            FxKind::Plugin { id, name, .. } => (id, name),
        };
        let inner = self.inner.borrow();
        if inner.live.contains_key(&slot.id) {
            return None;
        }
        if let Some(why) = inner.missing.get(&slot.id) {
            return Some(why.clone());
        }
        match inner.report.find(id) {
            Some(info) => info.not_an_effect.as_ref().map(|why| format!("“{name}” cannot be used as an effect: {why}")),
            None if self.scan.is_some() => Some(format!("“{name}” has not been found yet; the plug-ins are being scanned")),
            None => Some(format!("“{name}” ({id}) is not installed")),
        }
    }

    pub fn is_missing(&self, slot: &FxSlot) -> bool {
        self.why_missing(slot).is_some()
    }

    /// Whether an instance of the plug-in in slot `fx` is running.
    pub fn is_running(&self, fx: FxId) -> bool {
        self.inner.borrow().live.contains_key(&fx)
    }

    /// The parameters of the plug-in in slot `fx`, as it describes them; empty when it does
    /// not run.
    pub fn params(&self, fx: FxId) -> Vec<ParamInfo> {
        self.with_handle(fx, |h| h.params()).unwrap_or_default()
    }

    /// The value a parameter has now.
    pub fn param_value(&self, fx: FxId, param: u32) -> Option<f64> {
        self.with_handle(fx, |h| h.param_value(param)).flatten()
    }

    /// The plug-in's own text for a value of a parameter, such as "-6.0 dB".
    pub fn param_text(&self, fx: FxId, param: u32, value: f64) -> Option<String> {
        self.with_handle(fx, |h| h.param_text(param, value)).flatten()
    }

    /// Sets a parameter of the plug-in in slot `fx`, as a strip's control does: it is
    /// heard with the next block and the project has changed. Not an undo step.
    pub fn set_param(&mut self, fx: FxId, param: u32, value: f64) -> bool {
        let mut inner = self.inner.borrow_mut();
        let Some(live) = inner.live.get_mut(&fx) else { return false };
        live.handle.set_param(param, value);
        live.set = true;
        true
    }

    /// The handle of the plug-in in slot `fx`, for what this does not wrap (its editor
    /// window, later). `f` must not compile the engine: the factory needs what is lent here.
    pub fn with_handle<R>(&self, fx: FxId, f: impl FnOnce(&mut PluginHandle) -> R) -> Option<R> {
        self.inner.borrow_mut().live.get_mut(&fx).map(|live| f(&mut live.handle))
    }
}
