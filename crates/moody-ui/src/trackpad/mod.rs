//! Trackpad drums (the design page's `trackpad`): the Mac's trackpad cut into pads, each
//! playing a row of the drum map. Where a finger lands picks the pad; how far its contact
//! spreads in the first milliseconds says how loud. A hit goes in as a note on the MIDI
//! port "Trackpad" (`moody_engine::TrackpadIn`), so the instrument, recording and step
//! input take it as they take a keyboard's.
//!
//! The fingers come from Apple's private MultitouchSupport framework (`mac.rs`), about 100
//! frames a second, on a thread of its own. Here is everything after that, testable
//! anywhere: `Pads::frame` takes a frame of contacts and makes the hits. The window's side
//! (the view, the pads it draws, the commands) is `editor/trackpad.rs`.

#[cfg(target_os = "macos")]
mod mac;

use moody_engine::TrackpadIn;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How the trackpad is cut into pads.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Layout {
    Three,
    TwoByThree,
    TwoByFour,
    ThreeByFour,
}

impl Layout {
    pub const ALL: [Layout; 4] = [Layout::Three, Layout::TwoByThree, Layout::TwoByFour, Layout::ThreeByFour];

    /// As the drum map's file and `trackpad.layout` name it.
    pub fn key(self) -> &'static str {
        match self {
            Layout::Three => "3c",
            Layout::TwoByThree => "2x3",
            Layout::TwoByFour => "2x4",
            Layout::ThreeByFour => "3x4",
        }
    }

    pub fn from_key(key: &str) -> Option<Layout> {
        Layout::ALL.into_iter().find(|l| l.key() == key)
    }

    pub fn name(self) -> &'static str {
        match self {
            Layout::Three => "3 columns",
            Layout::TwoByThree => "2 × 3",
            Layout::TwoByFour => "2 × 4",
            Layout::ThreeByFour => "3 × 4",
        }
    }

    /// Columns and rows, the rows counted from the edge nearest you.
    pub fn grid(self) -> (usize, usize) {
        match self {
            Layout::Three => (3, 1),
            Layout::TwoByThree => (3, 2),
            Layout::TwoByFour => (4, 2),
            Layout::ThreeByFour => (4, 3),
        }
    }

    pub fn pads(self) -> usize {
        let (cols, rows) = self.grid();
        cols * rows
    }

    /// The pad under a point of the trackpad, 0..1 each way, y up from the edge nearest
    /// you: counted along the nearest row first.
    pub fn at(self, x: f32, y: f32) -> usize {
        let (cols, rows) = self.grid();
        let col = (x.clamp(0.0, 0.9999) * cols as f32) as usize;
        let row = (y.clamp(0.0, 0.9999) * rows as f32) as usize;
        row * cols + col
    }

    /// What each pad plays at first, as General MIDI's keys: kick at the near left, the snare
    /// beside it, toms to the right, hats and cymbals at the far edge.
    pub fn defaults(self) -> &'static [Option<u8>] {
        use moody_core::follow::gm::*;
        match self {
            Layout::Three => &[Some(KICK), Some(SNARE), Some(CLOSED_HAT)],
            Layout::TwoByThree => &[Some(KICK), Some(SNARE), Some(LOW_TOM), Some(CLOSED_HAT), Some(OPEN_HAT), Some(CRASH)],
            Layout::TwoByFour => &[
                Some(KICK),
                Some(SNARE),
                Some(LOW_TOM),
                Some(HIGH_TOM),
                Some(CLOSED_HAT),
                Some(OPEN_HAT),
                Some(RIDE),
                Some(CRASH),
            ],
            Layout::ThreeByFour => &[
                Some(KICK),
                Some(SNARE),
                Some(SIDE_STICK),
                Some(LOW_TOM),
                Some(CLOSED_HAT),
                Some(OPEN_HAT),
                Some(MID_TOM),
                Some(HIGH_TOM),
                Some(RIDE),
                Some(CRASH),
                None,
                None,
            ],
        }
    }
}

