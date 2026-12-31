//! The Handpan: a steel shell with a circle of tuned fields round a low one, played with the
//! fingers and modelled from its parts, with no recordings.
//!
//! Each field has three tuned modes, the note, its octave and the twelfth, and a few untuned ones
//! above them that die at once. A finger is a soft mass thrown at a place on the field: it stays
//! for a few milliseconds, shorter the harder it comes, and where it lands decides how much of
//! each mode it wakes (the octave and the twelfth have a line through the middle where nothing
//! moves). Two things then make it a handpan and not a bell:
//!
//! - A field is a shallow dome, stiffer one way than the other, so its force has a part that goes
//!   with the square of its motion. That feeds the octave and the twelfth from the note while it
//!   rings, more the harder it is struck, and sounds the faint lines above them.
//! - All fields share one shell. A blow on one is felt by all, and a mode that another field has
//!   too (the octave of A3 is the note A4) trades its motion with it.
//!
//! Below the fields are the shell's own modes and the air in it, which the hole in its underside
//! tunes. How loud, how long and how far apart these are was measured on the FreePats project's
//! recordings of a Hang (CC0); no recording is part of Moody.
//!
//! Every key from F2 up plays a field, also one that is not in the scale: the scale says which
//! others are there to ring along.

use super::reverb::Space;
use super::{Fx, ParamDesc, Unit};
use crate::midi::MidiEvent;
use std::f64::consts::{PI, TAU};

pub const TOUCH: u32 = 0;
pub const PLACE: u32 = 1;
pub const VARIATION: u32 = 2;
pub const SCALE: u32 = 3;
pub const DING: u32 = 4;
pub const RING: u32 = 5;
pub const BLOOM: u32 = 6;
pub const SYMPATHETIC: u32 = 7;
pub const MUTE: u32 = 8;
pub const ROOM: u32 = 9;
pub const LEVEL: u32 = 10;
pub const STROKE: u32 = 11;

/// The other fields' distance from the lowest, the ding, in semitones.
const SCALES: [(&str, &[u8]); 6] = [
    ("Kurd", &[0, 7, 8, 10, 12, 14, 15, 17, 19]),
    ("Celtic minor", &[0, 7, 10, 12, 14, 15, 17, 19, 22]),
    ("Hijaz", &[0, 7, 8, 11, 12, 14, 15, 17, 19]),
    ("Pygmy", &[0, 2, 3, 7, 10, 12, 14, 15, 19]),
    ("Major", &[0, 5, 7, 9, 11, 12, 14, 16, 19]),
    ("High minor", &[0, 5, 7, 8, 10, 12, 13, 15, 17]),
];
const SCALE_NAMES: [&str; 6] = {
    let mut names = [""; 6];
    let mut i = 0;
    while i < 6 {
        names[i] = SCALES[i].0;
        i += 1;
    }
    names
};

/// What of the hand comes down, in the order of `STROKES`.
struct Stroke {
    name: &'static str,
    /// Its mass over the field's, and how long it stays beside a fingertip.
    mass: f64,
    contact: f64,
    /// The bone's tick, and how much of the blow the shell's low modes take.
    tick: f64,
    low: f64,
}
/// Mixed takes one of the others for each blow, as a player does: the thumb mostly low down.
const MIXED: usize = 0;
const FINGER: usize = 1;
const THUMB: usize = 2;
const STROKES: [Stroke; 4] = [
    Stroke { name: "Mixed", mass: 0.0, contact: 1.0, tick: 0.0, low: 1.0 },
    Stroke { name: "Fingertip", mass: 0.33, contact: 1.0, tick: 1.0, low: 1.0 },
    Stroke { name: "Thumb", mass: 0.48, contact: 1.3, tick: 0.6, low: 1.6 },
    Stroke { name: "Palm", mass: 0.9, contact: 3.4, tick: 0.12, low: 4.0 },
];
const STROKE_NAMES: [&str; 4] = [STROKES[0].name, STROKES[1].name, STROKES[2].name, STROKES[3].name];

