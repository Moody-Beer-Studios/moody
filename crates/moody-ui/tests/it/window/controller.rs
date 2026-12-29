//! The controller's window (design page `#controller`): laid out by touching the real one over
//! a simulated port, then by hand; its controls turned and struck on the screen, and tied from
//! their side.

use crate::rig::*;
use eframe::egui::{Key, Pos2, Rect, vec2};
use moody_engine::SIM_INPUT;
use moody_model::board::{Control, Tie};
use moody_model::{FxId, FxSlot};
use moody_ui::{ControlAt, ControllerLayout};
use serde_json::{Value, json};

/// A rig with `kind` on its first track, with its window open, and the controller's.
fn open(test: &str, kind: &str) -> (Rig, FxId) {
    let mut rig = Rig::simulated(test, vec![wav(&format!("{test}.wav"))]);
    rig.on_track(0, "fx.add", json!({ "kind": kind }));
    let fx = slot(&rig).id;
    rig.app.run_menu("view.controller");
    rig.app.run_menu_with("fx.open_window", json!({ "fx": fx.to_string() }));
    rig.frame(vec![], NONE);
    rig.frame(vec![], NONE);
    // Side by side: neither window lies over the other.
    let bar = window(&rig).left_top() + vec2(200.0, 12.0);
    rig.drag(bar, bar + vec2(-window(&rig).left() + 10.0, 60.0), NONE);
    let fx_window = rig.app.fx_window(fx).unwrap();
    let there = fx_window.rect;
    // Between its name and the MIDI button.
    let bar = fx_window.name.right_center() + vec2(4.0, 0.0);
    rig.drag(bar, bar + vec2(1420.0 - there.right(), 0.0), NONE);
    rig.frame(vec![], NONE);
    (rig, fx)
}

fn window(rig: &Rig) -> Rect {
    rig.task_window("Controller")
}

fn layout(rig: &Rig) -> ControllerLayout {
    rig.app.controller_layout().expect("the controller's window")
}

fn at(rig: &Rig, says: &str) -> ControlAt {
    let layout = layout(rig);
    let all: Vec<&str> = layout.controls.iter().map(|c| c.says.as_str()).collect();
    layout.control(says).unwrap_or_else(|| panic!("no {says} in {all:?}")).clone()
}

fn push(rig: &mut Rig, label: &str) {
    let button = layout(rig).button(label).unwrap_or_else(|| panic!("no button {label}: {:?}", rig.texts_in(window(rig))));
    rig.click(button.center(), NONE);
    rig.frame(vec![], NONE);
}

fn send(rig: &mut Rig, bytes: [u8; 3]) {
    assert!(rig.app.simulate_midi(SIM_INPUT, 0.0, bytes), "the port is open");
    rig.wait(0.1);
    rig.wait(0.1);
}

/// Four knobs and two pads, touched in turn, and the drawing done.
fn drawn(rig: &mut Rig) {
    for cc in 21..25 {
        send(rig, [0xb0, cc, 64]);
    }
    for note in [36, 37] {
        send(rig, [0x90, note, 100]);
        send(rig, [0x80, note, 0]);
    }
    push(rig, "Done");
}

fn slot(rig: &Rig) -> FxSlot {
    rig.tracks()[0].props.fx[0].clone()
}

fn ties(rig: &Rig) -> Vec<Tie> {
    slot(rig).ties().to_vec()
}

fn value(rig: &Rig, key: &str) -> f64 {
    moody_core::ties::value(&slot(rig), key).unwrap().1
}

fn tie(rig: &mut Rig, key: &str, control: &str, more: Value) {
    let mut args = json!({ "fx": slot(rig).id.to_string(), "key": key, "control": control });
    args.as_object_mut().unwrap().extend(more.as_object().cloned().unwrap_or_default());
    rig.app.session_mut().run("fx.tie_midi", args).unwrap();
    rig.wait(0.1);
}

fn row(rig: &Rig, fx: FxId, name: &str) -> Rect {
    let rows = rig.app.fx_window(fx).unwrap().params.rows;
    rows.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no row {name} in {rows:?}")).1
}

fn up(p: Pos2, by: f32) -> Pos2 {
    p - vec2(0.0, by)
}

