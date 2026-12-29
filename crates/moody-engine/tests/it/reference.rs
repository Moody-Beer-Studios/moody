//! The mix held against a recording, equally loud (`reference.rs`), on the simulated device.

use crate::hear::{hear, mono, rms_db, splatter_db};
use crate::listen::{ABOVE, CLEAN, fx, sine};
use crate::simulated::Doc;
use moody_engine::sim::RATE;
use moody_engine::{Audio, Engine, Listen, Reference};
use std::sync::Arc;

/// `x` turned by `db`, as a recording at `rate`.
fn recording(x: &[f32], db: f64, rate: u32) -> Audio {
    let gain = 10f64.powf(db / 20.0) as f32;
    Audio::new(rate, vec![x.iter().map(|s| s * gain).collect()])
}

fn passage(audio: &Audio, from: f64, to: f64) -> Arc<Reference> {
    Arc::new(Reference::new(audio, from, to, RATE).expect("it is long enough"))
}

/// An engine that plays `mix`, with `reference` to hold it against.
fn holding(mix: Vec<f32>, reference: Arc<Reference>) -> Engine {
    let mut doc = Doc::of(mix);
    doc.track(None, true, |_| {});
    let mut engine = doc.engine();
    engine.set_reference(Some(reference));
    engine
}

/// The level of the last tenth of a second of `heard`.
fn level(heard: &[f32]) -> f64 {
    let x = mono(heard);
    rms_db(&x[x.len() - RATE as usize / 10..])
}

#[test]
fn a_reference_is_as_loud_as_the_mix_and_the_song_goes_on_where_it_was() {
    for ahead in [0, 200] {
        let mut engine = holding(sine(10.0), passage(&recording(&sine(4.0), -9.0, RATE), 0.0, 4.0));
        engine.set_anticipate(ahead);
        engine.play();
        let mut heard = engine.advance_heard(3.0);
        let mix = level(&heard);
        for _ in 0..2 {
            let at = engine.pos();
            assert!(engine.hear_reference(true));
            heard.extend(engine.advance_heard(0.6));
            engine.tick();
            assert!((level(&heard) - mix).abs() < 0.1, "{} for {mix}", level(&heard));
            let referred = engine.reference().unwrap();
            assert!((referred.gain_db.unwrap() - 9.0).abs() < 0.1, "{referred:?}");
            assert!(!engine.playing() && engine.pos() == at, "the song stands at {} and not at {at}", engine.pos());
            assert!(!engine.hear_reference(false));
            heard.extend(engine.advance_heard(0.6));
            engine.tick();
            assert!(engine.playing() && (engine.pos() - at - 0.6).abs() < 0.05, "from {at} it came to {}", engine.pos());
            assert!((level(&heard) - mix).abs() < 0.1);
        }
        hear("listen-reference", &format!("mix-and-reference-{ahead}"), &heard, RATE);
        let splatter = splatter_db(&mono(&heard), RATE, ABOVE);
        assert!(splatter < CLEAN, "ahead {ahead}: it clicks, {splatter:.1} dB");
    }
}

#[test]
fn a_reference_skips_the_masters_fx_and_goes_through_the_monitor_section_and_its_fx() {
    let mut doc = Doc::of(sine(4.0));
    doc.track(None, true, |_| {});
    doc.project.props.master.fx = vec![fx("utility", &[("gain", -30.0)])];
    let mut engine = doc.engine();
    engine.set_reference(Some(passage(&recording(&sine(4.0), 0.0, RATE), 0.0, 4.0)));
    // The mix was never heard: the reference is as it is.
    engine.hear_reference(true);
    let plain = level(&engine.advance_heard(0.5));
    assert_eq!(engine.reference().unwrap().gain_db, None);
    assert!((plain - rms_db(&sine(1.0))).abs() < 0.1, "{plain}");
    assert_eq!(engine.take_peak(), [0.0; 2], "the master's meter is the mix's");
    engine.set_listen(Listen { gain: 0.5, ..Listen::default() });
    engine.set_monitor_fx(vec![fx("utility", &[("gain", -12.0)])]);
    let through = level(&engine.advance_heard(0.5));
    assert!((through - plain + 18.02).abs() < 0.1, "{through} for {plain}");
}

#[test]
fn a_reference_is_not_turned_up_past_its_own_peaks() {
    // Quiet but for one peak at full level in every second.
    let mut x: Vec<f32> = sine(4.0).iter().map(|s| s * 0.1).collect();
    x.iter_mut().step_by(RATE as usize).skip(1).for_each(|s| *s = 0.7);
    let reference = passage(&Audio::new(RATE, vec![x]), 0.0, 4.0);
    let mut engine = holding(sine(4.0), reference.clone());
    engine.play();
    engine.advance(3.0);
    engine.hear_reference(true);
    let heard = engine.advance_heard(4.0);
    let referred = engine.reference().unwrap();
    assert!(referred.held_back, "{referred:?}");
    assert!((reference.true_peak() + referred.gain_db.unwrap() + 1.0).abs() < 1e-6, "{referred:?}");
    assert!(heard.iter().all(|s| s.abs() < 0.9));
}