pub const PARAMS: &[ParamDesc] = &[
    ParamDesc::new(STROKE, "stroke", "Stroke", 0.0, 3.0, 0.0, Unit::Choice(&STROKE_NAMES)).in_group("Hand"),
    ParamDesc::new(TOUCH, "touch", "Touch", 0.0, 100.0, 50.0, Unit::Percent).in_group("Hand"),
    ParamDesc::new(PLACE, "place", "Place", 0.0, 100.0, 45.0, Unit::Percent).in_group("Hand"),
    ParamDesc::new(VARIATION, "variation", "Variation", 0.0, 200.0, 100.0, Unit::Percent).in_group("Hand"),
    ParamDesc::new(MUTE, "mute", "Mute on release", 0.0, 1.0, 0.0, Unit::Toggle).in_group("Hand"),
    ParamDesc::new(SCALE, "scale", "Scale", 0.0, 5.0, 0.0, Unit::Choice(&SCALE_NAMES)).in_group("Shell"),
    ParamDesc::new(DING, "ding", "Lowest note", 41.0, 64.0, 50.0, Unit::Note).in_group("Shell"),
    ParamDesc::new(RING, "ring", "Ring", 25.0, 400.0, 100.0, Unit::Percent).in_group("Shell"),
    ParamDesc::new(BLOOM, "bloom", "Bloom", 0.0, 200.0, 100.0, Unit::Percent).in_group("Shell"),
    ParamDesc::new(SYMPATHETIC, "sympathetic", "Sympathetic", 0.0, 200.0, 100.0, Unit::Percent).in_group("Shell"),
    ParamDesc::new(ROOM, "room", "Room", 0.0, 100.0, 30.0, Unit::Percent).in_group("Room"),
    ParamDesc::new(LEVEL, "level", "Level", -24.0, 12.0, 0.0, Unit::Db).in_group("Room"),
];

/// The hole in the underside (the "gu"), a knock on the shell between the fields, a slap on its rim.
pub const GU: u8 = 36;
pub const KNOCK: u8 = 38;
pub const SLAP: u8 = 40;
const LOWEST: u8 = 41;
const HIGHEST: u8 = 96;
const FIELDS: usize = (HIGHEST - LOWEST + 1) as usize;

/// Modes of a field: the note, the octave, the twelfth and `UPPER` untuned ones.
const TUNED: usize = 3;
const UPPER: usize = 5;
const MODES: usize = TUNED + UPPER;
/// The shell's own: a few low ones and the bright ones a knock is made of.
const LOW: usize = 9;
const BRIGHT: usize = 64;
const BODY: usize = LOW + BRIGHT;
/// Blows on the shell that can still be under way at once.
const KNOCKS: usize = 8;

/// The low modes, as measured under every note of the recorded instrument: Hz, dB a second it
/// loses, how much of a blow it takes. The first is the air in the shell.
const SHELL: [(f64, f64, f64); LOW] = [
    (92.0, 70.0, 0.0015),
    (142.8, 80.0, 0.0008),
    (214.5, 40.0, 0.004),
    (313.0, 45.0, 0.005),
    (501.5, 35.0, 0.020),
    (612.0, 50.0, 0.008),
    (796.0, 60.0, 0.016),
    (826.0, 45.0, 0.016),
    (1190.0, 90.0, 0.016),
];
/// Where the upper modes of a field lie, times its note, before each field's own scatter.
const UPPER_RATIO: [f64; UPPER] = [4.35, 5.3, 6.4, 7.8, 9.5];
/// dB a second the tuned modes lose at middle C with Ring at 100 %.
const FADE: [f64; TUNED] = [22.0, 21.0, 22.0];
/// From about this pitch up the steel gives its sound away faster, up to four times.
const LOSS_HZ: f64 = 1_100.0;

/// Seconds a finger stays at full speed on something that does not give, softest to hardest Touch.
const CONTACT: [f64; 2] = [0.0025, 0.0005];
/// Seconds the bone takes to turn back, and how hard its tick is at Touch 50 %.
const BONE: f64 = 0.00013;
const TICK: f64 = 0.8;
const SKIN: f64 = 0.045;
/// How much of the blow the felt-like flesh swallows.
const FLESH: f64 = 0.5;
/// The square and the cubic part of a field's stiffness.
const SQUARE: f64 = 0.020;
const CUBE: f64 = 0.012;
/// Beyond this the square part is held: it has no floor of its own.
const MOST_BEND: f64 = 1.5;
/// How much of a blow on one field reaches a neighbour, and how strongly the shell ties
/// modes of the same pitch.
const SHARED: f64 = 0.05;
const TIE: f64 = 0.0009;
/// dB a second a hand laid on a field takes.
const HAND: f64 = 260.0;
const TRIM_DB: f64 = -11.0;
/// Motion under this is none.
const STILL: f64 = 1e-7;
/// How the speed of a blow goes with the velocity, and the most a tick is of its usual.
const FORCE: f64 = 1.6;
const MOST_TICK: f64 = 8.0;
/// How often the levels are looked at, frames.
const LOOK: usize = 64;

