//! A frozen track (T-7) in the session: what its file holds cannot be edited by accident,
//! the mix on it still can, and unfreezing is one undo step.

use moody_core::{Error, Session};
use moody_model::*;
use serde_json::{Value, json};

/// Two tracks with an item each, "Bass" frozen and selected with its item.
fn session() -> (Session, TrackId, TrackId, ItemId) {
    let mut s = Session::new(Project::new());
    let root = Parent::Root;
    let source =
        Source { id: SourceId::new(), path: "a.wav".into(), hash: "h".into(), rate: 48_000, channels: 2, frames: 96_000 };
    let (mut bass, keys) = (Track::new("Bass"), Track::new("Keys"));
    bass.props.fx.push(FxSlot::new(FxKind::Builtin { name: "limiter".into(), params: Default::default() }));
    let (b, k) = (bass.id, keys.id);
    let (bl, kl) = (bass.lanes[0].id, keys.lanes[0].id);
    let item = Item::new(source.id, 0.0, 2.0, 0.0);
    let id = item.id;
    s.edit("Set up", |t| {
        t.apply(Op::AddSource(source.clone()))?;
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track: bass })?;
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: root, index: 1 }, track: keys })?;
        t.apply(Op::InsertItem { lane: bl, item })?;
        t.apply(Op::InsertItem { lane: kl, item: Item::new(source.id, 0.0, 2.0, 0.0) })
    })
    .unwrap();
    let props = TrackProps {
        freeze: Some(Freeze { id: SourceId::new(), key: "k".into() }),
        ..s.project().track(b).unwrap().props.clone()
    };
    s.edit("Freeze “Bass”", |t| t.apply(Op::SetTrack { id: b, props })).unwrap();
    s.view_mut().selection.tracks = [b].into();
    s.view_mut().selection.items = [id].into();
    (s, b, k, id)
}

fn refused(s: &mut Session, id: &str, args: Value) -> String {
    let before = s.project().clone();
    let why = match s.run(id, args) {
        Err(Error::Refused(why)) => why,
        other => panic!("{id} was not refused: {other:?}"),
    };
    assert_eq!(*s.project(), before, "{id} left the project as it was");
    why
}

#[test]
fn what_a_frozen_tracks_file_holds_cannot_be_edited_by_accident() {
    let (mut s, bass, _, _) = session();
    s.view_mut().cursor = 1.0;
    for (id, args) in [
        ("item.move_by", json!({ "seconds": 0.5 })),
        ("item.split_at_cursor", json!({})),
        ("item.set_gain", json!({ "db": -3.0 })),
        ("item.toggle_mute", json!({})),
        ("item.delete", json!({})),
        ("fx.add", json!({ "kind": "eq" })),
        ("track.toggle_phase", json!({})),
        ("fx.toggle_chain_bypass", json!({})),
        ("track.set_format", json!({ "format": "mono" })),
        ("track.toggle_arm", json!({})),
    ] {
        let why = refused(&mut s, id, args);
        assert_eq!(why, "“Bass” is frozen: unfreeze it to change it", "{id}");
    }
    let fx = s.project().track(bass).unwrap().props.fx[0].id;
    refused(&mut s, "fx.set_param", json!({ "fx": fx.to_string(), "param": "ceiling", "value": -6.0 }));
    refused(&mut s, "fx.remove", json!({ "fx": fx.to_string() }));
}

#[test]
fn an_edit_that_reaches_a_frozen_track_among_others_is_refused_whole() {
    let (mut s, _, keys, item) = session();
    let other = s.project().track(keys).unwrap().lanes[0].items[0].id;
    s.view_mut().selection.items = [item, other].into();
    let before = s.project().track(keys).unwrap().lanes[0].items[0].clone();
    refused(&mut s, "item.move_by", json!({ "seconds": 0.25 }));
    assert_eq!(s.project().track(keys).unwrap().lanes[0].items[0], before);
    // Items dropped onto a frozen track are refused too.
    s.view_mut().selection.items = [other].into();
    refused(&mut s, "item.move_by", json!({ "tracks": -1.0 }));
}

#[test]
fn the_mix_on_a_frozen_track_still_works() {
    let (mut s, bass, keys, _) = session();
    s.run("track.set_gain", json!({ "db": -6.0 })).unwrap();
    s.run("track.set_pan", json!({ "pan": 0.5 })).unwrap();
    s.run("track.toggle_mute", json!({})).unwrap();
    s.run("track.toggle_solo", json!({})).unwrap();
    s.run("track.rename", json!({ "name": "Bass DI" })).unwrap();
    s.run("send.add", json!({ "to": keys.to_string() })).unwrap();
    let props = &s.project().track(bass).unwrap().props;
    assert_eq!((props.gain_db, props.pan, props.mute, props.solo), (-6.0, 0.5, true, true));
    assert_eq!(props.sends.len(), 1);
    assert!(props.freeze.is_some());
    // And it can go.
    s.run("track.delete", json!({})).unwrap();
    assert!(s.project().track(bass).is_none());
}

#[test]
fn unfreezing_is_one_undo_step_and_frees_the_track_for_edits() {
    let (mut s, bass, keys, _) = session();
    s.view_mut().selection.tracks = [keys].into();
    assert!(refused(&mut s, "track.unfreeze", json!({})).contains("none of them is frozen"));
    s.view_mut().selection.tracks = [bass].into();
    let frozen = s.project().clone();
    s.run("track.unfreeze", json!({})).unwrap();
    assert!(s.project().track(bass).unwrap().props.freeze.is_none());
    assert_eq!(s.undo_title(), Some("Unfreeze tracks"));
    s.run("item.move_by", json!({ "seconds": 0.5 })).unwrap();
    assert!(s.undo() && s.undo());
    assert_eq!(*s.project(), frozen, "undo freezes it again, with its file");
    // Named by id, as a script would.
    s.view_mut().selection.tracks.clear();
    s.run("track.unfreeze", json!({ "track": bass.to_string() })).unwrap();
    assert!(s.project().track(bass).unwrap().props.freeze.is_none());
}
