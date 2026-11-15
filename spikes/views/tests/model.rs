//! What the model promises, without the window: where a recording lands when it crosses the
//! edges of what is there; that a comp is a view (its edge reveals, pushes, and two views
//! glue back into one); a comp is an item; choosing there and back; what a choice leaves
//! alone; and that no sequence of operations breaks an invariant.

use moody_views_spike::audio::{Bank, VOCALS, render};
use moody_views_spike::demo::{self, bar};
use moody_views_spike::model::*;
use std::f32::consts::FRAC_1_SQRT_2;
use std::sync::{Arc, OnceLock};

const GUITAR: usize = 0;
const VOCAL: usize = 1;

fn bank() -> Arc<Bank> {
    static BANK: OnceLock<Arc<Bank>> = OnceLock::new();
    BANK.get_or_init(|| Arc::new(Bank::synthetic(52.0))).clone()
}

/// What spans play at `t`: the sources and the source times, for comparing.
fn heard_in(spans: &[Span], t: f64) -> Vec<(usize, i64)> {
    let mut found: Vec<(usize, i64)> = spans
        .iter()
        .filter(|s| s.out_start <= t && s.out_end > t)
        .map(|s| (s.source, (s.src_at(t) * 1e6).round() as i64))
        .collect();
    found.sort();
    found
}

fn heard(tr: &Track, t: f64) -> Vec<(usize, i64)> {
    heard_in(&tr.played(), t)
}

/// The id of the first comp of a track.
fn comp_id(p: &Project, track: usize) -> Id {
    let mut comps: Vec<&Item> = p.tracks[track].items.iter().filter(|i| i.comp.is_some()).collect();
    comps.sort_by(|a, b| a.start.total_cmp(&b.start));
    comps[0].id
}

/// The comp of a session's track.
fn comp(p: &mut Project, track: usize) -> (&mut Comp, &mut Id) {
    let id = comp_id(p, track);
    p.comp(track, id).unwrap()
}

/// What is on a track, in order: a plain item by its name, a comp as its takes in
/// brackets, each from bar to bar.
fn row(p: &Project, track: usize) -> Vec<(String, f64, f64)> {
    let mut items: Vec<&Item> = p.tracks[track].items.iter().collect();
    items.sort_by(|a, b| a.start.total_cmp(&b.start));
    let said = |i: &Item| match &i.comp {
        Some(c) => format!("[{}]", c.lanes.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(" ")),
        None => i.name.clone(),
    };
    let round = |t: f64| (t / bar(1.0) * 1000.0).round() / 1000.0;
    items.iter().map(|i| (said(i), round(i.start), round(i.end()))).collect()
}

fn on(list: &[(&str, f64, f64)]) -> Vec<(String, f64, f64)> {
    list.iter().map(|(n, a, b)| (n.to_string(), *a, *b)).collect()
}

/// An empty session with recordings on the vocal track, from bar to bar.
fn sung(takes: &[(f64, f64)]) -> Project {
    let mut p = demo::empty(&bank());
    for (from, to) in takes {
        demo::record(&mut p, VOCAL, *from, *to);
    }
    assert_eq!(p.check(), Ok(()));
    p
}

/// The source the vocal's take `n` (from 1) was cut from, heard at bar `b` where it was sung.
fn take(n: usize, b: f64) -> Vec<(usize, i64)> {
    vec![(VOCALS.0 + n - 1, (bar(b) * 1e6).round() as i64)]
}

fn item_at(p: &Project, track: usize, b: f64) -> &Item {
    p.tracks[track].items.iter().find(|i| i.start <= bar(b) && i.end() > bar(b)).unwrap()
}

// ---- where a recording lands ----------------------------------------------------------------

#[test]
fn a_recording_inside_a_plain_item_makes_the_whole_item_a_comp_and_covers_part_of_it() {
    let p = sung(&[(1.0, 9.0), (3.0, 5.0)]);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 2]", 1.0, 9.0)]));
    let tr = &p.tracks[VOCAL];
    assert_eq!((heard(tr, bar(2.0)), heard(tr, bar(4.0)), heard(tr, bar(6.0))), (take(1, 2.0), take(2, 4.0), take(1, 6.0)));
    let punch = &tr.items[0].comp.as_ref().unwrap().lanes[1].items[0];
    assert_eq!((punch.start, punch.end(), punch.lo, punch.hi), (bar(3.0), bar(5.0), bar(3.0) - HANDLE, bar(5.0) + HANDLE));
}

#[test]
fn a_recording_that_runs_on_past_an_item_is_cut_at_its_edge_and_goes_on_as_a_plain_item_beside_it() {
    let p = sung(&[(1.0, 9.0), (5.0, 11.0)]);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 2]", 1.0, 9.0), ("Take 2", 9.0, 11.0)]), "the comp did not grow");
    let tr = &p.tracks[VOCAL];
    for b in [6.0, 8.9, 9.1, 10.5] {
        assert_eq!(heard(tr, bar(b)), take(2, b), "one recording, heard through the cut at bar {b}");
    }
    // Both parts are views on all of the recording.
    let inside = &item_at(&p, VOCAL, 6.0).comp.as_ref().unwrap().lanes[1].items[0];
    let beside = item_at(&p, VOCAL, 10.0);
    assert_eq!((inside.source, inside.lo, inside.hi), (beside.source, beside.lo, beside.hi));
    assert_eq!((beside.lo, beside.hi), (bar(5.0) - HANDLE, bar(11.0) + HANDLE));
}

#[test]
fn a_recording_that_starts_before_an_item_is_cut_at_its_start_the_same_way() {
    let p = sung(&[(3.0, 9.0), (1.0, 5.0)]);
    assert_eq!(row(&p, VOCAL), on(&[("Take 2", 1.0, 3.0), ("[Take 1 Take 2]", 3.0, 9.0)]));
    let tr = &p.tracks[VOCAL];
    assert_eq!((heard(tr, bar(2.0)), heard(tr, bar(4.0)), heard(tr, bar(6.0))), (take(2, 2.0), take(2, 4.0), take(1, 6.0)));
}