/// In double: a mode's loss in one sample is too small for less.
fn gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// A number from −1 to 1 that is always the same for the same two.
fn scatter(a: u32, b: u32) -> f64 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ 0x2545_F491;
    for _ in 0..2 {
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
    }
    h as f64 / u32::MAX as f64 * 2.0 - 1.0
}

/// A factor of up to `db` either way, always the same for the same two.
fn db_scatter(a: u32, b: u32, db: f64) -> f64 {
    gain(db * scatter(a, b))
}

/// One mode, turning: `x` its place and `v` its speed, both in units of speed, so that a blow
/// moves every mode alike whatever its pitch.
#[derive(Clone, Copy, Default)]
struct Mode {
    x: f64,
    v: f64,
    hz: f64,
    /// dB a second.
    fade: f64,
    cos: f64,
    sin: f64,
    left: f64,
    right: f64,
}

impl Mode {
    fn new(hz: f64, fade: f64, level: f64, pan: f64) -> Self {
        let (left, right) = (level * (1.0 + pan), level * (1.0 - pan));
        Self { hz, fade, left, right, ..Self::default() }
    }

    /// `faster` more dB a second than its own; a mode too high for the rate stands still.
    fn tune(&mut self, rate: f64, ring: f64, faster: f64) {
        let turn = TAU * self.hz / rate;
        let keep = if self.hz < 0.45 * rate { gain(-(self.fade / ring + faster) / rate) } else { 0.0 };
        (self.sin, self.cos) = (turn.sin() * keep, turn.cos() * keep);
    }

    #[inline]
    fn step(&mut self, push: f64) {
        let v = self.v + push;
        (self.x, self.v) = (self.x * self.cos + v * self.sin, v * self.cos - self.x * self.sin);
    }
}

/// A finger on its way into a field and out of it.
#[derive(Clone, Copy, Default)]
struct Finger {
    on: bool,
    /// Into the metal, and how fast, in the modes' units of speed (the place times seconds).
    x: f64,
    v: f64,
    stiff: f64,
    mass: f64,
    /// How much of the blow the shell's low modes take.
    low: f64,
    /// How much of each mode the place wakes.
    at: [f64; MODES],
}

#[derive(Clone, Copy, Default)]
struct Field {
    modes: [Mode; MODES],
    /// Where on the field's own axes the hand tends to land, a turn.
    angle: f64,
    /// Where the field lies on the shell.
    place: [f64; 2],
    finger: Finger,
    in_scale: bool,
    ringing: bool,
    held: bool,
    muted: bool,
}

impl Field {
    fn new(key: u8) -> Self {
        let k = key as u32;
        let hz = 440.0 * 2f64.powf((key as f64 - 69.0) / 12.0);
        // Small fields lose their sound a little faster.
        let faster = 2f64.powf((key as f64 - 60.0) / 80.0);
        let lost = |hz: f64| {
            let over = (hz / LOSS_HZ).powi(4);
            1.0 + over / (1.0 + over / 4.0)
        };
        let mut modes = [Mode::default(); MODES];
        // The smallest fields cannot be hammered to a whole twelfth.
        let top = ((key as f64 - 76.0) / 12.0).clamp(0.0, 1.0);
        let ratio = [1.0, 2.0, 3.0 - 0.5 * top];
        let up = gain(3.0 * ((key as f64 - 64.0) / 12.0).max(0.0));
        let level = [up, 0.62 * up, 1.55 * up];
        for n in 0..TUNED {
            let off = if n == 0 { 0.0 } else { 2.5 * scatter(k, n as u32) };
            let hz = hz * ratio[n] * 2f64.powf(off / 1200.0);
            let fade = FADE[n] * faster * lost(hz) * (1.0 + 0.15 * scatter(k, 10 + n as u32));
            // The octave and the twelfth swing in two halves that sound to opposite sides.
            let pan = if n == 0 { 0.0 } else { 0.35 * scatter(k, 20 + n as u32) };
            modes[n] = Mode::new(hz, fade, level[n] * gain(2.0 * scatter(k, 30 + n as u32)), pan);
        }
        for n in 0..UPPER {
            let i = 40 + n as u32;
            let hz = hz * UPPER_RATIO[n] * (1.0 + 0.06 * scatter(k, i));
            let fade = FADE[0] * lost(hz) * (1.0 + 0.3 * n as f64) * (1.0 + 0.3 * scatter(k, i + 10));
            modes[TUNED + n] = Mode::new(hz, fade, 1.0, 0.5 * scatter(k, i + 20));
        }
        Self { modes, angle: 0.125 + 0.05 * scatter(k, 80), ..Self::default() }
    }

