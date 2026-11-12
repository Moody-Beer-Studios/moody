use moody_core::{Recorded, Session, add_recordings};
use moody_model::*;
use serde_json::json;

/// A session with one track holding an item from 0 to 10 s of a 20 s source.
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
    (s, id)
}

/// A recording on `track` of what was played from `from` to `until`.
fn record(s: &mut Session, track: TrackId, from: f64, until: f64) -> ItemId {
    let source =
        Source { id: SourceId::new(), path: "b.wav".into(), hash: "b".into(), rate: 48_000, channels: 1, frames: 960_000 };
    add_recordings(s, vec![Recorded { track, source, file_start: from - 1.0, from, until }]).unwrap()[0]
}

fn track(s: &Session, id: TrackId) -> &Track {
    s.project().track(id).unwrap()
}

fn spans(s: &Session, id: TrackId) -> Vec<(f64, f64, LaneId)> {
    track(s, id).comp.iter().map(|seg| (seg.start, seg.end, seg.lane)).collect()
}

/// Every item of the project as the document writes it.
fn written(s: &Session) -> Vec<String> {
    s.project().all_tracks().iter().flat_map(|t| t.items()).map(|i| serde_json::to_string(i).unwrap()).collect()
}

#[test]
fn recording_over_an_item_makes_a_take_that_the_comp_plays_and_leaves_every_item_as_it_was() {
    let (mut s, id) = fixture();
    let before = s.project().clone();
    let items = written(&s);
    let take = record(&mut s, id, 3.0, 5.0);
    let t = track(&s, id);
    assert_eq!(t.lanes.len(), 2);
    assert_eq!(t.lanes[1].name, "Take 2");
    assert_eq!(t.lanes[1].items[0].id, take);
    assert_eq!(spans(&s, id), [(3.0, 5.0, t.lanes[1].id)]);
    assert_eq!(written(&s)[..1], items[..], "the item recorded over is byte for byte what it was");
    assert_eq!(s.undo_title(), Some("Record"));
    // A second take over part of the first: the newest is what plays there.
    record(&mut s, id, 4.0, 6.0);
    let t = track(&s, id);
    assert_eq!(t.lanes[2].name, "Take 3");
    assert_eq!(spans(&s, id), [(3.0, 4.0, t.lanes[1].id), (4.0, 6.0, t.lanes[2].id)]);
    assert!(s.undo() && s.undo());
    assert_eq!(s.project(), &before);
}

#[test]
fn recording_over_nothing_goes_on_the_main_lane_until_the_track_has_takes() {
    let (mut s, id) = fixture();
    record(&mut s, id, 12.0, 14.0);
    assert_eq!(track(&s, id).lanes.len(), 1);
    assert_eq!(track(&s, id).lanes[0].items.len(), 2);
    record(&mut s, id, 2.0, 3.0);
    record(&mut s, id, 16.0, 17.0);
    assert_eq!(track(&s, id).lanes.len(), 3, "once a track has takes, every recording is one");
}

#[test]
fn a_swipe_assigns_a_range_and_joins_its_neighbours_on_the_same_take() {
    let (mut s, id) = fixture();
    record(&mut s, id, 2.0, 8.0);
    record(&mut s, id, 2.0, 8.0);
    let lanes: Vec<LaneId> = track(&s, id).lanes.iter().map(|l| l.id).collect();
    let items = written(&s);
    let swipe = |s: &mut Session, lane: LaneId, start: f64, end: f64| {
        s.run("comp.assign", json!({ "lane": lane.to_string(), "start": start, "end": end })).unwrap()
    };
    swipe(&mut s, lanes[1], 3.0, 4.0);
    assert_eq!(spans(&s, id), [(2.0, 3.0, lanes[2]), (3.0, 4.0, lanes[1]), (4.0, 8.0, lanes[2])]);
    assert_eq!(s.undo_title(), Some("Comp range to take"));
    swipe(&mut s, lanes[2], 3.0, 4.0);
    assert_eq!(spans(&s, id), [(2.0, 8.0, lanes[2])]);
    // The main lane takes a range back.
    swipe(&mut s, lanes[0], 5.0, 9.0);
    assert_eq!(spans(&s, id), [(2.0, 5.0, lanes[2])]);
    assert_eq!(written(&s), items, "comping changes no item");
    assert!(s.run("comp.assign", json!({ "lane": lanes[1].to_string(), "start": 4.0, "end": 4.0 })).is_err());
}