#[test]
fn a_plain_item_after_the_edge_becomes_a_comp_and_a_comp_after_it_gets_the_take() {
    // Two plain items side by side, and a recording across where they meet.
    let mut p = sung(&[(1.0, 5.0), (5.0, 9.0)]);
    assert_eq!(row(&p, VOCAL), on(&[("Take 1", 1.0, 5.0), ("Take 2", 5.0, 9.0)]));
    demo::record(&mut p, VOCAL, 3.0, 7.0);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 3]", 1.0, 5.0), ("[Take 2 Take 3]", 5.0, 9.0)]), "the take is in two comps");
    // And again, across two comps: each gets it.
    demo::record(&mut p, VOCAL, 2.0, 8.0);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 3 Take 4]", 1.0, 5.0), ("[Take 2 Take 3 Take 4]", 5.0, 9.0)]));
    let tr = &p.tracks[VOCAL];
    let heard_at: Vec<_> = [1.5, 2.5, 4.9, 5.1, 7.5, 8.5].iter().map(|b| heard(tr, bar(*b))).collect();
    assert_eq!(heard_at, [take(1, 1.5), take(4, 2.5), take(4, 4.9), take(4, 5.1), take(4, 7.5), take(2, 8.5)]);
    // The take's piece in the first comp ends at the comp's edge and knows the rest is there.
    let third = &item_at(&p, VOCAL, 2.0).comp.as_ref().unwrap().lanes[1].items;
    assert_eq!(third.len(), 1);
    assert_eq!((third[0].start, third[0].end(), third[0].active, third[0].hi), (bar(3.0), bar(5.0), false, bar(7.0) + HANDLE));
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn a_long_recording_across_several_items_lands_in_each_and_fills_the_gaps_with_items_of_its_own() {
    // A comp, a gap, a plain item, a gap, a comp; and one recording over all of it.
    let mut p = sung(&[(1.0, 3.0), (2.0, 3.0), (5.0, 7.0), (9.0, 11.0), (9.0, 10.0)]);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 2]", 1.0, 3.0), ("Take 3", 5.0, 7.0), ("[Take 4 Take 5]", 9.0, 11.0)]));
    let made = demo::record(&mut p, VOCAL, 0.5, 12.0);
    assert_eq!(made.len(), 7);
    assert_eq!(
        row(&p, VOCAL),
        on(&[
            ("Take 6", 0.5, 1.0),
            ("[Take 1 Take 2 Take 6]", 1.0, 3.0),
            ("Take 6", 3.0, 5.0),
            ("[Take 3 Take 6]", 5.0, 7.0),
            ("Take 6", 7.0, 9.0),
            ("[Take 4 Take 5 Take 6]", 9.0, 11.0),
            ("Take 6", 11.0, 12.0),
        ]),
        "one name everywhere it shows"
    );
    for n in 0..110 {
        let b = 0.55 + n as f64 * 0.104;
        assert_eq!(heard(&p.tracks[VOCAL], bar(b)), take(6, b), "the new recording is heard from end to end, at bar {b}");
    }
    let items = &p.tracks[VOCAL].items;
    assert!(items.iter().all(|a| items.iter().all(|b| a.id == b.id || a.end() <= b.start + NEAR || b.end() <= a.start + NEAR)));
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn a_few_milliseconds_past_an_edge_are_not_an_item() {
    let mut p = sung(&[(1.0, 9.0)]);
    let (tr, next) = p.tr(VOCAL);
    tr.record(bar(5.0), bar(9.0) + 0.02, VOCALS.0 + 1, 52.0, next);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 2]", 1.0, 9.0)]));
    // It is still in the recording: the take can be trimmed out to it.
    let piece = &p.tracks[VOCAL].items[0].comp.as_ref().unwrap().lanes[1].items[0];
    assert_eq!(piece.hi, bar(9.0) + 0.02 + HANDLE);
}

#[test]
fn a_comp_that_was_moved_takes_its_views_along_and_a_recording_where_it_was_knows_nothing_of_it() {
    let mut p = sung(&[(1.0, 5.0), (3.0, 7.0)]);
    let id = comp_id(&p, VOCAL);
    p.tracks[VOCAL].item_mut(id).unwrap().move_to(bar(9.0));
    let tr = &p.tracks[VOCAL];
    assert_eq!((heard(tr, bar(12.0)), heard(tr, bar(6.0))), (take(2, 4.0), take(2, 6.0)), "one recording at two times");
    demo::record(&mut p, VOCAL, 1.0, 5.0);
    assert_eq!(row(&p, VOCAL), on(&[("Take 3", 1.0, 5.0), ("Take 2", 5.0, 7.0), ("[Take 1 Take 2]", 9.0, 13.0)]));
}

/// Two takes side by side, the second moved half a bar earlier: they crossfade from bar 4.5 to 5.
fn crossfaded() -> Project {
    let mut p = sung(&[(1.0, 5.0), (5.0, 9.0)]);
    p.tracks[VOCAL].items[1].move_to(bar(4.5));
    assert_eq!(heard(&p.tracks[VOCAL], bar(4.75)).len(), 2, "both are heard in the crossfade");
    p
}

#[test]
fn a_recording_that_ends_in_a_crossfade_is_not_for_the_item_that_fades_in_there() {
    let mut p = crossfaded();
    let second = p.tracks[VOCAL].items[1].clone();
    demo::record(&mut p, VOCAL, 3.0, 4.75);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 3]", 1.0, 5.0), ("Take 2", 4.5, 8.5)]));
    assert_eq!(p.tracks[VOCAL].item(second.id), Some(&second), "untouched");
    let tr = &p.tracks[VOCAL];
    assert_eq!(heard(tr, bar(4.0)), take(3, 4.0));
    assert_eq!(heard(tr, bar(4.6)), [take(2, 5.1), take(3, 4.6)].concat(), "the new take fades out as the first one did");
}

