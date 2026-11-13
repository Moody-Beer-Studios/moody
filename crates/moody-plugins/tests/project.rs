//! A plug-in in a project: in a chain, heard, rendered, saved, duplicated, missing, restarted,
//! removed and brought back, as the window drives it.

mod common;

use common::studio::*;
use common::*;
use moody_core::{Session, Store};
use moody_model::*;
use serde_json::json;

/// Close enough for sums of floats.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

/// The middle of a second, clear of fades and latency.
const MID: usize = RATE as usize / 2;

#[test]
fn a_plugin_in_a_chain_changes_the_render_as_its_gain_says() {
    let mut s = Studio::new();
    let track = s.track(s.dc, |_| {});
    assert!(near(s.render()[MID], 1.0));
    let fx = s.add_gain(track);
    assert!(s.plugins.is_running(fx));
    assert_eq!(s.fx(track)[0].kind.name(), "Test Gain");
    assert!(near(s.render()[MID], 1.0), "unity by default");
    s.session.mark_saved();
    s.plugins.set_param(fx, PARAM_GAIN, 0.5);
    // The engine is stopped: the value reaches the plug-in while it idles.
    s.wait(0.01);
    assert_eq!(s.value(fx, PARAM_GAIN), Some(0.5));
    assert!(s.session.dirty(), "a plug-in's new settings are a change to the project");
    let render = s.render();
    assert!(near(render[MID], 0.5), "{}", render[MID]);
    // A render is the same every time and leaves the running instance as it was.
    assert_eq!(s.render(), render);
    assert_eq!(s.value(fx, PARAM_GAIN), Some(0.5));
    assert_eq!(s.value(fx, PARAM_ACTIVATIONS), Some(1.0), "the render made its own instance");
    // Heard, too.
    s.engine.play();
    let heard = left(&s.wait(0.6));
    assert!(near(heard[MID], 0.5));
    assert_eq!(s.value(fx, PARAM_THREAD_ERRORS), Some(0.0), "every call came on the thread CLAP wants");
}

#[test]
fn settings_survive_save_load_and_render() {
    let mut s = Studio::new();
    let track = s.track(s.dc, |_| {});
    let fx = s.add_gain(track);
    s.plugins.set_param(fx, PARAM_GAIN, 0.25);
    s.wait(0.01);
    // What the window's save does.
    let dir = tempfile::tempdir().unwrap();
    let store = Store::create(&dir.path().join("Song")).unwrap();
    s.plugins.store_states(&mut s.session);
    store.save(s.session.project()).unwrap();
    s.session.mark_saved();
    assert!(!s.session.dirty());
    let FxKind::Plugin { state, .. } = &s.fx(track)[0].kind else { panic!("not a plug-in") };
    assert!(state.is_some(), "the state is in the document");

    // Another Moody opens it, with the plug-in installed where it is installed there.
    let (_, project) = Store::open(store.dir()).unwrap();
    let (plugin_dir, _) = plugins();
    let mut other = Studio::with(plugin_dir, Session::new(project));
    assert!(near(other.render()[MID], 0.25), "a render from the document's state");
    assert_eq!(other.value(fx, PARAM_GAIN), Some(0.25), "the running instance has it too");
    other.engine.play();
    assert!(near(left(&other.wait(0.6))[MID], 0.25));
    // Nothing changed, so nothing is written.
    other.plugins.store_states(&mut other.session);
    assert_eq!(other.session.project().to_json(), std::fs::read_to_string(store.document()).unwrap());
}

#[test]
fn a_duplicated_track_keeps_the_plugin_settings() {
    let mut s = Studio::new();
    let track = s.track(s.dc, |_| {});
    let fx = s.add_gain(track);
    s.plugins.set_param(fx, PARAM_GAIN, 0.5);
    s.wait(0.01);
    s.act("track.duplicate", json!({}));
    let tracks = &s.session.project().compositions[0].tracks;
    assert_eq!(tracks.len(), 2);
    let copy = tracks[1].props.fx[0].id;
    assert_ne!(copy, fx);
    assert_eq!(s.value(copy, PARAM_GAIN), Some(0.5));
    assert!(near(s.render()[MID], 1.0), "two tracks at half");
    // Settings of the copy are its own.
    s.plugins.set_param(copy, PARAM_GAIN, 2.0);
    s.wait(0.01);
    assert_eq!(s.value(fx, PARAM_GAIN), Some(0.5));
    assert!(near(s.render()[MID], 2.5));
}