#[test]
fn a_passage_repeats_and_stops_and_goes_on_from_where_it_stopped() {
    let mut x = vec![0.0; RATE as usize];
    x.extend(sine(1.0));
    x.extend(vec![0.0; RATE as usize]);
    // Recorded at another rate, and only its middle second chosen.
    let audio = Audio::new(RATE, vec![x]);
    let mut engine = holding(sine(4.0), passage(&audio, 1.0, 2.0));
    engine.hear_reference(true);
    let heard = engine.advance_heard(2.5);
    for part in mono(&heard).chunks(RATE as usize / 4) {
        assert!((rms_db(part) - rms_db(&sine(1.0))).abs() < 0.3, "it is the chosen second over and over");
    }
    engine.run_reference(false);
    engine.advance(0.5);
    let at = engine.reference().unwrap().secs;
    assert!((at - 0.5).abs() < 0.05, "{at}");
    let still = engine.advance_heard(0.5);
    assert!(still.iter().all(|s| *s == 0.0), "stopped, it is silent, and so is the mix");
    engine.run_reference(true);
    engine.advance(0.2);
    assert!((engine.reference().unwrap().secs - at - 0.2).abs() < 0.02);
}

#[test]
fn a_recording_at_another_rate_sounds_at_its_own_pitch_and_level() {
    let hz = |x: &[f32]| x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    let x: Vec<f32> = (0..88_200).map(|i| 0.5 * (std::f64::consts::TAU * 220.0 * i as f64 / 44_100.0).sin() as f32).collect();
    let mut engine = holding(sine(4.0), passage(&Audio::new(44_100, vec![x]), 0.0, 2.0));
    engine.hear_reference(true);
    let heard = mono(&engine.advance_heard(1.0));
    assert!(hz(&heard).abs_diff(220) <= 1, "{}", hz(&heard));
    assert!((rms_db(&heard[4800..]) - rms_db(&sine(1.0))).abs() < 0.1);
}

#[test]
fn another_passage_takes_over_without_a_click_and_starting_the_song_goes_back_to_the_mix() {
    let audio = recording(&sine(6.0), -9.0, RATE);
    let mut engine = holding(sine(10.0), passage(&audio, 0.0, 2.0));
    engine.play();
    let mut heard = engine.advance_heard(2.0);
    engine.hear_reference(true);
    heard.extend(engine.advance_heard(0.7));
    engine.set_reference(Some(passage(&audio, 3.0, 6.0)));
    heard.extend(engine.advance_heard(0.7));
    let mix = level(&heard[..2 * 2 * RATE as usize]);
    assert!((level(&heard) - mix).abs() < 0.1, "the other passage is matched as well");
    engine.play();
    heard.extend(engine.advance_heard(0.7));
    assert!(engine.playing() && !engine.reference().unwrap().heard);
    assert!((engine.pos() - 2.7).abs() < 0.05, "{}", engine.pos());
    let splatter = splatter_db(&mono(&heard), RATE, ABOVE);
    assert!(splatter < CLEAN, "it clicks, {splatter:.1} dB");
}

#[test]
fn a_standing_song_stays_where_it_is_and_a_reference_for_another_rate_is_not_heard() {
    let audio = recording(&sine(2.0), 0.0, RATE);
    let mut engine = holding(sine(4.0), passage(&audio, 0.0, 2.0));
    engine.seek(1.5);
    engine.advance(0.1);
    engine.hear_reference(true);
    engine.advance(0.5);
    engine.hear_reference(false);
    engine.advance(0.5);
    assert!(!engine.playing() && engine.pos() == 1.5);
    engine.set_reference(Some(Arc::new(Reference::new(&audio, 0.0, 2.0, 96_000).unwrap())));
    assert!(!engine.hear_reference(true));
    assert!(Reference::new(&audio, 1.8, 2.0, RATE).is_none(), "too short to tell its loudness");
}

#[test]
fn a_lost_device_goes_back_to_the_mix_and_starts_nothing() {
    let mut engine = holding(sine(9.0), passage(&recording(&sine(2.0), 0.0, RATE), 0.0, 2.0));
    engine.play();
    engine.advance(1.0);
    engine.hear_reference(true);
    engine.advance(0.5);
    engine.sim_unplug();
    engine.tick();
    engine.tick();
    engine.sim_plug();
    for _ in 0..3 {
        engine.tick();
    }
    assert!(!engine.reference().unwrap().heard);
    let heard = engine.advance_heard(0.5);
    assert!(!engine.playing() && heard.iter().all(|s| *s == 0.0), "nothing goes on by itself");
}

#[test]
fn a_song_asked_to_play_just_before_goes_on_and_one_stopped_meanwhile_does_not() {
    let mut engine = holding(sine(9.0), passage(&recording(&sine(2.0), 0.0, RATE), 0.0, 2.0));
    engine.play();
    engine.hear_reference(true);
    engine.advance(0.5);
    engine.hear_reference(false);
    engine.advance(0.5);
    engine.tick();
    assert!(engine.playing(), "the start was not yet told of");
    engine.hear_reference(true);
    engine.advance(0.5);
    engine.stop();
    engine.hear_reference(false);
    engine.advance(0.5);
    engine.tick();
    assert!(!engine.playing());
}

#[test]
fn a_render_made_meanwhile_is_the_songs() {
    let mut doc = Doc::of(sine(4.0));
    doc.track(None, true, |_| {});
    let render = || {
        let plan =
            moody_engine::compile(&doc.project, &doc.media, RATE as f64, moody_engine::Quality::Offline, &mut Default::default());
        moody_engine::render(Arc::new(plan), 0.0, 1.0)
    };
    let before = render();
    let mut engine = doc.engine();
    engine.set_reference(Some(passage(&recording(&vec![0.3; 96_000], 0.0, RATE), 0.0, 2.0)));
    engine.hear_reference(true);
    engine.advance(0.5);
    assert!(render() == before);
}
