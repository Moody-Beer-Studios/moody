//! What a track plays, compared stretch by stretch: its takes and items, its notes, and the
//! curves of its automation.

use super::parts::Compared;
use super::{Change, Span, count, short};
use moody_model::{Automation, ControlKind, Item, ItemId, PPQ, Project, Source, TempoMap, Track};
use std::collections::{BTreeMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

/// Beats and seconds closer than these are the same place: under what an edit by hand or a
/// rounding makes.
const BEATS: f64 = 0.01;
const SECS: f64 = 0.005;

/// `old` and `new` are what it was and is; `over` the stretches that hold the same music.
pub(super) fn compare(old: &Side, new: &Side, track: usize, over: &[Compared], out: &mut Vec<Change>) {
    let (a, b) = (old.track, new.track);
    let still = still(old, new, over);
    let (from, ids) = (out.len(), &mut Vec::new());
    for c in over {
        audio(old, new, c, &still, &mut |what, at, item| {
            // One long take over several sections that is moved or turned up is one change.
            let near = |change: &Change| change.at.is_some_and(|x| (x.end - at.start).abs() < SECS);
            let known =
                ids.iter().zip(&out[from..]).position(|(was, x)| item.is_some() && *was == item && near(x) && x.what == what);
            if let Some(n) = known {
                let change = &mut out[from + n];
                change.at = change.at.map(|x| Span { end: at.end, ..x });
                return;
            }
            out.push(Change { about: c.about, track: Some(track), what, at: Some(at) });
            ids.push(item);
        });
        for (what, at) in [notes(old, new, c), click(old, new, c)].into_iter().flatten() {
            out.push(Change { about: c.about, track: Some(track), what, at: Some(at) });
            ids.push(None);
        }
        for what in automation(&a.automation, &b.automation, old.tempo, new.tempo, c) {
            out.push(Change { about: c.about, track: Some(track), what, at: Some(c.now) });
            ids.push(None);
        }
    }
}

/// The items left as they were: as long, of the same stretch of the file, from the same beat of
/// the same part. Where another tempo has them end is no change of theirs.
fn still(old: &Side, new: &Side, over: &[Compared]) -> HashSet<ItemId> {
    let place = |side: &Side, i: &Item, span: &dyn Fn(&Compared) -> Span| {
        let n = over.iter().position(|c| i.start >= span(c).start - SECS && i.start < span(c).end - SECS)?;
        Some((n, side.tempo.beat_at(i.start) - side.tempo.beat_at(span(&over[n]).start)))
    };
    let same = |b: &&Item| {
        old.whole.iter().filter(|a| a.id == b.id).any(|a| {
            let at = (place(old, a, &|c| c.then), place(new, b, &|c| c.now));
            let there = matches!(at, (Some((n, x)), Some((m, y))) if n == m && (x - y).abs() < BEATS);
            there && (a.len - b.len).abs() < SECS && a.offset() == b.offset()
        })
    };
    new.whole.iter().filter(same).map(|i| i.id).collect()
}

/// A track in one version, and what it plays there.
pub(super) struct Side<'a> {
    project: &'a Project,
    track: &'a Track,
    pub tempo: &'a TempoMap,
    /// What it plays of its audio, split items as one again.
    whole: Vec<Item>,
    played: moody_model::Played,
}

/// A stretch of an audio item within a part.
struct Bit<'a> {
    item: &'a Item,
    from: f64,
    to: f64,
    /// Seconds, then beats, from the part's start.
    secs: f64,
    beat: f64,
    end_beat: f64,
    /// Whether the part, not the item, starts or ends it.
    cut_in: bool,
    cut_out: bool,
}

impl<'a> Side<'a> {
    pub fn new(project: &'a Project, track: &'a Track) -> Self {
        let mut whole: Vec<Item> = Vec::new();
        for piece in track.played(None).into_iter().filter(|p| p.item.source().is_some()) {
            match whole.last_mut() {
                Some(last)
                    if (last.end() - piece.item.start).abs() < 1e-6
                        && last.gain_db == piece.item.gain_db
                        && last.runs_into(&piece.item) =>
                {
                    last.len += piece.item.len;
                }
                _ => whole.push(piece.item),
            }
        }
        let tempo = &project.props.tempo;
        Side { project, track, tempo, whole, played: track.played_midi(None, tempo) }
    }

