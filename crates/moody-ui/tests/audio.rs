//! Outputs per track (T-5), the monitor section (X-8) and choosing the audio devices, in
//! the window, on simulated devices of 2, 4 and 8 outputs, one that fails to open and one
//! that goes away. Nothing real is opened and nothing plays.

mod rig;
use eframe::egui::{Key, pos2};
use moody_engine::SimSpec;
use moody_model::Output;
use rig::*;

fn devices() -> Vec<SimSpec> {
    vec![SimSpec::new("Speakers", 2, 2), SimSpec::new("Quad", 4, 2), SimSpec::new("Helix", 8, 8), SimSpec::broken("Broken", 4, 2)]
}

/// Two tracks of a constant (0.5 and 0.25), on the simulated devices.
fn rig(test: &str) -> Rig {
    let paths = vec![flat(&format!("{test}-one.wav"), 0.5), flat(&format!("{test}-two.wav"), 0.25)];
    Rig::with_devices(test, paths, devices())
}

/// The peak of each of `channels` outputs of what was heard, past the first 10 ms.
fn peaks(heard: &[f32], channels: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; channels];
    for frame in heard[480 * channels..].chunks_exact(channels) {
        for (o, s) in out.iter_mut().zip(frame) {
            *o = o.max(s.abs());
        }
    }
    out
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// Every text the window drew, the status line's among them.
fn status(rig: &Rig) -> Vec<String> {
    rig.texts().into_iter().map(|(_, t)| t).collect()
}

/// Chooses the output device `name` from the palette, as the menu bar does.
fn choose_output(rig: &mut Rig, name: &str) {
    rig.app.run_menu("audio.choose_output");
    rig.frame(vec![], NONE);
    rig.text(name);
    rig.key(Key::Enter, NONE);
}

#[test]
fn a_strip_s_output_row_sends_a_track_to_outputs_of_its_own_and_they_play_there() {
    let mut rig = rig("audio-strip-output");
    choose_output(&mut rig, "Quad");
    assert_eq!(rig.app.output_device_in_use(), Some(("Quad".into(), 4)));
    rig.open_mixer();
    assert_eq!(rig.texts_in(rig.strip(1).output), ["→ Master"]);
    assert_eq!(rig.texts_in(rig.master().output), ["→ 1–2"]);
    rig.click(rig.strip(1).output.center(), NONE);
    let choices = rig.app.palette_choices().unwrap();
    assert_eq!(choices[..3], ["Master", "Outputs 1–2", "Outputs 3–4"], "{choices:?}");
    assert!(choices.contains(&"Output 4".to_string()) && !choices.contains(&"Output 5".to_string()), "Quad has 4: {choices:?}");
    rig.text("outputs 3");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.tracks()[1].props.output, Some(Output::pair(3)));
    assert_eq!(rig.undo_title(), Some("Set the outputs tracks play to".into()));
    assert_eq!(rig.texts_in(rig.strip(1).output), ["→ 3–4"]);

    rig.key(Key::Space, NONE);
    rig.wait(0.1);
    let heard = peaks(&rig.app.hear_all_outputs(0.5), 4);
    assert!(near(heard[0], 0.5) && near(heard[1], 0.5), "the mix on 1–2: {heard:?}");
    assert!(near(heard[2], 0.25) && near(heard[3], 0.25), "two on 3–4: {heard:?}");
}

#[test]
fn outputs_the_device_lacks_play_through_the_master_and_the_window_says_so() {
    let mut rig = rig("audio-missing-output");
    rig.on_track(1, "track.set_output", serde_json::json!({ "to": "3-4" }));
    let name = rig.tracks()[1].props.name.clone();
    let says = format!("{name}: outputs 3–4 are not on Speakers (2 outputs); it plays through the master");
    assert!(status(&rig).iter().any(|t| t.contains(&says)), "{:?}", status(&rig));
    rig.key(Key::Space, NONE);
    rig.wait(0.1);
    let heard = peaks(&rig.app.hear_all_outputs(0.5), 2);
    assert!(near(heard[0], 0.75), "both in the mix: {heard:?}");
    // On a device that has them, the notice goes.
    choose_output(&mut rig, "Helix");
    assert!(!status(&rig).iter().any(|t| t.contains("are not on")), "{:?}", status(&rig));
}

#[test]
fn a_track_in_a_folder_plays_through_it_and_chooses_no_outputs() {
    let mut rig = rig("audio-folder-output");
    let folder = rig.tracks()[0].id;
    rig.on_track(1, "track.move_into", serde_json::json!({ "parent": folder.to_string() }));
    rig.open_mixer();
    let child = rig.strip(1);
    assert_eq!(rig.texts_in(child.output), [format!("→ {}", rig.tracks()[0].props.name)]);
    rig.click(child.output.center(), NONE);
    assert!(rig.app.palette().is_none(), "nothing to choose");
    let why = rig.app.session_mut().run("track.set_output", serde_json::json!({ "to": "3-4" }));
    assert!(why.is_err());
}

