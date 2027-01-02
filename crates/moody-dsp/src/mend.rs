//! Draws a short bad place of a recording again from the sound around it (the design page,
//! `#touchup`): a hole, a tap against the strings, a peak cut off at full scale. All of it rests
//! on a linear predictor: a sound that rings is, for a moment, a sum of what it just was.
//!
//! What it draws is version 1. A change that sounds different is a version 2, as a touched-up
//! place is worked out again from the recording each time a project is opened.

/// The sound on each side of a hole that the predictors are made from, seconds.
const AROUND: f64 = 0.12;
/// What they look back, at most: enough to tell the partials of a low chord apart.
const REACH: usize = 1200;
/// The sound around clipped peaks, seconds, how far its predictor looks back, and how often
/// predictor and peaks are found again from each other.
const NEAR: f64 = 0.03;
const ORDER: usize = 100;
const ROUNDS: usize = 4;
/// Clipped samples solved for together at most.
const TOGETHER: usize = 1500;

/// Samples to put in a channel, from frame `at`.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub at: usize,
    pub samples: Vec<f32>,
}

/// The predictor of `x` by Burg's method, which never grows: the next sample is the sum of
/// `a[k] * x[n - 1 - k]`.
fn predictor(x: &[f64], order: usize) -> Vec<f64> {
    let n = x.len();
    let order = order.min(n / 2);
    let (mut f, mut b) = (x.to_vec(), x.to_vec());
    let mut a: Vec<f64> = Vec::with_capacity(order);
    for m in 0..order {
        let (mut up, mut down) = (0.0, 0.0);
        for i in m + 1..n {
            up += f[i] * b[i - 1];
            down += f[i] * f[i] + b[i - 1] * b[i - 1];
        }
        if down <= 1e-20 {
            break;
        }
        let k = 2.0 * up / down;
        for i in (m + 1..n).rev() {
            let (fi, bi) = (f[i], b[i - 1]);
            f[i] = fi - k * bi;
            b[i] = bi - k * fi;
        }
        let old = a.clone();
        for (i, a) in a.iter_mut().enumerate() {
            *a -= k * old[m - 1 - i];
        }
        a.push(k);
    }
    a
}

/// `x` gone on for `len` samples.
fn go_on(x: &[f64], len: usize) -> Vec<f64> {
    let a = predictor(x, REACH);
    let mut all = x[x.len() - a.len()..].to_vec();
    let past = all.len();
    for n in 0..len {
        let at = past + n;
        all.push(a.iter().enumerate().map(|(k, a)| a * all[at - 1 - k]).sum());
    }
    all.split_off(past)
}

/// What the sound could have been in `from..to`: what came before gone on, and what comes after
/// gone back, one faded into the other.
pub fn fill(sound: &[f32], rate: u32, from: usize, to: usize) -> Patch {
    let to = to.min(sound.len());
    let from = from.min(to);
    let around = (AROUND * rate as f64) as usize;
    let before: Vec<f64> = sound[from.saturating_sub(around)..from].iter().map(|s| *s as f64).collect();
    let after: Vec<f64> = sound[to..(to + around).min(sound.len())].iter().rev().map(|s| *s as f64).collect();
    let len = to - from;
    let on = go_on(&before, len);
    let mut back = go_on(&after, len);
    back.reverse();
    let samples = on.iter().zip(&back).enumerate().map(|(n, (on, back))| {
        let turn = (std::f64::consts::FRAC_PI_2 * (n + 1) as f64 / (len + 1) as f64).sin().powi(2);
        (on * (1.0 - turn) + back * turn) as f32
    });
    Patch { at: from, samples: samples.collect() }
}

/// The samples of `x` at `lost` (rising) that fit its predictor best, given all others.
fn solve(x: &mut [f64], lost: &[usize], a: &[f64]) {
    let p = a.len();
    // The error's own filter, and how it goes with itself `d` samples on.
    let e: Vec<f64> = std::iter::once(1.0).chain(a.iter().map(|a| -a)).collect();
    let with: Vec<f64> = (0..=p).map(|d| (0..=p - d).map(|i| e[i] * e[i + d]).sum()).collect();
    let n = lost.len();
    for i in lost {
        x[*i] = 0.0;
    }
    let mut y: Vec<f64> = lost
        .iter()
        .map(|&i| {
            let (lo, hi) = (i.saturating_sub(p), (i + p).min(x.len() - 1));
            -(lo..=hi).map(|j| with[i.abs_diff(j)] * x[j]).sum::<f64>()
        })
        .collect();
    // Cholesky, of a matrix that has nothing further than `p` from its diagonal.
    let first: Vec<usize> = (0..n).map(|r| lost.partition_point(|l| *l + p < lost[r])).collect();
    let mut rows: Vec<Vec<f64>> = Vec::with_capacity(n);
    for r in 0..n {
        let mut row = vec![0.0; r - first[r] + 1];
        for c in first[r]..=r {
            let from = first[r].max(first[c]);
            let other: &[f64] = if c == r { &[] } else { &rows[c] };
            let mut sum = with[lost[r] - lost[c]];
            for k in from..c {
                sum -= row[k - first[r]] * if c == r { row[k - first[r]] } else { other[k - first[c]] };
            }
            row[c - first[r]] = match c == r {
                true => (sum + 1e-13 * with[0]).max(1e-15 * with[0]).sqrt(),
                false => sum / other[c - first[c]],
            };
        }
        rows.push(row);
    }
    for r in 0..n {
        let sum: f64 = (first[r]..r).map(|k| rows[r][k - first[r]] * y[k]).sum();
        y[r] = (y[r] - sum) / rows[r][r - first[r]];
    }
    for r in (0..n).rev() {
        y[r] /= rows[r][r - first[r]];
        for k in first[r]..r {
            y[k] -= rows[r][k - first[r]] * y[r];
        }
    }
    for (i, y) in lost.iter().zip(y) {
        x[*i] = y;
    }
}