#[test]
fn a_recording_that_starts_in_a_crossfade_is_not_for_the_item_that_fades_out_there() {
    let mut p = crossfaded();
    let first = p.tracks[VOCAL].items[0].clone();
    demo::record(&mut p, VOCAL, 4.75, 7.0);
    assert_eq!(row(&p, VOCAL), on(&[("Take 1", 1.0, 5.0), ("[Take 2 Take 3]", 4.5, 8.5)]));
    assert_eq!(p.tracks[VOCAL].item(first.id), Some(&first), "untouched");
    let tr = &p.tracks[VOCAL];
    assert_eq!(heard(tr, bar(4.9)), [take(1, 4.9), take(3, 4.9)].concat());
    assert_eq!((heard(tr, bar(6.0)), heard(tr, bar(8.0))), (take(3, 6.0), take(2, 8.5)));
    // And one that neither leaves it: the item that fades in.
    let mut p = crossfaded();
    demo::record(&mut p, VOCAL, 4.6, 4.9);
    assert_eq!(row(&p, VOCAL), on(&[("Take 1", 1.0, 5.0), ("[Take 2 Take 3]", 4.5, 8.5)]));
}

#[test]
fn a_recording_that_passes_through_a_crossfade_lands_in_both_items_and_crossfades_with_itself_there() {
    let mut p = crossfaded();
    demo::record(&mut p, VOCAL, 3.0, 7.0);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 3]", 1.0, 5.0), ("[Take 2 Take 3]", 4.5, 8.5)]), "the items lie as they lay");
    let tr = &p.tracks[VOCAL];
    let ends = |b: f64| {
        let take = &item_at(&p, VOCAL, b).comp.as_ref().unwrap().lanes[1].items[0];
        (take.start, take.end())
    };
    assert_eq!((ends(2.0), ends(8.0)), ((bar(3.0), bar(5.0)), (bar(4.5), bar(7.0))), "each view covers the crossfade");
    assert_eq!(
        (heard(tr, bar(2.0)), heard(tr, bar(4.0)), heard(tr, bar(6.0)), heard(tr, bar(8.0))),
        (take(1, 2.0), take(3, 4.0), take(3, 6.0), take(2, 8.5))
    );
    // In the crossfade the take is heard twice at the same place, at equal power: as itself.
    let spans: Vec<Span> = tr.played().into_iter().filter(|s| s.out_start <= bar(4.75) && s.out_end > bar(4.75)).collect();
    assert_eq!(heard(tr, bar(4.75)), [take(3, 4.75), take(3, 4.75)].concat());
    let power: f32 = spans.iter().map(|s| s.amp(bar(4.75)).powi(2)).sum();
    assert!((power - 1.0).abs() < 1e-4, "{power}");
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn a_comps_edge_dragged_over_its_neighbour_crossfades_with_it_as_plain_items_do() {
    let mut p = sung(&[(1.0, 9.0), (5.0, 13.0), (9.0, 13.0)]);
    let a = item_at(&p, VOCAL, 2.0).id;
    p.tracks[VOCAL].trim(a, false, bar(10.0), false);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 2]", 1.0, 10.0), ("[Take 2 Take 3]", 9.0, 13.0)]));
    let tr = &p.tracks[VOCAL];
    assert_eq!(heard(tr, bar(9.5)), [take(2, 9.5), take(3, 9.5)].concat(), "the one comp's take 2 into the other's take 3");
    let power: f32 =
        tr.played().iter().filter(|s| s.out_start <= bar(9.5) && s.out_end > bar(9.5)).map(|s| s.amp(bar(9.5)).powi(2)).sum();
    assert!((power - 1.0).abs() < 1e-4, "{power}");
}

// ---- a comp is a view -----------------------------------------------------------------------

#[test]
fn beyond_a_comps_edges_every_take_knows_what_its_recording_holds_there() {
    let p = sung(&[(1.0, 9.0), (5.0, 11.0)]);
    let it = item_at(&p, VOCAL, 6.0);
    let lanes = &it.comp.as_ref().unwrap().lanes;
    let ghosts = |k: usize| lanes[k].ghosts().iter().map(|g| (g.start, g.end())).collect::<Vec<_>>();
    assert_eq!(ghosts(0), [(bar(1.0) - HANDLE, bar(1.0)), (bar(9.0), bar(9.0) + HANDLE)], "take 1: its handles and no more");
    assert_eq!(ghosts(1), [(bar(5.0) - HANDLE, bar(5.0)), (bar(9.0), bar(11.0) + HANDLE)], "take 2 runs on for two bars");
    assert_eq!((it.lo, it.hi), (bar(1.0) - HANDLE, bar(11.0) + HANDLE), "the comp's edges can go as far as its takes do");
}

