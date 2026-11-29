//! The delays beyond the plain one, and the Delay's own later rows, offline: what each does
//! to a sound whose outcome can be told beforehand.

use moody_dsp::fx::{Fx, builtin, delay, tape};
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

/// Runs `secs` of a mono signal (silence past its end) through on both sides, in blocks of
/// 512, and gives both sides.
fn play(fx: &mut dyn Fx, signal: &[f32], secs: f64) -> (Vec<f32>, Vec<f32>) {
    let n = (secs * RATE) as usize;
    let mut l: Vec<f32> = (0..n).map(|i| signal.get(i).copied().unwrap_or(0.0)).collect();
    let mut r = l.clone();
    for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
        fx.process(a, b);
    }
    (l, r)
}

fn click() -> Vec<f32> {
    vec![1.0]
}

fn sine(freq: f64, amp: f64, secs: f64) -> Vec<f32> {
    (0..(secs * RATE) as usize).map(|i| (amp * (TAU * freq * i as f64 / RATE).sin()) as f32).collect()
}

/// The level of `x` from `from` to `to` seconds, dB.
fn rms_db(x: &[f32], from: f64, to: f64) -> f64 {
    let part = &x[(from * RATE) as usize..(to * RATE) as usize];
    let power = part.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / part.len() as f64;
    10.0 * power.max(1e-30).log10()
}

/// Where `x`'s peaks over `above` are, in frames.
fn peaks(x: &[f32], above: f32) -> Vec<usize> {
    (1..x.len() - 1).filter(|&i| x[i].abs() > above && x[i].abs() >= x[i - 1].abs() && x[i].abs() > x[i + 1].abs()).collect()
}

/// Plain repeats: no filters, all wet.
const PLAIN: [(&str, f64); 4] = [("note", 0.0), ("time", 100.0), ("mix", 100.0), ("high_cut", 20_000.0)];

fn plain(more: &[(&str, f64)]) -> Box<dyn Fx> {
    let params: Vec<(&str, f64)> = PLAIN.iter().copied().chain(more.iter().copied()).collect();
    make("delay", &params)
}

#[test]
fn the_delays_right_side_repeats_at_its_own_time() {
    // 1/8 at 120 bpm is 250 ms; the left keeps its 100 ms.
    let mut fx = plain(&[("feedback", 50.0), ("right", 6.0)]);
    assert_eq!(fx.readout().unwrap().get(delay::RIGHT_MS), 250.0);
    let (l, r) = play(fx.as_mut(), &click(), 0.6);
    assert_eq!(peaks(&l, 0.2), [4800, 9600, 14_400]);
    assert_eq!(peaks(&r, 0.1), [12_000, 24_000]);
    // In ping-pong it is the time of the bounce back: left at 100 ms, right 250 ms later.
    let mut fx = plain(&[("feedback", 80.0), ("right", 6.0), ("mode", 1.0)]);
    let (l, r) = play(fx.as_mut(), &click(), 0.9);
    assert_eq!(peaks(&l, 0.05)[..2], [4800, 21_600]);
    assert_eq!(peaks(&r, 0.05)[..2], [16_800, 33_600]);
}

#[test]
fn ducked_repeats_stay_down_while_something_plays_and_come_back_in_the_gap() {
    // A tone for a second, then silence: the same delay with and without its duck.
    let tone = sine(330.0, 0.25, 1.0);
    let run = |duck: f64| play(plain(&[("feedback", 80.0), ("duck", duck)]).as_mut(), &tone, 1.6).0;
    let (open, ducked) = (run(0.0), run(100.0));
    // The repeats only, while the tone plays: take the dry tone off (mix 100 has none).
    let down = rms_db(&open, 0.4, 0.9) - rms_db(&ducked, 0.4, 0.9);
    assert!((down - delay::DUCK_MOST_DB).abs() < 1.5, "ducked by {down:.1} dB while playing");
    // Half a second after the tone, the repeats are back within a decibel.
    let back = rms_db(&open, 1.5, 1.6) - rms_db(&ducked, 1.5, 1.6);
    assert!(back.abs() < 1.0, "still {back:.1} dB down in the gap");
}

#[test]
fn a_diffused_repeat_is_smeared_but_keeps_its_place_and_its_energy() {
    let window = |x: &[f32], at: usize| x[at - 2400..at + 3600].to_vec();
    let energy = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
    let centre = |x: &[f32]| x.iter().enumerate().map(|(i, v)| i as f64 * (*v as f64).powi(2)).sum::<f64>() / energy(x);
    let (clean, _) = play(plain(&[("feedback", 70.0)]).as_mut(), &click(), 0.5);
    let (smeared, _) = play(plain(&[("feedback", 70.0), ("diffuse", 100.0)]).as_mut(), &click(), 0.5);
    // The first repeat has not been round the loop yet.
    assert_eq!(window(&clean, 4800), window(&smeared, 4800));
    // The third has been round twice: no longer one sample, but as loud and where it was.
    let (a, b) = (window(&clean, 14_400), window(&smeared, 14_400));
    let peak = |x: &[f32]| x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak(&b) < 0.5 * peak(&a), "peak {} against {}", peak(&b), peak(&a));
    let ratio = 10.0 * (energy(&b) / energy(&a)).log10();
    assert!(ratio.abs() < 1.0, "energy {ratio:.2} dB off");
    let moved = (centre(&b) - centre(&a)) / RATE * 1000.0;
    // Its energy lies where it did within a millisecond a pass.
    assert!(moved.abs() < 1.5, "moved {moved:.2} ms");
}

