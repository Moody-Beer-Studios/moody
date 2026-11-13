//! The onset detector on synthesized material: hits at known frames, which it must find
//! within a millisecond, with nothing else found at the default sensitivity.

use moody_analysis::{Analysis, DEFAULT_SENSITIVITY, detect, threshold};
use std::f32::consts::TAU;

const RATE: u32 = 48_000;
/// A millisecond at 48 kHz.
const MS: i64 = 48;

/// Noise that is the same on every run.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }
}

fn silence(secs: f32) -> Vec<f32> {
    vec![0.0; (secs * RATE as f32) as usize]
}

/// Adds `sound` to `into` from frame `at`.
fn put(into: &mut [f32], at: usize, sound: &[f32]) {
    for (o, s) in into[at..].iter_mut().zip(sound) {
        *o += s;
    }
}

fn click(level: f32) -> Vec<f32> {
    vec![level, -level * 0.6, level * 0.3]
}

/// A sine from phase 0, decaying with time constant `tau` seconds, for 12 of them: cut
/// off sooner it would end in a click, which is a hit.
fn ping(freq: f32, level: f32, tau: f32) -> Vec<f32> {
    let n = (tau * 12.0 * RATE as f32) as usize;
    (0..n).map(|i| i as f32 / RATE as f32).map(|t| level * (TAU * freq * t).sin() * (-t / tau).exp()).collect()
}

fn burst(level: f32, tau: f32, seed: u64) -> Vec<f32> {
    let mut noise = Noise(seed);
    let n = (tau * 12.0 * RATE as f32) as usize;
    (0..n).map(|i| level * noise.next() * (-(i as f32) / RATE as f32 / tau).exp()).collect()
}

/// A kick: a sine falling from 120 to 50 Hz, with a short click of noise on top.
fn kick(level: f32) -> Vec<f32> {
    let mut phase = 0.0f32;
    let mut noise = Noise(7);
    (0..RATE as usize / 2)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            phase += TAU * (50.0 + 70.0 * (-t / 0.03).exp()) / RATE as f32;
            level * (phase.sin() * (-t / 0.12).exp() + 0.3 * noise.next() * (-t / 0.002).exp())
        })
        .collect()
}

/// A snare: a 190 Hz body under a burst of noise.
fn snare(level: f32) -> Vec<f32> {
    let body = ping(190.0, level * 0.6, 0.06);
    let mut hiss = burst(level * 0.7, 0.08, 11);
    put(&mut hiss, 0, &body);
    hiss
}

/// A closed hi-hat: noise, high-passed by differencing, gone in 30 ms.
fn hat(level: f32, seed: u64) -> Vec<f32> {
    let noise = burst(level, 0.02, seed);
    let mut last = 0.0;
    noise
        .iter()
        .map(|x| {
            let y = x - last;
            last = *x;
            y * 0.5
        })
        .collect()
}

/// The onsets shown at the default sensitivity, as frames.
fn found(x: &[f32]) -> Vec<i64> {
    let floor = threshold(DEFAULT_SENSITIVITY);
    detect(RATE, &[x.to_vec()]).iter().filter(|o| o.strength >= floor).map(|o| o.frame as i64).collect()
}

/// Each of `want` is found within `tolerance` frames, and nothing else is.
#[track_caller]
fn assert_hits(x: &[f32], want: &[usize], tolerance: i64) {
    let got = found(x);
    let strengths: Vec<(u64, f32)> = detect(RATE, &[x.to_vec()]).iter().map(|o| (o.frame, o.strength)).collect();
    assert_eq!(got.len(), want.len(), "found {got:?}, wanted {want:?}; all with strengths: {strengths:?}");
    if std::env::var_os("MOODY_ONSET_ERRORS").is_some() {
        eprintln!("errors in frames: {:?}", got.iter().zip(want).map(|(g, w)| g - *w as i64).collect::<Vec<_>>());
    }
    for (g, w) in got.iter().zip(want) {
        assert!((g - *w as i64).abs() <= tolerance, "found {g}, wanted {w} (off by {}): {got:?}", g - *w as i64);
    }
}

#[test]
fn clicks_are_found_where_they_are() {
    let mut x = silence(3.0);
    let at = [4_800, 30_011, 52_777, 70_000, 100_003, 131_000];
    for a in at {
        put(&mut x, a, &click(0.8));
    }
    assert_hits(&x, &at, 2);
}

#[test]
fn decaying_sines_are_found_on_their_first_sample() {
    let mut x = silence(4.0);
    let hits = [(9_000, 60.0), (40_000, 200.0), (71_234, 1_000.0), (100_000, 5_000.0), (140_500, 110.0)];
    for (a, f) in hits {
        put(&mut x, a, &ping(f, 0.7, 0.08));
    }
    assert_hits(&x, &hits.map(|h| h.0), MS);
}

