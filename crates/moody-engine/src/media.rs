//! Decoded audio, held in memory and shared with the audio thread. Reading from disk
//! while playing comes later; the plan only needs "the samples of this source".

use crate::Error;
use moody_analysis::Sung;
use moody_model::{Project, SourceId};
use std::collections::HashMap;
use std::io::Read;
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

    /// Decodes a WAV file. The samples are read in blocks straight into their channels:
    /// hound's reader, a call a sample, took ten seconds for a song's gigabyte of sources.
    pub fn load_wav(path: &Path) -> Result<Audio, Error> {
        let fail = |e: hound::Error| Error(format!("{}: {e}", path.display()));
        let reader = hound::WavReader::open(path).map_err(fail)?;
        let spec = reader.spec();
        let count = spec.channels.max(1) as usize;
        let frames = reader.len() as usize / count;
        let width = sample_width(path).map_err(|e| fail(e.into()))?;
        let bits = spec.bits_per_sample;
        let scale = 1.0 / (1u64 << (bits.clamp(1, 32) - 1)) as f32;
        let data = &mut reader.into_inner();
        let channels = match (spec.sample_format, width, bits) {
            (hound::SampleFormat::Float, 4, 32) => {
                decode_into(data, count, frames, width, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
            (hound::SampleFormat::Int, 1, 8) => decode_into(data, count, frames, width, |b| (b[0] as i32 - 128) as f32 * scale),
            (hound::SampleFormat::Int, 2, 16) => {
                decode_into(data, count, frames, width, |b| i16::from_le_bytes([b[0], b[1]]) as f32 * scale)
            }
            (hound::SampleFormat::Int, 3, 24) => {
                decode_into(data, count, frames, width, |b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 * scale)
            }
            (hound::SampleFormat::Int, 4, 24) => decode_into(data, count, frames, width, |b| {
                (i32::from_le_bytes([b[0], b[1], b[2], b[3]]) << 8 >> 8) as f32 * scale
            }),
            (hound::SampleFormat::Int, 4, 32) => {
                decode_into(data, count, frames, width, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 * scale)
            }
            _ => return Err(fail(hound::Error::Unsupported)),
        };
        Ok(Audio { rate: spec.sample_rate, channels: channels.map_err(|e| fail(e.into()))? })
    }
}

/// Reads `frames` frames of `count` interleaved channels, each sample `width` bytes, into
/// one vector a channel.
fn decode_into(
    data: &mut impl Read,
    count: usize,
    frames: usize,
    width: usize,
    decode: impl Fn(&[u8]) -> f32,
) -> std::io::Result<Vec<Vec<f32>>> {
    const BLOCK_FRAMES: usize = 16_384;
    let mut channels = vec![Vec::with_capacity(frames); count];
    let mut block = vec![0u8; BLOCK_FRAMES * count * width];
    let mut left = frames;
    while left > 0 {
        let n = left.min(BLOCK_FRAMES);
        let bytes = &mut block[..n * count * width];
        data.read_exact(bytes)?;
        for (c, channel) in channels.iter_mut().enumerate() {
            let samples = bytes[c * width..].chunks(width * count).map(|frame| decode(&frame[..width]));
            channel.extend(samples);
        }
        left -= n;
    }
    Ok(channels)
}

/// The bytes each sample of a WAV file takes, from its `fmt ` chunk: 24-bit samples are
/// stored in three bytes or four, which hound does not tell.
fn sample_width(path: &Path) -> std::io::Result<usize> {
    let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "no fmt chunk");
    let mut file = std::io::BufReader::new(std::fs::File::open(path)?);
    let mut riff = [0u8; 12];
    file.read_exact(&mut riff)?;
    loop {
        let mut head = [0u8; 8];
        file.read_exact(&mut head)?;
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        if &head[..4] == b"fmt " {
            let mut fmt = [0u8; 14];
            file.read_exact(&mut fmt)?;
            let channels = u16::from_le_bytes([fmt[2], fmt[3]]).max(1);
            let align = u16::from_le_bytes([fmt[12], fmt[13]]);
            return match (align / channels) as usize {
                0 => Err(bad()),
                width => Ok(width),
            };
        }
        // Chunks are padded to an even length.
        file.seek_relative(len as i64 + (len & 1) as i64)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// What hound's own reader makes of a file, as `load_wav` did before it read in blocks.
    fn by_hound(path: &Path) -> Vec<Vec<f32>> {
        let mut reader = hound::WavReader::open(path).unwrap();
        let spec = reader.spec();
        let samples: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => reader.samples::<f32>().map(Result::unwrap).collect(),
            hound::SampleFormat::Int => {
                let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
                reader.samples::<i32>().map(|s| s.unwrap() as f32 * scale).collect()
            }
        };
        let count = spec.channels as usize;
        (0..count).map(|c| samples.iter().skip(c).step_by(count).copied().collect()).collect()
    }

    #[test]
    fn every_kind_of_wav_reads_as_hound_reads_it() {
        let dir = tempfile::tempdir().unwrap();
        // More frames than a block, so that a block boundary and a short last block are read.
        let frames = 40_000;
        let formats = [
            (hound::SampleFormat::Int, 8, 1),
            (hound::SampleFormat::Int, 16, 2),
            (hound::SampleFormat::Int, 24, 3),
            (hound::SampleFormat::Int, 24, 4),
            (hound::SampleFormat::Int, 32, 4),
            (hound::SampleFormat::Float, 32, 4),
        ];
        for (format, bits, bytes) in formats {
            for channels in [1u16, 2, 3] {
                let path = dir.path().join(format!("{format:?}-{bits}-{bytes}-{channels}.wav"));
                let spec = hound::WavSpec { channels, sample_rate: 44_100, bits_per_sample: bits, sample_format: format };
                let ex = hound::WavSpecEx { spec, bytes_per_sample: bytes };
                let mut writer =
                    hound::WavWriter::new_with_spec_ex(std::io::BufWriter::new(std::fs::File::create(&path).unwrap()), ex)
                        .unwrap();
                let peak = ((1i64 << (bits - 1)) - 1) as f64;
                for n in 0..frames * channels as usize {
                    // Full scale both ways, and every sign.
                    let x = ((n as f64 * 0.37).sin() * 1.02).clamp(-1.0, 1.0);
                    match format {
                        hound::SampleFormat::Float => writer.write_sample(x as f32).unwrap(),
                        hound::SampleFormat::Int => writer.write_sample((x * peak).round() as i32).unwrap(),
                    }
                }
                writer.finalize().unwrap();
                let audio = Audio::load_wav(&path).unwrap();
                assert_eq!(audio.rate, 44_100);
                assert_eq!(audio.frames(), frames);
                assert!(audio.channels == by_hound(&path), "{} reads otherwise than hound reads it", path.display());
            }
        }
    }

    #[test]
    fn a_wav_cut_short_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("short.wav");
        let spec =
            hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        (0..20_000).for_each(|n| writer.write_sample(n as i16).unwrap());
        writer.finalize().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() - 1000]).unwrap();
        let e = Audio::load_wav(&path).err().expect("a file cut short does not load");
        assert!(e.0.contains("short.wav"), "{}", e.0);
    }
}
