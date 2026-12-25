//! What the engine plays on a page on the web, on its way to the browser's audio. The engine
//! runs on a thread of its own (`sim::Drive::Page`) and keeps this ring a little ahead; the
//! page's AudioWorklet, which has the same memory but runs none of Moody's code, takes from it
//! (`crates/moody-page/page/sound.js`). A worklet that finds too little plays silence and says
//! so, and the ring is kept further ahead from then on.

use std::sync::atomic::{AtomicU32, Ordering::*};

/// Frames the ring holds: a power of two, as the counts wrap.
pub const FRAMES: usize = 8192;
/// How far ahead the engine keeps, in frames: at first, and at most.
const AHEAD: u32 = 1024;
const MOST_AHEAD: u32 = 4096;

/// Stereo samples as bits, interleaved, and how far each side is. The layout is the page's
/// too (`sound.js`): `written`, `read`, `short`, `latency_us`, then the samples.
#[repr(C)]
pub struct Ring {
    /// Frames written and read since the start, wrapping.
    written: AtomicU32,
    read: AtomicU32,
    /// How many times the worklet found too little.
    short: AtomicU32,
    /// What the browser says lies between the worklet and the ear, in microseconds.
    latency_us: AtomicU32,
    samples: [AtomicU32; FRAMES * 2],
}

impl Ring {
    pub const fn new() -> Self {
        Self {
            written: AtomicU32::new(0),
            read: AtomicU32::new(0),
            short: AtomicU32::new(0),
            latency_us: AtomicU32::new(0),
            samples: [const { AtomicU32::new(0) }; FRAMES * 2],
        }
    }

    /// Frames waiting to be played.
    fn waiting(&self) -> u32 {
        self.written.load(Relaxed).wrapping_sub(self.read.load(Acquire))
    }

    /// Frames the engine keeps ahead: more for each time the worklet found too little.
    fn ahead(&self) -> u32 {
        (AHEAD + 512 * self.short.load(Relaxed).min(64)).min(MOST_AHEAD)
    }

    /// Whether the engine is to make another buffer of `frames` now.
    pub(crate) fn wants(&self, frames: usize) -> bool {
        self.waiting() < self.ahead() && self.waiting() as usize + frames <= FRAMES
    }

    /// From a sample written now to when it is heard, in nanoseconds.
    pub(crate) fn latency_ns(&self) -> u64 {
        self.waiting() as u64 * 1_000_000_000 / crate::sim::RATE as u64 + self.latency_us.load(Relaxed) as u64 * 1000
    }

    /// Adds a buffer of `channels` interleaved, its first two played.
    pub(crate) fn write(&self, out: &[f32], channels: usize) {
        let from = self.written.load(Relaxed);
        for (n, frame) in out.chunks_exact(channels).enumerate() {
            let at = (from as usize).wrapping_add(n) % FRAMES * 2;
            self.samples[at].store(frame[0].to_bits(), Relaxed);
            self.samples[at + 1].store(frame.get(1).unwrap_or(&frame[0]).to_bits(), Relaxed);
        }
        self.written.store(from.wrapping_add((out.len() / channels) as u32), Release);
    }
}

impl Default for Ring {
    fn default() -> Self {
        Self::new()
    }
}

/// The page's one ring.
pub static RING: Ring = Ring::new();

#[cfg(test)]
mod tests {
    use super::*;

    /// As `sound.js` does.
    fn take(ring: &Ring, frames: u32) -> Vec<f32> {
        let read = ring.read.load(Relaxed);
        if ring.written.load(Acquire).wrapping_sub(read) < frames {
            ring.short.fetch_add(1, Relaxed);
            return vec![0.0; frames as usize * 2];
        }
        let at = |n: u32| read.wrapping_add(n) as usize % FRAMES * 2;
        let heard = (0..frames).flat_map(|n| [at(n), at(n) + 1]).map(|k| f32::from_bits(ring.samples[k].load(Relaxed)));
        let heard = heard.collect();
        ring.read.store(read.wrapping_add(frames), Release);
        heard
    }

    #[test]
    fn what_goes_into_the_ring_comes_out_in_order_past_its_end() {
        let ring = Ring::new();
        let (mut said, mut heard) = (Vec::new(), Vec::new());
        for n in 0..200 {
            while ring.wants(256) {
                let from = said.len();
                let buffer: Vec<f32> = (from..from + 512).map(|k| k as f32).collect();
                ring.write(&buffer, 2);
                said.extend(buffer);
            }
            heard.extend(take(&ring, 128));
            assert_eq!(ring.short.load(Relaxed), 0, "at {n}");
        }
        assert!(said.len() > FRAMES * 2);
        assert_eq!(heard, said[..heard.len()]);
    }

    #[test]
    fn a_page_that_ran_short_is_kept_further_ahead() {
        let ring = Ring::new();
        assert_eq!(take(&ring, 128), vec![0.0; 256]);
        assert_eq!(ring.ahead(), AHEAD + 512);
        ring.short.store(1000, Relaxed);
        assert_eq!(ring.ahead(), MOST_AHEAD);
    }

    #[test]
    fn a_mono_device_is_heard_on_both_sides() {
        let ring = Ring::new();
        ring.write(&[0.5, 0.25], 1);
        assert_eq!(take(&ring, 2), [0.5, 0.5, 0.25, 0.25]);
    }
}