#[test]
fn the_monitor_strip_dims_monos_and_mutes_what_is_heard_and_not_the_master() {
    let mut rig = rig("audio-monitor");
    rig.open_mixer();
    let monitor = rig.mixer().monitor;
    assert_eq!(
        rig.texts_in(monitor.rect),
        ["Dim", "Mono", "Swap", "Mute", "+ fx", "6", "0", "12", "24", "∞", "0.0 dB", "Monitor"]
    );
    let undo = rig.undo_title();
    rig.key(Key::Space, NONE);
    rig.wait(0.1);
    let full = peaks(&rig.listen(0.5), 2)[0];
    rig.click(monitor.buttons[0].center(), NONE);
    assert_eq!(rig.app.monitor_state().1, [true, false, false, false]);
    rig.wait(0.1);
    let dimmed = peaks(&rig.listen(0.5), 2)[0];
    assert!(near(dimmed, full * 0.1), "20 dB down: {dimmed} of {full}");
    assert!(rig.app.master_meter().db[0] > -3.0, "the master's meter reads the mix as rendered");
    rig.click(monitor.buttons[0].center(), NONE);
    rig.click(monitor.buttons[3].center(), NONE);
    rig.wait(0.1);
    assert_eq!(peaks(&rig.listen(0.5), 2)[0], 0.0, "muted");
    rig.click(monitor.buttons[3].center(), NONE);
    // The level: dragged on the faders' law, a double click back to 0 dB.
    let (foot, top) = (monitor.fader.bottom() - 8.0, monitor.fader.top() + 8.0);
    let cap = |db: f64| pos2(monitor.fader.center().x + 8.0, foot - (foot - top) * moody_ui::fader_pos(db) as f32);
    rig.drag(cap(0.0), cap(-12.0), NONE);
    let level = rig.app.monitor_state().0;
    assert!((level + 12.0).abs() < 0.5, "{level}");
    assert!(rig.texts_in(rig.mixer().monitor.level)[0].starts_with("−1"), "{:?}", rig.texts_in(rig.mixer().monitor.level));
    rig.click(cap(level), NONE);
    rig.click(cap(level), NONE);
    assert_eq!(rig.app.monitor_state().0, 0.0);
    // None of it is the document's.
    assert_eq!(rig.undo_title(), undo);
    let kept = std::fs::read_to_string(Rig::home("audio-monitor").join("settings.json")).unwrap();
    assert!(kept.contains("\"monitor\"") && kept.contains("\"level_db\": 0.0"), "{kept}");
}

#[test]
fn monitor_fx_are_heard_on_the_monitors_alone_kept_for_the_machine_and_never_rendered() {
    let mut rig = rig("audio-monitor-fx");
    rig.open_mixer();
    let undo = rig.undo_title();
    rig.click(rig.mixer().monitor.fx_add.center(), NONE);
    assert_eq!(rig.app.palette_choices().unwrap()[..2], ["EQ".to_string(), "Compressor".to_string()]);
    rig.text("utility");
    rig.key(Key::Enter, NONE);
    rig.wait(0.05);
    let monitor = rig.mixer().monitor;
    assert_eq!(monitor.fx.len(), 1);
    let fx = monitor.fx[0].0;
    assert!(rig.texts_in(monitor.fx[0].1).contains(&"Utility".to_string()), "{:?}", rig.texts_in(monitor.rect));
    // Its panel opens beside the master, as the master's do, and works as theirs does.
    assert_eq!(rig.app.open_fx(), Some(fx));
    let panel = rig.mixer().params.expect("the panel is open");
    assert!(panel.rect.right() < rig.master().rect.left(), "{:?}", panel.rect);
    rig.key(Key::Space, NONE);
    rig.wait(0.1);
    let full = peaks(&rig.listen(0.5), 2)[0];
    rig.app.run_menu_with("fx.set_param", serde_json::json!({ "fx": fx.to_string(), "param": "gain", "value": -6.0206 }));
    rig.wait(0.1);
    let lower = peaks(&rig.listen(0.5), 2)[0];
    assert!(near(lower, full * 0.5), "heard on the monitors: {lower} of {full}");
    assert!(rig.app.master_meter().db[0] > -3.0, "not on the master's meter");
    // The document knows nothing of it.
    assert_eq!(rig.undo_title(), undo);
    assert!(rig.tracks().iter().all(|t| t.props.fx.is_empty()));
    assert!(rig.app.session().project().compositions[0].props.master.fx.is_empty());
    let kept = std::fs::read_to_string(Rig::home("audio-monitor-fx").join("settings.json")).unwrap();
    assert!(kept.contains("\"monitor_fx\"") && kept.contains("utility") && kept.contains("-6.02"), "{kept}");
    // A render of the master is the mix, without it.
    rig.key(Key::Space, NONE);
    rig.app.run_menu("render.master");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while rig.app.rendering() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.frame(vec![], NONE);
    }
    let path = rig.app.render_results()[0][0].path.clone();
    let rendered = moody_engine::Audio::load_wav(&path).unwrap();
    let peak = rendered.channels[0].iter().fold(0f32, |m, x| m.max(x.abs()));
    assert!(near(peak, full), "rendered without the monitor fx: {peak} of {full}");
    // The switch bypasses it; removed, it is gone from the machine too.
    rig.open_mixer();
    let row = rig.mixer().monitor.fx[0].1;
    rig.click(moody_ui::bypass_switch(row).center(), NONE);
    assert!(rig.app.monitor_fx()[0].bypass);
    rig.app.run_menu_with("monitor.remove_fx", serde_json::json!({ "fx": fx.to_string() }));
    assert!(rig.app.monitor_fx().is_empty());
    assert!(rig.mixer().params.is_none() || rig.app.open_fx() != Some(fx));
    let kept = std::fs::read_to_string(Rig::home("audio-monitor-fx").join("settings.json")).unwrap();
    assert!(!kept.contains("utility"), "{kept}");
}

