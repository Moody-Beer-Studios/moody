//! Versions of built-ins and of the stretching (design page `#soundversions`): a new one takes
//! the newest, what a document, a copy or a preset brings keeps its own, and one is chosen
//! as one undo step with its values kept. `test.two` is a built-in for tests with two.

use crate::warp::{item, two};
use moody_core::{Error, Session};
use moody_dsp::fx::testing::TWO;
use moody_model::stretching::testing::two_versions;
use moody_model::*;
use serde_json::{Value, json};

/// A track "A", selected, with a `test.two`.
fn session() -> (Session, TrackId) {
    let mut s = Session::new(Project::new());
    let track = Track::new("A");
    let id = track.id;
    s.edit("Set up", |t| t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index: 0 }, track })).unwrap();
    s.view_mut().selection.tracks = [id].into();
    s.run("fx.add", json!({ "kind": TWO })).unwrap();
    (s, id)
}

fn chain(s: &Session, id: TrackId) -> Vec<FxSlot> {
    s.project().track(id).unwrap().props.fx.clone()
}

fn version(slot: &FxSlot) -> u32 {
    slot.kind.version().unwrap()
}

fn refused(s: &mut Session, id: &str, args: Value) -> String {
    let before = s.project().clone();
    let why = match s.run(id, args) {
        Err(Error::Refused(why)) => why,
        other => panic!("{id} was not refused: {other:?}"),
    };
    assert_eq!(*s.project(), before);
    why
}

#[test]
fn a_new_built_in_takes_the_newest_version_and_a_document_without_one_reads_as_the_first() {
    let (mut s, a) = session();
    let slot = chain(&s, a)[0].clone();
    assert_eq!(version(&slot), 2);
    let kept = serde_json::to_value(&slot.kind).unwrap();
    assert!(kept.to_string().contains("\"version\":2"), "{kept}");
    // One with a single version is at 1, and says nothing in the file.
    s.run("fx.add", json!({ "kind": "eq" })).unwrap();
    let eq = chain(&s, a)[1].kind.clone();
    assert_eq!(eq.version(), Some(1));
    let old = serde_json::to_value(&eq).unwrap();
    assert!(!old.to_string().contains("version"), "{old}");
    assert_eq!(serde_json::from_value::<FxKind>(old).unwrap(), eq);
}

#[test]
fn a_version_is_chosen_as_one_undo_step_and_the_values_stay_also_one_it_has_not() {
    let (mut s, a) = session();
    let fx = chain(&s, a)[0].id.to_string();
    s.run("fx.set_params", json!({ "fx": fx, "values": "gain=-6 shape=80" })).unwrap();
    let before = s.project().clone();
    s.run("fx.set_version", json!({ "fx": fx, "version": 1 })).unwrap();
    let slot = chain(&s, a)[0].clone();
    assert_eq!(version(&slot), 1);
    assert!(!slot.kind.same_processor(&FxKind::builtin_at(TWO, 2)), "the engine makes another");
    // Shape is not the first's: it cannot be set there, and is kept.
    let why = refused(&mut s, "fx.set_param", json!({ "fx": fx, "param": "shape", "value": 10.0 }));
    assert!(why.contains("not \"shape\""), "{why}");
    s.run("fx.set_version", json!({ "fx": fx, "version": 2 })).unwrap();
    assert_eq!(*s.project(), before, "as it was, Shape too");
    assert!(s.undo() && s.undo());
    assert_eq!(*s.project(), before);
    // The one it plays already is no step.
    let steps = s.undo_title().map(String::from);
    s.run("fx.set_version", json!({ "fx": fx, "version": 2 })).unwrap();
    assert_eq!(s.undo_title().map(String::from), steps);
}

#[test]
fn a_version_there_is_not_is_refused() {
    let (mut s, a) = session();
    let fx = chain(&s, a)[0].id.to_string();
    let why = refused(&mut s, "fx.set_version", json!({ "fx": fx, "version": 3 }));
    assert_eq!(why, "this Moody has no version 3 of Two");
    refused(&mut s, "fx.set_version", json!({ "fx": fx, "version": 1.5 }));
    refused(&mut s, "fx.set_version", json!({ "fx": fx, "version": 1, "node": 2 }));
}

#[test]
fn a_copy_and_a_choice_in_the_fx_list_of_the_same_kind_keep_the_version_and_another_kind_is_new() {
    let (mut s, a) = session();
    let fx = chain(&s, a)[0].id.to_string();
    s.run("fx.set_version", json!({ "fx": fx, "version": 1 })).unwrap();
    s.run("fx.copy", json!({ "fx": fx, "index": 1 })).unwrap();
    assert_eq!(chain(&s, a).iter().map(version).collect::<Vec<_>>(), [1, 1]);
    s.run("track.duplicate", Value::Null).unwrap();
    let copy = s.project().tracks_flat()[1].0.id;
    assert_eq!(chain(&s, copy).iter().map(version).collect::<Vec<_>>(), [1, 1]);
    s.run("fx.replace", json!({ "fx": fx, "kind": TWO })).unwrap();
    assert_eq!(version(&chain(&s, a)[0]), 1, "the same again changes nothing");
    s.run("fx.replace", json!({ "fx": fx, "kind": "eq" })).unwrap();
    let eq = chain(&s, a)[0].id.to_string();
    s.run("fx.replace", json!({ "fx": eq, "kind": TWO })).unwrap();
    assert_eq!(version(&chain(&s, a)[0]), 2);
}