#[test]
fn a_comps_edge_dragged_outward_reveals_more_of_every_take_that_lay_at_the_edge() {
    let mut p = sung(&[(1.0, 9.0), (5.0, 11.0)]);
    let (id, stray) = (comp_id(&p, VOCAL), item_at(&p, VOCAL, 10.0).id);
    let tr = &mut p.tracks[VOCAL];
    tr.delete(&[stray]);
    tr.trim(id, false, bar(11.0), true);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 2]", 1.0, 11.0)]));
    let tr = &mut p.tracks[VOCAL];
    assert_eq!(heard(tr, bar(10.0)), take(2, 10.0), "what played at the edge plays on in what is revealed");
    let lanes = &tr.comp(id).unwrap().lanes;
    let ends: Vec<(f64, bool)> = lanes
        .iter()
        .map(|l| l.items.iter().map(|i| (i.end(), i.active)).fold((0.0, false), |a, b| if b.0 > a.0 { b } else { a }))
        .collect();
    assert_eq!(ends, [(bar(9.0) + HANDLE, false), (bar(11.0), true)], "take 1 came as far as it was recorded, silent as it was");
    // No further than the recordings reach.
    tr.trim(id, false, bar(14.0), true);
    assert_eq!(tr.item(id).unwrap().end(), bar(11.0) + HANDLE);
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn an_edge_dragged_outward_pushes_the_neighbours_edge_so_one_grows_as_the_other_shrinks() {
    let mut p = sung(&[(1.0, 9.0), (5.0, 13.0), (9.0, 13.0)]);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 2]", 1.0, 9.0), ("[Take 2 Take 3]", 9.0, 13.0)]));
    let (a, b) = (item_at(&p, VOCAL, 2.0).id, item_at(&p, VOCAL, 10.0).id);
    let inside = p.tracks[VOCAL].comp(b).unwrap().clone();
    let tr = &mut p.tracks[VOCAL];
    tr.trim(a, false, bar(11.0), true);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 2]", 1.0, 11.0), ("[Take 2 Take 3]", 11.0, 13.0)]));
    let tr = &mut p.tracks[VOCAL];
    assert_eq!((heard(tr, bar(10.0)), heard(tr, bar(12.0))), (take(2, 10.0), take(3, 12.0)), "the first comp has no take 3");
    assert_eq!(tr.comp(b).unwrap(), &inside, "the comp that shrank lost nothing: its edge moved over its takes");
    // A comp is never pushed away altogether.
    tr.trim(a, false, bar(20.0), true);
    assert!((tr.item(b).unwrap().len - MIN_LEN).abs() < NEAR && tr.item(a).unwrap().end() == tr.item(b).unwrap().start);
    // Inward an edge leaves a gap, and the other comp's edge brings back what it had.
    tr.trim(a, false, bar(9.0), true);
    assert!(heard(tr, bar(10.0)).is_empty());
    tr.trim(b, true, bar(9.0), true);
    assert_eq!(tr.comp(b).unwrap(), &inside);
    assert_eq!((heard(tr, bar(8.0)), heard(tr, bar(10.0))), (take(2, 8.0), take(3, 10.0)));
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn a_plain_neighbour_pushed_over_all_its_length_is_gone() {
    let mut p = sung(&[(1.0, 9.0), (5.0, 11.0)]);
    let id = comp_id(&p, VOCAL);
    p.tracks[VOCAL].trim(id, false, bar(10.0), true);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 2]", 1.0, 10.0), ("Take 2", 10.0, 11.0)]));
    assert_eq!(heard(&p.tracks[VOCAL], bar(10.5)), take(2, 10.5));
    p.tracks[VOCAL].trim(id, false, bar(11.0), true);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 2]", 1.0, 11.0)]));
    assert_eq!(heard(&p.tracks[VOCAL], bar(10.5)), take(2, 10.5), "and nothing that was heard changed");
}

#[test]
fn a_comp_trimmed_in_and_out_again_is_what_it_was() {
    let mut p = demo::session(&bank());
    let before = p.tracks[GUITAR].clone();
    let id = before.items[0].id;
    p.tracks[GUITAR].trim(id, false, bar(12.0), true);
    assert_eq!(p.tracks[GUITAR].comp(id), before.comp(id), "the takes are cut off, not changed");
    p.tracks[GUITAR].trim(id, false, bar(17.0), true);
    assert!(p.tracks[GUITAR] == before);
}

#[test]
fn a_split_comp_is_two_views_of_the_same_takes_and_glue_makes_them_one_again() {
    let mut p = demo::session(&bank());
    let before = p.tracks[GUITAR].clone();
    let id = before.items[0].id;
    let sorted = |c: &Comp| -> Vec<Vec<(f64, f64, bool)>> {
        shape(c).into_iter().map(|mut l| (l.sort_by(|a, b| a.0.total_cmp(&b.0)), l).1).collect()
    };
    for at in [9.0, 3.0, 6.0] {
        let (tr, next) = p.tr(GUITAR);
        tr.split(id, bar(at), next);
        assert_eq!(tr.items.len(), 2);
        let ids: Vec<Id> = tr.items.iter().map(|i| i.id).collect();
        assert!(tr.glue(&ids, next));
        assert_eq!(tr.items.len(), 1, "split at bar {at}");
        let names: Vec<&str> = tr.items[0].comp.as_ref().unwrap().lanes.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names.len(), 4, "every take is one lane again: {names:?}");
        let mut lanes = sorted(tr.items[0].comp.as_ref().unwrap());
        lanes.sort_by(|a, b| a[0].0.total_cmp(&b[0].0).then(a.len().cmp(&b.len())));
        let mut was = sorted(before.items[0].comp.as_ref().unwrap());
        was.sort_by(|a, b| a[0].0.total_cmp(&b[0].0).then(a.len().cmp(&b.len())));
        assert_eq!(lanes, was, "split at bar {at}: the pieces are what they were");
        assert_eq!(tr.played().len(), before.played().len());
        for n in 0..330 {
            let t = 1.03 + n as f64 * 0.1;
            assert_eq!(heard(tr, t), heard(&before, t), "at {t}");
        }
        // The comp has a new id when its left half was a plain item.
        let now = tr.items[0].id;
        if now != id {
            tr.items[0].id = id;
        }
        assert_eq!(p.check(), Ok(()));
    }
}

