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
//! Plug-ins load in the background of the window. When the engine asks for a slot's instance
//! and there is none, a load starts (`PluginLoad`: the library on a worker thread, then one
//! main-thread phase per `tick`, never two loads in one frame) and the slot passes the sound
//! through meanwhile; once made and its settings restored, the instance goes to the engine
//! at the next `tick`, which compiles again, so that it is activated in a frame of its own
//! and its latency compensated. The settings a slot loads with stay the document's until
//! then: a save while it loads writes nothing over them.
//!
//! Editors open from here too (`open_editor`), on this thread, with their timers fired from
//! `tick`. An editor closes before its instance goes, whatever the reason; one whose slot
//! gets a new instance opens again on it. Where each slot's editor window was is kept for
//! the session.

use crate::scan::{Scan, ScanConfig, ScanReport, load_cache};
use crate::{LoadStep, ParamChange, ParamInfo, Place, PluginFx, PluginHandle, PluginInfo, PluginLoad, Progress, Waker};
use moody_core::{InstalledPlugin, Session};
use moody_dsp::fx::{BUILTINS, Fx};
use moody_engine::{Engine, FxFactory, KernelCache, Media, Quality, Rack, compile_in, make_builtin, render};
use moody_model::{CompositionId, FxId, FxKind, FxSlot, PluginFormat, Project, base64};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The shortest wait between frames that editors' timers ask for: a frame of the whole
/// window is not free, and on macOS editors keep their own animations going themselves.
const EDITOR_FRAME: Duration = Duration::from_millis(30);

/// Something that can go in a chain: one of Moody's own, or a scanned plug-in.
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    /// What `fx.add` takes as its `kind`.
    pub key: String,
    pub name: String,
    pub vendor: String,
    /// How it is hosted; none for a built-in. The same plug-in is often installed in two.
    pub format: Option<PluginFormat>,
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
    /// Presses of Space that editors did not use, since `take_editor_space`.
    space: u32,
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
    waker: Option<Waker>,
    /// Where each slot's editor window was last.
    places: HashMap<FxId, Place>,
    /// Slots whose editor was open when they got a new instance, and its title.
    reopen: Vec<(FxId, String)>,
    /// Plug-ins being loaded, in the order the engine asked for them.
    jobs: Vec<Job>,
    /// Loads asked for since none was under way, and how many of them are over.
    asked: usize,
    loaded: usize,
    /// Calls of `tick`, which tell a load made ready in this frame from one of an earlier.
    ticks: u64,
    /// Loads stand still (`pause_loads`).
    paused: bool,
}

/// A plug-in being loaded for a slot.
struct Job {
    id: FxId,
    /// What it loads: a slot that holds another plug-in by now starts again.
    kind: FxKind,
    name: String,
    /// The settings it starts with (base64): what the document holds for it meanwhile.
    state: Option<String>,
    stage: Stage,
}

enum Stage {
    /// Being made, a phase a frame.
    Loading(PluginLoad),
    /// Made; its settings are restored in the next frame.
    Restore(PluginHandle),
    /// For the engine to take, from the `tick` after the one it became ready in.
    Ready(PluginHandle, u64),
}

impl Job {
    /// Whether it has a phase to run on this thread now.
    fn due(&mut self) -> bool {
        match &mut self.stage {
            Stage::Loading(load) => load.due(),
            Stage::Restore(_) => true,
            Stage::Ready(..) => false,
        }
    }

    /// Whether its main-thread phases have begun.
    fn under_way(&self) -> bool {
        match &self.stage {
            Stage::Loading(load) => load.started(),
            Stage::Restore(_) | Stage::Ready(..) => true,
        }
    }

    fn ready(&self) -> bool {
        matches!(self.stage, Stage::Ready(..))
    }

