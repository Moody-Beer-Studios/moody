//! A comp, the top row of a track with takes, worked on as one item with an id of its own:
//! its level and fades, selecting it apart from its takes, the item actions on it, and
//! what becomes of it as the track changes.

use moody_core::{Recorded, Session, add_recordings};
use moody_model::*;
use serde_json::json;

/// A session with one track holding an item from 0 to 10 s of a 20 s source, and a take
/// recorded over it from 3 to 7 s: the item is the first take, the recording the second,
/// and the two are one comp.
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
    record(&mut s, id, 3.0, 7.0);
    (s, id)
}

fn record(s: &mut Session, id: TrackId, from: f64, until: f64) {
    let source =
        Source { id: SourceId::new(), path: "b.wav".into(), hash: "b".into(), rate: 48_000, channels: 1, frames: 960_000 };
    add_recordings(s, vec![Recorded { track: id, source, file_start: 2.0, from, until }]).unwrap();
}

fn track(s: &Session, id: TrackId) -> &Track {
    s.project().track(id).unwrap()
}

/// The comps of track `id` as (start, end, level, fade in, fade out).
fn shapes(s: &Session, id: TrackId) -> Vec<(f64, f64, f64, f64, f64)> {
    track(s, id).comps.iter().map(|x| (x.start, x.end, x.gain_db, x.fade_in.len, x.fade_out.len)).collect()
}

fn first(s: &Session, id: TrackId) -> CompId {
    track(s, id).comps[0].id
}

fn select_comp(s: &mut Session, comp: CompId) {
    let selection = &mut s.view_mut().selection;
    (selection.comps, selection.items) = ([comp].into(), Default::default());
}

fn run(s: &mut Session, action: &str, comp: CompId, mut args: serde_json::Value) {
    args["comp"] = comp.to_string().into();
    s.run(action, args).unwrap();
}

#[test]
fn a_recording_over_an_item_makes_one_comp_of_both_takes() {
    let (s, id) = fixture();
    let t = track(&s, id);
    assert_eq!(shapes(&s, id), [(0.0, 10.0, 0.0, 0.0, 0.0)]);
    let takes: Vec<ItemId> = t.take_items().map(|i| i.id).collect();
    assert_eq!(t.comps[0].items.len(), 2);
    assert!(takes.iter().all(|i| t.comps[0].items.contains(i)));
}

#[test]
fn the_level_and_fades_of_a_comp_are_set_each_as_one_step_and_kept_to_the_comp() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    run(&mut s, "comp.set_gain", c, json!({ "db": -3.0 }));
    assert_eq!(s.undo_title(), Some("Set comp level"));
    run(&mut s, "comp.set_fade_in", c, json!({ "seconds": 2.0, "shape": "linear" }));
    run(&mut s, "comp.set_fade_out", c, json!({ "seconds": 50.0 }));
    assert_eq!(shapes(&s, id), [(0.0, 10.0, -3.0, 2.0, 8.0)], "the fade out takes what is left");
    assert_eq!(track(&s, id).comps[0].fade_in.shape, FadeShape::Linear);
    assert!(track(&s, id).pieces(None).iter().all(|p| p.item.gain_db == -3.0 && p.outer.is_some()));
    assert!(s.undo() && s.undo() && s.undo());
    assert_eq!(shapes(&s, id), [(0.0, 10.0, 0.0, 0.0, 0.0)]);
    // A comp that is not there: refused.
    assert!(s.run("comp.set_gain", json!({ "comp": CompId::new().to_string(), "db": -3.0 })).is_err());
    assert!(s.run("comp.set_gain", json!({ "comp": "nonsense", "db": -3.0 })).is_err());
}

#[test]
fn selecting_a_comp_selects_none_of_its_takes_and_the_item_actions_work_on_it() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    select_comp(&mut s, c);
    assert!(s.view().selection.items.is_empty());
    assert!(s.enabled("item.delete") && s.enabled("item.move_by") && s.enabled("item.duplicate"));
    // Item actions that shape an item are not the comp's: it has its own.
    assert!(!s.enabled("item.set_gain"));
    s.run("item.toggle_mute", json!(null)).unwrap();
    assert!(track(&s, id).take_items().all(|i| i.mute));
    assert_eq!(s.undo_title(), Some("Mute or unmute items"));
}

