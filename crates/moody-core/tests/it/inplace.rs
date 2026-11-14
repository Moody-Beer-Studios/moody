//! Putting items rendered in place into the document (D-12): a new take lane holding the
//! rendered item, marked so that it plays after the fx, the comp playing it with no
//! crossfade at its edges, the original kept on a take of its own, one undo step.

use moody_core::{Rendered, Session, add_rendered};
use moody_model::*;

/// A session with one track holding items from 1 to 3 s and from 10 to 12 s.
fn fixture() -> (Session, TrackId, Vec<ItemId>) {
    let mut s = Session::new(Project::new());
    let root = Parent::Composition(s.view().composition);
    let source =
        Source { id: SourceId::new(), path: "a.wav".into(), hash: "a".into(), rate: 48_000, channels: 2, frames: 960_000 };
    let track = Track::new("Vox");
    let (id, lane) = (track.id, track.lanes[0].id);
    let items = [Item::new(source.id, 1.0, 2.0, 0.0), Item::new(source.id, 10.0, 2.0, 5.0)];
    let ids = items.iter().map(|i| i.id).collect();
    s.edit("Set up", |t| {
        t.apply(Op::AddSource(source))?;
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track })?;
        items.into_iter().try_for_each(|item| t.apply(Op::InsertItem { lane, item }))
    })
    .unwrap();
    (s, id, ids)
}

fn rendered(track: TrackId, start: f64, len: f64) -> Rendered {
    let source = Source {
        id: SourceId::new(),
        path: "audio/Vox rendered.wav".into(),
        hash: format!("r{start}"),
        rate: 48_000,
        channels: 2,
        frames: (len * 48_000.0) as u64,
    };
    Rendered { track, source, start, len, name: "Vox".into() }
}

#[test]
fn a_rendered_item_is_a_new_take_the_comp_plays_and_the_original_is_kept() {
    let (mut s, vox, items) = fixture();
    let before = s.project().clone();
    let added = add_rendered(&mut s, "Render “Vox” in place", vec![rendered(vox, 1.0, 4.5)]).unwrap();
    let t = s.project().track(vox).unwrap();
    assert_eq!(t.lanes.len(), 3);
    assert_eq!(t.lanes[0].items.iter().map(|i| i.id).collect::<Vec<_>>(), vec![items[1]], "the far item stays");
    assert_eq!(t.lanes[1].items.iter().map(|i| i.id).collect::<Vec<_>>(), vec![items[0]], "the original is a take");
    assert_eq!(t.lanes[2].name, "Rendered");
    let item = &t.lanes[2].items[0];
    assert_eq!(item.id, added[0]);
    assert!(item.rendered && (item.start, item.len) == (1.0, 4.5));
    assert_eq!(item.name.as_deref(), Some("Vox"));
    let seg = t.comp.iter().find(|seg| seg.lane == t.lanes[2].id).unwrap();
    assert_eq!((seg.start, seg.end), (1.0, 5.5));
    assert_eq!((seg.fade.len, seg.end_fade.len), (0.0, 0.0), "no crossfade over the render's edges");
    let heard: Vec<ItemId> = t.pieces(None).into_iter().map(|p| p.item.id).collect();
    assert_eq!(heard, vec![added[0], items[1]]);
    assert!(s.project().source(item.source().unwrap()).is_some());
    assert_eq!(s.view().selection.items, added.iter().copied().collect());
    assert_eq!(s.undo_title(), Some("Render “Vox” in place"));
    s.undo();
    assert_eq!(s.project(), &before, "one undo step takes it all back");
}

#[test]
fn the_runs_of_one_track_share_one_new_lane() {
    let (mut s, vox, _) = fixture();
    add_rendered(&mut s, "Render", vec![rendered(vox, 1.0, 3.0), rendered(vox, 10.0, 3.0)]).unwrap();
    let t = s.project().track(vox).unwrap();
    assert!(t.lanes[0].items.is_empty());
    assert_eq!(t.lanes.len(), 3, "the originals on one take, the renders on another");
    assert_eq!(t.lanes[2].items.len(), 2);
    assert!(t.pieces(None).iter().all(|p| p.item.rendered));
    // Rendered again, the new lane gets a name of its own.
    let again = t.lanes[2].items[0].start;
    add_rendered(&mut s, "Render", vec![rendered(vox, again, 3.5)]).unwrap();
    let names: Vec<_> = s.project().track(vox).unwrap().lanes.iter().map(|l| l.name.clone()).collect();
    assert!(names.contains(&"Rendered 2".to_string()), "{names:?}");
}

#[test]
fn a_rendered_item_is_written_with_its_flag_and_read_back() {
    let (mut s, vox, _) = fixture();
    add_rendered(&mut s, "Render", vec![rendered(vox, 1.0, 3.0)]).unwrap();
    let text = serde_json::to_string(s.project()).unwrap();
    assert_eq!(text.matches("\"rendered\":true").count(), 1);
    let back: Project = serde_json::from_str(&text).unwrap();
    assert_eq!(&back, s.project());
}

#[test]
fn a_frozen_track_refuses_a_rendered_take() {
    let (mut s, vox, _) = fixture();
    let mut props = s.project().track(vox).unwrap().props.clone();
    props.freeze = Some(Freeze { id: SourceId::new(), key: "k".into() });
    s.edit("Freeze", |t| t.apply(Op::SetTrack { id: vox, props })).unwrap();
    let why = add_rendered(&mut s, "Render", vec![rendered(vox, 1.0, 3.0)]).unwrap_err().to_string();
    assert!(why.contains("is frozen"), "{why}");
}
