//! Settings › Audio as the design page has it (`#audioset`), on simulated devices: what a
//! device does stands in its row, a buffer size says what it costs, and the input is only
//! opened when asked for.

use crate::rig::*;
use eframe::egui::{Key, vec2};
use moody_engine::SimSpec;

fn helix() -> SimSpec {
    SimSpec::new("Helix", 8, 8)
}

/// The place, open, with no track armed so that the input stays closed.
fn open(test: &str) -> Rig {
    let mut rig = Rig::with_devices(test, vec![], vec![SimSpec::new("Speakers", 2, 1), helix()]);
    rig.app.empty_idea();
    rig.app.run_menu("audio.panel");
    rig.frame(vec![], NONE);
    rig
}

fn says(rig: &Rig, id: &str, text: &str) -> bool {
    rig.settings_says(id).iter().any(|t| t == text)
}

#[test]
fn the_input_stays_closed_until_its_levels_are_asked_for_and_closes_with_the_place() {
    let mut rig = open("audioset-levels");
    rig.settings_choose("audio.input", "Helix");
    rig.wait(0.5);
    assert!(says(&rig, "audio.input", "Closed until a track is armed"), "{:?}", rig.settings_says("audio.input"));
    assert!(says(&rig, "audio.input", "48 kHz · 8 inputs"), "what it has is known without opening it");
    assert!(rig.settings_row("audio.input").meters.is_empty() && rig.app.input_open().is_none());
    rig.settings_push("audio.input", "Check the levels");
    rig.wait(0.6);
    // The simulated device has a signal on its first two inputs.
    let meters = rig.settings_row("audio.input").meters;
    assert_eq!(meters.len(), 8);
    assert!(meters[0] > meters[1] && meters[1] > 0.0 && meters[2..].iter().all(|m| *m == 0.0), "{meters:?}");
    rig.settings_show("Keys");
    rig.wait(0.1);
    assert!(rig.app.input_open().is_none(), "another place lets it go");
    rig.settings_show("Audio");
    rig.settings_push("audio.input", "Check the levels");
    rig.wait(0.1);
    assert!(rig.app.input_open().is_some());
    rig.key(Key::Escape, NONE);
    rig.wait(0.1);
    assert!(rig.app.input_open().is_none(), "so does closing the window");
}

/// A new window has an armed track.
#[test]
fn an_input_open_for_an_armed_track_stays_open_when_the_window_closes() {
    let mut rig = Rig::with_devices("audioset-armed", vec![], vec![SimSpec::new("Speakers", 2, 1), helix()]);
    rig.app.run_menu("audio.panel");
    rig.wait(0.5);
    // A lone input says its level.
    assert_eq!(rig.settings_row("audio.input").meters.len(), 1);
    assert!(rig.settings_says("audio.input").iter().any(|t| t.ends_with(" dB")), "{:?}", rig.settings_says("audio.input"));
    rig.key(Key::Escape, NONE);
    rig.wait(0.1);
    assert!(rig.app.input_open().is_some());
}

#[test]
fn a_smaller_buffer_shortens_the_delay_and_the_round_trip_says_where_it_is_from() {
    let mut rig = open("audioset-delay");
    rig.settings_push("audio.input", "Check the levels");
    rig.wait(0.2);
    // 7 ms out, 5 ms in, two buffers of 256 frames and the monitor's own margin of 3 ms.
    assert_eq!(rig.settings_row("audio.delay").value, "about 26 ms");
    rig.settings_choose("audio.buffer", "64");
    rig.wait(0.2);
    assert_eq!(rig.settings_row("audio.delay").value, "about 18 ms");
    assert!(says(&rig, "audio.buffer", "Own · 256"), "its own size is remembered: {:?}", rig.settings_says("audio.buffer"));
    rig.settings_reveal("audio.latency");
    assert_eq!(rig.settings_row("audio.latency").value, "12.0 ms");
    assert!(says(&rig, "audio.latency", "as the devices report"));
}

