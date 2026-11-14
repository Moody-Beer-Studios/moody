//! Comps: takes that belong together, stored with an id, a level and fades of their own,
//! kept to their rules after every edit (`comp::settle`), and the comp riding along when
//! their items move.

use moody_model::comp::{bake, fit, settle};
use moody_model::*;

fn fade(len: f64) -> Fade {
    Fade { len, shape: FadeShape::Linear, ..Default::default() }
}

/// A track whose main lane is empty and whose two take lanes hold `first` and `take`,
/// items as (start, end), all showing one source from where they start, with its comps
/// found as a new track's are.
fn track(first: &[(f64, f64)], take: &[(f64, f64)]) -> Track {
    let source = SourceId::new();
    let mut track = Track::new("Vocal");
    let item = |(start, end): &(f64, f64)| Item::new(source, *start, end - start, *start);
    for (name, items) in [("Take 2", first), ("Take 3", take)] {
        let mut lane = Lane::new(name);
        lane.items = items.iter().map(item).collect();
        track.lanes.push(lane);
    }
    track.comps = settle(&track, None);
    track
}

fn spans(track: &Track) -> Vec<(f64, f64, usize)> {
    track.comps.iter().map(|c| (c.start, c.end, c.items.len())).collect()
}

/// `track` after `edit`, with its comps settled as after an action.
fn after(track: &Track, edit: impl FnOnce(&mut Track)) -> Track {
    let mut out = track.clone();
    edit(&mut out);
    out.comps = settle(&out, Some(track));
    out
}

fn moved(track: &Track, by: f64, which: impl Fn(&Item) -> bool) -> Track {
    after(track, |t| {
        for item in t.lanes.iter_mut().flat_map(|l| l.items.iter_mut()).filter(|i| which(i)) {
            item.start += by;
        }
    })
}

#[test]
fn take_items_without_a_comp_join_the_one_they_overlap_or_found_their_own() {
    let t = track(&[(0.0, 10.0), (12.0, 14.0), (14.0, 15.0)], &[(2.0, 8.0)]);
    assert_eq!(spans(&t), [(0.0, 10.0, 2), (12.0, 14.0, 1), (14.0, 15.0, 1)], "items that only meet are not one");
    let t = track(&[(0.0, 10.0), (12.0, 14.0)], &[(8.0, 13.0)]);
    assert_eq!(spans(&t), [(0.0, 14.0, 3)]);
    assert_eq!(t.comp_at(5.0).map(|c| c.id), Some(t.comps[0].id));
    assert_eq!(t.comp_at(20.0), None);
    // A new take over a comp is in it; one beside it is a comp of its own.
    let source = t.lanes[1].items[0].source().unwrap();
    let grown = after(&t, |t| {
        t.lanes[2].items.push(Item::new(source, 3.0, 1.0, 0.0));
        t.lanes[2].items.push(Item::new(source, 20.0, 1.0, 0.0));
    });
    assert_eq!(spans(&grown), [(0.0, 14.0, 4), (20.0, 21.0, 1)]);
    assert_eq!(grown.comps[0].id, t.comps[0].id);
}

#[test]
fn a_comp_level_and_its_fades_are_in_every_piece_of_its_takes_and_in_an_audition() {
    let mut t = track(&[(0.0, 10.0)], &[(2.0, 8.0)]);
    let (first, take) = (t.lanes[1].id, t.lanes[2].id);
    t.comp = vec![CompSeg::new(first, 0.0, 2.0), CompSeg::new(take, 2.0, 8.0), CompSeg::new(first, 8.0, 10.0)];
    let plain = t.pieces(None);
    (t.comps[0].gain_db, t.comps[0].fade_in, t.comps[0].fade_out) = (-6.0, fade(1.0), fade(3.0));
    let shaped = t.pieces(None);
    assert_eq!(shaped.len(), plain.len());
    for (a, b) in plain.iter().zip(&shaped) {
        assert_eq!(b.item.gain_db, a.item.gain_db - 6.0);
        let outer = b.outer.expect("the comp's fades are laid over every piece");
        assert_eq!((outer.start, outer.end), (0.0, 10.0));
    }
    // The fade out runs from 7 s, across the comp boundary at 8 s.
    let outer = shaped[0].outer.unwrap();
    assert!((outer.level(0.5) - 0.5).abs() < 1e-9 && outer.level(5.0) == 1.0 && (outer.level(8.5) - 0.5).abs() < 1e-9);
    let alone = t.pieces(Some(take));
    assert_eq!((alone.len(), alone[0].item.gain_db), (1, -6.0));
    assert!(alone[0].outer.is_some());
    // Only the fades make an envelope.
    (t.comps[0].fade_in.len, t.comps[0].fade_out.len) = (0.0, 0.0);
    assert!(t.pieces(None).iter().all(|p| p.outer.is_none()));
}

