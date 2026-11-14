//! The model's operations and invariants. What a row plays is compared against `heard`,
//! a second definition written point by point (no spans, no clipping) from the takes and
//! transitions.

use moody_comps_spike::audio::{Bank, Source, render};
use moody_comps_spike::model::*;
use std::f64::consts::FRAC_PI_2;

// ---- a second definition of what plays ---------------------------------------------------

/// Stands in for a source: any function of (source, seconds) will do.
fn tone(source: usize, at: f64) -> f64 {
    (at * (source as f64 + 1.0) * 1.7 + source as f64).sin()
}

fn ramp(t: f64, from: f64, to: f64) -> f64 {
    (((t - from) / (to - from)).clamp(0.0, 1.0) * FRAC_PI_2).sin()
}

fn heard_row(items: &[Item], t: f64, f: &dyn Fn(usize, f64) -> f64) -> f64 {
    let mut order: Vec<&Item> = items.iter().collect();
    order.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
    let mut sum = 0.0;
    for (i, it) in order.iter().enumerate() {
        let mut w = 1.0;
        if i > 0 {
            let over = order[i - 1].end().min(it.end());
            if over > it.start + 1e-9 {
                w *= ramp(t, it.start, over);
            }
        }
        if let Some(next) = order.get(i + 1) {
            let over = it.end().min(next.end());
            if over > next.start + 1e-9 {
                w *= ramp(t, over, next.start);
            }
        }
        sum += w * heard_item(it, t, f);
    }
    sum
}

fn heard_item(it: &Item, t: f64, f: &dyn Fn(usize, f64) -> f64) -> f64 {
    if t < it.start || t >= it.end() || it.muted {
        return 0.0;
    }
    let c = it.to_content(t);
    let inside = match &it.content {
        Content::Audio { source } => f(*source, c),
        Content::Comp(comp) => {
            let mut sum = 0.0;
            for (take, from, to, fade_in, fade_out) in heard_plan(comp) {
                // Heard from where its crossfade in starts to where its crossfade out ends.
                if c < fade_in.0.min(from) || c >= fade_out.1.max(to) {
                    continue;
                }
                let mut w = 1.0;
                if fade_in.1 > fade_in.0 {
                    w *= ramp(c, fade_in.0, fade_in.1);
                }
                if fade_out.1 > fade_out.0 {
                    w *= ramp(c, fade_out.1, fade_out.0);
                }
                // A muted take holds its stretch and is silent in it.
                if !comp.take(take).unwrap().muted {
                    sum += w * heard_row(&comp.take(take).unwrap().items, c, f);
                }
            }
            sum
        }
    };
    let mut w = it.gain as f64;
    if it.fade_in > 0.0 {
        w *= ramp(t, it.start, it.start + it.fade_in);
    }
    if it.fade_out > 0.0 {
        w *= ramp(t, it.end(), it.end() - it.fade_out);
    }
    inside * w
}

/// The carry-on rule, said again: the last take chosen at or before `c` that has an item
/// there.
fn heard_take(comp: &Comp, c: f64) -> Option<Id> {
    let mut chosen = vec![comp.first];
    chosen.extend(comp.transitions.iter().filter(|t| t.at <= c).map(|t| t.take));
    chosen.into_iter().rev().find(|id| comp.take(*id).unwrap().items.iter().any(|i| i.start <= c && c < i.end()))
}

type Fade = (f64, f64);

/// The stretches a comp plays, found by walking the points where anything could change
/// and asking `heard_take` on both sides: (take, from, to, crossfade in, crossfade out).
fn heard_plan(comp: &Comp) -> Vec<(Id, f64, f64, Fade, Fade)> {
    let mut points: Vec<f64> = comp.transitions.iter().map(|t| t.at).collect();
    points.extend(comp.takes.iter().flat_map(|t| &t.items).flat_map(|i| [i.start, i.end()]));
    points.sort_by(f64::total_cmp);
    points.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    // Where the take changes, and from which to which.
    let mut changes: Vec<(f64, Option<Id>, Option<Id>)> = Vec::new();
    for (n, at) in points.iter().enumerate() {
        let before = if n == 0 { at - 1.0 } else { (points[n - 1] + at) / 2.0 };
        let after = points.get(n + 1).map_or(at + 1.0, |next| (at + next) / 2.0);
        let (a, b) = (heard_take(comp, before), heard_take(comp, after));
        if a != b {
            changes.push((*at, a, b));
        }
    }
    let mut out = Vec::new();
    let length = |n: usize| -> f64 {
        // Of the stretch that starts at change `n` (or before the first, for usize::MAX).
        let from = if n == usize::MAX { f64::NEG_INFINITY } else { changes[n].0 };
        let to = changes.get(n.wrapping_add(1)).map_or(f64::INFINITY, |c| c.0);
        to - from
    };
    let fade = |n: usize| -> Fade {
        let (at, a, b) = changes[n];
        let room = length(n.wrapping_sub(1)).min(length(n));
        match (comp.transitions.iter().find(|t| (t.at - at).abs() < 1e-9), a, b) {
            (Some(t), _, _) => {
                let f = t.fade.min(room);
                (at - f / 2.0, at + f / 2.0)
            }
            (None, Some(_), Some(incoming)) => {
                let f = CARRY_FADE.min(room / 2.0);
                let has = comp.take(incoming).unwrap().items.iter().any(|i| i.start <= at - f / 2.0 && at - f / 2.0 < i.end());
                if has { (at - f, at) } else { (at, at + f) }
            }
            _ => (at, at),
        }
    };
    let first = changes.first().map_or(heard_take(comp, 0.0), |c| c.1);
    if let Some(take) = first {
        let to = changes.first().map_or(f64::INFINITY, |c| c.0);
        let out_fade = if changes.is_empty() { (to, to) } else { fade(0) };
        out.push((take, f64::NEG_INFINITY, to, (f64::NEG_INFINITY, f64::NEG_INFINITY), out_fade));
    }
    for n in 0..changes.len() {
        let Some(take) = changes[n].2 else { continue };
        let to = changes.get(n + 1).map_or(f64::INFINITY, |c| c.0);
        let out_fade = if n + 1 < changes.len() { fade(n + 1) } else { (to, to) };
        out.push((take, changes[n].0, to, fade(n), out_fade));
    }
    out
}

/// What spans play at `t`.
fn value(spans: &[Span], t: f64, f: &dyn Fn(usize, f64) -> f64) -> f64 {
    spans
        .iter()
        .filter(|s| !s.muted && s.out_start <= t && t < s.out_end)
        .map(|s| f(s.source, s.src_at(t)) * s.amp(t) as f64)
        .sum()
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
    fn pick(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n.saturating_sub(1))
    }
}

/// `played` says what `heard` says, at many times.
fn assert_plays_what_is_heard(p: &Project, rng: &mut Rng, why: &str) {
    for (n, track) in p.tracks.iter().enumerate() {
        let spans = p.played(n);
        for _ in 0..60 {
            let t = rng.between(-1.0, 45.0);
            let (a, b) = (value(&spans, t, &tone), heard_row(&track.items, t, &tone));
            assert!((a - b).abs() < 1e-5, "{why}: track {n} at {t}: played {a}, heard {b}");
        }
    }
}

