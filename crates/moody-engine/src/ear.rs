//! A second input that is only listened to: the microphone voice commands come in by. A
//! stream of its own beside the recording's, on another device or the same one, so that a
//! guitar can be recorded from an interface while the laptop's microphone hears "again".
//! Nothing of it is placed in the song, so its clock need not match; nothing of it is kept.

use crate::DeviceInfo;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// How much the ring holds, in seconds: the listener may be late by this before sound is lost.
const ROOM: usize = 2;

/// The listener's end: what the microphone hears, all of its channels mixed to one.
pub struct Ear {
    samples: rtrb::Consumer<f32>,
    pub device: String,
    pub rate: u32,
    lost: Arc<AtomicBool>,
}

impl Ear {
    /// Adds what came in since the last call to `out`.
    pub fn take(&mut self, out: &mut Vec<f32>) {
        let n = self.samples.slots();
        if let Ok(chunk) = self.samples.read_chunk(n) {
            out.extend(chunk);
        }
    }

    /// Whether the device went away: nothing more will come.
    pub fn lost(&self) -> bool {
        self.lost.load(Relaxed) || self.samples.is_abandoned()
    }
}

/// The input callback's end.
pub(crate) struct EarOut {
    samples: rtrb::Producer<f32>,
    channels: usize,
}

impl EarOut {
    /// Mixes a buffer of interleaved frames down and hands it over, or drops it when the
    /// listener is too far behind. Real-time safe.
    pub fn push(&mut self, interleaved: &[f32]) {
        let frames = interleaved.len() / self.channels;
        if let Ok(chunk) = self.samples.write_chunk_uninit(frames) {
            let gain = 1.0 / self.channels as f32;
            chunk.fill_from_iter(interleaved.chunks_exact(self.channels).map(|f| f.iter().sum::<f32>() * gain));
        }
    }
}

/// The two ends for a device at `rate` with `channels`; `lost` is set when it goes away.
pub(crate) fn ear(device: &str, rate: u32, channels: u16, lost: Arc<AtomicBool>) -> (EarOut, Ear) {
    let (out, samples) = rtrb::RingBuffer::new(rate.max(1) as usize * ROOM);
    let channels = channels.max(1) as usize;
    (EarOut { samples: out, channels }, Ear { samples, device: device.into(), rate, lost })
}

/// The microphone to listen with when none is chosen, of the inputs there are: the
/// computer's own, else the system's default. Never one that is known to be on Bluetooth:
/// opening it switches many headphones to their telephone quality, which the user would
/// hear in their song and not know why. `recording` is the input that records, which hears the
/// guitar and most often no voice: any other goes before it.
pub fn own_microphone<'a>(inputs: &'a [DeviceInfo], recording: Option<&str>) -> Option<&'a DeviceInfo> {
    let has = |d: &DeviceInfo, words: &[&str]| {
        let name = d.name.to_lowercase();
        words.iter().any(|w| name.contains(w))
    };
    let own = |d: &&DeviceInfo| has(d, &["macbook", "imac", "built-in", "internal", "microphone array"]);
    let wireless = |d: &&DeviceInfo| has(d, &["airpods", "bluetooth", "buds", "hands-free", "headset", "beats"]);
    let other = |d: &&DeviceInfo| Some(d.name.as_str()) != recording;
    let fits: Vec<&DeviceInfo> = inputs.iter().filter(|d| !wireless(d)).collect();
    let first = |keep: &dyn Fn(&&DeviceInfo) -> bool| fits.iter().copied().find(|d| keep(d));
    first(&own).or_else(|| first(&|d| d.default && other(d))).or_else(|| first(&other)).or_else(|| fits.first().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(name: &str, default: bool) -> DeviceInfo {
        DeviceInfo { name: name.into(), channels: 1, rates: vec![48_000], rate: 48_000, buffers: None, default }
    }

    #[test]
    fn the_computers_own_microphone_listens_while_the_interface_records_and_headphones_never_do_by_themselves() {
        let list = [input("Helix", true), input("AirPods Pro", false), input("MacBook Pro Microphone", false)];
        assert_eq!(own_microphone(&list, Some("Helix")).unwrap().name, "MacBook Pro Microphone");
        let list = [input("AirPods Pro", true), input("Helix", false), input("Desk mic", false)];
        assert_eq!(own_microphone(&list, Some("Helix")).unwrap().name, "Desk mic");
        assert_eq!(own_microphone(&list[..2], Some("Helix")).unwrap().name, "Helix", "all there is");
        assert!(own_microphone(&list[..1], None).is_none());
    }

    #[test]
    fn what_the_microphone_hears_comes_out_mixed_to_one_channel_and_a_late_listener_loses_whole_buffers() {
        let (mut out, mut ear) = ear("mic", 4, 2, Default::default());
        out.push(&[1.0, 0.0, 0.5, 0.5]);
        let mut heard = Vec::new();
        ear.take(&mut heard);
        assert_eq!(heard, [0.5, 0.5]);
        out.push(&[1.0; 12]);
        out.push(&[0.0; 12]);
        heard.clear();
        ear.take(&mut heard);
        assert_eq!(heard, [1.0; 6]);
        assert!(!ear.lost());
        drop(out);
        assert!(ear.lost());
    }
}