    fn source(&self, item: &Item) -> Option<&'a Source> {
        self.project.source(item.source()?)
    }

    fn name(&self, item: &Item) -> String {
        let named = item.name.clone().filter(|n| !n.trim().is_empty());
        let stem = || Path::new(&self.source(item)?.path).file_stem().map(|s| s.to_string_lossy().into_owned());
        named.or_else(stem).unwrap_or_else(|| "An item".into())
    }

    fn bits(&self, s: Span) -> Vec<Bit<'_>> {
        let zero = self.tempo.beat_at(s.start);
        let bit = |item| {
            let item: &Item = item;
            let (from, to) = (item.start.max(s.start), item.end().min(s.end));
            (to - from > SECS).then(|| Bit {
                item,
                from,
                to,
                secs: from - s.start,
                beat: self.tempo.beat_at(from) - zero,
                end_beat: self.tempo.beat_at(to) - zero,
                cut_in: item.start < s.start - SECS,
                cut_out: item.end() > s.end + SECS,
            })
        };
        self.whole.iter().filter_map(bit).collect()
    }

    /// What it plays in each beat of `s`, as a number: the same music gives the same. `times`
    /// says whether where a file is at counts too, which another tempo changes.
    pub fn beats(&self, s: Span, times: bool) -> Vec<u64> {
        let zero = self.tempo.beat_at(s.start);
        let long = (self.tempo.beat_at(s.end) - zero + BEATS).floor() as usize;
        let mut beats = vec![DefaultHasher::new(); long];
        for (n, beat) in beats.iter_mut().enumerate() {
            let middle = self.tempo.secs_at(zero + n as f64 + 0.5);
            let on = self.whole.iter().find(|i| i.start <= middle && middle < i.end());
            if let Some(file) = on.and_then(|i| self.source(i)) {
                file.id.hash(beat);
                let at = on.and_then(|i| i.source_at(middle)).filter(|_| times);
                at.map(|at| (at * 50.0).round() as i64).hash(beat);
            }
        }
        for (at, _, _, pitch, _) in struck(self, s) {
            let n = (at + 1).div_euclid(PPQ);
            if let Some(beat) = usize::try_from(n).ok().and_then(|n| beats.get_mut(n)) {
                ((at + 1 - n * PPQ) / 4, pitch).hash(beat);
            }
        }
        beats.into_iter().map(|b| b.finish()).collect()
    }

    /// Whether one of its lanes holds `source`, played or not.
    fn has(&self, source: Option<&Source>) -> bool {
        self.track.items().any(|i| same_file(self.source(i), source))
    }
}

fn same_file(a: Option<&Source>, b: Option<&Source>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if a.id == b.id || (!a.hash.is_empty() && a.hash == b.hash))
}

