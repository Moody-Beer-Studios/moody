//! Practising a section (#424), heard: the engine playing the song `moody_core::practice`
//! lays out, on the simulated device.

use crate::hear::{hear, mono, rms_db};
use crate::simulated::Doc;
use moody_core::practice::{Practising, lay_out};
use moody_engine::sim::RATE;
use moody_model::*;

/// Beats at 120 bpm for two bars, at 90 after them.
fn beats() -> Vec<f64> {
    (0..8).map(|n| n as f64 * 0.5).chain((0..12).map(|n| 4.0 + n as f64 * 60.0 / 90.0)).collect()
}

/// A plucked 220 Hz on every beat of the song.
fn plucks() -> Vec<f32> {
    let mut out = vec![0.0; 12 * RATE as usize];
    for beat in beats() {
        let from = (beat * RATE as f64).round() as usize;
        for (i, s) in out[from..].iter_mut().take(RATE as usize / 4).enumerate() {
            let t = i as f64 / RATE as f64;
            *s = (0.5 * (std::f64::consts::TAU * 220.0 * t).sin() * (-t / 0.05).exp()) as f32;
        }
    }
    out
}

/// Where the sound comes up after quiet, seconds.
fn onsets(x: &[f32]) -> Vec<f64> {
    let quiet = RATE as usize / 20;
    let mut out = Vec::new();
    let mut last = 0;
    for (i, s) in x.iter().enumerate().filter(|(_, s)| s.abs() > 0.08) {
        if out.is_empty() || i - last > quiet {
            out.push(i as f64 / RATE as f64);
        }
        let _ = s;
        last = i;
    }
    out
}

/// The pitch of `x`, by its rising zero crossings.
fn hz(x: &[f32]) -> f64 {
    let up: Vec<usize> = (1..x.len()).filter(|i| x[i - 1] < 0.0 && x[*i] >= 0.0).collect();
    (up.len() - 1) as f64 * RATE as f64 / (up[up.len() - 1] - up[0]) as f64
}

#[test]
fn a_section_over_a_tempo_change_is_counted_in_slower_then_faster_in_time_and_in_tune() {
    let mut doc = Doc::of(plucks());
    doc.track(None, true, |_| {});
    doc.project.props.tempo.set_point(TempoPoint::new(8.0, 90.0, false)).unwrap();
    // Bars 2 and 3: one at 120, one at 90.
    let how = Practising { from: 2.0, to: 4.0 + 4.0 * 60.0 / 90.0, count_in: 1, start: 0.6, target: 1.0, step: 0.2, every: 2 };
    let practice = lay_out(&doc.project, how).unwrap();
    let mut engine = doc.engine();
    engine.set_project(&practice.project, &doc.media);
    engine.set_route(Some(practice.route()));
    engine.seek_leg(0, 0.0);
    engine.play();

    let within: Vec<f64> = beats().into_iter().filter(|b| *b >= how.from - 1e-9 && *b < how.to - 1e-9).collect();
    let mut all = Vec::new();
    for (n, lap) in [0, 0, 1, 1, 2, 2, 2].into_iter().enumerate() {
        let lap = practice.laps[lap];
        // To the frame, so that a pass that drifted would show in the next.
        let started = all.len() as f64 / 2.0 / RATE as f64;
        let until = started + lap.to - lap.counts;
        let heard = engine.advance_heard((until * RATE as f64).round() / RATE as f64 - started);
        let x = mono(&heard);
        let count = lap.from - lap.counts;
        let expected: Vec<f64> =
            (0..4).map(|b| b as f64 * count / 4.0).chain(within.iter().map(|b| count + (b - how.from) / lap.speed)).collect();
        let got = onsets(&x);
        assert_eq!(got.len(), expected.len(), "pass {n}: {got:?}, not {expected:?}");
        for (got, want) in got.iter().zip(&expected) {
            assert!((got - want).abs() < 0.012, "pass {n} at {:.0}%: a sound at {got:.3}, not {want:.3}", lap.speed * 100.0);
        }
        // The ringing of a pluck, past its attack.
        let from = ((count + 0.01) * RATE as f64) as usize;
        let ring = &x[from..from + RATE as usize / 10];
        assert!(rms_db(ring) > -30.0 && (hz(ring) - 220.0).abs() < 4.0, "pass {n}: {:.1} Hz", hz(ring));
        all.extend(heard);
    }
    assert_eq!(engine.leg().map(|leg| practice.pass(leg).0), Some(2), "the last speed goes on");
    assert!(engine.playing());
    hear("listen-practice", "60-80-100-percent-over-a-tempo-change", &all, RATE);
}