#[test]
fn a_missing_plugin_passes_the_sound_and_its_slot_comes_back_as_it_was() {
    let mut s = Studio::new();
    let missing = FxSlot::new(FxKind::Plugin {
        format: PluginFormat::Clap,
        id: "com.nobody.verb".into(),
        name: "Verb".into(),
        state: Some("c29tZXRoaW5nIG9ubHkgVmVyYiByZWFkcw==".into()),
    });
    let synth = FxSlot::new(FxKind::plugin(PluginFormat::Clap, "moody.test.synth", "Test Synth"));
    let track = s.track(s.dc, |p| p.fx = vec![missing.clone(), synth.clone()]);
    let dir = tempfile::tempdir().unwrap();
    let store = Store::create(&dir.path().join("Song")).unwrap();
    store.save(s.session.project()).unwrap();
    let bytes = std::fs::read(store.document()).unwrap();

    let (_, project) = Store::open(store.dir()).unwrap();
    let (plugin_dir, _) = plugins();
    let mut s = Studio::with(plugin_dir, Session::new(project));
    s.frame();
    assert!(near(s.render()[MID], 1.0), "passed through");
    s.engine.play();
    assert!(near(left(&s.wait(0.6))[MID], 1.0));
    let why = s.plugins.why_missing(&missing).unwrap();
    assert!(why.contains("Verb") && why.contains("not installed"), "{why}");
    assert!(s.plugins.is_missing(&synth));
    assert!(s.plugins.why_missing(&synth).unwrap().contains("instrument"));
    assert!(s.messages.iter().any(|m| m.contains("Verb")), "the user is told: {:?}", s.messages);
    assert!(!s.plugins.is_missing(&FxSlot::new(FxKind::builtin("utility"))));
    // Edits elsewhere and saves leave the slot alone.
    s.session.view_mut().selection.tracks = [track].into();
    s.act("track.toggle_phase", json!({}));
    s.act("track.toggle_phase", json!({}));
    s.plugins.store_states(&mut s.session);
    store.save(s.session.project()).unwrap();
    assert_eq!(std::fs::read(store.document()).unwrap(), bytes, "byte for byte");
    assert_eq!(s.fx(track), [missing, synth]);
}

/// A track of noise through the test gain, and the same noise inverted on a track without
/// fx: they cancel only if the plug-in's latency is made up for.
fn null_pair(s: &mut Studio) -> FxId {
    let a = s.track(s.noise, |_| {});
    let fx = s.add_gain(a);
    s.track(s.noise, |p| p.phase = true);
    fx
}

/// Whether nine in ten samples are `value`: a loop's edges have fades.
fn mostly(samples: &[f32], value: f32) -> bool {
    samples.iter().filter(|x| near(**x, value)).count() * 10 >= samples.len() * 9
}

fn silent(samples: &[f32]) -> bool {
    samples.iter().all(|x| x.abs() < 1e-6)
}

#[test]
fn the_latency_a_plugin_reports_is_compensated() {
    let mut s = Studio::new();
    let fx = null_pair(&mut s);
    assert_eq!(s.plugins.with_handle(fx, |h| h.latency()), Some(LATENCY));
    let render = s.render();
    assert!(silent(&render), "the render nulls");
    assert!(render.len() == RATE as usize);
    s.engine.play();
    let heard = left(&s.wait(1.2));
    assert!(silent(&heard), "playback nulls");
    // Not inverted, the copy adds to it instead.
    s.act("track.toggle_phase", json!({}));
    assert!(!silent(&s.render()));
}

