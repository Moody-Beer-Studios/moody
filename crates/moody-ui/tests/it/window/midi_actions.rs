//! Actions run by MIDI, from the keymap file's `[[midi]]`: a footswitch that records, played
//! over a simulated port.

use crate::rig::*;
use eframe::egui::Key;
use moody_engine::{Drive, SIM_INPUT};
use serde_json::json;

/// A simulated window with an armed track, stopped at 1 s, and `keymap` as its keymap file.
fn open(test: &str, keymap: &str) -> Rig {
    let mut rig = Rig::open_on(test, vec![flat(&format!("{test}.wav"), 0.1)], Some(keymap), None, Some(Drive::Stepped));
    let id = rig.tracks()[0].id;
    rig.app.session_mut().set_armed(&[(id, true)]);
    rig.app.session_mut().view_mut().cursor = 1.0;
    rig.frame(vec![], NONE);
    rig
}

fn send(rig: &mut Rig, bytes: [u8; 3]) {
    assert!(rig.app.simulate_midi(SIM_INPUT, 0.0, bytes), "the port is open");
    rig.wait(0.1);
    rig.wait(0.1);
}

const RECORD: &str = "[[midi]]\nmessage = \"cc 64\"\naction = \"transport.toggle_record\"\n";

#[test]
fn a_footswitch_records_once_a_tap_and_again_to_stop() {
    let retry = "[[midi]]\nmessage = \"note 36\"\naction = \"transport.retry\"\n";
    let mut rig = open("midi-record", &format!("{RECORD}{retry}"));
    assert_eq!(rig.app.keymap_problems(), Vec::<String>::new());
    let items = rig.shape(0).len();
    send(&mut rig, [0xb0, 64, 127]);
    assert!(rig.app.recording(), "{}", rig.app.message());
    // Let go, it changes nothing; nor does a controller that is not bound.
    send(&mut rig, [0xb0, 64, 0]);
    send(&mut rig, [0xb0, 65, 127]);
    assert!(rig.app.recording());
    rig.wait(3.0);
    // A pad drops the take and records again.
    send(&mut rig, [0x90, 36, 100]);
    send(&mut rig, [0x80, 36, 0]);
    assert!(rig.app.recording(), "{}", rig.app.message());
    rig.wait(3.0);
    for _ in 0..2 {
        if rig.app.recording() {
            send(&mut rig, [0xb0, 64, 127]);
            send(&mut rig, [0xb0, 64, 0]);
        }
    }
    assert!(!rig.app.recording(), "{}", rig.app.message());
    super::settle(&mut rig);
    assert_eq!(rig.shape(0).len(), items + 1, "one take: {}", rig.app.message());
}

#[test]
fn the_binding_that_names_the_input_answers_before_one_for_every_input() {
    let keymap = format!(
        "[[midi]]\nmessage = \"program 3\"\naction = \"cursor.set\"\nargs = {{ seconds = 2 }}\n\
         [[midi]]\nmessage = \"program 3\"\ninput = \"{SIM_INPUT}\"\naction = \"cursor.set\"\nargs = {{ seconds = 0.5 }}\n\
         [[midi]]\nmessage = \"program 3\"\nchannel = 2\ninput = \"Another\"\naction = \"cursor.set\"\nargs = {{ seconds = 3 }}\n\
         [[midi]]\nmessage = \"note 40\"\non = \"release\"\nchannel = 10\naction = \"cursor.set\"\nargs = {{ seconds = 1.5 }}\n"
    );
    let mut rig = open("midi-names", &keymap);
    send(&mut rig, [0xc1, 3, 0]);
    assert_eq!(rig.cursor(), 0.5);
    send(&mut rig, [0x99, 40, 90]);
    assert_eq!(rig.cursor(), 0.5, "struck, it waits for its release");
    send(&mut rig, [0x89, 40, 0]);
    assert_eq!(rig.cursor(), 1.5);
    send(&mut rig, [0xc1, 4, 0]);
    assert_eq!(rig.cursor(), 1.5);
}

#[test]
fn a_switch_that_stays_down_runs_its_action_at_each_tap() {
    let keymap = "[[midi]]\nmessage = \"cc 20\"\non = \"both\"\naction = \"transport.toggle_loop\"\n";
    let mut rig = open("midi-both", keymap);
    let loops = |rig: &Rig| rig.app.looping();
    let was = loops(&rig);
    send(&mut rig, [0xb0, 20, 127]);
    assert_eq!(loops(&rig), !was);
    send(&mut rig, [0xb0, 20, 0]);
    assert_eq!(loops(&rig), was);
}

#[test]
fn a_control_that_plays_a_value_runs_no_action_and_neither_does_one_being_learnt() {
    let keymap = "[[midi]]\nmessage = \"cc 21\"\naction = \"cursor.set\"\nargs = { seconds = 3 }\n";
    let mut rig = open("midi-tied", keymap);
    rig.on_track(0, "fx.add", json!({ "kind": "reverb" }));
    let fx = rig.tracks()[0].props.fx[0].id.to_string();
    rig.app.run_menu_with("fx.open_window", json!({ "fx": fx }));
    rig.frame(vec![], NONE);
    rig.app.run_menu_with("fx.learn_midi", json!({ "fx": fx, "key": "size" }));
    rig.frame(vec![], NONE);
    for value in [70, 80, 90, 100, 110, 120] {
        send(&mut rig, [0xb0, 21, value]);
    }
    assert_eq!(rig.tracks()[0].props.fx[0].ties().len(), 1, "{}", rig.app.message());
    send(&mut rig, [0xb0, 21, 0]);
    send(&mut rig, [0xb0, 21, 127]);
    assert_eq!(rig.cursor(), 1.0, "it plays the value alone");
    // Without the tie it runs the action.
    rig.app.session_mut().run("fx.untie_midi", json!({ "fx": fx, "key": "size" })).unwrap();
    send(&mut rig, [0xb0, 21, 0]);
    send(&mut rig, [0xb0, 21, 127]);
    assert_eq!(rig.cursor(), 3.0);
}

#[test]
fn an_action_that_cannot_run_says_why_and_a_changed_file_counts_at_once() {
    let mut rig = open("midi-refused", "[[midi]]\nmessage = \"cc 9\"\naction = \"cursor.move_by_bars\"\n");
    assert_eq!(rig.app.keymap_problems().len(), 1, "{:?}", rig.app.keymap_problems());
    rig.write_config("midi-refused", "keymap.toml", "[[midi]]\nmessage = \"cc 9\"\naction = \"range.cut\"\n");
    rig.wait(1.0);
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.keymap_problems(), Vec::<String>::new());
    let steps = rig.app.session().undo_len();
    send(&mut rig, [0xb0, 9, 127]);
    assert!(rig.app.message().contains("works on a time range"), "{}", rig.app.message());
    assert_eq!(rig.app.session().undo_len(), steps);
    // Under a dialog too: whoever steps on it has their hands elsewhere.
    rig.write_config("midi-refused", "keymap.toml", RECORD);
    rig.key(Key::K, CMD);
    rig.wait(1.0);
    rig.frame(vec![], NONE);
    send(&mut rig, [0xb0, 64, 127]);
    assert!(rig.app.recording(), "{}", rig.app.message());
}
