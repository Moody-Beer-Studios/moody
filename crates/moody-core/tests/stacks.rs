//! A stack, the top row of a track with takes, worked on as one item: its level and fades,
//! moving it with the item actions, and what becomes of its shape as the track changes.

use moody_core::{Recorded, Session, add_recordings};
use moody_model::*;
use serde_json::json;

/// A session with one track holding an item from 0 to 10 s of a 20 s source, and a take
/// recorded over it from 3 to 7 s: the item is the first take, the recording the second.
fn fixture() -> (Session, TrackId) {
    let mut s = Session::new(Project::new());
    let root = Parent::Composition(s.view().composition);
    let source =
        Source { id: SourceId::new(), path: "a.wav".into(), hash: "a".into(), rate: 48_000, channels: 1, frames: 960_000 };
    let track = Track::new("Vocal");
    let (id, lane) = (track.id, track.lanes[0].id);
    let item = Item::new(source.id, 0.0, 10.0, 0.0);
    s.edit("Set up", |t| {
        t.apply(Op::AddSource(source))?;
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track })?;
        t.apply(Op::InsertItem { lane, item })
    })
    .unwrap();
    let source =
        Source { id: SourceId::new(), path: "b.wav".into(), hash: "b".into(), rate: 48_000, channels: 1, frames: 960_000 };
    add_recordings(&mut s, vec![Recorded { track: id, source, file_start: 2.0, from: 3.0, until: 7.0 }]).unwrap();
    (s, id)
}

fn track(s: &Session, id: TrackId) -> &Track {
    s.project().track(id).unwrap()
}

fn shapes(s: &Session, id: TrackId) -> Vec<(f64, f64, f64, f64, f64)> {
    track(s, id).stack_shapes.iter().map(|x| (x.start, x.end, x.gain_db, x.fade_in.len, x.fade_out.len)).collect()
}

fn select_stack(s: &mut Session, id: TrackId, at: f64) {
    let stack = track(s, id).stack_at(at).unwrap();
    s.view_mut().selection.items = stack.items.into_iter().collect();
}

#[test]
fn the_level_and_fades_of_a_stack_are_set_each_as_one_step_and_kept_to_the_stack() {
    let (mut s, id) = fixture();
    let t = id.to_string();
    s.run("comp.set_gain", json!({ "track": t, "at": 5.0, "db": -3.0 })).unwrap();
    assert_eq!(s.undo_title(), Some("Set comp level"));
    s.run("comp.set_fade_in", json!({ "track": t, "at": 5.0, "seconds": 2.0, "shape": "linear" })).unwrap();
    s.run("comp.set_fade_out", json!({ "track": t, "at": 5.0, "seconds": 50.0 })).unwrap();
    assert_eq!(shapes(&s, id), [(0.0, 10.0, -3.0, 2.0, 8.0)], "the fade out takes what is left");
    assert_eq!(track(&s, id).stack_shapes[0].fade_in.shape, FadeShape::Linear);
    assert!(track(&s, id).pieces(None).iter().all(|p| p.item.gain_db == -3.0 && p.outer.is_some()));
    assert!(s.undo() && s.undo() && s.undo());
    assert!(shapes(&s, id).is_empty());
    // Nothing there, or no takes: refused.
    assert!(s.run("comp.set_gain", json!({ "track": t, "at": 12.0, "db": -3.0 })).is_err());
    let (mut plain, other) = fixture();
    for lane in track(&plain, other).lanes[1..].iter().map(|l| l.id).collect::<Vec<_>>() {
        plain.run("take.remove", json!({ "lane": lane.to_string() })).unwrap();
    }
    assert!(plain.run("comp.set_gain", json!({ "track": other.to_string(), "at": 5.0, "db": -3.0 })).is_err());
}

#[test]
fn moving_a_selected_stack_moves_the_items_of_every_lane_its_comp_and_its_shape_in_one_step() {
    let (mut s, id) = fixture();
    s.run("comp.set_gain", json!({ "track": id.to_string(), "at": 5.0, "db": 2.0 })).unwrap();
    let before = s.project().clone();
    let comp = track(&s, id).comp.clone();
    select_stack(&mut s, id, 5.0);
    s.run("item.move_by", json!({ "seconds": 2.5 })).unwrap();
    let t = track(&s, id);
    assert_eq!((t.lanes[1].items[0].start, t.lanes[2].items[0].start), (2.5, 5.5));
    let moved: Vec<CompSeg> = comp.iter().map(|seg| CompSeg { start: seg.start + 2.5, end: seg.end + 2.5, ..*seg }).collect();
    assert_eq!(t.comp, moved);
    assert_eq!(shapes(&s, id), [(2.5, 12.5, 2.0, 0.0, 0.0)]);
    assert_eq!(s.undo_title(), Some("Move items"));
    assert!(s.undo());
    assert_eq!(s.project(), &before);
}

#[test]
fn a_split_through_a_stack_gives_both_halves_its_level() {
    let (mut s, id) = fixture();
    let t = id.to_string();
    s.run("comp.set_gain", json!({ "track": t, "at": 5.0, "db": -6.0 })).unwrap();
    s.run("comp.set_fade_in", json!({ "track": t, "at": 5.0, "seconds": 1.0 })).unwrap();
    s.run("comp.set_fade_out", json!({ "track": t, "at": 5.0, "seconds": 1.0 })).unwrap();
    select_stack(&mut s, id, 5.0);
    s.run("item.split_at", json!({ "seconds": 5.0 })).unwrap();
    assert_eq!(shapes(&s, id), [(0.0, 5.0, -6.0, 1.0, 0.0), (5.0, 10.0, -6.0, 0.0, 1.0)]);
}

