//! What is marked as gone wrong in a recording (GitHub issue 430): where an item plays it, what
//! takes the marks off, and that they go along with the recording.

use crate::scratch;
use moody_core::clip::ItemClip;
use moody_core::flaws::marks;
use moody_core::{CutShort, Recorded, Session, Store, add_loop_recordings};
use moody_model::*;
use serde_json::json;

const RATE: u32 = 1_000;

fn flaw(at: u64, len: u64, kind: FlawKind) -> Flaw {
    Flaw { at, len, channel: 0, kind }
}

/// A song with one recording of 10 seconds at 2 s, which clipped at 3 s and 7 s of the file and
/// has a hole at 5 s.
fn recorded() -> (Session, SourceId, ItemId) {
    let mut project = Project::new();
    project.tracks = vec![Track::new("Guitar")];
    let track = project.tracks[0].id;
    let mut s = Session::new(project);
    let id = SourceId::new();
    let source = Source { id, path: "audio/g.wav".into(), hash: "g".into(), rate: RATE, channels: 1, frames: 10_000 };
    let flaws = vec![flaw(3_000, 2, FlawKind::Top), flaw(5_000, 20, FlawKind::Input), flaw(7_000, 1, FlawKind::Bottom)];
    let take = Recorded { track, source, file_start: 2.0, from: 2.0, until: 12.0 };
    let made = add_loop_recordings(&mut s, vec![take], Vec::new(), CutShort::default(), Flaws::from([(id, flaws)])).unwrap();
    (s, id, made[0])
}

fn starts(s: &Session, item: &Item) -> Vec<f64> {
    marks(s.project(), item).iter().map(|m| (m.start * 1e6).round() / 1e6).collect()
}

#[test]
fn a_take_lands_with_its_marks_in_one_undo_step() {
    let (mut s, id, item) = recorded();
    assert_eq!(starts(&s, s.project().item(item).unwrap().item), [5.0, 7.0, 9.0]);
    assert!(s.undo());
    assert!(s.project().flaws.is_empty() && s.project().source(id).is_none());
    assert!(s.redo());
    assert_eq!(s.project().flaws[&id].len(), 3);
}

#[test]
fn a_piece_of_a_take_keeps_the_marks_that_are_in_it() {
    let (mut s, _, _) = recorded();
    s.view_mut().cursor = 8.0;
    s.run("item.split_at_cursor", json!({})).unwrap();
    let items: Vec<Item> = s.project().tracks[0].items().cloned().collect();
    assert_eq!(items.iter().map(|i| starts(&s, i)).collect::<Vec<_>>(), [vec![5.0, 7.0], vec![9.0]]);
}

#[test]
fn a_mark_is_where_a_reversed_or_a_stretched_take_plays_it() {
    let (s, _, item) = recorded();
    let item = s.project().item(item).unwrap().item.clone();
    // Backwards from 12 s: what was 3 s in is 3 s before the end, and ends where it began.
    let back = Item { reversed: true, ..item.clone() };
    assert_eq!(starts(&s, &back), [8.998, 6.98, 4.999]);
    let warp = Warp(vec![WarpMarker { at: 0.0, src: 0.0 }, WarpMarker { at: 20.0, src: 10.0 }]);
    let slow = Item { len: 20.0, warp, ..item };
    assert_eq!(starts(&s, &slow), [8.0, 12.0, 16.0]);
}

#[test]
fn clearing_the_marks_is_one_undo_step_and_offered_only_where_there_are_any() {
    let (mut s, id, item) = recorded();
    s.view_mut().selection.items = [item].into();
    assert!(s.has_marks());
    s.run("item.clear_marks", json!({})).unwrap();
    assert!(s.project().flaws.is_empty() && !s.has_marks());
    assert_eq!(s.undo_title(), Some("Clear the marks"));
    assert!(s.undo());
    assert_eq!(s.project().flaws[&id].len(), 3);
    s.clear_marks(&[id].into()).unwrap();
    assert!(s.project().flaws.is_empty());
}

#[test]
fn the_marks_are_saved_with_the_song_and_a_song_without_them_says_nothing_of_it() {
    let (s, id, _) = recorded();
    let text = s.project().to_json();
    assert_eq!(Project::from_json(&text).unwrap().flaws, s.project().flaws);
    assert!(text.contains(&id.to_string()));
    assert!(!Project::new().to_json().contains("flaws"));
}

#[test]
fn a_take_pasted_into_another_song_brings_its_marks() {
    let dir = scratch("flaws-paste");
    let (from, to) = (Store::create(&dir.join("a")).unwrap(), Store::create(&dir.join("b")).unwrap());
    let (s, _, item) = recorded();
    std::fs::create_dir_all(from.audio_dir()).unwrap();
    std::fs::write(from.audio_dir().join("g.wav"), "g").unwrap();
    let clip = ItemClip::of(s.project(), Some(&from), &[item].into()).unwrap();
    let file = dir.join("clip.json");
    clip.write(&file).unwrap();
    let mut other = Session::new(Project::new());
    let pasted = ItemClip::read(&file).unwrap().paste(&mut other, Some(&to), 1.0).unwrap();
    assert_eq!(starts(&other, other.project().item(pasted[0]).unwrap().item), [4.0, 6.0, 8.0]);
}
