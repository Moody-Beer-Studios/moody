//! An fx heard with and without it, equally loud (`compare.rs`), on the simulated device.

use crate::hear::{hear, mono, rms_db, splatter_db};
use crate::listen::{ABOVE, CLEAN, fx, set, sine};
use crate::simulated::Doc;
use moody_engine::Engine;
use moody_engine::sim::RATE;
use moody_model::*;

/// A track that plays `x` through `slot`, and the engine that compares the slot.
fn comparing(x: Vec<f32>, slot: FxSlot, format: ChannelFormat) -> (Doc, TrackId, Engine) {
    let mut doc = Doc::of(x);
    let id = slot.id;
    let track = doc.track(None, true, |p| (p.fx, p.format) = (vec![slot], format));
    let mut engine = doc.engine();
    engine.compare(Some(id));
    (doc, track, engine)
}

fn gain(engine: &Engine) -> f64 {
    engine.compared().unwrap().gain_db.expect("enough was heard")
}

/// The level of the last tenth of a second of `heard`.
fn level(heard: &[f32]) -> f64 {
    let x = mono(heard);
    rms_db(&x[x.len() - RATE as usize / 10..])
}

#[test]
fn without_an_fx_is_as_loud_as_with_it_and_going_between_them_does_not_click() {
    for format in [ChannelFormat::Mono, ChannelFormat::Stereo] {
        let (_, _, mut engine) = comparing(sine(8.0), fx("utility", &[("gain", -12.0)]), format);
        assert_eq!(engine.compared().unwrap().gain_db, None, "nothing was heard yet");
        engine.play();
        let mut heard = engine.advance_heard(2.0);
        let with = level(&heard);
        assert!((gain(&engine) + 12.0).abs() < 0.1, "{}", gain(&engine));
        for without in [true, false, true] {
            engine.compare_without(without);
            heard.extend(engine.advance_heard(0.5));
            assert!((level(&heard) - with).abs() < 0.1, "without {without}: {} for {with}", level(&heard));
        }
        // It ends while the plain sound is heard: the fx comes back in a glide.
        engine.compare(None);
        assert_eq!(engine.compared(), None);
        for _ in 0..5 {
            heard.extend(engine.advance_heard(0.1));
            engine.tick();
        }
        assert!((level(&heard) - with).abs() < 0.1);
        hear("listen-compare", &format!("compare-{format:?}"), &heard, RATE);
        let splatter = splatter_db(&mono(&heard), RATE, ABOVE);
        assert!(splatter < CLEAN, "{format:?} clicks: {splatter:.1} dB");
    }
}

#[test]
fn the_plain_sound_is_as_late_as_an_fx_with_latency_makes_its_own() {
    // A limiter far under its ceiling only delays: with and without are the same frames.
    let (_, _, mut engine) = comparing(sine(6.0), fx("limiter", &[]), ChannelFormat::Stereo);
    engine.play();
    let plain = engine.advance_heard(3.0);
    assert!(gain(&engine).abs() < 0.01, "{}", gain(&engine));
    engine.stop();
    engine.advance(1.0);
    engine.seek(0.0);
    engine.play();
    let mut again = engine.advance_heard(1.0);
    engine.compare_without(true);
    again.extend(engine.advance_heard(1.0));
    engine.compare_without(false);
    again.extend(engine.advance_heard(1.0));
    let most = plain.iter().zip(&again).fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(most < 1e-3, "they are {most} apart");
}

#[test]
fn silence_and_a_reverbs_tail_leave_the_gain_as_it_was() {
    let mut x = sine(4.0);
    x.extend(vec![0.0; 6 * RATE as usize]);
    let (_, _, mut engine) = comparing(x, fx("reverb", &[("mix", 60.0)]), ChannelFormat::Stereo);
    engine.play();
    engine.advance(3.9);
    let before = gain(&engine);
    engine.compare_without(true);
    engine.advance(5.0);
    assert!((gain(&engine) - before).abs() < 0.5, "{before} became {}", gain(&engine));
}

#[test]
fn a_bypassed_fx_runs_while_it_is_compared_and_is_bypassed_again_after() {
    let mut slot = fx("utility", &[("gain", -12.0)]);
    slot.bypass = true;
    let (_, _, mut engine) = comparing(sine(8.0), slot, ChannelFormat::Stereo);
    engine.play();
    let heard = engine.advance_heard(2.0);
    let dry = rms_db(&sine(1.0));
    assert!((level(&heard) - dry + 12.0).abs() < 0.1, "{} for {dry}", level(&heard));
    engine.compare(None);
    engine.tick();
    let heard = engine.advance_heard(0.5);
    assert!((level(&heard) - dry).abs() < 0.1, "{} for {dry}", level(&heard));
}

#[test]
fn it_goes_on_across_edits_and_a_change_of_the_fx_is_matched_again() {
    let (mut doc, track, mut engine) = comparing(sine(20.0), fx("utility", &[("gain", -12.0)]), ChannelFormat::Stereo);
    engine.play();
    engine.advance(2.0);
    engine.compare_without(true);
    set(&mut doc, &mut engine, track, |p| {
        let FxKind::Builtin { params, .. } = &mut p.fx[0].kind else { unreachable!() };
        params.insert("gain".into(), 3.0);
    });
    assert!(engine.compared().unwrap().without, "an edit does not end it");
    engine.advance(6.0);
    assert!((gain(&engine) - 3.0).abs() < 0.1, "{}", gain(&engine));
}

#[test]
fn a_track_rendered_ahead_is_compared_at_once() {
    let mut doc = Doc::of(sine(10.0));
    let slot = fx("utility", &[("gain", -12.0)]);
    let id = slot.id;
    doc.track(None, true, |p| p.fx = vec![slot]);
    let mut engine = doc.engine();
    engine.set_anticipate(200);
    engine.play();
    let mut heard = engine.advance_heard(1.0);
    engine.compare(Some(id));
    heard.extend(engine.advance_heard(3.0));
    assert!((gain(&engine) + 12.0).abs() < 0.1);
    engine.compare_without(true);
    heard.extend(engine.advance_heard(0.5));
    assert!(splatter_db(&mono(&heard), RATE, ABOVE) < CLEAN, "{}", splatter_db(&mono(&heard), RATE, ABOVE));
}

#[test]
fn a_render_never_has_the_plain_sound() {
    let (doc, _, mut engine) = comparing(sine(4.0), fx("utility", &[("gain", -12.0)]), ChannelFormat::Stereo);
    engine.play();
    engine.advance(2.0);
    engine.compare_without(true);
    engine.advance(0.5);
    let plan =
        moody_engine::compile(&doc.project, &doc.media, RATE as f64, moody_engine::Quality::Offline, &mut Default::default());
    let rendered = moody_engine::render(std::sync::Arc::new(plan), 1.0, 2.0);
    let first = &rendered[..2 * RATE as usize / 10];
    // The utility's own −12 dB, and nothing turned to match.
    assert!((rms_db(&mono(first)) - (rms_db(&sine(1.0)) - 12.0)).abs() < 0.1);
}
