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

// ---------- bound from the window ----------

fn keymap_file(test: &str) -> String {
    std::fs::read_to_string(Rig::keymap_path(test)).unwrap()
}

/// Settings › Keys, narrowed to what `query` finds.
fn keys(rig: &mut Rig, query: &str) {
    rig.key(Key::Comma, CMD);
    rig.settings_show("Keys");
    rig.text(query);
    rig.frame(vec![], NONE);
}

fn tags(rig: &Rig, id: &str) -> Vec<String> {
    rig.settings_row(id).switches.iter().map(|(_, says)| says.clone()).collect()
}

fn note(rig: &Rig) -> String {
    rig.app.settings_note().to_string()
}

#[test]
fn an_action_that_waits_in_settings_takes_a_switch_and_one_in_use_is_moved_by_a_second_tap() {
    let test = "midi-bind-settings";
    let mut rig = open(test, &format!("# mine\n{RECORD}# after\n"));
    keys(&mut rig, "transport.retry");
    let key = rig.settings_row("transport.retry").control;
    rig.click(key.center(), NONE);
    rig.frame(vec![], NONE);
    let row = rig.settings_row("transport.retry").rect;
    assert!(rig.texts_in(row).contains(&"Press a key, or step on a switch".to_string()), "{:?}", rig.texts_in(row));
    rig.look_at("waits", row.expand(4.0));
    // Let go, or turned under its half, it is not stepped on.
    send(&mut rig, [0xb0, 65, 0]);
    assert_eq!(tags(&rig, "transport.retry"), Vec::<String>::new());
    // One in use says what it runs, and nothing is recorded meanwhile.
    send(&mut rig, [0xb0, 64, 127]);
    assert!(note(&rig).starts_with("CC 64 runs Record or stop recording. Step on it again"), "{}", note(&rig));
    send(&mut rig, [0xb0, 64, 0]);
    assert!(!rig.app.recording() && keymap_file(test).contains("toggle_record"));
    send(&mut rig, [0xb0, 64, 127]);
    assert!(note(&rig).starts_with("CC 64 runs Drop the take"), "{}", note(&rig));
    send(&mut rig, [0xb0, 64, 0]);
    assert_eq!(tags(&rig, "transport.retry"), ["CC 64"]);
    let file = keymap_file(test);
    let input = toml_text(SIM_INPUT);
    assert!(!file.contains("toggle_record") && file.contains("# after"), "{file}");
    assert!(
        file.contains(&format!("message = \"cc 64\"\naction = \"transport.retry\"\ninput = {input}\nchannel = 1\n")),
        "{file}"
    );
    assert!(!rig.app.recording());
    // A free one is bound at the first tap, a program change too.
    let key = rig.settings_row("transport.retry").control;
    rig.click(key.center(), NONE);
    send(&mut rig, [0xc0, 5, 0]);
    assert_eq!(tags(&rig, "transport.retry"), ["CC 64", "Program 5"]);
    assert_eq!(rig.app.keymap_problems(), Vec::<String>::new());
    rig.look_at("bound", rig.app.settings_layout().unwrap().frame);
    // Found by what it sends as well.
    rig.key(Key::Escape, NONE);
    keys(&mut rig, "cc 64");
    assert_eq!(tags(&rig, "transport.retry").len(), 2);
}

/// `text` as the file has it.
fn toml_text(text: &str) -> String {
    format!("{text:?}")
}