// ---- things to test on -------------------------------------------------------------------

/// A comp from 10 to 26 showing local 2 to 18. Takes A and B run 0 to 20, C only 2 to 8.
/// A is chosen to 5, B to 10, C to 15 (where it has nothing, so B carries on), then A.
fn comp(p: &mut Project) -> Item {
    let (a, b, c) = (p.id(), p.id(), p.id());
    let mut comp = Comp {
        takes: Vec::new(),
        first: a,
        transitions: vec![
            Transition { at: 5.0, take: b, fade: 0.1 },
            Transition { at: 10.0, take: c, fade: 0.0 },
            Transition { at: 15.0, take: a, fade: 0.2 },
        ],
    };
    for (n, (take, from, len)) in [(a, 0.0, 20.0), (b, 0.0, 20.0), (c, 2.0, 6.0)].into_iter().enumerate() {
        let item = Item::audio(p.id(), "x", n, from, len, 1.0 + n as f64);
        comp.add_take(take, &format!("Take {}", n + 1)).items.push(item);
    }
    Item {
        id: p.id(),
        name: "comp".into(),
        start: 10.0,
        len: 16.0,
        offset: 2.0,
        rate: 1.0,
        gain: 1.0,
        fade_in: 0.0,
        fade_out: 0.0,
        muted: false,
        content: Content::Comp(comp),
    }
}

fn project() -> (Project, Id) {
    let mut p = Project { tracks: Vec::new(), source_lens: vec![30.0; 4], next_id: 1 };
    let c = comp(&mut p);
    let id = c.id;
    let plain = Item::audio(p.id(), "plain", 3, 30.0, 5.0, 2.0);
    p.tracks.push(Track { name: "one".into(), items: vec![c, plain] });
    let mut left = comp(&mut p);
    left.start = 0.0;
    left.len = 8.0;
    let mut right = comp(&mut p);
    right.start = 7.5;
    right.len = 9.0;
    p.tracks.push(Track { name: "two".into(), items: vec![left, right] });
    (p, id)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// The same item, give or take the rounding of a sum.
fn same(a: &Item, b: &Item) -> bool {
    let fields = a.id == b.id
        && close(a.start, b.start)
        && close(a.len, b.len)
        && close(a.offset, b.offset)
        && close(a.rate, b.rate)
        && a.gain == b.gain
        && close(a.fade_in, b.fade_in)
        && close(a.fade_out, b.fade_out)
        && a.muted == b.muted;
    fields
        && match (&a.content, &b.content) {
            (Content::Audio { source: s }, Content::Audio { source: t }) => s == t,
            (Content::Comp(c), Content::Comp(d)) => {
                c.first == d.first
                    && c.transitions.len() == d.transitions.len()
                    && c.transitions
                        .iter()
                        .zip(&d.transitions)
                        .all(|(x, y)| close(x.at, y.at) && x.take == y.take && close(x.fade, y.fade))
                    && c.takes.len() == d.takes.len()
                    && c.takes.iter().zip(&d.takes).all(|(x, y)| {
                        x.id == y.id
                            && x.muted == y.muted
                            && x.items.len() == y.items.len()
                            && x.items.iter().zip(&y.items).all(|(i, j)| same(i, j))
                    })
            }
            _ => false,
        }
}

fn shifted(spans: &[Span], by: f64) -> Vec<Span> {
    let mut out = spans.to_vec();
    for s in &mut out {
        s.out_start += by;
        s.out_end += by;
        for e in &mut s.envs {
            e.from += by;
            e.to += by;
        }
    }
    out
}

fn spans_close(a: &[Span], b: &[Span]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.source == y.source
                && close(x.out_start, y.out_start)
                && close(x.out_end, y.out_end)
                && close(x.src_start, y.src_start)
                && close(x.rate, y.rate)
                && x.gain == y.gain
                && x.envs.len() == y.envs.len()
                && x.envs.iter().zip(&y.envs).all(|(e, f)| close(e.from, f.from) && close(e.to, f.to))
        })
}

// ---- the comp as an item ---------------------------------------------------------------

#[test]
fn where_the_chosen_take_has_nothing_the_take_chosen_before_carries_on() {
    let (mut p, id) = project();
    let it = p.item(0, id).unwrap().clone();
    let spans = eval_item(&it);
    // Local 2..5 A, 5..10 B, 10..15 C is chosen but ends at 8: B carries on, 15..18 A.
    let sources: Vec<usize> = spans.iter().map(|s| s.source).collect();
    assert_eq!(sources, [0, 1, 0]);
    assert!(close(spans[1].out_end, 23.1), "B plays on to the transition at local 15, and its crossfade");
    let plan = it.comp().unwrap().plan();
    assert_eq!(plan.iter().filter(|s| s.take.is_some()).count(), 3);
    assert_plays_what_is_heard(&p, &mut Rng(7), "as built");

    // Cut B back to local 12: from there the choice before B carries on, which is A.
    let c = p.comp_mut(0, id).unwrap();
    let (a, b) = (c.takes[0].id, c.takes[1].id);
    let inner = c.takes[1].items[0].id;
    trim_end(&mut c.takes[1].items, inner, 12.0, &[30.0; 4]);
    assert_eq!((c.playing_at(11.0), c.playing_at(13.0)), (Some(b), Some(a)));
    // Where B's audio ends, a short crossfade into A, before the end, where both have audio.
    let st = c.plan().into_iter().find(|s| s.take == Some(b)).unwrap();
    assert_eq!(st.fade_out, (12.0 - CARRY_FADE, 12.0));
    let spans = eval_item(p.item(0, id).unwrap());
    let amp = |source: usize, t: f64| {
        spans.iter().filter(|s| s.source == source && s.out_start <= t && t < s.out_end).map(|s| s.amp(t)).sum::<f32>()
    };
    let mid = 20.0 - CARRY_FADE / 2.0;
    assert!((amp(1, mid).powi(2) + amp(0, mid).powi(2) - 1.0).abs() < 1e-4, "equal power in the middle of it");
    assert_plays_what_is_heard(&p, &mut Rng(8), "B cut back");

    // Silence only where no take chosen so far has anything.
    let c = p.comp_mut(0, id).unwrap();
    let first = c.takes[0].items[0].id;
    trim_end(&mut c.takes[0].items, first, 12.5, &[30.0; 4]);
    assert_eq!((c.playing_at(12.2), c.playing_at(13.0), c.playing_at(16.0)), (Some(a), None, None));
    assert_eq!(value(&eval_item(p.item(0, id).unwrap()), 22.0, &tone), 0.0);
    assert_plays_what_is_heard(&p, &mut Rng(9), "A cut back too");
}

