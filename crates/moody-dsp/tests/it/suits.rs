//! What a sound is best stretched as (`moody_dsp::suits`): a voice by its pitch that never
//! rests, held chords by what the vocoder does for them, and the grains for the rest.

use moody_dsp::suits::{Suits, suits};
use std::f64::consts::TAU;

const RATE: f64 = 48_000.0;

fn of(x: &[f32], hits: &[f64]) -> Suits {
    let attacks = |from: f64, to: f64| hits.iter().copied().filter(|t| *t >= from && *t <= to).collect();
    suits(x.len(), RATE, &|part| x[part].to_vec(), &attacks)
}

fn seconds(secs: f64, at: impl Fn(f64) -> f64) -> Vec<f32> {
    (0..(secs * RATE) as usize).map(|i| at(i as f64 / RATE) as f32).collect()
}

/// A line sung around `hz`, with a vibrato of `cents` and a little drift.
fn sung(hz: f64, cents: f64, secs: f64) -> Vec<f32> {
    let mut phase = 0.0;
    (0..(secs * RATE) as usize)
        .map(|i| {
            let t = i as f64 / RATE;
            let off = cents * (TAU * 5.3 * t).sin() + 25.0 * (TAU * 0.7 * t).sin() + 200.0 * ((t / 0.8) as usize % 3) as f64;
            phase += hz * 2f64.powf(off / 1200.0) / RATE;
            (1..12).map(|h| (TAU * phase * h as f64).sin() / h as f64).sum::<f64>() as f32 * 0.2
        })
        .collect()
}

/// Strings struck together every `every` seconds.
fn chords(notes: &[f64], every: f64, secs: f64) -> (Vec<f32>, Vec<f64>) {
    let string = |hz: f64, t: f64| (1..9).map(|h| (TAU * hz * h as f64 * t).sin() / (h * h) as f64).sum::<f64>();
    let x = seconds(secs, |t| {
        let since = t % every;
        notes.iter().map(|hz| string(*hz, since)).sum::<f64>() * 0.12 * (-since).exp()
    });
    (x, (0..(secs / every) as usize).map(|n| n as f64 * every).collect())
}

const SEVENTH: [f64; 4] = [110.0, 138.59, 164.81, 207.65];

/// Noise that dies away, struck every quarter of a second.
fn kit(secs: f64) -> (Vec<f32>, Vec<f64>) {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let x = (0..(secs * RATE) as usize).map(|i| {
        (seed, _) = (seed ^ (seed << 13), ());
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let since = (i as f64 / RATE) % 0.25;
        ((seed >> 40) as f64 / (1u64 << 23) as f64 - 1.0) as f32 * 0.5 * (-since * 25.0).exp() as f32
    });
    (x.collect(), (0..(secs * 4.0) as usize).map(|n| n as f64 * 0.25).collect())
}

#[test]
fn a_sung_line_is_a_voice_high_or_low_with_much_vibrato_or_little() {
    for hz in [90.0, 196.0, 440.0] {
        for cents in [15.0, 60.0] {
            assert_eq!(of(&sung(hz, cents, 5.0), &[]), Suits::Voice, "{hz} Hz, {cents} cents");
        }
    }
}

#[test]
fn a_chord_that_rings_is_held_chords_and_the_same_chord_chopped_short_is_not() {
    let (held, at) = chords(&SEVENTH, 2.0, 8.0);
    assert_eq!(of(&held, &at), Suits::Chords);
    let (chopped, at) = chords(&SEVENTH, 0.2, 8.0);
    assert_eq!(of(&chopped, &at), Suits::Any);
}

#[test]
fn a_kit_silence_and_what_is_too_short_to_tell_are_any_sound() {
    let (x, at) = kit(6.0);
    assert_eq!(of(&x, &at), Suits::Any);
    assert_eq!(of(&vec![0.0; 300_000], &[]), Suits::Any);
    assert_eq!(of(&sung(196.0, 40.0, 0.3), &[]), Suits::Any);
    assert_eq!(of(&[], &[]), Suits::Any);
}

#[test]
fn a_long_take_is_told_by_what_is_played_and_not_by_the_quiet_around_it() {
    let mut take = vec![0.0f32; (20.0 * RATE) as usize];
    take.extend(sung(220.0, 35.0, 14.0));
    take.extend(vec![0.0f32; (40.0 * RATE) as usize]);
    assert_eq!(of(&take, &[]), Suits::Voice);
}