#[test]
fn a_latency_change_after_instantiation_is_followed() {
    let mut s = Studio::new();
    let fx = null_pair(&mut s);
    s.engine.play();
    s.wait(0.1);
    s.plugins.set_param(fx, PARAM_LATENCY, 1000.0);
    // The new latency asks for a restart; the slot is left out of the plan until the audio
    // thread has let go of it, then prepared again and put back.
    for _ in 0..4 {
        s.wait(0.01);
    }
    assert_eq!(s.plugins.with_handle(fx, |h| h.latency()), Some(1000));
    assert_eq!(s.value(fx, PARAM_ACTIVATIONS), Some(2.0));
    s.engine.seek(0.0);
    s.wait(0.0);
    assert!(silent(&left(&s.wait(1.2))), "playback nulls with the new latency");
    assert!(silent(&s.render()), "and so does a render");
    assert_eq!(s.value(fx, PARAM_THREAD_ERRORS), Some(0.0));
}

#[test]
fn a_restart_request_is_honoured_while_playing() {
    let mut s = Studio::new();
    let track = s.track(s.dc, |_| {});
    let fx = s.add_gain(track);
    s.plugins.set_param(fx, PARAM_GAIN, 0.5);
    s.engine.set_loop(Some((0.0, 1.0)));
    s.engine.play();
    s.wait(0.1);
    for n in 0..3 {
        s.plugins.set_param(fx, PARAM_RESTART, 1.0);
        for _ in 0..4 {
            s.wait(0.05);
        }
        assert_eq!(s.value(fx, PARAM_ACTIVATIONS), Some(2.0 + n as f64));
    }
    let heard = left(&s.wait(0.3));
    assert!(mostly(&heard, 0.5), "plays on as it did");
    assert_eq!(s.value(fx, PARAM_GAIN), Some(0.5), "a restart keeps the settings");
    assert_eq!(s.value(fx, PARAM_THREAD_ERRORS), Some(0.0));
}

#[test]
fn removing_the_slot_while_playing_and_undoing_is_safe() {
    let mut s = Studio::new();
    let track = s.track(s.dc, |_| {});
    let fx = s.add_gain(track);
    s.plugins.set_param(fx, PARAM_GAIN, 0.5);
    s.engine.set_loop(Some((0.0, 1.0)));
    s.engine.play();
    s.wait(0.1);
    for _ in 0..3 {
        s.act("fx.remove", json!({ "fx": fx.to_string() }));
        s.wait(0.05);
        assert!(mostly(&left(&s.wait(0.05)), 1.0), "gone from the sound");
        assert!(!s.plugins.is_running(fx), "and let go of once the audio thread gave it back");
        s.act("edit.undo", json!({}));
        assert!(s.plugins.is_running(fx));
        s.wait(0.05);
        assert!(mostly(&left(&s.wait(0.05)), 0.5), "back, with its settings");
        assert_eq!(s.value(fx, PARAM_GAIN), Some(0.5));
    }
}

#[test]
fn adding_a_plugin_is_one_undo_step_and_unknown_ones_are_refused() {
    let mut s = Studio::new();
    let track = s.track(s.dc, |_| {});
    let fx = s.add_gain(track);
    s.plugins.set_param(fx, PARAM_GAIN, 3.0);
    s.wait(0.01);
    s.act("edit.undo", json!({}));
    assert!(s.fx(track).is_empty());
    s.wait(0.01);
    assert!(!s.plugins.is_running(fx));
    s.act("edit.redo", json!({}));
    assert_eq!(s.fx(track)[0].id, fx);
    assert_eq!(s.value(fx, PARAM_GAIN), Some(3.0), "it comes back as it went");
    assert!(near(s.render()[MID], 3.0));

    let refused = |s: &mut Studio, args| match s.session.run("fx.add", args) {
        Err(moody_core::Error::Refused(why)) => why,
        other => panic!("not refused: {other:?}"),
    };
    let why = refused(&mut s, json!({ "kind": "clap:com.nobody.verb" }));
    assert!(why.contains("no installed plug-in"), "{why}");
    assert!(refused(&mut s, json!({ "kind": "clap:moody.test.synth" })).contains("no installed plug-in"), "not an effect");
    let set = s.session.run("fx.set_param", json!({ "fx": fx.to_string(), "param": "gain", "value": 1.0 }));
    assert!(matches!(set, Err(moody_core::Error::Refused(_))));
    let names: Vec<String> = s.plugins.effects().iter().map(|e| format!("{} {}", e.key, e.vendor)).collect();
    assert_eq!(
        names,
        ["utility Moody", "clap:moody.test.gain Moody", "clap:moody.test.many Moody", "clap:moody.test.mono Moody"]
    );
}
