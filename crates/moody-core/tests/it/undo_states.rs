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
        board: None,
        pads: Vec::new(),
        ties: Vec::new(),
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

#[test]
fn a_change_in_a_plugins_window_is_a_step_and_undo_hands_the_old_state_out_to_load() {
    let (mut s, id, slot) = with_plugin("clean");
    select(&mut s, id);
    assert!(s.record_settings(slot, "Amp: Drive", Some("clean".into()), Some("crunch".into())));
    assert_eq!(state_of(&s, slot).as_deref(), Some("crunch"));
    assert_eq!(s.undo_title(), Some("Amp: Drive"));
    assert!(s.undo());
    assert_eq!(state_of(&s, slot).as_deref(), Some("clean"));
    assert_eq!(s.take_loads(), vec![(slot, Some("clean".to_string()))]);
    assert!(s.redo());
    assert_eq!(state_of(&s, slot).as_deref(), Some("crunch"));
    assert_eq!(s.take_loads(), vec![(slot, Some("crunch".to_string()))]);
    // The same settings again make no step.
    assert!(!s.record_settings(slot, "Amp: Drive", Some("crunch".into()), Some("crunch".into())));
    assert_eq!(s.undo_title(), Some("Amp: Drive"));
}

#[test]
fn settings_steps_and_other_steps_undo_in_order() {
    let (mut s, id, slot) = with_plugin("clean");
    select(&mut s, id);
    s.run("track.set_pan", json!({ "pan": 0.5 })).unwrap();
    s.record_settings(slot, "Amp settings", Some("clean".into()), Some("crunch".into()));
    s.run("track.set_pan", json!({ "pan": -0.5 })).unwrap();
    assert!(s.undo());
    // The pan goes back and the plug-in keeps the settings it has.
    assert_eq!(s.project().track(id).unwrap().props.pan, 0.5);
    assert_eq!(state_of(&s, slot).as_deref(), Some("crunch"));
    assert!(s.take_loads().is_empty());
    assert!(s.undo());
    assert_eq!(state_of(&s, slot).as_deref(), Some("clean"));
    assert!(s.undo());
    assert_eq!(s.project().track(id).unwrap().props.pan, 0.0);
    assert_eq!(state_of(&s, slot).as_deref(), Some("clean"));
}

#[test]
fn a_knob_turned_on_a_big_state_keeps_one_piece_more() {
    // Two states that differ in one byte share every piece but one.
    let mut seed = 1u32;
    let big: String = (0..93_000)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            char::from(b'A' + (seed >> 24) as u8 % 26)
        })
        .collect();
    let (mut s, _, slot) = with_plugin(&big);
    let mut turned = big.clone().into_bytes();
    turned[50_000] = b'z';
    let turned = String::from_utf8(turned).unwrap();
    s.record_settings(slot, "Amp: Drive", Some(big.clone()), Some(turned.clone()));
    let first = s.history_state_bytes();
    assert!(first >= big.len());
    let mut again = turned.clone().into_bytes();
    again[60_000] = b'z';
    s.record_settings(slot, "Amp: Drive", Some(turned), Some(String::from_utf8(again).unwrap()));
    assert!(s.history_state_bytes() - first <= 4096, "a second state kept {} bytes more", s.history_state_bytes() - first);
}

#[test]
fn a_macro_that_fails_puts_a_plugins_state_back() {
    let (mut s, id, slot) = with_plugin("mine");
    select(&mut s, id);
    let plan = vec![
        moody_core::Planned { step: "1".into(), action: "track.set_pan".into(), args: json!({ "pan": 0.5 }) },
        moody_core::Planned { step: "2".into(), action: "no.such_action".into(), args: Value::Null },
    ];
    assert!(s.run_plan("Both", &plan).is_err());
    assert_eq!(state_of(&s, slot).as_deref(), Some("mine"));
}

mod kept {
    use super::*;
    use moody_core::{Kept, Store, forget_history, load_history, save_history};
    use std::path::{Path, PathBuf};

    fn scratch(test: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        moody_core::canonical(&dir).unwrap()
    }

    fn first_with_pan(first: &Project, id: TrackId) -> Project {
        let mut p = first.clone();
        let props = TrackProps { pan: 0.5, ..p.track(id).unwrap().props.clone() };
        Op::SetTrack { id, props }.apply(&mut p).unwrap();
        p
    }