/// `say` gets a change in words, where it is, and the item it is about.
fn audio(old: &Side, new: &Side, c: &Compared, still: &HashSet<ItemId>, say: &mut dyn FnMut(String, Span, Option<String>)) {
    let (was, is) = (old.bits(c.then), new.bits(c.now));
    let mut left: Vec<bool> = vec![true; was.len()];
    // (name, what happened to it, where, id): alike ones are said together.
    let mut said: Vec<(String, String, Span, String)> = Vec::new();
    let span = |b: &Bit| Span { start: b.from, end: b.to };
    // Where something that is gone was, in the newer version.
    let place = |b: &Bit| {
        let zero = new.tempo.beat_at(c.now.start);
        let at = |beat: f64| new.tempo.secs_at(zero + beat).clamp(c.now.start, c.now.end);
        Span { start: at(b.beat), end: at(b.end_beat) }
    };
    let steady = steady(old.tempo, new.tempo, c);
    let mut fresh = Vec::new();
    for b in &is {
        let near = |a: &Bit| (a.beat - b.beat).abs() + if a.item.id == b.item.id { 0.0 } else { 1e-3 };
        let same = still.contains(&b.item.id);
        let own = |a: &Bit| !same || a.item.id == b.item.id;
        let like =
            (0..was.len()).filter(|i| left[*i] && own(&was[*i]) && same_file(old.source(was[*i].item), new.source(b.item)));
        // The same item first, wherever it went, then the nearest stretch of the same file.
        let found = like.min_by(|i, j| {
            let key = |i: usize| (was[i].item.id != b.item.id, near(&was[i]));
            key(*i).partial_cmp(&key(*j)).unwrap_or(std::cmp::Ordering::Equal)
        });
        let Some(i) = found else {
            if !same {
                fresh.push(b);
            }
            continue;
        };
        left[i] = false;
        for what in differs(&was[i], b, steady, same) {
            said.push((new.name(b.item), what, span(b), b.item.id.to_string()));
        }
        // As the item itself has them: a crossfade with a neighbour is the neighbour's change.
        let fades = |s: &Side, i: &Item| s.track.items().find(|x| x.id == i.id).map(|x| (x.fade_in, x.fade_out));
        if let (true, Some(x), Some(y)) = (was[i].item.id == b.item.id, fades(old, was[i].item), fades(new, b.item)) {
            for (differs, what) in
                [(x.0 != y.0 && !b.cut_in, "faded in differently"), (x.1 != y.1 && !b.cut_out, "faded out differently")]
            {
                if differs {
                    said.push((new.name(b.item), what.into(), span(b), b.item.id.to_string()));
                }
            }
        }
    }
    for b in fresh {
        let over = |a: &Bit| a.end_beat.min(b.end_beat) - a.beat.max(b.beat);
        let under = (0..was.len())
            .filter(|i| left[*i] && over(&was[*i]) > BEATS)
            .max_by(|i, j| over(&was[*i]).total_cmp(&over(&was[*j])));
        let source = new.source(b.item);
        let known = old.has(source);
        match under {
            Some(i) => {
                left[i] = false;
                let (is, was) = (new.name(b.item), old.name(was[i].item));
                let what = match source {
                    _ if known => format!("Another take plays: “{is}” where “{was}” was"),
                    Some(s) if s.path.starts_with("audio/") => format!("Recorded again: “{is}” where “{was}” was"),
                    _ => format!("Another file plays: “{is}” where “{was}” was"),
                };
                say(what, span(b), Some(b.item.id.to_string()));
            }
            None => {
                let what = if known { "plays now" } else { "added" };
                said.push((new.name(b.item), what.into(), span(b), b.item.id.to_string()));
            }
        }
    }
    for a in was.iter().zip(left).filter(|(a, left)| *left && !still.contains(&a.item.id)).map(|(a, _)| a) {
        let what = if new.has(old.source(a.item)) { "no longer plays" } else { "taken out" };
        said.push((old.name(a.item), what.into(), place(a), a.item.id.to_string()));
    }
    // Takes that came and were not chosen.
    let spare = |i: &&Item| i.mute && i.source().is_some() && i.start >= c.now.start - SECS && i.start < c.now.end - SECS;
    for i in new.track.items().filter(spare).filter(|i| !old.has(new.source(i))) {
        let at = Span { start: i.start, end: i.end().min(c.now.end) };
        said.push((new.name(i), "added, muted".into(), at, i.id.to_string()));
    }
    while !said.is_empty() {
        let what = said[0].1.clone();
        let (alike, rest): (Vec<_>, Vec<_>) = said.into_iter().partition(|s| s.1 == what);
        said = rest;
        let at = alike.iter().skip(1).fold(alike[0].2, |x, s| Span { start: x.start.min(s.2.start), end: x.end.max(s.2.end) });
        match &alike[..] {
            [(name, _, _, id)] => say(format!("“{name}” {what}"), at, Some(id.clone())),
            many => say(format!("{} items {}", many.len(), what.replacen("plays", "play", 1)), at, None),
        }
    }
}

/// Whether a stretch goes by in the same time in both versions, as far as both go.
pub(super) fn steady(then: &TempoMap, now: &TempoMap, c: &Compared) -> bool {
    let (a, b) = (then.beat_at(c.then.start), now.beat_at(c.now.start));
    let long = (then.beat_at(c.then.end) - a).min(now.beat_at(c.now.end) - b);
    let gone = |t: &TempoMap, zero: f64, start: f64, part: f64| t.secs_at(zero + long * part) - start;
    [0.25, 0.5, 0.75, 1.0].into_iter().all(|p| (gone(then, a, c.then.start, p) - gone(now, b, c.now.start, p)).abs() < SECS)
}