#[test]
fn deleting_a_selected_comp_removes_all_its_takes_in_one_step_and_undo_brings_it_back_with_its_shape() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    run(&mut s, "comp.set_gain", c, json!({ "db": -4.0 }));
    run(&mut s, "comp.set_fade_in", c, json!({ "seconds": 1.0 }));
    let before = s.project().clone();
    select_comp(&mut s, c);
    s.run("item.delete", json!(null)).unwrap();
    let t = track(&s, id);
    assert!(t.take_items().next().is_none() && t.comps.is_empty() && t.comp.is_empty());
    assert!(s.view().selection.comps.is_empty(), "a comp that is gone is not selected");
    assert_eq!(s.undo_title(), Some("Delete items"));
    assert!(s.undo());
    assert_eq!(s.project(), &before);
    assert_eq!(track(&s, id).comps[0].id, c);
    assert_eq!(s.view().selection.comps, [c].into());
}

#[test]
fn moving_a_selected_comp_moves_its_takes_its_segments_and_its_shape_in_one_step() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    run(&mut s, "comp.set_gain", c, json!({ "db": 2.0 }));
    let before = s.project().clone();
    let comp = track(&s, id).comp.clone();
    let moved: Vec<CompSeg> = comp.iter().map(|seg| CompSeg { start: seg.start + 2.5, end: seg.end + 2.5, ..*seg }).collect();
    select_comp(&mut s, c);
    s.run("item.move_by", json!({ "seconds": 2.5, "tracks": 1 })).unwrap();
    let t = track(&s, id);
    assert_eq!((t.lanes[1].items[0].start, t.lanes[2].items[0].start), (2.5, 5.5), "in time, on its track");
    assert_eq!(t.comp, moved);
    assert_eq!(shapes(&s, id), [(2.5, 12.5, 2.0, 0.0, 0.0)]);
    assert_eq!(first(&s, id), c);
    assert_eq!(s.undo_title(), Some("Move items"));
    assert!(s.undo());
    assert_eq!(s.project(), &before);
    // By id, without a selection, and no earlier than the start.
    s.view_mut().selection = Default::default();
    run(&mut s, "comp.move", c, json!({ "seconds": -5.0 }));
    assert_eq!(s.project(), &before);
    run(&mut s, "comp.move", c, json!({ "seconds": 2.5 }));
    assert_eq!((track(&s, id).comp.clone(), s.undo_title()), (moved, Some("Move comp")));
}

#[test]
fn a_comp_keeps_its_id_level_and_fades_when_a_take_in_it_is_moved_or_trimmed() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    run(&mut s, "comp.set_gain", c, json!({ "db": -6.0 }));
    run(&mut s, "comp.set_fade_out", c, json!({ "seconds": 1.0 }));
    let take = track(&s, id).lanes[2].items[0].id;
    s.view_mut().selection.items = [take].into();
    s.run("item.move_by", json!({ "seconds": 5.0 })).unwrap();
    assert_eq!(shapes(&s, id), [(0.0, 12.0, -6.0, 0.0, 1.0)], "it reaches to the take");
    assert_eq!(first(&s, id), c);
    s.run("item.trim_by", json!({ "end": -1.0 })).unwrap();
    assert_eq!(shapes(&s, id), [(0.0, 11.0, -6.0, 0.0, 1.0)]);
    assert_eq!(first(&s, id), c);
}

#[test]
fn two_comps_that_come_to_overlap_merge_into_the_one_that_moved() {
    let (mut s, id) = fixture();
    record(&mut s, id, 12.0, 14.0);
    let (a, b) = (track(&s, id).comps[0].id, track(&s, id).comps[1].id);
    run(&mut s, "comp.set_gain", a, json!({ "db": -6.0 }));
    run(&mut s, "comp.set_gain", b, json!({ "db": 3.0 }));
    s.view_mut().selection.comps = [a, b].into();
    run(&mut s, "comp.move", b, json!({ "seconds": -4.0 }));
    let t = track(&s, id);
    assert_eq!((t.comps.len(), t.comps[0].id, t.comps[0].gain_db), (1, b, 3.0));
    assert_eq!(t.comps[0].items.len(), 3);
    assert_eq!(s.view().selection.comps, [b].into(), "the one that yielded its id is no longer selected");
    assert!(s.undo());
    assert_eq!(track(&s, id).comps.len(), 2);
}

