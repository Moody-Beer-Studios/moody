//! An effect's values played by MIDI (design page `#midilearn`): learnt from its window's
//! bar and from a value's menu, played over a simulated port, and set in the panel of a tag.

use crate::rig::*;
use eframe::egui::{Key, Pos2, Rect};
use moody_model::board::{Control, Tie};
use moody_model::{FxId, FxSlot};
use serde_json::{Value, json};

/// A rig with `kind` on its first track and its window open.
fn open(test: &str, kind: &str) -> (Rig, FxId) {
    let mut rig = Rig::simulated(test, vec![wav(&format!("{test}.wav"))]);
    rig.on_track(0, "fx.add", json!({ "kind": kind }));
    let fx = slot(&rig).id;
    rig.app.run_menu_with("fx.open_window", json!({ "fx": fx.to_string() }));
    rig.frame(vec![], NONE);
    rig.frame(vec![], NONE);
    (rig, fx)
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

fn set(rig: &mut Rig, values: &str) {
    let fx = slot(rig).id.to_string();
    rig.app.session_mut().run("fx.set_params", json!({ "fx": fx, "values": values })).unwrap();
    rig.frame(vec![], NONE);
}

fn send(rig: &mut Rig, bytes: [u8; 3]) {
    assert!(rig.app.simulate_midi(moody_engine::SIM_INPUT, 0.0, bytes), "the port is open");
    rig.wait(0.1);
    rig.wait(0.1);
}

/// Ties `key` to a controller or a note, as learning does.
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

/// Where a frequency is on the bar of a row with two ends.
fn on_bar(row: Rect, hz: f64) -> Pos2 {
    Pos2::new(row.left() + row.width() * moody_ui::cuts_at(hz) as f32, row.bottom() - 7.0)
}

/// The middle of what is said in `row`: a tag, or a button.
fn said(rig: &Rig, row: Rect, says: &str) -> Pos2 {
    let texts = rig.texts();
    let found = texts.iter().find(|(r, text)| row.contains(r.center()) && text == says);
    found.unwrap_or_else(|| panic!("no {says} in {:?}", rig.texts_in(row))).0.center()
}

#[test]
fn a_press_picks_a_value_a_knob_ties_it_and_the_next_row_waits_for_another() {
    let (mut rig, fx) = open("midi-rows", "reverb");
    let button = rig.app.fx_window(fx).unwrap().midi.expect("the button in its bar").center();
    rig.click(button, NONE);
    assert!(rig.app.message().contains("Press a value"), "{}", rig.app.message());
    let (size, before) = (row(&rig, fx, "size"), value(&rig, "size"));
    rig.click(size.center(), NONE);
    assert_eq!(value(&rig, "size"), before, "the press picks it and moves nothing");
    rig.look_at("waits", rig.app.fx_window(fx).unwrap().rect.expand(6.0));
    assert!(rig.texts_in(size).iter().any(|t| t == "turn a knob"), "{:?}", rig.texts_in(size));
    send(&mut rig, [0xb0, 21, 64]);
    let tied = ties(&rig);
    assert_eq!(tied.len(), 1);
    assert_eq!((tied[0].key.as_str(), tied[0].control, tied[0].catch), ("size", Control::Cc(21), true));
    assert!(rig.app.message().contains("CC 21 plays Size. Next: Decay"), "{}", rig.app.message());
    // The same knob, still turned, does not tie the next.
    send(&mut rig, [0xb0, 21, 70]);
    assert_eq!(ties(&rig).len(), 1);
    send(&mut rig, [0xb0, 22, 10]);
    let keys: Vec<String> = ties(&rig).iter().map(|t| t.key.clone()).collect();
    assert_eq!(keys, ["size", "decay"]);
    rig.look_at("learns", rig.app.fx_window(fx).unwrap().rect.expand(6.0));
    // Escape stops; what was tied stays, each an undo step of its own.
    rig.key(Key::Escape, NONE);
    assert!(rig.app.fx_window(fx).is_some(), "its window stays");
    send(&mut rig, [0xb0, 23, 10]);
    assert_eq!(ties(&rig).len(), 2);
    rig.key(Key::Z, CMD);
    assert_eq!(ties(&rig).len(), 1);
    rig.look_at("tied", rig.app.fx_window(fx).unwrap().rect.expand(6.0));
}

#[test]
fn a_knob_moves_nothing_until_it_passes_the_value_and_its_turn_is_one_undo_step() {
    let (mut rig, fx) = open("midi-catch", "delay");
    set(&mut rig, "mix=50");
    tie(&mut rig, "mix", "cc 21", Value::Null);
    send(&mut rig, [0xb0, 21, 110]);
    assert_eq!(value(&rig, "mix"), 50.0, "it stands higher");
    assert!(rig.app.message().contains("CC 21: turn it to 50"), "{}", rig.app.message());
    rig.look_at("ring", row(&rig, fx, "mix").expand(8.0));
    send(&mut rig, [0xb0, 21, 60]);
    assert!((value(&rig, "mix") - 47.2).abs() < 0.1, "past it, it follows: {}", value(&rig, "mix"));
    send(&mut rig, [0xb0, 21, 0]);
    assert_eq!(value(&rig, "mix"), 0.0);
    rig.wait(0.5);
    rig.frame(vec![], NONE);
    // Set by hand since, it waits again.
    set(&mut rig, "mix=80");
    send(&mut rig, [0xb0, 21, 20]);
    assert_eq!(value(&rig, "mix"), 80.0);
    rig.key(Key::Z, CMD);
    rig.key(Key::Z, CMD);
    assert_eq!(value(&rig, "mix"), 50.0, "the whole turn was one step");
}

#[test]
fn the_ends_of_a_bar_take_a_knob_each_and_never_cross() {
    let (mut rig, fx) = open("midi-ends", "delay");
    set(&mut rig, "low_cut=200 high_cut=4000");
    let bar = row(&rig, fx, "low_cut");
    rig.right_click(on_bar(bar, 200.0), NONE);
    rig.look_at("menu", rig.app.fx_window(fx).unwrap().rect.expand(6.0));
    rig.choose("Both ends, a knob each…");
    rig.look_at("low", bar.expand(8.0));
    send(&mut rig, [0xb0, 21, 10]);
    assert!(rig.texts_in(bar).iter().any(|t| t.starts_with("high end")), "{:?}", rig.texts_in(bar));
    send(&mut rig, [0xb0, 22, 110]);
    let tied: Vec<_> = ties(&rig).iter().map(|t| (t.key.clone(), t.control)).collect();
    assert_eq!(tied, [("low_cut".to_string(), Control::Cc(21)), ("high_cut".to_string(), Control::Cc(22))]);
    rig.look_at("tied", bar.expand(8.0));
    send(&mut rig, [0xb0, 22, 0]);
    assert_eq!(value(&rig, "high_cut"), moody_core::ties::value(&slot(&rig), "high_cut").unwrap().0.min.max(200.0));
    assert!(value(&rig, "low_cut") <= value(&rig, "high_cut"));
    send(&mut rig, [0xb0, 21, 1]);
    send(&mut rig, [0xb0, 21, 127]);
    assert!(value(&rig, "low_cut") <= value(&rig, "high_cut"), "the low one waits at the high one");
}

#[test]
fn one_knob_moves_both_ends_as_wide_apart_as_they_are() {
    let (mut rig, fx) = open("midi-both", "delay");
    set(&mut rig, "low_cut=200 high_cut=2000");
    let bar = row(&rig, fx, "low_cut");
    let button = rig.app.fx_window(fx).unwrap().midi.unwrap().center();
    rig.click(button, NONE);
    rig.click(on_bar(bar, 630.0), NONE);
    rig.look_at("both", bar.expand(8.0));
    send(&mut rig, [0xb0, 21, 0]);
    rig.click(button, NONE);
    let tied = ties(&rig);
    assert_eq!((tied[0].key.as_str(), tied[0].with.as_deref()), ("low_cut", Some("high_cut")));
    send(&mut rig, [0xb0, 21, 0]);
    send(&mut rig, [0xb0, 21, 127]);
    assert!((value(&rig, "high_cut") / value(&rig, "low_cut") - 10.0).abs() < 0.01);
    assert!(value(&rig, "low_cut") > 250.0, "both went up");
    // A knob of its own for an end takes the place of the one of both.
    tie(&mut rig, "high_cut", "cc 22", Value::Null);
    assert_eq!(ties(&rig).len(), 1);
}

#[test]
fn a_pad_holds_the_stutter_only_while_it_is_down_and_turns_a_freeze_over() {
    let (mut rig, fx) = open("midi-hold", "stutter");
    let (_, big) = rig.app.fx_window(fx).unwrap().params.big.unwrap();
    rig.right_click(big.center(), NONE);
    rig.choose("Control by MIDI…");
    send(&mut rig, [0x90, 36, 100]);
    assert_eq!(value(&rig, "hold"), 0.0, "tying it does not hold it");
    send(&mut rig, [0x80, 36, 0]);
    send(&mut rig, [0x90, 36, 100]);
    assert_eq!(value(&rig, "hold"), 1.0);
    rig.look_at("held", big.expand(8.0));
    send(&mut rig, [0x80, 36, 0]);
    assert_eq!(value(&rig, "hold"), 0.0);
    let (mut rig, _) = open("midi-freeze", "reverb");
    tie(&mut rig, "freeze", "note 37", Value::Null);
    send(&mut rig, [0x90, 37, 100]);
    send(&mut rig, [0x80, 37, 0]);
    assert_eq!(value(&rig, "freeze"), 1.0, "turned over, and left");
}

#[test]
fn a_time_s_knob_plays_the_note_while_the_row_shows_one_and_a_pad_takes_the_next_choice() {
    let (mut rig, _) = open("midi-time", "delay");
    set(&mut rig, "note=0");
    tie(&mut rig, "time", "note 40", Value::Null);
    set(&mut rig, "note=3");
    send(&mut rig, [0x90, 40, 100]);
    assert_eq!(value(&rig, "note"), 4.0);
    let last = moody_dsp::fx::delay::NOTES.len() - 1;
    rig.wait(0.5);
    set(&mut rig, &format!("note={last}"));
    send(&mut rig, [0x90, 40, 100]);
    assert_eq!(value(&rig, "note"), 1.0, "round to the first note, not to Off");
}

#[test]
fn an_eq_band_takes_a_knob_for_its_frequency_its_gain_and_its_q() {
    let (mut rig, fx) = open("midi-eq", "eq");
    let handle = |rig: &Rig| {
        let params = rig.app.fx_window(fx).unwrap().params;
        params.eq.unwrap().tag
    };
    // The handle is under its name.
    let tag = handle(&rig);
    rig.right_click(Pos2::new(tag.center().x, tag.bottom() + 14.0), NONE);
    let list = rig.app.choice_list_layout().expect("the list of its types");
    let line = list.lines.iter().find(|(says, _)| says == "Control by MIDI…").unwrap().1;
    rig.click(line.center(), NONE);
    rig.look_at("waits", rig.app.fx_window(fx).unwrap().rect.expand(6.0));
    for cc in [21, 22, 23] {
        send(&mut rig, [0xb0, cc, 64]);
    }
    let keys: Vec<String> = ties(&rig).iter().map(|t| t.key.clone()).collect();
    assert_eq!(keys.len(), 3, "{keys:?}");
    assert_eq!(keys, ["freq_1", "gain_1", "q_1"]);
    send(&mut rig, [0xb0, 24, 64]);
    assert_eq!(ties(&rig).len(), 3, "learning ended after the last");
    rig.look_at("tied", rig.app.fx_window(fx).unwrap().rect.expand(6.0));
}

#[test]
fn the_panel_of_a_tag_sets_the_reach_the_way_and_what_it_waits_for() {
    let (mut rig, fx) = open("midi-panel", "delay");
    tie(&mut rig, "mix", "cc 21", Value::Null);
    let mix = row(&rig, fx, "mix");
    let at = said(&rig, mix, "CC 21");
    rig.click(at, NONE);
    let panel = rig.app.tie_panel_layout().expect("its panel");
    rig.look_at("panel", rig.app.fx_window(fx).unwrap().rect.union(panel.rect).expand(8.0));
    let reach = panel.reach.unwrap();
    let on = |part: f32| Pos2::new(reach.left() + reach.width() * part, reach.center().y);
    rig.drag(on(0.99), on(0.5), NONE);
    let t = ties(&rig)[0].clone();
    assert!(t.low == 0.0 && (t.high - 0.5).abs() < 0.03, "{t:?}");
    rig.click(said(&rig, panel.rows[0].3, "Down"), NONE);
    let t = ties(&rig)[0].clone();
    assert!(t.high == 0.0 && (t.low - 0.5).abs() < 0.03, "turned round: {t:?}");
    rig.click(said(&rig, panel.rows[1].3, "Jump"), NONE);
    assert!(!ties(&rig)[0].catch);
    rig.look_at("set", rig.app.fx_window(fx).unwrap().rect.union(panel.rect).expand(8.0));
    send(&mut rig, [0xb0, 21, 0]);
    assert!((value(&rig, "mix") - 50.0).abs() < 3.0, "at once, from the far end of its reach: {}", value(&rig, "mix"));
    // Another control in its place, then none.
    rig.click(panel.again.center(), NONE);
    assert!(rig.app.tie_panel_layout().is_none());
    send(&mut rig, [0xb0, 30, 5]);
    assert_eq!((ties(&rig).len(), ties(&rig)[0].control), (1, Control::Cc(30)));
    let at = said(&rig, mix, "CC 30");
    rig.click(at, NONE);
    rig.key(Key::Escape, NONE);
    assert!(rig.app.tie_panel_layout().is_none() && rig.app.fx_window(fx).is_some(), "Escape closes the panel alone");
    rig.click(at, NONE);
    rig.click(at, NONE);
    assert!(rig.app.tie_panel_layout().is_none(), "a second click on the tag closes it");
    rig.click(at, NONE);
    rig.click(rig.app.tie_panel_layout().unwrap().off.center(), NONE);
    assert!(ties(&rig).is_empty());
}

#[test]
fn learning_a_knob_that_plays_something_says_so_and_closing_the_window_stops_it() {
    let (mut rig, fx) = open("midi-too", "reverb");
    tie(&mut rig, "size", "cc 21", Value::Null);
    rig.click(rig.app.fx_window(fx).unwrap().midi.unwrap().center(), NONE);
    rig.click(row(&rig, fx, "decay").center(), NONE);
    send(&mut rig, [0xb0, 21, 64]);
    assert!(rig.app.message().contains("CC 21 plays Decay, and Size as before"), "{}", rig.app.message());
    rig.click(rig.app.fx_window(fx).unwrap().close.center(), NONE);
    rig.frame(vec![], NONE);
    send(&mut rig, [0xb0, 40, 64]);
    assert_eq!(ties(&rig).len(), 2, "nothing more is learnt");
}

#[test]
fn an_automated_value_is_written_while_its_knob_turns_as_a_drag_of_it_is() {
    let (mut rig, fx) = open("midi-touch", "delay");
    tie(&mut rig, "mix", "cc 21", json!({ "catch": false }));
    rig.automate(0, &format!("fx:{fx}:mix"));
    rig.on_track(0, "automation.set_mode", json!({ "mode": "touch" }));
    let before = value(&rig, "mix");
    rig.key(Key::Space, NONE);
    rig.wait(0.3);
    send(&mut rig, [0xb0, 21, 127]);
    rig.wait(0.6);
    rig.key(Key::Space, NONE);
    rig.wait(0.1);
    assert_eq!(rig.undo_title().as_deref(), Some("Write automation"));
    assert_eq!(value(&rig, "mix"), before, "the value of its own stays");
}

/// A knob that turns without end, as a controller sends it: how many steps, right or left, are
/// what value.
type Endless = fn(i32) -> u8;

/// The three ways of a MiniLab II ("Relative 1" to "3") and the one with a bit for left.
const ENDLESS: [(&str, Endless); 4] = [
    ("around 64", |by| (64 + by) as u8),
    ("around 0", |by| (by & 127) as u8),
    ("around 16", |by| (16 + by) as u8),
    ("sign bit", |by| if by < 0 { (64 - by) as u8 } else { by as u8 }),
];

/// Turns it `clicks`, right or left, each a message of `speed` steps.
fn turn(rig: &mut Rig, cc: u8, knob: Endless, clicks: i32, speed: i32) {
    for _ in 0..clicks.abs() {
        assert!(rig.app.simulate_midi(moody_engine::SIM_INPUT, 0.0, [0xb0, cc, knob(clicks.signum() * speed)]));
    }
    rig.wait(0.1);
    rig.wait(0.1);
}

#[test]
fn a_knob_without_ends_is_known_as_it_is_learnt_and_moves_the_value_on_from_where_it_is() {
    for (n, (way, knob)) in ENDLESS.into_iter().enumerate() {
        for first in [1, -1] {
            let (mut rig, fx) = open(&format!("midi-endless-{n}-{}", first > 0), "delay");
            set(&mut rig, "mix=50");
            rig.click(rig.app.fx_window(fx).unwrap().midi.unwrap().center(), NONE);
            rig.click(row(&rig, fx, "mix").center(), NONE);
            turn(&mut rig, 21, knob, first, 1);
            assert!(ties(&rig).is_empty() && rig.app.message().contains("a little further"), "{way}: {}", rig.app.message());
            turn(&mut rig, 21, knob, 2 * first, 1);
            rig.key(Key::Escape, NONE);
            assert!(ties(&rig)[0].steps.is_some(), "{way}, {first}");
            // Turned to the left first, a bit for left reads as right until it turns back.
            turn(&mut rig, 21, knob, 1, 1);
            turn(&mut rig, 21, knob, -1, 1);
            assert_eq!(ties(&rig)[0].steps.map(|s| s.key()), Some(way), "{first}");
            rig.wait(0.5);
            set(&mut rig, "mix=50");
            turn(&mut rig, 21, knob, 10, 1);
            assert!((value(&rig, "mix") - (50.0 + 1000.0 / 127.0)).abs() < 0.01, "{way}: {}", value(&rig, "mix"));
            turn(&mut rig, 21, knob, -10, 3);
            assert!((value(&rig, "mix") - (50.0 - 2000.0 / 127.0)).abs() < 0.01, "a quick turn goes further");
            // One undo step, and past an end it comes back at once.
            rig.wait(0.5);
            rig.key(Key::Z, CMD);
            assert_eq!(value(&rig, "mix"), 50.0, "{way}");
            turn(&mut rig, 21, knob, 70, 3);
            assert_eq!(value(&rig, "mix"), 100.0);
            turn(&mut rig, 21, knob, -1, 1);
            assert!(value(&rig, "mix") < 99.5, "{way}: it waits for nothing");
        }
    }
}

#[test]
fn a_knob_without_ends_steps_through_choices_switches_and_both_ends_of_a_bar() {
    let (_, knob) = ENDLESS[0];
    let steps = |more: Value| {
        let mut args = json!({ "steps": "around 64" });
        args.as_object_mut().unwrap().extend(more.as_object().cloned().unwrap_or_default());
        args
    };
    let (mut rig, _) = open("midi-endless-more", "delay");
    set(&mut rig, "note=3 low_cut=200 high_cut=2000");
    tie(&mut rig, "time", "cc 21", steps(Value::Null));
    turn(&mut rig, 21, knob, 3, 1);
    assert_eq!(value(&rig, "note"), 4.0, "four clicks a note, round to the nearest");
    turn(&mut rig, 21, knob, 5, 1);
    assert_eq!(value(&rig, "note"), 5.0);
    turn(&mut rig, 21, knob, -60, 1);
    assert_eq!(value(&rig, "note"), 1.0, "it stops at the first note, not at Off");
    turn(&mut rig, 21, knob, 4, 1);
    assert_eq!(value(&rig, "note"), 2.0, "and comes back at once");
    tie(&mut rig, "low_cut", "cc 22", steps(json!({ "with": "high_cut" })));
    turn(&mut rig, 22, knob, 5, 1);
    assert!(value(&rig, "low_cut") > 205.0);
    assert!((value(&rig, "high_cut") / value(&rig, "low_cut") - 10.0).abs() < 0.01, "as wide apart");
    rig.wait(0.5);
    set(&mut rig, "high_cut=1000");
    // An end stops at the other, and goes back from there at once.
    tie(&mut rig, "low_cut", "cc 23", steps(Value::Null));
    turn(&mut rig, 23, knob, 100, 3);
    assert_eq!(value(&rig, "low_cut"), value(&rig, "high_cut"));
    turn(&mut rig, 23, knob, -1, 1);
    assert!(value(&rig, "low_cut") < value(&rig, "high_cut"));
    let (mut rig, _) = open("midi-endless-switch", "reverb");
    tie(&mut rig, "freeze", "cc 24", steps(Value::Null));
    turn(&mut rig, 24, knob, 2, 1);
    assert_eq!(value(&rig, "freeze"), 1.0, "right is on");
    turn(&mut rig, 24, knob, -1, 1);
    assert_eq!(value(&rig, "freeze"), 0.0);
}

#[test]
fn the_panel_of_a_tag_says_whether_a_knob_has_ends() {
    let (mut rig, fx) = open("midi-endless-panel", "delay");
    set(&mut rig, "mix=50");
    tie(&mut rig, "mix", "cc 21", Value::Null);
    rig.click(said(&rig, row(&rig, fx, "mix"), "CC 21"), NONE);
    let panel = rig.app.tie_panel_layout().unwrap();
    rig.look_at("ends", panel.rect.expand(8.0));
    let turns = panel.rows.iter().find(|r| r.0 == "Knob").unwrap().3;
    rig.click(said(&rig, turns, "Endless"), NONE);
    assert!(ties(&rig)[0].steps.is_some());
    let panel = rig.app.tie_panel_layout().unwrap();
    assert!(!panel.rows.iter().any(|r| r.0 == "Knob elsewhere"), "it is never elsewhere");
    rig.look_at("endless", panel.rect.expand(8.0));
    // Which steps it sends is found out as it is turned.
    turn(&mut rig, 21, ENDLESS[1].1, -10, 1);
    assert_eq!(ties(&rig)[0].steps.map(|s| s.key()), Some("around 0"));
    assert!((value(&rig, "mix") - (50.0 - 1000.0 / 127.0)).abs() < 0.01);
}

#[test]
fn an_automated_value_is_written_by_a_knob_without_ends_too() {
    let (mut rig, fx) = open("midi-endless-touch", "delay");
    tie(&mut rig, "mix", "cc 21", json!({ "steps": "around 64" }));
    rig.automate(0, &format!("fx:{fx}:mix"));
    rig.on_track(0, "automation.set_mode", json!({ "mode": "touch" }));
    rig.key(Key::Space, NONE);
    rig.wait(0.3);
    let from = value(&rig, "mix");
    turn(&mut rig, 21, ENDLESS[0].1, 20, 1);
    let to = rig.app.fx_auto_value(fx, "mix").unwrap();
    assert!((to - from - 2000.0 / 127.0).abs() < 0.5, "every step counts: {from} to {to}");
    rig.wait(0.6);
    rig.key(Key::Space, NONE);
    rig.wait(0.1);
    assert_eq!(rig.undo_title().as_deref(), Some("Write automation"));
}
