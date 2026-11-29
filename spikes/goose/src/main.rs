//! `cargo run --release -- bench` times the Rust and the Goose saturator on the same sound;
//! `cargo run --release -- other-thread` calls Goose from a thread that did not start it.

use moody_dsp::fx::Fx;
use moody_dsp::fx::saturator;
use moody_goose_spike::GooseSaturator;
use moody_goose_spike::mirror::MirrorSaturator;
use std::time::Instant;

const RATE: f64 = 48_000.0;

fn sound(n: usize) -> Vec<f32> {
    (0..n).map(|i| (0.8 * (i as f64 * 0.031).sin() + 0.3 * (i as f64 * 0.0007).cos()) as f32).collect()
}

/// Seconds of sound processed per second of time: the best of several runs of 10 s of
/// stereo in blocks of `block`.
fn speed(fx: &mut dyn Fx, params: &[(u32, f64)], block: usize) -> f64 {
    fx.prepare(RATE, block);
    for &(id, v) in params {
        fx.set_param(id, v);
    }
    let n = 10 * RATE as usize;
    let src = sound(n);
    let mut best = f64::MAX;
    for _ in 0..15 {
        let (mut l, mut r) = (src.clone(), src.clone());
        let t = Instant::now();
        for (a, b) in l.chunks_mut(block).zip(r.chunks_mut(block)) {
            fx.process(a, b);
        }
        best = best.min(t.elapsed().as_secs_f64());
        std::hint::black_box((&l, &r));
    }
    10.0 / best
}

fn bench() {
    use saturator::*;
    let cases: &[(&str, &[(u32, f64)])] = &[
        ("Tape", &[(DRIVE, 12.0)]),
        ("Tube", &[(SHAPE, 1.0), (DRIVE, 12.0)]),
        ("Hard", &[(SHAPE, 2.0), (DRIVE, 12.0)]),
        ("Tape, tone", &[(DRIVE, 12.0), (TONE, 6.0)]),
        ("Tube, tone, mix", &[(SHAPE, 1.0), (DRIVE, 12.0), (TONE, -6.0), (MIX, 60.0)]),
    ];
    println!("{:<18} {:>6} {:>10} {:>10} {:>10} {:>7} {:>7}", "case", "block", "Rust ×rt", "mirror", "Goose", "G/R", "G/M");
    for block in [64, 512] {
        for (name, params) in cases {
            let rust = speed(&mut Saturator::default(), params, block);
            let mirror = speed(&mut MirrorSaturator::default(), params, block);
            let goose = speed(&mut GooseSaturator::default(), params, block);
            println!(
                "{name:<18} {block:>6} {rust:>10.0} {mirror:>10.0} {goose:>10.0} {:>7.2} {:>7.2}",
                goose / rust,
                goose / mirror
            );
        }
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("bench") => bench(),
        Some("other-thread") => {
            moody_goose_spike::init();
            println!("started Goose on the main thread; now processing on another");
            std::thread::spawn(|| {
                let mut fx = GooseSaturator::default();
                let (mut l, mut r) = (sound(256), sound(256));
                fx.process(&mut l, &mut r);
                println!("processed on another thread");
            })
            .join()
            .unwrap();
        }
        _ => eprintln!("usage: bench | other-thread"),
    }
}
