//! What Moody works out about audio files, and the cache it keeps the results in.

mod cache;
mod peaks;

pub use cache::{PeakCache, content_hash, default_cache_dir};
pub use peaks::Peaks;
