//! Headless tests: no audio device. Every `process` call runs under assert_no_alloc, so a
//! single allocation on the processing path aborts the test run (budget B-5).

use moody_sound_spike::clap_host::{builtin_path, Plugin};
use moody_sound_spike::engine::{compile, render, Cmd, Processor};
use moody_sound_spike::model::{Item, Project, Source, Track};
use moody_sound_spike::resample::Quality;
use moody_sound_spike::testplug::GAIN_PARAM;
use std::f64::consts::TAU;
use std::sync::Arc;

#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn sine(rate: u32, freq: f64, secs: f64, amp: f64) -> Vec<f32> {
    (0..(secs * rate as f64) as usize).map(|i| (amp * (TAU * freq * i as f64 / rate as f64).sin()) as f32).collect()
}

/// A band-limited click (Hann pulse, 1 ms wide) centred at `at` seconds.
fn click(rate: u32, secs: f64, at: f64) -> Vec<f32> {
    let mut v = vec![0.0f32; (secs * rate as f64) as usize];
    let half = 0.0005 * rate as f64;
    let centre = at * rate as f64;
    for i in (centre - half).ceil() as usize..=(centre + half).floor() as usize {
        v[i] = (0.5 * (1.0 + (std::f64::consts::PI * (i as f64 - centre) / half).cos())) as f32;
    }
    v
}

fn item(source: &Arc<Source>, start: f64) -> Item {
    Item { source: source.clone(), start, len: source.secs(), offset: 0.0, gain: 1.0 }
}

fn track(items: Vec<Item>) -> Track {
    Track { name: "t".into(), gain: 1.0, items }
}

fn left(interleaved: &[f32]) -> Vec<f32> {
    interleaved.iter().step_by(2).copied().collect()
}

/// Time of the largest sample, refined with a parabola through its neighbours.
fn peak_time(x: &[f32], rate: u32) -> f64 {
    let i = (1..x.len() - 1).max_by(|&a, &b| x[a].abs().total_cmp(&x[b].abs())).unwrap();
    let (a, b, c) = (x[i - 1].abs() as f64, x[i].abs() as f64, x[i + 1].abs() as f64);
    (i as f64 + 0.5 * (a - c) / (a - 2.0 * b + c)) / rate as f64
}

/// Frequency from interpolated upward zero crossings.
fn frequency(x: &[f32], rate: u32) -> f64 {
    let crossings: Vec<f64> = (1..x.len())
        .filter(|&i| x[i - 1] < 0.0 && x[i] >= 0.0)
        .map(|i| i as f64 - 1.0 + (-x[i - 1] / (x[i] - x[i - 1])) as f64)
        .collect();
    (crossings.len() - 1) as f64 * rate as f64 / (crossings.last().unwrap() - crossings[0])
}

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

/// E-1 and the ARCHITECTURE §6 regression: the same 44.1 kHz material through engines at
/// 44.1, 48 and 96 kHz has the same duration, the same pitch and the same click position.
#[test]
fn same_duration_pitch_and_position_at_every_engine_rate() {
    let tone = Source::mono("tone", 44_100, sine(44_100, 1000.0, 1.0, 0.5));
    let tick = Source::mono("tick", 44_100, click(44_100, 1.0, 0.25));
    let project = Project { tracks: vec![track(vec![item(&tone, 0.0)]), track(vec![item(&tick, 1.5)])] };
    for rate in [44_100u32, 48_000, 96_000] {
        let out = left(&render(&project, rate, None, &[]).unwrap());
        assert_eq!(out.len(), (2.5 * rate as f64) as usize, "duration at {rate}");
        let f = frequency(&out[rate as usize / 10..rate as usize * 9 / 10], rate);
        assert!((f - 1000.0).abs() < 0.01, "pitch at {rate}: {f}");
        let t = peak_time(&out[rate as usize..], rate) + 1.0;
        assert!((t - 1.75).abs() < 0.1 / rate as f64, "click at {rate}: {t}");
    }
}