#[test]
fn a_delay_without_the_new_rows_sounds_as_it_did() {
    // Right Same, Duck and Diffuse 0 take nothing from the path: the plain repeats, exact.
    let (l, r) = play(plain(&[("feedback", 50.0), ("right", 0.0), ("duck", 0.0), ("diffuse", 0.0)]).as_mut(), &click(), 0.3);
    for (k, at) in [4800, 9600].into_iter().enumerate() {
        assert_eq!(l[at], 0.5f32.powi(k as i32), "repeat {k}");
    }
    assert_eq!(l, r);
}

// ---- Tape echo -----------------------------------------------------------------------

/// A tape that does not waver: what its heads give can be told beforehand.
fn steady_tape(more: &[(&str, f64)]) -> Box<dyn Fx> {
    let mut params = vec![("note", 0.0), ("time", 300.0), ("wow", 0.0), ("flutter", 0.0), ("age", 0.0), ("mix", 100.0)];
    params.extend_from_slice(more);
    make("tape", &params)
}

/// Where the energy of `x` lies, in frames, around each of `near` (within 5 ms).
fn energy_at(x: &[f32], near: usize) -> f64 {
    x[near - 240..near + 240].iter().map(|v| (*v as f64).powi(2)).sum()
}

#[test]
fn a_tape_echo_plays_the_heads_chosen_at_their_thirds() {
    // Heads 1 and 3 of 300 ms: echoes at 100 and 300 ms, nothing at 200.
    let (l, r) = play(steady_tape(&[("heads", 4.0), ("feedback", 0.0)]).as_mut(), &click(), 0.5);
    let (one, two, three) = (energy_at(&l, 4800), energy_at(&l, 9600), energy_at(&l, 14_400));
    assert!(one > 0.01 && three > 0.01, "heads 1 and 3: {one} {three}");
    assert!(two < 1e-6, "head 2 is off: {two}");
    assert_eq!(l, r);
    // What the picture draws agrees: each half as loud, one for each head chosen.
    assert_eq!(tape::echoes(tape::heads(4.0), 0.0, 6), [(1, 0.5), (3, 0.5)]);
}

#[test]
fn a_tape_echo_past_full_feedback_runs_away_but_the_tape_holds_it() {
    let mut fx = steady_tape(&[("heads", 2.0), ("feedback", 120.0), ("drive", 0.0), ("age", 30.0)]);
    assert_eq!(fx.tail(), 60.0, "a runaway has no end");
    let burst = sine(220.0, 0.3, 0.2);
    let (l, _) = play(fx.as_mut(), &burst, 20.0);
    let peak = l.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak < 1.0, "held under full scale: {peak}");
    // Grown, not died: louder after 15 s than the burst it came from.
    let late = rms_db(&l, 18.0, 20.0);
    assert!(late > rms_db(&burst, 0.0, 0.2) - 3.0, "it grew to {late:.1} dB");
    // Feedback lowered, it dies away.
    let b = builtin("tape").unwrap();
    fx.set_param(b.param("feedback").unwrap().id, 50.0);
    let (l, _) = play(fx.as_mut(), &[], 10.0);
    assert!(rms_db(&l, 9.0, 10.0) < late - 60.0, "still {:.1} dB", rms_db(&l, 9.0, 10.0));
}

/// How far the periods of `x` (from one rising zero crossing to the next) wander, as a part of
/// their mean.
fn period_spread(x: &[f32]) -> f64 {
    let ups: Vec<f64> = (1..x.len())
        .filter(|&i| x[i - 1] < 0.0 && x[i] >= 0.0)
        .map(|i| i as f64 - 1.0 + x[i - 1] as f64 / (x[i - 1] - x[i]) as f64)
        .collect();
    let periods: Vec<f64> = ups.windows(2).map(|w| w[1] - w[0]).collect();
    let mean = periods.iter().sum::<f64>() / periods.len() as f64;
    let (least, most) = periods.iter().fold((f64::MAX, 0.0f64), |(a, b), p| (a.min(*p), b.max(*p)));
    (most - least) / mean
}

#[test]
fn wow_and_flutter_waver_the_pitch_of_the_echoes() {
    // A steady tone through one head and no feedback: what is heard is the tone, late.
    let tone = sine(440.0, 0.25, 6.0);
    let heard = |wow: f64, flutter: f64| {
        let mut fx = steady_tape(&[("heads", 2.0), ("feedback", 0.0), ("wow", wow), ("flutter", flutter)]);
        let (l, _) = play(fx.as_mut(), &tone, 6.0);
        period_spread(&l[(1.0 * RATE) as usize..(5.5 * RATE) as usize])
    };
    let (still, wow, flutter) = (heard(0.0, 0.0), heard(100.0, 0.0), heard(0.0, 100.0));
    assert!(still < 1e-3, "a steady tape keeps the pitch: {still}");
    assert!(wow > 3e-3, "wow wavers it: {wow}");
    assert!(flutter > 3e-3, "flutter wavers it: {flutter}");
}

#[test]
fn an_analog_echo_is_darker_the_longer_its_time() {
    // The first echo of a click: how much of it is in its changes from sample to sample.
    let brightness = |ms: f64| {
        let mut fx = steady_tape(&[("heads", 2.0), ("feedback", 0.0), ("character", 1.0), ("time", ms)]);
        let (l, _) = play(fx.as_mut(), &click(), ms / 1000.0 + 0.1);
        let at = (ms / 1000.0 * RATE) as usize;
        let echo = &l[at - 240..at + 2400];
        let diff: f64 = echo.windows(2).map(|w| ((w[1] - w[0]) as f64).powi(2)).sum();
        diff / echo.iter().map(|v| (*v as f64).powi(2)).sum::<f64>()
    };
    let (short, long) = (brightness(100.0), brightness(1000.0));
    assert!(long < 0.5 * short, "1 s at {long:.4} against 100 ms at {short:.4}");
}