    /// How much of each mode a finger wakes that lands `out` (0 the middle, 1 the edge) from the
    /// middle, at `turn` round it. The note is most in the middle; the octave has its still line
    /// along one axis, the twelfth along the other.
    fn shape(&self, out: f64, turn: f64) -> [f64; MODES] {
        let out = out.clamp(0.0, 0.95);
        let dome = (1.0 - out * out) * (1.0 - 0.5 * out * out);
        let (s, c) = (TAU * turn).sin_cos();
        let slope = 2.4 * out * (1.0 - out * out);
        let mut at = [0.0; MODES];
        at[0] = dome;
        at[1] = slope * c;
        at[2] = slope * s;
        for n in 0..UPPER {
            // Two or more still lines: some of it anywhere but the middle.
            let lines = 2.0 + n as f64;
            at[TUNED + n] = 0.5 * (PI * out * lines * 0.5 + 0.7 * n as f64).cos() * (0.6 + 0.4 * (TAU * turn * lines).cos());
        }
        at
    }
}

pub struct Handpan {
    values: [f64; PARAMS.len()],
    rate: f64,
    fields: Vec<Field>,
    body: [Mode; BODY],
    body_takes: [f64; BODY],
    /// How much of each bright mode a blow at each place wakes: each has a colour of its own.
    colour: Vec<[f64; BRIGHT]>,
    /// Hands on the shell itself, and the tick of the bone behind a fingertip.
    knocks: [Option<Knock>; KNOCKS],
    bright: bool,
    hiss: u32,
    hiss_low: f64,
    /// Skin rubbing on the steel as a blow lands: how loud now, and what it keeps from frame to frame.
    skin: f64,
    skin_keep: f64,
    blows: u32,
    pedal: bool,
    /// The shell's motion a moment ago, which ties the fields.
    shared: f64,
    awake: bool,
    look: usize,
    gain: f64,
    space: Space,
    quiet: usize,
    events: Vec<MidiEvent>,
}

/// A hand on the shell: a half sine of force, `takes` how much of the low and the bright modes.
#[derive(Clone, Copy)]
struct Knock {
    /// The place on the shell: a field, or past them.
    from: usize,
    /// Another place's colour, mixed in: no two blows wake the shell alike.
    also: usize,
    /// Frames until it comes down.
    wait: usize,
    at: usize,
    frames: usize,
    force: f64,
    low: f64,
    air: f64,
    bright: f64,
}

impl Default for Handpan {
    fn default() -> Self {
        let mut values = [0.0; PARAMS.len()];
        for d in PARAMS {
            values[d.id as usize] = d.default;
        }
        let mut pan = Self {
            values,
            rate: 48_000.0,
            fields: (LOWEST..=HIGHEST).map(Field::new).collect(),
            body: [Mode::default(); BODY],
            body_takes: [0.0; BODY],
            colour: (0..FIELDS + 5).map(|p| std::array::from_fn(|n| 1.5 * scatter(300 + p as u32, n as u32))).collect(),
            knocks: [None; KNOCKS],
            bright: false,
            hiss: 1,
            hiss_low: 0.0,
            skin: 0.0,
            skin_keep: 0.0,
            blows: 0,
            pedal: false,
            shared: 0.0,
            awake: false,
            look: 0,
            gain: 1.0,
            space: Space::new(38.0, 1.1, 45.0, 9.0, 120.0, 7_500.0),
            quiet: usize::MAX,
            events: Vec::with_capacity(crate::midi::MOST_EVENTS),
        };
        for (n, (hz, fade, takes)) in SHELL.into_iter().enumerate() {
            pan.body[n] = Mode::new(hz, fade, 1.0, 0.3 * scatter(7, n as u32));
            pan.body_takes[n] = takes;
        }
        for n in 0..BRIGHT {
            let along = n as f64 / (BRIGHT - 1) as f64;
            let hz = 1_250.0 * 8f64.powf(along) * (1.0 + 0.03 * scatter(8, n as u32));
            let fade = (110.0 + 420.0 * along * along) * (1.0 + 0.35 * scatter(11, n as u32));
            pan.body[LOW + n] = Mode::new(hz, fade, 1.0, 0.6 * scatter(9, n as u32));
            // Most of a shell's wash lies between 2 and 4 kHz.
            let hill = (-((hz / 2_800.0).log2() / 1.5).powi(2)).exp();
            pan.body_takes[LOW + n] = 0.0045 * (0.15 + hill) * (hz / 2_800.0).max(1.0).powf(0.5) * db_scatter(10, n as u32, 7.0);
        }
        pan
    }
}

