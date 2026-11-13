//! Works out each loaded file's transients and levels (D-8, D-11) on a thread of its own,
//! after its waveform is up, so that neither opening a project nor drawing waits for it.
//! Results are cached beside the peaks by content hash: a file is analysed once.

use moody_analysis::{Analysis, AnalysisCache};
use moody_engine::Audio;
use moody_model::SourceId;
use std::path::Path;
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
        Self { jobs, done, waiting: 0 }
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
