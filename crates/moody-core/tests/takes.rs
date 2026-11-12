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
    // are not stretched, so the range still reaches to where its beat went.
    let moved = &track(&s, id).lanes[1].items[0];
    assert!((moved.start - take.start * 2.0).abs() < 1e-9);
    let seg = track(&s, id).comp[0];
    assert!((seg.start - moved.start).abs() < 1e-9 && (seg.end - 12.0).abs() < 1e-9, "{seg:?}");
    s.undo();
    assert_eq!(spans(&s, id)[0].0, 2.0, "one step takes the comp back too");
}