#[test]
fn the_menu_of_a_switch_says_when_it_runs_from_where_and_takes_it_off() {
    let test = "midi-bind-menu";
    let mut rig = open(test, "[[midi]]\nmessage = \"cc 20\" # left\naction = \"transport.toggle_loop\"\n");
    // Heard once, the menu can offer where it came from.
    let was = rig.app.looping();
    send(&mut rig, [0xb0, 20, 127]);
    assert_ne!(rig.app.looping(), was);
    keys(&mut rig, "transport.toggle_loop");
    let open_menu = |rig: &mut Rig| {
        let tag = rig.settings_row("transport.toggle_loop").switches[0].0;
        rig.click(tag.center(), NONE);
        rig.frame(vec![], NONE);
    };
    open_menu(&mut rig);
    let texts = rig.texts_in(rig.app.context_menu_rect().unwrap());
    for says in ["When pressed", "When let go", "At each tap", "From any input and channel", "Take it off"] {
        assert!(texts.contains(&says.to_string()), "{says}: {texts:?}");
    }
    rig.look_at("menu", rig.app.settings_layout().unwrap().frame);
    rig.choose("At each tap");
    rig.frame(vec![], NONE);
    assert!(rig.app.settings_layout().is_some(), "the window stays");
    assert_eq!(tags(&rig, "transport.toggle_loop"), ["CC 20 each tap"], "{} {}", rig.app.message(), keymap_file(test));
    assert!(note(&rig).ends_with("at each tap"), "{}", note(&rig));
    assert!(keymap_file(test).contains("message = \"cc 20\" # left"), "{}", keymap_file(test));
    open_menu(&mut rig);
    rig.choose(&format!("From {SIM_INPUT}, channel 1"));
    assert!(keymap_file(test).contains("channel = 1"), "{}", keymap_file(test));
    // Escape closes the menu alone.
    open_menu(&mut rig);
    rig.key(Key::Escape, NONE);
    assert!(rig.app.context_menu().is_none() && rig.app.settings_layout().is_some());
    open_menu(&mut rig);
    rig.choose("Take it off");
    rig.frame(vec![], NONE);
    assert_eq!(tags(&rig, "transport.toggle_loop"), Vec::<String>::new());
    assert!(!keymap_file(test).contains("cc 20"), "{}", keymap_file(test));
    assert_eq!(rig.app.keymap_problems(), Vec::<String>::new());
}

#[test]
fn the_palette_binds_a_switch_to_an_action_with_its_options() {
    let test = "midi-bind-palette";
    let mut rig = open(test, RECORD);
    rig.key(Key::K, CMD);
    rig.text("Set tempo");
    // What it needs is asked first.
    rig.key(Key::B, CMD);
    rig.text("127");
    rig.key(Key::B, CMD);
    rig.frame(vec![], NONE);
    let frame = rig.app.palette_rect().unwrap();
    let texts = rig.texts_in(frame);
    assert!(texts.iter().any(|t| t == "Press the key, or step on the switch, for Set tempo 127"), "{texts:?}");
    rig.look_at("waits", frame.expand(6.0));
    send(&mut rig, [0x99, 44, 100]);
    send(&mut rig, [0x89, 44, 0]);
    let file = keymap_file(test);
    assert!(file.contains("message = \"note 44\"\naction = \"tempo.set\"") && file.contains("args = { bpm = 127 }"), "{file}");
    let bpm = |rig: &Rig| rig.app.session().project().props.tempo.bpm_at(0.0);
    assert_ne!(bpm(&rig), 127.0, "bound, it has not run");
    rig.key(Key::A, CMD);
    rig.text("toggle_record");
    rig.frame(vec![], NONE);
    let list = rig.texts_in(rig.app.palette_rect().unwrap());
    assert!(list.contains(&"CC 64".to_string()), "its tag is in the list: {list:?}");
    rig.look_at("list", rig.app.palette_rect().unwrap().expand(6.0));
    rig.key(Key::Escape, NONE);
    // Settings lists it on a line of its own.
    keys(&mut rig, "tempo.set");
    let rows = rig.app.settings_layout().unwrap().rows.clone();
    let own = rows.iter().find(|r| r.id == "tempo.set" && !r.switches.is_empty()).expect("a line for the switch");
    assert_eq!(own.switches[0].1, "Note 44");
    assert!(rig.texts_in(own.rect).contains(&"127".to_string()), "{:?}", rig.texts_in(own.rect));
    rig.look_at("options", rig.app.settings_layout().unwrap().frame);
    rig.key(Key::Escape, NONE);
    send(&mut rig, [0x99, 44, 100]);
    assert_eq!(bpm(&rig), 127.0, "{}", rig.app.message());
}

#[test]
fn a_switch_that_plays_a_value_here_says_so_when_it_is_bound() {
    let mut rig = open("midi-bind-tied", "");
    rig.on_track(0, "fx.add", json!({ "kind": "reverb" }));
    let fx = rig.tracks()[0].props.fx[0].id.to_string();
    let args = json!({ "fx": fx, "key": "size", "control": "cc 21", "channel": 1, "port": SIM_INPUT });
    rig.app.session_mut().run("fx.tie_midi", args).unwrap();
    keys(&mut rig, "transport.toggle_loop");
    let key = rig.settings_row("transport.toggle_loop").control;
    rig.click(key.center(), NONE);
    send(&mut rig, [0xb0, 21, 127]);
    assert!(note(&rig).contains("not in this project, where it plays"), "{}", note(&rig));
}