#[test]
fn a_boundary_moves_between_its_neighbours_and_no_item_moves_with_it() {
    let (mut s, id) = fixture();
    record(&mut s, id, 2.0, 8.0);
    let (main, take) = (track(&s, id).lanes[0].id, track(&s, id).lanes[1].id);
    s.run("comp.assign", json!({ "lane": main.to_string(), "start": 4.0, "end": 8.0 })).unwrap();
    let items = written(&s);
    let move_to =
        |s: &mut Session, at: f64, to: f64| s.run("comp.move_boundary", json!({ "track": id.to_string(), "at": at, "to": to }));
    move_to(&mut s, 2.0, 2.5).unwrap();
    assert_eq!(spans(&s, id), [(2.5, 4.0, take)]);
    // A boundary stops short of the other end of its segment.
    move_to(&mut s, 4.0, 1.0).unwrap();
    let comp = spans(&s, id);
    assert!(comp[0].1 > 2.5 && comp[0].1 < 2.51, "{comp:?}");
    assert!(move_to(&mut s, 7.0, 6.0).is_err(), "there is no boundary at 7 s");
    assert_eq!(written(&s), items);
    assert_eq!(s.undo_title(), Some("Move comp boundary"));
}

#[test]
fn a_boundary_crossfade_can_be_lengthened_and_made_linear() {
    let (mut s, id) = fixture();
    record(&mut s, id, 3.0, 5.0);
    assert_eq!(track(&s, id).comp[0].fade, COMP_FADE);
    s.run("comp.set_fade", json!({ "track": id.to_string(), "at": 3.0, "len": 0.1, "shape": "linear" })).unwrap();
    s.run("comp.set_fade", json!({ "track": id.to_string(), "at": 5.0, "len": 0.05 })).unwrap();
    let seg = track(&s, id).comp[0];
    assert_eq!(seg.fade, Fade { len: 0.1, shape: FadeShape::Linear });
    assert_eq!(seg.end_fade, Fade { len: 0.05, shape: FadeShape::EqualPower });
    assert!(s.run("comp.set_fade", json!({ "track": id.to_string(), "at": 3.0, "len": -1.0 })).is_err());
}

#[test]
fn flattening_turns_what_plays_into_items_on_the_main_lane_in_one_step() {
    let (mut s, id) = fixture();
    record(&mut s, id, 3.0, 5.0);
    let before = s.project().clone();
    let heard = track(&s, id).pieces(None);
    s.view_mut().selection.tracks = [id].into();
    s.run("comp.flatten", json!(null)).unwrap();
    let t = track(&s, id);
    assert_eq!((t.lanes.len(), t.comp.len()), (1, 0));
    let flat: Vec<(f64, f64, f64, f64)> =
        t.lanes[0].items.iter().map(|i| (i.start, i.end(), i.fade_in.len, i.fade_out.len)).collect();
    let want: Vec<(f64, f64, f64, f64)> =
        heard.iter().map(|p| (p.item.start, p.item.end(), p.item.fade_in.len, p.item.fade_out.len)).collect();
    let mut want = want;
    want.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(flat, want);
    assert_eq!(t.pieces(None).len(), 3, "it sounds as it did");
    assert_eq!(s.undo_title(), Some("Flatten comp"));
    assert!(s.undo());
    assert_eq!(s.project(), &before);
}

