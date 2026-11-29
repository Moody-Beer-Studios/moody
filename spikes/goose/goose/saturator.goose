// Moody's saturator (crates/moody-dsp/src/fx/saturator.rs), ported line for line to Goose
// and exported to C, so that Rust can run it and compare it with its own.
//
// The state is a flat struct that the host owns: Rust allocates `sat_size()` bytes and
// passes a pointer to every call. Nothing lives in Goose globals, so one library serves
// any number of instances.

import std;
import math;

let DRIVE: u32 = 0;
let SHAPE: u32 = 1;
let TONE: u32 = 2;
let AUTO_GAIN: u32 = 3;
let OUTPUT: u32 = 4;
let MIX: u32 = 5;

let BIAS = 0.35;
let AUTO_LEVEL = 0.25;
let TILT_HZ = 1000.0;
let DC_HZ = 5.0;
let GLIDE_SECS = 0.02;
let LN_2 = 0.693147180559945309417;
let FRAC_1_SQRT_2 = 0.707106781186547524401;

// fx.rs's Glide: a value that moves to where it is set in equal steps.
struct Glide { now: f32, target: f32, step: f32, steps: u32, len: u32 }

fn glide(v: f32) -> Glide { Glide { v, v, 0.0, 0, 1 } }

fn prepare(g: Glide&, rate: f64) {
    let n = (GLIDE_SECS * rate) as u32;
    g.len = if n < 1 { 1 } else { n };
}

fn set(g: Glide&, v: f32) {
    g.target = v;
    g.steps = g.len;
    g.step = (v - g.now) / g.len;
}

fn snap(g: Glide&) {
    g.now = g.target;
    g.steps = 0;
}

fn next(g: Glide&) -> f32 {
    if g.steps > 0 {
        g.steps -= 1;
        g.now = if g.steps == 0 { g.target } else { g.now + g.step };
    }
    return g.now;
}

fn flush(x: f32) -> f32 { if abs(x) < 1e-20 { 0.0 } else { x } }

fn pole(secs: f64, rate: f64) -> f32 {
    if secs <= 0.0 { return 0.0; }
    return exp(-1.0 / (secs * rate)) as f32;
}

fn db_to_gain(db: f64) -> f32 { pow(10.0, db / 20.0) as f32 }

// svf.rs: Simper's trapezoidal SVF. Only the shelves are needed here.
struct Coefs { g: f64, k: f64, m0: f64, m1: f64, m2: f64, a0: f32, a1: f32, a2: f32, f0: f32, f1: f32, f2: f32 }

let THROUGH = Coefs { 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0 };

fn shelf(high: bool, freq0: f64, q0: f64, db: f64, rate: f64) -> Coefs {
    let lim = 0.49 * rate;
    let freq = if freq0 < 1.0 { 1.0 } else if freq0 > lim { lim } else { freq0 };
    let q = if q0 < 0.025 { 0.025 } else { q0 };
    let w = tan(PI * freq / rate);
    let a = pow(10.0, db / 40.0);
    var g = 0.0;
    var m0 = 0.0;
    var m1 = 0.0;
    var m2 = 0.0;
    let k = 1.0 / q;
    if high {
        g = w * sqrt(a);
        m0 = a * a;
        m1 = (1.0 - a) * a / q;
        m2 = 1.0 - a * a;
    } else {
        g = w / sqrt(a);
        m0 = 1.0;
        m1 = (a - 1.0) / q;
        m2 = a * a - 1.0;
    }
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    return Coefs { g, k, m0, m1, m2, a1 as f32, a2 as f32, a3 as f32, m0 as f32, m1 as f32, m2 as f32 };
}

struct Svf { ic1: f32, ic2: f32 }

