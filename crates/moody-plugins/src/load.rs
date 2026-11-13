//! Loading a plug-in without holding up the window. Its library is opened on a worker thread
//! (reading it from disk, the system's signature check, and the module's entry and factory,
//! which a plug-in may take seconds over); what the formats keep to the main thread is then
//! done one phase a call to [`PluginLoad::step`], so that the window draws between them.
//!
//! What runs on the worker, and on what authority:
//! - Loading the library (`dlopen`), which runs its static initialisers: neither format says
//!   which thread loads it.
//! - CLAP: `clap_entry.init` and `get_factory`, and reading the factory's descriptors. The
//!   entry's functions and the factory's are thread-safe (`entry.h`, `plugin-factory.h`), and
//!   `init` may be called from any thread, though not from two at once (the bundle's lock
//!   sees to that). Creating the plug-in stays on the main thread: the factory allows any
//!   thread, but common wrappers set up their main thread there.
//! - VST3: `bundleEntry` (`ModuleEntry`, `InitDll`) and `GetPluginFactory`, and the factory's
//!   class infos. VST3 gives the module's entry and factory no thread, where it puts the
//!   plug-in's own calls (`initialize`, `setupProcessing`, `setActive`, the controller's) on
//!   the UI thread. Creating the component (`createInstance`), `initialize` and everything
//!   after stay there.
//!
//! A load given up while its library opens leaves the library to the worker, so that its
//! exit (`deinit`, `bundleExit`) may run there; neither format ties the exit to a thread.
//!
//! A module that is loaded already (another instance of the same bundle) is shared, so the
//! worker finds it at once.

use std::marker::PhantomData;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use moody_model::PluginFormat;

use crate::bundle::Bundle;
use crate::handle::Backend;
use crate::host::Waker;
use crate::plugin::ClapBuild;
use crate::vst3::{Module, Vst3Build};
use crate::{PluginError, PluginHandle, PluginInfo};

/// A plug-in library, opened: its entry run and its factory found.
pub(crate) enum Library {
    Clap(Arc<Bundle>),
    Vst3(Arc<Module>),
}

impl Library {
    /// Opens the library at `path` (once per process: a second open shares the first). Any
    /// thread may call it; see the module's comment.
    pub fn open(format: PluginFormat, path: &Path) -> Result<Library, PluginError> {
        Ok(match format {
            PluginFormat::Clap => Library::Clap(Bundle::open(path)?),
            PluginFormat::Vst3 => Library::Vst3(Module::open(path)?),
        })
    }
}

/// The main-thread phases of making a plug-in, as its format has them.
pub(crate) enum Build {
    Clap(ClapBuild),
    Vst3(Vst3Build),
}

impl Build {
    pub fn new(library: Library, id: &str) -> Build {
        match library {
            Library::Clap(bundle) => Build::Clap(ClapBuild::new(bundle, id)),
            Library::Vst3(module) => Build::Vst3(Vst3Build::new(module, id)),
        }
    }

    /// The next phase; the plug-in once the last is done.
    pub fn step(&mut self) -> Result<Option<Box<dyn Backend>>, PluginError> {
        Ok(match self {
            Build::Clap(b) => b.step()?.map(|h| Box::new(h) as Box<dyn Backend>),
            Build::Vst3(b) => b.step()?.map(|h| Box::new(h) as Box<dyn Backend>),
        })
    }
}

/// What a call to [`PluginLoad::step`] did.
#[derive(Debug)]
pub enum LoadStep {
    /// Nothing: the library is still being opened.
    Waiting,
    /// One phase on this thread; there are more.
    Stepped,
    /// The last phase: the plug-in, made and initialised, with its audio half to take.
    Done(PluginHandle),
}

enum Stage {
    /// The worker opens the library.
    Opening(Receiver<Result<Library, PluginError>>),
    /// The worker has done; nothing of the plug-in is made yet.
    Opened(Library),
    Building(Build),
    /// The worker could not open it.
    Failed(PluginError),
    /// It failed, or is done.
    Over,
}

/// A plug-in being loaded: see the module's comment. Not `Send`: the thread that steps it
/// becomes the plug-in's main thread. Dropped before it is done, it undoes what it made, on
/// this thread; a library still being opened is let go of by the worker.
pub struct PluginLoad {
    id: String,
    stage: Stage,
    _main_thread: PhantomData<*const ()>,
}

impl PluginLoad {
    /// Starts loading the plug-in a scan found: its library opens on a thread of its own,
    /// which calls `waker` when it is done.
    pub fn start(info: &PluginInfo, waker: Option<Waker>) -> PluginLoad {
        let (tx, rx) = mpsc::channel();
        let (format, path) = (info.format, info.bundle.clone());
        let spawned = std::thread::Builder::new().name("moody-plugin-load".into()).spawn(move || {
            // Opening runs the module's entry and factory, which the formats let any thread
            // call (see the module's comment). Should the load have been given up meanwhile,
            // the library is let go of here.
            let _ = tx.send(Library::open(format, &path));
            if let Some(wake) = waker {
                wake();
            }
        });
        let stage = match spawned {
            Ok(_) => Stage::Opening(rx),
            Err(e) => {
                let (tx, rx) = mpsc::channel();
                let _ = tx.send(Err(PluginError(format!("no thread to load it on: {e}"))));
                Stage::Opening(rx)
            }
        };
        PluginLoad { id: info.id.clone(), stage, _main_thread: PhantomData }
    }

    /// Whether the worker is done, so that `step` has work for this thread.
    pub fn due(&mut self) -> bool {
        if let Stage::Opening(rx) = &self.stage {
            match rx.try_recv() {
                Ok(Ok(library)) => self.stage = Stage::Opened(library),
                Ok(Err(e)) => self.stage = Stage::Failed(e),
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    self.stage = Stage::Failed(PluginError("its loading thread stopped".into()));
                }
            }
        }
        true
    }

    /// Whether its phases on this thread have begun.
    pub fn started(&self) -> bool {
        matches!(self.stage, Stage::Building(_))
    }

    /// Runs the next phase on this thread, or nothing while the worker is still busy. An
    /// error ends the load.
    pub fn step(&mut self) -> Result<LoadStep, PluginError> {
        if !self.due() {
            return Ok(LoadStep::Waiting);
        }
        let build = match std::mem::replace(&mut self.stage, Stage::Over) {
            Stage::Opened(library) => self.stage.insert_build(Build::new(library, &self.id)),
            Stage::Building(build) => self.stage.insert_build(build),
            Stage::Failed(e) => return Err(e),
            Stage::Opening(_) | Stage::Over => return Err(PluginError("its load is over".into())),
        };
        match build.step() {
            Ok(Some(backend)) => {
                self.stage = Stage::Over;
                Ok(LoadStep::Done(PluginHandle::from_backend(backend)))
            }
            Ok(None) => Ok(LoadStep::Stepped),
            Err(e) => {
                self.stage = Stage::Over;
                Err(e)
            }
        }
    }
}

impl Stage {
    fn insert_build(&mut self, build: Build) -> &mut Build {
        *self = Stage::Building(build);
        match self {
            Stage::Building(build) => build,
            _ => unreachable!("just set"),
        }
    }
}

/// Makes the plug-in a scan found, wholly on this thread: for renders and tools, which may
/// wait.
pub(crate) fn load_now(format: PluginFormat, bundle: &Path, id: &str) -> Result<PluginHandle, PluginError> {
    let mut build = Build::new(Library::open(format, bundle)?, id);
    loop {
        if let Some(backend) = build.step()? {
            return Ok(PluginHandle::from_backend(backend));
        }
    }
}
