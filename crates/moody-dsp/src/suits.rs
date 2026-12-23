//! What a sound is best stretched as, found from the sound alone: a voice, held chords, or
//! any sound (`stretch`'s grains), for an item that is not told (`StretchMode::Auto`).
//!
//! A voice is known by its pitch: there is one, over much of the sound, and it is never
//! still, where a string's or a key's is. Held chords are not known by what they are but by
//! what helps them: a few seconds are stretched both ways, and the vocoder is taken where its
//! partials come out clearly nearer the source's. A riff, a kit and a band come out alike,
//! and keep the grains, whose attacks are the sharper.
//!
//! It is found once for a whole source, from a few pieces of it, so that every part of a take
//! is stretched alike. It decides how a song sounds: a change here, or in what
//! `pitch::detect` finds at its defaults, is a new version of the stretching.

use crate::complex::Complex;
use crate::pitch::{Settings, detect};
use crate::spectrum::Fft;
use crate::stretch::{Input, Stretcher, Wsola};
use crate::vocoder::{Vocoder, play};
use std::f64::consts::TAU;
use std::ops::Range;

/// What a sound is best stretched as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suits {
    Any,
    Voice,
    Chords,
}

/// How much is listened to: so many pieces at most, each so long, seconds, out of what is no
/// quieter than this under the loudest, dB.
const PIECES: usize = 4;
const PIECE: f64 = 6.0;
const QUIET: f64 = 20.0;
/// Shorter than this there is too little to tell by, seconds.
const LEAST: f64 = 0.5;

/// A frame of the pitch counts when it is no quieter than this under the loud ones, dB.
const HEARD: f64 = 25.0;
/// A voice has a pitch for at least this share of what is heard, weighed by how sure it is
/// (speech 0.37 and up, a band's mix under 0.12),
const VOICED: f64 = 0.33;
/// a tenth of it at most under this, Hz (a distorted low guitar is found at the bottom of the
/// range, 50 to 56; a low voice at 75),
const LOW: f64 = 65.0;
/// and moves less than `STILL` cents in `STEP` seconds for at most this share of the time
/// (speech 0.06, a sung line 0.12, guitars 0.33 to 0.45, keys 0.6 and up).
const AT_REST: f64 = 0.25;
const STILL: f64 = 4.0;
const STEP: f64 = 0.04;

/// The stretch that is tried, how far apart the spectra compared are, seconds, and how much
/// nearer to the source's the vocoder's are in all when it is taken, dB over the two sizes
/// (held chords 1.8 and up, riffs and bands 1.0 at most).
const TRIED: f64 = 1.25;
const APART: f64 = 0.04;
const NEARER: f64 = 1.4;
/// The sizes of the spectra, seconds: as long as tell partials apart.
const SIZES: [f64; 2] = [0.085, 0.171];

/// What the source of `frames` frames is best stretched as. `sound` gives frames of it, the
/// sum of its channels, and `attacks` its attacks between two times, seconds.
pub fn suits(
    frames: usize,
    rate: f64,
    sound: &dyn Fn(Range<usize>) -> Vec<f32>,
    attacks: &dyn Fn(f64, f64) -> Vec<f64>,
) -> Suits {
    if (frames as f64) < LEAST * rate {
        return Suits::Any;
    }
    let pieces: Vec<(usize, Vec<f32>)> = pieces(frames, rate, sound);
    if is_voice(&pieces, rate) {
        return Suits::Voice;
    }
    let mut nearer = Nearer::default();
    for (from, x) in &pieces {
        let (start, end) = (*from as f64 / rate, (from + x.len()) as f64 / rate);
        let at: Vec<f64> = attacks(start, end).into_iter().map(|t| t - start).collect();
        try_chords(x, rate, &at, &mut nearer);
    }
    if nearer.mean() > NEARER { Suits::Chords } else { Suits::Any }
}

