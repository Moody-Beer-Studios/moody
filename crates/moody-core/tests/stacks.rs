//! A stack, the top row of a track with takes, worked on as one item: its level and fades,
//! moving it with the item actions, and what becomes of its shape as the track changes.

use moody_core::{Recorded, Session, add_recordings};
use moody_model::*;
use serde_json::json;

/// A session with one track holding an item from 0 to 10 s of a 20 s source, and a take
/// recorded over it from 3 to 7 s.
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
    let lane = track(&plain, other).lanes[1].id;
    plain.run("take.remove", json!({ "lane": lane.to_string() })).unwrap();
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
    assert_eq!((t.lanes[0].items[0].start, t.lanes[1].items[0].start), (2.5, 5.5));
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
fn removing_the_last_take_or_flattening_works_the_shape_into_the_items() {
    let (mut s, id) = fixture();
    let t = id.to_string();
    s.run("comp.set_gain", json!({ "track": t, "at": 5.0, "db": -6.0 })).unwrap();
    s.run("comp.set_fade_in", json!({ "track": t, "at": 5.0, "seconds": 1.0 })).unwrap();
    let mut flat = Session::new(s.project().clone());
    let lane = track(&s, id).lanes[1].id;
    s.run("take.remove", json!({ "lane": lane.to_string() })).unwrap();
    let item = &track(&s, id).lanes[0].items[0];
    assert_eq!((item.gain_db, item.fade_in.len), (-6.0, 1.0));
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
