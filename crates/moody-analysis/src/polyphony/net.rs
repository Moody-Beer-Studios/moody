//! The network of Basic Pitch (Spotify, Apache-2.0: `LICENSE` and `NOTICE` beside this
//! file), run by hand: a few small convolutions over a picture of the sound with three
//! bins a semitone, no runtime and no dependency. What was changed from the original: the
//! model file (`nmp.onnx` of basic-pitch 0.4.0) is read as its bare numbers, and the
//! layers are written out here in Rust.
//!
//! It looks at two seconds at a time, at 22 050 Hz, and says for every 11.6 ms and each of
//! the piano's 88 keys how much the key sounds and how much it starts.

use std::f32::consts::LN_10;

/// The rate the network hears at, the samples it is given at once, and the samples between its frames.
pub const RATE: f64 = 22_050.0;
pub const WINDOW: usize = 43_844;
pub const HOP: usize = 256;
/// The frames of a window and the keys, the lowest A0 (MIDI 21).
pub const FRAMES: usize = 172;
pub const KEYS: usize = 88;

/// The picture's bins: 36 an octave from A0, as many as fit under the Nyquist frequency.
const BINS: usize = 309;
const PER_OCTAVE: usize = 36;
const OCTAVES: usize = 9;
const LOWEST_HZ: f64 = 27.5;
/// The length of a kernel of the picture and of the filter that halves the rate.
const TAPS: usize = 256;
/// The bins the network sees (three a key), and for each of them the picture at these
/// distances: an octave under it, the bin itself and its harmonics 2 to 7.
const SEEN: usize = 3 * KEYS;
const HARMONICS: [isize; 8] = [-36, 0, 36, 57, 72, 84, 93, 101];

/// The trained numbers, little-endian f32s in the order `Net::new` takes them.
const WEIGHTS: &[u8] = include_bytes!("weights.f32");

/// What the network says of a window: `FRAMES` rows of `KEYS`, 0 to 1.
pub struct Heard {
    /// How much a key sounds.
    pub sounds: Vec<f32>,
    /// How much a key starts.
    pub starts: Vec<f32>,
}

/// A stack of `channels` pictures, each `FRAMES` rows of `width`.
struct Stack {
    width: usize,
    data: Vec<f32>,
}

impl Stack {
    fn new(channels: usize, width: usize) -> Self {
        Self { width, data: vec![0.0; channels * FRAMES * width] }
    }

    fn row(&self, channel: usize, frame: usize) -> &[f32] {
        let at = (channel * FRAMES + frame) * self.width;
        &self.data[at..at + self.width]
    }

    fn map(mut self, f: impl Fn(f32) -> f32) -> Self {
        self.data.iter_mut().for_each(|v| *v = f(*v));
        self
    }
}

/// A convolution: `outs` × `ins` kernels of `tall` frames by `wide` bins, zeros around the
/// picture, every `stride`th bin kept.
struct Conv {
    ins: usize,
    outs: usize,
    tall: usize,
    wide: usize,
    stride: usize,
    /// Zeros put before the first bin.
    before: usize,
    kernel: Vec<f32>,
    bias: Vec<f32>,
}

