//! Undo steps leave out the plug-ins' state: undo never changes a plug-in's settings, and a
//! track's whole chain, state and all, was copied for every pan move on it.

use moody_core::Session;
use moody_model::*;
use serde_json::{Value, json};

/// A track with a plug-in whose state is `big`, and the slot's id.
fn with_plugin(big: &str) -> (Session, TrackId, FxId) {
    let mut s = Session::new(Project::new());
    let mut track = Track::new("Guitar");
    let fx = FxSlot {
        id: FxId::new(),
        kind: FxKind::Plugin { format: PluginFormat::Clap, id: "test.amp".into(), name: "Amp".into(), state: Some(big.into()) },
        bypass: false,
        file: None,
    };
    let (id, slot) = (track.id, fx.id);
    track.props.fx.push(fx);
    s.edit("Set up", |t| t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index: 0 }, track })).unwrap();
    (s, id, slot)
}

fn state_of(s: &Session, slot: FxId) -> Option<String> {
    let fx = s.project().tracks_flat().into_iter().flat_map(|(t, _)| t.props.fx.clone()).find(|f| f.id == slot)?;
    match fx.kind {
        FxKind::Plugin { state, .. } => state,
        FxKind::Builtin { .. } => None,
    }
}

fn select(s: &mut Session, id: TrackId) {
    s.view_mut().selection = Default::default();
    s.view_mut().selection.tracks.insert(id);
}

#[test]
fn a_pan_move_on_a_track_with_a_plugin_does_not_keep_the_plugins_state() {
    let big = "A".repeat(200_000);
    let (mut s, id, _) = with_plugin(&big);
    let before = s.history_bytes();
    select(&mut s, id);
    for pan in [0.1, 0.2, 0.3, 0.4, 0.5] {
        s.run("track.set_pan", json!({ "pan": pan })).unwrap();
    }
    let each = (s.history_bytes() - before) / 5;
    assert!(each < 2_000, "a pan step takes {each} bytes");
}

#[test]
fn undo_and_redo_leave_the_plugins_settings_as_they_are_now() {
    let (mut s, id, slot) = with_plugin("first");
    select(&mut s, id);
    s.run("track.set_pan", json!({ "pan": 0.5 })).unwrap();
    s.take_changes();
    // The plug-in's settings changed after the step, as the window writes them.
    assert!(s.store_fx_state(slot, Some("second".into())));
    assert!(s.undo());
    assert_eq!(s.project().track(id).unwrap().props.pan, 0.0);
    assert_eq!(state_of(&s, slot).as_deref(), Some("second"));
    assert!(s.redo());
    assert_eq!(s.project().track(id).unwrap().props.pan, 0.5);
    assert_eq!(state_of(&s, slot).as_deref(), Some("second"));
    // What the crash journal is handed replays with the state, not without it.
    let mut replay = s.project().clone();
    let changes = s.take_changes();
    assert!(changes.iter().all(|c| c.ops.iter().all(|op| match op {
        Op::SetTrack { props, .. } => props.fx.iter().all(|f| matches!(&f.kind, FxKind::Plugin { state: Some(_), .. })),
        _ => true,
    })));
    for op in changes.into_iter().flat_map(|c| c.ops) {
        op.apply(&mut replay).unwrap();
    }
    assert_eq!(replay, *s.project());
}

#[test]
fn a_removed_plugin_comes_back_with_its_state() {
    let (mut s, _, slot) = with_plugin("mine");
    s.run("fx.remove", json!({ "fx": slot.to_string() })).unwrap();
    assert_eq!(state_of(&s, slot), None);
    assert!(s.undo());
    assert_eq!(state_of(&s, slot).as_deref(), Some("mine"));
    // Undone and redone again, the state is not lost on the way.
    assert!(s.redo());
    assert!(s.undo());
    assert_eq!(state_of(&s, slot).as_deref(), Some("mine"));
}

#[test]
fn a_deleted_track_comes_back_with_its_plugins_state() {
    let (mut s, id, slot) = with_plugin("mine");
    select(&mut s, id);
    s.run("track.delete", Value::Null).unwrap();
    assert!(s.undo());
    assert_eq!(state_of(&s, slot).as_deref(), Some("mine"));
}