    /// Ready since a `tick` before `now`.
    fn ready_before(&self, now: u64) -> bool {
        matches!(self.stage, Stage::Ready(_, at) if at < now)
    }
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
    /// The instance for `slot`, when it has loaded; else its load starts, and the slot passes
    /// the sound through until it is ready. It loads with the newest settings there are: a
    /// running instance's (when the engine makes one again, at a new rate), else those of the
    /// one that went, else the document's.
    fn make(&mut self, slot: &FxSlot) -> Option<Box<dyn Fx>> {
        let FxKind::Plugin { format, id, name, state: stored } = &slot.kind else {
            return make_builtin(&slot.kind);
        };
        if self.missing.contains_key(&slot.id) {
            return None;
        }
        if let Some(n) = self.jobs.iter().position(|j| j.id == slot.id) {
            if !self.jobs[n].kind.same_processor(&slot.kind) {
                // What it loads, and the settings it loads with, are another plug-in's.
                self.give_up(n, false);
            } else if self.jobs[n].ready_before(self.ticks) {
                return self.take(n);
            } else {
                return None;
            }
        }
        let info = match self.report.get(*format, id) {
            Some(info) if info.is_effect() => info.clone(),
            Some(info) => {
                let why = info.not_an_effect.clone().unwrap_or_default();
                return self.miss(slot.id, format!("“{name}” cannot be used as an effect: {why}"));
            }
            None => return self.miss(slot.id, format!("“{name}” ({id}) is not installed; its slot passes the sound through")),
        };
        let state = match self.live.remove(&slot.id) {
            Some(mut old) => {
                if let Some(title) = old.handle.editor_title().map(str::to_owned) {
                    self.places.extend(old.handle.editor_place().map(|p| (slot.id, p)));
                    old.handle.close_editor();
                    self.reopen.push((slot.id, title));
                }
                let state = old.handle.save_state().ok().map(|b| base64::encode(&b)).or(old.written);
                self.dying.push(old.handle);
                // Newer than the document's, maybe: the next `store_states` writes it.
                self.stored_at = None;
                state
            }
            None => self.kept.remove(&slot.id).or_else(|| stored.clone()),
        };
        let load = PluginLoad::start(&info, self.waker.clone());
        self.jobs.push(Job { id: slot.id, kind: slot.kind.clone(), name: name.clone(), state, stage: Stage::Loading(load) });
        self.asked += 1;
        None
    }

    /// The instance of a load that is ready, running from now on.
    fn take(&mut self, n: usize) -> Option<Box<dyn Fx>> {
        let job = self.jobs.remove(n);
        self.settle();
        let Stage::Ready(mut handle, _) = job.stage else { unreachable!("taken when ready") };
        let fx = handle.take_fx()?;
        handle.set_waker(self.waker.clone());
        let settable = settable(&handle);
        let live = Live { handle, settable, dirty: false, written: job.state, restarting: false, set: false };
        self.live.insert(job.id, live);
        Some(fx.boxed())
    }

    /// Runs the next phase of load `n`, if it has one to run now.
    fn step(&mut self, n: usize) {
        let mut job = self.jobs.remove(n);
        let name = job.name.clone();
        job.stage = match job.stage {
            Stage::Loading(mut load) => match load.step() {
                Ok(LoadStep::Waiting | LoadStep::Stepped) => Stage::Loading(load),
                // What a scan could not tell without loading it (a VST3 plug-in's buses) may
                // say it is no effect after all.
                Ok(LoadStep::Done(handle)) => match handle.info().not_an_effect.clone() {
                    Some(why) => return self.fail(job.id, job.state, format!("“{name}” cannot be used as an effect: {why}")),
                    None if job.state.is_some() => Stage::Restore(handle),
                    None => self.made_ready(handle),
                },
                Err(e) => return self.fail(job.id, job.state, format!("“{name}” could not be loaded: {e}")),
            },
            Stage::Restore(mut handle) => {
                let bytes = job.state.as_deref().map(base64::decode);
                // A state it cannot read is kept in the document as it is, for a version of
                // the plug-in that can.
                if let Some(Err(e)) =
                    bytes.map(|b| b.map_err(|e| e.to_string()).and_then(|b| handle.load_state(&b).map_err(|e| e.0)))
                {
                    eprintln!("“{name}” starts with its own settings: {e}");
                }
                self.made_ready(handle)
            }
            ready @ Stage::Ready(..) => ready,
        };
        self.jobs.insert(n, job);
    }

    fn made_ready(&mut self, handle: PluginHandle) -> Stage {
        self.loaded += 1;
        Stage::Ready(handle, self.ticks)
    }

    /// A load that failed leaves its slot missing, with why.
    fn fail(&mut self, id: FxId, state: Option<String>, why: String) {
        self.loaded += 1;
        self.missing.insert(id, why);
        if let Some(state) = state {
            self.kept.insert(id, state);
        }
        self.settle();
    }

    /// Gives up load `n`; its settings are kept for the slot when `keep`.
    fn give_up(&mut self, n: usize, keep: bool) {
        let job = self.jobs.remove(n);
        if !job.ready() {
            self.loaded += 1;
        }
        if let Some(state) = job.state.filter(|_| keep) {
            self.kept.insert(job.id, state);
        }
        self.settle();
    }

    /// Once no load is under way, the count starts again.
    fn settle(&mut self) {
        if self.jobs.is_empty() {
            (self.asked, self.loaded) = (0, 0);
        }
    }