#[test]
fn glue_joins_a_take_that_was_cut_at_edges_into_one_lane_and_one_piece() {
    let mut p = sung(&[(1.0, 5.0), (7.0, 9.0), (3.0, 8.0)]);
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 3]", 1.0, 5.0), ("Take 3", 5.0, 7.0), ("[Take 2 Take 3]", 7.0, 9.0)]));
    let before = p.tracks[VOCAL].clone();
    let (tr, next) = p.tr(VOCAL);
    let ids: Vec<Id> = tr.items.iter().map(|i| i.id).collect();
    assert!(tr.glue(&ids, next));
    assert_eq!(row(&p, VOCAL), on(&[("[Take 1 Take 3 Take 2]", 1.0, 9.0)]));
    let tr = &p.tracks[VOCAL];
    let third = &tr.items[0].comp.as_ref().unwrap().lanes[1].items;
    assert_eq!(third.iter().map(|i| (i.start, i.end(), i.active)).collect::<Vec<_>>(), [(bar(3.0), bar(8.0), true)]);
    for n in 0..170 {
        let t = 1.03 + n as f64 * 0.1;
        assert_eq!(heard(tr, t), heard(&before, t), "glue changes nothing that is heard, at {t}");
    }
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn glue_keeps_two_lanes_for_a_take_that_does_not_carry_on_and_two_halves_of_one_take_are_a_plain_item() {
    // The comp was moved: its view of take 2 is no longer where the plain item's is.
    let mut p = sung(&[(1.0, 5.0), (3.0, 7.0)]);
    let id = comp_id(&p, VOCAL);
    p.tracks[VOCAL].item_mut(id).unwrap().move_to(bar(9.0));
    let (tr, next) = p.tr(VOCAL);
    let ids: Vec<Id> = tr.items.iter().map(|i| i.id).collect();
    assert!(tr.glue(&ids, next));
    assert_eq!(row(&p, VOCAL), on(&[("[Take 2 Take 1 Take 2]", 5.0, 13.0)]));
    assert_eq!((heard(&p.tracks[VOCAL], bar(6.0)), heard(&p.tracks[VOCAL], bar(12.0))), (take(2, 6.0), take(2, 4.0)));
    assert!(heard(&p.tracks[VOCAL], bar(8.0)).is_empty(), "the gap between them is silence inside the comp");
    // A plain item cut in two and glued: one take, so no comp.
    let mut p = sung(&[(1.0, 9.0)]);
    let before = p.tracks[VOCAL].items[0].clone();
    let (tr, next) = p.tr(VOCAL);
    tr.split(before.id, bar(4.0), next);
    let ids: Vec<Id> = tr.items.iter().map(|i| i.id).collect();
    assert!(tr.glue(&ids, next));
    assert_eq!(tr.items, vec![before]);
    // Items that lie over one another are not glued.
    demo::record(&mut p, VOCAL, 11.0, 13.0);
    let (tr, next) = p.tr(VOCAL);
    tr.items[1].move_to(bar(8.0));
    let ids: Vec<Id> = tr.items.iter().map(|i| i.id).collect();
    assert!(!tr.glue(&ids, next));
}

// ---- inside a comp, as in spikes/both ---------------------------------------------------------

fn lane(comp: &Comp, name: &str) -> Id {
    comp.lanes.iter().find(|l| l.name == name).unwrap().id
}

fn shape(c: &Comp) -> Vec<Vec<(f64, f64, bool)>> {
    c.lanes.iter().map(|l| l.items.iter().map(|i| (i.start, i.end(), i.active)).collect()).collect()
}

fn pieces(c: &Comp) -> usize {
    c.items().count()
}

