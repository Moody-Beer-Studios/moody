//! The Goose file transliterated back to Rust, function for function, with the same flat
//! state and the same hoisting: what the timing of the Goose one owes to the language, and
//! what to the shape of the port.

use moody_dsp::fx::Fx;

const BIAS: f64 = 0.35;
/// tanh(BIAS), written out: the C compiler folds Goose's `tanh(BIAS)` (Goose tells it libm
/// is pure), where LLVM calls Rust's `BIAS.tanh()` again for every sample, which is all
/// of the third that Tube is faster in Goose.
const TANH_BIAS: f64 = 0.3363755443363322;
const AUTO_LEVEL: f64 = 0.25;
const TILT_HZ: f64 = 1000.0;
const DC_HZ: f64 = 5.0;
const GLIDE_SECS: f64 = 0.02;

#[derive(Clone, Copy)]
struct Glide {
    now: f32,
    target: f32,
    step: f32,
    steps: u32,
    len: u32,
}

impl Glide {
    fn new(v: f32) -> Self {
        Self { now: v, target: v, step: 0.0, steps: 0, len: 1 }
    }
    fn prepare(&mut self, rate: f64) {
        self.len = ((GLIDE_SECS * rate) as u32).max(1);
    }
    fn set(&mut self, v: f32) {
        self.target = v;
        self.steps = self.len;
        self.step = (v - self.now) / self.len as f32;
    }
    fn snap(&mut self) {
        self.now = self.target;
        self.steps = 0;
    }
    #[inline]
    fn next(&mut self) -> f32 {
        if self.steps > 0 {
            self.steps -= 1;
            self.now = if self.steps == 0 { self.target } else { self.now + self.step };
        }
        self.now
    }
}

#[inline]
fn flush(x: f32) -> f32 {
    if x.abs() < 1e-20 { 0.0 } else { x }
}

#[derive(Clone, Copy)]
struct Coefs {
    a: [f32; 3],
    m: [f32; 3],
}
const THROUGH: Coefs = Coefs { a: [1.0, 0.0, 0.0], m: [1.0, 0.0, 0.0] };

fn shelf(high: bool, freq: f64, q: f64, db: f64, rate: f64) -> Coefs {
    let freq = freq.clamp(1.0, 0.49 * rate);
    let q = q.max(0.025);
    let w = (std::f64::consts::PI * freq / rate).tan();
    let a = 10f64.powf(db / 40.0);
    let k = 1.0 / q;
    let (g, m) = if high {
        (w * a.sqrt(), [a * a, (1.0 - a) * a / q, 1.0 - a * a])
    } else {
        (w / a.sqrt(), [1.0, (a - 1.0) / q, a * a - 1.0])
    };
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    Coefs { a: [a1 as f32, a2 as f32, a3 as f32], m: m.map(|x| x as f32) }
}

#[derive(Clone, Copy, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    #[inline]
    fn tick(&mut self, c: &Coefs, v0: f32) -> f32 {
        let v3 = v0 - self.ic2;
        let v1 = c.a[0] * self.ic1 + c.a[1] * v3;
        let v2 = self.ic2 + c.a[1] * self.ic1 + c.a[2] * v3;
        self.ic1 = flush(2.0 * v1 - self.ic1);
        self.ic2 = flush(2.0 * v2 - self.ic2);
        c.m[0] * v0 + c.m[1] * v1 + c.m[2] * v2
    }
}

fn shape(kind: i32, x: f64) -> f64 {
    match kind {
        0 => x.tanh(),
        1 => (x + BIAS).tanh() - TANH_BIAS,
        _ => x.clamp(-1.0, 1.0),
    }
}

fn ln_cosh(x: f64) -> f64 {
    let a = x.abs();
    a + (-2.0 * a).exp().ln_1p() - std::f64::consts::LN_2
}

fn integral(kind: i32, x: f64) -> f64 {
    match kind {
        0 => ln_cosh(x),
        1 => ln_cosh(x + BIAS) - x * TANH_BIAS,
        _ => {
            if x.abs() <= 1.0 {
                0.5 * x * x
            } else {
                x.abs() - 0.5
            }
        }
    }
}

fn auto_gain(kind: i32, drive: f64) -> f64 {
    let a = AUTO_LEVEL;
    let out = 0.5 * (shape(kind, drive * a).abs() + shape(kind, -drive * a).abs());
    if out > 1e-9 { a / out } else { 1.0 }
}

#[inline]
fn shaped(kind: i32, x0: &mut f64, i0: &mut f64, x: f64) -> f64 {
    let f0 = *i0;
    let f1 = integral(kind, x);
    let dx = x - *x0;
    let was = *x0;
    *x0 = x;
    *i0 = f1;
    if dx.abs() > 1e-5 { (f1 - f0) / dx } else { shape(kind, 0.5 * (x + was)) }
}