#[test]
fn a_comp_keeps_its_id_level_and_fades_when_its_takes_move_or_are_trimmed() {
    let mut shaped = track(&[(0.0, 10.0)], &[(2.0, 8.0)]);
    (shaped.comps[0].gain_db, shaped.comps[0].fade_in, shaped.comps[0].fade_out) = (3.0, fade(1.0), fade(2.0));
    let comp = shaped.comps[0].clone();
    // All of it moved: it goes along.
    assert_eq!(moved(&shaped, 4.0, |_| true).comps, [Comp { start: 4.0, end: 14.0, ..comp.clone() }]);
    // One take moved out past its end: the comp reaches to it, a take apart from the rest.
    let one = moved(&shaped, 20.0, |i| i.start == 2.0);
    assert_eq!(one.comps, [Comp { end: 28.0, ..comp.clone() }]);
    // Trimmed short, the fades are shortened to fit.
    let short = after(&shaped, |t| {
        t.lanes[1].items[0].len = 2.5;
        t.lanes[2].items.clear();
    });
    let c = &short.comps[0];
    assert_eq!((c.id, c.end, c.gain_db, c.fade_in.len, c.fade_out.len), (comp.id, 2.5, 3.0, 1.0, 1.5));
    // Every item gone: so is the comp.
    assert_eq!(after(&shaped, |t| t.lanes.iter_mut().for_each(|l| l.items.clear())).comps, []);
}

#[test]
fn two_comps_that_come_to_overlap_merge_and_the_one_that_moved_keeps_its_id_and_level() {
    let mut t = track(&[(0.0, 4.0), (6.0, 10.0)], &[]);
    let (a, b) = (t.comps[0].clone(), t.comps[1].clone());
    (t.comps[0].gain_db, t.comps[0].fade_in, t.comps[0].fade_out) = (-2.0, fade(1.0), fade(0.5));
    (t.comps[1].gain_db, t.comps[1].fade_in, t.comps[1].fade_out) = (5.0, fade(0.25), fade(2.0));
    // The second moved back onto the first: it keeps its id and level; the fade in is the
    // first's, which starts earlier, and the fade out its own.
    let merged = moved(&t, -3.0, |i| i.start == 6.0);
    assert_eq!(merged.comps.len(), 1);
    let c = &merged.comps[0];
    assert_eq!((c.id, c.start, c.end, c.gain_db, c.fade_in.len, c.fade_out.len), (b.id, 0.0, 7.0, 5.0, 1.0, 2.0));
    assert_eq!(c.items.len(), 2);
    // The first trimmed out onto the second: the first wins.
    let grown = after(&t, |t| t.lanes[1].items[0].len = 7.0);
    let c = &grown.comps[0];
    assert_eq!((grown.comps.len(), c.id, c.gain_db, c.fade_out.len), (1, a.id, -2.0, 2.0));
    // Up to it, they only meet: still two.
    assert_eq!(moved(&t, -2.0, |i| i.start == 6.0).comps.len(), 2);
}

#[test]
fn a_take_that_goes_to_the_main_lane_leaves_its_comp_which_goes_with_its_last_take() {
    let t = track(&[(0.0, 10.0)], &[(2.0, 8.0)]);
    let to_main = |t: &Track, lane: usize| {
        after(t, |t| {
            let item = t.lanes[lane].items.remove(0);
            t.lanes[0].items.push(item);
        })
    };
    let one = to_main(&t, 2);
    assert_eq!((one.comps[0].id, one.comps[0].items.len()), (t.comps[0].id, 1));
    assert!(one.comp_with(one.lanes[0].items[0].id).is_none(), "main-lane items are in no comp");
    assert!(to_main(&one, 1).comps.is_empty());
    // Back from the main lane onto a take lane, it joins the comp it lands on.
    let back = after(&one, |t| {
        let item = t.lanes[0].items.remove(0);
        t.lanes[2].items.push(item);
    });
    assert_eq!((back.comps.len(), back.comps[0].items.len()), (1, 2));
}

