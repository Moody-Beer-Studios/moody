use moody_model::comp::{assign, boundaries};
use moody_model::*;

/// A track with an item from 0 to 10 s on its main lane and a take lane holding an item
/// from 2 to 8 s, both showing a 20 s source from its start.
fn takes() -> (Project, TrackId, LaneId, LaneId) {
    let mut p = Project::new();
    let root = Parent::Composition(p.compositions[0].id);
    let source =
        Source { id: SourceId::new(), path: "a.wav".into(), hash: "h".into(), rate: 48_000, channels: 1, frames: 960_000 };
    let track = Track::new("Vocal");
    let (id, main) = (track.id, track.lanes[0].id);
    let mut take = Lane::new("Take 2");
    take.items.push(Item::new(source.id, 2.0, 6.0, 0.0));
    let lane = take.id;
    for op in [
        Op::AddSource(source.clone()),
        Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track },
        Op::InsertItem { lane: main, item: Item::new(source.id, 0.0, 10.0, 0.0) },
        Op::InsertLane { track: id, index: 1, lane: take },
    ] {
        op.apply(&mut p).unwrap();
    }
    (p, id, main, lane)
}

fn track(p: &Project, id: TrackId) -> &Track {
    p.track(id).unwrap()
}

#[test]
fn lane_and_comp_edits_undo_exactly() {
    let (mut p, id, _, lane) = takes();
    let start = p.clone();
    let mut third = Lane::new("Take 3");
    third.items.push(Item::new(p.sources[0].id, 1.0, 1.0, 0.0));
    let third_id = third.id;
    let ops = [
        Op::InsertLane { track: id, index: 2, lane: third },
        Op::SetLane { id: lane, name: "Best".into(), mute: true },
        Op::MoveLane { id: third_id, index: 1 },
        Op::SetComp { track: id, comp: vec![CompSeg::new(lane, 3.0, 4.0), CompSeg::new(third_id, 4.0, 5.0)] },
    ];
    let mut inverses = Vec::new();
    for op in ops {
        inverses.push(op.apply(&mut p).unwrap());
    }
    let t = track(&p, id);
    assert_eq!(t.lanes.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Take 1", "Take 3", "Best"]);
    assert!(t.lanes[2].mute);
    // The JSON keeps all of it.
    assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    for inverse in inverses.into_iter().rev() {
        inverse.apply(&mut p).unwrap();
    }
    assert_eq!(p, start);
}

#[test]
fn a_lane_the_comp_plays_and_the_main_lane_cannot_be_removed() {
    let (mut p, id, main, lane) = takes();
    Op::SetComp { track: id, comp: vec![CompSeg::new(lane, 3.0, 4.0)] }.apply(&mut p).unwrap();
    let before = p.clone();
    assert!(Op::RemoveLane(lane).apply(&mut p).is_err());
    assert!(Op::RemoveLane(main).apply(&mut p).is_err());
    assert!(Op::MoveLane { id: main, index: 1 }.apply(&mut p).is_err());
    assert!(Op::InsertLane { track: id, index: 0, lane: Lane::new("x") }.apply(&mut p).is_err());
    assert_eq!(p, before);
    Op::SetComp { track: id, comp: vec![] }.apply(&mut p).unwrap();
    let back = Op::RemoveLane(lane).apply(&mut p).unwrap();
    assert_eq!(track(&p, id).lanes.len(), 1);
    back.apply(&mut p).unwrap();
    assert_eq!(track(&p, id).lanes[1].items.len(), 1);
}

#[test]
fn a_comp_must_be_in_order_on_take_lanes_of_its_own_track() {
    let (mut p, id, main, lane) = takes();
    let before = p.clone();
    let bad = [
        vec![CompSeg::new(main, 1.0, 2.0)],
        vec![CompSeg::new(LaneId::new(), 1.0, 2.0)],
        vec![CompSeg::new(lane, 2.0, 1.0)],
        vec![CompSeg::new(lane, 1.0, 3.0), CompSeg::new(lane, 2.0, 4.0)],
        vec![CompSeg {
            fade: Fade { len: -1.0, shape: FadeShape::Linear, ..Default::default() },
            ..CompSeg::new(lane, 1.0, 2.0)
        }],
    ];
    for comp in bad {
        let shown = format!("{comp:?}");
        assert!(Op::SetComp { track: id, comp }.apply(&mut p).is_err(), "{shown} should be refused");
    }
    assert_eq!(p, before);
    // A track that comes in with a comp naming someone else's lane is refused too.
    let mut stray = Track::new("x");
    stray.comp = vec![CompSeg::new(lane, 0.0, 1.0)];
    let root = Parent::Composition(p.compositions[0].id);
    assert!(Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track: stray }.apply(&mut p).is_err());
}