    fn reopen(store: &Store) -> Session {
        let (_, project) = Store::open(&store.document()).unwrap();
        Session::new(project)
    }

    #[test]
    fn a_project_set_to_keep_no_history_drops_what_was_kept_and_keeps_none() {
        let dir = scratch("history_off");
        let store = Store::create(&dir.join("Song")).unwrap();
        let (mut s, id, _) = with_plugin("clean");
        select(&mut s, id);
        s.run("track.set_pan", json!({ "pan": 0.5 })).unwrap();
        store.save(s.project()).unwrap();
        save_history(&store, &mut s).unwrap();
        let file = store.dir().join(".moody").join("history");
        assert!(file.exists());
        s.run("project.keep_history", json!({ "steps": "off" })).unwrap();
        store.save(s.project()).unwrap();
        save_history(&store, &mut s).unwrap();
        assert!(!file.exists());
        let mut again = reopen(&store);
        assert_eq!(load_history(&store, &mut again).unwrap(), Kept::None);
        // A number keeps that many of the newest.
        s.run("project.keep_history", json!({ "steps": "2" })).unwrap();
        store.save(s.project()).unwrap();
        save_history(&store, &mut s).unwrap();
        let mut again = reopen(&store);
        assert_eq!(load_history(&store, &mut again).unwrap(), Kept::Steps(2));
    }

    #[test]
    fn the_history_is_kept_with_the_project_and_undoes_after_opening_again() {
        let dir = scratch("history_kept");
        let store = Store::create(&dir.join("Song")).unwrap();
        let (mut s, id, slot) = with_plugin("clean");
        let first = s.project().clone();
        select(&mut s, id);
        s.run("track.set_pan", json!({ "pan": 0.5 })).unwrap();
        s.record_settings(slot, "Amp settings", Some("clean".into()), Some("crunch".into()));
        s.run("track.set_gain", json!({ "db": -3.0 })).unwrap();
        s.undo();
        store.save(s.project()).unwrap();
        save_history(&store, &mut s).unwrap();

        let mut again = reopen(&store);
        assert_eq!(load_history(&store, &mut again).unwrap(), Kept::Steps(4));
        assert_eq!(again.undo_titles(), vec!["Amp settings", "Set track pan", "Set up"]);
        assert!(again.redo());
        assert_eq!(again.project().track(id).unwrap().props.gain_db, -3.0);
        while again.undo() {}
        assert!(again.project().tracks.is_empty());
        // Back up through the plug-in's settings, which come back from the kept pieces.
        assert!(again.redo() && again.redo());
        assert_eq!(*again.project(), first_with_pan(&first, id));
        assert_eq!(state_of(&again, slot).as_deref(), Some("clean"));
        assert!(again.redo());
        assert_eq!(state_of(&again, slot).as_deref(), Some("crunch"));
    }