impl Handpan {
    fn value(&self, id: u32) -> f64 {
        self.values[id as usize]
    }

    fn tune(&mut self) {
        let ring = self.value(RING) / 100.0;
        for f in &mut self.fields {
            let hand = if f.muted { HAND } else { 0.0 };
            for m in &mut f.modes {
                m.tune(self.rate, ring, hand);
            }
        }
        // The air and the shell are held by the knees whatever the steel does.
        for m in &mut self.body {
            m.tune(self.rate, ring.sqrt(), 0.0);
        }
    }

    /// Lays the fields out as on the instrument: the lowest in the middle, the others up from the
    /// player, left and right by turns.
    fn lay_out(&mut self) {
        let ding = self.value(DING).round() as i32;
        let steps = SCALES[(self.value(SCALE).round() as usize).min(SCALES.len() - 1)].1;
        let last = (steps.len() - 1) as f64;
        for (n, f) in self.fields.iter_mut().enumerate() {
            let above = LOWEST as i32 + n as i32 - ding;
            let rank = steps.iter().take_while(|s| (**s as i32) < above).count();
            f.in_scale = steps.iter().any(|s| *s as i32 == above);
            f.place = if above <= 0 {
                [0.0, 0.0]
            } else {
                let side = if rank % 2 == 1 { -1.0 } else { 1.0 };
                let round = side * PI * (1.0 - (rank as f64 - 0.5).min(last) / (last + 0.6));
                [round.sin(), round.cos()]
            };
        }
    }

    fn mute(&mut self, n: usize, on: bool) {
        let ring = self.value(RING) / 100.0;
        let f = &mut self.fields[n];
        if f.muted != on {
            f.muted = on;
            for m in &mut f.modes {
                m.tune(self.rate, ring, if on { HAND } else { 0.0 });
            }
        }
    }

    /// A number from −1 to 1, the next blow's.
    fn chance(&self, n: u32) -> f64 {
        scatter(self.blows, 100 + n) * self.value(VARIATION) / 100.0
    }

    /// As `chance`, up to 2 either way and mostly near 0.
    fn whim(&self, n: u32) -> f64 {
        self.chance(n) + self.chance(n + 50)
    }