#[test]
fn without_a_comp_a_track_plays_its_main_lane_unchanged() {
    let (p, id, main, _) = takes();
    let pieces = track(&p, id).pieces(None);
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].lane, main);
    assert_eq!(&pieces[0].item, &track(&p, id).lanes[0].items[0]);
}

#[test]
fn a_comp_segment_cuts_the_pieces_with_a_crossfade_centred_on_each_boundary() {
    let (mut p, id, main, lane) = takes();
    Op::SetComp { track: id, comp: vec![CompSeg::new(lane, 4.0, 6.0)] }.apply(&mut p).unwrap();
    let pieces = track(&p, id).pieces(None);
    let shown: Vec<(LaneId, f64, f64, f64, f64, f64)> = pieces
        .iter()
        .map(|piece| {
            let i = &piece.item;
            (piece.lane, i.start, i.end(), i.offset().unwrap(), i.fade_in.len, i.fade_out.len)
        })
        .collect();
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let want = [(main, 0.0, 4.01, 0.0, 0.0, 0.02), (lane, 3.99, 6.01, 1.99, 0.02, 0.02), (main, 5.99, 10.0, 5.99, 0.02, 0.0)];
    assert_eq!(shown.len(), 3, "{shown:?}");
    for (got, want) in shown.iter().zip(want) {
        assert_eq!(got.0, want.0);
        assert!(near(got.1, want.1) && near(got.2, want.2) && near(got.3, want.3), "{got:?} is not {want:?}");
        assert!(near(got.4, want.4) && near(got.5, want.5), "{got:?} is not {want:?}");
    }
    // The pieces are the items, cut: the same ids.
    assert_eq!(pieces[0].item.id, pieces[2].item.id);
    // The items themselves are untouched.
    assert_eq!(track(&p, id).lanes[0].items[0].len, 10.0);
}

#[test]
fn muted_lanes_are_not_heard_and_an_audition_plays_one_lane_whole() {
    let (mut p, id, main, lane) = takes();
    Op::SetComp { track: id, comp: vec![CompSeg::new(lane, 4.0, 6.0)] }.apply(&mut p).unwrap();
    Op::SetLane { id: lane, name: "Take 2".into(), mute: true }.apply(&mut p).unwrap();
    assert!(track(&p, id).pieces(None).iter().all(|piece| piece.lane == main));
    let heard = track(&p, id).pieces(Some(lane));
    assert_eq!(heard.len(), 1);
    assert_eq!(&heard[0].item, &track(&p, id).lanes[1].items[0]);
}

#[test]
fn assigning_cuts_back_what_was_there_and_joins_neighbours_on_the_same_lane() {
    let (main, a, b) = (LaneId::new(), LaneId::new(), LaneId::new());
    let spans = |comp: &[CompSeg]| comp.iter().map(|s| (s.start, s.end, s.lane)).collect::<Vec<_>>();
    let comp = assign(&[], main, a, 2.0, 6.0);
    let comp = assign(&comp, main, b, 3.0, 4.0);
    assert_eq!(spans(&comp), [(2.0, 3.0, a), (3.0, 4.0, b), (4.0, 6.0, a)]);
    let comp = assign(&comp, main, a, 3.0, 4.0);
    assert_eq!(spans(&comp), [(2.0, 6.0, a)]);
    let comp = assign(&comp, main, main, 1.0, 3.0);
    assert_eq!(spans(&comp), [(3.0, 6.0, a)]);
    assert_eq!(boundaries(&assign(&comp, main, b, 6.0, 7.0)), [3.0, 6.0, 7.0]);
}

#[test]
fn documents_from_before_takes_read_and_write_as_they_were() {
    let (mut p, id, _, lane) = takes();
    Op::RemoveLane(lane).apply(&mut p).unwrap();
    let text = p.to_json();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    let written = &doc["compositions"][0]["tracks"][0];
    assert!(written.get("comp").is_none() && written["lanes"][0].get("mute").is_none(), "nothing new is written: {written}");
    assert_eq!(Project::from_json(&text).unwrap(), p);
    assert_eq!(track(&p, id).comp, []);
}