/// The pieces listened to, spread over what is loud enough, and where each begins.
fn pieces(frames: usize, rate: f64, sound: &dyn Fn(Range<usize>) -> Vec<f32>) -> Vec<(usize, Vec<f32>)> {
    let len = (PIECE * rate) as usize;
    if frames <= len {
        return vec![(0, sound(0..frames))];
    }
    let starts: Vec<usize> = (0..frames / len).map(|n| n * len).collect();
    let level = |from: &usize| sound(*from..from + len).iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let levels: Vec<f64> = starts.iter().map(level).collect();
    let least = levels.iter().copied().fold(0.0, f64::max) * 10f64.powf(-QUIET / 10.0);
    let loud: Vec<usize> = starts.into_iter().zip(levels).filter(|(_, l)| *l >= least).map(|(s, _)| s).collect();
    let n = loud.len().min(PIECES);
    // The middle of each of `n` equal shares.
    (0..n).map(|i| loud[(2 * i + 1) * loud.len() / (2 * n)]).map(|from| (from, sound(from..from + len))).collect()
}

fn is_voice(pieces: &[(usize, Vec<f32>)], rate: f64) -> bool {
    let (mut heard, mut sure) = (0usize, 0.0);
    let (mut pitches, mut steps, mut still) = (Vec::new(), 0usize, 0usize);
    for (_, x) in pieces {
        let track = detect(x, rate, &Settings::default());
        let (hop, reach) = (track.hop(), (0.01 * rate) as usize);
        let level = |i: usize| {
            let part = &x[(i * hop).saturating_sub(reach).min(x.len())..(i * hop + reach).min(x.len())];
            part.iter().map(|v| (*v as f64).powi(2)).sum::<f64>()
        };
        let levels: Vec<f64> = (0..track.len()).map(level).collect();
        let mut sorted = levels.clone();
        sorted.sort_by(f64::total_cmp);
        let Some(loud) = sorted.get(sorted.len() * 95 / 100) else { continue };
        let least = loud * 10f64.powf(-HEARD / 10.0);
        let step = (STEP * rate / hop as f64).round() as usize;
        for i in (0..track.len()).filter(|i| levels[*i] > least) {
            heard += 1;
            let Some(hz) = track.hz(i) else { continue };
            sure += track.confidence(i) as f64;
            pitches.push(hz);
            if (i..=i + step).all(|j| track.hz(j).is_some()) {
                steps += 1;
                let moved = 1200.0 * (track.hz(i + step).unwrap_or(hz) / hz).log2();
                still += (moved.abs() < STILL) as usize;
            }
        }
    }
    if steps == 0 || sure < VOICED * heard as f64 {
        return false;
    }
    pitches.sort_by(f64::total_cmp);
    pitches[pitches.len() / 10] > LOW && (still as f64) < AT_REST * steps as f64
}

/// How much nearer the source's spectra the vocoder's are than the grains', dB, of each size.
#[derive(Default)]
struct Nearer([(f64, usize); 2]);

impl Nearer {
    fn mean(&self) -> f64 {
        self.0.iter().filter(|(_, n)| *n > 0).map(|(sum, n)| sum / *n as f64).sum()
    }
}

