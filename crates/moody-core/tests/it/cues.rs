//! Headphone mixes: each action one undo step that leaves the tracks alone; a new mix on
//! outputs nothing plays to; copies of tracks and of mixes keep the levels.

use moody_core::{Error, Session};
use moody_model::*;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Drums, and a folder Guitars with DI inside it.
fn session() -> (Session, [TrackId; 3]) {
    let mut s = Session::new(Project::new());
    let (drums, mut folder, di) = (Track::new("Drums"), Track::new("Guitars"), Track::new("DI"));
    let ids = [drums.id, folder.id, di.id];
    folder.children.push(di);
    s.edit("Set up", |t| {
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index: 0 }, track: drums })?;
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index: 1 }, track: folder })
    })
    .unwrap();
    (s, ids)
}

fn cue(s: &Session, n: usize) -> &Cue {
    &s.project().props.cues[n]
}

/// Runs one, which must be one undo step and leave the tracks as they are.
fn step(s: &mut Session, id: &str, args: Value) {
    let (before, steps) = (s.project().clone(), s.undo_len());
    s.run(id, args).unwrap();
    assert_eq!(s.undo_len(), steps + 1, "{id}");
    assert_eq!(s.project().tracks, before.tracks, "{id} changed a track");
    let after = s.project().clone();
    assert!(s.undo());
    assert_eq!(*s.project(), before, "undoing {id}");
    assert!(s.redo());
    assert_eq!(*s.project(), after, "redoing {id}");
}

#[test]
fn a_new_mix_goes_to_the_next_outputs_nothing_plays_to() {
    let (mut s, [drums, ..]) = session();
    step(&mut s, "cue.add", json!({ "name": "Drummer" }));
    assert_eq!((cue(&s, 0).name.as_str(), cue(&s, 0).output), ("Drummer", Output::pair(3)));
    s.run("track.set_output", json!({ "to": "6", "track": drums.to_string() })).unwrap();
    step(&mut s, "cue.add", Value::Null);
    assert_eq!((cue(&s, 1).name.as_str(), cue(&s, 1).output), ("Mix 2", Output::pair(7)));
    step(&mut s, "cue.duplicate", json!({ "mix": "drummer" }));
    assert_eq!((cue(&s, 1).name.as_str(), cue(&s, 1).output), ("Drummer 2", Output::pair(9)));
    assert_ne!(cue(&s, 0).id, cue(&s, 1).id);
}

#[test]
fn a_level_is_the_mixs_own_until_it_is_reset() {
    let (mut s, [drums, _, di]) = session();
    s.run("cue.add", json!({ "name": "Singer" })).unwrap();
    let mix = cue(&s, 0).id.to_string();
    let of = |track: TrackId| json!({ "mix": mix, "track": track.to_string() });
    let level = |track: TrackId, db: f64| json!({ "mix": mix, "track": track.to_string(), "db": db });
    step(&mut s, "cue.set_level", level(drums, -6.0));
    step(&mut s, "cue.toggle_track", of(drums));
    assert_eq!(cue(&s, 0).level(drums).map(|l| (l.gain_db, l.off)), Some((Some(-6.0), true)));
    // Moving its level brings it back.
    step(&mut s, "cue.set_level", level(drums, -3.0));
    assert_eq!(cue(&s, 0).level(drums).map(|l| (l.gain_db, l.off)), Some((Some(-3.0), false)));
    step(&mut s, "cue.set_level", level(di, 0.0));
    step(&mut s, "cue.toggle_track", of(di));
    assert!(cue(&s, 0).level(di).is_none(), "inside a folder only what was added can go");
    step(&mut s, "cue.reset", of(drums));
    assert!(cue(&s, 0).levels.is_empty());
    s.run("cue.set_level", level(drums, 1.0)).unwrap();
    s.run("cue.set_level", level(di, 1.0)).unwrap();
    step(&mut s, "cue.reset", json!({ "mix": mix }));
    assert!(cue(&s, 0).levels.is_empty());
}

#[test]
fn a_mix_is_renamed_routed_muted_and_removed() {
    let (mut s, _) = session();
    s.run("cue.add", Value::Null).unwrap();
    let mix = cue(&s, 0).id.to_string();
    step(&mut s, "cue.rename", json!({ "mix": mix, "name": " Bassist " }));
    step(&mut s, "cue.set_output", json!({ "mix": mix, "to": "5-6" }));
    step(&mut s, "cue.set_gain", json!({ "mix": mix, "db": -3.0 }));
    step(&mut s, "cue.toggle_mute", json!({ "mix": mix }));
    let now = cue(&s, 0);
    assert_eq!((now.name.as_str(), now.output, now.gain_db, now.mute), ("Bassist", Output::pair(5), -3.0, true));
    for (id, args) in [
        ("cue.rename", json!({ "mix": mix, "name": " " })),
        ("cue.set_output", json!({ "mix": mix, "to": "master" })),
        ("cue.toggle_mute", json!({ "mix": "Nobody" })),
        ("cue.set_level", json!({ "mix": mix, "track": TrackId::new().to_string(), "db": 0.0 })),
    ] {
        let before = s.project().clone();
        assert!(matches!(s.run(id, args), Err(Error::Refused(_) | Error::Model(_))), "{id}");
        assert_eq!(*s.project(), before);
    }
    step(&mut s, "cue.remove", json!({ "mix": mix }));
    assert!(s.project().props.cues.is_empty());
}

#[test]
fn a_copied_track_keeps_its_levels_in_the_mixes_and_one_left_out_of_a_template_none() {
    let (mut s, [drums, folder, di]) = session();
    s.run("cue.add", json!({ "name": "Singer" })).unwrap();
    for (track, db) in [(folder, -9.0), (di, 2.0), (drums, 1.0)] {
        s.run("cue.set_level", json!({ "mix": "Singer", "track": track.to_string(), "db": db })).unwrap();
    }
    s.view_mut().selection.tracks = [folder].into();
    let steps = s.undo_len();
    s.run("track.duplicate", Value::Null).unwrap();
    assert_eq!(s.undo_len(), steps + 1);
    let copy = &s.project().tracks[2];
    let db = |id: TrackId| cue(&s, 0).level(id).and_then(|l| l.gain_db);
    assert_eq!((db(copy.id), db(copy.children[0].id)), (Some(-9.0), Some(2.0)));

    let mut template = s.project().clone();
    moody_core::templates::keep_tracks(&mut template, &HashSet::from([drums]));
    assert_eq!(template.props.cues[0].levels.iter().map(|l| l.track).collect::<Vec<_>>(), [drums]);
}