#[test]
fn takes_are_renamed_reordered_muted_and_removed_with_their_part_of_the_comp() {
    let (mut s, id) = fixture();
    record(&mut s, id, 3.0, 5.0);
    record(&mut s, id, 6.0, 7.0);
    let lanes: Vec<LaneId> = track(&s, id).lanes.iter().map(|l| l.id).collect();
    let lane = |id: LaneId| json!({ "lane": id.to_string() });
    s.run("take.rename", json!({ "lane": lanes[1].to_string(), "name": "Keeper" })).unwrap();
    s.run("take.move", json!({ "lane": lanes[1].to_string(), "by": 5 })).unwrap();
    s.run("take.toggle_mute", lane(lanes[2])).unwrap();
    let t = track(&s, id);
    assert_eq!(
        t.lanes.iter().map(|l| (l.name.as_str(), l.mute)).collect::<Vec<_>>(),
        [("Take 1", false), ("Take 3", true), ("Keeper", false)]
    );
    assert!(s.run("take.move", json!({ "lane": lanes[0].to_string(), "by": 1 })).is_err());
    assert!(s.run("take.remove", lane(lanes[0])).is_err());
    s.run("take.remove", lane(lanes[1])).unwrap();
    assert_eq!(spans(&s, id), [(6.0, 7.0, lanes[2])]);
    assert_eq!(track(&s, id).lanes.len(), 2);
    assert_eq!(s.undo_title(), Some("Remove take"));
}

#[test]
fn showing_takes_and_auditioning_one_are_view_state_and_no_undo_step() {
    let (mut s, id) = fixture();
    record(&mut s, id, 3.0, 5.0);
    let take = track(&s, id).lanes[1].id;
    let revision = s.revision();
    s.run("takes.toggle_all", json!(null)).unwrap();
    assert!(s.view().takes_shown.contains(&id));
    s.view_mut().selection.tracks = [id].into();
    s.run("takes.toggle", json!(null)).unwrap();
    assert!(!s.view().takes_shown.contains(&id));
    s.run("take.audition", json!({ "lane": take.to_string() })).unwrap();
    assert_eq!(s.view().audition, Some(take));
    s.run("take.audition", json!({ "lane": take.to_string() })).unwrap();
    assert_eq!(s.view().audition, None);
    assert_eq!((s.revision(), s.undo_title()), (revision, Some("Record")));
    // An audition ends when its lane goes.
    s.run("take.audition", json!({ "lane": take.to_string() })).unwrap();
    s.run("take.remove", json!({ "lane": take.to_string() })).unwrap();
    assert_eq!(s.view().audition, None);
}

#[test]
fn a_duplicated_track_comps_its_own_takes_and_a_split_without_a_selection_leaves_takes_whole() {
    let (mut s, id) = fixture();
    record(&mut s, id, 3.0, 5.0);
    s.view_mut().selection.tracks = [id].into();
    s.run("track.duplicate", json!(null)).unwrap();
    let copy = s.project().all_tracks()[1].clone();
    assert_eq!(copy.comp[0].lane, copy.lanes[1].id);
    s.view_mut().selection = Default::default();
    s.run("cursor.set", json!({ "seconds": 4.0 })).unwrap();
    s.run("item.split_at_cursor", json!(null)).unwrap();
    let t = track(&s, id);
    assert_eq!((t.lanes[0].items.len(), t.lanes[1].items.len()), (2, 1));
}

#[test]
fn a_tempo_change_carries_the_comp_with_the_takes_it_plays() {
    let (mut s, id) = fixture();
    record(&mut s, id, 2.0, 6.0);
    let take = track(&s, id).lanes[1].items[0].clone();
    s.run("tempo.set", json!({ "bpm": 60.0, "at_bar": 1 })).unwrap();
    // The take is musical and moved with its beats, and the comp moved with it. Lengths
    // are not stretched, so the range is cut back to where the take's audio now ends.
    let moved = &track(&s, id).lanes[1].items[0];
    assert!((moved.start - take.start * 2.0).abs() < 1e-9);
    let seg = track(&s, id).comp[0];
    assert!((seg.start - moved.start).abs() < 1e-9 && (seg.end - moved.end()).abs() < 1e-9, "{seg:?}");
    s.undo();
    assert_eq!(spans(&s, id)[0].0, 2.0, "one step takes the comp back too");
}

