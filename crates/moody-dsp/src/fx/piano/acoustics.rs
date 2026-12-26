use super::model::{Config, Room};
use super::wood::Scatter;
use std::f64::consts::{PI, TAU};

/// A peak-normalised resonant band of the spruce plate.
struct Band {
    b: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
    side: f64,
}
impl Band {
    fn new(hz: f64, q: f64, gain: f64, side: f64, fs: f64) -> Self {
        let (s, c) = (TAU * hz / fs).sin_cos();
        let alpha = s / (2. * q);
        Self { b: gain * alpha / (1. + alpha), a1: 2. * c / (1. + alpha), a2: (alpha - 1.) / (1. + alpha), z1: 0., z2: 0., side }
    }
    fn clear(&mut self) {
        self.z1 = 0.;
        self.z2 = 0.;
    }
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b * x + self.z1;
        self.z1 = self.a1 * y + self.z2;
        self.z2 = self.a2 * y - self.b * x;
        y
    }
}
/// The bridge's own mobility: the plate's modes and the rear duplex, driven by the strings' force and read
/// back into them, so the board keeps exciting open wires after a strike. From the other model's v4.
pub(super) struct Bridge {
    modes: Vec<Band>,
    duplex: Vec<Band>,
    pub radiation: [f64; 2],
}
impl Bridge {
    pub fn new(cfg: &Config) -> Self {
        let fs = cfg.sample_rate as f64;
        let mut modes = Board::new(cfg).modes;
        for b in &mut modes {
            b.b *= 0.42;
        }
        let duplex = (55..=88)
            .map(|k| {
                let f = cfg.a4 * 2f64.powf((k as f64 - 69.) / 12.);
                let ratio = 5.1 - 0.051 * (k - 55) as f64 + 0.065 * (k as f64 * 1.93).cos();
                Band::new(f * ratio, 170., 0.17, if k % 2 == 0 { 1. } else { -1. }, fs)
            })
            .collect();
        Self { modes, duplex, radiation: [0.; 2] }
    }
    pub fn clear(&mut self) {
        self.modes.iter_mut().chain(&mut self.duplex).for_each(Band::clear);
        self.radiation = [0.; 2];
    }
    /// The force the strings feel back for `force` from them.
    pub fn step(&mut self, force: f64) -> f64 {
        let (mut velocity, mut edge) = (0., 0.);
        for b in self.modes.iter_mut().chain(&mut self.duplex) {
            let v = b.run(force);
            velocity += v;
            edge += v * b.side;
        }
        self.radiation = [0.13 * (velocity + edge), 0.13 * (velocity - edge)];
        0.70 * force + 0.60 * velocity
    }
}
struct Board {
    modes: Vec<Band>,
    hp: [f64; 2],
    lp: [f64; 2],
    bass: f64,
    treble: f64,
}
impl Board {
    fn new(cfg: &Config) -> Self {
        let fs = cfg.sample_rate as f64;
        let mut modes = Vec::new();
        // Simply supported orthotropic plate with effective rib reinforcement.
        let h = cfg.board_thickness_mm * 0.001;
        let rigidity = h.powi(3) / 12.;
        let dx = 11.2e9 * rigidity;
        let dy = 2.1e9 * rigidity;
        let shear = 0.73 * (dx * dy).sqrt();
        let mass = 455. * h + 1.35;
        for i in 1..=12 {
            for j in 1..=10 {
                let x = PI * i as f64 / 1.53;
                let y = PI * j as f64 / 1.09;
                let w2 = (dx * x.powi(4) + 2. * shear * x * x * y * y + dy * y.powi(4)) / mass;
                let hz = (w2.sqrt() / TAU).hypot(73.);
                if hz > 1900. {
                    continue;
                }
                let side = if i % 2 == 0 { -1. } else { 1. };
                let gain = (x * 0.57).sin().powi(2) * (y * 0.43).sin().powi(2);
                modes.push(Band::new(hz, 14. + 6. * (x + y).cos(), gain * 1.22 / (1. + (hz / 850.).powi(2)), side, fs));
            }
        }
        Self { modes, hp: [0.; 2], lp: [0.; 2], bass: coef(78., fs), treble: coef(3700., fs) }
    }
    fn step(&mut self, input: [f64; 2]) -> [f64; 2] {
        let mut out = input;
        for m in &mut self.modes {
            let u = m.run(input[0] + m.side * input[1]);
            out[0] += u;
            out[1] += m.side * u;
        }
        for (i, s) in out.iter_mut().enumerate() {
            self.hp[i] += self.bass * (*s - self.hp[i]);
            self.lp[i] += self.treble * (*s - self.hp[i] - self.lp[i]);
            *s = self.lp[i];
        }
        out
    }
}
fn coef(f: f64, fs: f64) -> f64 {
    1. - (-TAU * f / fs).exp()
}