fn tick(s: Svf&, c: const Coefs&, v0: f32) -> f32 {
    let v3 = v0 - s.ic2;
    let v1 = c.a0 * s.ic1 + c.a1 * v3;
    let v2 = s.ic2 + c.a1 * s.ic1 + c.a2 * v3;
    s.ic1 = flush(2.0 * v1 - s.ic1);
    s.ic2 = flush(2.0 * v2 - s.ic2);
    return c.f0 * v0 + c.f1 * v1 + c.f2 * v2;
}

// The curves and their antiderivatives.
fn shape(kind: i32, x: f64) -> f64 {
    if kind == 0 { return tanh(x); }
    if kind == 1 { return tanh(x + BIAS) - tanh(BIAS); }
    return if x < -1.0 { -1.0 } else if x > 1.0 { 1.0 } else { x };
}

fn ln_cosh(x: f64) -> f64 {
    let a = abs(x);
    return a + log1p(exp(-2.0 * a)) - LN_2;
}

fn integral(kind: i32, x: f64) -> f64 {
    if kind == 0 { return ln_cosh(x); }
    if kind == 1 { return ln_cosh(x + BIAS) - x * tanh(BIAS); }
    if abs(x) <= 1.0 { return 0.5 * x * x; }
    return abs(x) - 0.5;
}

fn auto_gain(kind: i32, drive: f64) -> f64 {
    let a = AUTO_LEVEL;
    let out = 0.5 * (abs(shape(kind, drive * a)) + abs(shape(kind, -drive * a)));
    return if out > 1e-9 { a / out } else { 1.0 };
}

struct Sat {
    rate: f64,
    drive_db: f64,
    tone: f64,
    output_db: f64,
    // Each side's last driven sample and the integral there.
    x0: f64, i0: f64,
    x1: f64, i1: f64,
    kind: i32,
    auto: bool,
    tilted: bool,
    drive: Glide,
    out: Glide,
    mix: Glide,
    low: Coefs,
    high: Coefs,
    fl0: Svf, fl1: Svf, fh0: Svf, fh1: Svf,
    dc_pole: f32,
    dc0x: f32, dc0y: f32, dc1x: f32, dc1y: f32,
}

fn update(s: Sat&) {
    let drive = pow(10.0, s.drive_db / 20.0);
    set(s.drive, drive as f32);
    let auto = if s.auto { auto_gain(s.kind, drive) } else { 1.0 };
    set(s.out, (auto * db_to_gain(s.output_db)) as f32);
    if abs(s.tone) < 0.05 {
        s.low = THROUGH;
        s.high = THROUGH;
        s.tilted = false;
    } else {
        s.low = shelf(false, TILT_HZ, FRAC_1_SQRT_2, -0.5 * s.tone, s.rate);
        s.high = shelf(true, TILT_HZ, FRAC_1_SQRT_2, 0.5 * s.tone, s.rate);
        s.tilted = true;
    }
    s.dc_pole = pole(1.0 / (2.0 * PI * DC_HZ), s.rate);
}

// The curve between the last driven sample and `x`.
fn shaped(kind: i32, x0: f64&, i0: f64&, x: f64) -> f64 {
    let f0 = i0;
    let f1 = integral(kind, x);
    let dx = x - x0;
    let was = x0;
    x0 = x;
    i0 = f1;
    return if abs(dx) > 1e-5 { (f1 - f0) / dx } else { shape(kind, 0.5 * (x + was)) };
}

fn dc_block(v: f32, xin: f32&, yout: f32&, p: f32) -> f32 {
    let hp = v - xin + p * yout;
    xin = v;
    yout = flush(hp);
    return hp;
}

export "goose_sat_size" fn sat_size() -> i64 {
    // The packed struct's size, which C sees as sizeof; Rust allocates this much.
    return 8 * 8 + 4 + 1 + 1 + 3 * 20 + 2 * 64 + 4 * 8 + 4 + 4 * 4;
}