#[test]
fn each_control_touched_is_drawn_and_enter_starts_a_row() {
    let (mut rig, _) = open("controller-touch", "delay");
    rig.look_at("empty", window(&rig));
    for cc in 21..37 {
        send(&mut rig, [0xb0, cc, 64]);
        if cc == 28 {
            rig.key(Key::Enter, NONE);
        }
    }
    let l = layout(&rig);
    assert_eq!(l.controls.len(), 16);
    let tops: Vec<f32> = l.controls.iter().map(|c| c.rect.top()).collect();
    assert!(tops[..8].iter().all(|t| *t == tops[0]) && tops[8..].iter().all(|t| *t == tops[8]), "{tops:?}");
    assert!(tops[8] > tops[0]);
    assert!(l.controls[8].rect.left() == l.controls[0].rect.left(), "the second row begins under the first");
    rig.look_at("two-rows", window(&rig));
    // One drawn already is chosen, not drawn twice.
    send(&mut rig, [0xb0, 23, 70]);
    assert_eq!(layout(&rig).controls.len(), 16);
    assert!(rig.texts_in(layout(&rig).foot).iter().any(|t| t == "CC 23"), "{:?}", rig.texts_in(layout(&rig).foot));
    rig.look_at("chosen", window(&rig));
    // Notes while it is laid out play nothing, and Done keeps the drawing under its port's name.
    push(&mut rig, "Done");
    assert!(rig.texts_in(window(&rig)).iter().any(|t| t.contains(SIM_INPUT)), "{:?}", rig.texts_in(window(&rig)));
    let kept: Vec<_> = std::fs::read_dir(Rig::home("controller-touch").join("controllers")).unwrap().flatten().collect();
    assert_eq!(kept.len(), 1);
    let text = std::fs::read_to_string(kept[0].path()).unwrap();
    assert_eq!(text.matches("[[control]]").count(), 16, "{text}");
}

#[test]
fn keys_and_strips_are_drawn_and_the_octave_buttons_move_them() {
    let (mut rig, _) = open("controller-keys", "delay");
    send(&mut rig, [0xb0, 21, 64]);
    push(&mut rig, "Keys…");
    for note in [48, 72] {
        send(&mut rig, [0x90, note, 100]);
        send(&mut rig, [0x80, note, 0]);
    }
    send(&mut rig, [0xe0, 0, 64]);
    send(&mut rig, [0xb0, 1, 40]);
    assert_eq!(layout(&rig).controls.len(), 4);
    push(&mut rig, "Done");
    let keys = layout(&rig).controls.iter().find(|c| c.kind == moody_ui::ControlKind::Keys).unwrap().clone();
    send(&mut rig, [0x90, 84, 100]);
    rig.look_at("octave-up", window(&rig));
    assert!(rig.texts_in(keys.rect).iter().any(|t| t.contains("C5") || t.contains("C4")), "{:?}", rig.texts_in(keys.rect));
}

#[test]
fn a_turn_on_the_screen_is_one_undo_step_and_the_real_one_catches_after() {
    let (mut rig, _) = open("controller-turn", "delay");
    drawn(&mut rig);
    tie(&mut rig, "mix", "cc 21", Value::Null);
    let fx = slot(&rig).id.to_string();
    rig.app.session_mut().run("fx.set_params", json!({ "fx": fx, "values": "mix=50" })).unwrap();
    rig.frame(vec![], NONE);
    let knob = at(&rig, "CC 21").control.center();
    rig.press(knob, NONE);
    for by in 1..=4 {
        rig.move_to(up(knob, by as f32 * 10.0), NONE);
    }
    let turned = value(&rig, "mix");
    assert!((turned - 75.0).abs() < 1.5, "40 points up is a quarter: {turned}");
    rig.look_at("turned", window(&rig));
    rig.release(up(knob, 40.0), NONE);
    rig.wait(0.5);
    rig.frame(vec![], NONE);
    assert_eq!(value(&rig, "mix"), turned);
    send(&mut rig, [0xb0, 21, 60]);
    assert_eq!(value(&rig, "mix"), turned, "the real one stands elsewhere");
    rig.look_at("catch", window(&rig));
    send(&mut rig, [0xb0, 21, 110]);
    assert!(value(&rig, "mix") > turned, "past it, it follows");
    rig.wait(0.5);
    rig.frame(vec![], NONE);
    rig.key(Key::Z, CMD);
    assert_eq!(value(&rig, "mix"), turned);
    rig.key(Key::Z, CMD);
    assert_eq!(value(&rig, "mix"), 50.0, "the whole turn was one step");
}