/// One finger in a frame. `id` is the source's own, the same while the finger stays down;
/// `x` and `y` are 0..1, y up from the edge nearest you; `size` is how much of the finger
/// touches, in the framework's own unit.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub id: u64,
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

/// A hit, for the window: the pad, what it played (None: the pad plays nothing) and how loud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub pad: usize,
    pub pitch: Option<u8>,
    pub vel: u8,
}

#[derive(Clone, Copy, Debug)]
struct Finger {
    pad: usize,
    began: f64,
    peak: f32,
    fired: bool,
    /// The note it sounds, to end when it lifts.
    sounding: Option<u8>,
}

/// How many hits the range from soft to loud is learnt from.
const LEARNT_FROM: usize = 32;
/// How loud a hit is before there is a range to go by.
const FIRST_VEL: f32 = 0.8;
/// After the last finger lifts, a tap's click or a scroll's tail can still come: they are
/// swallowed for this long too.
const AFTER_LIFT: Duration = Duration::from_millis(300);

/// The trackpad's side of it, shared with the framework's thread.
pub struct Pads {
    /// The trackpad plays: the view is on, at Fingers play, and the window is in front.
    pub playing: bool,
    pub layout: Layout,
    /// What each pad plays.
    pub pitches: Vec<Option<u8>>,
    pub channel: u8,
    /// How long a contact is watched for how loud it lands, seconds.
    pub listen: f64,
    fingers: HashMap<u64, Finger>,
    peaks: VecDeque<f32>,
    sink: Option<TrackpadIn>,
    /// The hits since the window last looked.
    hits: Vec<Hit>,
    lifted: Option<Instant>,
    repaint: Option<eframe::egui::Context>,
    /// What went wrong reading the trackpad, once.
    pub trouble: Option<String>,
}

impl Default for Pads {
    fn default() -> Self {
        Pads {
            playing: false,
            layout: Layout::TwoByFour,
            pitches: Vec::new(),
            channel: 0,
            listen: 0.012,
            fingers: HashMap::new(),
            peaks: VecDeque::new(),
            sink: None,
            hits: Vec::new(),
            lifted: None,
            repaint: None,
            trouble: None,
        }
    }
}

impl Pads {
    /// A source's whole frame at `now` (seconds): every finger down. A finger not seen before
    /// has landed; one missing has lifted. `group` is the trackpad, for a source that reports
    /// each apart: its number is in the top half of each id, and a frame lifts only its own.
    pub fn frame(&mut self, now: f64, group: Option<u32>, contacts: &[Contact]) {
        if !self.playing {
            self.let_go();
            return;
        }
        let mine = |id: u64| group.is_none_or(|g| (id >> 32) as u32 == g);
        let gone: Vec<u64> =
            self.fingers.keys().filter(|id| mine(**id) && !contacts.iter().any(|c| c.id == **id)).copied().collect();
        for id in gone {
            let mut f = self.fingers.remove(&id).expect("listed");
            // Lifted before its window closed: it hits with what it had.
            if !f.fired {
                self.fire(&mut f);
            }
            if let Some(pitch) = f.sounding {
                self.send([0x80 | self.channel, pitch, 0]);
            }
            if self.fingers.is_empty() {
                self.lifted = Some(Instant::now());
            }
        }
        for c in contacts {
            match self.fingers.get_mut(&c.id) {
                Some(f) => f.peak = f.peak.max(c.size),
                None => {
                    let pad = self.layout.at(c.x, c.y);
                    self.fingers.insert(c.id, Finger { pad, began: now, peak: c.size, fired: false, sounding: None });
                }
            }
        }
        let due: Vec<u64> =
            self.fingers.iter().filter(|(_, f)| !f.fired && now - f.began >= self.listen - 1e-9).map(|(id, _)| *id).collect();
        for id in due {
            let mut f = self.fingers[&id];
            self.fire(&mut f);
            self.fingers.insert(id, f);
        }
        if let Some(ctx) = &self.repaint {
            ctx.request_repaint();
        }
    }

