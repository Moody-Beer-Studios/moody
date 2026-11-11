//! Waveform overviews: a min/max pyramid per source, so a screen column costs a few
//! lookups at any zoom.

/// Peaks per second at level 0.
const BASE_RATE: f64 = 1000.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Peaks {
    /// Level n has BASE_RATE / 2^n peaks per second; each is (min, max) over all channels.
    mips: Vec<Vec<(f32, f32)>>,
}

impl Peaks {
    /// Builds the overview of an audio file given as one vector of samples per channel.
    pub fn build(rate: u32, channels: &[Vec<f32>]) -> Self {
        let frames = channels.first().map_or(0, Vec::len);
        let per_peak = rate as f64 / BASE_RATE;
        let count = (frames as f64 / per_peak).ceil() as usize;
        let base: Vec<(f32, f32)> = (0..count)
            .map(|i| {
                let a = (i as f64 * per_peak) as usize;
                let b = (((i + 1) as f64 * per_peak) as usize).clamp(a + 1, frames.max(a + 1));
                extent(channels, a, b.min(frames))
            })
            .collect();
        Self::from_base(base)
    }

    /// The finest level, which is what the cache stores.
    pub(crate) fn base(&self) -> &[(f32, f32)] {
        &self.mips[0]
    }

    pub(crate) fn from_base(base: Vec<(f32, f32)>) -> Self {
        let mut mips = vec![base];
        while mips.last().is_some_and(|m| m.len() > 8) {
            let prev = &mips[mips.len() - 1];
            let next =
                prev.chunks(2).map(|c| c.iter().fold((0.0f32, 0.0f32), |(lo, hi), p| (lo.min(p.0), hi.max(p.1)))).collect();
            mips.push(next);
        }
        Self { mips }
    }

    /// The lowest and highest sample value of the source between two times. Spans shorter
    /// than a peak are read from the samples themselves, so zooming in shows the real wave.
    /// `rate` and `channels` are the file the peaks were built from.
    pub fn range(&self, rate: u32, channels: &[Vec<f32>], t0: f64, t1: f64) -> (f32, f32) {
        let t0 = t0.max(0.0);
        let span = (t1 - t0).max(1e-9);
        if span * BASE_RATE < 1.0 {
            let a = (t0 * rate as f64) as usize;
            let b = ((t1 * rate as f64).ceil() as usize).max(a + 1);
            return extent(channels, a, b);
        }
        let level = ((span * BASE_RATE).log2().floor() as usize).min(self.mips.len() - 1);
        let rate = BASE_RATE / (1u64 << level) as f64;
        let peaks = &self.mips[level];
        if peaks.is_empty() {
            return (0.0, 0.0);
        }
        let i0 = ((t0 * rate) as usize).min(peaks.len() - 1);
        let i1 = ((t1 * rate) as usize).min(peaks.len() - 1).max(i0);
        peaks[i0..=i1].iter().fold((0.0, 0.0), |(lo, hi), p| (lo.min(p.0), hi.max(p.1)))
    }
}

/// Min and max over all channels of frames `a..b`; always includes zero.
fn extent(channels: &[Vec<f32>], a: usize, b: usize) -> (f32, f32) {
    let mut out = (0.0f32, 0.0f32);
    for channel in channels {
        let b = b.min(channel.len());
        if a < b {
            for v in &channel[a..b] {
                out = (out.0.min(*v), out.1.max(*v));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_bound_the_samples_at_every_zoom() {
        // One second at 48 kHz: silence with a spike of +0.8 at 0.25 s and −0.6 at 0.75 s.
        let mut samples = vec![0.0f32; 48_000];
        samples[12_000] = 0.8;
        samples[36_000] = -0.6;
        let channels = vec![samples, vec![0.1; 48_000]];
        let peaks = Peaks::build(48_000, &channels);
        let range = |t0, t1| peaks.range(48_000, &channels, t0, t1);
        assert_eq!(range(0.0, 1.0), (-0.6, 0.8));
        assert_eq!(range(0.0, 0.5), (0.0, 0.8));
        assert_eq!(range(0.4, 0.6), (0.0, 0.1));
        // Finer than a peak: straight from the samples.
        assert_eq!(range(0.25, 0.25 + 1.0 / 48_000.0), (0.0, 0.8));
        assert_eq!(range(0.2501, 0.2502), (0.0, 0.1));
        // Past the end is silence, not a panic.
        assert_eq!(range(5.0, 6.0).0, 0.0);
        assert_eq!(Peaks::build(48_000, &[vec![]]).range(48_000, &[vec![]], 0.0, 1.0), (0.0, 0.0));
    }
}
