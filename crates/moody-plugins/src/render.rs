//! A render with the project's plug-ins in it, run from the window or the command line
//! without holding either up.
//!
//! A render makes its own instance of every plug-in it needs, with the settings the running
//! one has when it starts, so that playback and the instances it runs are never touched and
//! two renders of the same job are the same. They are made as the engine's are
//! (`PluginLoad`: the library on a worker, then one phase on this thread a step), told they
//! render offline, and activated on this thread when the graph is compiled. Then the graph
//! runs on the render's thread; when it is done the instances go here, on the thread that
//! made them, as both formats ask.

use crate::{LoadStep, PluginFx, PluginHandle, PluginLoad, Plugins};
use moody_engine::render::{FileResult, Job, Outcome, Running};
use moody_engine::{FxFactory, Rack, make_builtin};
use moody_model::{CompositionId, FxId, FxKind, Project};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// A plug-in being made for a render.
struct Load {
    id: FxId,
    name: String,
    state: Option<Vec<u8>>,
    stage: Stage,
}

enum Stage {
    Loading(PluginLoad),
    Restore(PluginHandle),
}

/// The instances a render makes of the plug-ins of a composition. Not `Send`: this thread
/// becomes their main thread.
pub struct RenderPlugins {
    loads: Vec<Load>,
    made: HashMap<FxId, PluginFx>,
    /// The main-thread halves, kept until the render is over.
    handles: Vec<PluginHandle>,
    /// Plug-ins that are not in the render, with why: their slots pass the sound.
    missing: Vec<String>,
    total: usize,
}

impl Plugins {
    /// Starts making a render's own instance of every plug-in that `composition` runs (not
    /// the bypassed ones), with the settings each has now.
    pub fn render_plugins(&self, project: &Project, composition: CompositionId) -> RenderPlugins {
        let report = self.report();
        let states = self.render_states();
        let mut out =
            RenderPlugins { loads: Vec::new(), made: HashMap::new(), handles: Vec::new(), missing: Vec::new(), total: 0 };
        let Some(composition) = project.composition(composition) else { return out };
        let tracks = composition.tracks_flat();
        // A frozen track plays its file: its plug-ins are not made.
        let tracks = tracks.iter().filter(|(t, _)| t.props.freeze.is_none());
        let chains = tracks.map(|(t, _)| &t.props.fx).chain([&composition.props.master.fx]);
        let mut seen = Vec::new();
        for slot in chains.flatten().filter(|s| !s.bypass) {
            let FxKind::Plugin { format, id, name, .. } = &slot.kind else { continue };
            if seen.contains(&slot.id) {
                continue;
            }
            seen.push(slot.id);
            match report.get(*format, id) {
                Some(info) if info.is_effect() => {
                    let state = states.get(&slot.id).cloned().or_else(|| slot.kind.plugin_state().and_then(Result::ok));
                    let load = PluginLoad::start(info, None);
                    out.loads.push(Load { id: slot.id, name: name.clone(), state, stage: Stage::Loading(load) });
                }
                Some(_) => out.missing.push(format!("“{name}” cannot be used as an effect; rendered dry")),
                None => out.missing.push(format!("“{name}” is not installed; rendered dry")),
            }
        }
        out.total = out.loads.len();
        out
    }
}

impl RenderPlugins {
    /// Whether every instance is made (or has failed).
    pub fn is_ready(&self) -> bool {
        self.loads.is_empty()
    }

    /// How many are made, of how many.
    pub fn count(&self) -> (usize, usize) {
        (self.total - self.loads.len(), self.total)
    }

    /// The plug-ins that are not in the render, with why.
    pub fn missing(&self) -> &[String] {
        &self.missing
    }

    /// Runs one phase of one load on this thread, if one has a phase to run; nothing while
    /// the libraries open on their workers. Whether it ran one.
    pub fn step(&mut self) -> bool {
        let Some(n) = self.loads.iter_mut().position(|l| match &mut l.stage {
            Stage::Loading(load) => load.due(),
            Stage::Restore(_) => true,
        }) else {
            return false;
        };
        let mut load = self.loads.remove(n);
        let name = load.name.clone();
        let handle = match load.stage {
            Stage::Loading(mut building) => match building.step() {
                Ok(LoadStep::Waiting | LoadStep::Stepped) => {
                    load.stage = Stage::Loading(building);
                    self.loads.insert(n, load);
                    return true;
                }
                Ok(LoadStep::Done(handle)) => match handle.info().not_an_effect.clone() {
                    Some(why) => {
                        self.missing.push(format!("“{name}” cannot be used as an effect: {why}; rendered dry"));
                        return true;
                    }
                    None if load.state.is_some() => {
                        load.stage = Stage::Restore(handle);
                        self.loads.insert(n, load);
                        return true;
                    }
                    None => handle,
                },
                Err(e) => {
                    self.missing.push(format!("“{name}” could not be loaded: {e}; rendered dry"));
                    return true;
                }
            },
            Stage::Restore(mut handle) => {
                if let Some(Err(e)) = load.state.as_deref().map(|s| handle.load_state(s)) {
                    eprintln!("“{name}” renders with its own settings: {e}");
                }
                handle
            }
        };
        let mut handle = handle;
        handle.set_offline();
        if let Some(fx) = handle.take_fx() {
            self.made.insert(load.id, fx);
        }
        self.handles.push(handle);
        true
    }