#[test]
fn noise_bursts_are_found() {
    let mut x = silence(3.0);
    let at = [6_000, 33_333, 60_001, 90_210];
    for (n, a) in at.iter().enumerate() {
        put(&mut x, *a, &burst(0.5, 0.04, n as u64 + 1));
    }
    assert_hits(&x, &at, MS / 2);
}

#[test]
fn a_quiet_hit_after_a_loud_one_is_found() {
    let mut x = silence(3.0);
    // −30 dB, a third of a second after a hit at nearly full scale; and a ghost note
    // 150 ms after the loud one of another, fainter still.
    put(&mut x, 10_000, &snare(0.9));
    put(&mut x, 26_000, &snare(0.03));
    put(&mut x, 60_000, &ping(400.0, 0.9, 0.03));
    put(&mut x, 67_200, &ping(900.0, 0.02, 0.03));
    assert_hits(&x, &[10_000, 26_000, 60_000, 67_200], MS);
}

#[test]
fn a_sustained_tone_has_only_its_start() {
    // With a slow vibrato and tremolo, as a held note on a guitar has, and a bed of noise.
    let mut x = silence(4.0);
    let mut phase = 0.0f32;
    let mut noise = Noise(3);
    // To the end of the file: a tone cut off is a click, and that is a hit.
    for (i, s) in x.iter_mut().enumerate().skip(24_000) {
        let t = i as f32 / RATE as f32;
        phase += TAU * 330.0 * (1.0 + 0.006 * (TAU * 5.0 * t).sin()) / RATE as f32;
        *s = 0.5 * (1.0 + 0.1 * (TAU * 3.0 * t).sin()) * (phase.sin() + 0.3 * (2.0 * phase).sin());
    }
    for s in x.iter_mut() {
        *s += 0.001 * noise.next();
    }
    assert_hits(&x, &[24_000], MS);
}

#[test]
fn hits_close_together_are_each_found() {
    let mut x = silence(2.0);
    // A flam 20 ms apart, then sixteenths at 200 bpm (75 ms).
    let at = [10_000, 10_960, 40_000, 43_600, 47_200, 50_800];
    for (n, a) in at.iter().enumerate() {
        put(&mut x, *a, &burst(0.5, 0.012, n as u64 + 20));
    }
    assert_hits(&x, &at, MS);
}

#[test]
fn every_hit_of_a_drum_pattern_is_found() {
    // Two bars at 120 bpm: kick on 1 and 3 (and the "and" of 3 in bar two), snare on 2
    // and 4, a hat on every eighth, quieter off the beat; under room noise at −60 dB.
    let eighth = RATE as usize / 4;
    let start = RATE as usize / 2;
    let mut x = silence(5.5);
    let mut want = Vec::new();
    for e in 0..16 {
        let at = start + e * eighth;
        put(&mut x, at, &hat(if e % 2 == 0 { 0.25 } else { 0.12 }, e as u64 + 100));
        if [0, 4, 8, 12, 13].contains(&e) {
            put(&mut x, at, &kick(0.8));
        }
        if e % 4 == 2 {
            put(&mut x, at, &snare(0.6));
        }
        want.push(at);
    }
    let mut noise = Noise(5);
    for s in x.iter_mut() {
        *s += 0.001 * noise.next();
    }
    assert_hits(&x, &want, MS);
    // As a stereo file, with the hats louder on the right, the same.
    let right: Vec<f32> = x.iter().map(|s| s * 0.8).collect();
    let stereo = Analysis::of(RATE, &[x.clone(), right]);
    let shown: Vec<u64> = stereo.onsets_in(0, u64::MAX, threshold(DEFAULT_SENSITIVITY)).map(|o| o.frame).collect();
    assert_eq!(shown.len(), want.len(), "{shown:?}");
}

#[test]
fn a_lower_sensitivity_drops_the_weaker_hits_first() {
    // A hit out of silence, one 7 dB over the tail of the one before, one out of silence
    // at −46 dB.
    let mut x = silence(3.0);
    put(&mut x, 10_000, &snare(0.9));
    put(&mut x, 26_000, &snare(0.03));
    put(&mut x, 80_000, &burst(0.005, 0.03, 4));
    let onsets = detect(RATE, &[x]);
    // In whole milliseconds.
    let shown = |s: f64| onsets.iter().filter(|o| o.strength >= threshold(s)).map(|o| (o.frame + 24) / 48).collect::<Vec<_>>();
    assert_eq!(shown(0.0), [208], "{onsets:?}");
    assert_eq!(shown(0.3), [208, 1667], "{onsets:?}");
    assert_eq!(shown(DEFAULT_SENSITIVITY), [208, 542, 1667], "{onsets:?}");
    assert!(shown(1.0).len() >= 3);
}
