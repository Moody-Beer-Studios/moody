//! The small network that spells out spoken words, run by hand on the sound as it comes in:
//! convolutions over time on 40 bands of the sound's spectrum, no runtime. It was taught by
//! `tools/voice/` (see its README) and knows the words of `WORDS`, and that something else
//! was said; guitar under or over the voice is nothing to it.
//!
//! Every 40 ms it says for each word how likely it was just said. A word shows once, in one
//! or a few of these steps near where it was recognisable, and silence or music in the rest.

use moody_dsp::complex::Complex;
use moody_dsp::spectrum::Fft;
use std::collections::VecDeque;

/// The rate the network hears at, and the samples between its spectra.
pub const RATE: f64 = 16_000.0;
const HOP: usize = 160;
/// The seconds between its answers.
pub const STEP: f64 = 0.04;
const FFT: usize = 512;
/// The Hann window, in the middle of the transform's frame.
const WINDOW: usize = 400;
const BANDS: usize = 40;
/// How fast the level it is measured against follows the sound: a share a spectrum.
const FOLLOW: f32 = 0.01;

/// The words it knows, in the order it was taught them. Its first answer is that nothing was
/// said, its second that some other word was, and then come these.
pub const WORDS: [&str; 56] = [
    "stop",
    "pause",
    "play",
    "record",
    "again",
    "redo",
    "undo",
    "another",
    "take",
    "next",
    "track",
    "previous",
    "keep",
    "it",
    "go",
    "back",
    "moody",
    "from",
    "to",
    "range",
    "no",
    "loop",
    "bar",
    "bars",
    "listen",
    "drop",
    "one",
    "hundred",
    "and",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "zero",
];
/// Nothing, another word, and the words.
pub const ANSWERS: usize = 2 + WORDS.len();

/// The layers, as inputs, outputs, frames looked at, frames of them ahead, and frames a step.
const FIRST: (usize, usize) = (BANDS, 96);
const WIDE: usize = 160;
const BLOCKS: usize = 10;
const TALL: usize = 9;

/// The taught numbers: a layer after the other, for every output of it a scale, an offset (as
/// little-endian f32s) and its weights in 127ths of the scale.
const WEIGHTS: &[u8] = include_bytes!("weights.i8");

