//! What the model promises, without the window: a comp is an item; choosing there and back;
//! what a choice leaves alone; and that no sequence of operations breaks an invariant.

use moody_both_spike::audio::{Bank, render};
use moody_both_spike::demo::{self, bar};
use moody_both_spike::model::*;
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

/// The comp of a session's track: its one item.
fn comp(p: &mut Project, track: usize) -> (&mut Comp, &mut Id) {
    let id = p.tracks[track].items[0].id;
    p.comp(track, id).unwrap()
}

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
fn a_session_is_one_comp_per_track_with_a_lane_for_every_recording() {
    let p = demo::session(&bank());
    for (track, takes) in [(GUITAR, 4), (VOCAL, 5)] {
        let tr = &p.tracks[track];
        assert_eq!(tr.items.len(), 1);
        let names: Vec<String> = tr.items[0].comp.as_ref().unwrap().lanes.iter().map(|l| l.name.clone()).collect();
        assert_eq!(names, (1..=takes).map(|n| format!("Take {n}")).collect::<Vec<_>>());
    }
    let tr = &p.tracks[VOCAL];
    assert_eq!(
        (tr.items[0].start, tr.items[0].end()),
        (bar(0.5), bar(11.0)),
        "the comp holds every take, from the earliest to the latest"
    );
    for (b, source) in [(0.7, 5), (2.0, 5), (4.0, 6), (6.0, 8), (8.0, 6), (10.5, 6)] {
        assert_eq!(heard(tr, bar(b)), vec![(source, (bar(b) * 1e6).round() as i64)], "at bar {b}");
    }
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn moving_slipping_and_stretching_a_comp_changes_nothing_inside_it() {
    let mut p = demo::session(&bank());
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
    // Slipped: the takes slide under the comp's edges, all by the same amount, as far as
    // they reach (a comp that shows all of its takes has nowhere to slip to).
    let it = &mut p.tracks[VOCAL].items[0];
    assert_eq!(it.slip(1.0), 0.0);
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
    let (item, piece) = tr.record(10.0, 12.0, 3, 52.0, next);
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
    let id = before.items[0].id;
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
        [(bar(3.0), bar(5.0)), (bar(7.0) - 1.0, bar(11.0))],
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
            let op = rng.below(13);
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