impl Conv {
    fn run(&self, x: &Stack) -> Stack {
        let width = x.width / self.stride;
        let mut y = Stack::new(self.outs, width);
        // Every input row once, padded and split by where its bins fall in a stride, so
        // that each weight below is one run over neighbouring numbers.
        let long = width + self.wide.div_ceil(self.stride) + 1;
        let lane = self.stride * long;
        let mut lanes = vec![0.0f32; self.ins * FRAMES * lane];
        for (i, v) in lanes.chunks_exact_mut(lane).enumerate() {
            for (bin, s) in x.row(i / FRAMES, i % FRAMES).iter().enumerate() {
                let at = bin + self.before;
                if at / self.stride < long {
                    v[at % self.stride * long + at / self.stride] = *s;
                }
            }
        }
        for (i, out) in y.data.chunks_exact_mut(width).enumerate() {
            let (o, frame) = (i / FRAMES, i % FRAMES);
            out.fill(self.bias[o]);
            for c in 0..self.ins {
                for t in 0..self.tall {
                    // As many frames before as after.
                    let Some(from) = (frame + t).checked_sub(self.tall / 2).filter(|f| *f < FRAMES) else { continue };
                    let row = &lanes[(c * FRAMES + from) * lane..][..lane];
                    let weights = &self.kernel[((o * self.ins + c) * self.tall + t) * self.wide..][..self.wide];
                    for (w, weight) in weights.iter().enumerate() {
                        let x = &row[w % self.stride * long + w / self.stride..][..width];
                        for (y, x) in out.iter_mut().zip(x) {
                            *y += weight * x;
                        }
                    }
                }
            }
        }
        y
    }
}

/// The picture's kernel of one bin of the top octave: a cosine and a sine under a Hann window.
struct Wave {
    cos: [f32; TAPS],
    sin: [f32; TAPS],
}

pub struct Net {
    waves: Vec<Wave>,
    /// What each bin is scaled by: the root of the samples its kernel would span at `RATE`.
    scale: Vec<f32>,
    /// The filter before each halving of the rate.
    halve: Vec<f32>,
    /// The picture's levels are stretched and moved by these.
    norm: [f32; 2],
    contour: [Conv; 2],
    start: Conv,
    sound: [Conv; 2],
    starts: Conv,
}