/// Stretches `x`, with hits at `at`, both ways and adds how they compare.
fn try_chords(x: &[f32], rate: f64, at: &[f64], nearer: &mut Nearer) {
    let vocoder = Vocoder::CHORDS;
    let secs = x.len() as f64 / rate;
    let (map, inverse) = (|x: f64| x / TRIED, |s: f64| s * TRIED);
    let attacks = |from: f64, to: f64| at.iter().copied().filter(|t| *t >= from && *t <= to).collect();
    let guide = [(x, 0i64)];
    let input = Input {
        guide: &guide,
        rate,
        map: &map,
        inverse: &inverse,
        anchors: &[0.0, secs * TRIED],
        attacks: &attacks,
        ends: (0.0, secs),
        span: (0.0, secs * TRIED),
    };
    // Where every hit follows the last too soon, the vocoder leaves all to the grains.
    if !vocoder.has_part(&input) {
        nearer.0.iter_mut().zip(SIZES).for_each(|(n, size)| n.1 += times(secs, size).count());
        return;
    }
    let grains = play(&Wsola::GENERAL.plan(&input), guide[0], rate, 0, (secs * TRIED * rate) as i64);
    let made = vocoder.make(&input, &guide);
    let chords = &made.channels[0][(-made.from).max(0) as usize..];
    for (n, size) in nearer.0.iter_mut().zip(SIZES) {
        let spectra = Spectra::new(size, rate);
        let source: Vec<Vec<f64>> = times(secs, size).map(|t| spectra.levels([x, x], [t, t])[0].clone()).collect();
        let loudest = |s: &Vec<f64>| s.iter().copied().fold(f64::MIN, f64::max);
        let top = source.iter().map(loudest).fold(f64::MIN, f64::max);
        for (t, source) in times(secs, size).zip(&source).filter(|(_, s)| loudest(s) > top - 40.0) {
            let [a, b] = spectra.levels([&grains, chords], [t * TRIED, t * TRIED]);
            *n = (n.0 + spectra.apart(&a, source, top) - spectra.apart(&b, source, top), n.1 + 1);
        }
    }
}

/// Where the spectra of a piece are taken: clear of its ends.
fn times(secs: f64, size: f64) -> impl Iterator<Item = f64> {
    let count = ((secs - 2.0 * size) / APART).max(0.0) as usize;
    (0..count).map(move |i| size + i as f64 * APART)
}

struct Spectra {
    fft: Fft,
    window: Vec<f64>,
    rate: f64,
    /// How much each bin counts: less the higher it is, up to 10 kHz.
    weights: Vec<f64>,
}

impl Spectra {
    fn new(size: f64, rate: f64) -> Self {
        let n = 1usize << (size * rate).log2().round() as u32;
        let hann = |i: usize| 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos();
        let window: Vec<f64> = (0..n).map(hann).collect();
        let bins = ((10_000.0 * n as f64 / rate) as usize).min(n / 2);
        let sum: f64 = (1..bins).map(|k| (k as f64).powf(-0.5)).sum();
        let weights = (1..bins).map(|k| (k as f64).powf(-0.5) / sum).collect();
        Self { fft: Fft::new(n), window, rate, weights }
    }

    /// The spectra of two sounds, each around a time, dB, from the first bin on.
    fn levels(&self, sounds: [&[f32]; 2], at: [f64; 2]) -> [Vec<f64>; 2] {
        let n = self.window.len();
        let value = |k: usize, i: usize| {
            let frame = (at[k] * self.rate) as i64 - n as i64 / 2 + i as i64;
            if frame < 0 { 0.0 } else { sounds[k].get(frame as usize).copied().unwrap_or(0.0) as f64 * self.window[i] }
        };
        let mut both: Vec<Complex> = (0..n).map(|i| Complex::new(value(0, i), value(1, i))).collect();
        self.fft.run(&mut both);
        let level = |c: Complex| 20.0 * (c.norm() / n as f64 + 1e-9).log10();
        let bins = 1..=self.weights.len();
        let conj = |k: usize| Complex::new(both[n - k].re, -both[n - k].im);
        [bins.clone().map(|k| level(both[k] + conj(k))).collect(), bins.map(|k| level(both[k] - conj(k))).collect()]
    }

    /// How far two spectra are apart, dB, in what is within 65 dB of `top`.
    fn apart(&self, a: &[f64], b: &[f64], top: f64) -> f64 {
        let least = top - 65.0;
        let square = |((a, b), w): ((&f64, &f64), &f64)| w * (a.max(least) - b.max(least)).powi(2);
        a.iter().zip(b).zip(&self.weights).map(square).sum::<f64>().sqrt()
    }
}
