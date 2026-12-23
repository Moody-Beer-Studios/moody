//! Works out each loaded file's transients and levels (D-8, D-11) on a thread of its own,
//! after its waveform is up, so that neither opening a project nor drawing waits for it.
//! Results are cached beside the peaks by content hash: a file is analysed once.
//!
//! The pitch of a file (16a) is found only when the Editor's Pitch view or *Notes to MIDI…*
//! asks for it, and the notes played together in it when the latter does, each on a thread of
//! its own so that it holds up no file's transients, telling how far it has got.

use moody_analysis::{Analysis, AnalysisCache, Pitch, PitchCache, Played, PlayedCache};
use moody_engine::Audio;
use moody_model::SourceId;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::sync::{Arc, mpsc};

struct Job {
    id: SourceId,
    hash: String,
    audio: Arc<Audio>,
}

pub(crate) struct Analyser {
    jobs: mpsc::Sender<Job>,
    done: mpsc::Receiver<(SourceId, Arc<Analysis>)>,
    /// Files handed over and not yet back.
    pub waiting: usize,
    /// The pitch of a file, and the notes played together in it (`#tomidi`).
    pitch: Finder<Pitch>,
    played: Finder<Played>,
}

/// Finds one thing about a file, only when it is asked for: on a thread of its own, so that it
/// holds up nothing else, telling how far it has got.
struct Finder<T> {
    jobs: mpsc::Sender<Job>,
    done: mpsc::Receiver<(SourceId, Arc<T>)>,
    /// How far each file asked for has got, 0 to 1.
    progress: Arc<Mutex<HashMap<SourceId, f64>>>,
    /// The files asked for, found or not.
    asked: HashSet<SourceId>,
}

impl<T: Send + Sync + 'static> Finder<T> {
    fn new(find: impl Fn(&Job, &mut dyn FnMut(f64)) -> T + Send + 'static) -> Self {
        let (jobs, todo) = mpsc::channel::<Job>();
        let (finished, done) = mpsc::channel();
        let progress = Arc::new(Mutex::new(HashMap::new()));
        let shared = Arc::clone(&progress);
        std::thread::spawn(move || {
            for job in todo {
                let set = |done: f64| {
                    if let Ok(mut progress) = shared.lock() {
                        progress.insert(job.id, done);
                    }
                };
                set(0.0);
                let found = find(&job, &mut |done| set(done));
                if finished.send((job.id, Arc::new(found))).is_err() {
                    break;
                }
            }
        });
        Self { jobs, done, progress, asked: HashSet::new() }
    }

    /// Asks for a file once; whether it is a job more.
    fn ask(&mut self, id: SourceId, hash: String, audio: Arc<Audio>) -> bool {
        self.asked.insert(id) && self.jobs.send(Job { id, hash, audio }).is_ok()
    }

    fn progress(&self, id: SourceId) -> Option<f64> {
        self.progress.lock().ok()?.get(&id).copied()
    }

    /// What was found since the last call.
    fn take(&mut self) -> Vec<(SourceId, Arc<T>)> {
        let done: Vec<_> = self.done.try_iter().collect();
        if let Ok(mut progress) = self.progress.lock() {
            for (id, _) in &done {
                progress.remove(id);
            }
        }
        done
    }
}

impl Analyser {
    pub fn new(cache_dir: &Path) -> Self {
        let (jobs, todo) = mpsc::channel::<Job>();
        let (finished, done) = mpsc::channel();
        let cache = AnalysisCache::new(cache_dir);
        std::thread::spawn(move || {
            for job in todo {
                let (analysis, _) = cache.get(&job.hash, job.audio.rate, &job.audio.channels);
                if finished.send((job.id, Arc::new(analysis))).is_err() {
                    break;
                }
            }
        });
        let (pitch, played) = (PitchCache::new(cache_dir), PlayedCache::new(cache_dir));
        let pitch = Finder::new(move |job, report| pitch.get(&job.hash, job.audio.rate, &job.audio.channels, report).0);
        let played = Finder::new(move |job, report| played.get(&job.hash, job.audio.rate, &job.audio.channels, report).0);
        Self { jobs, done, waiting: 0, pitch, played }
    }

    /// Asks for the pitch of a loaded file, once: `take_pitch` hands it over when found.
    pub fn find_pitch(&mut self, id: SourceId, hash: String, audio: Arc<Audio>) {
        self.waiting += self.pitch.ask(id, hash, audio) as usize;
    }

    /// Whether the pitch of a file was asked for.
    pub fn pitch_asked(&self, id: SourceId) -> bool {
        self.pitch.asked.contains(&id)
    }

    /// How far the pitch of a file being found has got, 0 to 1.
    pub fn pitch_progress(&self, id: SourceId) -> Option<f64> {
        self.pitch.progress(id)
    }

    /// The pitches found since the last call.
    pub fn take_pitch(&mut self) -> Vec<(SourceId, Arc<Pitch>)> {
        let done = self.pitch.take();
        self.waiting -= done.len().min(self.waiting);
        done
    }

    /// As the pitch: the notes played together in a loaded file.
    pub fn find_played(&mut self, id: SourceId, hash: String, audio: Arc<Audio>) {
        self.waiting += self.played.ask(id, hash, audio) as usize;
    }

    pub fn played_asked(&self, id: SourceId) -> bool {
        self.played.asked.contains(&id)
    }

    /// Another project is opened, whose session knows no notes: they are asked for again, and
    /// come from the cache.
    pub fn forget_played(&mut self) {
        self.played.asked.clear();
    }

    pub fn played_progress(&self, id: SourceId) -> Option<f64> {
        self.played.progress(id)
    }

    pub fn take_played(&mut self) -> Vec<(SourceId, Arc<Played>)> {
        let done = self.played.take();
        self.waiting -= done.len().min(self.waiting);
        done
    }

    /// Queues a loaded file; `hash` is its content hash, the cache's key.
    pub fn analyse(&mut self, id: SourceId, hash: String, audio: Arc<Audio>) {
        if self.jobs.send(Job { id, hash, audio }).is_ok() {
            self.waiting += 1;
        }
    }

    /// The files analysed since the last call.
    pub fn take(&mut self) -> Vec<(SourceId, Arc<Analysis>)> {
        let done: Vec<_> = self.done.try_iter().collect();
        self.waiting -= done.len().min(self.waiting);
        done
    }
}
