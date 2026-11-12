//! Stacks: what the top row of a track with takes works on as one item, with a level and
//! fades of its own, and the comp riding along when its items move.

use moody_model::comp::{bake, carry_shapes, fit};
use moody_model::*;

fn fade(len: f64) -> Fade {
    Fade { len, shape: FadeShape::Linear }
}

/// A track whose main lane is empty and whose two take lanes hold `first` and `take`,
/// items as (start, end), all showing one source from where they start.
fn track(first: &[(f64, f64)], take: &[(f64, f64)]) -> Track {
    let source = SourceId::new();
    let mut track = Track::new("Vocal");
    let item = |(start, end): &(f64, f64)| Item::new(source, *start, end - start, *start);
    for (name, items) in [("Take 2", first), ("Take 3", take)] {
        let mut lane = Lane::new(name);
        lane.items = items.iter().map(item).collect();
        track.lanes.push(lane);
    }
    track
}

fn spans(track: &Track) -> Vec<(f64, f64, usize)> {
    let stacks = track.stacks();
    stacks.iter().map(|s| (s.start, s.end, s.items.len())).collect()
}

fn moved(track: &Track, by: f64, which: impl Fn(&Item) -> bool) -> Track {
    let mut out = track.clone();
    for item in out.lanes.iter_mut().flat_map(|l| l.items.iter_mut()).filter(|i| which(i)) {
        item.start += by;
    }
    out
}

#[test]
fn items_that_overlap_on_any_lane_are_one_stack_and_items_that_only_meet_are_not() {
    let t = track(&[(0.0, 10.0), (12.0, 14.0), (14.0, 15.0)], &[(2.0, 8.0)]);
    assert_eq!(spans(&t), [(0.0, 10.0, 2), (12.0, 14.0, 1), (14.0, 15.0, 1)]);
    // A take reaching past the main item takes the stack out with it, onto what it overlaps.
    let t = track(&[(0.0, 10.0), (12.0, 14.0)], &[(8.0, 13.0)]);
    assert_eq!(spans(&t), [(0.0, 14.0, 3)]);
    // Cut through every lane at one time, it is two.
    let t = track(&[(0.0, 5.0), (5.0, 10.0)], &[(2.0, 5.0), (5.0, 8.0)]);
    assert_eq!(spans(&t), [(0.0, 5.0, 2), (5.0, 10.0, 2)]);
    assert_eq!(t.stack_at(5.0).map(|s| s.start), Some(5.0), "where two meet, the later");
    assert_eq!(t.stack_at(11.0), None);
}

#[test]
fn a_stack_level_and_its_fades_are_in_every_piece_it_plays_and_in_an_audition() {
    let mut t = track(&[(0.0, 10.0)], &[(2.0, 8.0)]);
    let (first, take) = (t.lanes[1].id, t.lanes[2].id);
    t.comp = vec![CompSeg::new(first, 0.0, 2.0), CompSeg::new(take, 2.0, 8.0), CompSeg::new(first, 8.0, 10.0)];
    let plain = t.pieces(None);
    t.stack_shapes = vec![StackShape { gain_db: -6.0, fade_in: fade(1.0), fade_out: fade(3.0), ..StackShape::plain(0.0, 10.0) }];
    let shaped = t.pieces(None);
    assert_eq!(shaped.len(), plain.len());
    for (a, b) in plain.iter().zip(&shaped) {
        assert_eq!(b.item.gain_db, a.item.gain_db - 6.0);
        let outer = b.outer.expect("the stack's fades are laid over every piece");
        assert_eq!((outer.start, outer.end), (0.0, 10.0));
    }
    // The fade out runs from 7 s, across the comp boundary at 8 s.
    let outer = shaped[0].outer.unwrap();
    assert!((outer.level(0.5) - 0.5).abs() < 1e-9 && outer.level(5.0) == 1.0 && (outer.level(8.5) - 0.5).abs() < 1e-9);
    let alone = t.pieces(Some(take));
    assert_eq!((alone.len(), alone[0].item.gain_db), (1, -6.0));
    assert!(alone[0].outer.is_some());
    // Only the fades make an envelope.
    t.stack_shapes[0].fade_in.len = 0.0;
    t.stack_shapes[0].fade_out.len = 0.0;
    assert!(t.pieces(None).iter().all(|p| p.outer.is_none()));
}