    /// The load to give this frame's phase to: one under way first, so that a plug-in is
    /// finished before the next is started, then one on a selected track, then the first
    /// asked for.
    fn next(&mut self, selected: &HashSet<FxId>) -> Option<usize> {
        let due: Vec<usize> = (0..self.jobs.len()).filter(|&n| self.jobs[n].due()).collect();
        due.into_iter().min_by_key(|&n| (!self.jobs[n].under_way(), !selected.contains(&self.jobs[n].id), n))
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
            waker: None,
            places: HashMap::new(),
            reopen: Vec::new(),
            jobs: Vec::new(),
            asked: 0,
            loaded: 0,
            ticks: 0,
            paused: false,
        };
        let mut plugins = Plugins {
            inner: Rc::new(RefCell::new(inner)),
            scan: Some(Scan::start(config.clone())),
            config,
            asked: false,
            installed: Vec::new(),
            told: HashSet::new(),
            space: 0,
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
        let effects = inner.report.plugins().filter(|p| p.is_effect() && seen.insert((p.format, p.id.clone())));
        effects
            .map(|p| InstalledPlugin {
                format: p.format,
                id: p.id.clone(),
                name: p.name.clone(),
                vendor: p.vendor.clone(),
                instrument: p.is_instrument(),
                drums: p.is_drums(),
            })
            .collect()
    }

    /// The effects that can go in a chain: Moody's own, then the plug-ins by name.
    /// Instruments are `instruments`.
    pub fn effects(&self) -> Vec<Effect> {
        let own = BUILTINS.iter().map(|b| Effect {
            key: b.name.into(),
            name: b.title.into(),
            vendor: "Moody".into(),
            format: None,
            plugin: None,
        });
        own.chain(self.installed_of(false)).collect()
    }

    /// The instrument plug-ins, by name: what an instrument track is made with (M5).
    pub fn instruments(&self) -> Vec<Effect> {
        self.installed_of(true)
    }

