//! What the model promises, without the window: choosing there and back, what a choice
//! leaves alone, and that no sequence of operations breaks an invariant.

use moody_lanes_spike::audio::{Bank, render};
use moody_lanes_spike::demo::{self, bar};
use moody_lanes_spike::model::*;
use std::f32::consts::FRAC_1_SQRT_2;
use std::sync::{Arc, OnceLock};

const GUITAR: usize = 0;
const VOCAL: usize = 1;

fn bank() -> Arc<Bank> {
    static BANK: OnceLock<Arc<Bank>> = OnceLock::new();
    BANK.get_or_init(|| Arc::new(Bank::synthetic(52.0))).clone()
}

/// What a track plays at `t`: the sources and the source times, for comparing.
fn heard(tr: &Track, t: f64) -> Vec<(usize, i64)> {
    let mut found: Vec<(usize, i64)> = tr
        .played()
        .iter()
        .filter(|s| s.out_start <= t && s.out_end > t)
        .map(|s| (s.source, (s.src_at(t) * 1e6).round() as i64))
        .collect();
    found.sort();
    found
}

fn lane(tr: &Track, k: usize) -> Id {
    tr.lanes[k].id
}

#[test]
fn a_recording_plays_where_it_lies_and_cuts_only_what_played() {
    let p = demo::session(&bank());
    let tr = &p.tracks[VOCAL];
    assert_eq!(tr.lanes.len(), 5);
    assert_eq!(tr.lanes[0].items.len(), 1, "take 1 never played after take 2: it is whole");
    for (b, source) in [(0.7, 5), (2.0, 5), (4.0, 6), (6.0, 8), (8.0, 6), (10.5, 6)] {
        assert_eq!(heard(tr, bar(b)), vec![(source, (bar(b) * 1e6).round() as i64)], "at bar {b}");
    }
    assert_eq!(p.check(), Ok(()));
}

fn shape(t: &Track) -> Vec<Vec<(f64, f64, bool)>> {
    t.lanes
        .iter()
        .map(|l| {
            let mut v: Vec<_> = l.items.iter().map(|i| (i.start, i.end(), i.active)).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v
        })
        .collect()
}

#[test]
fn a_swipe_there_and_back_leaves_the_pieces_as_they_were_where_no_other_lane_changes_at_its_ends() {
    let mut p = demo::session(&bank());
    let before = p.tracks[GUITAR].clone();
    let (tr, next) = p.tr(GUITAR);
    let (one, three) = (lane(tr, 0), lane(tr, 2));
    // The long take over the second punch, and the second punch again.
    tr.activate(one, bar(5.0), bar(7.0), true, next);
    assert_eq!(tr.lanes[0].items.len(), 3, "the long take is whole from bar 1 to 11 again");
    tr.activate(three, bar(5.0), bar(7.0), true, next);
    assert_eq!(shape(tr), shape(&before));
    // Half of the punch and back: the cut in the middle goes again.
    tr.activate(one, bar(5.0), bar(6.0), true, next);
    assert_eq!(tr.items().count(), before.items().count() + 2, "both punches are cut at bar 6; the long take ends there");
    tr.activate(three, bar(5.0), bar(6.0), true, next);
    assert_eq!(shape(tr), shape(&before));
}

#[test]
fn a_swipe_there_and_back_leaves_a_cut_on_the_lanes_that_were_whole_where_another_lane_changes() {
    let mut p = demo::session(&bank());
    let before = p.tracks[VOCAL].clone();
    let (tr, next) = p.tr(VOCAL);
    let (one, two) = (lane(tr, 0), lane(tr, 1));
    tr.activate(one, bar(1.0), bar(3.0), true, next);
    assert_eq!(heard(tr, bar(2.0))[0].0, 4, "take 1 plays over the first line");
    tr.activate(two, bar(1.0), bar(3.0), true, next);
    for n in 0..200 {
        let t = 1.03 + n as f64 * 0.1;
        assert_eq!(heard(tr, t), heard(&before, t), "what is heard is what was heard");
    }
    // Take 2 stops playing at bar 3, so a swipe that ends there cuts every lane there, and
    // the cut stays. The recording that made take 2 stop there had not cut take 1.
    let mut want = shape(&before);
    want[0] = vec![(bar(1.0), bar(3.0), false), (bar(3.0), bar(9.0), false)];
    assert_eq!(shape(tr), want);
}

#[test]
fn a_choice_changes_nothing_that_is_heard_outside_its_range() {
    let mut p = demo::session(&bank());
    let before = p.tracks[VOCAL].clone();
    let (tr, next) = p.tr(VOCAL);
    let one = lane(tr, 0);
    tr.activate(one, bar(3.5), bar(4.0), true, next);
    for n in 0..220 {
        let t = bar(0.5) + n as f64 * 0.1 + 0.033;
        if t < bar(3.5) || t > bar(4.0) {
            assert_eq!(heard(tr, t), heard(&before, t), "at {t}");
        } else {
            assert_eq!(heard(tr, t)[0].0, 4);
        }
    }
}

#[test]
fn a_crossfade_at_a_cut_survives_another_choice_for_the_piece_beside_it() {
    let mut p = demo::session(&bank());
    let (tr, next) = p.tr(GUITAR);
    let cut = *tr.cuts().iter().find(|c| (c.at - bar(5.0)).abs() < NEAR).unwrap();
    tr.set_cut_fade(cut.left, cut.right, 0.1);
    assert!((tr.cuts()[0].fade - 0.1).abs() < NEAR);
    // The first punch instead of the second: it takes over the reach of the one it replaces.
    let first = tr.lanes[1].items[0].clone();
    let two = lane(tr, 1);
    tr.activate(two, first.start, first.end(), false, next);
    let cuts = tr.cuts();
    assert_eq!(cuts.len(), 4);
    assert!((cuts[0].at - bar(5.0)).abs() < NEAR && (cuts[0].fade - 0.1).abs() < NEAR, "{cuts:?}");
    assert_eq!(tr.items().filter(|i| i.len < 0.2).count(), 0, "and no sliver is left of the old one");
}

