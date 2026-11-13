//! The engine's audio callback allocates nothing with a hosted plug-in, CLAP or VST3, in the graph, through
//! parameter changes, restarts, channel formats, idling, seeks and edits. In a binary of its own because the
//! checking allocator aborts the process on a violation.
//!
//! Only the host's side is checked: the plug-in library has its own allocator.

mod common;

use assert_no_alloc::AllocDisabler;
use common::studio::*;
use common::*;
use serde_json::json;

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

#[test]
fn the_mix_path_with_a_hosted_plugin_never_allocates_on_the_audio_thread() {
    let mut s = Studio::new();
    let a = s.track(s.noise, |_| {});
    let fx = s.add_gain(a);
    let b = s.track(s.dc, |_| {});
    s.act("fx.add", json!({ "kind": "clap:moody.test.mono", "track": b.to_string() }));
    s.act("fx.add", json!({ "kind": GAIN_ID, "track": "master" }));
    s.engine.set_loop(Some((0.0, 1.0)));
    for n in 0..30 {
        if n % 10 == 5 {
            s.engine.stop();
        } else if n % 10 == 0 {
            s.engine.play();
        }
        // Values from the main thread while playing and while idle, a latency change and a
        // restart, which take the slot out of the plan and back.
        s.plugins.set_param(fx, PARAM_GAIN, 0.5 + n as f64 * 0.05);
        if n % 7 == 3 {
            s.plugins.set_param(fx, PARAM_LATENCY, 32.0 * n as f64);
        }
        if n % 9 == 4 {
            s.plugins.set_param(fx, PARAM_RESTART, 1.0);
        }
        if n % 6 == 2 {
            s.act("track.toggle_phase", json!({}));
        }
        // Mono and back, which lays the plug-in out again (E-8).
        if n % 11 == 6 {
            let format = if n % 22 < 11 { "mono" } else { "stereo" };
            s.act("track.set_format", json!({ "format": format, "track": a.to_string() }));
            s.act("track.set_format", json!({ "format": format, "track": b.to_string() }));
        }
        if n == 12 {
            s.act("fx.remove", json!({ "fx": fx.to_string() }));
        }
        if n == 13 {
            s.act("edit.undo", json!({}));
        }
        if n % 8 == 1 {
            s.engine.seek(0.25);
        }
        s.wait(0.02);
    }
    assert!(s.engine.take_peak()[0] > 0.0);
    assert_eq!(s.value(fx, PARAM_THREAD_ERRORS), Some(0.0));
    assert!(s.value(fx, PARAM_ACTIVATIONS).unwrap() >= 2.0, "it was restarted");
}

#[test]
fn the_mix_path_with_a_hosted_vst3_plugin_never_allocates_on_the_audio_thread() {
    let mut s = Studio::new();
    let a = s.track(s.noise, |_| {});
    let fx = s.add(a, VST3);
    let b = s.track(s.dc, |_| {});
    s.act("fx.add", json!({ "kind": format!("vst3:{}", common::vst3::MONO), "track": b.to_string() }));
    s.act("fx.add", json!({ "kind": format!("vst3:{}", common::vst3::SPLIT), "track": "master" }));
    s.engine.set_loop(Some((0.0, 1.0)));
    for n in 0..30 {
        if n % 10 == 5 {
            s.engine.stop();
        } else if n % 10 == 0 {
            s.engine.play();
        }
        // Values from the main thread while playing and while idle, edits in the controller,
        // a latency change and a restart, which take the slot out of the plan and back.
        s.plugins.set_param(fx, PARAM_GAIN, VST3.value(0.5 + n as f64 * 0.05));
        if n % 5 == 1 {
            s.plugins.set_param(fx, common::vst3::PARAM_POKE, VST3.value(0.75));
        }
        if n % 7 == 3 {
            s.plugins.set_param(fx, PARAM_LATENCY, 32.0 * n as f64);
        }
        if n % 9 == 4 {
            s.plugins.set_param(fx, PARAM_RESTART, 1.0);
        }
        if n % 6 == 2 {
            s.act("track.toggle_phase", json!({}));
        }
        // Mono and back, which lays the plug-in out again (E-8).
        if n % 11 == 6 {
            let format = if n % 22 < 11 { "mono" } else { "stereo" };
            s.act("track.set_format", json!({ "format": format, "track": a.to_string() }));
            s.act("track.set_format", json!({ "format": format, "track": b.to_string() }));
        }
        if n == 12 {
            s.act("fx.remove", json!({ "fx": fx.to_string() }));
        }
        if n == 13 {
            s.act("edit.undo", json!({}));
        }
        if n % 8 == 1 {
            s.engine.seek(0.25);
        }
        s.wait(0.02);
    }
    assert!(s.engine.take_peak()[0] > 0.0);
    assert_eq!(s.value(fx, PARAM_THREAD_ERRORS), Some(0.0));
    assert!(s.value(fx, PARAM_ACTIVATIONS).unwrap() >= 2.0, "it was restarted");
}

#[test]
fn the_mix_path_never_allocates_on_the_audio_thread_while_plugins_load() {
    let mut s = Studio::with(slow(), moody_core::Session::new(moody_model::Project::new()));
    let a = s.track(s.noise, |_| {});
    s.engine.set_loop(Some((0.0, 1.0)));
    s.engine.play();
    s.wait(0.02);
    for g in [CLAP, VST3] {
        s.act_now("fx.add", json!({ "kind": g.key, "track": a.to_string() }));
    }
    // Played through both loads, each slot passing the sound through and then swapped in.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while s.plugins.loading().is_some() || s.plugins.load_due() {
        assert!(std::time::Instant::now() < deadline);
        s.wait(0.02);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    for _ in 0..5 {
        s.wait(0.02);
    }
    assert!(s.fx(a).iter().all(|f| s.plugins.is_running(f.id)));
    assert!(s.engine.take_peak()[0] > 0.0);
}