#[test]
fn a_dropout_offers_the_next_larger_buffer_and_taking_it_starts_the_count_again() {
    let mut rig = open("audioset-dropouts");
    rig.settings_choose("audio.buffer", "128");
    rig.wait(0.2);
    rig.settings_reveal("audio.load");
    assert!(says(&rig, "audio.load", "no dropouts") && rig.settings_row("audio.load").buttons.is_empty());
    rig.app.simulate_xrun();
    rig.frame(vec![], NONE);
    assert!(says(&rig, "audio.load", "1 dropout"), "{:?}", rig.settings_says("audio.load"));
    rig.settings_push("audio.load", "Use 256");
    rig.wait(0.1);
    assert_eq!(rig.app.devices_chosen().buffer, Some(256));
    assert!(says(&rig, "audio.load", "no dropouts"), "{:?}", rig.settings_says("audio.load"));
}

#[test]
fn a_device_that_is_gone_says_so_in_its_row_until_it_is_back() {
    let mut rig = open("audioset-gone");
    rig.settings_choose("audio.output", "Helix");
    rig.settings_choose("audio.input", "Helix");
    rig.app.simulate_removing("Helix");
    rig.wait(0.1);
    rig.wait(0.1);
    assert_eq!(rig.settings_row("audio.output").value, "Helix");
    assert!(says(&rig, "audio.output", "not connected") && says(&rig, "audio.output", "Playing on Speakers until it is back"));
    assert!(says(&rig, "audio.input", "not connected") && says(&rig, "audio.input", "Nothing can be recorded until it is back"));
    assert!(rig.settings_row("audio.input").meters.is_empty() && says(&rig, "audio.delay", "needs an input"));
    rig.app.simulate_adding(helix());
    rig.wait(0.1);
    rig.wait(0.1);
    assert!(says(&rig, "audio.output", "48 kHz · 8 outputs") && !says(&rig, "audio.output", "not connected"));
    assert!(!says(&rig, "audio.input", "not connected"));
}

#[test]
fn the_test_sound_moves_one_output_s_meter_after_another_and_its_button_stops_it() {
    let mut rig = open("audioset-test");
    rig.settings_push("audio.output", "Test sound");
    rig.wait(0.3);
    let meters = rig.settings_row("audio.output").meters;
    assert!(meters.len() == 2 && meters[0] > 0.0 && meters[1] == 0.0, "{meters:?}");
    rig.settings_push("audio.output", "Playing…");
    rig.wait(0.1);
    assert!(rig.settings_row("audio.output").buttons.iter().any(|(_, said)| said == "Test sound"));
}

#[test]
fn the_name_of_an_action_shows_only_on_the_row_under_the_pointer_or_highlighted() {
    let mut rig = open("audioset-names");
    rig.frame(vec![], NONE);
    assert!(says(&rig, "audio.output", "audio.choose_output"), "the highlighted row");
    assert!(!says(&rig, "audio.rate", "audio.set_rate"));
    rig.move_to(rig.settings_row("audio.rate").rect.left_center() + vec2(60.0, 0.0), NONE);
    assert!(says(&rig, "audio.rate", "audio.set_rate"));
    // In every place, and the search still finds it.
    rig.settings_show("Timeline");
    let shown = |rig: &Rig| rig.app.settings_layout().unwrap().rows.iter().filter(|r| says(rig, r.id, r.id)).count();
    assert_eq!(shown(&rig), 1);
    rig.text("snap_distance");
    assert!(rig.app.settings_layout().unwrap().found.iter().any(|(_, id)| *id == "snap_distance"));
}

/// The states of the design page's mock, to look at: `target/tmp/look/audioset-look*/`.
#[test]
fn the_audio_place_draws_its_devices_with_their_meters_in_both_themes() {
    for theme in ["dark", "light"] {
        let test = format!("audioset-look-{theme}");
        let mut rig = open(&test);
        rig.write_config(&test, "settings.toml", &format!("theme = \"{theme}\"\n"));
        rig.wait(0.2);
        let frame = rig.app.settings_layout().unwrap().frame;
        rig.look_at("closed", frame);
        rig.settings_choose("audio.output", "Helix");
        rig.settings_choose("audio.input", "Helix");
        rig.settings_choose("audio.buffer", "128");
        rig.settings_push("audio.input", "Check the levels");
        rig.settings_push("audio.output", "Test sound");
        rig.wait(0.55);
        rig.look_at("helix", frame);
        rig.app.simulate_xrun();
        rig.wait(0.05);
        rig.settings_reveal("audio.midi_outputs");
        rig.look_at("foot", frame);
        rig.app.simulate_removing("Helix");
        rig.wait(0.1);
        rig.wait(0.1);
        rig.settings_show("Timeline");
        rig.settings_show("Audio");
        rig.look_at("gone", frame);
    }
}