#[test]
fn a_shape_follows_its_stack_splits_with_it_and_runs_together_with_its_neighbour() {
    let before = track(&[(0.0, 10.0)], &[(2.0, 8.0)]);
    let mut shaped = before.clone();
    let shape = StackShape { gain_db: 3.0, fade_in: fade(1.0), fade_out: fade(2.0), ..StackShape::plain(0.0, 10.0) };
    shaped.stack_shapes = vec![shape];
    // Moved: it goes along.
    let mut after = moved(&shaped, 4.0, |_| true);
    assert_eq!(carry_shapes(&after, &shaped), [StackShape { start: 4.0, end: 14.0, ..shape }]);
    // Split through every lane at 5 s: both keep the level, the fades stay at the ends.
    after = shaped.clone();
    for lane in &mut after.lanes[1..] {
        let (left, right) = lane.items[0].split_at(5.0);
        lane.items = vec![left, right];
    }
    let carried = carry_shapes(&after, &shaped);
    assert_eq!(carried.len(), 2);
    assert_eq!((carried[0].start, carried[0].end, carried[0].gain_db), (0.0, 5.0, 3.0));
    assert_eq!((carried[0].fade_in.len, carried[0].fade_out.len), (1.0, 0.0));
    assert_eq!((carried[1].start, carried[1].end, carried[1].gain_db), (5.0, 10.0, 3.0));
    assert_eq!((carried[1].fade_in.len, carried[1].fade_out.len), (0.0, 2.0));
    // Run together again: the level and fade in of the left, the fade out of the right.
    let mut split = after.clone();
    split.stack_shapes =
        vec![StackShape { gain_db: -2.0, ..carried[0] }, StackShape { gain_db: 5.0, fade_out: fade(0.5), ..carried[1] }];
    let mut joined = split.clone();
    joined.lanes[1].items[1].start -= 1.0;
    joined.lanes[1].items[1].len += 1.0;
    let carried = carry_shapes(&joined, &split);
    assert_eq!(carried.len(), 1);
    assert_eq!((carried[0].start, carried[0].end, carried[0].gain_db), (0.0, 10.0, -2.0));
    assert_eq!((carried[0].fade_in.len, carried[0].fade_out.len), (1.0, 0.5));
    // Every item gone: so is the shape. Fades longer than what is left are shortened.
    let mut empty = shaped.clone();
    empty.lanes.iter_mut().for_each(|l| l.items.clear());
    assert_eq!(carry_shapes(&empty, &shaped), []);
    let mut short = shaped.clone();
    short.lanes[1].items[0].len = 2.5;
    short.lanes[2].items.clear();
    let carried = carry_shapes(&short, &shaped);
    assert_eq!((carried[0].end, carried[0].fade_in.len, carried[0].fade_out.len), (2.5, 1.0, 1.5));
}

#[test]
fn baking_a_shape_puts_its_level_in_every_item_and_its_fades_on_the_first_and_last() {
    // As flattening leaves it: what played is on the main lane, and the takes are gone.
    let before = track(&[(0.0, 4.0), (3.0, 10.0)], &[]);
    let mut t = before.clone();
    t.lanes.truncate(1);
    t.lanes[0].items = before.lanes[1].items.clone();
    let shape = StackShape { gain_db: -4.0, fade_in: fade(1.0), fade_out: fade(20.0), ..StackShape::plain(0.0, 10.0) };
    let baked = bake(&t, &before, &[shape]);
    assert_eq!(baked.len(), 2);
    assert!(baked.iter().all(|i| i.gain_db == -4.0));
    assert_eq!((baked[0].fade_in.len, baked[0].fade_out.len), (1.0, 0.0));
    assert_eq!((baked[1].fade_in.len, baked[1].fade_out.len), (0.0, 7.0), "as far as it fits");
    // An item that was on the main lane already had no shape, and gets none.
    let mut before = before;
    before.lanes[0].items.push(t.lanes[0].items[0].clone());
    assert_eq!(bake(&t, &before, &[shape]).len(), 1);
}

