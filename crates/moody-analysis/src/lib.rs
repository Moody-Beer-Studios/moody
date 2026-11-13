//! What Moody works out about audio files, and the cache it keeps the results in.

mod analysis;
mod cache;
mod levels;
mod onsets;
mod peaks;

pub use analysis::{Analysis, AnalysisCache};
pub use cache::{PeakCache, content_hash, default_cache_dir};
pub use levels::Levels;
pub use onsets::{DEFAULT_SENSITIVITY, Onset, WEAKEST, detect, threshold};
pub use peaks::Peaks;
