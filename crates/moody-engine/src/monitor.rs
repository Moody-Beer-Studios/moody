//! Input monitoring (R-8): the input callback hands its frames to the output callback
//! through a lock-free ring, and the processor mixes them into the tracks that monitor.
//!
//! Input and output run on callbacks of their own, possibly on clocks that drift apart.
//! The output keeps the ring's fill near a small target, a few ms above one of its
//! buffers: it waits until the target is there before it starts, drops the oldest frames
//! when the fill grows far past it (a faster input clock), and goes silent and waits again
//! when it runs dry (a slower one, or an input that stalled). Every start, drop and stop
//! is ramped over a few ms, so none of them clicks loudly. Each time it runs dry the margin
//! doubles, up to a cap, so that unevenly sized input buffers settle into a fill that
//! holds.
//!
//! Both sides must run at the same rate: if they do not, nothing is heard (the window
//! says why). Converting the rate of the monitor path can come later.

use moody_model::{Input, TrackId};

/// The ramp at a start, a drop or a stop, in frames.
const RAMP: usize = 64;
/// The margin above one output buffer at first, and the most it grows to, in seconds.
const MARGIN: f64 = 0.003;
const MARGIN_MAX: f64 = 0.05;
/// How far past the target the fill may grow before the oldest frames are dropped.
const SLACK: f64 = 0.02;
/// How much the ring holds, in seconds.
const ROOM: f64 = 0.25;

/// When a monitoring track hears its input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hear {
    /// Always, playing or stopped.
    Always,
    /// Only while the transport is stopped.
    Stopped,
    /// While the transport plays from `from` up to `until` (to the end when `None`): the
    /// stretch a recording punches in over, sample-accurately.
    Between { from: f64, until: Option<f64> },
}

/// A track that hears the input: channels `input` (counted from 1, as a track's input
/// is), through its fader, pan and mute and those of its folders, at the times `when`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor {
    pub track: TrackId,
    pub input: Input,
    pub when: Hear,
}

/// The input callback's end of the ring.
pub(crate) struct MonitorOut {
    samples: rtrb::Producer<f32>,
}

impl MonitorOut {
    /// Adds a buffer of interleaved frames, or nothing when there is no room for all of it:
    /// the output drops what is old when it reads. Real-time safe.
    pub fn push(&mut self, interleaved: &[f32]) {
        if self.samples.slots() < interleaved.len() {
            return;
        }
        if let Ok(chunk) = self.samples.write_chunk_uninit(interleaved.len()) {
            chunk.fill_from_iter(interleaved.iter().copied());
        }
    }
}

/// The output callback's end of the ring, with what it needs to read it evenly. Opaque:
/// the engine hands it to the processor when the input opens.
pub struct MonitorIn {
    samples: rtrb::Consumer<f32>,
    channels: usize,
    rate: u32,
    /// Frames above one output buffer to keep, grown when the ring runs dry.
    margin: usize,
    margin_max: usize,
    slack: usize,
    /// Whether frames are being read, or the fill is building up to the target.
    flowing: bool,
    /// The ramp's gain, 0 to 1.
    gain: f32,
    /// The frames of the block being processed, interleaved, after the ramp.
    pub(crate) buf: Vec<f32>,
    /// How many frames of `buf` hold input; the rest of the block is silent.
    pub(crate) frames: usize,
}

/// A ring for an input of `channels` at `rate`. Allocates: call it off the audio thread.
pub(crate) fn ring(rate: u32, channels: u16) -> (MonitorOut, MonitorIn) {
    let channels = channels.max(1) as usize;
    let secs = |s: f64| (s * rate as f64).round() as usize;
    let (producer, consumer) = rtrb::RingBuffer::new(secs(ROOM).max(4 * crate::processor::MAX_BLOCK) * channels);
    let input = MonitorIn {
        samples: consumer,
        channels,
        rate,
        margin: secs(MARGIN),
        margin_max: secs(MARGIN_MAX),
        slack: secs(SLACK),
        flowing: false,
        gain: 0.0,
        buf: vec![0.0; crate::processor::MAX_BLOCK * channels],
        frames: 0,
    };
    (MonitorOut { samples: producer }, input)
}