/// Sources at three different rates carrying the same sine sum coherently on one engine:
/// a timing error of a fraction of a sample in any of them would show as a lower peak.
#[test]
fn mixed_rates_stay_sample_aligned() {
    let tracks = [44_100u32, 48_000, 96_000].iter().map(|&r| track(vec![item(&Source::mono("s", r, sine(r, 440.0, 1.0, 0.25)), 0.37)])).collect();
    let project = Project { tracks };
    for rate in [44_100u32, 48_000, 88_200] {
        let out = left(&render(&project, rate, None, &[]).unwrap());
        let from = (0.6 * rate as f64) as usize;
        let to = (1.2 * rate as f64) as usize;
        let ideal = (0..out.len()).map(|i| 0.75 * (TAU * 440.0 * (i as f64 / rate as f64 - 0.37)).sin());
        let err = out.iter().zip(ideal).skip(from).take(to - from).map(|(a, b)| (*a as f64 - b).abs()).fold(0.0, f64::max);
        println!("mixed rates on a {rate} Hz engine: worst deviation from the ideal sum {:.1} dB", db(err / 0.75));
        assert!(db(err / 0.75) < -80.0, "at {rate}: {} dB", db(err / 0.75));
    }
}

/// Resampler quality: error against the ideal sine, real-time and offline kernels.
#[test]
fn resampler_quality() {
    for (quality, limit) in [(Quality::Realtime, -80.0), (Quality::Offline, -100.0)] {
        for (src, dst, freq) in [(44_100u32, 48_000u32, 1000.0), (44_100, 48_000, 15_000.0), (96_000, 44_100, 15_000.0), (48_000, 44_100, 10_000.0)] {
            let project = Project::one(Source::mono("s", src, sine(src, freq, 1.0, 0.5)));
            let (mut p, mut c) = Processor::new(Arc::new(compile(&project, dst as f64, quality)));
            c.send(Cmd::Play);
            let mut out = vec![0.0f32; dst as usize * 2];
            p.process(&mut out, 2);
            let out = left(&out);
            let err = (dst as usize / 4..dst as usize * 3 / 4).map(|i| (out[i] as f64 - 0.5 * (TAU * freq * i as f64 / dst as f64).sin()).abs()).fold(0.0, f64::max);
            println!("{quality:?} {src} → {dst}, {freq} Hz: error {:.1} dB", db(err / 0.5));
            assert!(db(err / 0.5) < limit, "{quality:?} {src}→{dst} {freq} Hz: {:.1} dB", db(err / 0.5));
        }
    }
    // A 30 kHz tone in a 96 kHz file must not alias into a 44.1 kHz engine.
    let project = Project::one(Source::mono("s", 96_000, sine(96_000, 30_000.0, 0.5, 0.5)));
    let out = render(&project, 44_100, None, &[]).unwrap();
    let residue = out[4410..out.len() - 4410].iter().fold(0.0f32, |m, v| m.max(v.abs()));
    println!("30 kHz tone on a 44.1 kHz engine: residue {:.1} dB", db(residue as f64 / 0.5));
    assert!(db(residue as f64 / 0.5) < -90.0);
}

/// E-2: the device changes rate mid-playback. Nothing moves and the pitch stays.
#[test]
fn rate_change_keeps_position_and_pitch() {
    let tone = Source::mono("tone", 48_000, sine(48_000, 500.0, 3.0, 0.5));
    let tick = Source::mono("tick", 44_100, click(44_100, 1.0, 0.5));
    let project = Project { tracks: vec![track(vec![item(&tone, 0.0)]), track(vec![item(&tick, 1.5)])] };
    let (mut p, mut c) = Processor::new(Arc::new(compile(&project, 44_100.0, Quality::Realtime)));
    c.send(Cmd::Play);
    // One second at 44.1 kHz in odd-sized device buffers.
    let mut first = vec![0.0f32; 44_100 * 2];
    for block in first.chunks_mut(441 * 2) {
        p.process(block, 2);
    }
    assert!((p.pos() - 1.0).abs() < 1e-9);
    // The device switches to 96 kHz.
    p.reconfigure(Arc::new(compile(&project, 96_000.0, Quality::Realtime))).unwrap();
    assert!((p.pos() - 1.0).abs() < 1e-9, "position survives the switch");
    let mut second = vec![0.0f32; 96_000 * 2 * 2];
    for block in second.chunks_mut(1000 * 2) {
        p.process(block, 2);
    }
    let (a, b) = (left(&first), left(&second));
    // The click sits at 2.0 s on the timeline: 1.0 s into the 96 kHz stretch. It is masked
    // by the tone in the mix, so compare against a render of the tone alone.
    let (mut q, mut qc) = Processor::new(Arc::new(compile(&Project { tracks: vec![project.tracks[0].clone()] }, 96_000.0, Quality::Realtime)));
    qc.send(Cmd::Seek(1.0));
    qc.send(Cmd::Play);
    let mut tone_only = vec![0.0f32; 96_000 * 2 * 2];
    q.process(&mut tone_only, 2);
    let only_click: Vec<f32> = b.iter().zip(left(&tone_only)).map(|(x, t)| x - t).collect();
    let t = 1.0 + peak_time(&only_click, 96_000);
    assert!((t - 2.0).abs() < 0.1 / 96_000.0, "click after the switch at {t}");
    assert!((frequency(&a[4410..39_690], 44_100) - 500.0).abs() < 0.01);
    assert!((frequency(&b[9600..86_400], 96_000) - 500.0).abs() < 0.01);
    // The waveform is continuous across the switch: the last sample before and the first
    // after are both the sine near t = 1.0 s.
    let expect = |t: f64| 0.5 * (TAU * 500.0 * t).sin();
    assert!((a[44_099] as f64 - expect(44_099.0 / 44_100.0)).abs() < 1e-3);
    assert!((b[0] as f64 - expect(1.0)).abs() < 1e-3);
}