#[test]
fn a_take_moved_to_the_main_lane_leaves_its_comp_which_goes_with_its_last_take() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    let main = track(&s, id).lanes[0].id;
    let takes: Vec<ItemId> = track(&s, id).take_items().map(|i| i.id).collect();
    let to_main = |s: &mut Session, item: ItemId| {
        s.run("take.move_item", json!({ "item": item.to_string(), "lane": main.to_string() })).unwrap();
    };
    to_main(&mut s, takes[1]);
    assert_eq!((first(&s, id), track(&s, id).comps[0].items.clone()), (c, vec![takes[0]]));
    to_main(&mut s, takes[0]);
    assert!(track(&s, id).comps.is_empty());
}

#[test]
fn a_split_at_the_cursor_with_a_comp_selected_makes_two_comps_each_keeping_its_outer_fade() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    run(&mut s, "comp.set_gain", c, json!({ "db": -6.0 }));
    run(&mut s, "comp.set_fade_in", c, json!({ "seconds": 1.0 }));
    run(&mut s, "comp.set_fade_out", c, json!({ "seconds": 1.0 }));
    select_comp(&mut s, c);
    s.run("cursor.set", json!({ "seconds": 5.0 })).unwrap();
    s.run("item.split_at_cursor", json!(null)).unwrap();
    assert_eq!(shapes(&s, id), [(0.0, 5.0, -6.0, 1.0, 0.0), (5.0, 10.0, -6.0, 0.0, 1.0)]);
    let t = track(&s, id);
    assert_eq!(t.comps[0].id, c);
    assert_eq!(t.take_items().count(), 4);
    assert!(t.comps.iter().all(|comp| comp.items.len() == 2));
    assert_eq!(s.view().selection.comps, t.comps.iter().map(|c| c.id).collect());
    assert!(s.view().selection.items.is_empty());
    assert_eq!(s.undo_title(), Some("Split items at cursor"));
    // A split through the comp leaves it whole when only takes are selected: the halves
    // of a take stay in its comp.
    assert!(s.undo());
    s.view_mut().selection = Default::default();
    s.view_mut().selection.items = [track(&s, id).lanes[1].items[0].id].into();
    s.run("item.split_at", json!({ "seconds": 5.0 })).unwrap();
    assert_eq!(shapes(&s, id), [(0.0, 10.0, -6.0, 1.0, 1.0)]);
}

#[test]
fn a_half_of_a_split_comp_that_is_moved_takes_its_part_of_the_comp_and_no_more() {
    for (at, by) in [(4.0, 2.0), (6.0, 2.0), (6.0, -1.0)] {
        // Two takes from 2 to 12 s, the second played whole.
        let mut s = Session::new(Project::new());
        let root = Parent::Composition(s.view().composition);
        let vocal = Track::new("Vocal");
        let id = vocal.id;
        s.edit("Set up", |t| t.apply(Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track: vocal })).unwrap();
        record(&mut s, id, 2.0, 12.0);
        record(&mut s, id, 2.0, 12.0);
        let segs = |s: &Session| track(s, id).comp.iter().map(|seg| (seg.start, seg.end)).collect::<Vec<_>>();
        assert_eq!(segs(&s), [(2.0, 12.0)]);
        let (at, c) = (at + 2.0, first(&s, id));
        select_comp(&mut s, c);
        s.run("item.split_at", json!({ "seconds": at })).unwrap();
        assert_eq!(segs(&s), [(2.0, 12.0)], "the take's audio runs on across the split");
        let right = track(&s, id).comps[1].id;
        select_comp(&mut s, right);
        s.run("item.move_by", json!({ "seconds": by })).unwrap();
        // Moved back over the left half, the halves of the take overlap and play on as one stretch.
        let wanted = if by > 0.0 { vec![(2.0, at), (at + by, 12.0 + by)] } else { vec![(2.0, 12.0 + by)] };
        assert_eq!(segs(&s), wanted, "split at {at}, moved by {by}: every part of each half is still played");
        assert!(s.undo());
        assert_eq!(segs(&s), [(2.0, 12.0)]);
    }
}

