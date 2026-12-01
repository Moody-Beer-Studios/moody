//! The analysis cache. Results are stored outside the project, in the OS cache directory,
//! keyed by the content hash of the audio file (S-3): they survive moving or renaming the
//! project, are shared between projects, and deleting them loses nothing but time.

use crate::Peaks;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// The version is in the magic: files of an older layout (`MDPEAKS1`, one merged channel)
/// do not match it, count as not cached and are rebuilt.
const MAGIC: &[u8; 8] = b"MDPEAKS2";

/// The hash of a file's contents, as hex.
pub fn content_hash(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(hasher.finalize().to_hex().to_string());
        }
        hasher.update(&buffer[..n]);
    }
}

/// Where the cache lives when nothing else is configured.
pub fn default_cache_dir() -> PathBuf {
    let home = || PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    if cfg!(target_os = "macos") {
        home().join("Library/Caches/Moody")
    } else if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Moody/Cache")
    } else {
        std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".cache")).join("moody")
    }
}

#[derive(Clone, Debug)]
pub struct PeakCache {
    dir: PathBuf,
}

impl PeakCache {
    /// A cache inside `cache_dir`; nothing is created until something is stored.
    pub fn new(cache_dir: &Path) -> Self {
        Self { dir: cache_dir.join("peaks") }
    }

    fn file(&self, hash: &str) -> PathBuf {
        self.dir.join(format!("{hash}.peaks"))
    }

    /// The cached peaks of the file with this content hash. Anything unreadable counts
    /// as not cached.
    pub fn load(&self, hash: &str) -> Option<Peaks> {
        if hash.is_empty() {
            return None;
        }
        let bytes = fs::read(self.file(hash)).ok()?;
        let body = bytes.strip_prefix(MAGIC)?;
        let (header, values) = body.split_at_checked(16)?;
        let channels = u64::from_le_bytes(header[..8].try_into().ok()?) as usize;
        let count = u64::from_le_bytes(header[8..].try_into().ok()?) as usize;
        if channels == 0 || values.len() != channels.checked_mul(count)?.checked_mul(8)? {
            return None;
        }
        let value = |bytes: &[u8]| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let pairs = values.as_chunks::<8>().0;
        let bases = (0..channels)
            .map(|c| pairs[c * count..(c + 1) * count].iter().map(|pair| (value(&pair[..4]), value(&pair[4..]))).collect())
            .collect();
        Some(Peaks::from_bases(bases))
    }

    pub fn store(&self, hash: &str, peaks: &Peaks) -> io::Result<()> {
        if hash.is_empty() {
            return Ok(());
        }
        fs::create_dir_all(&self.dir)?;
        let count = peaks.bases().next().map_or(0, <[_]>::len);
        let mut bytes = Vec::with_capacity(24 + peaks.channel_count() * count * 8);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&(peaks.channel_count() as u64).to_le_bytes());
        bytes.extend_from_slice(&(count as u64).to_le_bytes());
        for base in peaks.bases() {
            for (lo, hi) in base {
                bytes.extend_from_slice(&lo.to_le_bytes());
                bytes.extend_from_slice(&hi.to_le_bytes());
            }
        }
        // Written beside the target and renamed, so a reader never sees half a file; each
        // thread its own, as the loader's workers may store the same file's at once.
        let thread = format!("{:?}", std::thread::current().id()).replace(|c: char| !c.is_ascii_digit(), "");
        let scratch = self.dir.join(format!(".{hash}.{thread}.tmp"));
        fs::write(&scratch, bytes)?;
        fs::rename(scratch, self.file(hash))
    }

    /// The peaks of a file, from the cache when it has them. Returns whether they came
    /// from the cache. A cache that cannot be written is not an error: the peaks are
    /// simply built again next time.
    pub fn get(&self, hash: &str, rate: u32, channels: &[Vec<f32>]) -> (Peaks, bool) {
        if let Some(peaks) = self.load(hash) {
            return (peaks, true);
        }
        let peaks = Peaks::build(rate, channels);
        let _ = self.store(hash, &peaks);
        (peaks, false)
    }
}
