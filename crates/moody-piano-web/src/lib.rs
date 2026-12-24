//! Moody's Piano for an AudioWorklet (`site/last-orders/js/worklet.js`): one instrument at its
//! defaults, played by MIDI. Apart from moody-web because a page that only plays the Piano has no
//! use for the drawing and the other built-ins, which are ten times its size.
//!
//! The page calls plain functions with numbers, and reads each block from `left` and `right`.

use moody_dsp::fx::{Fx, piano::Piano};
use moody_dsp::midi::MidiEvent;
use std::cell::RefCell;

/// The browser's block, which a worklet is always handed.
const BLOCK: usize = 128;
/// Messages kept for one block; what comes after is dropped rather than allocated for.
const EVENTS: usize = 256;

struct Live {
    piano: Piano,
    events: Vec<MidiEvent>,
    left: Vec<f32>,
    right: Vec<f32>,
}

thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Live) -> T) -> Option<T> {
    LIVE.with_borrow_mut(|l| l.as_mut().map(f))
}

/// Makes the Piano at `rate`. Partials above `ceiling` Hz are left out, for a phone; 0 leaves none out.
#[unsafe(no_mangle)]
pub extern "C" fn init(rate: f64, ceiling: f64) {
    let mut piano = Piano::default();
    piano.prepare(rate, BLOCK);
    if ceiling > 0.0 {
        piano.ceiling(ceiling);
    }
    LIVE.with_borrow_mut(|l| {
        *l = Some(Live { piano, events: Vec::with_capacity(EVENTS), left: vec![0.0; BLOCK], right: vec![0.0; BLOCK] });
    });
}

/// A MIDI message, heard from the next block on.
#[unsafe(no_mangle)]
pub extern "C" fn midi(status: u32, a: u32, b: u32) {
    with(|l| {
        if l.events.len() < EVENTS {
            l.events.push(MidiEvent { frame: 0, bytes: [status as u8, a as u8, b as u8] });
        }
    });
}

/// Plays the next `n` frames (at most a block) into `left` and `right`.
#[unsafe(no_mangle)]
pub extern "C" fn process(n: u32) {
    with(|l| {
        let n = (n as usize).min(BLOCK);
        l.piano.notes(&l.events, 0);
        l.events.clear();
        l.piano.process(&mut l.left[..n], &mut l.right[..n]);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn left() -> *const f32 {
    with(|l| l.left.as_ptr()).unwrap_or(std::ptr::null())
}

#[unsafe(no_mangle)]
pub extern "C" fn right() -> *const f32 {
    with(|l| l.right.as_ptr()).unwrap_or(std::ptr::null())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudest(blocks: usize) -> f32 {
        let mut most = 0.0f32;
        for _ in 0..blocks {
            process(BLOCK as u32);
            with(|l| most = l.left.iter().chain(&l.right).fold(most, |m, x| m.max(x.abs())));
        }
        most
    }

    #[test]
    fn a_note_from_the_page_is_heard_and_nothing_before_it() {
        init(48_000.0, 0.0);
        assert_eq!(loudest(20), 0.0);
        midi(0x90, 60, 90);
        assert!(loudest(200) > 0.001);
    }
}
