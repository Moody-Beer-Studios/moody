//! Work done on a copy of the song and put on the song later (`Session::put_in`).

use moody_core::Session;
use moody_model::{Clip, Item, Note, Project, Track};
use serde_json::{Value, json};

/// Two tracks, the first with an item of notes.
fn song() -> Session {
    let mut project = Project::new();
    for name in ["Drums", "Bass"] {
        let mut track = Track::new(name);
        track.lanes[0].items.push(Item::new_midi(clip(), 0.0, 4.0));
        project.tracks.push(track);
    }
    Session::new(project)
}

fn clip() -> Clip {
    Clip::new(vec![Note::new(10, 240, 36, 100), Note::new(970, 240, 36, 100)], Vec::new())
}

fn on_track(s: &mut Session, n: usize, action: &str, args: Value) {
    let id = s.project().tracks[n].id;
    s.view_mut().selection.tracks = [id].into();
    s.run(action, args).unwrap();
}

fn on_item(s: &mut Session, n: usize, action: &str, args: Value) {
    let id = s.project().tracks[n].lanes[0].items[0].id;
    s.view_mut().selection.items = [id].into();
    s.run(action, args).unwrap();
}

fn items(s: &Session, n: usize) -> usize {
    s.project().tracks[n].lanes[0].items.len()
}

#[test]
fn work_on_a_copy_leaves_the_song_alone_until_it_is_put_in_as_one_step() {
    let mut s = song();
    let before = s.project().clone();
    let (mut copy, mut work) = s.begin_work();
    on_track(&mut copy, 0, "track.set_gain", json!({ "db": -2.0 }));
    on_item(&mut copy, 0, "item.split_at", json!({ "seconds": 2.0 }));
    on_item(&mut copy, 0, "item.set_gain", json!({ "db": -3.0 }));
    copy.add_work(&mut work);
    assert_eq!(s.project(), &before);
    assert_eq!(&s.with_work(&work).unwrap(), copy.project(), "what it would be is what the copy is");
    assert_eq!((s.project(), s.undo_len()), (&before, 0));
    s.put_in("Quieter drums", &work).unwrap();
    assert_eq!(s.project(), copy.project());
    assert_eq!(s.undo_titles(), ["Quieter drums"]);
    s.undo();
    assert_eq!(s.project(), &before);
}

#[test]
fn what_the_song_did_meanwhile_stays_where_the_work_did_not_touch_it() {
    let mut s = song();
    let (mut copy, mut work) = s.begin_work();
    on_track(&mut copy, 0, "track.set_gain", json!({ "db": -2.0 }));
    copy.add_work(&mut work);
    // Added in two parts, as a job does after each of its calls.
    on_track(&mut copy, 0, "track.set_gain", json!({ "db": -4.0 }));
    copy.add_work(&mut work);
    // The same track's pan, another's level, and a new track above it.
    on_track(&mut s, 0, "track.set_pan", json!({ "pan": 0.5 }));
    on_track(&mut s, 1, "track.set_gain", json!({ "db": 1.0 }));
    s.put_in("Quieter drums", &work).unwrap();
    let of = |n: usize| (s.project().tracks[n].props.gain_db, s.project().tracks[n].props.pan);
    assert_eq!((of(0), of(1)), ((-4.0, 0.5), (1.0, 0.0)));
}

#[test]
fn work_on_what_was_changed_or_removed_since_is_refused_and_does_nothing() {
    let start = song();
    let (mut copy, mut work) = start.begin_work();
    on_track(&mut copy, 1, "track.set_gain", json!({ "db": 1.0 }));
    on_item(&mut copy, 0, "item.set_gain", json!({ "db": -3.0 }));
    copy.add_work(&mut work);

    let mut s = start.fork();
    on_item(&mut s, 0, "item.set_gain", json!({ "db": 2.0 }));
    let before = s.project().clone();
    let why = s.put_in("x", &work).unwrap_err().to_string();
    assert!(why.contains("changed there since"), "{why}");
    assert_eq!((s.project(), s.undo_len()), (&before, 1), "the bass was not changed either");

    let mut s = start.fork();
    on_item(&mut s, 0, "item.delete", json!({}));
    assert_eq!(items(&s, 0), 0);
    assert!(s.put_in("x", &work).is_err());
    assert_eq!(s.undo_len(), 1);

    // Taking out something that was changed since is refused too.
    let (mut copy, mut work) = start.begin_work();
    on_item(&mut copy, 0, "item.delete", json!({}));
    copy.add_work(&mut work);
    let mut s = start.fork();
    on_item(&mut s, 0, "item.set_gain", json!({ "db": 2.0 }));
    assert!(s.put_in("x", &work).is_err());
    assert_eq!(items(&s, 0), 1);
}