#[test]
fn slipping_a_comp_past_the_end_of_a_short_take_lets_the_take_before_carry_on() {
    // A runs 0 to 20, B only 0 to 6; B is chosen from 2 on. The comp shows 0 to 5.
    let mut comp = Comp { takes: Vec::new(), first: 1, transitions: vec![Transition { at: 2.0, take: 2, fade: 0.0 }] };
    comp.add_take(1, "A").items.push(Item::audio(10, "a", 0, 0.0, 20.0, 0.0));
    comp.add_take(2, "B").items.push(Item::audio(11, "b", 1, 0.0, 6.0, 0.0));
    let mut row = vec![Item { content: Content::Comp(comp), ..Item::audio(20, "c", 0, 0.0, 5.0, 0.0) }];
    let sources = |row: &[Item]| eval_row(row).iter().map(|s| (s.source, s.out_start, s.out_end)).collect::<Vec<_>>();
    assert_eq!(sources(&row), [(0, 0.0, 2.0), (1, 2.0, 5.0)]);
    // Slip three seconds earlier: B ends at 3 on the row now, and A carries on to the edge.
    assert_eq!(slip(&mut row, 20, -3.0, &[30.0; 2]), -3.0);
    let now = sources(&row);
    assert_eq!(now.iter().map(|s| s.0).collect::<Vec<_>>(), [1, 0]);
    assert!(close(now[0].2, 3.0) && close(now[1].2, 5.0) && close(now[1].1, 3.0 - CARRY_FADE));
    // Trimming open does the same: no hole while a take chosen before has audio.
    trim_end(&mut row, 20, 9.0, &[30.0; 2]);
    assert!(close(sources(&row)[1].2, 9.0));
}

#[test]
fn moving_a_comp_changes_what_it_plays_only_by_a_shift() {
    let (mut p, id) = project();
    let before = eval_item(p.item(0, id).unwrap());
    let contents = p.item(0, id).unwrap().content.clone();
    move_to(&mut p.tracks[0].items, id, 13.25);
    let it = p.item(0, id).unwrap();
    assert!(spans_close(&eval_item(it), &shifted(&before, 3.25)));
    assert_eq!(it.content, contents, "nothing inside a comp knows where the comp is");
}

#[test]
fn slipping_a_comp_slides_takes_and_transitions_together_under_fixed_edges() {
    let (mut p, id) = project();
    let before = p.item(0, id).unwrap().clone();
    let went = slip(&mut p.tracks[0].items, id, 1.5, &[30.0; 4]);
    assert!(close(went, 1.5));
    let after = p.item(0, id).unwrap().clone();
    assert_eq!((after.start, after.len), (before.start, before.len), "the edges stay");
    assert_eq!(after.content, before.content, "slip changes the offset and nothing inside");
    let mut rng = Rng(3);
    for _ in 0..200 {
        // What was heard at t is heard 1.5 s later, where both are inside the comp.
        let t = rng.between(10.0, 24.5);
        let (a, b) = (heard_item(&before, t, &tone), heard_item(&after, t + 1.5, &tone));
        assert!((a - b).abs() < 1e-9, "at {t}: {a} then {b}");
    }
    // The transition from A to B was at 13 on the timeline and is at 14.5 now.
    let c = after.comp().unwrap();
    assert!(close(after.from_content(c.transitions[0].at), 14.5));
    // The take at the start is "extended": the comp now starts 1.5 s earlier in take A.
    assert!(close(eval_item(&after)[0].src_start, eval_item(&before)[0].src_start - 1.5));
    assert_plays_what_is_heard(&p, &mut rng, "slipped");
}

#[test]
fn slip_there_and_back_is_the_identity_and_stops_where_the_takes_end() {
    let (mut p, id) = project();
    let before = p.clone();
    let lens = [30.0; 4];
    let went = slip(&mut p.tracks[0].items, id, 0.7, &lens);
    slip(&mut p.tracks[0].items, id, -went, &lens);
    assert!(same(p.item(0, id).unwrap(), before.item(0, id).unwrap()));
    // The takes run from local 0 to 20 and the comp shows 2 to 18: two seconds each way.
    assert!(close(slip(&mut p.tracks[0].items, id, 9.0, &lens), 2.0));
    assert!(close(slip(&mut p.tracks[0].items, id, -9.0, &lens), -4.0));
}

#[test]
fn trimming_a_comp_reveals_and_hides_its_takes_like_an_item_its_source() {
    let (mut p, id) = project();
    let before = p.item(0, id).unwrap().clone();
    let lens = [30.0; 4];
    trim_start(&mut p.tracks[0].items, id, 12.0, &lens);
    trim_end(&mut p.tracks[0].items, id, 40.0, &lens);
    let after = p.item(0, id).unwrap().clone();
    assert!(close(after.start, 12.0) && close(after.offset, 4.0));
    assert!(close(after.end(), 28.0), "opens no further than the takes go (local 20)");
    assert_eq!(after.content, before.content);
    let mut rng = Rng(5);
    for _ in 0..200 {
        let t = rng.between(12.0, 26.0);
        assert!(
            (heard_item(&before, t, &tone) - heard_item(&after, t, &tone)).abs() < 1e-9,
            "what stays in view plays as it did"
        );
    }
    trim_start(&mut p.tracks[0].items, id, 0.0, &lens);
    assert!(close(p.item(0, id).unwrap().start, 8.0), "and no further back than local 0");
}

#[test]
fn split_then_glue_is_the_identity_also_on_a_transition() {
    for at in [14.0, 13.0, 13.02, 18.0, 23.0] {
        let (mut p, id) = project();
        let before = p.item(0, id).unwrap().clone();
        let mut next = p.next_id;
        let right = split(&mut p.tracks[0].items, id, at, &mut next).unwrap();
        assert_eq!(p.check(), Ok(()));
        let both: f64 = [id, right].iter().map(|i| heard_item(p.item(0, *i).unwrap(), at + 0.5, &tone)).sum();
        assert!((both - heard_item(&before, at + 0.5, &tone)).abs() < 1e-9);
        glue(&mut p.tracks[0].items, id, right).unwrap();
        let after = p.item(0, id).unwrap();
        assert!(same(after, &before), "split at {at}:\n{after:#?}\n{before:#?}");
    }
}

#[test]
fn split_then_glue_of_a_plain_item_is_the_identity() {
    let mut row = vec![Item::audio(1, "a", 0, 2.0, 6.0, 1.0)];
    row[0].fade_in = 0.5;
    row[0].fade_out = 0.25;
    let before = row[0].clone();
    let mut next = 2;
    let right = split(&mut row, 1, 4.5, &mut next).unwrap();
    assert_eq!((row[0].fade_out, row[1].fade_in), (0.0, 0.0), "a cut has no fades");
    glue(&mut row, 1, right).unwrap();
    assert!(same(&row[0], &before));
}