#[test]
fn duplicating_a_selected_comp_copies_it_with_its_shape_and_selects_the_copy() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    run(&mut s, "comp.set_gain", c, json!({ "db": -2.0 }));
    select_comp(&mut s, c);
    s.run("item.duplicate", json!(null)).unwrap();
    assert_eq!(shapes(&s, id), [(0.0, 10.0, -2.0, 0.0, 0.0), (10.0, 20.0, -2.0, 0.0, 0.0)]);
    let copy = track(&s, id).comps[1].id;
    assert_eq!(s.view().selection.comps, [copy].into());
    assert!(s.view().selection.items.is_empty());
    let segs = |s: &Session| track(s, id).comp.iter().map(|seg| (seg.start, seg.end)).collect::<Vec<_>>();
    // Its part of the comp too, run together with the segment it meets on the same take.
    assert_eq!(segs(&s), [(0.0, 3.0), (3.0, 7.0), (7.0, 13.0), (13.0, 17.0), (17.0, 20.0)]);
}

#[test]
fn removing_a_take_keeps_the_comp_on_what_is_left_and_flattening_works_it_into_the_items() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    run(&mut s, "comp.set_gain", c, json!({ "db": -6.0 }));
    run(&mut s, "comp.set_fade_in", c, json!({ "seconds": 1.0 }));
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
    assert!(!t.has_takes() && t.comps.is_empty());
    assert!(t.items().all(|i| i.gain_db == -6.0));
    assert_eq!(t.lanes[0].items[0].fade_in.len, 1.0);
    assert_eq!(flat.undo_title(), Some("Flatten comp"));
}

/// The comp as (start, end, index of the lane).
fn comp(s: &Session, id: TrackId) -> Vec<(f64, f64, usize)> {
    let t = track(s, id);
    t.comp.iter().map(|seg| (seg.start, seg.end, t.lanes.iter().position(|l| l.id == seg.lane).unwrap())).collect()
}

fn trim(s: &mut Session, id: TrackId, edge: &str, to: f64) {
    let c = first(s, id);
    run(s, "comp.trim", c, json!({ "edge": edge, "to": to }));
}

/// Each take item as (start, end, offset into its source).
fn takes(s: &Session, id: TrackId) -> Vec<(f64, f64, f64)> {
    track(s, id).lanes[1..].iter().flat_map(|l| &l.items).map(|i| (i.start, i.end(), i.offset().unwrap())).collect()
}

#[test]
fn trimming_a_comp_inwards_cuts_back_every_take_reaching_past_the_edge_and_the_segments_with_them() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    run(&mut s, "comp.set_gain", c, json!({ "db": -3.0 }));
    let before = s.project().clone();
    assert_eq!(comp(&s, id), [(0.0, 3.0, 1), (3.0, 7.0, 2), (7.0, 10.0, 1)]);
    trim(&mut s, id, "end", 5.0);
    assert_eq!(takes(&s, id), [(0.0, 5.0, 0.0), (3.0, 5.0, 1.0)], "the audio stays where it is");
    assert_eq!(comp(&s, id), [(0.0, 3.0, 1), (3.0, 5.0, 2)]);
    assert_eq!(shapes(&s, id), [(0.0, 5.0, -3.0, 0.0, 0.0)], "the comp keeps its level");
    assert_eq!(first(&s, id), c);
    assert_eq!(s.undo_title(), Some("Trim comp"));
    assert!(s.undo());
    assert_eq!(s.project(), &before);
    trim(&mut s, id, "start", 4.0);
    assert_eq!(takes(&s, id), [(4.0, 10.0, 4.0), (4.0, 7.0, 2.0)]);
    assert_eq!(comp(&s, id), [(4.0, 7.0, 2), (7.0, 10.0, 1)]);
    // No further than leaves every item there.
    assert!(s.undo());
    trim(&mut s, id, "start", 20.0);
    let left = takes(&s, id);
    assert!((left[1].1 - left[1].0 - MIN_ITEM_LEN).abs() < 1e-9, "{left:?}");
}

