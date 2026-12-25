//! What the engine plays on a page on the web, on its way to the browser's audio. The engine
//! runs on a thread of its own (`sim::Drive::Page`) and keeps this ring a little ahead; the
//! page's AudioWorklet, which has the same memory but runs none of Moody's code, takes from it
//! (`crates/moody-page/page/sound.js`). A worklet that finds too little plays silence and says
//! so, and the ring is kept further ahead from then on.
//!
//! The microphone comes back the same way (`Capture`): the worklet leaves what the browser gives
//! it, each piece marked with the frame it was about to play, so that a take lands where it was
//! played however far ahead the engine is.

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

    /// From a sample written to when the worklet takes it, in nanoseconds: how far ahead the ring
    /// is kept, not how full it is this moment, or the playhead would tremble by a buffer.
    pub(crate) fn ahead_ns(&self) -> u64 {
        self.ahead() as u64 * 1_000_000_000 / crate::sim::RATE as u64
    }

    /// From a sample written to when it is heard, in nanoseconds.
    pub(crate) fn latency_ns(&self) -> u64 {
        self.ahead_ns() + self.latency_us.load(Relaxed) as u64 * 1000
    }

    /// How many frames were written since frame `at`, by the ring's count.
    pub(crate) fn since(&self, at: u32) -> u32 {
        self.written.load(Relaxed).wrapping_sub(at)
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

    /// As `sound.js` does: the frame it plays from, and what it plays.
    #[cfg(test)]
    pub(crate) fn play(&self, frames: u32) -> (u32, Vec<f32>) {
        let read = self.read.load(Relaxed);
        if self.written.load(Acquire).wrapping_sub(read) < frames {
            self.short.fetch_add(1, Relaxed);
            return (read, vec![0.0; frames as usize * 2]);
        }
        let at = |n: u32| read.wrapping_add(n) as usize % FRAMES * 2;
        let heard = (0..frames).flat_map(|n| [at(n), at(n) + 1]).map(|k| f32::from_bits(self.samples[k].load(Relaxed)));
        let heard = heard.collect();
        self.read.store(read.wrapping_add(frames), Release);
        (read, heard)
    }
}

impl Default for Ring {
    fn default() -> Self {
        Self::new()
    }
}

/// The page's one ring.
pub static RING: Ring = Ring::new();

/// The channels a page's microphone has here: one that has a single one is on both.
pub const INPUTS: usize = 2;
/// The most frames of a piece: what a worklet is run with.
const PIECE: usize = 128;
/// The pieces `Capture` holds: 170 ms.
const PIECES: usize = 64;

/// What the microphone heard while the worklet played from frame `at` of the ring on.
#[repr(C)]
struct Piece {
    at: AtomicU32,
    frames: AtomicU32,
    samples: [AtomicU32; PIECE * INPUTS],
}

/// The microphone's way in. The layout is the page's too (`sound.js`, `page.js`).
#[repr(C)]
pub struct Capture {
    /// Whether the engine wants the microphone: the page then asks the browser for it.
    wanted: AtomicU32,
    /// Whether the browser said no, or has none.
    refused: AtomicU32,
    /// What the browser says lies between the microphone and the worklet, in microseconds.
    latency_us: AtomicU32,
    /// Pieces written and read since the start, wrapping.
    written: AtomicU32,
    read: AtomicU32,
    pieces: [Piece; PIECES],
}

impl Piece {
    const fn new() -> Self {
        Self { at: AtomicU32::new(0), frames: AtomicU32::new(0), samples: [const { AtomicU32::new(0) }; PIECE * INPUTS] }
    }
}

impl Capture {
    pub const fn new() -> Self {
        Self {
            wanted: AtomicU32::new(0),
            refused: AtomicU32::new(0),
            latency_us: AtomicU32::new(0),
            written: AtomicU32::new(0),
            read: AtomicU32::new(0),
            pieces: [const { Piece::new() }; PIECES],
        }
    }