    /// Makes every instance, waiting for the workers: for the command line and tests.
    pub fn wait(&mut self) {
        while !self.is_ready() {
            if !self.step() {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// What a render's graph is compiled with: Moody's own fx, and the instances made here,
    /// each once.
    pub fn factory(&mut self) -> FxFactory {
        let made = RefCell::new(std::mem::take(&mut self.made));
        Rc::new(move |slot| match &slot.kind {
            FxKind::Builtin { .. } => make_builtin(&slot.kind),
            FxKind::Plugin { .. } => made.borrow_mut().remove(&slot.id).map(PluginFx::boxed),
        })
    }
}

enum Task {
    /// Making the plug-ins' instances.
    Preparing(Job, RenderPlugins),
    /// The graph runs on its thread; the plug-ins' handles wait here.
    Running(Running, RenderPlugins),
    Done,
}

/// A job from start to end: its plug-ins made, its graph compiled, its files rendered on a
/// thread of its own, the results gathered. `tick` it on the thread that started it.
pub struct RenderTask {
    task: Task,
    names: Vec<(String, std::path::PathBuf)>,
    results: Vec<Option<FileResult>>,
    /// A missing plug-in fails the job instead of leaving its slot dry.
    strict: bool,
    /// The plug-ins that are not in the render, with why.
    missing: Vec<String>,
}

impl RenderTask {
    pub fn start(plugins: &Plugins, job: Job, strict: bool) -> RenderTask {
        let made = plugins.render_plugins(&job.project, job.composition);
        let names = job.files.iter().map(|f| (f.name.clone(), f.path.clone())).collect();
        let results = vec![None; job.files.len()];
        RenderTask { task: Task::Preparing(job, made), names, results, strict, missing: Vec::new() }
    }

    /// Moves it on: a phase of a plug-in's load when `may_load` (the window gives it frames
    /// in which its own loads have none), the graph compiled and started once they are made,
    /// then the files as they end. Never waits.
    pub fn tick(&mut self, may_load: bool) {
        match std::mem::replace(&mut self.task, Task::Done) {
            Task::Preparing(job, mut made) => {
                if !made.is_ready() {
                    if may_load {
                        made.step();
                    }
                    self.task = Task::Preparing(job, made);
                    return;
                }
                self.missing = made.missing().to_vec();
                if self.strict && !made.missing().is_empty() {
                    let why = made.missing().join("; ");
                    self.end_all(Outcome::Failed(why));
                    return;
                }
                let mut rack = Rack::new(made.factory());
                let plan = job.compile(&mut rack);
                drop(rack);
                self.task = Task::Running(Running::spawn(job, plan), made);
            }
            Task::Running(mut running, made) => {
                for (n, result) in running.poll() {
                    self.results[n] = Some(result);
                }
                if running.is_finished() {
                    for (n, result) in running.wait() {
                        self.results[n] = Some(result);
                    }
                    // The graph first, then the handles: both here.
                    drop(running);
                    drop(made);
                } else {
                    self.task = Task::Running(running, made);
                }
            }
            Task::Done => {}
        }
    }

    /// Ticks until it is done, sleeping between: for the command line and tests.
    pub fn wait(&mut self) {
        while !self.is_done() {
            self.tick(true);
            if !self.is_done() {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    fn end_all(&mut self, outcome: Outcome) {
        for (n, (name, path)) in self.names.iter().enumerate() {
            if self.results[n].is_none() {
                self.results[n] = Some(FileResult { name: name.clone(), path: path.clone(), outcome: outcome.clone() });
            }
        }
        self.task = Task::Done;
    }

    /// Stops it: the file being written is removed, those not started are not.
    pub fn cancel(&mut self) {
        match &self.task {
            Task::Preparing(..) => self.end_all(Outcome::Cancelled),
            Task::Running(running, _) => running.cancel(),
            Task::Done => {}
        }
    }

    pub fn is_done(&self) -> bool {
        matches!(self.task, Task::Done)
    }

    /// Whether its plug-ins are still being made, and how many are, of how many.
    pub fn preparing(&self) -> Option<(usize, usize)> {
        match &self.task {
            Task::Preparing(_, made) => Some(made.count()),
            _ => None,
        }
    }

    /// The plug-ins that are not in the render, with why.
    pub fn missing(&self) -> &[String] {
        match &self.task {
            Task::Preparing(_, made) => made.missing(),
            _ => &self.missing,
        }
    }

    /// From 0 to 1.
    pub fn fraction(&self) -> f64 {
        match &self.task {
            Task::Preparing(..) => 0.0,
            Task::Running(running, _) => running.progress().fraction(),
            Task::Done => 1.0,
        }
    }

    /// The file being rendered, counted from 0, while it renders.
    pub fn file(&self) -> Option<usize> {
        match &self.task {
            Task::Running(running, _) => Some(running.progress().file()),
            _ => None,
        }
    }

    /// The files of the job, by name, and where they go.
    pub fn files(&self) -> &[(String, std::path::PathBuf)] {
        &self.names
    }

    /// How each file ended, for those that have.
    pub fn results(&self) -> &[Option<FileResult>] {
        &self.results
    }
}