    /// The loudness of a contact whose peak was `peak`: through the range of the last hits.
    fn velocity(&mut self, peak: f32) -> u8 {
        self.peaks.push_back(peak);
        if self.peaks.len() > LEARNT_FROM {
            self.peaks.pop_front();
        }
        let lo = self.peaks.iter().copied().fold(f32::MAX, f32::min);
        let hi = self.peaks.iter().copied().fold(f32::MIN, f32::max);
        let v = if self.peaks.len() >= 2 && hi - lo > 1e-6 {
            0.15 + 0.85 * ((peak - lo) / (hi - lo)).clamp(0.0, 1.0)
        } else {
            FIRST_VEL
        };
        (v * 127.0).round().clamp(1.0, 127.0) as u8
    }

    fn fire(&mut self, f: &mut Finger) {
        f.fired = true;
        let vel = self.velocity(f.peak);
        let pitch = self.pitches.get(f.pad).copied().flatten();
        if let Some(pitch) = pitch {
            self.send([0x90 | self.channel, pitch, vel]);
            f.sounding = Some(pitch);
        }
        self.hits.push(Hit { pad: f.pad, pitch, vel });
    }

    fn send(&self, bytes: [u8; 3]) {
        if let Some(sink) = &self.sink {
            sink.send(bytes);
        }
    }

    /// Every finger let go of: what sounds ends.
    fn let_go(&mut self) {
        self.lifted = None;
        let sounding: Vec<u8> = self.fingers.drain().filter_map(|(_, f)| f.sounding).collect();
        for pitch in sounding {
            self.send([0x80 | self.channel, pitch, 0]);
        }
    }

    /// Fingers on the trackpad now.
    pub fn down(&self) -> usize {
        self.fingers.len()
    }

    /// A finger is down, or one lifted a moment ago: a click or a scroll now is the
    /// trackpad's, not the pointer's.
    pub fn busy(&self) -> bool {
        self.playing && (!self.fingers.is_empty() || self.lifted.is_some_and(|t| t.elapsed() < AFTER_LIFT))
    }

    pub fn take_hits(&mut self) -> Vec<Hit> {
        std::mem::take(&mut self.hits)
    }
}

/// The trackpad as the window holds it: the pads, shared with the framework's thread.
#[derive(Clone, Default)]
pub struct Trackpad {
    pads: Arc<Mutex<Pads>>,
    /// The real window's context, once it runs: only then is the trackpad read.
    window: Option<eframe::egui::Context>,
    started: bool,
    /// The pointer is held still.
    held: bool,
}

impl Trackpad {
    pub fn pads(&self) -> MutexGuard<'_, Pads> {
        self.pads.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The real window runs: the trackpad can be read once it is wanted.
    pub fn in_window(&mut self, ctx: eframe::egui::Context) {
        self.pads().repaint = Some(ctx.clone());
        self.window = Some(ctx);
    }

    pub fn connect(&mut self, sink: TrackpadIn) {
        self.pads().sink = Some(sink);
    }

    /// Starts reading the trackpad, the first time it plays, in the real window only.
    pub fn start(&mut self) {
        if self.started || self.window.is_none() {
            return;
        }
        self.started = true;
        #[cfg(target_os = "macos")]
        if let Err(why) = mac::listen(self.pads.clone()) {
            self.pads().trouble = Some(why);
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.pads().trouble = Some("the trackpad's fingers are read on a Mac only".into());
        }
    }