    fn note_on(&mut self, key: u8, velocity: u8) {
        self.blows = self.blows.wrapping_add(1);
        self.awake = true;
        let speed = (velocity as f64 / 127.0).powf(FORCE) * gain(1.8 * self.whim(0));
        let touch = self.value(TOUCH) / 100.0;
        if let GU | KNOCK | SLAP = key {
            let (low, air, bright, secs) = match key {
                GU => (1.5, 100.0, 0.02, 0.009),
                KNOCK => (5.0, 5.0, 8.0, 0.0022),
                _ => (2.0, 1.0, 12.0, 0.0007),
            };
            let frames = (secs * (0.7 + 0.6 * (1.0 - touch)) * self.rate).max(2.0) as usize;
            self.knock(Knock {
                from: FIELDS + (key - GU) as usize,
                also: self.blows as usize % FIELDS,
                wait: 0,
                at: 0,
                frames,
                force: speed * 1.6 / frames as f64,
                low,
                air,
                bright,
            });
            return;
        }
        if !(LOWEST..=HIGHEST).contains(&key) {
            return;
        }
        let n = (key - LOWEST) as usize;
        self.mute(n, false);
        // A blow lands harder or softer than the last: a fingertip straight down or its pad laid
        // on, more or less bone behind it. What is short is bright, and ticks louder.
        let firm = self.whim(3);
        let stroke = match self.value(STROKE).round() as usize {
            MIXED => {
                let low = (key as f64 - self.value(DING) - 9.0) / 12.0;
                if scatter(self.blows, 90) > low.clamp(-0.4, 0.7) { THUMB } else { FINGER }
            }
            one => one.min(STROKES.len() - 1),
        };
        let stroke = &STROKES[stroke];
        let contact = CONTACT[0] * (CONTACT[1] / CONTACT[0]).powf(touch) * stroke.contact * 2f64.powf(-0.2 * firm);
        let out = self.value(PLACE) / 100.0 + 0.11 * self.whim(1);
        let turn = self.fields[n].angle + 0.035 * self.whim(2);
        // The bone behind the flesh: a tick that only a firm blow has, felt by the shell's bright modes.
        let secs = BONE * (1.6 - touch) * stroke.contact.sqrt() * 2f64.powf(-0.3 * firm - 0.3 * self.whim(4));
        let frames = (secs * self.rate).max(2.0) as usize;
        let ticks = stroke.tick * 4f64.powf(touch - 0.5) * gain(4.5 * firm + 2.5 * self.whim(5));
        let force = TICK * ticks.min(MOST_TICK) * speed.powf(1.7) * 1.6 / frames as f64;
        let also = (self.blows as usize * 7 + n) % (FIELDS + 5);
        let tick = Knock { from: n, also, wait: 0, at: 0, frames, force, low: 0.0, air: 0.0, bright: 1.0 };
        self.knock(tick);
        self.skin += SKIN * ticks.min(MOST_TICK) * speed.powf(1.7) * gain(4.0 * self.whim(7));
        self.skin_keep = (-1.0 / (0.0022 * 2f64.powf(0.8 * self.whim(8)) * self.rate)).exp();
        // Now and then the skin or another finger comes down a moment later.
        let late = scatter(self.blows, 91);
        if late > 0.3 && self.value(VARIATION) > 0.0 {
            let wait = (0.004 + 0.016 * (late - 0.3)) * self.rate;
            let force = force * 0.8 * gain(5.0 * self.chance(6)) * (self.value(VARIATION) / 100.0).min(1.0);
            self.knock(Knock { wait: wait as usize, force, also: also / 2, frames: frames * 2, ..tick });
        }
        let f = &mut self.fields[n];
        f.held = true;
        f.ringing = true;
        // A spring that goes with the power 1.5 holds a mass for 2.94 times its deepest place over
        // its speed: from that, how stiff the finger is for the time it should stay.
        let deepest = contact / 2.94;
        f.finger = Finger {
            on: true,
            x: 0.0,
            v: speed,
            stiff: 1.25 / deepest.powf(2.5),
            mass: stroke.mass,
            low: stroke.low,
            at: f.shape(out, turn),
        };
    }

    fn knock(&mut self, knock: Knock) {
        let free = self.knocks.iter().position(Option::is_none).unwrap_or(self.blows as usize % KNOCKS);
        self.knocks[free] = Some(knock);
        self.bright = true;
    }

    fn note_off(&mut self, key: u8) {
        if !(LOWEST..=HIGHEST).contains(&key) {
            return;
        }
        let n = (key - LOWEST) as usize;
        self.fields[n].held = false;
        if self.value(MUTE) >= 0.5 && !self.pedal {
            self.mute(n, true);
        }
    }

    fn midi(&mut self, [status, a, b]: [u8; 3]) {
        match (status & 0xF0, a) {
            (0x90, key) if b > 0 => self.note_on(key, b),
            (0x80 | 0x90, key) => self.note_off(key),
            (0xB0, 64) => {
                self.pedal = b >= 64;
                if !self.pedal && self.value(MUTE) >= 0.5 {
                    for n in 0..FIELDS {
                        if self.fields[n].ringing && !self.fields[n].held {
                            self.mute(n, true);
                        }
                    }
                }
            }
            (0xB0, 120) => self.still(),
            _ => {}
        }
    }

    /// Everything at rest at once.
    fn still(&mut self) {
        for n in 0..FIELDS {
            self.mute(n, false);
            let f = &mut self.fields[n];
            (f.finger.on, f.ringing, f.held) = (false, false, false);
            f.modes.iter_mut().for_each(|m| (m.x, m.v) = (0.0, 0.0));
        }
        self.body.iter_mut().for_each(|m| (m.x, m.v) = (0.0, 0.0));
        self.knocks = [None; KNOCKS];
        self.bright = false;
        self.shared = 0.0;
        self.skin = 0.0;
        self.awake = false;
    }