/// What happened to a stretch of a file that is in both versions.
fn differs(a: &Bit, b: &Bit, steady: bool, still: bool) -> Vec<String> {
    let mut out = Vec::new();
    let by = b.beat - a.beat;
    let source = |x: &Bit| x.item.source_at(x.from).unwrap_or(0.0);
    let long = |x: &Bit| x.to - x.from;
    let cut = a.cut_in || b.cut_in;
    let start_differs = !(a.cut_in && b.cut_in) && by.abs() > BEATS;
    let same_source = (source(a) - source(b)).abs() < SECS;
    // The edge went, and the sound under it stayed where it was.
    let kept = steady && ((source(b) - source(a)) - (b.secs - a.secs)).abs() < SECS;
    match (start_differs, same_source) {
        _ if still => {}
        (true, true) => out.push(format!("moved {} {}", count(by.abs(), "beat"), if by > 0.0 { "later" } else { "earlier" })),
        (true, false) if kept && !cut => out.push("starts elsewhere".into()),
        (true, false) if !kept && !cut => out.push("moved and trimmed".into()),
        (true, false) if !kept && steady => out.push("moved".into()),
        (false, false) if steady && cut => out.push("moved".into()),
        (false, false) if !cut => out.push("plays from another place in its file".into()),
        _ => {}
    }
    let end_differs = (b.end_beat - a.end_beat).abs() > BEATS && (long(a) - long(b)).abs() > SECS;
    if !still && out.is_empty() && end_differs && !(a.cut_out || b.cut_out) {
        out.push(if long(b) > long(a) { "longer".into() } else { "shorter".into() });
    }
    let (x, y) = (a.item, b.item);
    let gain = y.gain_db - x.gain_db;
    if gain.abs() > 0.05 {
        out.push(format!("{} dB {}", short((gain.abs() * 10.0).round() / 10.0), if gain > 0.0 { "louder" } else { "quieter" }));
    }
    for (differs, what) in [
        (x.reversed != y.reversed, if y.reversed { "reversed" } else { "no longer reversed" }),
        (x.warp != y.warp || x.varispeed != y.varispeed, "stretched differently"),
        (x.transpose != y.transpose, "transposed"),
        (x.pitch != y.pitch, "tuned differently"),
        (x.gain_line != y.gain_line, "levelled differently"),
    ] {
        if differs {
            out.push(what.into());
        }
    }
    out
}

/// A note as it is compared: ticks from the part's start, and what is played.
type Struck = (i64, i64, u8, u8, u8);

fn struck(side: &Side, s: Span) -> Vec<Struck> {
    let zero = side.tempo.beat_at(s.start);
    let inside = side.played.notes.iter().filter(|n| n.on >= s.start - 1e-6 && n.on < s.end - 1e-6);
    let tick = |secs: f64| ((side.tempo.beat_at(secs) - zero) * PPQ as f64).round() as i64;
    inside.map(|n| (tick(n.on), n.note.len, n.note.ch, n.note.pitch, n.vel)).collect()
}

