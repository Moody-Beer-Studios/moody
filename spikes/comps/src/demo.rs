//! The project the spike opens with: four tracks, one for each thing to try.

use crate::audio::Bank;
use crate::model::*;

fn comp_item(id: Id, name: &str, start: f64, len: f64, offset: f64, comp: Comp) -> Item {
    Item {
        id,
        name: name.to_string(),
        start,
        len,
        offset,
        rate: 1.0,
        gain: 1.0,
        fade_in: 0.0,
        fade_out: 0.0,
        muted: false,
        content: Content::Comp(comp),
    }
}

/// With `own` the sources are the owner's files: every one of them becomes a take of the
/// first comp, whole, and the other tracks borrow from them.
pub fn project(bank: &Bank, own: bool) -> Project {
    let lens = bank.lens();
    let n = lens.len();
    let mut p = Project { tracks: Vec::new(), source_lens: lens.clone(), next_id: 1 };
    let src = |k: usize| k % n;
    let fit = |k: usize, len: f64| len.min(lens[src(k)]);

    // 1: a comp of four takes (or of every file given).
    let mut comp = Comp { takes: Vec::new(), first: 0, transitions: Vec::new() };
    let takes = if own { n.min(8) } else { 4 };
    let mut ids = Vec::new();
    for k in 0..takes {
        let take = p.id();
        ids.push(take);
        let name = if own { bank.sources[k].name.clone() } else { format!("Take {}", k + 1) };
        let t = comp.add_take(take, &name);
        if !own && k == 2 {
            // A take with a hole in it: what a comp plays there is silence.
            t.items.push(Item::audio(p.next_id, &name, src(k), 0.0, 7.0, 0.0));
            t.items.push(Item::audio(p.next_id + 1, &name, src(k), 10.0, 8.0, 10.0));
            p.next_id += 2;
        } else {
            t.items.push(Item::audio(p.next_id, &name, src(k), 0.0, fit(k, if own { 600.0 } else { 18.0 }), 0.0));
            p.next_id += 1;
        }
    }
    comp.first = ids[0];
    let whole = comp.extent().map_or(16.0, |(_, b)| b);
    let len = if own { (whole - 1.0).clamp(1.0, 30.0) } else { 16.0 };
    let points: &[(f64, usize)] = &[(4.0, 1), (8.0, 3), (11.0, 2), (14.0, 0)];
    for (at, k) in points {
        let at = at / 16.0 * len + 1.0;
        comp.transitions.push(Transition { at, take: ids[k % ids.len()], fade: DEFAULT_XFADE });
    }
    comp.canonical();
    let id = p.id();
    let mut items = vec![comp_item(id, "Lead", 2.0, len, 1.0, comp)];
    // One file is one take, and a comp of one take is a plain item.
    let mut next = p.next_id;
    collapse(&mut items, &mut next);
    p.next_id = next;
    p.tracks.push(Track { name: "Lead".into(), items });

    // 2: two comps side by side, overlapping half a second: an ordinary item crossfade.
    let mut items = Vec::new();
    for (n, (start, len)) in [(1.0, 8.0), (8.5, 8.5)].into_iter().enumerate() {
        let (a, b) = (p.id(), p.id());
        let mut comp = Comp { takes: Vec::new(), first: a, transitions: vec![Transition { at: 4.0, take: b, fade: 0.2 }] };
        for (k, take) in [a, b].into_iter().enumerate() {
            let s = 4 + n * 2 + k;
            let name = format!("Take {}", k + 1);
            let item = Item::audio(p.id(), &name, src(s), 0.0, fit(s, 12.0), 2.0 * n as f64);
            comp.add_take(take, &name).items.push(item);
        }
        let id = p.id();
        items.push(comp_item(id, if n == 0 { "Verse" } else { "Chorus" }, start, len, 0.5, comp));
    }
    p.tracks.push(Track { name: "Two comps".into(), items });

    // 3: plain items, two of them overlapping.
    let (a, b, c) = (p.id(), p.id(), p.id());
    let mut first = Item::audio(a, "Plain A", src(1), 2.0, fit(1, 6.0), 0.0);
    first.fade_in = 0.4;
    let second = Item::audio(b, "Plain B", src(5), 7.0, fit(5, 6.0), 0.0);
    let mut third = Item::audio(c, "Plain C", src(2), 15.0, fit(2, 4.0), 4.0);
    third.fade_out = 0.8;
    p.tracks.push(Track { name: "Plain".into(), items: vec![first, second, third] });

    // 4: somewhere to record.
    let a = p.id();
    p.tracks.push(Track { name: "Record (R)".into(), items: vec![Item::audio(a, "Guitar", src(6), 4.0, fit(6, 6.0), 0.0)] });
    p
}