#[test]
fn a_name_and_a_press_on_a_value_make_one_tie_and_a_drag_of_the_name_another() {
    let (mut rig, fx) = open("controller-tie", "reverb");
    drawn(&mut rig);
    rig.click(at(&rig, "CC 21").label.center(), NONE);
    rig.frame(vec![], NONE);
    rig.look("waits");
    let before = value(&rig, "size");
    rig.click(row(&rig, fx, "size").center(), NONE);
    assert_eq!(value(&rig, "size"), before, "the press picks it and moves nothing");
    let tied = ties(&rig);
    assert_eq!(tied.len(), 1);
    assert_eq!((tied[0].key.as_str(), tied[0].control), ("size", Control::Cc(21)));
    rig.frame(vec![], NONE);
    let label = at(&rig, "CC 21").label;
    assert!(rig.texts_in(label).iter().any(|t| t == "Size"), "{:?}", rig.texts_in(label));
    // The next press on a value moves it again.
    let from = at(&rig, "CC 22").label.center();
    let to = row(&rig, fx, "decay").center();
    rig.press(from, NONE);
    rig.move_to(from + (to - from) * 0.5, NONE);
    rig.move_to(to, NONE);
    rig.move_to(to, NONE);
    rig.look("dragged");
    rig.release(to, NONE);
    rig.frame(vec![], NONE);
    let keys: Vec<(String, Control)> = ties(&rig).into_iter().map(|t| (t.key, t.control)).collect();
    assert_eq!(keys, [("size".to_string(), Control::Cc(21)), ("decay".to_string(), Control::Cc(22))]);
    // A click on the name of one that plays opens what it plays; the panel is over the window.
    rig.click(at(&rig, "CC 21").label.center(), NONE);
    rig.frame(vec![], NONE);
    rig.look("tie-panel");
    rig.key(Key::Escape, NONE);
    rig.key(Key::Z, CMD);
    assert_eq!(ties(&rig).len(), 1, "each is a step of its own");
}

#[test]
fn tie_knobs_goes_from_knob_to_knob_until_escape() {
    let (mut rig, fx) = open("controller-row", "reverb");
    drawn(&mut rig);
    push(&mut rig, "Tie knobs");
    rig.click(row(&rig, fx, "size").center(), NONE);
    rig.frame(vec![], NONE);
    rig.click(row(&rig, fx, "decay").center(), NONE);
    rig.frame(vec![], NONE);
    let controls: Vec<Control> = ties(&rig).into_iter().map(|t| t.control).collect();
    assert_eq!(controls, [Control::Cc(21), Control::Cc(22)]);
    rig.key(Key::Escape, NONE);
    assert!(rig.app.controller_shown() && rig.app.fx_window(fx).is_some(), "the windows stay");
    rig.click(row(&rig, fx, "size").center(), NONE);
    assert_eq!(ties(&rig).len(), 2);
}

#[test]
fn controls_are_moved_swapped_and_removed_and_their_ties_stay() {
    let (mut rig, _) = open("controller-lay", "delay");
    drawn(&mut rig);
    tie(&mut rig, "mix", "cc 21", Value::Null);
    push(&mut rig, "Lay out");
    let (first, second) = (at(&rig, "CC 21").rect, at(&rig, "CC 22").rect);
    rig.drag(first.center(), second.center(), NONE);
    rig.frame(vec![], NONE);
    assert_eq!((at(&rig, "CC 21").rect, at(&rig, "CC 22").rect), (second, first), "dropped on another they swap");
    let free = first.center() + vec2(0.0, 14.0 * layout(&rig).step);
    rig.press(second.center(), NONE);
    rig.move_to(second.center() + vec2(0.0, 40.0), NONE);
    rig.move_to(free, NONE);
    rig.look_at("carried", window(&rig));
    rig.release(free, NONE);
    rig.frame(vec![], NONE);
    let moved = at(&rig, "CC 21").rect;
    assert!(moved.top() > second.bottom());
    rig.key(Key::ArrowRight, NONE);
    assert!(at(&rig, "CC 21").rect.left() > moved.left(), "an arrow moves what is chosen");
    rig.key(Key::Z, CMD);
    assert_eq!(at(&rig, "CC 21").rect, moved, "⌘Z takes back a step of the drawing");
    rig.click(moved.center(), NONE);
    rig.key(Key::Backspace, NONE);
    assert!(layout(&rig).control("CC 21").is_none());
    assert_eq!(ties(&rig).len(), 1, "what it plays is the project's");
    assert_eq!(rig.tracks().len(), 1, "⌫ reaches nothing else");
}