export "goose_sat_new" fn sat_new(s: Sat&) {
    s = Sat {
        rate: 48000.0, drive_db: 6.0, tone: 0.0, output_db: 0.0,
        x0: 0.0, i0: integral(0, 0.0), x1: 0.0, i1: integral(0, 0.0),
        kind: 0, auto: true, tilted: false,
        drive: glide(1.0), out: glide(1.0), mix: glide(1.0),
        low: THROUGH, high: THROUGH,
        fl0: Svf { 0.0, 0.0 }, fl1: Svf { 0.0, 0.0 }, fh0: Svf { 0.0, 0.0 }, fh1: Svf { 0.0, 0.0 },
        dc_pole: 0.0, dc0x: 0.0, dc0y: 0.0, dc1x: 0.0, dc1y: 0.0,
    };
    sat_prepare(s, 48000.0);
}

export "goose_sat_prepare" fn sat_prepare(s: Sat&, rate: f64) {
    s.rate = rate;
    prepare(s.drive, rate);
    prepare(s.out, rate);
    prepare(s.mix, rate);
    update(s);
    snap(s.drive);
    snap(s.out);
}

export "goose_sat_reset" fn sat_reset(s: Sat&) {
    s.x0 = 0.0;
    s.i0 = integral(s.kind, 0.0);
    s.x1 = 0.0;
    s.i1 = integral(s.kind, 0.0);
    s.fl0 = Svf { 0.0, 0.0 };
    s.fl1 = Svf { 0.0, 0.0 };
    s.fh0 = Svf { 0.0, 0.0 };
    s.fh1 = Svf { 0.0, 0.0 };
    s.dc0x = 0.0; s.dc0y = 0.0; s.dc1x = 0.0; s.dc1y = 0.0;
    snap(s.drive);
    snap(s.out);
    snap(s.mix);
}

export "goose_sat_set_param" fn sat_set_param(s: Sat&, id: u32, value: f64) {
    if id == DRIVE {
        s.drive_db = if value < 0.0 { 0.0 } else { value };
    } else if id == SHAPE {
        let r = round(value);
        let k = if r < 0.0 { 0 } else { r as i64 };
        s.kind = (if k > 2 { 2 } else { k }) as i32;
        s.i0 = integral(s.kind, s.x0);
        s.i1 = integral(s.kind, s.x1);
    } else if id == TONE {
        s.tone = value;
    } else if id == AUTO_GAIN {
        s.auto = value >= 0.5;
    } else if id == OUTPUT {
        s.output_db = value;
    } else if id == MIX {
        let m = value / 100.0;
        set(s.mix, (if m < 0.0 { 0.0 } else if m > 1.0 { 1.0 } else { m }) as f32);
    } else {
        return;
    }
    update(s);
}

// Stereo, in place. Gives the input's peak over the block (the readout).
export "goose_sat_process" fn sat_process(s: Sat&, l: f32[:], r: f32[:]) -> f32 {
    let n = l.len;
    assert(r.len == n);
    let tube = s.kind == 1;
    let kind = s.kind;
    var peak: f32 = 0.0;
    for i in n {
        let x = l[i];
        let y = r[i];
        peak = max(max(peak, abs(x)), abs(y));
        let drive = next(s.drive) as f64;
        let out = next(s.out);
        let mix = next(s.mix);
        var a = shaped(kind, s.x0, s.i0, drive * x) as f32;
        var b = shaped(kind, s.x1, s.i1, drive * y) as f32;
        if tube {
            a = dc_block(a, s.dc0x, s.dc0y, s.dc_pole);
            b = dc_block(b, s.dc1x, s.dc1y, s.dc_pole);
        }
        if s.tilted {
            let lo = tick(s.fl0, s.low, a);
            let hi = tick(s.fh0, s.low, b);
            a = tick(s.fl1, s.high, lo);
            b = tick(s.fh1, s.high, hi);
        }
        l[i] = (1.0 - mix) * x + mix * out * a;
        r[i] = (1.0 - mix) * y + mix * out * b;
    }
    return peak;
}