struct Path {
    /// Gain before the room's mix; the mix scales the reflections only.
    base: f64,
    reflected: bool,
    channel: usize,
    tap: usize,
    frac: f64,
    gain: f64,
    alpha: f64,
    air: f64,
}
struct Emitter {
    samples: Vec<f64>,
    cursor: usize,
    paths: Vec<Path>,
}
impl Emitter {
    fn new(side: f64, cfg: &Config) -> Self {
        let fs = cfg.sample_rate as f64;
        let [w, d, h] = cfg.room.dimensions_m;
        let source = [0.49 * w + side * 0.50, 0.44 * d, 0.95];
        let mut paths = Vec::new();
        let mut size = 2;
        for channel in 0..2 {
            let sign = 2. * channel as f64 - 1.;
            let mic = [0.49 * w + sign * cfg.mics.spacing_m * 0.5, source[1] - cfg.mics.distance_m, 0.95 + cfg.mics.height_m];
            for reflection in 0..7 {
                let mut image = source;
                if reflection != 0 {
                    let axis = (reflection - 1) / 2;
                    let wall = if reflection % 2 == 1 { 0. } else { [w, d, h][axis] };
                    image[axis] = 2. * wall - source[axis];
                }
                let [x, y, z] = [image[0] - mic[0], image[1] - mic[1], image[2] - mic[2]];
                let dist = (x * x + y * y + z * z).sqrt();
                let angle = cfg.mics.angle_deg.to_radians() * 0.5;
                let tilt = cfg.mics.height_m.atan2(cfg.mics.distance_m);
                let dot = ((x * sign * angle.sin() + y * angle.cos()) * tilt.cos() - z * tilt.sin()) / dist;
                let pattern = 1. - cfg.mics.cardioid * 0.5 * (1. - dot);
                let (wall, hz) = match reflection {
                    0 => (1., 17000.),
                    5 => (0.53, 6200.),
                    _ => (0.65, 4500. * (1. - 0.65 * cfg.room.absorption)),
                };
                let delay = fs * dist / 343.;
                size = size.max(delay as usize + 2);
                paths.push(Path {
                    base: wall * pattern / dist,
                    reflected: reflection != 0,
                    channel,
                    tap: delay as usize,
                    frac: delay.fract(),
                    gain: wall * pattern / dist * if reflection == 0 { 1. } else { cfg.room.mix },
                    alpha: coef(hz, fs),
                    air: 0.,
                });
            }
        }
        Self { samples: vec![0.; size.next_power_of_two()], cursor: 0, paths }
    }
    fn step(&mut self, input: f64, out: &mut [f64; 2]) {
        let mask = self.samples.len() - 1;
        self.samples[self.cursor] = input;
        for p in &mut self.paths {
            let i = self.cursor.wrapping_sub(p.tap) & mask;
            let x = self.samples[i] + p.frac * (self.samples[i.wrapping_sub(1) & mask] - self.samples[i]);
            p.air += p.alpha * (x - p.air);
            out[p.channel] += p.gain * p.air;
        }
        self.cursor = (self.cursor + 1) & mask;
    }
}

