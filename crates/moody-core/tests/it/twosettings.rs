//! An fx's two settings, and its level matched to what goes into it (`twosettings.rs`).

use moody_core::{Session, twosettings::level};
use moody_model::*;
use serde_json::{Value, json};

fn with(slot: FxSlot) -> (Session, FxId) {
    let mut s = Session::new(Project::new());
    let mut track = Track::new("Guitar");
    let fx = slot.id;
    track.props.fx.push(slot);
    s.edit("Set up", |t| t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index: 0 }, track })).unwrap();
    s.take_changes();
    (s, fx)
}

fn builtin(name: &str) -> (Session, FxId) {
    with(FxSlot::new(FxKind::builtin(name)))
}

fn slot(s: &Session, fx: FxId) -> FxSlot {
    s.slot(fx).unwrap().clone()
}

fn value(slot: &FxSlot, name: &str) -> f64 {
    let FxKind::Builtin { params, .. } = &slot.kind else { panic!("not a built-in") };
    params.get(name).copied().unwrap_or(f64::NAN)
}

fn run(s: &mut Session, action: &str, fx: FxId, mut args: Value) {
    args["fx"] = json!(fx.to_string());
    s.run(action, args).unwrap();
}

fn set(s: &mut Session, fx: FxId, param: &str, value: f64) {
    run(s, "fx.set_param", fx, json!({ "param": param, "value": value }));
}

fn go(s: &mut Session, fx: FxId) {
    run(s, "fx.other_setting", fx, json!({}));
}

#[test]
fn b_begins_as_a_copy_of_a_and_the_one_heard_is_the_slots_own() {
    let (mut s, fx) = builtin("compressor");
    set(&mut s, fx, "threshold", -20.0);
    go(&mut s, fx);
    let b = slot(&s, fx);
    assert!(b.on_b && b.other.as_deref() == Some(&b.setting()));
    set(&mut s, fx, "threshold", -40.0);
    go(&mut s, fx);
    let a = slot(&s, fx);
    assert!(!a.on_b && value(&a, "threshold") == -20.0);
    assert_eq!(value(&a.other_slot().unwrap(), "threshold"), -40.0);
    s.undo();
    assert_eq!((slot(&s, fx).on_b, value(&slot(&s, fx), "threshold")), (true, -40.0));
    s.undo();
    s.undo();
    let first = slot(&s, fx);
    assert!(first.other.is_none() && !first.on_b && value(&first, "threshold") == -20.0);
    s.redo();
    s.redo();
    s.redo();
    assert_eq!(slot(&s, fx), a);
    // Written and read back as it is, and one with neither is written as before.
    let text = serde_json::to_string(&a).unwrap();
    assert_eq!(serde_json::from_str::<FxSlot>(&text).unwrap(), a);
    assert_eq!(serde_json::to_value(FxSlot::new(FxKind::builtin("eq"))).unwrap().as_object().unwrap().len(), 2);
}

#[test]
fn going_to_and_fro_to_hear_them_leaves_no_steps() {
    let (mut s, fx) = builtin("delay");
    go(&mut s, fx);
    set(&mut s, fx, "mix", 60.0);
    let steps = s.undo_len();
    for _ in 0..4 {
        go(&mut s, fx);
        assert_eq!(s.undo_len(), steps + 1, "one step to A");
        go(&mut s, fx);
        assert_eq!(s.undo_len(), steps, "and back is where it was");
    }
    assert_eq!(value(&slot(&s, fx), "mix"), 60.0);
    s.undo();
    assert!(value(&slot(&s, fx), "mix").is_nan(), "undo takes back the change");
}

#[test]
fn a_setting_is_copied_to_the_other_or_the_other_forgotten() {
    let (mut s, fx) = builtin("delay");
    go(&mut s, fx);
    set(&mut s, fx, "mix", 60.0);
    run(&mut s, "fx.copy_setting", fx, json!({}));
    assert_eq!(value(&slot(&s, fx).other_slot().unwrap(), "mix"), 60.0);
    run(&mut s, "fx.forget_setting", fx, json!({}));
    let one = slot(&s, fx);
    assert!(one.other.is_none() && !one.on_b && value(&one, "mix") == 60.0, "the one heard stays, as A");
}