    /// Holds the pointer still while the trackpad plays (the setting), in the real window.
    pub fn hold_pointer(&mut self, hold: bool) {
        if hold == self.held || self.window.is_none() {
            return;
        }
        self.held = hold;
        #[cfg(target_os = "macos")]
        mac::hold_pointer(hold);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> Pads {
        Pads {
            playing: true,
            pitches: vec![Some(36), Some(38), Some(45), Some(50), Some(42), None, Some(51), Some(49)],
            ..Pads::default()
        }
    }

    fn at(id: u64, x: f32, y: f32, size: f32) -> Contact {
        Contact { id, x, y, size }
    }

    #[test]
    fn a_finger_hits_the_pad_under_it_once_its_window_has_closed() {
        let mut p = playing();
        p.frame(0.0, None, &[at(1, 0.1, 0.1, 0.4)]);
        assert!(p.take_hits().is_empty(), "still listening");
        p.frame(0.006, None, &[at(1, 0.1, 0.1, 0.6)]);
        p.frame(0.012, None, &[at(1, 0.1, 0.1, 0.5)]);
        assert_eq!(p.take_hits(), [Hit { pad: 0, pitch: Some(36), vel: 102 }], "the first hit has no range yet");
        // Resting, moving or staying: nothing more.
        p.frame(0.1, None, &[at(1, 0.9, 0.9, 0.5)]);
        assert!(p.take_hits().is_empty());
        assert_eq!(p.down(), 1);
        p.frame(0.2, None, &[]);
        assert_eq!(p.down(), 0);
    }

    #[test]
    fn a_landing_that_spreads_further_is_louder() {
        let mut p = playing();
        let mut hit = |id: u64, t: f64, peak: f32| {
            p.frame(t, None, &[at(id, 0.3, 0.2, 0.1)]);
            p.frame(t + 0.006, None, &[at(id, 0.3, 0.2, peak)]);
            p.frame(t + 0.02, None, &[]);
            p.take_hits()[0].vel
        };
        hit(1, 0.0, 0.2);
        hit(2, 1.0, 1.0);
        let soft = hit(3, 2.0, 0.3);
        let hard = hit(4, 3.0, 0.9);
        assert!(soft < hard, "{soft} {hard}");
        assert!(hit(5, 4.0, 0.05) == 19, "below the range is the softest");
    }

    #[test]
    fn a_finger_lifted_before_its_window_ends_still_hits_and_the_pad_s_place_is_kept() {
        let mut p = playing();
        p.layout = Layout::Three;
        p.pitches = vec![Some(36), Some(38), Some(42)];
        p.frame(0.0, None, &[at(1, 0.5, 0.9, 0.3)]);
        p.frame(0.004, None, &[]);
        assert_eq!(p.take_hits(), [Hit { pad: 1, pitch: Some(38), vel: 102 }]);
    }

    #[test]
    fn two_trackpads_fingers_are_kept_apart() {
        let mut p = playing();
        let a = |n: u64| n | (1 << 32);
        let b = |n: u64| n | (2 << 32);
        p.frame(0.0, Some(1), &[at(a(1), 0.1, 0.1, 0.3)]);
        p.frame(0.0, Some(2), &[at(b(1), 0.9, 0.9, 0.3)]);
        assert_eq!(p.down(), 2);
        // The second trackpad's frame lifts only its own fingers.
        p.frame(0.02, Some(2), &[]);
        assert_eq!(p.down(), 1);
        // The lifted one hits as it lifts; the other once its window has closed.
        let pads: Vec<usize> = p.take_hits().iter().map(|h| h.pad).collect();
        assert_eq!(pads, [7, 0]);
    }

    #[test]
    fn nothing_hits_while_it_does_not_play() {
        let mut p = Pads { playing: false, ..playing() };
        p.frame(0.0, None, &[at(1, 0.1, 0.1, 0.4)]);
        p.frame(0.05, None, &[at(1, 0.1, 0.1, 0.4)]);
        assert!(p.take_hits().is_empty());
        assert_eq!(p.down(), 0);
        assert!(!p.busy());
    }

    #[test]
    fn a_layout_counts_its_pads_from_the_near_left() {
        assert_eq!(Layout::TwoByFour.at(0.0, 0.0), 0);
        assert_eq!(Layout::TwoByFour.at(0.99, 0.0), 3);
        assert_eq!(Layout::TwoByFour.at(0.0, 0.99), 4);
        assert_eq!(Layout::ThreeByFour.at(0.6, 0.5), 6);
        assert_eq!(Layout::Three.at(0.5, 0.99), 1);
        for l in Layout::ALL {
            assert_eq!(l.defaults().len(), l.pads(), "{l:?}");
            assert_eq!(Layout::from_key(l.key()), Some(l));
        }
    }
}
