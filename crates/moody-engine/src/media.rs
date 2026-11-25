//! Decoded audio, held in memory and shared with the audio thread. Reading from disk
//! while playing comes later; the plan only needs "the samples of this source".

use crate::Error;
use moody_analysis::Sung;
use moody_model::{Project, SourceId};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// The samples of one audio file, one vector per channel.
pub struct Audio {
    pub rate: u32,
    pub channels: Vec<Vec<f32>>,
}

impl Audio {
    pub fn frames(&self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }

    pub fn secs(&self) -> f64 {
        self.frames() as f64 / self.rate as f64
    }

    /// The sample rate, channel count and length in frames of a WAV file, read from its
    /// header without decoding it.
    pub fn probe_wav(path: &Path) -> Result<(u32, u16, u64), Error> {
        let reader = hound::WavReader::open(path).map_err(|e| Error(format!("{}: {e}", path.display())))?;
        let spec = reader.spec();
        Ok((spec.sample_rate, spec.channels, reader.duration() as u64))
    }

    pub fn load_wav(path: &Path) -> Result<Audio, Error> {
        let fail = |e: hound::Error| Error(format!("{}: {e}", path.display()));
        let mut reader = hound::WavReader::open(path).map_err(fail)?;
        let spec = reader.spec();
        let count = spec.channels.max(1) as usize;
        let samples: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>().map_err(fail)?,
            hound::SampleFormat::Int => {
                let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
                reader.samples::<i32>().map(|s| s.map(|v| v as f32 * scale)).collect::<Result<_, _>>().map_err(fail)?
            }
        };
        let mut channels = vec![Vec::with_capacity(samples.len() / count); count];
        for frame in samples.chunks_exact(count) {
            for (channel, sample) in channels.iter_mut().zip(frame) {
                channel.push(*sample);
            }
        }
        Ok(Audio { rate: spec.sample_rate, channels })
    }
}

/// Writes interleaved stereo as a 32-bit float WAV.
pub fn save_wav(path: &Path, rate: u32, interleaved: &[f32]) -> Result<(), Error> {
    let fail = |e: hound::Error| Error(format!("{}: {e}", path.display()));
    let spec = hound::WavSpec { channels: 2, sample_rate: rate, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut writer = hound::WavWriter::create(path, spec).map_err(fail)?;
    for s in interleaved {
        writer.write_sample(*s).map_err(fail)?;
    }
    writer.finalize().map_err(fail)
}

/// The audio of a project's sources, and what is sung in them as far as it is found (16a):
/// what a tuned item is shifted from. Cheap to clone: the samples are shared.
#[derive(Clone, Default)]
pub struct Media {
    audio: HashMap<SourceId, Arc<Audio>>,
    sung: HashMap<SourceId, Arc<Sung>>,
}

impl Media {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, id: SourceId, audio: Audio) {
        self.audio.insert(id, Arc::new(audio));
    }

    pub fn get(&self, id: SourceId) -> Option<&Arc<Audio>> {
        self.audio.get(&id)
    }

    /// The pitch and notes of a source, once found: until then its tuned items play as sung.
    pub fn set_sung(&mut self, id: SourceId, sung: Arc<Sung>) {
        self.sung.insert(id, sung);
    }

    pub fn sung(&self, id: SourceId) -> Option<&Arc<Sung>> {
        self.sung.get(&id)
    }

    /// Loads every source that is not loaded yet; relative paths are looked up in
    /// `folder`. Returns the sources that could not be read, which will play as silence.
    pub fn load(&mut self, project: &Project, folder: &Path) -> Vec<(SourceId, Error)> {
        let mut missing = Vec::new();
        for source in &project.sources {
            if self.audio.contains_key(&source.id) {
                continue;
            }
            match Audio::load_wav(&folder.join(&source.path)) {
                Ok(audio) => self.insert(source.id, audio),
                Err(e) => missing.push((source.id, e)),
            }
        }
        missing
    }
}
