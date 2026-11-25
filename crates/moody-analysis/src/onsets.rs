//! Onsets (D-8): where the hits of a file begin, and how clearly each stands out.
//!
//! Found in two steps. First a spectral flux: the file in frames of about 11 ms every
//! quarter frame, each frame's spectrum in decibels, and for each frame how far its bins
//! rose over the frame two before (taking the loudest of each bin's neighbours there, as
//! SuperFlux does, so a tone that wavers is not taken for a hit). Rises are summed over
//! the bins in decibels, so a quiet hit after a loud one counts as much as the loud one
//! did, and a hi-hat that only lights the top of the spectrum still lights a fifth of it.
//! A frame is an onset where its flux is the highest within 10 ms and stands above the
//! median of the 100 ms before it and the 50 ms after (a median, so that a hit close by
//! does not hide it, and taken over both sides, so that what a noisy hit does as it dies
//! away is not taken for more hits); how far above is its strength, which the window's
//! sensitivity is compared against, so changing the sensitivity never analyses again.
//!
//! Then each onset is placed on the attack in the waveform, since a frame is only good to
//! a few milliseconds: in 0.5 ms blocks around the frame, the block whose peak jumps most
//! over the 2 ms before it, and in it the first sample that has risen a tenth of the way
//! from the level before to the level after.

use moody_dsp::complex::Complex;
use moody_dsp::spectrum::Fft;

/// A hit in a file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Onset {
    /// The frame of the file where its attack begins.
    pub frame: u64,
    /// How clearly it stands out: the rise of the spectrum over the median of the 150 ms
    /// around it, in decibels summed over the bins and divided by their number.
    pub strength: f32,
}

/// Bins quieter than this (dB under a full-scale sine) count as this: what rises out of
/// silence is measured from here.
const FLOOR_DB: f32 = -100.0;
/// Frames back that a frame's spectrum is compared with.
const LAG: usize = 2;
/// The weakest onset kept: weaker than any sensitivity shows.
pub const WEAKEST: f32 = 1.0;
/// The sensitivity an item has until it is given its own: a hit 7 dB over the tail of a
/// loud one before it shows, the stir of a noisy hit dying away does not.
pub const DEFAULT_SENSITIVITY: f64 = 0.6;

/// How strong an onset must be to show at `sensitivity`, 0 (only the clearest hits: 50,
/// a hit out of silence) to 1 (everything the detector kept: 1), evenly in between on a
/// logarithmic scale.
pub fn threshold(sensitivity: f64) -> f32 {
    WEAKEST * 50f32.powf(1.0 - sensitivity.clamp(0.0, 1.0) as f32)
}

/// Two onsets closer than this are one hit; the stronger stays.
const COMBINE_SECS: f64 = 0.012;

/// The onsets of a file given as one vector of samples per channel, in order.
pub fn detect(rate: u32, channels: &[Vec<f32>]) -> Vec<Onset> {
    let mono = mix(channels);
    if mono.is_empty() || rate == 0 {
        return Vec::new();
    }
    // About 11 ms: 512 frames at 44.1 and 48 kHz, 1024 at 88.2 and 96.
    let win = prev_power_of_two((rate / 64).max(64) as usize);
    let hop = win / 4;
    let odf = flux(&mono, win, hop);
    let frames_per = |secs: f64| ((secs * rate as f64 / hop as f64).round() as usize).max(1);
    let (near, before) = (frames_per(0.010), frames_per(0.100));
    let mut picked: Vec<(usize, f32)> = Vec::new();
    for k in 0..odf.len() {
        let v = odf[k];
        if v <= 0.0 {
            continue;
        }
        let (lo, hi) = (k.saturating_sub(near), (k + near + 1).min(odf.len()));
        // The first of equal highs is the peak.
        if odf[lo..k].iter().any(|o| *o >= v) || odf[k + 1..hi].iter().any(|o| *o > v) {
            continue;
        }
        let strength = v - median(&odf[k.saturating_sub(before)..(k + before / 2).min(odf.len())]);
        if strength < WEAKEST {
            continue;
        }
        match picked.last_mut() {
            Some(last) if ((k - last.0) * hop) as f64 / (rate as f64) < COMBINE_SECS => {
                if strength > last.1 {
                    *last = (k, strength);
                }
            }
            _ => picked.push((k, strength)),
        }
    }
    let mut out: Vec<Onset> = Vec::with_capacity(picked.len());
    for (k, strength) in picked {
        let centre = k * hop;
        // The new sound is in this frame and not in the one it was compared with, but in
        // decibels it shows as soon as the edge of the window touches it.
        let earliest = out.last().map_or(0, |o: &Onset| o.frame as usize + (COMBINE_SECS * 0.5 * rate as f64) as usize);
        let lo = centre.saturating_sub(win / 2 + hop).max(earliest);
        let hi = (centre + win / 2 + 2 * hop).min(mono.len());
        if lo >= hi {
            continue;
        }
        let frame = attack(&mono, rate, lo, hi) as u64;
        out.push(Onset { frame, strength });
    }
    out
}

fn median(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted[sorted.len() / 2]
}

fn prev_power_of_two(n: usize) -> usize {
    1 << (usize::BITS - 1 - n.leading_zeros())
}