/// The CLAP host drives the test plugin, including a parameter change, and re-prepares it
/// when the rate changes.
#[test]
fn clap_plugin_processes_and_survives_rate_change() {
    let path = builtin_path().expect("the test plugin is built alongside the tests");
    let project = Project::one(Source::mono("s", 44_100, sine(44_100, 440.0, 0.5, 0.5)));
    let dry = render(&project, 48_000, None, &[]).unwrap();
    let unity = render(&project, 48_000, Some(Plugin::load(&path).unwrap()), &[]).unwrap();
    let quarter = render(&project, 48_000, Some(Plugin::load(&path).unwrap()), &[(GAIN_PARAM, 0.25)]).unwrap();
    assert!(dry.iter().any(|v| v.abs() > 0.4));
    assert!(dry.iter().zip(&unity).all(|(d, w)| d == w), "gain 1.0 is transparent");
    assert!(dry.iter().zip(&quarter).all(|(d, w)| (d * 0.25 - w).abs() < 1e-7), "gain 0.25 applied by the plugin");

    let (mut p, mut c) = Processor::new(Arc::new(compile(&project, 44_100.0, Quality::Realtime)));
    p.set_fx(Plugin::load(&path).unwrap()).unwrap();
    c.send(Cmd::Param(GAIN_PARAM, 0.5));
    c.send(Cmd::Play);
    let mut out = vec![0.0f32; 4410 * 2];
    p.process(&mut out, 2);
    p.reconfigure(Arc::new(compile(&project, 96_000.0, Quality::Realtime))).unwrap();
    let mut out = vec![0.0f32; 9600 * 2];
    p.process(&mut out, 2);
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!((peak - 0.25).abs() < 0.01, "plugin still at gain 0.5 after the rate change: peak {peak}");
}

/// A new plan is swapped in between blocks and the old one is handed back to be freed off
/// the processing path. Seamless looping ends blocks exactly at the project end.
#[test]
fn plan_swap_and_loop() {
    let a = Project::one(Source::mono("a", 48_000, vec![0.25; 4800]));
    let b = Project::one(Source::mono("b", 48_000, vec![0.5; 4800]));
    let (mut p, mut c) = Processor::new(Arc::new(compile(&a, 48_000.0, Quality::Realtime)));
    c.send(Cmd::Loop(true));
    c.send(Cmd::Play);
    let mut out = vec![0.0f32; 1000 * 2];
    p.process(&mut out, 2);
    assert!(out.iter().all(|v| *v == 0.25));
    c.send(Cmd::Plan(Arc::new(compile(&b, 48_000.0, Quality::Realtime))));
    // 12 000 frames spans the loop point (4 800) twice: no gap, no repeat.
    let mut out = vec![0.0f32; 12_000 * 2];
    for block in out.chunks_mut(700 * 2) {
        p.process(block, 2);
    }
    assert!(out.iter().all(|v| *v == 0.5), "new plan plays, loop has no gap");
    assert_eq!(c.collect_garbage(), 1, "old plan came back for disposal");
    assert!((p.pos() - (13_000 % 4800) as f64 / 48_000.0).abs() < 1e-9);
}
