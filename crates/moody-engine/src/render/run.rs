//! Running a job: a thread of its own goes through the files one by one with a processor
//! of its own, at a lower priority than the audio and the window. It works from a snapshot
//! (the job holds its own copy of the project and the audio), so edits made meanwhile do
//! not change it, and it never touches the engine that plays. A file is written under a
//! hidden name and given its own only when it is whole; cancelled or failed, it is removed.
//! What the graph plays is checked after every block (`Watch`): a file with a gap in its
//! sound fails instead of being written.

use super::encode::{self, Spec};
use super::{FileKind, Planned, Settings, Source, TAIL_CAP};
use crate::media::Media;
use crate::plan::{KernelCache, Plan, compile_in};
use crate::processor::{MAX_BLOCK, Processor, Tap};
use crate::rack::Rack;
use moody_dsp::resample::Quality;
use moody_model::{Op, Project, TrackId};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;

/// The block the graph is run in, as the offline render of the engine runs it: a render of
/// the master is then the same, sample for sample.
const BLOCK: usize = 512;
const _: () = assert!(BLOCK <= MAX_BLOCK);

/// Asked on the render's thread after every block the graph played: why what it played is
/// not what it should have been, when it is not. A plug-in in a helper that gave no block
/// back has left a gap (`moody-plugins`); the file being written fails with the reason, and
/// those after it too, since the gap is in the instance's state from then on.
pub type Watch = Arc<dyn Fn() -> Option<String> + Send + Sync>;

/// What a render works from and what it writes.
#[derive(Clone)]
pub struct Job {
    pub project: Project,
    pub media: Media,
    pub settings: Settings,
    /// The rate the graph runs at and the files have.
    pub rate: u32,
    pub files: Vec<Planned>,
}

impl Job {
    /// The graph the job runs: at its rate, with the long resampler (E-5), fx made by
    /// `rack` (Moody's own, and the instances a render made of the plug-ins). Never the
    /// input, a recording's mutes or an audition.
    pub fn compile(&self, rack: &mut Rack) -> Plan {
        let mut kernels = KernelCache::default();
        let project = self.heard();
        compile_in(&project, &self.media, self.rate as f64, Quality::Offline, &mut kernels, rack)
    }

    /// The project as the job hears it. A job of nothing but click tracks (the "Click"
    /// preset, M-6) hears them whether they are muted or another track is soloed: the
    /// click is switched off in the room far more often than it is meant to be left out
    /// of its own file. Anything else hears mute and solo as they are.
    fn heard(&self) -> std::borrow::Cow<'_, Project> {
        let clicks: Vec<TrackId> = self
            .files
            .iter()
            .map(|f| match f.source {
                Source::Track(id) if self.project.track(id).is_some_and(|t| t.is_click()) => Some(id),
                _ => None,
            })
            .collect::<Option<_>>()
            .unwrap_or_default();
        if clicks.is_empty() {
            return std::borrow::Cow::Borrowed(&self.project);
        }
        let mut project = self.project.clone();
        let ids: Vec<TrackId> = project.all_tracks().iter().map(|t| t.id).collect();
        for id in ids {
            let Some(mut props) = project.track(id).map(|t| t.props.clone()) else { continue };
            props.solo = false;
            props.mute &= !clicks.contains(&id);
            // Only mute and solo change, so this cannot fail.
            let _ = Op::SetTrack { id, props }.apply(&mut project);
        }
        std::borrow::Cow::Owned(project)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Wrote,
    Failed(String),
    Cancelled,
}

/// How loud a written file is, as BS.1770 measures it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Gated integrated loudness, LUFS; very low (−∞ in effect) for silence.
    pub integrated: f64,
    /// The highest true peak, dBTP.
    pub true_peak: f64,
}

/// How a file of a job ended.
#[derive(Clone, Debug, PartialEq)]
pub struct FileResult {
    /// Its name, and where it is: where it was planned, or the next free name when another
    /// file took that one while it was rendered.
    pub name: String,
    pub path: PathBuf,
    pub outcome: Outcome,
    /// How loud it is, once written.
    pub reading: Option<Reading>,
}

impl FileResult {
    /// A file that was not written.
    pub fn not_written(name: String, path: PathBuf, outcome: Outcome) -> FileResult {
        FileResult { name, path, outcome, reading: None }
    }
}

/// How far a job is, read from any thread.
#[derive(Default)]
pub struct Progress {
    frames: AtomicU64,
    total: AtomicU64,
    file: AtomicUsize,
    cancel: AtomicBool,
}

impl Progress {
    /// From 0 to 1, by frames over all files.
    pub fn fraction(&self) -> f64 {
        let total = self.total.load(Relaxed);
        if total == 0 { 0.0 } else { (self.frames.load(Relaxed) as f64 / total as f64).min(1.0) }
    }