    pub(crate) fn want(&self, wanted: bool) {
        self.wanted.store(wanted.into(), Relaxed);
    }

    pub(crate) fn refused(&self) -> bool {
        self.refused.load(Relaxed) != 0
    }

    pub(crate) fn latency_ns(&self) -> u64 {
        self.latency_us.load(Relaxed) as u64 * 1000
    }

    /// Hands every piece that came in to `each`: its frame of the ring, and its samples
    /// interleaved. Real-time safe.
    pub(crate) fn take(&self, mut each: impl FnMut(u32, &[f32])) {
        let mut read = self.read.load(Relaxed);
        while read != self.written.load(Acquire) {
            let piece = &self.pieces[read as usize % PIECES];
            let samples: [f32; PIECE * INPUTS] = std::array::from_fn(|n| f32::from_bits(piece.samples[n].load(Relaxed)));
            let frames = (piece.frames.load(Relaxed) as usize).min(PIECE);
            each(piece.at.load(Relaxed), &samples[..frames * INPUTS]);
            read = read.wrapping_add(1);
            self.read.store(read, Release);
        }
    }

    /// As `page.js` does.
    #[cfg(test)]
    pub(crate) fn comes_after(&self, latency_us: u32) {
        self.latency_us.store(latency_us, Relaxed);
    }

    /// As `sound.js` does.
    #[cfg(test)]
    pub(crate) fn hear(&self, at: u32, left: &[f32], right: &[f32]) {
        let written = self.written.load(Relaxed);
        if written.wrapping_sub(self.read.load(Acquire)) as usize >= PIECES {
            return;
        }
        let piece = &self.pieces[written as usize % PIECES];
        piece.at.store(at, Relaxed);
        piece.frames.store(left.len() as u32, Relaxed);
        for (slot, s) in piece.samples.iter().zip(left.iter().zip(right).flat_map(|(l, r)| [l, r])) {
            slot.store(s.to_bits(), Relaxed);
        }
        self.written.store(written.wrapping_add(1), Release);
    }
}

impl Default for Capture {
    fn default() -> Self {
        Self::new()
    }
}

/// The page's one microphone.
pub static CAPTURE: Capture = Capture::new();

#[cfg(test)]
mod tests {
    use super::*;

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
            heard.extend(ring.play(128).1);
            assert_eq!(ring.short.load(Relaxed), 0, "at {n}");
        }
        assert!(said.len() > FRAMES * 2);
        assert_eq!(heard, said[..heard.len()]);
    }

    #[test]
    fn a_page_that_ran_short_is_kept_further_ahead() {
        let ring = Ring::new();
        assert_eq!(ring.play(128).1, vec![0.0; 256]);
        assert_eq!(ring.ahead(), AHEAD + 512);
        ring.short.store(1000, Relaxed);
        assert_eq!(ring.ahead(), MOST_AHEAD);
    }

    #[test]
    fn what_the_microphone_heard_comes_in_order_and_what_nobody_took_is_dropped() {
        let capture = Capture::new();
        for n in 0..PIECES as u32 + 5 {
            capture.hear(n * 128, &[n as f32; 128], &[-1.0; 128]);
        }
        let mut took = Vec::new();
        capture.take(|at, samples| {
            assert_eq!(samples.len(), 256);
            assert_eq!(samples[..2], [(at / 128) as f32, -1.0]);
            took.push(at / 128);
        });
        assert_eq!(took, (0..PIECES as u32).collect::<Vec<_>>());
        capture.hear(7, &[0.5; 3], &[0.25; 3]);
        capture.take(|at, samples| assert_eq!((at, samples), (7, &[0.5, 0.25, 0.5, 0.25, 0.5, 0.25][..])));
        capture.take(|_, _| panic!("taken already"));
    }

    #[test]
    fn a_mono_device_is_heard_on_both_sides() {
        let ring = Ring::new();
        ring.write(&[0.5, 0.25], 1);
        assert_eq!(ring.play(2).1, [0.5, 0.5, 0.25, 0.25]);
    }
}