/// Selects `item` and runs `action` on it.
fn on_item(s: &mut Session, item: ItemId, action: &str, args: serde_json::Value) {
    s.view_mut().selection.items = [item].into();
    s.run(action, args).unwrap();
}

#[test]
fn trimming_a_take_shorter_cuts_its_part_of_the_comp_back_in_the_same_step() {
    let (mut s, id) = fixture();
    let take = record(&mut s, id, 3.0, 7.0);
    let lane = track(&s, id).lanes[1].id;
    let before = s.project().clone();
    on_item(&mut s, take, "item.trim_by", json!({ "end": -1.0 }));
    assert_eq!(spans(&s, id), [(3.0, 6.0, lane)]);
    on_item(&mut s, take, "item.trim_by", json!({ "start": 1.0 }));
    assert_eq!(spans(&s, id), [(4.0, 6.0, lane)]);
    assert!(s.undo() && s.undo());
    assert_eq!(s.project(), &before, "the item and the comp come back together");
    // One gesture is one step: both edges at once, then a single undo.
    on_item(&mut s, take, "item.trim_by", json!({ "start": 0.5, "end": -0.5 }));
    assert_eq!(spans(&s, id), [(3.5, 6.5, lane)]);
    assert!(s.undo());
    assert_eq!(s.project(), &before);
}

#[test]
fn a_segment_trimmed_away_altogether_is_removed() {
    let (mut s, id) = fixture();
    let take = record(&mut s, id, 3.0, 7.0);
    let (main, lane) = (track(&s, id).lanes[0].id, track(&s, id).lanes[1].id);
    s.run("comp.assign", json!({ "lane": main.to_string(), "start": 5.0, "end": 7.0 })).unwrap();
    assert_eq!(spans(&s, id), [(3.0, 5.0, lane)]);
    on_item(&mut s, take, "item.trim_by", json!({ "start": 2.5 }));
    assert!(spans(&s, id).is_empty(), "the take has no audio left under its segment");
    assert!(s.undo());
    assert_eq!(spans(&s, id), [(3.0, 5.0, lane)]);
}

#[test]
fn trimming_a_take_longer_moves_the_edges_of_its_segment_that_sat_on_it_out_to_follow() {
    let (mut s, id) = fixture();
    let take = record(&mut s, id, 3.0, 7.0);
    let lane = track(&s, id).lanes[1].id;
    let before = s.project().clone();
    // Pre-roll behind the punch is one gesture: the segment comes with the edge.
    on_item(&mut s, take, "item.trim_by", json!({ "start": -1.0 }));
    assert_eq!(spans(&s, id), [(2.0, 7.0, lane)]);
    assert_eq!(s.project().track(id).unwrap().lanes[1].items[0].start, 2.0);
    on_item(&mut s, take, "item.trim_by", json!({ "end": 2.0 }));
    assert_eq!(spans(&s, id), [(2.0, 9.0, lane)]);
    assert!(s.undo() && s.undo());
    assert_eq!(s.project(), &before);
}