#[test]
fn a_split_cuts_every_take_and_each_half_holds_its_side() {
    let (mut p, id) = project();
    let before = p.item(0, id).unwrap().clone();
    let mut next = p.next_id;
    // Timeline 17 is local 9: A and B run across it, C ended at 8.
    let right = split(&mut p.tracks[0].items, id, 17.0, &mut next).unwrap();
    let (l, r) = (p.item(0, id).unwrap().comp().unwrap().clone(), p.item(0, right).unwrap().comp().unwrap().clone());
    let bounds =
        |c: &Comp| c.takes.iter().map(|t| t.items.iter().map(|i| (i.start, i.end())).collect::<Vec<_>>()).collect::<Vec<_>>();
    assert_eq!(bounds(&l), [vec![(0.0, 9.0)], vec![(0.0, 9.0)], vec![(2.0, 8.0)]]);
    assert_eq!(bounds(&r), [vec![(9.0, 20.0)], vec![(9.0, 20.0)], vec![]], "nothing is in both halves");
    assert_eq!((l.transitions.clone(), l.first), (before.comp().unwrap().transitions.clone(), before.comp().unwrap().first));
    assert_eq!(r.transitions, l.transitions, "both keep the whole choice; past a half's edge it is dormant");
    // The two halves play what the whole played.
    let mut rng = Rng(6);
    for _ in 0..300 {
        let t = rng.between(10.0, 26.0);
        assert!((heard_row(&p.tracks[0].items, t, &tone) - heard_item(&before, t, &tone)).abs() < 1e-9, "at {t}");
    }
    // One half moves alone.
    let left_before = p.item(0, id).unwrap().clone();
    let right_before = eval_item(p.item(0, right).unwrap());
    move_to(&mut p.tracks[0].items, right, 20.0);
    assert_eq!(p.item(0, id).unwrap(), &left_before);
    assert!(spans_close(&eval_item(p.item(0, right).unwrap()), &shifted(&right_before, 3.0)));
    // A cut piece can be trimmed back out over the cut, as a plain item's can; the comp's
    // own edge opens no further than what its takes hold.
    let lens = [30.0; 4];
    trim_start(&mut p.tracks[0].items, right, 0.0, &lens);
    assert!(close(p.item(0, right).unwrap().offset, 9.0));
    let c = p.comp_mut(0, right).unwrap();
    let piece = c.takes[0].items[0].id;
    trim_start(&mut c.takes[0].items, piece, 7.0, &lens);
    assert!(close(c.takes[0].items[0].offset, 8.0), "the source is still there behind the cut");
    trim_start(&mut p.tracks[0].items, right, 0.0, &lens);
    assert!(close(p.item(0, right).unwrap().offset, 7.0));
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn an_edit_inside_one_half_of_a_split_comp_does_not_reach_the_other() {
    let (mut p, id) = project();
    let mut next = p.next_id;
    let right = split(&mut p.tracks[0].items, id, 17.0, &mut next).unwrap();
    let left_before = p.item(0, id).unwrap().clone();
    let c = p.comp_mut(0, right).unwrap();
    let take = c.takes[0].id;
    let inner = c.takes[0].items[0].id;
    move_to(&mut c.takes[0].items, inner, 3.0);
    c.swipe(take, 11.0, 13.0);
    assert_eq!(p.item(0, id).unwrap(), &left_before);
}

#[test]
fn stretching_a_comp_keeps_its_takes_in_phase() {
    // Two takes of the same audio at the same place, hard cuts between them: however the
    // comp is slipped and stretched, it must play as that audio uncut.
    let (a, b) = (1, 2);
    let mut comp = Comp {
        takes: Vec::new(),
        first: a,
        transitions: [3.1, 4.7, 9.33, 12.0]
            .iter()
            .enumerate()
            .map(|(n, at)| Transition { at: *at, take: if n % 2 == 0 { b } else { a }, fade: 0.0 })
            .collect(),
    };
    comp.add_take(a, "a").items.push(Item::audio(10, "a", 0, 0.0, 20.0, 0.5));
    comp.add_take(b, "b").items.push(Item::audio(11, "b", 0, 0.0, 20.0, 0.5));
    let item = |content| Item {
        id: 20,
        name: "c".into(),
        start: 4.0,
        len: 14.0,
        offset: 1.0,
        rate: 1.0,
        gain: 1.0,
        fade_in: 0.0,
        fade_out: 0.0,
        muted: false,
        content,
    };
    let mut cut = vec![item(Content::Comp(comp))];
    let mut whole = vec![item(Content::Audio { source: 0 })];
    whole[0].offset = 1.5;
    for row in [&mut cut, &mut whole] {
        slip(row, 20, 0.37, &[30.0]);
        stretch_end(row, 20, 15.123);
        stretch_start(row, 20, 2.9);
    }
    let (spans, one) = (eval_row(&cut), eval_row(&whole));
    assert_eq!(spans.len(), 5);
    assert!((spans[0].rate - one[0].rate).abs() < 1e-12 && spans[0].rate != 1.0);
    // To the sample: at 48 kHz every output frame reads the same source position.
    let bank =
        Bank { sources: vec![Source::new("s", 48_000.0, (0..48_000 * 20).map(|n| ((n as f64) * 0.01).sin() as f32).collect())] };
    let (x, y) = (render(&spans, &bank, 48_000.0, 2.0, 48_000 * 14), render(&one, &bank, 48_000.0, 2.0, 48_000 * 14));
    let worst = x.iter().zip(&y).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(worst < 1e-4, "the cut comp and the uncut audio differ by {worst}");
    assert!(x.iter().any(|v| v.abs() > 0.5));
}

#[test]
fn two_comps_side_by_side_crossfade_like_any_two_items() {
    let (p, _) = project();
    let spans = p.played(1);
    let (left, right) = (p.tracks[1].items[0].id, p.tracks[1].items[1].id);
    // They overlap from 7.5 to 8: equal power in the middle.
    let at = |id: Id, t: f64| {
        spans.iter().filter(|s| s.item == id && s.out_start <= t && t < s.out_end).map(|s| s.amp(t)).fold(0.0, f32::max)
    };
    let (a, b) = (at(left, 7.75), at(right, 7.75));
    assert!((a * a + b * b - 1.0).abs() < 1e-5 && (a - b).abs() < 1e-5, "{a} {b}");
    assert!((at(left, 7.0) - 1.0).abs() < 1e-6 && (at(right, 8.5) - 1.0).abs() < 1e-6);
}

#[test]
fn an_item_dropped_on_its_neighbours_crossfades_covers_or_cuts() {
    let mut next = 10;
    let row = || {
        vec![Item::audio(1, "a", 0, 0.0, 4.0, 0.0), Item::audio(2, "b", 1, 6.0, 4.0, 0.0), Item::audio(3, "c", 2, 12.0, 1.0, 0.0)]
    };
    // Partly over: both stay, and the overlap is the crossfade.
    let mut r = row();
    move_to(&mut r, 2, 3.0);
    resolve(&mut r, 2, &mut next);
    assert_eq!(r.len(), 3);
    assert_eq!(eval_row(&r)[1].envs, [Env { from: 3.0, to: 4.0 }]);
    // Wholly over a shorter one: that one goes.
    let mut r = row();
    move_to(&mut r, 2, 10.0);
    resolve(&mut r, 2, &mut next);
    assert_eq!(r.iter().map(|i| i.id).collect::<Vec<_>>(), [1, 2]);
    // Inside a longer one: that one is cut around it.
    let mut r = row();
    move_to(&mut r, 3, 7.0);
    resolve(&mut r, 3, &mut next);
    let mut bounds: Vec<(f64, f64)> = r.iter().map(|i| (i.start, i.end())).collect();
    bounds.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(bounds, [(0.0, 4.0), (6.0, 7.0), (7.0, 8.0), (8.0, 10.0)]);
}

// ---- inside the comp ---------------------------------------------------------------------

#[test]
fn no_edit_of_a_takes_item_moves_a_transition() {
    let (mut p, id) = project();
    let before = p.item(0, id).unwrap().comp().unwrap().transitions.clone();
    let lens = [30.0; 4];
    let mut next = p.next_id;
    let c = p.comp_mut(0, id).unwrap();
    let inner = c.takes[1].items[0].id;
    let (a, b) = (c.takes[0].id, c.takes[1].id);
    // Moved six seconds later, B has nothing from local 5 to 6, where it is chosen: A,
    // chosen before it, carries on over the gap. That is what a move can do and a slip not.
    move_to(&mut c.takes[1].items, inner, 6.0);
    assert_eq!(c.transitions, before);
    assert_eq!((c.playing_at(5.5), c.playing_at(6.5)), (Some(a), Some(b)));
    move_to(&mut c.takes[1].items, inner, 0.0);
    let row = &mut c.takes[1].items;
    trim_end(row, inner, 9.0, &lens);
    slip(row, inner, 0.3, &lens);
    toggle_mute(row, inner);
    toggle_mute(row, inner);
    stretch_end(row, inner, 9.5);
    let right = split(row, inner, 8.0, &mut next).unwrap();
    delete(row, right);
    assert_eq!(c.transitions, before);
    // B is chosen from local 5 to 10 and has audio to 8 only: A, chosen before it,
    // carries on from there, also through the stretch where C is chosen and has nothing.
    let spans = eval_item(p.item(0, id).unwrap());
    let b: Vec<(f64, f64)> = spans.iter().filter(|s| s.source == 1).map(|s| (s.out_start, s.out_end)).collect();
    assert_eq!(b, [(12.95, 16.0)]);
    assert!(spans.iter().any(|s| s.source == 0 && close(s.out_start, 16.0 - CARRY_FADE) && close(s.out_end, 26.0)));
    assert_eq!(p.check(), Ok(()));
    assert_plays_what_is_heard(&p, &mut Rng(11), "after edits inside");
}

#[test]
fn a_swipe_makes_a_take_play_over_a_stretch_and_leaves_the_rest() {
    let (mut p, id) = project();
    let c = p.comp_mut(0, id).unwrap();
    let (a, b, t3) = (c.takes[0].id, c.takes[1].id, c.takes[2].id);
    c.swipe(a, 7.0, 12.0);
    let plan: Vec<(f64, Id)> = c.transitions.iter().map(|t| (t.at, t.take)).collect();
    assert_eq!(plan, [(5.0, b), (7.0, a), (12.0, t3), (15.0, a)]);
    assert_eq!(c.transitions[3].fade, 0.2, "a transition the swipe did not reach keeps its crossfade");
    // Swiping what already plays changes nothing; swiping to the ends leaves one take.
    let before = c.clone();
    c.swipe(a, 8.0, 9.0);
    assert_eq!(*c, before);
    c.swipe(b, f64::NEG_INFINITY, f64::INFINITY);
    assert_eq!((c.first, c.transitions.len()), (b, 0));
}

#[test]
fn switching_a_stretch_and_moving_a_transition_touch_no_audio() {
    let (mut p, id) = project();
    let c = p.comp_mut(0, id).unwrap();
    let takes = c.takes.clone();
    let a = c.takes[0].id;
    c.switch(12.0, a);
    assert_eq!(
        c.transitions.iter().map(|t| t.at).collect::<Vec<_>>(),
        [5.0, 10.0],
        "C's stretch went to A, which runs on into the next"
    );
    c.move_transition(1, 3.0);
    assert!(close(c.transitions[1].at, 5.0 + MIN_LEN), "a transition stops at the one before it");
    c.set_fade(0, 0.5);
    assert_eq!(c.takes, takes);
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn removing_a_take_lets_the_choice_before_carry_on_and_the_last_but_one_collapses_the_comp() {
    let (mut p, id) = project();
    let c = p.comp_mut(0, id).unwrap();
    let (a, b, t3) = (c.takes[0].id, c.takes[1].id, c.takes[2].id);
    assert_eq!(p.remove_take(0, id, t3), Some(false));
    let c = p.comp_mut(0, id).unwrap();
    assert_eq!(c.transitions.iter().map(|t| (t.at, t.take)).collect::<Vec<_>>(), [(5.0, b), (15.0, a)]);
    p.item_mut(0, id).unwrap().gain = 0.5;
    p.item_mut(0, id).unwrap().fade_in = 1.0;
    // One take left: not a comp any more, but that take's item inside the comp's edges,
    // with the comp's gain and fade worked into it.
    assert_eq!(p.remove_take(0, id, a), Some(true));
    assert_eq!(p.check(), Ok(()));
    let items = &p.tracks[0].items;
    assert!(items.iter().all(|i| i.comp().is_none()) && items.len() == 2);
    let x = &items[0];
    assert_eq!((x.start, x.end(), x.offset, x.gain, x.fade_in), (10.0, 26.0, 4.0, 0.5, 1.0));
    assert_eq!(x.content, Content::Audio { source: 1 });
    // Record over it and it is a comp again.
    let again = p.record(0, 12.0, 2.0, 3).unwrap();
    assert_eq!(p.item(0, again).unwrap().comp().unwrap().takes.len(), 2);
    assert_eq!(p.check(), Ok(()));
}

// ---- recording, flattening, gluing ---------------------------------------------------------

#[test]
fn recording_over_a_plain_item_wraps_both_in_a_comp_of_two_equal_takes() {
    let mut p = Project {
        tracks: vec![Track { name: "t".into(), items: vec![Item::audio(1, "old", 0, 4.0, 6.0, 0.0)] }],
        source_lens: vec![30.0; 2],
        next_id: 2,
    };
    let before = p.clone();
    let id = p.record(0, 8.0, 4.0, 1).unwrap();
    let it = p.item(0, id).unwrap();
    assert_eq!((it.start, it.end()), (4.0, 12.0), "the comp covers the old item and the overhang of the recording");
    let c = it.comp().unwrap();
    assert_eq!(c.takes.len(), 2);
    assert_eq!(c.takes[0].items[0], before.tracks[0].items[0], "the old item is a take's item, exactly as it was");
    // Outside the recording the old item plays as before; over it, the new take.
    for t in [4.5, 7.9] {
        assert!((heard_row(&p.tracks[0].items, t, &tone) - heard_row(&before.tracks[0].items, t, &tone)).abs() < 1e-9);
    }
    let spans = p.played(0);
    assert!(spans.iter().any(|s| s.source == 1 && s.out_end == 12.0));
    assert_eq!(
        value(&spans, 9.0, &tone),
        value(&spans.iter().filter(|s| s.source == 1).cloned().collect::<Vec<_>>(), 9.0, &tone)
    );
    // Either take can go and the other is all there is: neither is the main one.
    for n in 0..2 {
        let mut q = p.clone();
        let take = q.item(0, id).unwrap().comp().unwrap().takes[n].id;
        assert_eq!(q.remove_take(0, id, take), Some(true));
        assert_eq!(q.tracks[0].items.iter().map(|i| i.content.clone()).collect::<Vec<_>>(), [Content::Audio { source: 1 - n }]);
        assert_eq!(q.check(), Ok(()));
    }
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn recording_over_a_comp_adds_a_take_and_grows_it_as_far_as_its_neighbour() {
    let (mut p, id) = project();
    let before = p.item(0, id).unwrap().clone();
    // The comp ends at 26, a plain item starts at 30: record 24 to 32.
    assert_eq!(p.record(0, 24.0, 8.0, 3), Some(id));
    let it = p.item(0, id).unwrap();
    assert_eq!((it.start, it.end()), (10.0, 30.0));
    let c = it.comp().unwrap();
    assert_eq!(c.takes.len(), 4);
    assert_eq!(
        c.takes[3].items[0].end(),
        before.to_content(32.0),
        "the whole recording is in the take, past the comp's edge too"
    );
    assert_eq!(c.take_at(before.to_content(25.0)), c.takes[3].id);
    assert_eq!(c.takes[..3], before.comp().unwrap().takes[..], "the other takes are untouched");
    assert_eq!(p.check(), Ok(()));
    assert_plays_what_is_heard(&p, &mut Rng(2), "recorded over a comp");
}

#[test]
fn a_recording_into_a_stretched_comp_plays_at_its_own_speed() {
    let (mut p, id) = project();
    stretch_end(&mut p.tracks[0].items, id, 22.0);
    p.record(0, 12.0, 2.0, 3);
    let spans = p.played(0);
    let rec = spans.iter().find(|s| s.source == 3 && s.item == id).unwrap();
    assert!(
        close(rec.rate, 1.0) && close(rec.src_start, 0.0) && close(rec.out_start, 12.0) && close(rec.out_end, 14.0),
        "{rec:?}"
    );
}

#[test]
fn recording_on_empty_track_is_a_plain_item() {
    let (mut p, _) = project();
    let id = p.record(0, 40.0, 2.0, 1).unwrap();
    assert!(p.item(0, id).unwrap().comp().is_none());
}

#[test]
fn flattening_a_comp_leaves_plain_items_that_play_the_same() {
    let (mut p, id) = project();
    p.item_mut(0, id).unwrap().gain = 0.5;
    stretch_end(&mut p.tracks[0].items, id, 24.0);
    let before = p.clone();
    let mut next = p.next_id;
    assert!(flatten(&mut p.tracks[0].items, id, &mut next));
    assert!(p.tracks[0].items.iter().all(|i| i.comp().is_none()));
    assert_eq!(p.tracks[0].items.len(), 4, "A, B, A and the plain item beside it");
    assert_eq!(p.check(), Ok(()));
    let mut rng = Rng(9);
    for _ in 0..400 {
        let t = rng.between(9.0, 27.0);
        let (a, b) = (heard_row(&before.tracks[0].items, t, &tone), heard_row(&p.tracks[0].items, t, &tone));
        assert!((a - b).abs() < 1e-6, "at {t}: the comp played {a}, the items play {b}");
    }
}

#[test]
fn gluing_two_comps_that_were_never_one_joins_their_rows_by_order() {
    let (mut p, _) = project();
    let row = &mut p.tracks[1].items;
    let (left, right) = (row[0].id, row[1].id);
    assert!(glue(row, left, right).is_err(), "they overlap: they do not touch");
    trim_start(row, right, 8.0, &[30.0; 4]);
    let before = row.clone();
    assert_eq!(glue(row, left, right), Ok(left));
    assert_eq!(row.len(), 1);
    let c = row[0].comp().unwrap();
    assert_eq!(c.takes.len(), 3, "first row with first row, and so on: the comp does not double its rows");
    assert_eq!(c.takes[0].items.len(), 2, "the two comps' first takes share a row, each on its side of the join");
    let mut rng = Rng(4);
    for _ in 0..300 {
        let t = rng.between(0.0, 16.5);
        let (a, b) = (heard_row(&before, t, &tone), heard_row(row, t, &tone));
        assert!((a - b).abs() < 1e-9, "at {t}: {a} before, {b} glued");
    }
    assert_eq!(p.check(), Ok(()));
}

#[test]
fn a_plain_item_glued_to_a_comp_becomes_an_item_of_the_take_playing_at_the_join() {
    for plain_first in [true, false] {
        let (mut p, id) = project();
        let comp = p.item(0, id).unwrap().clone();
        let a = comp.comp().unwrap().takes[0].id;
        let (start, plain) = if plain_first { (7.0, p.id()) } else { (26.0, p.id()) };
        let mut item = Item::audio(plain, "plain", 3, start, 3.0, 1.0);
        item.fade_in = 0.5;
        item.gain = 0.5;
        p.tracks[0].items.push(item);
        let before = p.tracks[0].items.clone();
        let (first, second) = if plain_first { (plain, id) } else { (id, plain) };
        assert_eq!(glue(&mut p.tracks[0].items, first, second), Ok(id));
        let it = p.item(0, id).unwrap();
        assert_eq!((it.start, it.end()), if plain_first { (7.0, 26.0) } else { (10.0, 29.0) });
        let c = it.comp().unwrap();
        assert_eq!(c.takes.len(), 3, "no new row");
        // A plays at both edges of this comp: the plain item is on A's row.
        assert!(c.take(a).unwrap().items.iter().any(|i| i.content == Content::Audio { source: 3 }));
        let mut rng = Rng(12);
        for _ in 0..300 {
            let t = rng.between(6.0, 30.0);
            let (x, y) = (heard_row(&before, t, &tone), heard_row(&p.tracks[0].items, t, &tone));
            assert!((x - y).abs() < 1e-6, "plain first {plain_first}, at {t}: {x} before, {y} glued");
        }
        assert_eq!(p.check(), Ok(()));
    }
}

// ---- the mixer ------------------------------------------------------------------------------

#[test]
fn the_mixer_renders_exactly_what_played_says() {
    let (mut p, id) = project();
    p.item_mut(0, id).unwrap().fade_in = 1.0;
    stretch_end(&mut p.tracks[0].items, id, 23.0);
    let rate = 2_000.0;
    let bank = Bank {
        sources: (0..4).map(|k| Source::new("s", rate, (0..60_000).map(|n| tone(k, n as f64 / rate) as f32).collect())).collect(),
    };
    let from_bank = |source: usize, at: f64| bank.sources[source].at(at) as f64;
    for track in 0..2 {
        let out = render(&p.played(track), &bank, rate, 1.0, 40 * 2_000);
        assert!(out.iter().any(|v| v.abs() > 0.3));
        for (n, v) in out.iter().enumerate().step_by(7) {
            let t = 1.0 + n as f64 / rate;
            let want = heard_row(&p.tracks[track].items, t, &from_bank);
            assert!((*v as f64 - want).abs() < 2e-4, "track {track} at {t}: rendered {v}, heard {want}");
        }
    }
    // In blocks, as the device asks for it, it is the same sound.
    let spans = p.played(0);
    let whole = render(&spans, &bank, rate, 9.0, 4096);
    let mut blocks = Vec::new();
    for n in 0..8 {
        blocks.extend(render(&spans, &bank, rate, 9.0 + (n * 512) as f64 / rate, 512));
    }
    let worst = whole.iter().zip(&blocks).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(worst < 1e-4, "{worst}");
}

// ---- any sequence of operations ----------------------------------------------------------------

type OnItem<'a> = dyn FnMut(&mut Vec<Item>, Id, &Item, &mut Id) + 'a;

fn random_op(p: &mut Project, rng: &mut Rng) -> String {
    let lens = p.source_lens.clone();
    let track = rng.pick(p.tracks.len());
    if p.tracks[track].items.is_empty() {
        p.record(track, rng.between(0.0, 20.0), 3.0, rng.pick(4));
        return "record on an empty track".into();
    }
    let n = rng.pick(p.tracks[track].items.len());
    let it = p.tracks[track].items[n].clone();
    let id = it.id;
    let mut next = p.next_id;
    let others: Vec<Item> = p.tracks.iter().flat_map(|t| &t.items).filter(|i| i.id != id).cloned().collect();
    let mut inside = false;
    let op = rng.pick(22);
    let said = match op {
        0 => {
            let before = eval_item(&it);
            let to = rng.between(0.0, 30.0);
            move_to(&mut p.tracks[track].items, id, to);
            assert!(
                spans_close(&eval_item(p.item(track, id).unwrap()), &shifted(&before, to - it.start)),
                "a move is only a shift"
            );
            resolve(&mut p.tracks[track].items, id, &mut next);
            "move"
        }
        1 => {
            trim_start(&mut p.tracks[track].items, id, it.start + rng.between(-3.0, 3.0), &lens);
            resolve(&mut p.tracks[track].items, id, &mut next);
            "trim start"
        }
        2 => {
            trim_end(&mut p.tracks[track].items, id, it.end() + rng.between(-3.0, 3.0), &lens);
            resolve(&mut p.tracks[track].items, id, &mut next);
            "trim end"
        }
        3 => {
            let row = &mut p.tracks[track].items;
            let went = slip(row, id, rng.between(-4.0, 4.0), &lens);
            let there = row[n].clone();
            let back = slip(row, id, -went, &lens);
            // An item that shows more than its contents hold (a comp whose takes were cut
            // back inside) slips only towards them: there the way back is closed.
            let (a, b) = extent(&it, &lens).unwrap_or((0.0, 0.0));
            let within = it.offset >= a - 1e-9 && it.offset + it.len * it.rate <= b + 1e-9;
            assert!(!within || (close(back, -went) && same(&row[n], &it)), "slip there and back");
            row[n] = there;
            "slip"
        }
        4 => {
            stretch_end(&mut p.tracks[track].items, id, it.end() + rng.between(-2.0, 2.0));
            resolve(&mut p.tracks[track].items, id, &mut next);
            "stretch end"
        }
        5 => {
            stretch_start(&mut p.tracks[track].items, id, it.start + rng.between(-2.0, 2.0));
            resolve(&mut p.tracks[track].items, id, &mut next);
            "stretch start"
        }
        6 => {
            let row = &mut p.tracks[track].items;
            let at = rng.between(it.start, it.end());
            if let Some(right) = split(row, id, at, &mut next) {
                let halves = row.clone();
                glue(row, id, right).unwrap();
                // A fade longer than its half is cut down to it by the split: the one case
                // in which glue does not give the item back.
                // (The same goes for an item of a take that the split of a comp cuts.)
                let cut = it.to_content(at);
                let inner = it.comp().into_iter().flat_map(|c| &c.takes).flat_map(|t| &t.items);
                let inner_fit = inner
                    .filter(|i| i.start < cut && cut < i.end())
                    .all(|i| i.fade_in <= cut - i.start && i.fade_out <= i.end() - cut);
                let fits = inner_fit && it.fade_in <= at - it.start && it.fade_out <= it.end() - at;
                assert!(!fits || same(&row[n], &it), "split at {at} then glue:\n{:#?}\n{it:#?}", row[n]);
                *row = halves;
            }
            "split"
        }
        7 if rng.next() < 0.4 => {
            // Mute and unmute: what plays is what played, and nothing else changed.
            let items = p.tracks[track].items.clone();
            toggle_mute(&mut p.tracks[track].items, id);
            let mut back = p.tracks[track].items.clone();
            toggle_mute(&mut back, id);
            assert_eq!(back, items);
            let muted = if it.muted { &items } else { &p.tracks[track].items };
            assert!(eval_row(muted).iter().all(|s| s.item != id || s.muted), "a muted item plays nothing");
            let others = |row: &[Item]| eval_row(row).into_iter().filter(|s| s.item != id).collect::<Vec<_>>();
            assert_eq!(others(&items), others(&p.tracks[track].items), "muting changed what another item plays");
            "mute or unmute"
        }
        7 => {
            set_fade_in(&mut p.tracks[track].items, id, rng.between(0.0, 2.0));
            set_fade_out(&mut p.tracks[track].items, id, rng.between(0.0, 2.0));
            set_gain(&mut p.tracks[track].items, id, rng.between(0.2, 1.5) as f32);
            "fades and gain"
        }
        8 => {
            p.next_id = next;
            p.record(track, rng.between(0.0, 30.0), rng.between(0.5, 5.0), rng.pick(4));
            next = p.next_id;
            "record"
        }
        9 => {
            if p.tracks[track].items.len() > 3 {
                delete(&mut p.tracks[track].items, id);
            }
            "delete"
        }
        10 if rng.next() < 0.3 => {
            flatten(&mut p.tracks[track].items, id, &mut next);
            "flatten"
        }
        21 => {
            let take = p.tracks[track].items[n].comp().map(|c| c.takes[rng.pick(c.takes.len())].id);
            if let Some(take) = take {
                p.next_id = next;
                p.remove_take(track, id, take);
                next = p.next_id;
            }
            "remove a take"
        }
        _ => {
            // Inside the comp, if it is one.
            let Some(c) = p.tracks[track].items[n].comp_mut() else { return "nothing".into() };
            inside = true;
            let k = rng.pick(c.takes.len());
            let take = c.takes[k].id;
            let (a, b) = (rng.between(-2.0, 22.0), rng.between(-2.0, 22.0));
            let transitions = c.transitions.clone();
            let takes = c.takes.clone();
            let mut on_item = |f: &mut OnItem| {
                if !c.takes[k].items.is_empty() {
                    let m = ((a.abs() * 7.0) as usize) % c.takes[k].items.len();
                    let x = c.takes[k].items[m].clone();
                    f(&mut c.takes[k].items, x.id, &x, &mut next);
                    resolve(&mut c.takes[k].items, x.id, &mut next);
                }
                assert_eq!(c.transitions, transitions, "an edit of a take's item moved a transition");
            };
            match op {
                10 | 11 => {
                    on_item(&mut |row, id, _, _| move_to(row, id, a));
                    "inside: move"
                }
                12 => {
                    on_item(&mut |row, id, x, _| trim_start(row, id, x.start + b / 10.0, &lens));
                    on_item(&mut |row, id, x, _| trim_end(row, id, x.end() - a / 10.0, &lens));
                    "inside: trim"
                }
                13 => {
                    on_item(&mut |row, id, x, next| {
                        split(row, id, x.start + x.len * 0.4, next);
                    });
                    "inside: split"
                }
                14 => {
                    on_item(&mut |row, id, x, _| {
                        slip(row, id, b - 10.0, &lens);
                        stretch_end(row, id, x.end() + 0.5);
                        set_fade_in(row, id, 0.3);
                    });
                    "inside: slip, stretch, fade"
                }
                15 if b > 10.0 => {
                    on_item(&mut |row, id, _, _| {
                        if row.len() > 1 {
                            delete(row, id)
                        }
                    });
                    "inside: delete an item"
                }
                15 => {
                    on_item(&mut |row, id, _, _| toggle_mute(row, id));
                    c.takes[k].muted = a > 15.0;
                    "inside: mute an item or the take"
                }
                16..=18 => {
                    c.swipe(take, a, b);
                    assert_eq!(c.takes, takes, "a swipe touched audio");
                    "swipe"
                }
                19 => {
                    if !c.transitions.is_empty() {
                        let i = rng.pick(c.transitions.len());
                        c.move_transition(i, a);
                        c.set_fade(i, b.abs() / 10.0);
                    }
                    assert_eq!(c.takes, takes, "a transition touched audio");
                    "move a transition, set its crossfade"
                }
                _ => {
                    c.switch(a, take);
                    "switch a stretch"
                }
            }
        }
    };
    p.next_id = next;
    if inside {
        let now: Vec<Item> = p.tracks.iter().flat_map(|t| &t.items).filter(|i| i.id != id).cloned().collect();
        assert_eq!(now, others, "{said} inside one comp changed another item");
    }
    said.to_string()
}

#[test]
fn the_invariants_hold_and_played_is_what_is_heard_after_any_sequence_of_operations() {
    for seed in 1..=40u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let (mut p, _) = project();
        let mut log = Vec::new();
        for step in 0..120 {
            let said = random_op(&mut p, &mut rng);
            log.push(said.clone());
            if let Err(e) = p.check() {
                panic!("seed {seed} step {step} ({said}): {e}\n{log:?}");
            }
            assert_plays_what_is_heard(&p, &mut rng, &format!("seed {seed} step {step} ({said})"));
        }
    }
}

#[test]
fn a_folder_of_wav_files_becomes_the_takes_of_the_first_comp() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a_folder_of_wav_files");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, channels, secs) in [("b second", 2u16, 6.0), ("a first", 1, 9.0), ("c third", 1, 3.0)] {
        let spec = hound::WavSpec { channels, sample_rate: 44_100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(dir.join(format!("{name}.wav")), spec).unwrap();
        for n in 0..(secs * 44_100.0) as usize * channels as usize {
            w.write_sample(((n as f32 * 0.01).sin() * 16_000.0) as i16).unwrap();
        }
        w.finalize().unwrap();
    }
    let bank = Bank::from_folder(&dir).unwrap();
    let names: Vec<&str> = bank.sources.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["a first", "b second", "c third"]);
    assert!((bank.sources[1].len() - 6.0).abs() < 1e-3, "stereo is mixed to mono, not read as twice as long");
    assert!(bank.sources[0].samples.iter().any(|s| s.abs() > 0.4));
    let p = moody_comps_spike::demo::project(&bank, true);
    assert_eq!(p.check(), Ok(()));
    let comp = p.tracks[0].items[0].comp().unwrap();
    assert_eq!(comp.takes.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), names);
    assert!(!p.played(0).is_empty());
    assert!(Bank::from_folder(&dir.join("nothing here")).is_err());
}

