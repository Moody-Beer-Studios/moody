//! The history as the History window shows it: every step, where the project stands among
//! them and where it was saved, and going to any of them.

use moody_core::Session;
use moody_model::*;
use serde_json::json;

/// A session with a track named `Bass` and four pan moves on it: five steps.
fn panned() -> (Session, TrackId) {
    let mut s = Session::new(Project::new());
    let track = Track::new("Bass");
    let id = track.id;
    s.edit("Add track", |t| t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index: 0 }, track })).unwrap();
    s.view_mut().selection.tracks.insert(id);
    for pan in [0.1, 0.2, 0.3, 0.4] {
        s.run("track.set_pan", json!({ "pan": pan })).unwrap();
    }
    (s, id)
}

fn pan(s: &Session, id: TrackId) -> f64 {
    s.project().track(id).unwrap().props.pan
}

#[test]
fn the_lines_are_every_step_oldest_first_with_the_redo_side_after_where_the_project_stands() {
    let (mut s, id) = panned();
    s.undo();
    s.undo();
    assert_eq!(s.history_len(), (5, 3));
    let titles: Vec<String> = (0..5).map(|n| s.history_line(n).unwrap().title).collect();
    let pan_title = titles[1].clone();
    assert_eq!(titles[0], "Add track");
    assert!(titles[1..].iter().all(|t| *t == pan_title), "{titles:?}");
    // The next redo is the line right after the present.
    assert!(s.history_line(5).is_none());
    let line = s.history_line(3).unwrap();
    assert_eq!(line.tracks, vec![id]);
    assert!(line.made > 0);
}

#[test]
fn going_to_a_step_undoes_or_redoes_every_step_between() {
    let (mut s, id) = panned();
    assert!(s.go_to_step(2));
    assert_eq!(s.history_len(), (5, 2));
    assert_eq!(pan(&s, id), 0.1);
    assert!(s.go_to_step(4));
    assert_eq!(pan(&s, id), 0.3);
    // Redo and undo agree with where it went.
    assert!(s.redo());
    assert_eq!(pan(&s, id), 0.4);
    assert!(s.go_to_step(0));
    assert!(s.project().track(id).is_none());
    assert!(!s.go_to_step(0));
}

#[test]
fn a_new_step_made_back_in_time_forgets_the_steps_after_it() {
    let (mut s, id) = panned();
    s.go_to_step(2);
    s.run("track.set_pan", json!({ "pan": -0.5 })).unwrap();
    assert_eq!(s.history_len(), (3, 3));
    assert_eq!(pan(&s, id), -0.5);
}

#[test]
fn where_the_project_was_saved_follows_its_step_and_goes_with_it() {
    let (mut s, id) = panned();
    assert_eq!(s.history_saved().map(|(n, _)| n), Some(0));
    s.go_to_step(3);
    s.mark_saved();
    assert_eq!(s.history_saved().map(|(n, _)| n), Some(3));
    s.go_to_step(5);
    assert_eq!(s.history_saved().map(|(n, _)| n), Some(3));
    s.go_to_step(1);
    assert_eq!(s.history_saved().map(|(n, _)| n), Some(3));
    // The saved state was on the redo side, which a new step forgets.
    s.run("track.set_pan", json!({ "pan": -0.5 })).unwrap();
    assert_eq!(s.history_saved(), None);
    assert_eq!(pan(&s, id), -0.5);
}