struct Line {
    buf: Vec<f64>,
    pos: usize,
    gain: f64,
    low: f64,
}
struct Field {
    lines: [Line; 8],
    alpha: f64,
    mix: f64,
}
impl Field {
    fn new(room: Room, fs: f64) -> Self {
        let volume = room.dimensions_m.iter().product::<f64>();
        let lengths = [31.1, 37.7, 41.3, 47.9, 53.3, 59.9, 67.1, 73.7];
        let lines = lengths.map(|ms| {
            let s = ms * 0.001 * (volume / 360.).cbrt();
            let len = (s * fs) as usize | 1;
            Line { buf: vec![0.; len], pos: 0, gain: 10f64.powf(-3. * len as f64 / (fs * room.rt60)), low: 0. }
        });
        Self { lines, alpha: coef(13500. - 11500. * room.absorption, fs), mix: room.mix * 0.21 }
    }
    fn step(&mut self, src: [f64; 2], out: &mut [f64; 2]) {
        // Eight-line FDN. I - 2uuᵀ is orthogonal for unit u.
        let mut sum = 0.;
        let mut taps = [0.; 8];
        for (l, t) in self.lines.iter_mut().zip(&mut taps) {
            l.low += self.alpha * (l.buf[l.pos] - l.low);
            *t = l.low * l.gain;
            sum += *t;
        }
        for (i, l) in self.lines.iter_mut().enumerate() {
            l.buf[l.pos] = taps[i] - 0.25 * sum + if i & 2 == 0 { src[i & 1] } else { -src[i & 1] };
            out[i & 1] += self.mix * taps[i] * if i & 4 == 0 { 1. } else { -1. };
            l.pos += 1;
            if l.pos == l.buf.len() {
                l.pos = 0;
            }
        }
    }
}

/// Version 2: the body's answer to a blow, the sound between the partials of a recorded note
/// in its first half second. Noise in bands a third of an octave wide and narrower, each with a
/// burst and a slower fade whose strengths were measured per key.
struct Thump {
    /// Two filters in a row a side: one alone leaks a loud band into quiet ones octaves away.
    bands: Vec<[Band; 4]>,
    /// The burst and the fade of each band, as they stand.
    level: Vec<[f64; 2]>,
    /// What a blow has still to add: it comes in over a millisecond. Added at once, the step in
    /// level clicked on the noise of the notes before it.
    rising: Vec<[f64; 2]>,
    rise: f64,
    keep: Vec<[f64; 2]>,
    likeness: Vec<f64>,
    rng: [u32; 2],
    live: bool,
}
impl Thump {
    const SEED: [u32; 2] = [88172645, 362436069];
    /// Under this a band is not heard beside the quietest note.
    const SILENT: f64 = 1e-7;
    fn new(fs: f64) -> Self {
        let fitted = super::fitted::fitted();
        // The bands are even on the ear's scale (ERB), from 25 Hz up: 34 of the 40 that reach 14 kHz.
        let erb = |hz: f64| 21.4 * (1. + 0.00437 * hz).log10();
        let hz = |e: f64| (10f64.powf(e / 21.4) - 1.) / 0.00437;
        let (lo, hi) = (erb(25.), erb(14000.));
        let edge = |b: usize| hz(lo + (hi - lo) * b as f64 / 40.);
        let bands = (0..super::fitted::BANDS).map(|b| {
            let (a, c) = (edge(b), edge(b + 1));
            let f = (a * c).sqrt();
            [(); 4].map(|_| Band::new(f, f / (c - a), 1., 1., fs))
        });
        Self {
            bands: bands.collect(),
            level: vec![[0.; 2]; super::fitted::BANDS],
            rising: vec![[0.; 2]; super::fitted::BANDS],
            rise: 1. - (-1. / (0.001 * fs)).exp(),
            keep: fitted.bands.iter().map(|b| [b.burst_db_s, b.fade_db_s].map(|rate| (-rate / 8.686 / fs).exp())).collect(),
            likeness: fitted.bands.iter().map(|b| b.likeness).collect(),
            rng: Self::SEED,
            live: false,
        }
    }
    fn clear(&mut self) {
        self.bands.iter_mut().flatten().for_each(Band::clear);
        self.level.fill([0.; 2]);
        self.rising.fill([0.; 2]);
        self.rng = Self::SEED;
        self.live = false;
    }
    /// `blow`: the hammer's speed against a medium touch.
    fn strike(&mut self, midi: u8, blow: f64) {
        let strength = blow.powf(1.5);
        for &(band, gain) in &super::fitted::fitted().key(midi).thump {
            self.rising[band][0] += strength * gain[0];
            self.rising[band][1] += strength * gain[1];
            self.live = true;
        }
    }
    fn step(&mut self, scale: f64, out: &mut [f64; 2]) {
        if !self.live {
            return;
        }
        let mut noise = [0.; 2];
        for (r, x) in self.rng.iter_mut().zip(&mut noise) {
            *r ^= *r << 13;
            *r ^= *r >> 17;
            *r ^= *r << 5;
            *x = (*r as i32 as f64) / 2147483648.;
        }
        self.live = false;
        let rise = self.rise;
        let bands = self.bands.iter_mut().zip(&mut self.level).zip(&mut self.rising).zip(&self.keep).zip(&self.likeness);
        for ((((band, level), rising), keep), like) in bands {
            if level[0] + level[1] + rising[0] + rising[1] < Self::SILENT {
                continue;
            }
            self.live = true;
            for (l, r) in level.iter_mut().zip(rising) {
                *l += rise * *r;
                *r -= rise * *r;
            }
            let e = level[0] + level[1];
            level[0] *= keep[0];
            level[1] *= keep[1];
            // The two sides hear the same noise in part: all of it in the bass, little higher up.
            let l = band[0].run(noise[0]);
            let r = band[1].run(like * noise[0] + (1. - like * like).sqrt() * noise[1]);
            out[0] += scale * e * band[2].run(l);
            out[1] += scale * e * band[3].run(r);
        }
    }
}