#[test]
fn a_segment_follows_an_edge_out_only_into_time_no_other_segment_has() {
    let (mut s, id) = fixture();
    let take = record(&mut s, id, 3.0, 7.0);
    record(&mut s, id, 2.0, 2.5);
    let lanes: Vec<LaneId> = track(&s, id).lanes.iter().map(|l| l.id).collect();
    assert_eq!(spans(&s, id), [(2.0, 2.5, lanes[2]), (3.0, 7.0, lanes[1])]);
    on_item(&mut s, take, "item.trim_by", json!({ "start": -1.0 }));
    assert_eq!(spans(&s, id), [(2.0, 2.5, lanes[2]), (2.5, 7.0, lanes[1])], "it stops at its neighbour");
    // A segment whose edge was not on the edge of the item stays where it is.
    let main = lanes[0];
    s.run("comp.assign", json!({ "lane": main.to_string(), "start": 2.5, "end": 4.0 })).unwrap();
    on_item(&mut s, take, "item.trim_by", json!({ "start": -0.5 }));
    assert_eq!(spans(&s, id), [(2.0, 2.5, lanes[2]), (4.0, 7.0, lanes[1])]);
}

#[test]
fn a_boundary_cannot_be_dragged_past_the_audio_of_the_take_that_grows() {
    let (mut s, id) = fixture();
    record(&mut s, id, 3.0, 7.0);
    let lane = track(&s, id).lanes[1].id;
    let main = track(&s, id).lanes[0].id;
    let move_to =
        |s: &mut Session, at: f64, to: f64| s.run("comp.move_boundary", json!({ "track": id.to_string(), "at": at, "to": to }));
    s.run("comp.assign", json!({ "lane": main.to_string(), "start": 4.0, "end": 7.0 })).unwrap();
    assert_eq!(spans(&s, id), [(3.0, 4.0, lane)]);
    move_to(&mut s, 4.0, 9.0).unwrap();
    assert_eq!(spans(&s, id), [(3.0, 7.0, lane)], "the outer end stops where the take's item ends");
    move_to(&mut s, 3.0, 0.5).unwrap();
    assert_eq!(spans(&s, id), [(3.0, 7.0, lane)], "and so does the start");
    // Between two takes the one that grows is held by its own audio.
    let (mut s, id) = fixture();
    let move_to =
        |s: &mut Session, at: f64, to: f64| s.run("comp.move_boundary", json!({ "track": id.to_string(), "at": at, "to": to }));
    record(&mut s, id, 2.0, 6.0);
    record(&mut s, id, 4.0, 8.0);
    let lanes: Vec<LaneId> = track(&s, id).lanes.iter().map(|l| l.id).collect();
    s.run("comp.assign", json!({ "lane": lanes[1].to_string(), "start": 2.0, "end": 5.0 })).unwrap();
    assert_eq!(spans(&s, id), [(2.0, 5.0, lanes[1]), (5.0, 8.0, lanes[2])]);
    move_to(&mut s, 5.0, 7.0).unwrap();
    assert_eq!(spans(&s, id), [(2.0, 6.0, lanes[1]), (6.0, 8.0, lanes[2])]);
    move_to(&mut s, 6.0, 1.0).unwrap();
    assert_eq!(spans(&s, id), [(2.0, 4.0, lanes[1]), (4.0, 8.0, lanes[2])]);
}

#[test]
fn a_swipe_is_clipped_to_the_audio_of_the_take_and_makes_one_segment_for_each_item() {
    let (mut s, id) = fixture();
    record(&mut s, id, 2.0, 4.0);
    let lane = track(&s, id).lanes[1].id;
    let mut second = track(&s, id).lanes[1].items[0].clone();
    (second.id, second.start) = (ItemId::new(), 6.0);
    s.edit("Add", |t| t.apply(Op::InsertItem { lane, item: second })).unwrap();
    let main = track(&s, id).lanes[0].id;
    s.run("comp.assign", json!({ "lane": main.to_string(), "start": 0.0, "end": 10.0 })).unwrap();
    assert!(spans(&s, id).is_empty());
    let swipe = |s: &mut Session, start: f64, end: f64| {
        s.run("comp.assign", json!({ "lane": lane.to_string(), "start": start, "end": end })).unwrap()
    };
    swipe(&mut s, 1.0, 3.0);
    assert_eq!(spans(&s, id), [(2.0, 3.0, lane)], "from the start of the item it touches");
    swipe(&mut s, 3.5, 9.0);
    assert_eq!(spans(&s, id), [(2.0, 3.0, lane), (3.5, 4.0, lane), (6.0, 8.0, lane)]);
    // Over no audio, nothing happens and there is no undo step.
    let (revision, title) = (s.revision(), s.undo_title().map(String::from));
    swipe(&mut s, 4.5, 5.5);
    assert_eq!((s.revision(), s.undo_title().map(String::from)), (revision, title));
    assert_eq!(spans(&s, id).len(), 3);
    // Giving a range back to the main lane is not clipped.
    swipe(&mut s, 0.0, 10.0);
    s.run("comp.assign", json!({ "lane": main.to_string(), "start": 0.0, "end": 100.0 })).unwrap();
    assert!(spans(&s, id).is_empty());
}