#[test]
fn baking_a_comp_puts_its_level_in_every_item_and_its_fades_on_the_first_and_last() {
    // As flattening leaves it: what played is on the main lane, and the takes are gone.
    let before = track(&[(0.0, 4.0), (3.0, 10.0)], &[]);
    let mut t = before.clone();
    t.lanes.truncate(1);
    t.lanes[0].items = before.lanes[1].items.clone();
    let comp = Comp { gain_db: -4.0, fade_in: fade(1.0), fade_out: fade(20.0), ..Comp::new(Vec::new(), 0.0, 10.0) };
    let baked = bake(&t, &before, std::slice::from_ref(&comp));
    assert_eq!(baked.len(), 2);
    assert!(baked.iter().all(|i| i.gain_db == -4.0));
    assert_eq!((baked[0].fade_in.len, baked[0].fade_out.len), (1.0, 0.0));
    assert_eq!((baked[1].fade_in.len, baked[1].fade_out.len), (0.0, 7.0), "as far as it fits");
    // An item that was on the main lane already and heard inside the comp played through
    // it, and keeps its level; one that a take was heard over was not, and gets none.
    let mut before = before;
    before.lanes[0].items.push(t.lanes[0].items[0].clone());
    assert_eq!(bake(&t, &before, std::slice::from_ref(&comp)).len(), 2);
    before.comp = vec![CompSeg::new(before.lanes[1].id, 0.0, 4.0)];
    assert_eq!(bake(&t, &before, &[comp]).len(), 1);
}

#[test]
fn the_main_lane_plays_through_a_comp_whose_edge_is_a_rounding_error_from_a_boundary() {
    // A comp from 2 to 8 s at −6 dB, and before it a take played up to a hair short of 2 s:
    // the main lane takes over there, inside the comp for all that can be told.
    let mut t = track(&[(2.0, 8.0)], &[(0.0, 2.0)]);
    assert_eq!(spans(&t), [(0.0, 2.0, 1), (2.0, 8.0, 1)]);
    t.comps[1].gain_db = -6.0;
    t.comp = vec![CompSeg::new(t.lanes[2].id, 1.0, 2.0 - 1e-10)];
    t.lanes[0].items = vec![Item::new(SourceId::new(), 3.0, 4.0, 0.0), Item::new_midi(Clip::default(), 3.0, 4.0)];
    let main = t.lanes[0].id;
    let levels: Vec<f64> = t.pieces(None).iter().filter(|p| p.lane == main).map(|p| p.item.gain_db).collect();
    assert_eq!(levels, [-6.0, -6.0], "the comp's level is on what the main lane plays in it");
    let played = t.played_midi(None, &TempoMap::default());
    assert_eq!(played.pieces.iter().map(|p| p.comp).collect::<Vec<_>>(), [Some(t.comps[1].id)]);
}

#[test]
fn moving_every_item_of_a_comp_moves_its_segments_unchanged_in_shape() {
    // Two comps: the first take with the second from 0 to 10 s, and another from 20 to 30 s.
    let mut before = track(&[(0.0, 10.0), (20.0, 30.0)], &[(2.0, 4.0), (4.0, 8.0), (22.0, 28.0)]);
    let take = before.lanes[2].id;
    before.comp = vec![
        CompSeg { fade: fade(0.1), ..CompSeg::new(take, 2.0, 6.0) },
        CompSeg { end_fade: fade(0.2), ..CompSeg::new(take, 7.0, 8.0) },
        CompSeg::new(take, 23.0, 27.0),
    ];
    let first = before.comps[0].items.clone();
    let shift = |by: f64| {
        let mut after = moved(&before, by, |i| first.contains(&i.id));
        after.comp = fit(&after, Some(&before));
        after.comp
    };
    // Into free time.
    let comp = shift(5.0);
    assert_eq!(comp[0], CompSeg { start: 7.0, end: 11.0, ..before.comp[0] });
    assert_eq!(comp[1], CompSeg { start: 12.0, end: 13.0, ..before.comp[1] });
    assert_eq!(comp[2], before.comp[2]);
    // Right up to the other comp: it meets the segment there and is still whole.
    let comp = shift(10.0);
    assert_eq!(comp.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>(), [(12.0, 16.0), (17.0, 18.0), (23.0, 27.0)]);
    // Onto it: the segment that moved wins where they overlap, and joins what it meets on
    // the same take.
    let comp = shift(16.0);
    assert_eq!(comp.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>(), [(18.0, 22.0), (23.0, 27.0)]);
    assert_eq!(comp[1].fade, before.comp[1].fade, "the moved segment begins it");
    // Only the part over a moved item goes: the take's second item stays behind.
    let mut after = moved(&before, 1.0, |i| i.start == 2.0);
    after.comp = fit(&after, Some(&before));
    assert_eq!(after.comp.iter().map(|s| (s.start, s.end)).take(2).collect::<Vec<_>>(), [(3.0, 6.0), (7.0, 8.0)]);
}