#[test]
fn a_knob_that_turns_on_and_on_is_found_out_or_said_and_adds_its_steps() {
    let (mut rig, _) = open("controller-steps", "delay");
    // Its steps come again: that is no knob with ends.
    for v in [65, 65, 66] {
        send(&mut rig, [0xb0, 21, v]);
    }
    assert!(rig.app.message().contains("CC 21: a knob that turns on and on"), "{}", rig.app.message());
    for v in [65, 66, 67, 68] {
        send(&mut rig, [0xb0, 22, v]);
    }
    let lit = |rig: &mut Rig, cc: &str| {
        rig.click(at(rig, cc).rect.center(), NONE);
        rig.frame(vec![], NONE);
        rig.look_at(&cc.replace(' ', "-"), window(rig));
        let kept: Vec<_> = std::fs::read_dir(Rig::home("controller-steps").join("controllers")).unwrap().flatten().collect();
        std::fs::read_to_string(kept[0].path()).unwrap().matches("steps = true").count()
    };
    assert_eq!(lit(&mut rig, "CC 21"), 1);
    assert_eq!(lit(&mut rig, "CC 22"), 1, "one that stands somewhere has ends");
    push(&mut rig, "Turns on and on");
    assert_eq!(lit(&mut rig, "CC 22"), 2);
    push(&mut rig, "Done");
    // Tied from the drawing, it is known to send steps, however it writes them.
    let fx = slot(&rig).id;
    rig.click(at(&rig, "CC 22").label.center(), NONE);
    rig.frame(vec![], NONE);
    rig.click(row(&rig, fx, "mix").center(), NONE);
    rig.frame(vec![], NONE);
    assert!(ties(&rig)[0].steps.is_some());
    let before = value(&rig, "mix");
    send(&mut rig, [0xb0, 22, 2]);
    let more = value(&rig, "mix");
    assert!(more > before && more < before + 5.0, "{before} to {more}");
    send(&mut rig, [0xb0, 22, 126]);
    assert!((value(&rig, "mix") - before).abs() < 0.01, "as many back");
}

#[test]
fn a_pad_tied_steps_its_choice_and_one_that_is_not_plays_the_armed_track() {
    let (mut rig, _) = open("controller-pads", "delay");
    drawn(&mut rig);
    // A pad is struck beside its lines, which tie it.
    let pad = |rig: &Rig, says: &str| at(rig, says).control.center_top() + vec2(0.0, 4.0);
    rig.toggle_arm(0);
    rig.click(pad(&rig, "Note 36"), NONE);
    assert!(rig.app.message().contains("Arm a track"), "{}", rig.app.message());
    rig.palette("Add instrument track", &["Piano"]);
    rig.loaded();
    let loudest = |heard: Vec<f32>| heard.into_iter().fold(0.0f32, |a, b| a.max(b.abs()));
    rig.press(pad(&rig, "Note 36"), NONE);
    rig.look_at("pads", window(&rig));
    assert!(loudest(rig.listen(0.4)) > 0.001, "the instrument plays it: {}", rig.app.message());
    rig.release(pad(&rig, "Note 36"), NONE);
    // Out of the way of what still sounds.
    for _ in 0..40 {
        rig.listen(0.5);
    }
    tie(&mut rig, "note", "note 37", Value::Null);
    let before = value(&rig, "note");
    rig.press(pad(&rig, "Note 37"), NONE);
    let heard = loudest(rig.listen(0.4));
    rig.release(pad(&rig, "Note 37"), NONE);
    assert_eq!(value(&rig, "note"), before + 1.0);
    assert!(heard < 0.001, "tied, it plays no note: {heard}");
    rig.key(Key::Z, CMD);
    assert_eq!(value(&rig, "note"), before);
}

#[test]
fn ties_play_without_a_drawing_and_every_part_keeps_to_its_room() {
    let (mut rig, _) = open("controller-none", "delay");
    tie(&mut rig, "mix", "cc 21", json!({ "catch": false }));
    rig.app.run_menu("view.controller");
    rig.frame(vec![], NONE);
    assert!(!rig.app.controller_shown());
    send(&mut rig, [0xb0, 21, 127]);
    assert_eq!(value(&rig, "mix"), 100.0);
    rig.app.run_menu("view.controller");
    rig.frame(vec![], NONE);
    rig.frame(vec![], NONE);
    drawn(&mut rig);
    rig.task_keeps_to_its_room("Controller", "controller");
}

