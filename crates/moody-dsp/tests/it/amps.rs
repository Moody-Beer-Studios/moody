//! The amp and the cab, offline.

use moody_dsp::fx::{Fx, builtin, cab};
use std::f64::consts::TAU;

const RATE: f64 = 48_000.0;

fn make(name: &str, params: &[(&str, f64)]) -> Box<dyn Fx> {
    let b = builtin(name).unwrap();
    let mut fx = b.make();
    fx.prepare(RATE, 512);
    for (param, value) in params {
        fx.set_param(b.param(param).unwrap_or_else(|| panic!("{name} has no {param}")).id, *value);
    }
    fx.reset();
    fx
}

fn play(fx: &mut dyn Fx, l: &[f32], r: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = (l.to_vec(), r.to_vec());
    for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
        fx.process(a, b);
    }
    (l, r)
}

fn noise(n: usize, seed: u32) -> Vec<f32> {
    let mut x = seed;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as f32 / u32::MAX as f32 - 0.5
        })
        .collect()
}

fn sine(freq: f64, secs: f64) -> Vec<f32> {
    (0..(secs * RATE) as usize).map(|i| (0.25 * (TAU * freq * i as f64 / RATE).sin()) as f32).collect()
}

fn rms_db(x: &[f32]) -> f64 {
    10.0 * (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).max(1e-30).log10()
}

/// The cab's response played plainly: what comes out of `x` through `h`.
fn convolve(x: &[f32], h: &[f32]) -> Vec<f32> {
    (0..x.len()).map(|n| (0..h.len().min(n + 1)).map(|k| h[k] * x[n - k]).sum()).collect()
}

#[test]
fn a_cab_plays_its_response_from_the_first_sample_on_each_side() {
    // Response A alone, no cuts: the same as the response convolved plainly, at once (no
    // latency), and each side through it on its own.
    let mut fx = make("cab", &[("blend", 0.0), ("low_cut", 20.0), ("high_cut", 20_000.0)]);
    let (l, r) = (noise(9000, 7), noise(9000, 11));
    let (out_l, out_r) = play(fx.as_mut(), &l, &r);
    let mut h = cab::own(1, RATE);
    cab::normalise(&mut h, RATE);
    for (side, (x, out)) in [(&l, &out_l), (&r, &out_r)].into_iter().enumerate() {
        let want = convolve(x, &h);
        let worst = want.iter().zip(out.iter()).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        assert!(worst < 1e-4, "side {side}: {worst}");
    }
}

#[test]
fn a_cab_keeps_the_mids_and_takes_the_fizz_away() {
    for which in 0..4 {
        let mut fx = make("cab", &[("response_a", which as f64), ("blend", 0.0), ("high_cut", 20_000.0)]);
        let mids = play(fx.as_mut(), &sine(1500.0, 0.5), &sine(1500.0, 0.5)).0;
        fx.reset();
        let fizz = play(fx.as_mut(), &sine(12_000.0, 0.5), &sine(12_000.0, 0.5)).0;
        let (m, f) = (rms_db(&mids[4800..]), rms_db(&fizz[4800..]));
        assert!(m - f > 24.0, "{}: {m:.1} against {f:.1} dB", cab::CABS[which]);
        assert!((m - rms_db(&sine(1500.0, 0.1))).abs() < 6.0, "{}: {m:.1} dB", cab::CABS[which]);
    }
}

#[test]
fn blend_goes_from_a_to_b() {
    let x = noise(4800, 3);
    let run = |params: &[(&str, f64)]| play(make("cab", params).as_mut(), &x, &x).0;
    let (a, b) = (run(&[("blend", 0.0)]), run(&[("blend", 100.0)]));
    assert_eq!(run(&[("blend", 0.0), ("response_b", 0.0)]), a, "B is not heard at 0 %");
    assert_eq!(run(&[("blend", 100.0), ("response_a", 3.0)]), b, "A is not heard at 100 %");
    let half = run(&[("blend", 50.0)]);
    let mid: Vec<f32> = a.iter().zip(&b).map(|(p, q)| 0.5 * (p + q)).collect();
    assert!(half.iter().zip(&mid).all(|(p, q)| (p - q).abs() < 1e-5));
}

#[test]
fn a_cabs_file_is_its_first_channel_at_the_rate() {
    // A response of one click 10 ms in, at 96 kHz: the sound 10 ms later, as loud.
    let mut ir = vec![0.0f32; 4800];
    ir[960] = 1.0;
    let b = builtin("cab").unwrap();
    let mut fx = b.make();
    fx.take_file(vec![ir, vec![0.5; 4800]], 96_000.0);
    fx.prepare(RATE, 512);
    for (p, v) in [("response_a", cab::FILE as f64), ("blend", 0.0), ("low_cut", 20.0), ("high_cut", 20_000.0)] {
        fx.set_param(b.param(p).unwrap().id, v);
    }
    fx.reset();
    assert_eq!(fx.readout().unwrap().get(cab::HAS_FILE), 1.0);
    let mut click = vec![0.0f32; 2400];
    click[0] = 1.0;
    let (l, _) = play(fx.as_mut(), &click, &click);
    let peak = (0..l.len()).max_by(|a, b| l[*a].abs().total_cmp(&l[*b].abs())).unwrap();
    assert_eq!(peak, 480);
    assert!((l[480] - 1.0).abs() < 0.05, "{}", l[480]);
}