#[test]
fn comps_are_written_only_when_there_are_some_and_their_edits_undo() {
    let mut p = Project::new();
    let root = Parent::Composition(p.compositions[0].id);
    let t = Track::new("Vocal");
    let id = t.id;
    Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track: t }.apply(&mut p).unwrap();
    assert!(!p.to_json().contains("comps"));
    let start = p.clone();
    let comps = vec![Comp { gain_db: 2.0, fade_in: fade(0.5), ..Comp::new(vec![ItemId::new()], 1.0, 3.0) }];
    let undo = Op::SetComps { track: id, comps: comps.clone() }.apply(&mut p).unwrap();
    assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    undo.apply(&mut p).unwrap();
    assert_eq!(p, start);
    let item = ItemId::new();
    let bad = [
        Comp::new(vec![], 3.0, 1.0),
        Comp { fade_in: fade(3.0), ..Comp::new(vec![], 1.0, 3.0) },
        Comp { gain_db: f64::NAN, ..Comp::new(vec![], 1.0, 3.0) },
        Comp::new(vec![item, item], 1.0, 3.0),
    ];
    for comp in bad {
        assert!(Op::SetComps { track: id, comps: vec![comp.clone()] }.apply(&mut p).is_err(), "{comp:?} should be refused");
    }
    let overlapping = vec![Comp::new(vec![], 1.0, 3.0), Comp::new(vec![], 2.0, 4.0)];
    assert!(Op::SetComps { track: id, comps: overlapping }.apply(&mut p).is_err());
    let sharing = vec![Comp::new(vec![item], 1.0, 3.0), Comp::new(vec![item], 3.0, 4.0)];
    assert!(Op::SetComps { track: id, comps: sharing }.apply(&mut p).is_err());
}

#[test]
fn items_of_the_main_lane_are_in_no_comp_and_a_comp_leaves_their_pieces_outside_it_alone() {
    let mut t = track(&[], &[(2.0, 8.0)]);
    let source = SourceId::new();
    // One under the take, one in the gap after it.
    t.lanes[0].items = vec![Item::new(source, 0.0, 10.0, 0.0), Item::new(source, 12.0, 2.0, 0.0)];
    t.comps = settle(&t, None);
    assert_eq!(spans(&t), [(2.0, 8.0, 1)], "only the take");
    let take = t.lanes[2].id;
    t.comp = vec![CompSeg::new(take, 2.0, 8.0)];
    let plain = t.pieces(None);
    (t.comps[0].gain_db, t.comps[0].fade_in) = (-6.0, fade(1.0));
    let shaped = t.pieces(None);
    assert_eq!(shaped.len(), plain.len());
    for (a, b) in plain.iter().zip(&shaped) {
        match b.lane == take {
            true => assert!(b.item.gain_db == a.item.gain_db - 6.0 && b.outer.is_some()),
            false => assert_eq!(b, a, "a main-lane piece is as it was"),
        }
    }
    // Moving the main item does not touch the comp.
    assert_eq!(moved(&t, 1.0, |i| i.start == 12.0).comps, t.comps);
}

/// A track as format 3 wrote it, with two take lanes: items from 0 to 4 s and 6 to 8 s on
/// the first, 1 to 3 s on the second; the stack from 0 to 4 s has a level and fades.
const FORMAT_3_TRACK: &str = r##"{
  "id": "019a7000-0000-7000-8000-000000000010",
  "name": "Vocal",
  "gain_db": 0.0,
  "pan": 0.0,
  "mute": false,
  "solo": false,
  "armed": false,
  "lanes": [
    { "id": "019a7000-0000-7000-8000-000000000011", "name": "Take 1", "items": [] },
    { "id": "019a7000-0000-7000-8000-000000000012", "name": "Take 2", "items": [@A, @C] },
    { "id": "019a7000-0000-7000-8000-000000000013", "name": "Take 3", "items": [@B] }
  ],
  "stack_shapes": [
    {
      "start": 0.0,
      "end": 4.0,
      "gain_db": -3.0,
      "fade_in": { "len": 0.5, "shape": "linear" },
      "fade_out": { "len": 1.0, "shape": "equal_power" }
    }
  ],
  "children": []
}"##;