#[test]
fn a_node_of_a_pedal_board_has_a_version_of_its_own() {
    let (mut s, a) = session();
    s.run("fx.add", json!({ "kind": "board" })).unwrap();
    let board = chain(&s, a)[1].id.to_string();
    s.run("board.add_node", json!({ "fx": board, "kind": TWO, "x": 80.0, "y": 80.0, "into": "in>out" })).unwrap();
    let node = |s: &Session| chain(s, a)[1].board().nodes[0].clone();
    let id = node(&s).id;
    assert_eq!(node(&s).kind.version(), Some(2));
    s.run("fx.set_version", json!({ "fx": board, "node": id, "version": 1 })).unwrap();
    assert_eq!(node(&s).kind.version(), Some(1));
    // Its values are those of the first.
    let keys: Vec<String> = moody_core::board::keys(&chain(&s, a)[1]).into_iter().map(|(k, _)| k).collect();
    assert!(keys.contains(&format!("n{id}.gain")) && !keys.contains(&format!("n{id}.shape")), "{keys:?}");
    assert!(s.undo());
    assert_eq!(node(&s).kind.version(), Some(2));
}

#[test]
fn an_item_takes_the_newest_stretching_when_it_is_first_stretched_and_keeps_it() {
    // Made while there was one version.
    let mut k = two(false);
    let (a, b) = (k.a, k.b);
    let id = item(&k.s, a).id;
    k.s.view_mut().selection.items = [id].into();
    k.s.run("item.set_stretch", json!({ "ratio": 1.5 })).unwrap();
    two_versions(true);
    // Stretched already: stretched on, it keeps the first.
    k.s.run("item.set_stretch", json!({ "ratio": 1.25 })).unwrap();
    k.s.run("item.set_pitch", json!({ "semitones": 2.0 })).unwrap();
    assert_eq!(item(&k.s, a).stretch_version, 1);
    // The other never was: the second it is, and undone it is as it was.
    let before = item(&k.s, b);
    assert_eq!(before.stretch_version, 1);
    k.s.view_mut().selection.items = [before.id].into();
    k.s.run("item.set_pitch", json!({ "semitones": 2.0 })).unwrap();
    assert_eq!(item(&k.s, b).stretch_version, 2);
    assert!(k.s.undo());
    assert_eq!(item(&k.s, b), before);
    assert!(k.s.redo());
    // Split and duplicated, the parts keep the version they came from.
    k.s.view_mut().selection.items = [id].into();
    k.s.run("item.duplicate", Value::Null).unwrap();
    let versions: Vec<u32> = k.s.project().track(a).unwrap().lanes[0].items.iter().map(|i| i.stretch_version).collect();
    assert_eq!(versions, [1, 1]);
    two_versions(false);
}

#[test]
fn the_selected_items_are_stretched_with_the_version_chosen_and_so_are_their_counterparts() {
    let mut k = two(true);
    let id = item(&k.s, k.a).id;
    k.s.view_mut().selection.items = [id].into();
    // With one version there is nothing to choose.
    assert!(matches!(k.s.run("item.set_stretch_version", json!({ "version": 1 })), Err(Error::Disabled(_))));
    two_versions(true);
    refused(&mut k.s, "item.set_stretch_version", json!({ "version": 3 }));
    k.s.run("item.set_stretch_version", json!({ "version": 2 })).unwrap();
    assert_eq!((item(&k.s, k.a).stretch_version, item(&k.s, k.b).stretch_version), (2, 2));
    assert!(k.s.undo());
    assert_eq!((item(&k.s, k.a).stretch_version, item(&k.s, k.b).stretch_version), (1, 1));
    two_versions(false);
}

#[test]
fn a_track_preset_keeps_the_version_it_was_saved_with() {
    let (mut s, a) = session();
    let fx = chain(&s, a)[0].id.to_string();
    s.run("fx.set_version", json!({ "fx": fx, "version": 1 })).unwrap();
    let track = s.project().track(a).unwrap();
    let preset = TrackPreset::of("Old", track, s.project());
    let read = TrackPreset::from_json(&preset.to_json()).unwrap();
    let to = Track::new("New");
    assert_eq!(version(&read.apply(to.id, &to.props, s.project()).props.fx[0]), 1);
}