impl Net {
    pub fn new() -> Self {
        let mut numbers = WEIGHTS.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b));
        let mut take = |n: usize| -> Vec<f32> { numbers.by_ref().take(n).collect() };
        let halve = take(TAPS);
        let norm = take(2);
        let mut conv = |outs: usize, ins: usize, tall: usize, wide: usize, stride: usize, before: usize| Conv {
            ins,
            outs,
            tall,
            wide,
            stride,
            before,
            kernel: take(outs * ins * tall * wide),
            bias: take(outs),
        };
        let contour = [conv(8, 8, 3, 39, 1, 19), conv(1, 8, 5, 5, 1, 2)];
        let start = conv(32, 8, 5, 5, 3, 1);
        let sound = [conv(32, 1, 7, 7, 3, 2), conv(1, 32, 7, 3, 1, 1)];
        let starts = conv(1, 33, 3, 3, 1, 1);

        // A bin's kernel spans this many periods.
        let periods = 1.0 / (2f64.powf(1.0 / PER_OCTAVE as f64) - 1.0);
        let hz = |bin: usize| LOWEST_HZ * 2f64.powf(bin as f64 / PER_OCTAVE as f64);
        let span = |bin: usize| (periods * RATE / hz(bin)).ceil();
        let waves = (BINS - PER_OCTAVE..BINS)
            .map(|bin| {
                let n = span(bin) as usize;
                // The middle of the kernel, where its phase is 0, half a sample late when it is odd.
                let (first, half) = (TAPS / 2 - n.div_ceil(2), n.div_ceil(2));
                let mut wave = Wave { cos: [0.0; TAPS], sin: [0.0; TAPS] };
                for i in 0..n {
                    let window = (1.0 - (std::f64::consts::TAU * i as f64 / n as f64).cos()) / n as f64;
                    let phase = std::f64::consts::TAU * hz(bin) / RATE * (i as f64 - half as f64);
                    wave.cos[first + i] = (window * phase.cos()) as f32;
                    wave.sin[first + i] = (window * phase.sin()) as f32;
                }
                wave
            })
            .collect();
        let scale = (0..BINS).map(|bin| span(bin).sqrt() as f32).collect();
        Self { waves, scale, halve, norm: [norm[0], norm[1]], contour, start, sound, starts }
    }

    /// What is heard in `x`, `WINDOW` samples at `RATE`.
    pub fn hear(&self, x: &[f32]) -> Heard {
        let seen = self.stacked(&self.picture(x));
        let relu = |v: f32| v.max(0.0);
        let sigmoid = |v: f32| 1.0 / (1.0 + (-v).exp());
        let contour = self.contour[1].run(&self.contour[0].run(&seen).map(relu)).map(sigmoid);
        let sounds = self.sound[1].run(&self.sound[0].run(&contour).map(relu)).map(sigmoid);
        // Where a key starts is told from the picture and from where it sounds.
        let mut both = Stack { width: KEYS, data: sounds.data.clone() };
        both.data.extend(self.start.run(&seen).map(relu).data);
        let starts = self.starts.run(&both).map(sigmoid);
        Heard { sounds: sounds.data, starts: starts.data }
    }

    /// The level of every bin at every frame (`FRAMES` rows of `BINS`), 0 for the window's
    /// quietest and 1 for its loudest. The top octave is found first and the rate halved
    /// for each octave under it.
    fn picture(&self, x: &[f32]) -> Vec<f32> {
        debug_assert_eq!(x.len(), WINDOW);
        let mut out = vec![0.0f32; FRAMES * BINS];
        let mut x = x.to_vec();
        for octave in 0..OCTAVES {
            let hop = HOP >> octave;
            // The sound mirrored past its ends.
            let mirrored: Vec<f32> = (0..x.len() + TAPS)
                .map(|i| {
                    let i = (i as isize - (TAPS / 2) as isize).unsigned_abs();
                    x[if i < x.len() { i } else { 2 * (x.len() - 1) - i }]
                })
                .collect();
            for (k, wave) in self.waves.iter().enumerate() {
                // The lowest octave's lowest bins lie under the picture.
                let Some(bin) = (BINS + k).checked_sub(PER_OCTAVE * (octave + 1)) else { continue };
                for frame in 0..FRAMES {
                    let part = &mirrored[frame * hop..][..TAPS];
                    let (re, im) = (dot(part, &wave.cos), dot(part, &wave.sin));
                    let square = (re * re + im * im) * self.scale[bin] * self.scale[bin];
                    out[frame * BINS + bin] = 10.0 / LN_10 * (square + 1e-10).ln();
                }
            }
            if octave + 1 < OCTAVES {
                let mut padded = vec![0.0f32; x.len() + TAPS - 2];
                padded[TAPS / 2 - 1..][..x.len()].copy_from_slice(&x);
                x = padded.windows(TAPS).step_by(2).map(|part| dot(part, &self.halve)).collect();
            }
        }
        let quietest = out.iter().copied().fold(f32::INFINITY, f32::min);
        let range = out.iter().copied().fold(f32::NEG_INFINITY, f32::max) - quietest;
        out.iter_mut().for_each(|v| *v = if range > 0.0 { (*v - quietest) / range } else { 0.0 });
        out
    }

    /// The picture as the network sees it: for each bin the level there and at its harmonics.
    fn stacked(&self, picture: &[f32]) -> Stack {
        let mut out = Stack::new(HARMONICS.len(), SEEN);
        for (i, row) in out.data.as_chunks_mut::<SEEN>().0.iter_mut().enumerate() {
            let (away, frame) = (HARMONICS[i / FRAMES], i % FRAMES);
            let levels = &picture[frame * BINS..][..BINS];
            for (bin, v) in row.iter_mut().enumerate() {
                *v = bin.checked_add_signed(away).and_then(|b| levels.get(b)).map_or(0.0, |l| l * self.norm[0] + self.norm[1]);
            }
        }
        out
    }
}

/// The sum of the products, in eight lanes so that it is as fast as the machine allows.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut lanes = [0.0f32; 8];
    for (a, b) in a.as_chunks::<8>().0.iter().zip(b.as_chunks::<8>().0) {
        for ((l, a), b) in lanes.iter_mut().zip(a).zip(b) {
            *l += a * b;
        }
    }
    lanes.iter().sum()
}
