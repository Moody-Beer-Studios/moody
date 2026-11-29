//! The Goose saturator gives what the Rust one gives, sample for sample.

use moody_dsp::fx::Fx;
use moody_dsp::fx::saturator::{self, Saturator};
use moody_goose_spike::GooseSaturator;
use moody_goose_spike::mirror::MirrorSaturator;

const RATE: f64 = 48_000.0;

/// A test signal: a sweep with noise and a few loud bursts, in blocks of uneven length.
fn signal(n: usize, seed: u32) -> (Vec<f32>, Vec<f32>) {
    let mut s = seed.wrapping_mul(2_654_435_761).max(1);
    let mut noise = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
    let mut phase = 0.0f64;
    for i in 0..n {
        let t = i as f64 / RATE;
        phase += std::f64::consts::TAU * (40.0 + 8000.0 * t / (n as f64 / RATE)) / RATE;
        let burst = if (i / 4800) % 5 == 3 { 1.8 } else { 0.4 };
        l.push((burst * phase.sin()) as f32 + 0.05 * noise());
        r.push((burst * (phase * 1.5).cos()) as f32 + 0.05 * noise());
    }
    (l, r)
}

/// The most the two differ by, over a run with the parameters `params` set at the start
/// and `later` set half-way, in blocks that change length.
fn run(params: &[(u32, f64)], later: &[(u32, f64)]) -> (f32, usize) {
    let (mut rust, mut goose) = (Saturator::default(), GooseSaturator::default());
    for fx in [&mut rust as &mut dyn Fx, &mut goose] {
        fx.prepare(RATE, 512);
        for &(id, v) in params {
            fx.set_param(id, v);
        }
    }
    let (l, r) = signal(48_000, params.len() as u32 + 7);
    let (mut a, mut b) = (l.clone(), r.clone());
    let (mut c, mut d) = (l, r);
    let (mut at, mut block, mut changed) = (0, 1, false);
    while at < a.len() {
        let end = (at + block).min(a.len());
        if !changed && at >= a.len() / 2 {
            for &(id, v) in later {
                rust.set_param(id, v);
                goose.set_param(id, v);
            }
            changed = true;
        }
        rust.process(&mut a[at..end], &mut b[at..end]);
        goose.process(&mut c[at..end], &mut d[at..end]);
        let peak = rust.readout().unwrap().get(saturator::PEAK);
        assert_eq!(peak, goose.peak, "the readouts differ at {at}");
        at = end;
        block = block * 7 % 997 + 1;
    }
    let mut worst = 0.0f32;
    let mut differ = 0;
    for (x, y) in a.iter().chain(b.iter()).zip(c.iter().chain(d.iter())) {
        assert!(y.is_finite());
        if x != y {
            differ += 1;
            worst = worst.max((x - y).abs());
        }
    }
    (worst, differ)
}

#[test]
#[allow(clippy::type_complexity)]
fn every_shape_matches_the_rust_one_exactly() {
    use saturator::*;
    let cases: &[(&[(u32, f64)], &[(u32, f64)])] = &[
        (&[], &[]),
        (&[(SHAPE, 1.0)], &[]),
        (&[(SHAPE, 2.0)], &[]),
        (&[(DRIVE, 36.0), (TONE, -12.0)], &[(SHAPE, 1.0)]),
        (&[(SHAPE, 1.0), (DRIVE, 24.0), (TONE, 6.0), (MIX, 50.0)], &[(DRIVE, 3.0), (TONE, 0.0)]),
        (&[(SHAPE, 2.0), (AUTO_GAIN, 0.0), (OUTPUT, -6.0)], &[(SHAPE, 0.0), (OUTPUT, 6.0), (MIX, 20.0)]),
        (&[(DRIVE, 0.0)], &[(DRIVE, 30.0), (AUTO_GAIN, 0.0), (TONE, 12.0)]),
    ];
    for (i, (params, later)) in cases.iter().enumerate() {
        let (worst, differ) = run(params, later);
        println!("case {i}: {differ} samples differ, by at most {worst:e}");
        assert_eq!(differ, 0, "case {i} differs in {differ} samples, by at most {worst:e}");
    }
}

#[test]
fn reset_clears_it_as_it_clears_the_rust_one() {
    let (mut rust, mut goose) = (Saturator::default(), GooseSaturator::default());
    for fx in [&mut rust as &mut dyn Fx, &mut goose] {
        fx.prepare(RATE, 512);
        fx.set_param(saturator::SHAPE, 1.0);
        fx.set_param(saturator::TONE, 8.0);
    }
    let (l, r) = signal(4096, 3);
    let (mut a, mut b, mut c, mut d) = (l.clone(), r.clone(), l.clone(), r.clone());
    rust.process(&mut a, &mut b);
    goose.process(&mut c, &mut d);
    rust.reset();
    goose.reset();
    let (mut a, mut b, mut c, mut d) = (l.clone(), r.clone(), l, r);
    rust.process(&mut a, &mut b);
    goose.process(&mut c, &mut d);
    assert_eq!((a, b), (c, d));
}

#[test]
fn the_rust_mirror_of_the_goose_one_matches_too() {
    let (mut rust, mut mirror) = (Saturator::default(), MirrorSaturator::default());
    for (shape, tone) in [(0.0, 0.0), (1.0, 6.0), (2.0, -3.0)] {
        for fx in [&mut rust as &mut dyn Fx, &mut mirror] {
            fx.prepare(RATE, 512);
            fx.set_param(saturator::SHAPE, shape);
            fx.set_param(saturator::TONE, tone);
            fx.set_param(saturator::DRIVE, 18.0);
        }
        let (l, r) = signal(9600, 5);
        let (mut a, mut b, mut c, mut d) = (l.clone(), r.clone(), l, r);
        rust.process(&mut a, &mut b);
        mirror.process(&mut c, &mut d);
        assert_eq!((a, b), (c, d), "shape {shape}");
    }
}
