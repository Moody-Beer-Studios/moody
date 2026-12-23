//! An input that is not there (`#inputs`): said before `R` is pressed, and `R` starts nothing.

use super::*;
use moody_engine::{Drive, SimSpec};
use serde_json::json;

/// Two tracks of audio, on a microphone with one input and a Helix with eight.
fn two(test: &str) -> Rig {
    let paths = vec![flat(&format!("{test}-a.wav"), 0.1), flat(&format!("{test}-b.wav"), 0.1)];
    let devices = vec![SimSpec::new("Microphone", 2, 1), SimSpec::new("Helix", 8, 8)];
    let mut rig = Rig::open_full(test, paths, None, None, Some(Drive::Stepped), Some(devices));
    rig.select_no_tracks();
    rig
}

fn says(rig: &Rig, words: &str) -> bool {
    rig.status().iter().any(|t| t.contains(words))
}

#[test]
fn an_input_the_device_lacks_is_said_before_r_is_pressed_and_the_menu_offers_a_device_that_has_it() {
    let mut rig = two("inputs-lacking");
    rig.arm(0, 5);
    rig.arm(1, 1);
    let name = rig.track_names()[0].clone();
    let why = format!("No input 5 for “{name}”: Microphone has 1");
    assert!(says(&rig, &why), "{:?}", rig.status());
    let row = rig.row_rect(0).union(rig.row_rect(1)).union(rig.head(0).name).union(rig.head(1).name);
    rig.look_at("armed", row.with_max_x(row.left() + 420.0));
    let tip = rig.tip_at(rig.head(0).arm.unwrap().center());
    assert!(tip.iter().any(|t| t == "Armed, but nothing would be recorded: Microphone has 1 input, not input 5"), "{tip:?}");
    // R starts nothing, for either track, and points at the one in the way.
    rig.key(Key::R, NONE);
    assert!(!rig.app.recording() && !rig.app.playing());
    assert!(says(&rig, &why) && rig.app.message().is_empty(), "{:?}", rig.status());
    rig.look_at("flash", row);
    // The menu has the input that is not there on top, and the device that has it.
    rig.click(rig.head(0).input.unwrap().center(), NONE);
    let rows = rig.app.input_menu();
    rig.look_at("menu", rows[0].union(*rows.last().unwrap()).expand(30.0));
    let lines = ["Input 5", "No input", "Input 1", "Record from Helix", "Input device…"];
    assert_eq!(rows.len(), lines.len());
    for (row, line) in rows.iter().zip(lines) {
        assert!(rig.texts_in(*row).iter().any(|t| t == line), "{line}: {:?}", rig.texts_in(*row));
    }
    assert!(rig.shows("not on this device ✓"));
    assert!(rig.shows("MICROPHONE · 1 INPUT"));
    rig.click(rows[3].center(), NONE);
    rig.wait(0.1);
    assert!(!says(&rig, "No input 5"), "{:?}", rig.status());
    rig.key(Key::R, NONE);
    assert!(rig.app.recording(), "{}", rig.app.message());
}

#[test]
fn another_input_clears_the_sign_and_a_line_that_only_says_changes_nothing() {
    let mut rig = two("inputs-another");
    rig.arm(0, 5);
    let input = |rig: &Rig| rig.tracks()[0].props.input.map(|i| i.first);
    rig.click(rig.head(0).input.unwrap().center(), NONE);
    rig.click(rig.app.input_menu()[0].center(), NONE);
    assert!(rig.app.input_menu().is_empty() && input(&rig) == Some(5));
    rig.click(rig.head(0).input.unwrap().center(), NONE);
    rig.click(rig.app.input_menu()[2].center(), NONE);
    assert_eq!(input(&rig), Some(1));
    assert!(!says(&rig, "No input"), "{:?}", rig.status());
}

#[test]
fn the_device_chosen_being_unplugged_stands_in_the_way_until_it_is_back() {
    let mut rig = two("inputs-unplugged");
    rig.app.run_menu_with("audio.choose_input", json!({ "device": "Helix" }));
    rig.arm(0, 1);
    rig.arm(1, 5);
    assert!(!says(&rig, "not connected"), "{:?}", rig.status());
    rig.app.simulate_removing("Helix");
    rig.wait(0.1);
    rig.wait(0.1);
    // The microphone has an input 1, but it is not the one that was meant.
    assert!(says(&rig, "Helix not connected: 2 armed tracks cannot record"), "{:?}", rig.status());
    rig.key(Key::R, NONE);
    assert!(!rig.app.recording());
    rig.app.simulate_adding(SimSpec::new("Helix", 8, 8));
    rig.wait(0.1);
    rig.wait(0.1);
    assert!(!says(&rig, "not connected"), "{:?}", rig.status());
    rig.key(Key::R, NONE);
    assert!(rig.app.recording(), "{}", rig.app.message());
}

#[test]
fn a_midi_keyboard_that_is_not_there_is_said_the_same_way() {
    let mut rig = two("inputs-midi");
    let id = rig.tracks()[0].id;
    let hear = |rig: &mut Rig, port: &str| {
        rig.app.session_mut().view_mut().selection.tracks = [id].into();
        rig.app.run_menu_with("track.set_midi_input", json!({ "port": port, "channel": 0 }));
        rig.select_no_tracks();
    };
    hear(&mut rig, "Keystation");
    rig.toggle_arm(0);
    rig.frame(vec![], NONE);
    let name = rig.track_names()[0].clone();
    assert!(says(&rig, &format!("Keystation not connected: “{name}” cannot record")), "{:?}", rig.status());
    rig.key(Key::R, NONE);
    assert!(!rig.app.recording());
    // Every keyboard is always there, and so is one that is connected.
    for port in ["", moody_engine::SIM_INPUT] {
        hear(&mut rig, port);
        rig.frame(vec![], NONE);
        assert!(!says(&rig, "not connected"), "{port}: {:?}", rig.status());
    }
}