    /// Which fields still move, and whether anything does.
    fn look(&mut self) {
        let loud = |m: &Mode| m.x.abs() + m.v.abs() > STILL;
        let knocked = self.knocks.iter().any(Option::is_some) || self.fields.iter().any(|f| f.finger.on);
        self.bright = knocked || self.body[LOW..].iter().any(loud);
        let mut any = self.bright || self.body[..LOW].iter().any(loud);
        for f in &mut self.fields {
            f.ringing = f.finger.on || f.modes.iter().any(loud);
            any |= f.ringing;
        }
        // Once a muted field is at rest the hand is off it, and it rings along again.
        for n in 0..FIELDS {
            if self.fields[n].muted && !self.fields[n].ringing {
                self.mute(n, false);
            }
        }
        if !any {
            self.still();
        }
    }

    fn render(&mut self, l: &mut [f32], r: &mut [f32]) {
        let dt = 1.0 / self.rate;
        let bloom = self.value(BLOOM) / 100.0;
        let ties = self.value(SYMPATHETIC) / 100.0;
        let target = gain(self.value(LEVEL) + TRIM_DB);
        let glide = 1.0 - (-dt / 0.02f64).exp();
        let wet = 0.5 * (self.value(ROOM) / 100.0) as f32;
        for (l, r) in l.iter_mut().zip(r.iter_mut()) {
            self.gain += (target - self.gain) * glide;
            let (mut a, mut b) = (0.0, 0.0);
            if self.awake {
                if self.look == 0 {
                    self.look();
                }
                self.look = (self.look + 1) % LOOK;
                (a, b) = self.step(dt, bloom, ties);
            }
            let (a, b) = ((a * self.gain) as f32, (b * self.gain) as f32);
            self.quiet = if self.awake { 0 } else { self.quiet.saturating_add(1) };
            // The room is let go of once its own tail is over.
            let (c, d) = if self.quiet < (3.0 * self.rate) as usize { self.space.tick(a, b) } else { (0.0, 0.0) };
            *l = a + wet * c;
            *r = b + wet * d;
        }
    }