/// One second-order section of the pair's tone control (the Audio EQ Cookbook's shelves and bell).
#[derive(Clone, Copy, Default)]
struct Section {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}
impl Section {
    /// `kind`: -1 a shelf under `hz`, 1 a shelf above it, 0 a bell `q` wide round it.
    fn new(fs: f64, kind: i8, hz: f64, db: f64, q: f64) -> Self {
        let amp = 10f64.powf(db / 40.);
        let (sin, cos) = (TAU * hz / fs).sin_cos();
        let alpha = sin / (2. * q);
        let (b, a) = if kind == 0 {
            ([1. + alpha * amp, -2. * cos, 1. - alpha * amp], [1. + alpha / amp, -2. * cos, 1. - alpha / amp])
        } else {
            let (k, root) = (f64::from(kind), 2. * amp.sqrt() * alpha);
            (
                [
                    amp * ((amp + 1.) + k * (amp - 1.) * cos + root),
                    -2. * k * amp * ((amp - 1.) + k * (amp + 1.) * cos),
                    amp * ((amp + 1.) + k * (amp - 1.) * cos - root),
                ],
                [
                    (amp + 1.) - k * (amp - 1.) * cos + root,
                    2. * k * ((amp - 1.) - k * (amp + 1.) * cos),
                    (amp + 1.) - k * (amp - 1.) * cos - root,
                ],
            )
        };
        Self { b: [b[0] / a[0], b[1] / a[0], b[2] / a[0]], a: [a[1] / a[0], a[2] / a[0]], z: [0.; 2] }
    }
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// The second version's microphone pair, set as the recorded one: what differs between the two sides is as loud,
/// range by range, as it is in the recording. There the deep bass is alike on both sides, and from the low mids up
/// the sides have little in common; the model's own pair had them half alike everywhere, and opposed round 3 kHz.
struct Pair {
    side: [Section; 4],
    pickup: Option<Scatter>,
}
impl Pair {
    /// (kind, Hz, dB, width) of what the difference of the sides goes through.
    const SIDE: [(i8, f64, f64, f64); 4] = [(-1, 130., -9., 0.9), (0, 520., 3.5, 0.7), (0, 2200., -2., 1.), (1, 4500., 6., 0.8)];
    fn new(cfg: &Config) -> Self {
        let fs = cfg.sample_rate as f64;
        Self {
            side: Self::SIDE.map(|(kind, hz, db, q)| Section::new(fs, kind, hz, db, q)),
            // Roughly the travel time to the microphones. No reflection.
            pickup: (cfg.version == super::Version::Third).then(|| Scatter::new(3.6, fs, 0.)),
        }
    }
    fn step(&mut self, out: &mut [f64; 2], pickup: f64) {
        let mid = 0.5 * (out[0] + out[1]);
        let side = self.side.iter_mut().fold(0.5 * (out[0] - out[1]), |x, section| section.run(x));
        // The extra pickup was measured at the microphones, after the tone control.
        // Equal and opposite contributions leave the mono sound alone.
        let side = match &mut self.pickup {
            Some(path) => side + path.step(pickup),
            None => side,
        };
        *out = [mid + side, mid - side];
    }
    fn clear(&mut self) {
        if let Some(path) = &mut self.pickup {
            path.clear();
        }
        for section in &mut self.side {
            section.z = [0.; 2];
        }
    }
}

pub(crate) struct Acoustics {
    pair: Option<Pair>,
    thump: Option<Thump>,
    board: Board,
    wood: super::wood::Wood,
    frame: [Band; 17],
    emitters: [Emitter; 2],
    field: Field,
    rng: u32,
    action: [f64; 2],
    decay: f64,
    knock: Band,
    rustle: Band,
    pub mechanical: f64,
}
impl Acoustics {
    pub fn new(cfg: &Config) -> Self {
        let fs = cfg.sample_rate as f64;
        Self {
            pair: (cfg.version != super::Version::First).then(|| Pair::new(cfg)),
            thump: (cfg.version != super::Version::First).then(|| Thump::new(fs)),
            board: Board::new(cfg),
            wood: super::wood::Wood::new(cfg),
            // Approximate impact transmission through the frame into the board.
            // (resonance Hz, Q, signed gain, symmetric/antisymmetric)
            frame: [
                (131., 20., -0.86, 1.),
                (186., 27., 0.81, -1.),
                (295., 44., -0.93, 1.),
                (408., 59., 0.87, -1.),
                (105., 9., 0.33, 1.),
                (149., 12., 0.4, 1.),
                (203., 21., -0.35, -1.),
                (246., 27., 0.46, 1.),
                (337., 37., -0.39, 1.),
                (472., 50., 0.36, -1.),
                (278., 13., 0.78, -1.),
                (318., 17., 1., 1.),
                (387., 18., 0.64, -1.),
                (431., 19., 1., 1.),
                (561., 22., -0.8, -1.),
                (729., 23., -0.9, 1.),
                (988., 24., 0.4, -1.),
            ]
            .map(|(f, q, g, s)| Band::new(f, q, g, s, fs)),
            emitters: [-1., 1.].map(|s| Emitter::new(s, cfg)),
            field: Field::new(cfg.room, fs),
            rng: 2129,
            action: [0.; 2],
            decay: (-1. / (0.024 * fs)).exp(),
            knock: Band::new(167., 1.8, 1., 1., fs),
            rustle: Band::new(1750., 1.1, 0.185, 1., fs),
            mechanical: cfg.mechanical,
        }
    }
    /// The level of the reflections and the diffuse tail, 0 to 1. The direct paths stay.
    pub fn set_mix(&mut self, mix: f64) {
        for e in &mut self.emitters {
            for p in &mut e.paths {
                p.gain = if p.reflected { p.base * mix } else { p.base };
            }
        }
        self.field.mix = mix * 0.21;
    }
    pub fn clear(&mut self) {
        for band in self.board.modes.iter_mut().chain(&mut self.frame).chain([&mut self.knock, &mut self.rustle]) {
            band.z1 = 0.;
            band.z2 = 0.;
        }
        self.wood.clear();
        self.board.hp = [0.; 2];
        self.board.lp = [0.; 2];
        for e in &mut self.emitters {
            e.cursor = 0;
            e.samples.fill(0.);
            for p in &mut e.paths {
                p.air = 0.;
            }
        }
        for l in &mut self.field.lines {
            l.buf.fill(0.);
            l.pos = 0;
            l.low = 0.;
        }
        self.action = [0.; 2];
        self.rng = 2129;
        if let Some(t) = &mut self.thump {
            t.clear();
        }
        if let Some(pair) = &mut self.pair {
            pair.clear();
        }
    }
    /// A hammer landed on `midi`'s wires, `blow` times as fast as at a medium touch.
    pub fn thump(&mut self, midi: u8, blow: f64) {
        if let Some(t) = &mut self.thump {
            t.strike(midi, blow);
        }
    }
    pub fn noise(&mut self, strength: f64, pan: f64) {
        self.action[0] += strength * (1. - pan);
        self.action[1] += strength * pan;
    }
    pub fn step(&mut self, mut src: [f64; 2], reaction: [f64; 2], pickup: f64) -> [f64; 2] {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        let noise = (self.rng as i32 as f64) / 2147483648.;
        let r = self.mechanical * (self.knock.run(noise) + self.rustle.run(noise));
        for (x, a) in src.iter_mut().zip(&mut self.action) {
            *x += r * *a;
            *a *= self.decay;
        }
        for mode in &mut self.frame {
            let v = mode.run(reaction[0] + mode.side * reaction[1]);
            src[0] += v;
            src[1] += mode.side * v;
        }
        let board = self.board.step(src);
        let mut out = [0.; 2];
        for (emitter, s) in self.emitters.iter_mut().zip(board) {
            emitter.step(s, &mut out);
        }
        let mut out = self.wood.radiate(out);
        self.field.step(board, &mut out);
        if let Some(pair) = &mut self.pair {
            pair.step(&mut out, pickup);
        }
        // Heard as recorded, beside the room: it was measured with the room's answer in it.
        if let Some(t) = &mut self.thump {
            t.step(self.mechanical, &mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extra_pickup_changes_only_the_difference_and_clears_on_reset() {
        for rate in [32000, 44100, 48000, 96000, 192000] {
            let cfg = Config { sample_rate: rate, ..Config::for_version(super::super::Version::Third) };
            let mut pair = Pair::new(&cfg);
            let mut heard = false;
            for _ in 0..rate / 100 {
                let mut out = [0.125; 2];
                pair.step(&mut out, 0.25);
                assert_eq!(out[0] + out[1], 0.25);
                heard |= out[0] > out[1];
            }
            assert!(heard, "missing pickup at {rate} Hz");
            pair.clear();
            for _ in 0..rate / 100 {
                let mut out = [0.; 2];
                pair.step(&mut out, 0.);
                assert_eq!(out, [0.; 2]);
            }
        }
    }

    #[test]
    fn the_bridge_rings_on_after_its_drive_stops_and_a_clear_silences_it() {
        let mut bridge = Bridge::new(&Config::default());
        bridge.step(1.);
        let first = (0..480).map(|_| bridge.step(0.).powi(2)).sum::<f64>();
        for _ in 0..24000 {
            bridge.step(0.);
        }
        let last = (0..480).map(|_| bridge.step(0.).powi(2)).sum::<f64>();
        assert!(first > 1e-7 && last < 1e-4 * first, "{first} then {last}");
        bridge.clear();
        assert_eq!(bridge.step(0.), 0.);
        assert_eq!(bridge.radiation, [0.; 2]);
    }
}
