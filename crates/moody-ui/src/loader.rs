//! Decodes audio files and gets their waveform peaks on a worker thread, so opening a
//! project shows the timeline at once and the waveforms fill in afterwards.

use moody_analysis::{PeakCache, Peaks};
use moody_engine::Audio;
use moody_model::SourceId;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

pub(crate) struct Loaded {
    pub id: SourceId,
    pub result: Result<(Audio, Peaks), String>,
}

struct Job {
    id: SourceId,
    file: PathBuf,
    hash: String,
}

pub(crate) struct Loader {
    jobs: mpsc::Sender<Job>,
    done: mpsc::Receiver<Loaded>,
    /// Files handed over and not yet back.
    pub waiting: usize,
}

impl Loader {
    pub fn new(cache_dir: &Path) -> Self {
        let (jobs, todo) = mpsc::channel::<Job>();
        let (finished, done) = mpsc::channel();
        let cache = PeakCache::new(cache_dir);
        std::thread::spawn(move || {
            for job in todo {
                let result = Audio::load_wav(&job.file).map_err(|e| e.to_string()).map(|audio| {
                    let (peaks, _) = cache.get(&job.hash, audio.rate, &audio.channels);
                    (audio, peaks)
                });
                if finished.send(Loaded { id: job.id, result }).is_err() {
                    break;
                }
            }
        });
        Self { jobs, done, waiting: 0 }
    }

    /// Queues a file. `hash` is its content hash, the key of the peaks cache.
    pub fn load(&mut self, id: SourceId, file: PathBuf, hash: String) {
        if self.jobs.send(Job { id, file, hash }).is_ok() {
            self.waiting += 1;
        }
    }

    /// The files that have finished since the last call.
    pub fn take(&mut self) -> Vec<Loaded> {
        let loaded: Vec<Loaded> = self.done.try_iter().collect();
        self.waiting -= loaded.len().min(self.waiting);
        loaded
    }
}