#[test]
fn removing_a_take_keeps_the_shape_on_what_is_left_and_flattening_works_it_into_the_items() {
    let (mut s, id) = fixture();
    let t = id.to_string();
    s.run("comp.set_gain", json!({ "track": t, "at": 5.0, "db": -6.0 })).unwrap();
    s.run("comp.set_fade_in", json!({ "track": t, "at": 5.0, "seconds": 1.0 })).unwrap();
    let mut flat = Session::new(s.project().clone());
    let lane = track(&s, id).lanes[2].id;
    s.run("take.remove", json!({ "lane": lane.to_string() })).unwrap();
    assert_eq!(shapes(&s, id), [(0.0, 10.0, -6.0, 1.0, 0.0)]);
    // With the last take gone there is nothing left for it to be on.
    let lane = track(&s, id).lanes[1].id;
    s.run("take.remove", json!({ "lane": lane.to_string() })).unwrap();
    assert!(track(&s, id).items().next().is_none());
    assert!(shapes(&s, id).is_empty(), "no hidden level is left");
    // Flattening: every item it leaves has the level, the first the fade.
    flat.view_mut().selection.tracks = [id].into();
    flat.run("comp.flatten", json!(null)).unwrap();
    let t = track(&flat, id);
    assert!(!t.has_takes() && t.stack_shapes.is_empty());
    assert!(t.items().all(|i| i.gain_db == -6.0));
    assert_eq!(t.lanes[0].items[0].fade_in.len, 1.0);
    assert_eq!(flat.undo_title(), Some("Flatten comp"));
}

/// The comp as (start, end, index of the lane).
fn comp(s: &Session, id: TrackId) -> Vec<(f64, f64, usize)> {
    let t = track(s, id);
    t.comp.iter().map(|seg| (seg.start, seg.end, t.lanes.iter().position(|l| l.id == seg.lane).unwrap())).collect()
}

fn trim(s: &mut Session, id: TrackId, at: f64, edge: &str, to: f64) {
    s.run("comp.trim", json!({ "track": id.to_string(), "at": at, "edge": edge, "to": to })).unwrap();
}

/// Each take item as (start, end, offset into its source).
fn takes(s: &Session, id: TrackId) -> Vec<(f64, f64, f64)> {
    track(s, id).lanes[1..].iter().flat_map(|l| &l.items).map(|i| (i.start, i.end(), i.offset().unwrap())).collect()
}

#[test]
fn trimming_a_stack_inwards_cuts_back_every_take_reaching_past_the_edge_and_the_comp_with_them() {
    let (mut s, id) = fixture();
    s.run("comp.set_gain", json!({ "track": id.to_string(), "at": 5.0, "db": -3.0 })).unwrap();
    let before = s.project().clone();
    assert_eq!(comp(&s, id), [(0.0, 3.0, 1), (3.0, 7.0, 2), (7.0, 10.0, 1)]);
    trim(&mut s, id, 5.0, "end", 5.0);
    assert_eq!(takes(&s, id), [(0.0, 5.0, 0.0), (3.0, 5.0, 1.0)], "the audio stays where it is");
    assert_eq!(comp(&s, id), [(0.0, 3.0, 1), (3.0, 5.0, 2)]);
    assert_eq!(shapes(&s, id), [(0.0, 5.0, -3.0, 0.0, 0.0)], "the shape stays with the stack");
    assert_eq!(s.undo_title(), Some("Trim comp"));
    assert!(s.undo());
    assert_eq!(s.project(), &before);
    trim(&mut s, id, 5.0, "start", 4.0);
    assert_eq!(takes(&s, id), [(4.0, 10.0, 4.0), (4.0, 7.0, 2.0)]);
    assert_eq!(comp(&s, id), [(4.0, 7.0, 2), (7.0, 10.0, 1)]);
    // No further than leaves every item there.
    assert!(s.undo());
    trim(&mut s, id, 5.0, "start", 20.0);
    let left = takes(&s, id);
    assert!((left[1].1 - left[1].0 - MIN_ITEM_LEN).abs() < 1e-9, "{left:?}");
}

#[test]
fn trimming_a_stack_outwards_grows_the_takes_on_its_edge_as_far_as_each_source_reaches() {
    let (mut s, id) = fixture();
    trim(&mut s, id, 5.0, "end", 15.0);
    assert_eq!(takes(&s, id), [(0.0, 15.0, 0.0), (3.0, 7.0, 1.0)], "only the item on the edge");
    assert_eq!(comp(&s, id), [(0.0, 3.0, 1), (3.0, 7.0, 2), (7.0, 15.0, 1)], "the comp follows it");
    // In at the start, then out again: both items were on the edge, and each goes as far
    // as its source has audio (the recording's file began at 2 s). The segment on the
    // edge follows its item.
    trim(&mut s, id, 5.0, "start", 4.0);
    let before = s.project().clone();
    trim(&mut s, id, 5.0, "start", 1.0);
    assert_eq!(takes(&s, id), [(1.0, 15.0, 1.0), (2.0, 7.0, 0.0)]);
    assert_eq!(comp(&s, id), [(2.0, 7.0, 2), (7.0, 15.0, 1)]);
    assert!(s.undo());
    assert_eq!(s.project(), &before);
    assert!(s.run("comp.trim", json!({ "track": id.to_string(), "at": 18.0, "edge": "end", "to": 19.0 })).is_err());
    assert!(s.run("comp.trim", json!({ "track": id.to_string(), "at": 5.0, "edge": "middle", "to": 19.0 })).is_err());
}