impl MonitorIn {
    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Frames waiting in the ring.
    fn fill(&self) -> usize {
        self.samples.slots() / self.channels
    }

    /// Takes the next `n` frames (at most `MAX_BLOCK`) into `buf`. Real-time safe.
    pub(crate) fn read(&mut self, n: usize) {
        let fill = self.fill();
        let target = n + self.margin;
        self.frames = 0;
        if !self.flowing {
            if fill < target {
                return;
            }
            self.flowing = true;
            self.gain = 0.0;
        }
        let (take, fade_out, drop) = if fill < n {
            // Run dry: what is there fades out, then silence until the target is back.
            self.flowing = false;
            self.margin = (self.margin * 2).min(self.margin_max);
            (fill, true, 0)
        } else {
            let left = fill - n;
            let high = self.margin + self.slack + n;
            if left > high { (n, true, left - self.margin) } else { (n, false, 0) }
        };
        let ch = self.channels;
        if let Ok(chunk) = self.samples.read_chunk(take * ch) {
            let (a, b) = chunk.as_slices();
            self.buf[..a.len()].copy_from_slice(a);
            self.buf[a.len()..a.len() + b.len()].copy_from_slice(b);
            chunk.commit_all();
        }
        let step = 1.0 / RAMP as f32;
        let fade_from = if fade_out { take.saturating_sub(RAMP) } else { take };
        for i in 0..take {
            if i >= fade_from {
                // Down to 0 over what is left, from wherever the ramp in had got to.
                let left = (take - i) as f32;
                self.gain = self.gain.min(left / (take - fade_from) as f32);
            } else {
                self.gain = (self.gain + step).min(1.0);
            }
            for s in &mut self.buf[i * ch..(i + 1) * ch] {
                *s *= self.gain;
            }
        }
        if fade_out {
            self.gain = 0.0;
        }
        if drop > 0
            && let Ok(chunk) = self.samples.read_chunk(drop * ch)
        {
            chunk.commit_all();
        }
        self.frames = take;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(out: &mut MonitorOut, frames: usize, value: f32) {
        out.push(&vec![value; frames]);
    }

    #[test]
    fn it_waits_for_the_target_then_ramps_in_and_holds_its_fill() {
        let (mut out, mut input) = ring(48_000, 1);
        feed(&mut out, 256, 1.0);
        input.read(256);
        assert_eq!(input.frames, 0, "below the target it waits");
        feed(&mut out, 256, 1.0);
        input.read(256);
        assert_eq!(input.frames, 256);
        assert_eq!(input.buf[0], 1.0 / RAMP as f32, "it ramps in");
        assert_eq!(input.buf[255], 1.0);
        for _ in 0..100 {
            feed(&mut out, 256, 1.0);
            input.read(256);
            assert_eq!(input.frames, 256);
            assert!(input.buf[..256].iter().all(|s| *s == 1.0));
        }
    }

    #[test]
    fn running_dry_fades_out_and_too_much_is_dropped_with_a_ramp() {
        let (mut out, mut input) = ring(48_000, 1);
        feed(&mut out, 512, 1.0);
        input.read(256);
        input.read(256);
        // Only 100 frames are left for a buffer of 256.
        feed(&mut out, 100, 1.0);
        input.read(256);
        assert_eq!(input.frames, 100);
        assert!(input.buf[99] < 0.05 && input.buf[0] > 0.5, "it fades out over what there is");
        assert_eq!(input.margin, 2 * 144, "the margin grows");

        // A flood: the oldest goes, and the read before it fades out.
        feed(&mut out, 4000, 1.0);
        input.read(256);
        assert_eq!(input.frames, 256);
        assert!(input.buf[255] < 0.05);
        assert_eq!(input.fill(), input.margin);
    }
}