/// Peaks cut off at full scale, drawn round again: `cut` are the samples of a channel that were,
/// rising. What is drawn lies at or past where it was cut, never under it.
pub fn unclip(sound: &[f32], rate: u32, cut: &[usize]) -> Vec<Patch> {
    let near = (NEAR * rate as f64) as usize;
    let mut out = Vec::new();
    let mut rest = cut;
    while let Some(first) = rest.first() {
        let n = (1..rest.len().min(TOGETHER)).find(|n| rest[*n] > rest[n - 1] + near).unwrap_or(rest.len().min(TOGETHER));
        let (group, later) = rest.split_at(n);
        rest = later;
        let (from, to) = (first.saturating_sub(near), (group[n - 1] + 1 + near).min(sound.len()));
        let recorded: Vec<f64> = sound[from..to].iter().map(|s| *s as f64).collect();
        let mut x = recorded.clone();
        let lost: Vec<usize> = group.iter().map(|i| i - from).collect();
        let under = |x: &[f64], i: usize| x[i] * recorded[i].signum() < recorded[i].abs();
        for _ in 0..ROUNDS {
            let a = predictor(&x, ORDER);
            if a.is_empty() {
                break;
            }
            // One that would come out under the cut was just at it: known after all.
            let mut free = lost.clone();
            while !free.is_empty() {
                solve(&mut x, &free, &a);
                let kept: Vec<usize> = free.iter().copied().filter(|i| !under(&x, *i)).collect();
                for i in free.iter().filter(|i| under(&x, **i)).copied().collect::<Vec<_>>() {
                    x[i] = recorded[i];
                }
                if kept.len() == free.len() {
                    break;
                }
                free = kept;
            }
        }
        for run in lost.chunk_by(|a, b| a + 1 == *b) {
            let samples = run.iter().map(|i| x[*i] as f32).collect();
            out.push(Patch { at: from + run[0], samples });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// A plucked chord a quarter of a second in, ringing out, with a little noise under it.
    fn chord() -> Vec<f32> {
        let mut seed = 1u32;
        let sample = |n: usize| {
            let t = n as f64 / RATE as f64;
            let string = |f: f64| {
                let partial = |k: i32| {
                    let k = k as f64;
                    (std::f64::consts::TAU * f * k * (1.0 + 1e-4 * k * k).sqrt() * t + k).sin() * (-t * (1.0 + k)).exp() / k
                };
                (1..12).map(partial).sum::<f64>()
            };
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed as f64 / u32::MAX as f64 - 0.5) * 1e-4;
            (0.3 * (string(82.4) + string(123.5) + string(164.8)) + noise) as f32
        };
        (0..RATE as usize).map(sample).collect()
    }

    /// How far `a` is from `b` in a stretch, dB under what is there.
    fn off(a: &[f32], b: &[f32]) -> f64 {
        let (mut wrong, mut all) = (0.0, 0.0);
        for (a, b) in a.iter().zip(b) {
            wrong += (*a as f64 - *b as f64).powi(2);
            all += (*b as f64).powi(2);
        }
        10.0 * (wrong / all).log10()
    }

    #[test]
    fn a_hole_in_a_ringing_chord_is_filled_with_nearly_what_was_there() {
        let real = chord();
        for (ms, at_most) in [(5, -25.0), (20, -20.0), (50, -12.0)] {
            let (from, to) = (20_000, 20_000 + ms * 48);
            let mut holed = real.clone();
            holed[from..to].fill(0.0);
            let patch = fill(&holed, RATE, from, to);
            assert_eq!((patch.at, patch.samples.len()), (from, to - from));
            let off = off(&patch.samples, &real[from..to]);
            assert!(off < at_most, "{ms} ms: {off:.0} dB");
        }
    }

    #[test]
    fn a_clipped_peak_comes_back_round_and_never_under_where_it_was_cut() {
        let real = chord();
        let level = 0.7 * real.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let clipped: Vec<f32> = real.iter().map(|s| s.clamp(-level, level)).collect();
        let cut: Vec<usize> = (0..real.len()).filter(|i| clipped[*i].abs() >= level).collect();
        assert!(cut.len() > 50, "{}", cut.len());
        let mut drawn = clipped.clone();
        for patch in unclip(&clipped, RATE, &cut) {
            drawn[patch.at..][..patch.samples.len()].copy_from_slice(&patch.samples);
        }
        let at = |x: &[f32]| cut.iter().map(|i| x[*i]).collect::<Vec<_>>();
        assert!(off(&at(&drawn), &at(&real)) < -25.0, "{:.0} dB", off(&at(&drawn), &at(&real)));
        assert!(cut.iter().all(|i| drawn[*i].abs() >= level - 1e-6));
        assert!((0..real.len()).all(|i| clipped[i].abs() >= level || drawn[i] == clipped[i]), "nothing else changes");
    }

    #[test]
    fn silence_and_the_edges_of_a_file_give_numbers() {
        let silent = vec![0.0f32; 4800];
        assert!(fill(&silent, RATE, 1000, 2000).samples.iter().all(|s| *s == 0.0));
        let real = chord();
        for (from, to) in [(0, 400), (47_700, 48_000), (47_900, 50_000), (0, 48_000)] {
            assert!(fill(&real, RATE, from, to).samples.iter().all(|s| s.is_finite() && s.abs() < 4.0), "{from}..{to}");
        }
        let flat = vec![1.0f32; 500];
        let all: Vec<usize> = (0..500).collect();
        assert!(unclip(&flat, RATE, &all).iter().flat_map(|p| &p.samples).all(|s| s.is_finite()));
    }
}