#[test]
fn a_drawing_is_saved_opened_and_chosen_by_its_name() {
    let (mut rig, _) = open("controller-files", "delay");
    drawn(&mut rig);
    rig.app.run_menu_with("controller.rename", json!({ "name": "Desk" }));
    let file = scratch("controller-files").join("desk.toml");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    rig.app.run_menu_with("controller.save", json!({ "path": file.to_str().unwrap() }));
    assert!(rig.app.message().starts_with("Saved the drawing"), "{}", rig.app.message());
    rig.app.run_menu_with("controller.open", json!({ "path": file.to_str().unwrap() }));
    rig.frame(vec![], NONE);
    assert!(rig.texts_in(window(&rig)).iter().any(|t| t == "Desk 2"), "{:?}", rig.texts_in(window(&rig)));
    assert_eq!(layout(&rig).controls.len(), 6);
    // The list under the name has both, and a new one.
    let name = layout(&rig).button("Desk 2").unwrap();
    rig.click(name.center(), NONE);
    rig.frame(vec![], NONE);
    rig.look_at("list", window(&rig));
    rig.choose("Desk");
    rig.frame(vec![], NONE);
    assert!(layout(&rig).button("Desk").is_some());
    // What is no drawing changes nothing.
    std::fs::write(&file, "port = 3").unwrap();
    rig.app.run_menu_with("controller.open", json!({ "path": file.to_str().unwrap() }));
    rig.frame(vec![], NONE);
    assert!(rig.app.message().contains("no controller drawn"), "{}", rig.app.message());
    assert!(layout(&rig).button("Desk").is_some());
}

#[test]
fn a_layout_brings_the_controller_s_window_back() {
    let mut rig = Rig::with_tracks("controller-layout", &["bass"]);
    rig.app.run_menu("view.controller");
    rig.frame(vec![], NONE);
    rig.palette("Save layout as", &["Desk"]);
    let file = std::fs::read_to_string(rig.app.layouts_path()).unwrap();
    assert!(file.contains("panel = \"controller\""), "{file}");
    rig.app.run_menu_with("view.layout", json!({ "layout": "Edit" }));
    rig.frame(vec![], NONE);
    assert!(!rig.app.controller_shown());
    rig.app.run_menu_with("view.layout", json!({ "layout": "Desk" }));
    rig.frame(vec![], NONE);
    assert!(rig.app.controller_shown());
    assert!(!rig.app.mixer_shown());
}

#[test]
fn a_free_pad_runs_an_action_chosen_in_the_palette_and_its_name_opens_its_menu() {
    let test = "controller-actions";
    let (mut rig, _) = open(test, "delay");
    drawn(&mut rig);
    let name = |rig: &Rig| at(rig, "Note 36").label;
    let click = |rig: &mut Rig| {
        let label = name(rig).center();
        rig.click(label, NONE);
        rig.frame(vec![], NONE);
    };
    // A knob is turned: it is offered a setting alone.
    let knob = at(&rig, "CC 21").label.center();
    rig.click(knob, NONE);
    rig.frame(vec![], NONE);
    assert!(layout(&rig).button("Run an action…").is_none());
    rig.key(Key::Escape, NONE);
    click(&mut rig);
    rig.look_at("waits", window(&rig));
    push(&mut rig, "Run an action…");
    let palette = rig.app.palette_rect().expect("the palette asks which");
    assert!(rig.texts_in(palette).contains(&"What Note 36 runs".to_string()), "{:?}", rig.texts_in(palette));
    rig.text("transport.toggle_loop");
    rig.key(Key::Enter, NONE);
    rig.frame(vec![], NONE);
    let was = rig.app.looping();
    let file = std::fs::read_to_string(Rig::keymap_path(test)).unwrap();
    assert!(file.contains("message = \"note 36\"\naction = \"transport.toggle_loop\""), "{file}");
    let says = rig.texts_in(name(&rig));
    assert!(says.contains(&"Moody".to_string()), "{says:?}");
    rig.look_at("runs", window(&rig));
    // Pressed on the screen it runs, and the real one does too.
    let pad = at(&rig, "Note 36").control.center_top() + vec2(0.0, 4.0);
    rig.click(pad, NONE);
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.looping(), !was, "{}", rig.app.message());
    send(&mut rig, [0x90, 36, 100]);
    assert_eq!(rig.app.looping(), was, "{}", rig.app.message());
    send(&mut rig, [0x80, 36, 0]);
    click(&mut rig);
    rig.look_at("menu", window(&rig));
    rig.choose("Take it off");
    rig.frame(vec![], NONE);
    assert!(!rig.texts_in(name(&rig)).contains(&"Moody".to_string()));
    // Once it plays a value, that comes first.
    assert!(ties(&rig).is_empty());
}
