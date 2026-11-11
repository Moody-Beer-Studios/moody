//! The spike's document: sources with their own sample rates, items placed in seconds.
//! Nothing here knows the device rate.

use std::error::Error;
use std::path::Path;
use std::sync::Arc;

pub struct Source {
    pub name: String,
    pub rate: u32,
    /// One Vec per channel (1 or 2). Held in memory: disk streaming is not part of the spike.
    pub ch: Vec<Vec<f32>>,
}

impl Source {
    pub fn mono(name: &str, rate: u32, data: Vec<f32>) -> Arc<Self> {
        Arc::new(Self { name: name.into(), rate, ch: vec![data] })
    }

    pub fn secs(&self) -> f64 {
        self.ch[0].len() as f64 / self.rate as f64
    }

    pub fn load_wav(path: &Path) -> Result<Arc<Self>, Box<dyn Error>> {
        let mut r = hound::WavReader::open(path)?;
        let spec = r.spec();
        let flat: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<_, _>>()?,
            hound::SampleFormat::Int => {
                let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
                r.samples::<i32>().map(|s| s.map(|v| v as f32 * scale)).collect::<Result<_, _>>()?
            }
        };
        let n = spec.channels as usize;
        let ch = (0..n.min(2)).map(|c| flat.iter().skip(c).step_by(n).copied().collect()).collect();
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        Ok(Arc::new(Self { name, rate: spec.sample_rate, ch }))
    }

    pub fn save_wav(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        let spec = hound::WavSpec {
            channels: self.ch.len() as u16,
            sample_rate: self.rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(path, spec)?;
        for i in 0..self.ch[0].len() {
            for c in &self.ch {
                w.write_sample(c[i])?;
            }
        }
        w.finalize()?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct Item {
    pub source: Arc<Source>,
    /// Position on the timeline, seconds.
    pub start: f64,
    pub len: f64,
    /// Where in the source the item starts, seconds.
    pub offset: f64,
    pub gain: f32,
}

#[derive(Clone)]
pub struct Track {
    pub name: String,
    pub gain: f32,
    pub items: Vec<Item>,
}

#[derive(Clone, Default)]
pub struct Project {
    pub tracks: Vec<Track>,
}

impl Project {
    pub fn end(&self) -> f64 {
        self.tracks.iter().flat_map(|t| &t.items).map(|i| i.start + i.len).fold(0.0, f64::max)
    }

    pub fn one(source: Arc<Source>) -> Self {
        let len = source.secs();
        Self { tracks: vec![Track { name: source.name.clone(), gain: 1.0, items: vec![Item { source, start: 0.0, len, offset: 0.0, gain: 1.0 }] }] }
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        ((self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 23) as f32 - 1.0
    }
}

const TAU: f64 = std::f64::consts::TAU;
/// The demo loop: 4 bars at 120 bpm.
pub const LOOP_LEN: f64 = 8.0;

fn drums(rate: u32) -> Vec<f32> {
    let mut out = vec![0.0f32; (LOOP_LEN * rate as f64) as usize];
    let mut rng = Rng(0x1234_5678_9abc_def1);
    for eighth in 0..16 {
        let at = (eighth as f64 * 0.25 * rate as f64) as usize;
        if eighth % 2 == 0 {
            let mut phase = 0.0;
            for i in 0..(0.35 * rate as f64) as usize {
                let t = i as f64 / rate as f64;
                phase += TAU * (48.0 + 120.0 * (-t * 28.0).exp()) / rate as f64;
                out[at + i] += (0.7 * phase.sin() * (-t * 11.0).exp() * (1.0 - t / 0.35)) as f32;
            }
        } else {
            let n = (0.04 * rate as f64) as usize;
            for i in 0..n {
                out[at + i] += 0.16 * rng.next() * (1.0 - i as f32 / n as f32).powi(2);
            }
        }
    }
    out
}

fn bass(rate: u32) -> Vec<f32> {
    let mut out = vec![0.0f32; (LOOP_LEN * rate as f64) as usize];
    let roots = [110.0, 110.0, 87.307, 97.999];
    for eighth in 0..32 {
        let f = roots[eighth / 8];
        let at = (eighth as f64 * 0.25 * rate as f64) as usize;
        let n = (0.24 * rate as f64) as usize;
        for i in 0..n {
            let t = i as f64 / rate as f64;
            let env = (t / 0.004).min(1.0) * (-t * 7.0).exp() * ((0.24 - t) / 0.01).min(1.0);
            let s: f64 = (1..=4).map(|h| (TAU * f * h as f64 * t).sin() / h as f64).sum();
            out[at + i] += (0.3 * s * env) as f32;
        }
    }
    out
}

fn pad(rate: u32) -> Vec<Vec<f32>> {
    let n = (LOOP_LEN * rate as f64) as usize;
    let chords = [[220.0, 261.626, 329.628], [220.0, 261.626, 329.628], [174.614, 220.0, 261.626], [195.998, 246.942, 293.665]];
    let mut ch = vec![vec![0.0f32; n]; 2];
    for (c, detune) in [(0, 0.998), (1, 1.002)] {
        for (bar, chord) in chords.iter().enumerate() {
            let at = (bar as f64 * 2.0 * rate as f64) as usize;
            for i in 0..2 * rate as usize {
                let t = i as f64 / rate as f64;
                let env = (t / 0.08).min(1.0) * ((2.0 - t) / 0.25).min(1.0);
                let s: f64 = chord.iter().map(|f| (TAU * f * detune * t).sin() + 0.3 * (TAU * f * 2.0 * t).sin()).sum();
                ch[c][at + i] += (0.07 * s * env) as f32;
            }
        }
    }
    ch
}

/// Writes the demo media if missing: three files at three different sample rates.
pub fn ensure_media(dir: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(dir)?;
    let files: [(&str, u32, Vec<Vec<f32>>); 3] = [
        ("drums-44100.wav", 44_100, vec![drums(44_100)]),
        ("bass-48000.wav", 48_000, vec![bass(48_000)]),
        ("pad-96000.wav", 96_000, pad(96_000)),
    ];
    for (name, rate, ch) in files {
        let path = dir.join(name);
        if !path.exists() {
            Source { name: name.into(), rate, ch }.save_wav(&path)?;
        }
    }
    Ok(())
}

/// Drums at 44.1 kHz, bass at 48 kHz and a pad at 96 kHz, each looped `loops` times.
/// If any source played at the wrong rate the chords would be out of tune with the bass
/// and the loop points would not meet.
pub fn demo(dir: &Path, loops: usize, copies: usize) -> Result<Project, Box<dyn Error>> {
    ensure_media(dir)?;
    let mut tracks = Vec::new();
    for copy in 0..copies {
        for file in ["drums-44100.wav", "bass-48000.wav", "pad-96000.wav"] {
            let source = Source::load_wav(&dir.join(file))?;
            let items = (0..loops)
                .map(|k| Item { source: source.clone(), start: k as f64 * LOOP_LEN, len: LOOP_LEN, offset: 0.0, gain: 1.0 })
                .collect();
            tracks.push(Track { name: format!("{} {}", source.name, copy + 1), gain: 1.0 / copies as f32, items });
        }
    }
    Ok(Project { tracks })
}

/// A 10 ms noise burst every half second: the reference signal for the latency measurement.
pub fn clicks(secs: f64) -> Project {
    let rate = 44_100u32;
    let mut data = vec![0.0f32; (secs * rate as f64) as usize];
    let mut rng = Rng(0xfeed_beef_cafe_0001);
    let mut t = 0.5;
    while t + 0.02 < secs {
        let at = (t * rate as f64) as usize;
        for s in &mut data[at..at + 441] {
            *s = 0.5 * rng.next();
        }
        t += 0.5;
    }
    Project::one(Source::mono("clicks", rate, data))
}
