//! How loud a passage was lately, and how far two signals of one passage are apart, for
//! hearing two things equally loud: an effect and what goes into it, a mix and a
//! reference. Loudness is K-weighted (`loudness.rs`) in stretches of 100 ms.
//!
//! A stretch counts only while there is something to hear. Silence leaves the readings as
//! they were, and so does a tail that dies away: it falls faster than the level that asks to
//! be counted (`FALL`). A quieter passage that goes on is counted after a few seconds.
//! No allocation after it is made.

use crate::loudness::{KWeight, lufs};

/// A stretch, seconds.
const STRETCH: f64 = 0.1;
/// How many must have counted before there is a reading: 1.5 s.
const LEAST: usize = 15;
/// Quieter than this is silence, LUFS.
const SILENCE: f64 = -70.0;
/// A stretch this far under the loudest of late is not counted, LU.
const UNDER: f64 = 20.0;
/// How fast the loudest of late is let go of, LU a stretch.
const FALL: f64 = 0.2;
/// Of the stretches kept, those this far under their mean are left out, as BS.1770 gates.
const GATE: f64 = 10.0;

/// The K-weighted mean squares of the stretches of `N` signals that ran side by side. The
/// first decides which stretches count, and the readings go by the last `KEPT` that did: 5 s
/// unless said otherwise.
pub struct Matching<const N: usize, const KEPT: usize = 50> {
    fresh: KWeight,
    filters: [[KWeight; 2]; N],
    len: usize,
    filled: usize,
    sums: [f64; N],
    kept: [[f64; N]; KEPT],
    at: usize,
    count: usize,
    loudest: f64,
}

impl<const N: usize, const KEPT: usize> Matching<N, KEPT> {
    pub fn new(rate: f64) -> Self {
        let fresh = KWeight::new(rate);
        Self {
            fresh,
            filters: [[fresh; 2]; N],
            len: ((rate * STRETCH).round() as usize).max(1),
            filled: 0,
            sums: [0.0; N],
            kept: [[0.0; N]; KEPT],
            at: 0,
            count: 0,
            loudest: f64::NEG_INFINITY,
        }
    }

    /// Takes in a frame of each signal, left and right; whether a stretch ended with it.
    pub fn tick(&mut self, frames: [[f32; 2]; N]) -> bool {
        for ((sum, filters), frame) in self.sums.iter_mut().zip(&mut self.filters).zip(frames) {
            for (filter, x) in filters.iter_mut().zip(frame) {
                let y = filter.tick(x as f64);
                *sum += y * y;
            }
        }
        self.filled += 1;
        if self.filled < self.len {
            return false;
        }
        let stretch = self.sums.map(|s| s / self.len as f64);
        (self.filled, self.sums) = (0, [0.0; N]);
        self.end(stretch);
        true
    }

    fn end(&mut self, stretch: [f64; N]) {
        let loud = lufs(stretch[0]);
        self.loudest = (self.loudest - FALL).max(loud);
        if stretch.iter().any(|e| lufs(*e) <= SILENCE) || loud < self.loudest - UNDER {
            return;
        }
        self.kept[self.at] = stretch;
        self.at = (self.at + 1) % KEPT;
        self.count = (self.count + 1).min(KEPT);
    }

    /// The loudness of each signal over the stretches kept, LUFS; none before enough has
    /// been heard.
    pub fn loudness(&self) -> Option<[f64; N]> {
        if self.count < LEAST {
            return None;
        }
        let kept = &self.kept[..self.count];
        let mean = kept.iter().map(|s| s[0]).sum::<f64>() / kept.len() as f64;
        let gate = mean * 10f64.powf(-GATE / 10.0);
        let (mut sums, mut n) = ([0.0; N], 0);
        for stretch in kept.iter().filter(|s| s[0] >= gate) {
            for (sum, e) in sums.iter_mut().zip(stretch) {
                *sum += e;
            }
            n += 1;
        }
        Some(sums.map(|s| lufs(s / n.max(1) as f64)))
    }

    /// The signals jump (a seek, a start): the stretch begun is dropped, the readings stay.
    pub fn jump(&mut self) {
        self.filters = [[self.fresh; 2]; N];
        (self.filled, self.sums) = (0, [0.0; N]);
    }

    /// Forgets all it heard.
    pub fn clear(&mut self) {
        self.jump();
        (self.at, self.count, self.loudest) = (0, 0, f64::NEG_INFINITY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    /// A 997 Hz sine at `dbfs`, frame `i`.
    fn sine(i: usize, dbfs: f64) -> [f32; 2] {
        [(10f64.powf(dbfs / 20.0) * (std::f64::consts::TAU * 997.0 * i as f64 / RATE).sin()) as f32; 2]
    }

    fn feed<const N: usize>(m: &mut Matching<N>, secs: f64, level: impl Fn(f64) -> [f64; N]) {
        for i in 0..(secs * RATE) as usize {
            m.tick(level(i as f64 / RATE).map(|db| sine(i, db)));
        }
    }

    fn apart(m: &Matching<2>) -> f64 {
        let [a, b] = m.loudness().expect("enough was heard");
        b - a
    }

    #[test]
    fn a_steady_sine_reads_its_level_and_two_read_how_far_they_are_apart() {
        let mut m = Matching::new(RATE);
        feed(&mut m, 1.0, |_| [-23.0, -17.0]);
        assert_eq!(m.loudness(), None, "a second is not enough");
        feed(&mut m, 1.0, |_| [-23.0, -17.0]);
        let [a, b] = m.loudness().unwrap();
        assert!((a + 23.0).abs() < 0.1 && (b + 17.0).abs() < 0.1, "{a} {b}");
    }

    #[test]
    fn silence_and_a_tail_that_dies_away_leave_the_reading_as_it_was() {
        let mut m = Matching::new(RATE);
        feed(&mut m, 5.0, |_| [-20.0, -14.0]);
        let before = apart(&m);
        // Both die away, the second far slower, as a reverb's output does: 30 dB/s and 10.
        feed(&mut m, 4.0, |t| [-20.0 - 30.0 * t, -14.0 - 10.0 * t]);
        feed(&mut m, 60.0, |_| [-200.0, -200.0]);
        assert!((apart(&m) - before).abs() < 1.0, "{before} became {}", apart(&m));
    }

    #[test]
    fn a_quieter_passage_that_goes_on_is_what_it_goes_by_in_the_end() {
        let mut m = Matching::new(RATE);
        feed(&mut m, 5.0, |_| [-10.0, -16.0]);
        feed(&mut m, 20.0, |_| [-36.0, -36.0]);
        assert!(apart(&m).abs() < 0.1, "{}", apart(&m));
    }
}