#[inline]
fn dc_block(v: f32, xin: &mut f32, yout: &mut f32, p: f32) -> f32 {
    let hp = v - *xin + p * *yout;
    *xin = v;
    *yout = flush(hp);
    hp
}

pub struct MirrorSaturator {
    pub peak: f32,
    rate: f64,
    drive_db: f64,
    tone: f64,
    output_db: f64,
    x0: f64,
    i0: f64,
    x1: f64,
    i1: f64,
    kind: i32,
    auto: bool,
    tilted: bool,
    drive: Glide,
    out: Glide,
    mix: Glide,
    low: Coefs,
    high: Coefs,
    fl0: Svf,
    fl1: Svf,
    fh0: Svf,
    fh1: Svf,
    dc_pole: f32,
    dc0x: f32,
    dc0y: f32,
    dc1x: f32,
    dc1y: f32,
}

impl Default for MirrorSaturator {
    fn default() -> Self {
        let mut s = Self {
            peak: 0.0,
            rate: 48_000.0,
            drive_db: 6.0,
            tone: 0.0,
            output_db: 0.0,
            x0: 0.0,
            i0: integral(0, 0.0),
            x1: 0.0,
            i1: integral(0, 0.0),
            kind: 0,
            auto: true,
            tilted: false,
            drive: Glide::new(1.0),
            out: Glide::new(1.0),
            mix: Glide::new(1.0),
            low: THROUGH,
            high: THROUGH,
            fl0: Svf::default(),
            fl1: Svf::default(),
            fh0: Svf::default(),
            fh1: Svf::default(),
            dc_pole: 0.0,
            dc0x: 0.0,
            dc0y: 0.0,
            dc1x: 0.0,
            dc1y: 0.0,
        };
        s.prepare(48_000.0, 0);
        s
    }
}

impl MirrorSaturator {
    fn update(&mut self) {
        let drive = 10f64.powf(self.drive_db / 20.0);
        self.drive.set(drive as f32);
        let auto = if self.auto { auto_gain(self.kind, drive) } else { 1.0 };
        self.out.set((auto * 10f64.powf(self.output_db / 20.0) as f32 as f64) as f32);
        self.tilted = self.tone.abs() >= 0.05;
        (self.low, self.high) = if self.tilted {
            let q = std::f64::consts::FRAC_1_SQRT_2;
            (shelf(false, TILT_HZ, q, -0.5 * self.tone, self.rate), shelf(true, TILT_HZ, q, 0.5 * self.tone, self.rate))
        } else {
            (THROUGH, THROUGH)
        };
        self.dc_pole = (-1.0 / (1.0 / (std::f64::consts::TAU * DC_HZ) * self.rate)).exp() as f32;
    }
}

impl Fx for MirrorSaturator {
    fn prepare(&mut self, rate: f64, _max_block: usize) {
        self.rate = rate;
        self.drive.prepare(rate);
        self.out.prepare(rate);
        self.mix.prepare(rate);
        self.update();
        self.drive.snap();
        self.out.snap();
    }

    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let kind = self.kind;
        let tube = kind == 1;
        let mut peak = 0.0f32;
        for (x, y) in l.iter_mut().zip(r.iter_mut()) {
            peak = peak.max(x.abs()).max(y.abs());
            let (drive, out, mix) = (self.drive.next() as f64, self.out.next(), self.mix.next());
            let mut a = shaped(kind, &mut self.x0, &mut self.i0, drive * *x as f64) as f32;
            let mut b = shaped(kind, &mut self.x1, &mut self.i1, drive * *y as f64) as f32;
            if tube {
                a = dc_block(a, &mut self.dc0x, &mut self.dc0y, self.dc_pole);
                b = dc_block(b, &mut self.dc1x, &mut self.dc1y, self.dc_pole);
            }
            if self.tilted {
                let lo = self.fl0.tick(&self.low, a);
                let hi = self.fh0.tick(&self.low, b);
                a = self.fl1.tick(&self.high, lo);
                b = self.fh1.tick(&self.high, hi);
            }
            *x = (1.0 - mix) * *x + mix * out * a;
            *y = (1.0 - mix) * *y + mix * out * b;
        }
        self.peak = peak;
    }

    fn reset(&mut self) {}

    fn set_param(&mut self, id: u32, value: f64) {
        use moody_dsp::fx::saturator::*;
        match id {
            DRIVE => self.drive_db = value.max(0.0),
            SHAPE => {
                self.kind = (value.round().max(0.0) as i32).min(2);
                self.i0 = integral(self.kind, self.x0);
                self.i1 = integral(self.kind, self.x1);
            }
            TONE => self.tone = value,
            AUTO_GAIN => self.auto = value >= 0.5,
            OUTPUT => self.output_db = value,
            MIX => self.mix.set((value / 100.0).clamp(0.0, 1.0) as f32),
            _ => return,
        }
        self.update();
    }
}
