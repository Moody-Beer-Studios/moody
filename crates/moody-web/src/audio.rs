//! The worklet's half: one effect, and a drum machine playing a loop into it when the page
//! has no sound of its own to play.

use moody_dsp::fx::{Fx, Readout, drums};
use moody_dsp::midi::MidiEvent;
use std::cell::RefCell;
use std::sync::Arc;

/// The browser's block, which a worklet is always handed.
const BLOCK: usize = 128;
const BPM: f64 = 120.0;

struct Audio {
    fx: Box<dyn Fx>,
    drums: drums::DrumMachine,
    rate: f64,
    /// Frames played of the loop.
    frame: u64,
    events: Vec<MidiEvent>,
    /// What the page fills and reads: the sound through the effect, and without it.
    left: Vec<f32>,
    right: Vec<f32>,
    dry_left: Vec<f32>,
    dry_right: Vec<f32>,
    readout: Option<Arc<Readout>>,
    /// How much of the readout's ring the page has had.
    sent: u64,
    /// What `readout_take` leaves for the page: the values, then the ring's new samples.
    out: Vec<f32>,
}

thread_local! {
    static AUDIO: RefCell<Option<Audio>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Audio) -> T) -> Option<T> {
    AUDIO.with_borrow_mut(|a| a.as_mut().map(f))
}

/// Makes the `n`th effect (`crate::effects`) at `rate`, every value at its default. False when
/// there is none.
#[unsafe(no_mangle)]
pub extern "C" fn audio_init(n: u32, rate: f64) -> bool {
    let Some(builtin) = crate::effect(n) else { return false };
    let mut fx = builtin.make();
    fx.prepare(rate, BLOCK);
    let mut drums = drums::DrumMachine::default();
    drums.prepare(rate, BLOCK);
    let readout = fx.readout();
    let out = readout.as_ref().map_or(0, |r| r.len() + r.ring_len());
    AUDIO.with_borrow_mut(|a| {
        *a = Some(Audio {
            fx,
            drums,
            rate,
            frame: 0,
            events: Vec::with_capacity(64),
            left: vec![0.0; BLOCK],
            right: vec![0.0; BLOCK],
            dry_left: vec![0.0; BLOCK],
            dry_right: vec![0.0; BLOCK],
            readout,
            sent: 0,
            out: vec![0.0; out],
        })
    });
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn left() -> *mut f32 {
    with(|a| a.left.as_mut_ptr()).unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn right() -> *mut f32 {
    with(|a| a.right.as_mut_ptr()).unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn dry_left() -> *const f32 {
    with(|a| a.dry_left.as_ptr()).unwrap_or(std::ptr::null())
}

#[unsafe(no_mangle)]
pub extern "C" fn dry_right() -> *const f32 {
    with(|a| a.dry_right.as_ptr()).unwrap_or(std::ptr::null())
}

#[unsafe(no_mangle)]
pub extern "C" fn set(id: u32, value: f64) {
    with(|a| a.fx.set_param(id, value));
}

/// Starts the loop again.
#[unsafe(no_mangle)]
pub extern "C" fn restart() {
    with(|a| a.frame = 0);
}

/// The docs' drum clip (`site::effects`, `On::Drums`): two bars of sixteenths, looped.
fn hits(step: u64) -> &'static [(u8, u8)] {
    match step % 32 {
        0 | 16 => &[(36, 120), (42, 95)],
        4 | 12 | 20 | 28 => &[(38, 118), (42, 95)],
        7 | 23 => &[(36, 95)],
        8 | 24 => &[(42, 95)],
        10 | 26 => &[(36, 110), (42, 65)],
        30 => &[(46, 90), (42, 65)],
        2 | 6 | 14 | 18 | 22 => &[(42, 65)],
        _ => &[],
    }
}

/// A block of `n` frames. `source` 0 plays the drum loop, 1 takes what the page put in
/// `left` and `right`. The sound without the effect is left in `dry_*`, with it in
/// `left`/`right`.
#[unsafe(no_mangle)]
pub extern "C" fn process(n: u32, source: u32) {
    with(|a| {
        let n = (n as usize).min(BLOCK);
        if source == 0 {
            let step = a.rate * 60.0 / BPM / 4.0;
            a.events.clear();
            for k in 0..n as u64 {
                let f = a.frame + k;
                let at = (f as f64 / step).floor() as u64;
                if (at as f64 * step).ceil() as u64 == f {
                    a.events.extend(hits(at).iter().map(|&(key, vel)| MidiEvent::note_on(k as u32, 9, key, vel)));
                }
            }
            a.frame += n as u64;
            a.drums.notes(&a.events, 0);
            a.left[..n].fill(0.0);
            a.right[..n].fill(0.0);
            a.drums.process(&mut a.left[..n], &mut a.right[..n]);
        }
        a.dry_left[..n].copy_from_slice(&a.left[..n]);
        a.dry_right[..n].copy_from_slice(&a.right[..n]);
        a.fx.process(&mut a.left[..n], &mut a.right[..n]);
    });
}

/// Leaves what the effect measured since the last call in `readout_ptr`: its values, then the
/// newest of its ring. How many values; `readout_ring` says how many ring samples followed.
#[unsafe(no_mangle)]
pub extern "C" fn readout_take() -> u32 {
    with(|a| {
        let Some(r) = &a.readout else { return 0 };
        for (at, v) in a.out.iter_mut().take(r.len()).enumerate() {
            *v = r.get(at);
        }
        let written = r.written();
        let fresh = (written - a.sent).min(r.ring_len() as u64) as usize;
        a.sent = written;
        let len = r.len();
        if fresh > 0 {
            r.latest(&mut a.out[len..len + fresh]);
        }
        a.out.truncate(len + fresh);
        let keep = len + r.ring_len();
        let values = len as u32;
        a.out.resize(keep, 0.0);
        RING.with(|c| c.set(fresh as u32));
        values
    })
    .unwrap_or(0)
}

thread_local! {
    static RING: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[unsafe(no_mangle)]
pub extern "C" fn readout_ring() -> u32 {
    RING.with(|c| c.get())
}

#[unsafe(no_mangle)]
pub extern "C" fn readout_ptr() -> *const f32 {
    with(|a| a.out.as_ptr()).unwrap_or(std::ptr::null())
}

/// The sizes of the effect's readout, for the page's copy of it: values and ring.
#[unsafe(no_mangle)]
pub extern "C" fn readout_values() -> u32 {
    with(|a| a.readout.as_ref().map_or(0, |r| r.len() as u32)).unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn readout_ring_len() -> u32 {
    with(|a| a.readout.as_ref().map_or(0, |r| r.ring_len() as u32)).unwrap_or(0)
}