struct Reader(&'static [u8]);

impl Reader {
    fn f32(&mut self) -> f32 {
        let (head, rest) = self.0.split_at(4);
        self.0 = rest;
        f32::from_le_bytes([head[0], head[1], head[2], head[3]])
    }

    /// `outs` rows of `each` weights, and the offsets.
    fn layer(&mut self, outs: usize, each: usize) -> (Vec<f32>, Vec<f32>) {
        let (mut weights, mut offsets) = (Vec::with_capacity(outs * each), Vec::with_capacity(outs));
        for _ in 0..outs {
            let scale = self.f32() / 127.0;
            offsets.push(self.f32());
            let (row, rest) = self.0.split_at(each);
            self.0 = rest;
            weights.extend(row.iter().map(|b| *b as i8 as f32 * scale));
        }
        (weights, offsets)
    }
}

/// The last frames a layer has been given.
struct Past(VecDeque<Vec<f32>>);

impl Past {
    fn new(frames: usize, width: usize) -> Self {
        Self((0..frames).map(|_| vec![0.0; width]).collect())
    }

    fn push(&mut self, frame: &[f32]) {
        if let Some(mut oldest) = self.0.pop_front() {
            oldest.copy_from_slice(frame);
            self.0.push_back(oldest);
        }
    }
}

/// A convolution that sees every input over some frames and answers every second frame.
struct Halving {
    past: Past,
    weights: Vec<f32>,
    offsets: Vec<f32>,
    odd: bool,
}

const HALVING_TALL: usize = 5;

impl Halving {
    fn new(from: &mut Reader, ins: usize, outs: usize) -> Self {
        let (weights, offsets) = from.layer(outs, ins * HALVING_TALL);
        Self { past: Past::new(HALVING_TALL, ins), weights, offsets, odd: false }
    }

    fn push(&mut self, frame: &[f32]) -> Option<Vec<f32>> {
        self.past.push(frame);
        self.odd = !self.odd;
        // The first frame is answered, then every second one.
        if !self.odd {
            return None;
        }
        let each = frame.len() * HALVING_TALL;
        let answer = self.weights.chunks_exact(each).zip(&self.offsets).map(|(row, offset)| {
            let seen = row.chunks_exact(frame.len()).zip(&self.past.0);
            (seen.map(|(w, x)| dot(w, x)).sum::<f32>() + offset).max(0.0)
        });
        Some(answer.collect())
    }
}

/// A block: each channel over time on its own, then all channels at once, added to what
/// came in. The blocks that look a frame ahead answer a frame later.
struct Block {
    past: Past,
    ahead: usize,
    /// How many frames it has yet to wait for before it answers.
    wait: usize,
    own: Vec<f32>,
    own_offsets: Vec<f32>,
    all: Vec<f32>,
    all_offsets: Vec<f32>,
}

impl Block {
    fn new(from: &mut Reader, ahead: usize) -> Self {
        let (own, own_offsets) = from.layer(WIDE, TALL);
        let (all, all_offsets) = from.layer(WIDE, WIDE);
        Self { past: Past::new(TALL, WIDE), ahead, wait: ahead, own, own_offsets, all, all_offsets }
    }

    fn push(&mut self, frame: &[f32]) -> Option<Vec<f32>> {
        self.past.push(frame);
        if self.wait > 0 {
            self.wait -= 1;
            return None;
        }
        let mut mid = self.own_offsets.clone();
        for (t, past) in self.past.0.iter().enumerate() {
            for (c, (m, x)) in mid.iter_mut().zip(past).enumerate() {
                *m += self.own[c * TALL + t] * x;
            }
        }
        let now = &self.past.0[TALL - 1 - self.ahead];
        let rows = self.all.as_chunks::<WIDE>().0.iter().zip(&self.all_offsets);
        Some(rows.zip(now).map(|((row, offset), x)| x + (dot(row, &mid) + offset).max(0.0)).collect())
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    // In lanes, which the compiler turns into the processor's vectors.
    let mut sums = [0.0f32; 8];
    let (a8, a_rest) = a.as_chunks::<8>();
    let (b8, b_rest) = b.as_chunks::<8>();
    for (a, b) in a8.iter().zip(b8) {
        for (s, (a, b)) in sums.iter_mut().zip(a.iter().zip(b)) {
            *s += a * b;
        }
    }
    sums.iter().sum::<f32>() + a_rest.iter().zip(b_rest).map(|(a, b)| a * b).sum::<f32>()
}

pub struct Net {
    fft: Fft,
    window: Vec<f64>,
    /// For each band the first bin it hears, and how much of it and those after.
    bands: Vec<(usize, Vec<f32>)>,
    /// Sound not yet looked at.
    sound: Vec<f32>,
    /// The level the bands are measured against.
    level: Option<f32>,
    first: Halving,
    second: Halving,
    blocks: Vec<Block>,
    last: (Vec<f32>, Vec<f32>),
}

impl Net {
    pub fn new() -> Self {
        let from = &mut Reader(WEIGHTS);
        let first = Halving::new(from, FIRST.0, FIRST.1);
        let second = Halving::new(from, FIRST.1, WIDE);
        let blocks = (0..BLOCKS).map(|n| Block::new(from, usize::from(n % 2 == 0 && n < 8))).collect();
        let last = from.layer(ANSWERS, WIDE);
        let window = (0..WINDOW).map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / WINDOW as f64).cos()).collect();
        Self { fft: Fft::new(FFT), window, bands: bands(), sound: Vec::new(), level: None, first, second, blocks, last }
    }

    /// Hears `sound`, mono at `RATE`, and hands every answer that is ready to `each`: the
    /// likelihood of nothing, of another word, and of each of `WORDS`.
    pub fn push(&mut self, sound: &[f32], mut each: impl FnMut(&[f32])) {
        self.sound.extend_from_slice(sound);
        let mut at = 0;
        while at + FFT <= self.sound.len() {
            let bands = self.look(at);
            at += HOP;
            let Some(mut frame) = self.first.push(&bands).and_then(|f| self.second.push(&f)) else { continue };
            let through = self.blocks.iter_mut().try_for_each(|block| {
                frame = block.push(&frame)?;
                Some(())
            });
            if through.is_none() {
                continue;
            }
            let (weights, offsets) = &self.last;
            let mut said: Vec<f32> = weights.as_chunks::<WIDE>().0.iter().zip(offsets).map(|(w, o)| dot(w, &frame) + o).collect();
            let most = said.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            said.iter_mut().for_each(|s| *s = (*s - most).exp());
            let sum: f32 = said.iter().sum();
            said.iter_mut().for_each(|s| *s /= sum);
            each(&said);
        }
        self.sound.drain(..at);
    }

    /// The bands of the frame at `at`, against the level so far.
    fn look(&mut self, at: usize) -> [f32; BANDS] {
        let mut frame = [Complex::default(); FFT];
        let off = (FFT - WINDOW) / 2;
        for (i, w) in self.window.iter().enumerate() {
            frame[off + i].re = w * self.sound[at + off + i] as f64;
        }
        self.fft.run(&mut frame);
        let mut out = [0.0; BANDS];
        for (band, (first, shares)) in out.iter_mut().zip(&self.bands) {
            let power: f32 = shares.iter().zip(&frame[*first..]).map(|(s, c)| s * c.norm_sqr() as f32).sum();
            *band = (power + 1e-6).ln();
        }
        let mean = out.iter().sum::<f32>() / BANDS as f32;
        let level = self.level.unwrap_or(mean);
        let level = level + FOLLOW * (mean - level);
        self.level = Some(level);
        out.map(|b| (b - level) / 4.0)
    }
}

/// Triangles evenly spread over 60 to 7600 Hz as the ear hears pitch, each reaching to the
/// middles of its neighbours.
fn bands() -> Vec<(usize, Vec<f32>)> {
    let mel = |hz: f64| 2595.0 * (1.0 + hz / 700.0).log10();
    let hz = |mel: f64| 700.0 * (10f64.powf(mel / 2595.0) - 1.0);
    let (low, high) = (mel(60.0), mel(7600.0));
    let edge = |i: usize| hz(low + (high - low) * i as f64 / (BANDS + 1) as f64);
    (0..BANDS)
        .map(|i| {
            let (from, mid, to) = (edge(i), edge(i + 1), edge(i + 2));
            let share = |bin: usize| {
                let f = bin as f64 * RATE / FFT as f64;
                ((f - from) / (mid - from)).min((to - f) / (to - mid)).max(0.0) as f32
            };
            let first = (0..FFT / 2).find(|b| share(*b) > 0.0).unwrap_or(0);
            (first, (first..=FFT / 2).map(share).take_while(|s| *s > 0.0).collect())
        })
        .collect()
}