#[test]
fn a_session_is_one_comp_per_track_with_a_lane_for_every_recording_and_the_ends_that_ran_over_beside_it() {
    let p = demo::session(&bank());
    assert_eq!(row(&p, GUITAR), on(&[("[Take 1 Take 2 Take 3 Take 4]", 1.0, 17.0)]));
    assert_eq!(
        row(&p, VOCAL),
        on(&[("Take 2", 0.5, 1.0), ("[Take 1 Take 2 Take 3 Take 4 Take 5]", 1.0, 9.0), ("Take 3", 9.0, 11.0)]),
        "the comp is where the first take was; what was sung before and after it are items of their own"
    );
    let tr = &p.tracks[VOCAL];
    for (b, source) in [(0.7, 5), (2.0, 5), (4.0, 6), (6.0, 8), (8.0, 6), (10.5, 6)] {
        assert_eq!(heard(tr, bar(b)), vec![(source, (bar(b) * 1e6).round() as i64)], "at bar {b}");
    }
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn moving_slipping_and_stretching_a_comp_changes_nothing_inside_it() {
    let mut p = sung(&[(1.0, 9.0), (1.0, 9.0), (3.0, 9.0), (5.0, 7.0), (5.0, 7.0)]);
    let before = p.tracks[VOCAL].clone();
    let inside = before.items[0].comp.clone();
    let it = &mut p.tracks[VOCAL].items[0];
    it.move_to(it.start + 3.0);
    assert_eq!(it.comp, inside);
    for n in 0..200 {
        let t = 1.03 + n as f64 * 0.1;
        assert_eq!(heard(&p.tracks[VOCAL], t + 3.0), heard(&before, t), "the same, three seconds later");
    }
    // Stretched to twice its length: every take lands at twice the time, in step.
    let it = &mut p.tracks[VOCAL].items[0];
    it.move_to(it.start - 3.0);
    let (start, end) = (it.start, it.end());
    it.stretch_end(start + 2.0 * (end - start));
    assert_eq!(it.comp, inside);
    let spans = p.tracks[VOCAL].played();
    for n in 0..200 {
        let t = 1.03 + n as f64 * 0.1;
        assert_eq!(heard_in(&spans, start + 2.0 * (t - start)), heard(&before, t));
    }
    assert!(spans.iter().all(|s| (s.rate - 0.5).abs() < 1e-9));
    // Slipped: the takes slide under the comp's edges, all by the same amount.
    let it = &mut p.tracks[VOCAL].items[0];
    it.trim_start(it.start + 4.0);
    let edges = (it.start, it.end());
    let unslipped = p.tracks[VOCAL].played();
    let it = &mut p.tracks[VOCAL].items[0];
    assert_eq!(it.slip(1.0), 1.0);
    assert_eq!((it.start, it.end(), &it.comp), (edges.0, edges.1, &inside));
    assert_eq!(heard(&p.tracks[VOCAL], 12.03), heard_in(&unslipped, 11.03));
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn a_recording_over_a_moved_and_stretched_comp_lands_where_it_was_played() {
    let bank = bank();
    let mut p = demo::session(&bank);
    let it = &mut p.tracks[GUITAR].items[0];
    it.move_to(it.start + 1.0);
    let end = it.end();
    it.stretch_end(end + 4.0);
    let (tr, next) = p.tr(GUITAR);
    let (item, piece) = tr.record(10.0, 12.0, 3, 52.0, next)[0];
    assert_eq!(item, tr.items[0].id);
    assert!(tr.comp(item).unwrap().item(piece).is_some());
    assert_eq!(heard(tr, 11.0), vec![(3, 11_000_000)], "the new take is heard at the time and the speed it was played");
    assert_eq!(heard(tr, 10.5).len(), 1);
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn a_copy_of_a_comp_is_a_comp_of_its_own() {
    let mut p = demo::session(&bank());
    let before = p.tracks[VOCAL].clone();
    let id = comp_id(&p, VOCAL);
    let (tr, next) = p.tr(VOCAL);
    let made = tr.copy(&[id], 30.0, next);
    let (comp, next) = p.comp(VOCAL, made[0]).unwrap();
    let take = lane(comp, "Take 1");
    comp.activate(take, bar(1.0), bar(3.0), next);
    assert_eq!(p.tracks[VOCAL].item(id), before.item(id), "the original is untouched");
    assert_eq!(heard(&p.tracks[VOCAL], bar(2.0) + 30.0)[0].0, 4, "the copy plays take 1 there");
    assert_eq!(heard(&p.tracks[VOCAL], bar(2.0))[0].0, 5);
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn the_halves_of_a_split_comp_play_what_the_whole_played_and_keep_only_the_takes_they_hold() {
    let mut p = demo::session(&bank());
    let before = p.tracks[GUITAR].clone();
    let id = before.items[0].id;
    let (tr, next) = p.tr(GUITAR);
    tr.split(id, bar(9.0), next);
    for n in 0..330 {
        let t = 1.03 + n as f64 * 0.1;
        assert_eq!(heard(tr, t), heard(&before, t), "at {t}");
    }
    let takes: Vec<usize> = tr.items.iter().map(|i| i.comp.as_ref().map_or(1, |c| c.lanes.len())).collect();
    assert_eq!(takes, [3, 2]);
    // A half with one take in it is that take's pieces, plain.
    let left = tr.items[0].id;
    tr.split(left, bar(3.0), next);
    assert!(tr.items.iter().any(|i| i.comp.is_none() && i.start == bar(1.0) && i.end() == bar(3.0)));
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn a_choice_cuts_the_take_it_activates_and_the_pieces_it_silences_and_no_other() {
    let mut p = demo::session(&bank());
    let (comp, next) = comp(&mut p, VOCAL);
    let before = shape(comp);
    let take = lane(comp, "Take 4");
    // Half of take 4's line: take 4 is cut once, take 5 (which played) once.
    comp.activate(take, bar(5.0), bar(6.0), next);
    let after = shape(comp);
    assert_eq!((after[0].clone(), after[1].clone(), after[2].clone()), (before[0].clone(), before[1].clone(), before[2].clone()));
    assert_eq!(after[3], vec![(bar(5.0), bar(6.0), true), (bar(6.0), bar(7.0), false)]);
    assert_eq!(after[4], vec![(bar(5.0), bar(6.0), false), (bar(6.0), bar(7.0), true)]);
}

#[test]
fn a_choice_there_and_back_leaves_the_pieces_as_they_were() {
    let mut p = demo::session(&bank());
    for track in [GUITAR, VOCAL] {
        let (comp, next) = comp(&mut p, track);
        let before = comp.clone();
        let (one, three) = (lane(comp, "Take 1"), lane(comp, "Take 3"));
        // A swipe, and a swipe back.
        comp.activate(one, bar(5.0), bar(6.0), next);
        assert!(pieces(comp) > pieces(&before));
        let back = if track == GUITAR { three } else { lane(comp, "Take 5") };
        comp.activate(back, bar(5.0), bar(6.0), next);
        assert_eq!(shape(comp), shape(&before), "track {track}: every cut the swipe made is gone again");
        // A click, and a click back.
        let piece = comp.lanes[0].items.iter().find(|i| i.start <= bar(4.0) && i.end() > bar(4.0)).unwrap().id;
        let was = comp.items().find(|i| i.active && i.start <= bar(4.0) && i.end() > bar(4.0)).unwrap().id;
        if piece != was {
            comp.choose(piece, bar(4.0), false, (0.0, 50.0), next);
            comp.choose(was, bar(4.0), false, (0.0, 50.0), next);
            assert_eq!(shape(comp), shape(&before), "track {track}");
        }
    }
}

#[test]
fn a_choice_changes_nothing_that_is_heard_outside_its_range() {
    let mut p = demo::session(&bank());
    let before = p.tracks[VOCAL].clone();
    let (c, next) = comp(&mut p, VOCAL);
    let one = lane(c, "Take 1");
    c.activate(one, bar(3.5), bar(4.0), next);
    for n in 0..220 {
        let t = bar(0.5) + n as f64 * 0.1 + 0.033;
        if t < bar(3.5) || t > bar(4.0) {
            assert_eq!(heard(&p.tracks[VOCAL], t), heard(&before, t), "at {t}");
        } else {
            assert_eq!(heard(&p.tracks[VOCAL], t)[0].0, 4);
        }
    }
}

#[test]
fn a_click_on_a_take_under_a_gap_fills_the_gap_and_no_more() {
    let mut p = demo::session(&bank());
    let (c, next) = comp(&mut p, VOCAL);
    // Take 5's line is trimmed back by a second at its end: a second of silence.
    let five = c.lanes[4].items[0].id;
    c.item_mut(five).unwrap().trim_end(bar(7.0) - 1.0);
    assert!(c.plays().iter().all(|s| s.out_end <= bar(7.0) - 1.0 || s.out_start >= bar(7.0)), "a gap is silence");
    let three = c.lanes[2].items.iter().find(|i| i.start <= bar(6.8) && i.end() > bar(6.8)).unwrap().id;
    c.choose(three, bar(6.8), false, (0.0, 50.0), next);
    let fill: Vec<(f64, f64)> = c.plays().iter().filter(|s| s.source == 6).map(|s| (s.out_start, s.out_end)).collect();
    assert_eq!(
        fill,
        [(bar(3.0), bar(5.0)), (bar(7.0) - 1.0, bar(9.0))],
        "take 3 plays from the start of the gap on, joined to what it played after it"
    );
}

#[test]
fn a_copied_piece_is_heard_where_it_lands_on_its_own_lane_or_on_the_lane_of_copies() {
    let mut p = demo::session(&bank());
    let (c, next) = comp(&mut p, GUITAR);
    // The first punch, which does not play, copied to bar 9: its lane is free there.
    let punch = c.lanes[1].items[0].id;
    let made = c.copy_pieces(&[punch], bar(4.0), next);
    assert_eq!(c.lane_of(made[0]), Some(1));
    assert!(
        c.item(made[0]).unwrap().active && !c.item(punch).unwrap().active,
        "the copy plays, the piece it was copied from still does not"
    );
    assert_eq!(heard_in(&c.plays(), bar(9.5)), vec![(1, (bar(5.5) * 1e6) as i64)]);
    // A piece of the long take copied onto the long take: a lane of copies.
    let long = c.lanes[0].items.iter().find(|i| i.start == bar(1.0)).unwrap().id;
    let made = c.copy_pieces(&[long], bar(12.0), next);
    assert_eq!(c.lanes[c.lane_of(made[0]).unwrap()].name, COPIES);
    // A range copied: what plays in it, and nothing is cut where it comes from.
    let before = shape(c);
    let made = c.copy_range(bar(4.0), bar(6.0), bar(30.0), next);
    assert_eq!(made.len(), 2, "the end of the long take's first piece and half of the punch");
    let here = |s: Vec<Vec<(f64, f64, bool)>>| -> Vec<Vec<(f64, f64, bool)>> {
        s.into_iter().map(|l| l.into_iter().filter(|i| i.0 < bar(30.0)).collect()).collect()
    };
    assert_eq!(here(shape(c))[..4], before[..4]);
    assert_eq!(heard_in(&c.plays(), bar(34.5)), heard_in(&c.plays(), bar(4.5)));
    assert_eq!(heard_in(&c.plays(), bar(35.5)), heard_in(&c.plays(), bar(5.5)));
}

#[test]
fn a_crossfade_at_a_cut_survives_another_choice_for_the_piece_beside_it() {
    let mut p = demo::session(&bank());
    let (c, next) = comp(&mut p, GUITAR);
    let cut = *c.cuts().iter().find(|x| (x.at - bar(5.0)).abs() < NEAR).unwrap();
    c.set_cut_fade(cut.left, cut.right, 0.1);
    let before = c.clone();
    // The first punch instead of the second, by a click: over what the second plays.
    let first = c.lanes[1].items[0].id;
    c.choose(first, bar(6.0), false, (0.0, 50.0), next);
    let cuts = c.cuts();
    assert_eq!(cuts.len(), 4);
    assert!((cuts[0].at - bar(5.0)).abs() < NEAR && (cuts[0].fade - 0.1).abs() < NEAR, "{cuts:?}");
    assert_eq!(c.items().filter(|i| i.len < 0.2).count(), 0, "and no sliver is left of the old one");
    // And back: what plays is exactly what played. The first punch keeps the reach it was
    // given, silent: the one trace a choice leaves on a piece.
    c.choose(cut.right, bar(6.0), false, (0.0, 50.0), next);
    assert_eq!(c.plays(), before.plays());
    assert_eq!(c.lanes[1].items[0].start, bar(5.0) - 0.05);
}

#[test]
fn moving_a_cut_takes_the_silent_pieces_cut_there_along_and_stops_at_the_recording() {
    let mut p = demo::session(&bank());
    let (c, _) = comp(&mut p, GUITAR);
    let cut = *c.cuts().iter().find(|x| (x.at - bar(7.0)).abs() < NEAR).unwrap();
    c.move_cut(cut.left, cut.right, bar(7.0) + 0.3);
    let long = c.lanes[0].items.iter().find(|i| !i.active && i.start == bar(5.0)).unwrap();
    assert!((long.end() - (bar(7.0) + 0.3)).abs() < NEAR, "the long take's silent piece follows");
    // The punch has half a second beyond where it was punched out, and no more.
    c.move_cut(cut.left, cut.right, bar(8.0));
    assert!((c.cuts().iter().find(|x| x.left == cut.left).unwrap().at - (bar(7.0) + HANDLE)).abs() < NEAR);
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn the_mixer_crossfades_two_pieces_over_their_overlap_under_the_comps_own_level() {
    let bank = bank();
    let mut p = demo::session(&bank);
    let (c, _) = comp(&mut p, GUITAR);
    let cut = c.cuts()[0];
    c.set_cut_fade(cut.left, cut.right, 0.2);
    p.tracks[GUITAR].items[0].set_gain(0.5);
    let spans = p.tracks[GUITAR].played();
    let (l, r) = (spans.iter().find(|s| s.item == cut.left).unwrap(), spans.iter().find(|s| s.item == cut.right).unwrap());
    for (t, left, right) in [(cut.at - 0.1, 1.0, 0.0), (cut.at, FRAC_1_SQRT_2, FRAC_1_SQRT_2), (cut.at + 0.1, 0.0, 1.0)] {
        assert!(
            (l.amp(t) - 0.5 * left).abs() < 1e-3 && (r.amp(t) - 0.5 * right).abs() < 1e-3,
            "at {t}: {} {}",
            l.amp(t),
            r.amp(t)
        );
    }
    let out = render(&spans, &bank, 8000.0, bar(1.0), 8000 * 30);
    assert!(out.iter().any(|s| s.abs() > 0.1) && out.iter().all(|s| s.abs() < 0.6));
}

/// A small generator, so that a failure can be played again.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    /// A time on a grid of an eighth of a second, up to 40 seconds.
    fn time(&mut self) -> f64 {
        self.below(320) as f64 / 8.0
    }
}

#[test]
fn no_sequence_of_operations_breaks_an_invariant_or_makes_a_choice_reach_outside_its_range() {
    let bank = bank();
    for seed in 1..=30u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut p = demo::session(&bank);
        for step in 0..80 {
            let track = rng.below(2);
            let before = p.tracks[track].clone();
            let (a, b) = {
                let (a, b) = (rng.time(), rng.time());
                (a.min(b), a.max(b) + 0.25)
            };
            let op = rng.below(15);
            let (tr, next) = p.tr(track);
            let n = rng.below(tr.items.len());
            let item = tr.items[n].id;
            let said = format!("seed {seed} step {step} op {op}");
            let (start, offset, rate) = (tr.items[n].start, tr.items[n].offset, tr.items[n].rate);
            let from = move |c: f64| start + (c - offset) / rate;
            if let Some(comp) = tr.items[n].comp.as_mut().filter(|_| op < 9) {
                let ids: Vec<Id> = comp.items().map(|i| i.id).collect();
                let id = ids[rng.below(ids.len())];
                let outside = |tr: &Track, a: f64, b: f64| {
                    for n in 0..160 {
                        let t = n as f64 * 0.25 + 0.06;
                        if t < from(a - OVERHANG) || t > from(b + OVERHANG) {
                            assert_eq!(heard(tr, t), heard(&before, t), "{said}: a choice of {a}..{b} is heard at {t}");
                        }
                    }
                };
                match op {
                    0 => {
                        let lane = comp.lanes[rng.below(comp.lanes.len())].id;
                        comp.activate(lane, a, b, next);
                        outside(tr, a, b);
                    }
                    1 => {
                        let (from, to) = comp.item(id).map(|i| (i.start, i.end())).unwrap();
                        let at = from + (to - from) * 0.5;
                        let whole = rng.below(2) == 0;
                        let (a, b) = if whole { (from, to) } else { comp.stretch_at(at, (0.0, 60.0)) };
                        comp.choose(id, at, whole, (0.0, 60.0), next);
                        outside(tr, a, b);
                    }
                    2 => drop(comp.split(id, a, next)),
                    3 => {
                        if let Some(c) = comp.cuts().get(rng.below(4)).copied() {
                            comp.move_cut(c.left, c.right, c.at + rng.below(9) as f64 * 0.1 - 0.4);
                        }
                    }
                    4 => {
                        if let Some(c) = comp.cuts().get(rng.below(4)).copied() {
                            comp.set_cut_fade(c.left, c.right, rng.below(4) as f64 * 0.05);
                        }
                    }
                    5 => {
                        let it = comp.item_mut(id).unwrap();
                        it.trim_start(a);
                        it.trim_end(b);
                    }
                    6 => {
                        let it = comp.item_mut(id).unwrap();
                        it.move_to(it.start + rng.below(9) as f64 * 0.125 - 0.5);
                        it.stretch_end(it.end() + rng.below(9) as f64 * 0.1 - 0.4);
                        it.slip(0.05);
                    }
                    7 => {
                        if ids.len() < 60 {
                            if rng.below(2) == 0 {
                                comp.copy_pieces(&[id], rng.below(17) as f64 - 8.0, next);
                            } else {
                                comp.copy_range(a, b.min(a + 4.0), 6.0, next);
                            }
                        }
                    }
                    _ => comp.delete(&[id]),
                }
            } else {
                match op {
                    9 => {
                        let source = tr.next_source();
                        if tr.items.len() < 8 {
                            tr.record(a, b.min(a + 6.0), source, 52.0, next);
                        }
                    }
                    10 => drop(tr.split(item, a, next)),
                    13 => tr.trim(item, rng.below(2) == 0, a, rng.below(2) == 0),
                    14 => {
                        let ids: Vec<Id> =
                            tr.items.iter().filter(|i| i.start >= a - 4.0 && i.start <= b + 4.0).map(|i| i.id).collect();
                        tr.glue(&ids, next);
                    }
                    11 => {
                        let it = tr.item_mut(item).unwrap();
                        it.move_to((it.start + rng.below(9) as f64 * 0.5 - 2.0).max(0.0));
                        it.trim_start(a);
                        it.trim_end(b);
                    }
                    _ => {
                        if tr.items.len() < 6 {
                            tr.copy(&[item], 8.0, next);
                        } else {
                            tr.delete(&[item]);
                        }
                    }
                }
            }
            p.tidy();
            if p.tracks[track].items.is_empty() {
                p.tracks[track] = before;
            }
            assert_eq!(p.check(), Ok(()), "{said}");
        }
    }
}