    #[test]
    fn a_deleted_item_whose_recording_nothing_else_uses_comes_back_after_opening_again() {
        let dir = scratch("history_media");
        let store = Store::create(&dir.join("Song")).unwrap();
        let mut s = Session::new(Project::new());
        let source = Source {
            id: SourceId::new(),
            path: "audio/take.wav".into(),
            hash: "h".into(),
            rate: 48_000,
            channels: 1,
            frames: 96_000,
        };
        let item = Item::new(source.id, 0.0, 2.0, 0.0);
        let id = item.id;
        let mut track = Track::new("Guitar");
        track.lanes[0].items.push(item);
        s.edit("Import", |t| {
            t.apply(Op::AddSource(source.clone()))?;
            t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index: 0 }, track })
        })
        .unwrap();
        s.view_mut().selection.items.insert(id);
        s.run("item.delete", json!({})).unwrap();
        store.save(s.project()).unwrap();
        save_history(&store, &mut s).unwrap();

        let mut again = reopen(&store);
        assert_eq!(load_history(&store, &mut again).unwrap(), Kept::Steps(2));
        assert!(again.project().item(id).is_none());
        assert!(again.undo());
        assert!(again.project().item(id).is_some());
        assert_eq!(again.project().source(source.id), Some(&source));
        // Before the import, saved there and opened again: redo brings item and source back.
        assert!(again.undo());
        assert!(again.project().sources.is_empty());
        store.save(again.project()).unwrap();
        save_history(&store, &mut again).unwrap();
        let mut third = reopen(&store);
        assert_eq!(load_history(&store, &mut third).unwrap(), Kept::Steps(2));
        assert!(third.redo());
        assert!(third.project().item(id).is_some() && third.project().source(source.id).is_some());
    }

    #[test]
    fn a_cleared_history_is_gone_after_opening_again_and_the_song_is_not() {
        let dir = scratch("history_cleared");
        let store = Store::create(&dir.join("Song")).unwrap();
        let (mut s, id, _) = with_plugin("clean");
        select(&mut s, id);
        s.run("track.set_pan", json!({ "pan": 0.5 })).unwrap();
        s.run("track.set_gain", json!({ "db": -3.0 })).unwrap();
        s.undo();
        store.save(s.project()).unwrap();
        s.mark_saved();
        save_history(&store, &mut s).unwrap();
        let song = s.project().clone();
        assert_eq!(s.clear_history(), 3);
        forget_history(&store).unwrap();
        forget_history(&store).expect("nothing left to remove is no error");
        assert!(!s.dirty() && !s.undo() && !s.redo());
        assert_eq!((s.project(), s.history_len(), s.history_saved().map(|(n, _)| n)), (&song, (0, 0), Some(0)));
        assert_eq!(s.history_state_bytes(), 0);
        let mut again = reopen(&store);
        assert_eq!(load_history(&store, &mut again).unwrap(), Kept::None);
        assert_eq!(*again.project(), song);
        // What is done from here on is kept as before.
        s.run("track.set_pan", json!({ "pan": 0.1 })).unwrap();
        store.save(s.project()).unwrap();
        save_history(&store, &mut s).unwrap();
        assert_eq!(load_history(&store, &mut reopen(&store)).unwrap(), Kept::Steps(1));
    }

    #[test]
    fn a_history_of_another_format_or_a_broken_one_is_dropped_and_the_song_opens() {
        let dir = scratch("history_format");
        let store = Store::create(&dir.join("Song")).unwrap();
        let (mut s, id, _) = with_plugin("clean");
        select(&mut s, id);
        s.run("track.set_pan", json!({ "pan": 0.5 })).unwrap();
        store.save(s.project()).unwrap();
        // The document as an older Moody wrote it, with the history that belongs to it.
        let text = std::fs::read_to_string(store.document()).unwrap();
        let old = text.replacen(&format!("\"format\": {FORMAT}"), &format!("\"format\": {}", FORMAT - 1), 1);
        assert_ne!(old, text);
        std::fs::write(store.document(), old).unwrap();
        save_history(&store, &mut s).unwrap();
        let mut again = reopen(&store);
        assert_eq!(load_history(&store, &mut again).unwrap(), Kept::Stale);
        assert!(again.undo_titles().is_empty() && again.project().track(id).is_some());

        store.save(s.project()).unwrap();
        let file = store.dir().join(".moody").join("history");
        std::fs::write(&file, b"not a history").unwrap();
        let mut again = reopen(&store);
        assert!(load_history(&store, &mut again).is_err());
        assert!(again.undo_titles().is_empty() && again.project().track(id).is_some());
        // The next save puts a good one in its place.
        save_history(&store, &mut s).unwrap();
        assert_eq!(load_history(&store, &mut again).unwrap(), Kept::Steps(2));
    }

    #[test]
    fn a_document_changed_since_drops_the_history() {
        let dir = scratch("history_stale");
        let store = Store::create(&dir.join("Song")).unwrap();
        let (mut s, id, _) = with_plugin("clean");
        select(&mut s, id);
        s.run("track.set_pan", json!({ "pan": 0.5 })).unwrap();
        store.save(s.project()).unwrap();
        save_history(&store, &mut s).unwrap();
        s.run("track.set_pan", json!({ "pan": 0.7 })).unwrap();
        store.save(s.project()).unwrap();
        let mut again = reopen(&store);
        assert_eq!(load_history(&store, &mut again).unwrap(), Kept::Stale);
        assert!(again.undo_titles().is_empty());
    }
}