    #[inline]
    fn step(&mut self, dt: f64, bloom: f64, ties: f64) -> (f64, f64) {
        // The fingers first: what they push with goes to their own field and, less, to all.
        let mut blow = 0.0;
        let mut deep_blow = 0.0;
        let mut from = [0.0, 0.0];
        let mut pushes = [(usize::MAX, 0.0); 12];
        let mut count = 0;
        for (n, f) in self.fields.iter_mut().enumerate().filter(|(_, f)| f.finger.on) {
            let (mut x, mut v) = (0.0, 0.0);
            for (m, at) in f.modes.iter().zip(&f.finger.at) {
                x += at * m.x / (TAU * m.hz);
                v += at * m.v;
            }
            let (deep, closing) = (f.finger.x - x, f.finger.v - v);
            let mut force = 0.0;
            if deep > 0.0 {
                force = (f.finger.stiff * deep * deep.sqrt() * (1.0 + FLESH * closing)).max(0.0);
            } else if closing < 0.0 {
                f.finger.on = false;
            }
            f.finger.v -= force * dt;
            f.finger.x += f.finger.v * dt;
            let push = force * dt * f.finger.mass;
            if count < pushes.len() {
                pushes[count] = (n, push);
                count += 1;
                blow += push;
                deep_blow += push * f.finger.low;
                from[0] += push * f.place[0];
                from[1] += push * f.place[1];
            }
        }
        let (mut a, mut b) = (0.0, 0.0);
        let mut shared = 0.0;
        let tie = TIE * ties * self.shared;
        let reach = SHARED * ties;
        for (n, f) in self.fields.iter_mut().enumerate().filter(|(_, f)| f.in_scale || f.ringing) {
            let mine = pushes[..count].iter().find(|p| p.0 == n).map_or(0.0, |p| p.1);
            // The dome's pull, the same on every mode by how much it bends the dome.
            let [note, octave, twelfth] = [f.modes[0].x, f.modes[1].x, f.modes[2].x];
            let bend = (note + 0.8 * octave + 0.8 * twelfth).clamp(-MOST_BEND, MOST_BEND);
            let turn = TAU * f.modes[0].hz * dt;
            let pull = -turn * bloom * (SQUARE * bend * bend + CUBE * bend * bend * bend);
            // Near fields feel more of a blow than far ones, and not all from the same side.
            let near = 0.75 * (blow - mine) + 0.45 * (from[0] * f.place[0] + from[1] * f.place[1] - mine);
            for (i, m) in f.modes.iter_mut().enumerate() {
                let mut push = mine * f.finger.at[i] + reach * near * if i % 2 == 0 { 1.0 } else { -0.8 };
                if i < TUNED {
                    push += pull * if i == 0 { 1.0 } else { 0.8 } + tie * TAU * m.hz * dt;
                    shared += m.x;
                } else {
                    push += 0.5 * pull;
                }
                m.step(push);
                a += m.left * m.v;
                b += m.right * m.v;
            }
        }
        self.shared = shared;
        // The shell: what comes through a field, and a hand on the shell itself.
        let (mut low, mut air, mut bright) = (deep_blow, deep_blow, 0.0);
        let bright_modes = &mut self.body[LOW..];
        for slot in &mut self.knocks {
            let Some(k) = slot else { continue };
            if k.wait > 0 {
                k.wait -= 1;
                continue;
            }
            let push = k.force * (PI * k.at as f64 / k.frames as f64).sin();
            low += push * k.low;
            air += push * k.air;
            bright += push * k.bright;
            let colours = self.colour[k.from].iter().zip(&self.colour[k.also]);
            for ((m, takes), (own, other)) in bright_modes.iter_mut().zip(&self.body_takes[LOW..]).zip(colours) {
                m.v += 4.0 * push * k.bright * takes * 0.7 * (own + other);
            }
            k.at += 1;
            if k.at > k.frames {
                *slot = None;
            }
        }
        let body = if self.bright { BODY } else { LOW };
        for (n, (m, takes)) in self.body[..body].iter_mut().zip(&self.body_takes).enumerate() {
            let push = if n == 0 {
                air
            } else if n < LOW {
                low
            } else {
                0.0
            };
            m.step(push * takes * if n % 3 == 1 { -4.0 } else { 4.0 });
            a += m.left * m.v;
            b += m.right * m.v;
        }
        // Skin on steel: a breath of noise as long as the push lasts.
        self.hiss = self.hiss.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let white = self.hiss as f64 / u32::MAX as f64 * 2.0 - 1.0;
        self.hiss_low += (white - self.hiss_low) * 0.35;
        self.skin *= self.skin_keep;
        let skin = self.hiss_low * (blow + 0.05 * bright) * 0.6 + (white - 0.7 * self.hiss_low) * self.skin;
        (a + skin, b + skin)
    }
}

impl Fx for Handpan {
    fn prepare(&mut self, rate: f64, _max_block: usize) {
        self.rate = rate;
        self.space.prepare(rate);
        self.tune();
        self.lay_out();
        self.reset();
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        let mut at = 0usize;
        let events = std::mem::take(&mut self.events);
        for ev in &events {
            let frame = (ev.frame as usize).clamp(at, n);
            self.render(&mut l[at..frame], &mut r[at..frame]);
            at = frame;
            self.midi(ev.bytes);
        }
        self.render(&mut l[at..], &mut r[at..]);
        self.events = events;
        self.events.clear();
    }

    fn tail(&self) -> f64 {
        // From full level to −70 dB, and the room after it.
        70.0 / FADE[1] * self.value(RING) / 100.0 + 1.5
    }

    fn reset(&mut self) {
        self.still();
        self.events.clear();
        self.space.reset();
        self.pedal = false;
        (self.hiss, self.hiss_low, self.blows, self.look) = (1, 0.0, 0, 0);
        self.quiet = usize::MAX;
        self.gain = gain(self.value(LEVEL) + TRIM_DB);
    }

    fn set_param(&mut self, id: u32, value: f64) {
        let Some(v) = self.values.get_mut(id as usize) else { return };
        if *v == value {
            return;
        }
        *v = value;
        match id {
            RING => self.tune(),
            SCALE | DING => self.lay_out(),
            MUTE if value < 0.5 => (0..FIELDS).for_each(|n| self.mute(n, false)),
            _ => {}
        }
    }

    fn takes_notes(&self) -> bool {
        true
    }

    fn notes(&mut self, events: &[MidiEvent], from: u32) {
        self.events.clear();
        for ev in events.iter().filter(|e| e.frame >= from) {
            if self.events.len() < crate::midi::MOST_EVENTS {
                self.events.push(MidiEvent { frame: ev.frame - from, bytes: ev.bytes });
            }
        }
    }
}