    fn installed_of(&self, instruments: bool) -> Vec<Effect> {
        let inner = self.inner.borrow();
        let mut plugins: Vec<Effect> = self
            .installed
            .iter()
            .filter(|p| p.instrument == instruments)
            .map(|p| Effect {
                key: FxKind::plugin(p.format, &p.id, "").key(),
                name: p.name.clone(),
                vendor: p.vendor.clone(),
                plugin: inner.report.get(p.format, &p.id).cloned(),
                format: Some(p.format),
            })
            .collect();
        plugins.sort_by_key(|e| (e.name.to_lowercase(), e.vendor.to_lowercase(), e.format.map(PluginFormat::prefix)));
        plugins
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

    /// The settings every plug-in has now, for a render's own instances: a running one's,
    /// else those of one that went or is loading, by slot. Slots not here have the document's.
    pub(crate) fn render_states(&self) -> HashMap<FxId, Vec<u8>> {
        let inner = self.inner.borrow();
        let mut states: HashMap<FxId, Vec<u8>> = HashMap::new();
        for (id, live) in &inner.live {
            states.extend(live.handle.save_state().ok().map(|s| (*id, s)));
        }
        let loading = inner.jobs.iter().filter_map(|j| Some((&j.id, j.state.as_ref()?)));
        for (id, state) in inner.kept.iter().chain(loading) {
            states.extend(base64::decode(state).ok().map(|s| (*id, s)));
        }
        states
    }

    /// What the last scan found, for a render to make its instances from.
    pub(crate) fn report(&self) -> ScanReport {
        self.inner.borrow().report.clone()
    }

    /// A factory for a render: a fresh instance of every plug-in, with the settings the
    /// running one has now, so that the render owes nothing to what played before and the
    /// running instances are not touched. Its instances are made, activated and dropped on
    /// this thread, which the factory not being `Send` holds it to. It waits for each
    /// plug-in to load: `RenderPlugins` is the way that does not.
    pub fn render_factory(&self) -> FxFactory {
        let report = self.report();
        let states = self.render_states();
        Rc::new(move |slot: &FxSlot| {
            let FxKind::Plugin { format, id, .. } = &slot.kind else { return make_builtin(&slot.kind) };
            let mut handle = PluginHandle::open(report.get(*format, id).filter(|i| i.is_effect())?).ok()?;
            if !handle.info().is_effect() {
                return None;
            }
            let state = states.get(&slot.id).cloned().or_else(|| slot.kind.plugin_state().and_then(Result::ok));
            if let Some(state) = state {
                let _ = handle.load_state(&state);
            }
            handle.set_offline();
            handle.take_fx().map(PluginFx::boxed)
        })
    }

    /// Renders `composition` from `from` to `to` seconds offline, plug-ins included (see
    /// `render_factory`): interleaved stereo at `rate`. Waits for the plug-ins that are being
    /// loaded first, so that none is left out: not for the window's thread while it draws.
    pub fn render(
        &self,
        project: &Project,
        composition: CompositionId,
        media: &Media,
        rate: f64,
        from: f64,
        to: f64,
    ) -> Vec<f32> {
        self.wait_for_loads();
        let mut rack = Rack::new(self.render_factory());
        let mut kernels = KernelCache::default();
        let plan = compile_in(project, composition, media, rate, Quality::Offline, &mut kernels, &mut rack);
        render(Arc::new(plan), from, to)
    }

    /// Call every frame, after `Engine::tick`. Takes in a finished scan (and has the engine
    /// try again the plug-ins it could not make), tells `session` what can be added and
    /// that the project changed when a plug-in's settings did, restarts the plug-ins that
    /// ask for it, and lets go of those whose slots are gone. Returns what the user should
    /// be told. Fires the timers of the plug-ins and meets what their editors asked for.
    /// Moves the loads on: one phase of one plug-in, or a loaded one into the engine.
    pub fn tick(&mut self, session: &mut Session, engine: &mut Engine) -> Vec<String> {
        self.inner.borrow_mut().ticks += 1;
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
                self.space += tick.space;
                if let Some(place) = live.handle.editor_place() {
                    inner.places.insert(*id, place);
                }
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
            for (id, title) in std::mem::take(&mut inner.reopen) {
                let place = inner.places.get(&id).copied();
                match inner.live.get_mut(&id) {
                    Some(live) => messages.extend(live.handle.open_editor(&title, place).err().map(|e| e.0)),
                    // Its new instance is still loading.
                    None if inner.jobs.iter().any(|j| j.id == id) => inner.reopen.push((id, title)),
                    None => {}
                }
            }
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
        self.load(session, engine);
        messages
    }

    /// One frame's worth of loading: loads whose slot left the project are given up; a
    /// plug-in made ready in an earlier frame goes to the engine, which activates it as it
    /// compiles (one that compile did not ask for is not played, and goes); else one phase of
    /// one load runs.
    fn load(&mut self, session: &Session, engine: &mut Engine) {
        let now = {
            let inner = &mut *self.inner.borrow_mut();
            if inner.jobs.is_empty() {
                return;
            }
            let present = stored_states(session.project());
            while let Some(n) = inner.jobs.iter().position(|j| !present.contains_key(&j.id)) {
                inner.give_up(n, true);
            }
            if inner.paused {
                return;
            }
            inner.ticks
        };
        let waiting = self.inner.borrow().jobs.iter().any(|j| j.ready_before(now));
        if waiting && engine.rebuild() {
            let inner = &mut *self.inner.borrow_mut();
            while let Some(n) = inner.jobs.iter().position(|j| j.ready_before(now)) {
                inner.give_up(n, true);
            }
            return;
        }
        let project = session.project();
        let tracks = session.view().selection.tracks.iter().filter_map(|t| project.track(*t));
        let selected: HashSet<FxId> = tracks.flat_map(|t| t.props.fx.iter().map(|s| s.id)).collect();
        let inner = &mut *self.inner.borrow_mut();
        if let Some(n) = inner.next(&selected) {
            inner.step(n);
        }
    }

    /// Waits until every plug-in being loaded is ready, running what is left of their loads
    /// on this thread: for renders, tests and tools. The engine takes them at the next
    /// `tick`.
    pub fn wait_for_loads(&self) {
        let inner = &mut *self.inner.borrow_mut();
        while let Some(n) = inner.jobs.iter().position(|j| !j.ready()) {
            if inner.jobs[n].due() {
                inner.step(n);
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// Holds the loads where they are, or lets them go on: for tests that look at a slot
    /// while it loads. `wait_for_loads` still finishes them.
    pub fn pause_loads(&self, paused: bool) {
        self.inner.borrow_mut().paused = paused;
    }

    /// Whether the plug-in of slot `fx` is being loaded: its slot passes the sound through
    /// until it is ready.
    pub fn is_loading(&self, fx: FxId) -> bool {
        self.inner.borrow().jobs.iter().any(|j| j.id == fx)
    }

    /// While plug-ins are being loaded: which of how many is under way, counted since none
    /// was.
    pub fn loading(&self) -> Option<(usize, usize)> {
        let inner = self.inner.borrow();
        let busy = inner.jobs.iter().any(|j| !j.ready());
        busy.then(|| ((inner.loaded + 1).min(inner.asked), inner.asked))
    }

    /// Whether a load has something to do on this thread at the next `tick`, rather than wait
    /// for its worker: the window should come round again at once.
    pub fn load_due(&self) -> bool {
        let inner = &mut *self.inner.borrow_mut();
        if inner.paused {
            return false;
        }
        let now = inner.ticks + 1;
        inner.jobs.iter_mut().any(|j| j.ready_before(now) || j.due())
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
        // A slot whose plug-in is loading has the settings it loads with; none, the
        // document's stay.
        let loading = inner.jobs.iter().filter_map(|j| Some((j.id, j.state.as_ref()?)));
        let writes: Vec<(FxId, String)> = live
            .chain(loading)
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
        let (format, id, name) = match &slot.kind {
            FxKind::Builtin { name, .. } => {
                return make_builtin(&slot.kind).is_none().then(|| format!("this Moody has no built-in “{name}”"));
            }
            FxKind::Plugin { format, id, name, .. } => (*format, id, name),
        };
        let inner = self.inner.borrow();
        if inner.live.contains_key(&slot.id) || inner.jobs.iter().any(|j| j.id == slot.id) {
            return None;
        }
        if let Some(why) = inner.missing.get(&slot.id) {
            return Some(why.clone());
        }
        match inner.report.get(format, id) {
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

    /// What wakes the window when a plug-in or its editor asks for something, as the window
    /// sleeps while nothing happens in it.
    pub fn set_waker(&mut self, waker: Waker) {
        let inner = &mut *self.inner.borrow_mut();
        for live in inner.live.values() {
            live.handle.set_waker(Some(waker.clone()));
        }
        inner.waker = Some(waker);
    }

    pub fn has_waker(&self) -> bool {
        self.inner.borrow().waker.is_some()
    }

    /// Whether the plug-in in slot `fx` runs and has an editor to open.
    pub fn has_editor(&self, fx: FxId) -> bool {
        self.with_handle(fx, |h| h.has_editor()).unwrap_or(false)
    }

    /// Opens the editor of the plug-in in slot `fx` in a window titled `title`, where that
    /// slot's was last this session; one already open comes to the front. False when the
    /// plug-in does not run or has no editor; an error says why one that should have opened
    /// did not, or that it is still loading.
    pub fn open_editor(&mut self, fx: FxId, title: &str) -> Result<bool, String> {
        if let Some(job) = self.inner.borrow().jobs.iter().find(|j| j.id == fx) {
            return Err(format!("“{}” is still loading", job.name));
        }
        let place = self.inner.borrow().places.get(&fx).copied();
        let opened = self.with_handle(fx, |h| h.has_editor().then(|| h.open_editor(title, place)));
        match opened.flatten() {
            Some(Ok(())) => Ok(true),
            Some(Err(e)) => Err(e.0),
            None => Ok(false),
        }
    }

    pub fn close_editor(&mut self, fx: FxId) {
        self.with_handle(fx, PluginHandle::close_editor);
    }

    pub fn close_editors(&mut self) {
        for live in self.inner.borrow_mut().live.values_mut() {
            live.handle.close_editor();
        }
    }

    pub fn editor_is_open(&self, fx: FxId) -> bool {
        self.with_handle(fx, |h| h.editor_is_open()).unwrap_or(false)
    }

    pub fn editors_open(&self) -> usize {
        self.inner.borrow().live.values().filter(|l| l.handle.editor_is_open()).count()
    }

    /// How soon the window should run `tick` again for the timers of open editors, none
    /// while no editor is open. What editors ask for wakes the window by itself.
    pub fn editor_wake(&self) -> Option<Duration> {
        let inner = self.inner.borrow();
        let open = inner.live.values().filter(|l| l.handle.editor_is_open());
        let due = open.filter_map(|l| l.handle.next_timer()).min()?;
        Some(due.saturating_duration_since(Instant::now()).max(EDITOR_FRAME))
    }

    /// Presses of Space in editor windows that the plug-ins did not use, since the last call:
    /// they are the transport's.
    pub fn take_editor_space(&mut self) -> u32 {
        std::mem::take(&mut self.space)
    }

    /// The handle of the plug-in in slot `fx`, for what this does not wrap. `f` must not
    /// compile the engine: the factory needs what is lent here.
    pub fn with_handle<R>(&self, fx: FxId, f: impl FnOnce(&mut PluginHandle) -> R) -> Option<R> {
        self.inner.borrow_mut().live.get_mut(&fx).map(|live| f(&mut live.handle))
    }
}