#[test]
fn a_muted_item_take_or_comp_is_silent_in_place_and_unmuting_brings_back_what_was_heard() {
    let (mut p, id) = project();
    let before = p.clone();
    let played = p.played(0);
    let c = p.comp_mut(0, id).unwrap();
    let (b, inner) = (c.takes[1].id, c.takes[1].items[0].id);
    // An item of take B: B is silent where it would play (local 5 to 15, timeline 13 to
    // 23), and A does not carry on instead.
    toggle_mute(&mut c.takes[1].items, inner);
    assert_eq!(c.playing_at(7.0), Some(b), "it still holds its place");
    assert_eq!((c.transitions.clone(), c.takes[0].clone(), c.takes[2].clone()), {
        let o = before.item(0, id).unwrap().comp().unwrap();
        (o.transitions.clone(), o.takes[0].clone(), o.takes[2].clone())
    });
    let now = p.played(0);
    assert!(now.iter().all(|s| s.source != 1));
    assert_eq!(value(&now, 18.0, &tone), 0.0);
    assert_eq!(value(&now, 11.0, &tone), value(&played, 11.0, &tone), "the rest plays as it did");
    assert_plays_what_is_heard(&p, &mut Rng(21), "an item of a take muted");
    let c = p.comp_mut(0, id).unwrap();
    toggle_mute(&mut c.takes[1].items, inner);
    assert_eq!(p, before);
    // A whole take.
    p.comp_mut(0, id).unwrap().takes[0].muted = true;
    assert!(p.played(0).iter().all(|s| s.source != 0));
    assert_eq!(p.played(0).iter().map(|s| s.source).collect::<Vec<_>>(), [1, 3], "B, and the plain item beside the comp");
    assert_plays_what_is_heard(&p, &mut Rng(22), "a take muted");
    p.comp_mut(0, id).unwrap().takes[0].muted = false;
    // The comp, and a plain item.
    let plain = p.tracks[0].items[1].id;
    toggle_mute(&mut p.tracks[0].items, id);
    toggle_mute(&mut p.tracks[0].items, plain);
    assert!(p.played(0).is_empty());
    assert_eq!(eval_row(&p.tracks[0].items).len(), played.len(), "muted spans are still there to be drawn");
    assert_plays_what_is_heard(&p, &mut Rng(23), "all muted");
    toggle_mute(&mut p.tracks[0].items, id);
    toggle_mute(&mut p.tracks[0].items, plain);
    assert_eq!(p.played(0), played);
    assert_eq!(p, before);
}