#[test]
fn moving_a_take_item_takes_its_segment_along_and_deleting_it_removes_the_segment() {
    let (mut s, id) = fixture();
    let take = record(&mut s, id, 3.0, 7.0);
    let lane = track(&s, id).lanes[1].id;
    let before = s.project().clone();
    on_item(&mut s, take, "item.move_by", json!({ "seconds": 1.0 }));
    assert_eq!(spans(&s, id), [(4.0, 8.0, lane)], "the comp rides the item");
    assert!(s.undo());
    assert_eq!(s.project(), &before);
    on_item(&mut s, take, "item.delete", json!(null));
    assert!(spans(&s, id).is_empty(), "no audio, no segment");
    assert!(s.undo());
    assert_eq!(s.project(), &before);
}

#[test]
fn splitting_a_take_item_leaves_one_segment_over_the_audio_that_runs_on() {
    let (mut s, id) = fixture();
    let take = record(&mut s, id, 3.0, 7.0);
    let lane = track(&s, id).lanes[1].id;
    on_item(&mut s, take, "item.split_at", json!({ "seconds": 5.0 }));
    assert_eq!(track(&s, id).lanes[1].items.len(), 2);
    assert_eq!(spans(&s, id), [(3.0, 7.0, lane)], "touching items are one stretch of audio");
    // A gap opened between the halves splits the segment: the part over the half that
    // moved goes with it.
    let right = track(&s, id).lanes[1].items[1].id;
    on_item(&mut s, right, "item.move_by", json!({ "seconds": 1.0 }));
    assert_eq!(spans(&s, id), [(3.0, 5.0, lane), (6.0, 8.0, lane)]);
}

#[test]
fn a_document_that_breaks_the_rule_opens_as_it_is_and_is_put_right_when_its_track_is_edited() {
    let (mut s, id) = fixture();
    record(&mut s, id, 3.0, 5.0);
    let lane = track(&s, id).lanes[1].id;
    let comp = vec![CompSeg::new(lane, 1.0, 9.0)];
    s.edit("Break", |t| t.apply(Op::SetComp { track: id, comp: comp.clone() })).unwrap();
    // The comp is held to the take at once here, since a comp change is an edit of the track.
    assert_eq!(spans(&s, id), [(3.0, 5.0, lane)]);
    let mut p = s.project().clone();
    Op::SetComp { track: id, comp }.apply(&mut p).unwrap();
    assert_eq!(p.track(id).unwrap().comp[0].start, 1.0, "the model itself still accepts it");
    let mut s = Session::new(p);
    s.run("takes.toggle_all", json!(null)).unwrap();
    assert_eq!(spans(&s, id), [(1.0, 9.0, lane)], "opening and viewing change nothing");
    s.view_mut().selection.tracks = [id].into();
    s.run("comp.set_fade", json!({ "track": id.to_string(), "at": 1.0, "len": 0.05 })).unwrap();
    assert_eq!(spans(&s, id), [(3.0, 5.0, lane)]);
}