#[test]
fn the_audio_panel_lists_the_devices_and_a_click_chooses_one() {
    let mut rig = rig("audio-panel");
    rig.app.run_menu("audio.panel");
    rig.frame(vec![], NONE);
    let panel = rig.app.audio_layout().expect("the Audio panel shows");
    let names = rig.texts_in(panel.outputs_panel);
    for name in ["Output device", "System default", "Speakers", "2 out", "Quad", "4 out", "Helix", "8 out", "Broken"] {
        assert!(names.contains(&name.to_string()), "{name}: {names:?}");
    }
    assert_eq!(rig.texts_in(panel.rate(None).unwrap()), ["Own"]);
    assert_eq!(rig.texts_in(panel.rate(Some(48_000)).unwrap()), ["48"]);
    rig.click(panel.output(Some("Helix")).unwrap().center(), NONE);
    assert_eq!(rig.app.output_device_in_use(), Some(("Helix".into(), 8)));
    let panel = rig.app.audio_layout().unwrap();
    assert!(rig.texts_in(panel.status).iter().any(|t| t.starts_with("Playing on Helix · 48000 Hz · 8 outputs")));
    // A buffer size, kept with the device it was chosen on.
    rig.click(panel.buffer(Some(512)).unwrap().center(), NONE);
    assert_eq!(rig.app.devices_chosen().buffer, Some(512));
    rig.click(rig.app.audio_layout().unwrap().input(Some("Quad")).unwrap().center(), NONE);
    assert_eq!(rig.app.devices_chosen().input.as_deref(), Some("Quad"));
    rig.click(rig.app.audio_layout().unwrap().output(None).unwrap().center(), NONE);
    assert_eq!(rig.app.output_device_in_use(), Some(("Speakers".into(), 2)));
    assert_eq!(rig.app.devices_chosen().buffer, None, "the default comes with its own settings");
    rig.click(rig.app.audio_layout().unwrap().output(Some("Helix")).unwrap().center(), NONE);
    assert_eq!(rig.app.devices_chosen().buffer, Some(512), "Helix comes back with its buffer");
}

#[test]
fn a_device_that_fails_to_open_gives_way_to_the_default_and_the_window_says_so() {
    let mut rig = rig("audio-broken");
    rig.app.run_menu("audio.panel");
    rig.frame(vec![], NONE);
    rig.click(rig.app.audio_layout().unwrap().output(Some("Broken")).unwrap().center(), NONE);
    assert_eq!(rig.app.output_device_in_use(), Some(("Speakers".into(), 2)));
    let says = "Broken could not be opened; using Speakers";
    assert!(status(&rig).iter().any(|t| t.contains(says)), "{:?}", status(&rig));
    assert!(rig.texts_in(rig.app.audio_layout().unwrap().status).iter().any(|t| t == says));
    // It is not tried again and again: the window stays as it is.
    for _ in 0..3 {
        rig.wait(1.0);
    }
    assert_eq!(rig.app.output_device_in_use(), Some(("Speakers".into(), 2)));
}

#[test]
fn a_device_that_goes_while_playing_pauses_falls_back_and_comes_back_without_playing() {
    let mut rig = rig("audio-vanish");
    choose_output(&mut rig, "Helix");
    rig.key(Key::Space, NONE);
    rig.wait(0.5);
    assert!(rig.app.playing());
    rig.app.simulate_removing("Helix");
    rig.wait(0.1);
    rig.wait(0.1);
    assert!(!rig.app.playing(), "paused where the audio stopped");
    assert_eq!(rig.app.output_device_in_use(), Some(("Speakers".into(), 2)));
    assert!(status(&rig).iter().any(|t| t.contains("Helix is not connected; using Speakers")), "{:?}", status(&rig));
    rig.app.simulate_adding(SimSpec::new("Helix", 8, 8));
    rig.wait(0.1);
    rig.wait(0.1);
    assert_eq!(rig.app.output_device_in_use(), Some(("Helix".into(), 8)));
    assert!(!rig.app.playing(), "a device that comes back does not start playing");
    assert!(!status(&rig).iter().any(|t| t.contains("not connected")));
}