#[test]
fn a_matched_level_is_listened_to_again_after_a_change_and_let_go_when_set_by_hand() {
    let (mut s, fx) = builtin("compressor");
    set(&mut s, fx, "auto_makeup", 1.0);
    run(&mut s, "fx.match_level", fx, json!({}));
    let on = slot(&s, fx);
    assert_eq!((on.matched, value(&on, "auto_makeup")), (Match::Due, 0.0), "in the place of Auto");
    let steps = s.undo_len();
    s.take_changes();
    assert!(s.level_matched(fx, 6.04));
    assert_eq!((slot(&s, fx).matched, level(&slot(&s, fx))), (Match::Set, 6.0));
    assert_eq!((s.undo_len(), s.take_changes().len()), (steps, 1), "no step, and in the journal");

    set(&mut s, fx, "ratio", 8.0);
    assert_eq!(slot(&s, fx).matched, Match::Due);
    s.level_matched(fx, 9.0);
    // The level goes back with the change that had it listen.
    s.undo();
    assert_eq!((slot(&s, fx).matched, level(&slot(&s, fx))), (Match::Set, 6.0));
    s.redo();
    assert_eq!((slot(&s, fx).matched, level(&slot(&s, fx))), (Match::Set, 9.0));

    // Each setting has its own.
    go(&mut s, fx);
    set(&mut s, fx, "threshold", -40.0);
    s.level_matched(fx, 14.0);
    go(&mut s, fx);
    assert_eq!((slot(&s, fx).matched, level(&slot(&s, fx))), (Match::Set, 9.0));

    // The bypass, a tie or the pan of the track are no change of it.
    run(&mut s, "fx.toggle_bypass", fx, json!({}));
    assert_eq!(slot(&s, fx).matched, Match::Set);
    set(&mut s, fx, "makeup", 3.0);
    assert_eq!(slot(&s, fx).matched, Match::Off, "set by hand");
    assert!(!s.level_matched(fx, 5.0));
}

#[test]
fn an_fx_without_a_level_has_one_after_it_and_an_instrument_or_a_meter_is_not_matched() {
    let (mut s, fx) = builtin("delay");
    run(&mut s, "fx.match_level", fx, json!({}));
    s.level_matched(fx, -40.0);
    assert_eq!(slot(&s, fx).level_db, -24.0, "held to its range");
    run(&mut s, "fx.set_level", fx, json!({ "db": 2.5 }));
    assert_eq!((slot(&s, fx).level_db, slot(&s, fx).matched), (2.5, Match::Off));
    for name in ["piano", "tuner", "loudness"] {
        let (mut s, fx) = builtin(name);
        assert!(!s.can_match(fx) && s.run("fx.match_level", json!({ "fx": fx.to_string() })).is_err(), "{name}");
    }
}

#[test]
fn a_plugins_settings_go_with_its_two_settings_and_undo() {
    let plugin = |state: &str| FxKind::Plugin {
        format: PluginFormat::Clap,
        id: "test.amp".into(),
        name: "Amp".into(),
        state: Some(state.into()),
    };
    let state = |slot: &FxSlot| slot.plugins()[0].1.clone().unwrap();
    let (mut s, fx) = with(FxSlot::new(plugin("one")));
    go(&mut s, fx);
    run(&mut s, "fx.match_level", fx, json!({}));
    s.level_matched(fx, -3.0);
    s.record_settings(fx, "Turn a knob", Some("one".into()), Some("two".into()));
    assert_eq!(slot(&s, fx).matched, Match::Due);
    s.take_loads();
    let both = |s: &Session| (state(&slot(s, fx)), state(&slot(s, fx).other_slot().unwrap()));
    assert_eq!(both(&s), ("two".into(), "one".into()));
    go(&mut s, fx);
    assert_eq!(both(&s), ("one".into(), "two".into()));
    assert_eq!(s.take_loads(), [(fx, Some("one".into()))], "the running plug-in loads it");
    s.undo();
    assert_eq!(both(&s), ("two".into(), "one".into()));
    assert!(s.take_loads().contains(&(fx, Some("two".into()))));
    s.redo();
    assert_eq!(both(&s), ("one".into(), "two".into()));
    // The history written and read back does the same.
    let history = s.history_json(100);
    let mut again = Session::new(s.project().clone());
    again.restore_history(&history).unwrap();
    again.undo();
    assert_eq!(both(&again), ("two".into(), "one".into()));
    again.undo();
    assert_eq!(both(&again), ("one".into(), "one".into()), "the knob");
}

#[test]
fn the_files_of_both_settings_belong_to_the_project() {
    let mut hall = FxSlot::new(FxKind::builtin("convolution"));
    hall.file = Some("files/hall.wav".into());
    let (mut s, fx) = with(hall);
    go(&mut s, fx);
    s.edit("Another", |t| {
        let track = t.project().tracks[0].clone();
        let mut props = track.props.clone();
        props.fx[0].file = Some("files/room.wav".into());
        t.apply(Op::SetTrack { id: track.id, props })
    })
    .unwrap();
    let paths: Vec<String> = s.project().fx_files().iter().map(|f| f.path.to_string()).collect();
    assert_eq!(paths, ["files/room.wav", "files/hall.wav"]);
    assert_eq!(slot(&s, fx).files(None).len(), 1, "one is heard");
}