/// The channels summed and halved into one.
pub(crate) fn mix(channels: &[Vec<f32>]) -> Vec<f32> {
    let Some(first) = channels.first() else { return Vec::new() };
    let scale = 1.0 / channels.len() as f32;
    (0..first.len()).map(|i| channels.iter().map(|c| c.get(i).copied().unwrap_or(0.0)).sum::<f32>() * scale).collect()
}

/// The spectral flux of frames `win` long, centred every `hop` frames from the first.
fn flux(x: &[f32], win: usize, hop: usize) -> Vec<f32> {
    let fft = Fft::new(win);
    let window: Vec<f64> = (0..win).map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / win as f64).cos()).collect();
    // A full-scale sine reads 0 dB.
    let scale = 2.0 / window.iter().sum::<f64>();
    let bins = win / 2;
    // A window that runs past the end would see the file stop dead, which sounds like a
    // hit: the last frame is the last whole one.
    let count = x.len().saturating_sub(win / 2) / hop + 1;
    let mut buf = vec![Complex::default(); win];
    let spectrum = |k: usize, buf: &mut Vec<Complex>, into: &mut [f32]| {
        let start = (k * hop) as isize - (win / 2) as isize;
        for (i, slot) in buf.iter_mut().enumerate() {
            let at = start + i as isize;
            let v = if at >= 0 && (at as usize) < x.len() { x[at as usize] as f64 } else { 0.0 };
            *slot = Complex::new(v * window[i], 0.0);
        }
        fft.run(buf);
        for b in 1..bins {
            let power = buf[b].norm_sqr() * scale * scale;
            into[b] = ((10.0 * power.max(1e-30).log10()) as f32).max(FLOOR_DB);
        }
    };
    // Frames that run off the start of the file see it start dead, and the file's edge
    // already marks a hit on its first sample: until the first whole frame nothing is an
    // onset, and that frame is compared with itself.
    let whole = (win / 2).div_ceil(hop).min(count.saturating_sub(1));
    let mut lead = vec![FLOOR_DB; bins];
    spectrum(whole, &mut buf, &mut lead);
    let mut spectra: Vec<Vec<f32>> = vec![lead; LAG + 1];
    let mut rises = vec![0.0f32; bins - 1];
    let top = (bins - 1) / 4;
    let mut out = Vec::with_capacity(count);
    for k in 0..count {
        let now = k % (LAG + 1);
        spectrum(k, &mut buf, &mut spectra[now]);
        let then = &spectra[(k + 1) % (LAG + 1)];
        for b in 1..bins {
            let before = then[b].max(then[b - 1]).max(if b + 1 < bins { then[b + 1] } else { FLOOR_DB });
            rises[b - 1] = (spectra[now][b] - before).max(0.0);
        }
        // The mean of the largest quarter: a hit that lights only part of the spectrum
        // (a sine, a hat) counts as much as one that lights all of it.
        rises.select_nth_unstable_by(top, |a, b| b.total_cmp(a));
        out.push(if k <= whole { 0.0 } else { rises[..top].iter().sum::<f32>() / top as f32 });
    }
    out
}

/// Where in `x[lo..hi]` an attack begins: the 0.5 ms block whose peak jumps most over the
/// 2 ms before it, and in it (or the block before) the first sample a tenth of the way
/// from the level before to the level after.
fn attack(x: &[f32], rate: u32, lo: usize, hi: usize) -> usize {
    let block = (rate as usize / 2000).max(4);
    // Blocks from 2.5 ms before `lo`, so that the first in the range has a level before
    // it; before the file starts is silence.
    const BACK: usize = 5;
    let start = lo as isize - (BACK * block) as isize;
    let peaks: Vec<f32> = (0..(hi - lo).div_ceil(block) + BACK)
        .map(|j| {
            let a = (start + (j * block) as isize).max(0) as usize;
            let b = (start + ((j + 1) * block) as isize).max(0) as usize;
            x[a.min(hi)..b.min(hi)].iter().fold(0.0f32, |m, v| m.max(v.abs()))
        })
        .collect();
    let top = peaks[BACK..].iter().fold(0.0f32, |m, v| m.max(*v));
    if top <= 0.0 {
        return lo;
    }
    let floor = (top * 1e-3).max(1e-7);
    let level = |from: usize, to: usize| peaks[from..to].iter().fold(0.0f32, |m, v| m.max(*v));
    let mut best = (BACK, 0.0f32);
    for (j, peak) in peaks.iter().enumerate().skip(BACK) {
        if *peak < top * 0.05 {
            continue;
        }
        let jump = peak / level(j - 4, j).max(floor);
        if jump > best.1 * 1.0001 {
            best = (j, jump);
        }
    }
    let j = best.0;
    let pre = level(j - 5, j - 1);
    let post = level(j, (j + 3).min(peaks.len()));
    let threshold = pre + 0.1 * (post - pre);
    let at = |j: usize| (start + (j * block) as isize).max(0) as usize;
    (at(j - 1).max(lo)..at(j + 1).min(hi)).find(|&n| x[n].abs() > threshold).unwrap_or(at(j).max(lo))
}
