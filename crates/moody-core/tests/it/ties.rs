//! Values of a built-in tied to MIDI: kept on its slot or in a board's graph, each tie one
//! undo step, and written so that an older song reads as it was.

use moody_core::Session;
use moody_model::board::{Control, Steps, Tie};
use moody_model::*;
use serde_json::{Value, json};

fn with_fx(kind: &str) -> (Session, String) {
    let mut s = Session::new(Project::new());
    s.run("track.add", Value::Null).unwrap();
    s.run("fx.add", json!({ "kind": kind })).unwrap();
    let fx = s.project().tracks[0].props.fx[0].id.to_string();
    (s, fx)
}

fn ties(s: &Session) -> Vec<Tie> {
    s.project().tracks[0].props.fx[0].ties().to_vec()
}

fn keys(s: &Session) -> Vec<(String, Control)> {
    ties(s).into_iter().map(|t| (t.key, t.control)).collect()
}

#[test]
fn a_reverb_s_values_are_tied_on_its_slot_and_a_control_may_play_several() {
    let (mut s, fx) = with_fx("reverb");
    for key in ["decay", "size"] {
        s.run("fx.tie_midi", json!({ "fx": fx, "key": key, "control": "cc 21" })).unwrap();
    }
    assert_eq!(keys(&s), [("decay".into(), Control::Cc(21)), ("size".into(), Control::Cc(21))]);
    assert!(ties(&s)[0].catch, "a new one catches");
    assert!(s.run("fx.tie_midi", json!({ "fx": fx, "key": "drive", "control": "cc 1" })).is_err(), "it has no drive");
    s.run("fx.tie_midi", json!({ "fx": fx, "key": "size", "control": "cc 22" })).unwrap();
    assert_eq!(keys(&s)[1], ("size".into(), Control::Cc(22)), "one tie for a value");
    assert!(s.undo());
    assert_eq!(keys(&s)[1], ("size".into(), Control::Cc(21)), "a tie is one undo step");
    s.run("fx.untie_midi", json!({ "fx": fx, "key": "decay" })).unwrap();
    assert_eq!(keys(&s).len(), 1);
    assert!(s.run("fx.untie_midi", json!({ "fx": fx, "key": "decay" })).is_err());
}

#[test]
fn a_tie_of_both_ends_takes_the_place_of_the_ends_own_and_they_of_it() {
    let (mut s, fx) = with_fx("delay");
    for (key, cc) in [("low_cut", "cc 1"), ("high_cut", "cc 2")] {
        s.run("fx.tie_midi", json!({ "fx": fx, "key": key, "control": cc })).unwrap();
    }
    s.run("fx.tie_midi", json!({ "fx": fx, "key": "low_cut", "with": "high_cut", "control": "cc 3" })).unwrap();
    assert_eq!(keys(&s), [("low_cut".into(), Control::Cc(3))]);
    assert!(ties(&s)[0].plays("high_cut"));
    s.run("fx.tie_midi", json!({ "fx": fx, "key": "high_cut", "control": "cc 4" })).unwrap();
    assert_eq!(keys(&s), [("high_cut".into(), Control::Cc(4))]);
}

#[test]
fn how_a_tie_plays_is_set_and_a_copied_fx_carries_it() {
    let (mut s, fx) = with_fx("stutter");
    s.run("fx.tie_midi", json!({ "fx": fx, "key": "hold", "control": "note 36", "held": true })).unwrap();
    s.run("fx.set_midi_play", json!({ "fx": fx, "key": "hold", "catch": false, "held": false })).unwrap();
    s.run("fx.set_midi_range", json!({ "fx": fx, "key": "hold", "low": 80, "high": 20 })).unwrap();
    let tie = ties(&s).remove(0);
    assert_eq!((tie.held, tie.catch, tie.low, tie.high), (false, false, 0.8, 0.2));
    s.run("fx.copy", json!({ "fx": fx, "index": 1, "track": "" })).unwrap();
    let slots = &s.project().tracks[0].props.fx;
    assert_eq!((slots.len(), slots[0].ties()), (2, slots[1].ties()));
}

#[test]
fn a_tie_from_before_there_was_catching_jumps_as_it_did() {
    let old = json!({ "key": "n2.drive", "channel": 1, "control": { "cc": 11 } });
    let tie: Tie = serde_json::from_value(old.clone()).unwrap();
    assert!(!tie.catch && !tie.held && tie.with.is_none() && (tie.low, tie.high) == (0.0, 1.0));
    assert_eq!(serde_json::to_value(&tie).unwrap(), old, "and is written as it was");
}

#[test]
fn a_knob_without_ends_is_kept_with_how_it_sends_its_steps() {
    let (mut s, fx) = with_fx("reverb");
    s.run("fx.tie_midi", json!({ "fx": fx, "key": "size", "control": "cc 21" })).unwrap();
    assert!(!serde_json::to_string(&ties(&s)[0]).unwrap().contains("steps"), "as it was written before there was this");
    s.run("fx.set_midi_steps", json!({ "fx": fx, "key": "size", "steps": "around 16" })).unwrap();
    assert_eq!(ties(&s)[0].steps, Some(Steps::Around16));
    let read: Tie = serde_json::from_str(&serde_json::to_string(&ties(&s)[0]).unwrap()).unwrap();
    assert_eq!(read, ties(&s)[0]);
    assert!(s.run("fx.set_midi_steps", json!({ "fx": fx, "key": "size", "steps": "sideways" })).is_err());
    s.run("fx.set_midi_steps", json!({ "fx": fx, "key": "size", "steps": "" })).unwrap();
    assert_eq!(ties(&s)[0].steps, None);
}
