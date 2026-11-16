//! The projects the spike opens with: an empty session to record into, and the same one
//! after a guitar part was punched and a verse was sung a few times.

use crate::audio::{BAR, Bank, DOUBLE, GUITARS, VOCALS};
use crate::model::*;

/// Where bar `b` starts, in seconds: bar 1 is at two seconds, bar 0.5 at one.
pub fn bar(b: f64) -> f64 {
    b * BAR
}

/// Track colours as the owner uses them: yellow guitars, blue vocals (the double a shade
/// off the vocal).
const YELLOW: [u8; 3] = [0xe3, 0xbd, 0x55];
const BLUE: [u8; 3] = [0x6a, 0xa9, 0xf2];
const VIOLET: [u8; 3] = [0x8f, 0x96, 0xf0];

/// Three tracks: a guitar and a vocal with nothing on them, and the double of the vocal.
pub fn empty(bank: &Bank) -> Project {
    let lens = bank.lens();
    let mut p = Project {
        tracks: vec![
            Track::new("Guitar", YELLOW, GUITARS),
            Track::new("Vocal", BLUE, VOCALS),
            Track::new("Double", VIOLET, (DOUBLE, DOUBLE + 1)),
        ],
        source_lens: lens.clone(),
        next_id: 1,
    };
    let (tr, next) = p.tr(2);
    let id = tr.record(bar(1.0), bar(9.0), DOUBLE, lens[DOUBLE], next);
    tr.item_mut(id).unwrap().name = "Double".into();
    p
}

/// A recording as the window makes it.
pub fn record(p: &mut Project, track: usize, from: f64, to: f64) -> Id {
    let source = p.tracks[track].next_source();
    let len = p.source_lens[source];
    let (tr, next) = p.tr(track);
    tr.record(bar(from), bar(to), source, len, next)
}

/// The session after G1 (steps 1 to 3) and V1 of `spikes/SCENARIOS.md`.
pub fn session(bank: &Bank) -> Project {
    let mut p = empty(bank);
    for (from, to) in [(1.0, 17.0), (5.0, 7.0), (5.0, 7.0), (11.0, 13.0)] {
        record(&mut p, 0, from, to);
    }
    for (from, to) in [(1.0, 9.0), (0.5, 9.0), (3.0, 11.0), (5.0, 7.0), (5.0, 7.0)] {
        record(&mut p, 1, from, to);
    }
    p
}