    /// The file being rendered, counted from 0.
    pub fn file(&self) -> usize {
        self.file.load(Relaxed)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }
}

/// The longest tail of the plan's fx, at most `TAIL_CAP`. Only the thread that runs the
/// plan may ask.
fn fx_tail(plan: &Plan) -> f64 {
    // SAFETY: called on the thread that runs the plan, before it runs it.
    let tail = plan.fx().filter(|fx| !fx.bypass).map(|fx| unsafe { fx.cell.get() }.tail()).fold(0.0, f64::max);
    if tail.is_finite() { tail.clamp(0.0, TAIL_CAP) } else { TAIL_CAP }
}

/// Where a file is written while it is not whole: hidden, beside where it goes.
fn partial(path: &Path) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!(".{name}.part"))
}

/// Gives the finished file at `from` the name `to`, or when a file has taken it meanwhile
/// the next free one after `base` ("Bass 3.wav"): never over another file. A hard link
/// takes a name only if it is free; a disk without hard links (FAT, exFAT, some shares)
/// gets a rename to a name that was free a moment before.
fn settle(from: &Path, to: &Path, base: &str) -> std::io::Result<PathBuf> {
    let ext = to.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut path = to.to_path_buf();
    let mut k = 1;
    let mut links = true;
    loop {
        let taken = if links {
            match std::fs::hard_link(from, &path) {
                Ok(()) => {
                    std::fs::remove_file(from)?;
                    return Ok(path);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => true,
                Err(_) if !path.exists() => {
                    links = false;
                    continue;
                }
                Err(e) => return Err(e),
            }
        } else if path.exists() {
            true
        } else {
            std::fs::rename(from, &path)?;
            return Ok(path);
        };
        if taken {
            k += 1;
            path = to.with_file_name(format!("{base} {k}.{ext}"));
        }
    }
}

/// Renders every file of `job` from `plan` (which `Job::compile` made and nothing else
/// runs), in order, telling `report` how each ended. Stops at a cancel; the files after it
/// end as cancelled. A file fails from the block that `watch` finds wrong on.
pub fn run(job: &Job, plan: &Arc<Plan>, progress: &Progress, watch: &[Watch], mut report: impl FnMut(usize, FileResult)) {
    let spoiled = || watch.iter().find_map(|w| w());
    let rate = job.rate as f64;
    let tail = job.settings.tail.unwrap_or_else(|| fx_tail(plan)).max(0.0);
    let lengths: Vec<usize> = job.files.iter().map(|f| ((f.to - f.from + tail) * rate).round().max(0.0) as usize).collect();
    progress.total.store(lengths.iter().sum::<usize>() as u64, Relaxed);
    let (mut processor, _control) = Processor::new(plan.clone());
    let mut spec = Spec {
        format: job.settings.format,
        depth: job.settings.depth_for_format(),
        channels: job.settings.channels,
        rate: job.rate,
        dither: job.settings.dithers(),
        seed: 0,
    };
    for (n, file) in job.files.iter().enumerate() {
        progress.file.store(n, Relaxed);
        let result = |outcome| FileResult::not_written(file.name.clone(), file.path.clone(), outcome);
        spec.seed = file.seed();
        if progress.cancelled() {
            report(n, result(Outcome::Cancelled));
            continue;
        }
        if let Some(why) = spoiled().filter(|_| !matches!(file.kind, FileKind::Midi { .. })) {
            report(n, result(Outcome::Failed(why)));
            continue;
        }
        if let FileKind::Midi { title } = &file.kind {
            report(n, write_midi(job, file, title));
            continue;
        }
        let (tap, latency) = match file.source {
            Source::Master => (Tap::MASTER, plan.latency),
            Source::Track(id) => match plan.tracks.iter().position(|t| t.id == id) {
                Some(index) => {
                    let master = job.settings.through_master;
                    let latency = plan.tracks[index].out_latency + if master { plan.master_latency } else { 0 };
                    (Tap { track: Some(index), master }, latency)
                }
                None => {
                    report(n, result(Outcome::Failed("the track is gone".into())));
                    continue;
                }
            },
        };
        if let Some(folder) = file.path.parent()
            && let Err(e) = std::fs::create_dir_all(folder)
        {
            report(n, result(Outcome::Failed(format!("{}: {e}", folder.display()))));
            continue;
        }
        processor.start_render(file.from, file.to, tap);
        let (mut skip, mut left) = (latency, lengths[n]);
        let (mut bl, mut br) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
        let (mut at, mut have) = (0, 0);
        let fault = std::cell::RefCell::new(None);
        let mut feed = |l: &mut [f32], r: &mut [f32]| -> Option<usize> {
            if progress.cancelled() {
                return None;
            }
            let want = l.len().min(left);
            let mut done = 0;
            while done < want {
                if at == have {
                    processor.render_block(&mut bl, &mut br);
                    if let Some(why) = spoiled() {
                        *fault.borrow_mut() = Some(why);
                        return None;
                    }
                    (at, have) = (skip.min(BLOCK), BLOCK);
                    skip -= at;
                    continue;
                }
                let n = (have - at).min(want - done);
                l[done..done + n].copy_from_slice(&bl[at..at + n]);
                r[done..done + n].copy_from_slice(&br[at..at + n]);
                (at, done) = (at + n, done + n);
            }
            left -= done;
            progress.frames.fetch_add(done as u64, Relaxed);
            Some(done)
        };
        let part = partial(&file.path);
        let outcome = match encode::write(&part, spec, &mut feed) {
            Ok(Some(reading)) => match settle(&part, &file.path, &file.base) {
                Ok(path) => {
                    let name = path.file_name().map_or_else(|| file.name.clone(), |n| n.to_string_lossy().into_owned());
                    report(n, FileResult { name, path, outcome: Outcome::Wrote, reading: Some(reading) });
                    continue;
                }
                Err(e) => Outcome::Failed(format!("{}: {e}", file.path.display())),
            },
            // A cancel wins: what it cut short may have left a gap too.
            Ok(None) => fault.take().filter(|_| !progress.cancelled()).map_or(Outcome::Cancelled, Outcome::Failed),
            Err(why) => Outcome::Failed(why),
        };
        let _ = std::fs::remove_file(&part);
        report(n, result(outcome));
    }
}

/// Writes a `.mid` of `file` (N-6): what its source's MIDI tracks play over its range, as a
/// render's files are written, under a hidden name first.
fn write_midi(job: &Job, file: &Planned, title: &str) -> FileResult {
    let failed = |why: String| FileResult::not_written(file.name.clone(), file.path.clone(), Outcome::Failed(why));
    let project = &job.project;
    let tracks = super::midifile::tracks_of(project, file.source);
    if tracks.is_empty() {
        return failed("no MIDI to write".into());
    }
    let bytes = super::midifile::song(project, &tracks, title, file.from, file.to).to_bytes();
    if let Some(folder) = file.path.parent()
        && let Err(e) = std::fs::create_dir_all(folder)
    {
        return failed(format!("{}: {e}", folder.display()));
    }
    let part = partial(&file.path);
    let settled = std::fs::write(&part, &bytes).and_then(|()| settle(&part, &file.path, &file.base));
    match settled {
        Ok(path) => {
            let name = path.file_name().map_or_else(|| file.name.clone(), |n| n.to_string_lossy().into_owned());
            FileResult { name, path, outcome: Outcome::Wrote, reading: None }
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            failed(format!("{}: {e}", file.path.display()))
        }
    }
}

/// A job running on a thread of its own.
pub struct Running {
    progress: Arc<Progress>,
    results: Receiver<(usize, FileResult)>,
    thread: Option<JoinHandle<()>>,
    /// Kept here so that the plan, and with it any plug-in instance in it, goes on the
    /// thread that made it, once the render has let go of it.
    plan: Option<Arc<Plan>>,
}

impl Running {
    /// Starts rendering `job` from `plan` on a thread of its own, its blocks checked with
    /// `watch` (see `Watch`).
    pub fn spawn(job: Job, plan: Plan, watch: Vec<Watch>) -> Running {
        let plan = Arc::new(plan);
        let progress = Arc::new(Progress::default());
        let (tx, results) = channel();
        let thread = {
            let (plan, progress) = (plan.clone(), progress.clone());
            std::thread::Builder::new().name("moody-render".into()).spawn(move || {
                lower_priority();
                run(&job, &plan, &progress, &watch, |n, result| {
                    let _ = tx.send((n, result));
                });
            })
        };
        let thread = match thread {
            Ok(thread) => Some(thread),
            Err(e) => {
                eprintln!("moody: no thread to render on: {e}");
                None
            }
        };
        Running { progress, results, thread, plan: Some(plan) }
    }

    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    pub fn cancel(&self) {
        self.progress.cancel();
    }

    /// The files that ended since the last call, by their place in the job.
    pub fn poll(&mut self) -> Vec<(usize, FileResult)> {
        self.results.try_iter().collect()
    }

    /// Whether the thread is done: every file has ended, and `poll` has the last of them.
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(|t| t.is_finished())
    }

    /// Waits for the thread, then lets go of the plan here.
    pub fn wait(&mut self) -> Vec<(usize, FileResult)> {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.plan = None;
        self.poll()
    }
}

impl Drop for Running {
    /// A job let go of before it is done stops, and its plan goes here.
    fn drop(&mut self) {
        self.cancel();
        self.wait();
    }
}

/// Below the window and far below the audio, whose thread the system runs in real time: a
/// render takes what is left over.
fn lower_priority() {
    #[cfg(target_os = "macos")]
    // SAFETY: sets the class of the calling thread only.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0);
    }
}