fn notes(old: &Side, new: &Side, c: &Compared) -> Option<(String, Span)> {
    let (mut was, mut is) = (struck(old, c.then), struck(new, c.now));
    let (had, has) = (was.len(), is.len());
    // The same notes, then those played otherwise, then another pitch at the same moment.
    let same = |a: &Struck, b: &Struck| (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1 && (a.2, a.3, a.4) == (b.2, b.3, b.4);
    strike(&mut was, &mut is, same);
    let played = |a: &Struck, b: &Struck| (a.0 - b.0).abs() <= PPQ / 4 && (a.2, a.3) == (b.2, b.3);
    let mut changed = strike(&mut was, &mut is, played);
    changed.extend(strike(&mut was, &mut is, |a, b| (a.0 - b.0).abs() <= 1));
    let mut parts = Vec::new();
    let notes = |n: usize| count(n as f64, "note");
    match (had, has) {
        (0, 0) => {}
        (0, n) => parts.push(format!("{} added, where none were", notes(n))),
        (n, 0) => parts.push(format!("{} taken out, all there were", notes(n))),
        _ => {
            for (n, what) in [(changed.len(), "changed"), (is.len(), "added"), (was.len(), "taken out")] {
                if n > 0 {
                    parts.push(if parts.is_empty() { format!("{} {what}", notes(n)) } else { format!("{n} {what}") });
                }
            }
        }
    }
    let moments: Vec<i64> = changed.iter().chain(&is).chain(&was).map(|n| n.0).collect();
    if parts.is_empty() {
        return (controls(old, c.then) != controls(new, c.now)).then(|| ("Controllers changed".into(), c.now));
    }
    let zero = new.tempo.beat_at(c.now.start);
    let secs = |tick: i64| new.tempo.secs_at(zero + tick as f64 / PPQ as f64).clamp(c.now.start, c.now.end);
    let (first, last) = (moments.iter().min()?, moments.iter().max()?);
    Some((parts.join(", "), Span { start: secs(*first), end: secs(*last + PPQ / 4) }))
}

/// Takes out of both the notes that `alike` pairs, and gives them as they are in `is`.
fn strike(was: &mut Vec<Struck>, is: &mut Vec<Struck>, alike: impl Fn(&Struck, &Struck) -> bool) -> Vec<Struck> {
    was.sort_unstable();
    is.sort_unstable();
    let mut taken = vec![false; was.len()];
    let mut out = Vec::new();
    is.retain(|b| {
        // Both are by time: only those within a beat can be alike.
        let from = was.partition_point(|a| a.0 < b.0 - PPQ);
        let near = (from..was.len()).take_while(|i| was[*i].0 <= b.0 + PPQ).filter(|i| !taken[*i] && alike(&was[*i], b));
        match near.min_by_key(|i| (was[*i].0 - b.0).abs()) {
            Some(i) => {
                taken[i] = true;
                out.push(*b);
                false
            }
            None => true,
        }
    });
    let mut taken = taken.into_iter();
    was.retain(|_| !taken.next().unwrap_or(false));
    out
}

fn controls(side: &Side, s: Span) -> Vec<(i64, u8, ControlKind, u16)> {
    let zero = side.tempo.beat_at(s.start);
    let inside = side.played.controls.iter().filter(|c| !c.chased && c.at >= s.start - 1e-6 && c.at < s.end - 1e-6);
    // In fours of ticks: a rounding is no change.
    let tick = |secs: f64| ((side.tempo.beat_at(secs) - zero) * PPQ as f64 / 4.0).round() as i64;
    let mut out: Vec<_> = inside.map(|c| (tick(c.at), c.control.ch, c.control.kind, c.control.value)).collect();
    out.sort_unstable();
    out
}

fn click(old: &Side, new: &Side, c: &Compared) -> Option<(String, Span)> {
    if c.is_new() || c.is_gone() {
        return None;
    }
    let patterns = |side: &Side, s: Span| {
        let inside = side.track.items().filter(|i| !i.mute && i.start < s.end - SECS && i.end() > s.start + SECS);
        inside.filter_map(|i| i.click_pattern().cloned()).collect::<Vec<_>>()
    };
    let (was, is) = (patterns(old, c.then), patterns(new, c.now));
    let what = match (was.is_empty(), is.is_empty()) {
        (true, false) => "The click counts here now",
        (false, true) => "No click here now",
        // By its first: a region split in two still counts the same.
        _ if was.first().zip(is.first()).is_some_and(|(a, b)| !a.same_but_bars(b)) => "The click counts differently",
        _ => return None,
    };
    Some((what.into(), c.now))
}

/// A point of a lane: beats from the part's start, value and bend.
type Point = (f64, f64, f64);

/// The lanes whose points within the stretch are others, or elsewhere.
pub(super) fn automation(a: &Automation, b: &Automation, then: &TempoMap, now: &TempoMap, c: &Compared) -> Vec<String> {
    let points = |auto: &Automation, tempo: &TempoMap, s: Span| {
        let zero = tempo.beat_at(s.start);
        let mut out: BTreeMap<String, (String, Vec<Point>)> = BTreeMap::new();
        for lane in auto.lanes.iter().filter(|l| !l.bypass) {
            let inside = lane.points.iter().filter(|p| p.t >= s.start - 1e-6 && p.t < s.end - 1e-6);
            let points: Vec<_> = inside.map(|p| (tempo.beat_at(p.t) - zero, p.v, p.bend)).collect();
            if !points.is_empty() {
                out.insert(lane.target.key(), (lane.name.clone(), points));
            }
        }
        out
    };
    let (was, is) = (points(a, then, c.then), points(b, now, c.now));
    let close = |x: &Point, y: &Point| {
        (x.0 - y.0).abs() < BEATS && (x.1 - y.1).abs() < 1e-3 * x.1.abs().max(1.0) && (x.2 - y.2).abs() < 1e-3
    };
    let mut out = Vec::new();
    for (key, (name, points)) in &is {
        match was.get(key) {
            None => out.push(format!("{name} is automated here now")),
            Some((_, old)) if old.len() != points.len() || !old.iter().zip(points).all(|(x, y)| close(x, y)) => {
                out.push(format!("The automation of {name} changed"))
            }
            _ => {}
        }
    }
    let gone = was.iter().filter(|(key, _)| !is.contains_key(*key));
    out.extend(gone.map(|(_, (name, _))| format!("{name} is no longer automated here")));
    out
}

/// The master's automation, said under the mix.
pub(super) fn whole(a: &Automation, b: &Automation) -> bool {
    a.lanes.iter().map(|l| (&l.target, &l.points)).ne(b.lanes.iter().map(|l| (&l.target, &l.points)))
}