#[test]
fn moving_a_cut_takes_the_silent_pieces_cut_there_along_and_stops_at_the_recording() {
    let mut p = demo::session(&bank());
    let (tr, _) = p.tr(GUITAR);
    let cut = *tr.cuts().iter().find(|c| (c.at - bar(7.0)).abs() < NEAR).unwrap();
    tr.move_cut(cut.left, cut.right, bar(7.0) + 0.3);
    for it in tr.items().filter(|i| i.start < bar(8.0) && i.end() > bar(6.0)) {
        let edge = if it.start > bar(6.0) { it.start } else { it.end() };
        assert!((edge - (bar(7.0) + 0.3)).abs() < NEAR, "{} has its edge at {edge}", it.name);
    }
    // The punch has half a second beyond where it was punched out, and no more.
    tr.move_cut(cut.left, cut.right, bar(8.0));
    assert!((tr.cuts().iter().find(|c| c.left == cut.left).unwrap().at - (bar(7.0) + HANDLE)).abs() < NEAR);
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn the_mixer_crossfades_two_pieces_over_their_overlap() {
    let bank = bank();
    let mut p = demo::session(&bank);
    let (tr, _) = p.tr(GUITAR);
    let cut = tr.cuts()[0];
    tr.set_cut_fade(cut.left, cut.right, 0.2);
    let spans = tr.played();
    let (l, r) = (spans.iter().find(|s| s.item == cut.left).unwrap(), spans.iter().find(|s| s.item == cut.right).unwrap());
    for (t, left, right) in [(cut.at - 0.1, 1.0, 0.0), (cut.at, FRAC_1_SQRT_2, FRAC_1_SQRT_2), (cut.at + 0.1, 0.0, 1.0)] {
        assert!((l.amp(t) - left).abs() < 1e-3 && (r.amp(t) - right).abs() < 1e-3, "at {t}: {} {}", l.amp(t), r.amp(t));
    }
    let out = render(&spans, &bank, 8000.0, bar(1.0), 8000 * 30);
    assert!(out.iter().any(|s| s.abs() > 0.2) && out.iter().all(|s| s.abs() < 1.2));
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
            let (tr, next) = p.tr(track);
            let ids: Vec<Id> = tr.items().map(|i| i.id).collect();
            let id = ids[rng.below(ids.len())];
            let (a, b) = {
                let (a, b) = (rng.time(), rng.time());
                (a.min(b), a.max(b) + 0.25)
            };
            let op = rng.below(11);
            match op {
                0 => {
                    let lane = tr.lanes[rng.below(tr.lanes.len())].id;
                    let grid = rng.below(2) == 0;
                    tr.activate(lane, a, b, grid, next);
                    // Outside the range, and the reach of a crossfade around it, nothing changed.
                    for n in 0..160 {
                        let t = n as f64 * 0.25 + 0.06;
                        if t < a - OVERHANG || t > b + OVERHANG {
                            assert_eq!(
                                heard(tr, t),
                                heard(&before, t),
                                "seed {seed} step {step}: a choice of {a}..{b} is heard at {t}"
                            );
                        }
                    }
                }
                1 => {
                    if tr.items().count() < 60 {
                        let source = tr.next_source();
                        tr.record(a, b.min(a + 6.0), source, 52.0, next);
                    }
                }
                2 => {
                    tr.split(id, a, next);
                }
                3 => {
                    if let Some(c) = tr.cuts().get(rng.below(4)).copied() {
                        tr.move_cut(c.left, c.right, c.at + rng.below(9) as f64 * 0.1 - 0.4);
                    }
                }
                4 => {
                    if let Some(c) = tr.cuts().get(rng.below(4)).copied() {
                        tr.set_cut_fade(c.left, c.right, rng.below(4) as f64 * 0.05);
                    }
                }
                5 => tr.item_mut(id).unwrap().trim_start(a),
                6 => tr.item_mut(id).unwrap().trim_end(b),
                7 => {
                    let it = tr.item_mut(id).unwrap();
                    it.move_to(it.start + rng.below(9) as f64 * 0.125 - 0.5);
                }
                8 => {
                    let it = tr.item_mut(id).unwrap();
                    it.stretch_end(it.end() + rng.below(9) as f64 * 0.1 - 0.4);
                    it.slip(0.05);
                }
                9 => {
                    if tr.items().count() < 60 {
                        let some: Vec<Id> = ids.iter().copied().filter(|_| rng.below(3) == 0).collect();
                        tr.group(&some, next);
                        tr.copy(&some, 4.0, next);
                    }
                }
                _ => {
                    if rng.below(8) == 0 {
                        tr.clean_up(next);
                        for n in 0..160 {
                            let t = n as f64 * 0.25 + 0.06;
                            assert_eq!(heard(tr, t), heard(&before, t), "seed {seed} step {step}: clean up is heard at {t}");
                        }
                    } else {
                        tr.delete(&[id]);
                        if tr.items().count() == 0 {
                            *tr = before.clone();
                        }
                    }
                }
            }
            assert_eq!(p.check(), Ok(()), "seed {seed} step {step} op {op}");
        }
    }
}