#[test]
fn moving_every_item_of_a_stack_moves_its_comp_unchanged_in_shape() {
    // Two stacks: the first take with the second from 0 to 10 s, and another from 20 to 30 s.
    let mut before = track(&[(0.0, 10.0), (20.0, 30.0)], &[(2.0, 4.0), (4.0, 8.0), (22.0, 28.0)]);
    let take = before.lanes[2].id;
    before.comp = vec![
        CompSeg { fade: fade(0.1), ..CompSeg::new(take, 2.0, 6.0) },
        CompSeg { end_fade: fade(0.2), ..CompSeg::new(take, 7.0, 8.0) },
        CompSeg::new(take, 23.0, 27.0),
    ];
    let first = before.stacks()[0].items.clone();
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
    // Right up to the other stack: it meets the comp there and is still whole.
    let comp = shift(10.0);
    assert_eq!(comp.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>(), [(12.0, 16.0), (17.0, 18.0), (23.0, 27.0)]);
    // Onto it: the comp that moved wins where they overlap, and joins what it meets on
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
fn stack_shapes_are_written_only_when_there_are_some_and_their_edits_undo() {
    let mut p = Project::new();
    let root = Parent::Composition(p.compositions[0].id);
    let t = Track::new("Vocal");
    let id = t.id;
    Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track: t }.apply(&mut p).unwrap();
    assert!(!p.to_json().contains("stack_shapes"));
    let start = p.clone();
    let shapes = vec![StackShape { gain_db: 2.0, fade_in: fade(0.5), ..StackShape::plain(1.0, 3.0) }];
    let undo = Op::SetStackShapes { track: id, shapes: shapes.clone() }.apply(&mut p).unwrap();
    assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    undo.apply(&mut p).unwrap();
    assert_eq!(p, start);
    let bad = [
        StackShape::plain(3.0, 1.0),
        StackShape { fade_in: fade(3.0), ..StackShape::plain(1.0, 3.0) },
        StackShape { gain_db: f64::NAN, ..StackShape::plain(1.0, 3.0) },
    ];
    for shape in bad {
        assert!(Op::SetStackShapes { track: id, shapes: vec![shape] }.apply(&mut p).is_err(), "{shape:?} should be refused");
    }
    let overlapping = vec![StackShape::plain(1.0, 3.0), StackShape::plain(2.0, 4.0)];
    assert!(Op::SetStackShapes { track: id, shapes: overlapping }.apply(&mut p).is_err());
}

#[test]
fn items_of_the_main_lane_are_in_no_stack_and_a_stack_shape_leaves_their_pieces_alone() {
    let mut t = track(&[], &[(2.0, 8.0)]);
    let source = SourceId::new();
    // One under the take, one in the gap after it.
    t.lanes[0].items = vec![Item::new(source, 0.0, 10.0, 0.0), Item::new(source, 12.0, 2.0, 0.0)];
    assert_eq!(spans(&t), [(2.0, 8.0, 1)], "only the take");
    assert_eq!(t.stack_at(13.0), None);
    let take = t.lanes[2].id;
    t.comp = vec![CompSeg::new(take, 2.0, 8.0)];
    let plain = t.pieces(None);
    t.stack_shapes = vec![StackShape { gain_db: -6.0, fade_in: fade(1.0), ..StackShape::plain(2.0, 8.0) }];
    let shaped = t.pieces(None);
    assert_eq!(shaped.len(), plain.len());
    for (a, b) in plain.iter().zip(&shaped) {
        match b.lane == take {
            true => assert!(b.item.gain_db == a.item.gain_db - 6.0 && b.outer.is_some()),
            false => assert_eq!(b, a, "a main-lane piece is as it was"),
        }
    }
    // Moving the main item does not carry the shape, or count as moving the stack.
    let moved = moved(&t, 1.0, |i| i.start == 12.0);
    assert_eq!(carry_shapes(&moved, &t), t.stack_shapes);
}