#[test]
fn a_format_3_document_gets_comps_from_its_overlapping_takes_with_their_old_level_and_fades() {
    let item = |n: u32, start: f64, len: f64| {
        format!(
            r#"{{ "id": "019a7000-0000-7000-8000-00000000002{n}", "start": {start:?}, "len": {len:?},
                "content": {{ "audio": {{ "source": "019a7000-0000-7000-8000-000000000001", "offset": 0.0 }} }},
                "gain_db": 0.0, "fade_in": {{ "len": 0.0, "shape": "linear" }},
                "fade_out": {{ "len": 0.0, "shape": "linear" }}, "mute": false, "timebase": "absolute" }}"#
        )
    };
    let track =
        FORMAT_3_TRACK.replace("@A", &item(1, 0.0, 4.0)).replace("@C", &item(3, 6.0, 2.0)).replace("@B", &item(2, 1.0, 2.0));
    let text = format!(
        r#"{{ "format": 3, "record_rate": null,
            "sources": [{{ "id": "019a7000-0000-7000-8000-000000000001", "path": "a.wav", "hash": "h", "rate": 48000, "channels": 1, "frames": 480000 }}],
            "compositions": [{{ "id": "019a7000-0000-7000-8000-000000000002", "name": "Main",
                "tempo": {}, "tracks": [{track}] }}] }}"#,
        serde_json::to_string(&TempoMap::default()).unwrap()
    );
    let (p, from) = Project::from_json_reporting(&text).unwrap();
    assert_eq!(from, Some(3));
    let t = &p.compositions[0].tracks[0];
    assert_eq!(spans(t), [(0.0, 4.0, 2), (6.0, 8.0, 1)]);
    let c = &t.comps[0];
    assert_eq!((c.gain_db, c.fade_in, c.fade_out.len), (-3.0, fade(0.5), 1.0));
    assert_eq!((t.comps[1].gain_db, t.comps[1].fade_in.len), (0.0, 0.0));
    assert!(!p.to_json().contains("stack_shapes"));
    assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
}

#[test]
fn what_the_main_lane_plays_inside_a_comp_goes_through_its_level_and_fades() {
    let mut t = track(&[], &[(2.0, 8.0)]);
    t.lanes[0].items = vec![Item::new(SourceId::new(), 0.0, 10.0, 0.0)];
    t.comps = settle(&t, None);
    let (main, take) = (t.lanes[0].id, t.lanes[2].id);
    (t.comps[0].gain_db, t.comps[0].fade_out) = (-6.0, fade(3.0));
    // The main lane is heard before the comp, in the middle of it, and after it.
    t.comp = vec![CompSeg::new(take, 2.0, 4.0), CompSeg::new(take, 6.0, 8.0)];
    let mains = |t: &Track| t.pieces(None).into_iter().filter(|p| p.lane == main).collect::<Vec<_>>();
    let heard = mains(&t);
    assert_eq!(heard.len(), 3);
    assert!(heard[0].item.gain_db == 0.0 && heard[0].outer.is_none(), "before the comp it is as it was");
    assert!(heard[2].item.gain_db == 0.0 && heard[2].outer.is_none(), "and after it");
    let outer = heard[1].outer.expect("the comp's fades are over the main lane too");
    assert_eq!((heard[1].item.gain_db, outer.start, outer.end), (-6.0, 2.0, 8.0));
    assert!((outer.level(5.75) - 0.75).abs() < 1e-9);

    // Heard from the middle of the comp to past its end, the main lane is cut at the end
    // of the comp without a fade: only the part inside goes through it.
    t.comp = vec![CompSeg::new(take, 2.0, 4.0)];
    let heard = mains(&t);
    assert_eq!(heard.len(), 3);
    let (inside, past) = (&heard[1].item, &heard[2].item);
    assert!((inside.end() - 8.0).abs() < 1e-9 && inside.gain_db == -6.0 && heard[1].outer.is_some());
    assert_eq!((inside.fade_out.len, past.start, past.end(), past.fade_in.len, past.gain_db), (0.0, 8.0, 10.0, 0.0, 0.0));
    assert!(heard[2].outer.is_none());
    assert_eq!(past.offset(), Some(8.0), "the audio stays where it is");
}
