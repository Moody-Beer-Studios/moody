//! An fx's level of its own, and what is heard of it to match that to what goes in
//! (`listening.rs`), on the simulated device.

use crate::hear::{hear, mono, rms_db, splatter_db};
use crate::listen::{ABOVE, CLEAN, fx, set, sine};
use crate::simulated::Doc;
use moody_engine::Engine;
use moody_engine::sim::RATE;
use moody_model::*;

/// A track that plays `x` through `slot`, and the engine that listens to the slot.
fn listening(x: Vec<f32>, slot: FxSlot, format: ChannelFormat) -> (Doc, TrackId, FxId, Engine) {
    let mut doc = Doc::of(x);
    let id = slot.id;
    let track = doc.track(None, true, |p| (p.fx, p.format) = (vec![slot], format));
    let mut engine = doc.engine();
    engine.listen_to(&[id]);
    (doc, track, id, engine)
}

/// The level of the last tenth of a second of `heard`.
fn level(heard: &[f32]) -> f64 {
    let x = mono(heard);
    rms_db(&x[x.len() - RATE as usize / 10..])
}

#[test]
fn a_level_set_by_what_was_heard_makes_an_fx_as_loud_as_what_goes_in() {
    for format in [ChannelFormat::Mono, ChannelFormat::Stereo] {
        let (mut doc, track, id, mut engine) = listening(sine(9.0), fx("utility", &[("gain", -12.0)]), format);
        assert_eq!(engine.louder(id), None, "nothing was heard yet");
        engine.play();
        let mut heard = engine.advance_heard(1.0);
        assert_eq!(engine.louder(id), None, "a second is not enough");
        heard.extend(engine.advance_heard(1.0));
        let louder = engine.louder(id).unwrap();
        assert!((louder + 12.0).abs() < 0.1, "{louder}");
        set(&mut doc, &mut engine, track, |p| p.fx[0].level_db = -louder);
        engine.listen_anew(id);
        assert_eq!(engine.louder(id), None, "it listens anew");
        heard.extend(engine.advance_heard(2.0));
        assert!(engine.louder(id).unwrap().abs() < 0.1, "{:?}", engine.louder(id));
        let with = level(&heard);
        // Bypassed, its level goes with it.
        for bypass in [true, false, true] {
            set(&mut doc, &mut engine, track, |p| p.fx[0].bypass = bypass);
            heard.extend(engine.advance_heard(0.5));
            assert!((level(&heard) - with).abs() < 0.1, "bypass {bypass}: {} for {with}", level(&heard));
        }
        hear("listen-matched", &format!("matched-{format:?}"), &heard, RATE);
        let splatter = splatter_db(&mono(&heard), RATE, ABOVE);
        assert!(splatter < CLEAN, "{format:?} clicks: {splatter:.1} dB");
    }
}

#[test]
fn what_goes_in_is_heard_as_late_as_an_fx_with_latency_makes_its_own() {
    // A limiter far under its ceiling only delays: in and out are the same passage, however it
    // goes up and down.
    let x: Vec<f32> = sine(6.0).iter().enumerate().map(|(i, x)| x * (0.2 + 0.8 * ((i / 4800) % 2) as f32)).collect();
    let (_, _, id, mut engine) = listening(x, fx("limiter", &[]), ChannelFormat::Stereo);
    engine.play();
    engine.advance(3.0);
    let louder = engine.louder(id).unwrap();
    assert!(louder.abs() < 0.01, "{louder}");
}

#[test]
fn silence_and_a_reverbs_tail_leave_the_reading_as_it_was() {
    let mut x = sine(4.0);
    x.extend(vec![0.0; 6 * RATE as usize]);
    let (_, _, id, mut engine) = listening(x, fx("reverb", &[("mix", 60.0)]), ChannelFormat::Stereo);
    engine.play();
    engine.advance(3.9);
    let before = engine.louder(id).unwrap();
    engine.advance(5.0);
    let after = engine.louder(id).unwrap();
    assert!((after - before).abs() < 0.5, "{before} became {after}");
}

#[test]
fn a_bypassed_fx_is_not_heard_and_what_it_is_listened_to_for_changes_no_sound() {
    let mut slot = fx("utility", &[("gain", -12.0)]);
    slot.bypass = true;
    let (mut doc, track, id, mut engine) = listening(sine(8.0), slot, ChannelFormat::Stereo);
    engine.play();
    engine.advance(2.0);
    assert_eq!(engine.louder(id), None);
    set(&mut doc, &mut engine, track, |p| p.fx[0].bypass = false);
    let heard = engine.advance_heard(2.0);
    assert!((level(&heard) - rms_db(&sine(1.0)) + 12.0).abs() < 0.1);
    assert!((engine.louder(id).unwrap() + 12.0).abs() < 0.1);
    engine.listen_to(&[]);
    assert_eq!(engine.louder(id), None);
}

#[test]
fn a_track_rendered_ahead_is_listened_to_as_well() {
    let mut doc = Doc::of(sine(10.0));
    let slot = fx("utility", &[("gain", 5.0)]);
    let id = slot.id;
    doc.track(None, true, |p| p.fx = vec![slot]);
    let mut engine = doc.engine();
    engine.set_anticipate(200);
    engine.play();
    engine.advance(1.0);
    engine.listen_to(&[id]);
    engine.advance(2.0);
    let louder = engine.louder(id).unwrap();
    assert!((louder - 5.0).abs() < 0.1, "{louder}");
}

#[test]
fn an_fxs_level_is_in_a_render_and_its_other_setting_is_not() {
    let render = |change: &dyn Fn(&mut FxSlot)| {
        let mut slot = fx("utility", &[]);
        change(&mut slot);
        let mut doc = Doc::of(sine(2.0));
        doc.track(None, true, |p| p.fx = vec![slot]);
        let plan =
            moody_engine::compile(&doc.project, &doc.media, RATE as f64, moody_engine::Quality::Offline, &mut Default::default());
        moody_engine::render(std::sync::Arc::new(plan), 0.0, 1.0)
    };
    let plain = render(&|_| {});
    let louder = render(&|slot| slot.level_db = 6.0);
    assert!((level(&louder) - level(&plain) - 6.0).abs() < 0.01);
    // B begins as A; then A is given a gain: B is what is heard until the two change places.
    let two = |slot: &mut FxSlot| {
        slot.go_between();
        slot.other.as_mut().unwrap().level_db = 6.0;
    };
    assert!(render(&two) == plain);
    let back = render(&|slot| {
        two(slot);
        slot.go_between();
        assert!(!slot.on_b);
    });
    assert!(back == louder);
}