#[test]
fn trimming_a_comp_outwards_grows_the_takes_on_its_edge_as_far_as_each_source_reaches() {
    let (mut s, id) = fixture();
    trim(&mut s, id, "end", 15.0);
    assert_eq!(takes(&s, id), [(0.0, 15.0, 0.0), (3.0, 7.0, 1.0)], "only the item on the edge");
    assert_eq!(comp(&s, id), [(0.0, 3.0, 1), (3.0, 7.0, 2), (7.0, 15.0, 1)], "the comp follows it");
    // In at the start, then out again: both items were on the edge, and each goes as far
    // as its source has audio (the recording's file began at 2 s). The segment on the
    // edge follows its item.
    trim(&mut s, id, "start", 4.0);
    let before = s.project().clone();
    trim(&mut s, id, "start", 1.0);
    assert_eq!(takes(&s, id), [(1.0, 15.0, 1.0), (2.0, 7.0, 0.0)]);
    assert_eq!(comp(&s, id), [(2.0, 7.0, 2), (7.0, 15.0, 1)]);
    assert!(s.undo());
    assert_eq!(s.project(), &before);
    let c = first(&s, id).to_string();
    assert!(s.run("comp.trim", json!({ "comp": CompId::new().to_string(), "edge": "end", "to": 19.0 })).is_err());
    assert!(s.run("comp.trim", json!({ "comp": c, "edge": "middle", "to": 19.0 })).is_err());
}

#[test]
fn a_split_take_glues_back_into_one() {
    let (mut s, id) = fixture();
    let take = track(&s, id).lanes[1].items[0].id;
    s.view_mut().selection.items = [take].into();
    s.run("item.split_at", json!({ "seconds": 5.0 })).unwrap();
    assert_eq!(track(&s, id).lanes[1].items.len(), 2);
    s.view_mut().selection.items = track(&s, id).lanes[1].items.iter().map(|i| i.id).collect();
    s.run("item.glue", json!(null)).unwrap();
    assert_eq!(track(&s, id).lanes[1].items.len(), 1);
    assert_eq!(track(&s, id).comps.len(), 1);
}

#[test]
fn a_comps_own_fade_is_logarithmic_when_new_and_keeps_its_shape_when_resized() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    run(&mut s, "comp.set_fade_in", c, json!({ "seconds": 1.0 }));
    assert_eq!(track(&s, id).comps[0].fade_in, Fade { len: 1.0, shape: FadeShape::Logarithmic, ..Default::default() });
    run(&mut s, "comp.set_fade_in", c, json!({ "seconds": 2.0, "shape": "equal_power" }));
    run(&mut s, "comp.set_fade_in", c, json!({ "seconds": 1.5 }));
    assert_eq!(track(&s, id).comps[0].fade_in, Fade { len: 1.5, shape: FadeShape::EqualPower, ..Default::default() });
    // A comp boundary's crossfade is equal-power unless it is told otherwise.
    assert!(track(&s, id).comp.iter().all(|seg| seg.fade.shape == FadeShape::EqualPower));
}

#[test]
fn a_comps_fade_takes_a_bend_and_keeps_it_when_reshaped_and_undoes() {
    let (mut s, id) = fixture();
    let c = first(&s, id);
    run(&mut s, "comp.set_fade_out", c, json!({ "seconds": 1.0, "bend": -0.6 }));
    assert_eq!(track(&s, id).comps[0].fade_out.bend, -0.6);
    run(&mut s, "comp.set_fade_out", c, json!({ "seconds": 1.0, "shape": "s_curve" }));
    let fade = track(&s, id).comps[0].fade_out;
    assert_eq!((fade.shape, fade.bend), (moody_model::FadeShape::SCurve, -0.6));
    run(&mut s, "comp.set_fade_out", c, json!({ "seconds": 1.0, "bend": 9.0 }));
    assert_eq!(track(&s, id).comps[0].fade_out.bend, 1.0);
    assert!(s.undo());
    assert_eq!(track(&s, id).comps[0].fade_out.bend, -0.6);
}
