//! The loop being made, and the MIDI file it is saved as.

use crate::kit::Drum;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug)]
pub struct Note {
    /// In sixteenths from the loop's start; fractional when recorded without quantising.
    pub pos: f64,
    pub drum: Drum,
    pub velocity: f32,
    /// Recorded just ahead of the loop's position: it already sounded, so the next pass
    /// over it is skipped.
    pub skip: bool,
}

#[derive(Clone, Debug)]
pub struct Pattern {
    pub bars: u32,
    pub notes: Vec<Note>,
}

impl Pattern {
    pub fn new(bars: u32) -> Self {
        Pattern { bars, notes: Vec::new() }
    }

    /// In sixteenths.
    pub fn len(&self) -> usize {
        self.bars as usize * 16
    }

    /// Step input: the drum at a step, replacing what it had there.
    pub fn set(&mut self, step: usize, drum: Drum, velocity: f32) {
        self.notes.retain(|n| !(n.drum == drum && (n.pos - step as f64).abs() < 0.5));
        self.notes.push(Note { pos: step as f64, drum, velocity, skip: false });
    }

    pub fn clear_step(&mut self, step: usize) {
        self.notes.retain(|n| (n.pos - step as f64).abs() >= 0.5);
    }

    /// A standard MIDI file, format 0, channel 10 (drums), General MIDI notes.
    pub fn midi(&self, bpm: f32) -> Vec<u8> {
        const PPQ: u32 = 480;
        let tick = |pos: f64| (pos * PPQ as f64 / 4.0).round() as u32;
        let mut events: Vec<(u32, [u8; 3])> = Vec::new();
        for n in &self.notes {
            let at = tick(n.pos);
            let vel = (n.velocity * 127.0).round().clamp(1.0, 127.0) as u8;
            events.push((at, [0x99, n.drum.note(), vel]));
            events.push((at + PPQ / 8, [0x89, n.drum.note(), 0]));
        }
        // Offs before ons at the same tick.
        events.sort_by_key(|(t, e)| (*t, e[0] == 0x99));
        let mut track = Vec::new();
        let tempo = (60_000_000.0 / bpm as f64).round() as u32;
        track.extend([0x00, 0xFF, 0x51, 0x03]);
        track.extend(&tempo.to_be_bytes()[1..]);
        track.extend([0x00, 0xFF, 0x58, 0x04, 4, 2, 24, 8]);
        let mut last = 0;
        for (t, e) in events {
            vlq(&mut track, t - last);
            track.extend(e);
            last = t;
        }
        // The end at the loop's end, so the item is the loop's length.
        vlq(&mut track, tick(self.len() as f64).saturating_sub(last));
        track.extend([0xFF, 0x2F, 0x00]);
        let mut file = b"MThd".to_vec();
        file.extend(6u32.to_be_bytes());
        file.extend(0u16.to_be_bytes());
        file.extend(1u16.to_be_bytes());
        file.extend((PPQ as u16).to_be_bytes());
        file.extend(b"MTrk");
        file.extend((track.len() as u32).to_be_bytes());
        file.extend(track);
        file
    }

    /// Writes the next free `beat N.mid` in `folder`.
    pub fn save(&self, bpm: f32, folder: &Path) -> std::io::Result<PathBuf> {
        std::fs::create_dir_all(folder)?;
        let path = (1..).map(|n| folder.join(format!("beat {n}.mid"))).find(|p| !p.exists()).unwrap();
        std::fs::write(&path, self.midi(bpm))?;
        Ok(path)
    }
}

fn vlq(out: &mut Vec<u8>, mut v: u32) {
    let mut bytes = vec![(v & 0x7F) as u8];
    v >>= 7;
    while v > 0 {
        bytes.push((v & 0x7F) as u8 | 0x80);
        v >>= 7;
    }
    out.extend(bytes.iter().rev());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variable_length_quantity_is_written_high_bytes_first() {
        let mut out = Vec::new();
        vlq(&mut out, 0x3FFF);
        assert_eq!(out, [0xFF, 0x7F]);
        out.clear();
        vlq(&mut out, 0);
        assert_eq!(out, [0]);
    }

    #[test]
    fn a_saved_beat_is_a_drum_track_as_long_as_the_loop() {
        let mut p = Pattern::new(1);
        p.set(0, Drum::Kick, 1.0);
        p.set(4, Drum::Snare, 0.5);
        let file = p.midi(120.0);
        assert_eq!(&file[..4], b"MThd");
        assert!(file.windows(3).any(|w| w == [0x99, 36, 127]));
        assert!(file.windows(3).any(|w| w == [0x99, 38, 64]));
        assert!(file.ends_with(&[0xFF, 0x2F, 0x00]));
    }

    #[test]
    fn step_input_replaces_a_drum_at_its_step() {
        let mut p = Pattern::new(1);
        p.set(3, Drum::Kick, 0.2);
        p.set(3, Drum::Kick, 0.9);
        p.set(3, Drum::Snare, 0.9);
        assert_eq!(p.notes.len(), 2);
        p.clear_step(3);
        assert!(p.notes.is_empty());
    }
}
