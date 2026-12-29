//! The song taken apart: its sections and what lies between them, matched across the versions,
//! and what is said of the song and the parts themselves: length, order, tempo, signature, key.

use super::played::{Side, steady};
use super::{About, Change, Part, Span, count, merged, pair, same_name, short, with_items};
use moody_model::{Project, SectionId, TempoMap, key_at_bar, section_rows};

/// Beats closer than this are the same.
const BEATS: f64 = 0.01;

pub(super) struct Found {
    pub parts: Vec<Part>,
    /// What the tracks are compared over: spans of both versions that hold the same music, and
    /// the part each is said under. Together they cover each song once.
    pub compared: Vec<Compared>,
    pub changes: Vec<Change>,
    /// Whether a section is the same one in both.
    pub same: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Compared {
    pub about: About,
    pub then: Span,
    pub now: Span,
}

impl Compared {
    /// Bars only the newer version has, put into the part.
    pub fn is_new(&self) -> bool {
        self.then.end <= self.then.start
    }

    /// Bars only the older one has.
    pub fn is_gone(&self) -> bool {
        self.now.end <= self.now.start
    }
}

/// Where a part became longer or shorter, finds where bars were put in or taken out: the place
/// that leaves the most beats before and after it as they were, at a bar line where that is as
/// good, and at the end where nothing speaks for another.
pub(super) fn aligned(found: &[Compared], tracks: &[(usize, Side, Side)]) -> Vec<Compared> {
    let Some((_, old, new)) = tracks.first() else { return found.to_vec() };
    let (ta, tb) = (old.tempo, new.tempo);
    let mut out = Vec::new();
    for c in found {
        let more = beats(tb, c.now) - beats(ta, c.then);
        let by = more.round();
        if by == 0.0 || (more - by).abs() > BEATS {
            out.push(*c);
            continue;
        }
        let times = steady(ta, tb, c);
        let (put_in, step) = (by > 0.0, by.abs() as usize);
        // By the shorter of the two: how many of its beats are the same before and after `at`.
        let mut before = Vec::new();
        let mut after = Vec::new();
        for (_, old, new) in tracks {
            let (a, b) = (old.beats(c.then, times), new.beats(c.now, times));
            let (short, long) = if put_in { (a, b) } else { (b, a) };
            before.resize(short.len(), 0usize);
            after.resize(short.len(), 0usize);
            for (n, beat) in short.iter().enumerate() {
                before[n] += usize::from(long.get(n) == Some(beat));
                after[n] += usize::from(long.get(n + step) == Some(beat));
            }
        }
        let (tempo, start) = if put_in { (ta, c.then.start) } else { (tb, c.now.start) };
        let bar_line = |n: usize| {
            let (_, within) = tempo.bar_at(tempo.beat_at(start) + n as f64 + BEATS / 2.0);
            within < BEATS
        };
        let mut same: usize = after.iter().sum();
        let mut best = (same, bar_line(0), 0);
        for n in 0..before.len() {
            same = same + before[n] - after[n];
            best = best.max((same, bar_line(n + 1), n + 1));
        }
        let at = best.2 as f64;
        let place = |t: &TempoMap, s: Span, beat: f64| t.secs_at(t.beat_at(s.start) + beat).min(s.end);
        let (a, b) = (place(ta, c.then, at), place(tb, c.now, at));
        let (after_a, after_b) =
            if put_in { (a, place(tb, c.now, at + step as f64)) } else { (place(ta, c.then, at + step as f64), b) };
        let span = |start, end| Span { start, end };
        let first = Compared { about: c.about, then: span(c.then.start, a), now: span(c.now.start, b) };
        let changed = Compared { about: c.about, then: span(a, if put_in { a } else { after_a }), now: span(b, after_b.max(b)) };
        let last = Compared { about: c.about, then: span(after_a, c.then.end), now: span(after_b, c.now.end) };
        let empty = |c: &Compared| c.is_new() && c.is_gone();
        out.extend([first, changed, last].into_iter().filter(|c| !empty(c)));
    }
    out
}

#[derive(Clone, Debug)]
struct Raw {
    /// A section, or the stretch after one (after none: before the first).
    id: Option<SectionId>,
    section: bool,
    name: String,
    span: Span,
}

/// The sections that do not lie within another, and the stretches between them.
fn raws(project: &Project) -> Vec<Raw> {
    let sections = &project.props.sections;
    let (rows, _) = section_rows(sections);
    let mut tops: Vec<_> = sections.iter().zip(rows).filter(|(s, row)| *row == 0 && !s.is_marker()).map(|(s, _)| s).collect();
    tops.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out: Vec<Raw> = Vec::new();
    let mut at = 0.0;
    let gap = |out: &mut Vec<Raw>, at: f64, end: f64, next: Option<&str>| {
        if end - at < 0.01 {
            return;
        }
        let (id, name) = match (out.last(), next) {
            (Some(last), _) => (last.id, format!("After {}", last.name)),
            (None, Some(next)) => (None, format!("Before {next}")),
            (None, None) => (None, "The song".into()),
        };
        out.push(Raw { id, section: false, name, span: Span { start: at, end } });
    };
    for s in tops {
        gap(&mut out, at, s.start, Some(&s.name));
        out.push(Raw { id: Some(s.id), section: true, name: s.name.clone(), span: Span { start: s.start, end: s.end() } });
        at = s.end();
    }
    gap(&mut out, at, project.end(), None);
    out
}

fn beats(tempo: &TempoMap, s: Span) -> f64 {
    tempo.beat_at(s.end) - tempo.beat_at(s.start)
}

fn bars(tempo: &TempoMap, s: Span) -> f64 {
    tempo.bar_at_secs(s.end) - tempo.bar_at_secs(s.start)
}

pub(super) fn find(then: &Project, now: &Project) -> Found {
    let (a, b) = (raws(then), raws(now));
    let (ta, tb) = (&then.props.tempo, &now.props.tempo);
    let (mut of_now, _) =
        pair(&a, &b, |x, y| x.section && y.section && x.id == y.id, |x, y| x.section && y.section && same_name(&x.name, &y.name));
    let same = a.iter().any(|x| x.section && b.iter().any(|y| y.section && x.id == y.id));
    // A stretch between sections goes with the section before it.
    for j in 0..b.len() {
        if b[j].section || of_now[j].is_some() {
            continue;
        }
        let i = match j.checked_sub(1) {
            None => Some(0),
            Some(before) => of_now[before].map(|i| i + 1),
        };
        of_now[j] = i.filter(|i| a.get(*i).is_some_and(|x| !x.section));
    }
    // Where sections were drawn, taken away or drawn anew over music that stayed, neighbours
    // that are as long together in both are one stretch.
    let runs = runs(&a, &b, &of_now, ta, tb);
    let order = merged(a.len(), &of_now);
    let mut parts = Vec::new();
    let mut compared = Vec::new();
    let mut changes = Vec::new();
    let said = |about, what: String| Change { about, track: None, what, at: None };
    let mut last: Option<usize> = None;
    for (i, j) in order {
        let (x, y) = (i.map(|i| &a[i]), j.map(|j| &b[j]));
        let Some(any) = y.or(x) else { continue };
        let n = parts.len();
        let about = About::Part(n);
        parts.push(Part { name: any.name.clone(), section: any.section, then: x.map(|x| x.span), now: y.map(|y| y.span) });
        let in_run = |run: &Run| i.is_some_and(|i| run.then.contains(&i)) || j.is_some_and(|j| run.now.contains(&j));
        if let Some(run) = runs.iter().find(|r| in_run(r)) {
            // Said under the first of the newer version's parts in it.
            if j == Some(run.now.start) {
                let span = |r: &[Raw]| Span { start: r[0].span.start, end: r[r.len() - 1].span.end };
                compared.push(Compared { about, then: span(&a[run.then.clone()]), now: span(&b[run.now.clone()]) });
            }
            if any.section {
                let what = if y.is_some() { "Marked as a section, over what was there" } else { "No longer marked as a section" };
                changes.push(said(about, what.into()));
            }
            continue;
        }
        match (x, y) {
            (Some(x), Some(y)) => {
                compared.push(Compared { about, then: x.span, now: y.span });
                if any.section {
                    let (was, is) = (bars(ta, x.span), bars(tb, y.span));
                    if (was - is).abs() > BEATS {
                        let which = if is > was { "longer" } else { "shorter" };
                        changes.push(said(
                            about,
                            format!("{} {which}: {} → {}", count((is - was).abs(), "bar"), short(was), short(is)),
                        ));
                    }
                    if x.name != y.name {
                        changes.push(said(about, format!("Renamed, was “{}”", x.name)));
                    }
                    if last.is_some_and(|l| i < Some(l)) {
                        changes.push(said(about, "Comes in another place".into()));
                    } else {
                        last = i;
                    }
                }
            }
            (None, Some(y)) if y.section || items_in(now, y.span) > 0 => {
                changes
                    .push(said(about, format!("New: {}{}", count(bars(tb, y.span), "bar"), with_items(items_in(now, y.span)))));
            }
            (Some(x), None) if x.section || items_in(then, x.span) > 0 => {
                let what = format!("Taken out: {}{}", count(bars(ta, x.span), "bar"), with_items(items_in(then, x.span)));
                changes.push(said(about, what));
            }
            _ => {}
        }
    }
    nested(then, now, &mut parts, &mut changes);
    timing(then, now, &compared, &mut changes);
    arrangements(then, now, &mut changes);
    Found { parts, compared, changes, same }
}

/// Neighbouring parts of each version that have no match, over the same music.
struct Run {
    then: std::ops::Range<usize>,
    now: std::ops::Range<usize>,
}

fn runs(a: &[Raw], b: &[Raw], of_now: &[Option<usize>], ta: &TempoMap, tb: &TempoMap) -> Vec<Run> {
    let mut out = Vec::new();
    let mut j = 0;
    while j < b.len() {
        if of_now[j].is_some() {
            j += 1;
            continue;
        }
        let start = j;
        while j < b.len() && of_now[j].is_none() {
            j += 1;
        }
        let from = if start == 0 { Some(0) } else { of_now[start - 1].map(|i| i + 1) };
        let to = if j == b.len() { Some(a.len()) } else { of_now[j] };
        let (Some(from), Some(to)) = (from, to) else { continue };
        if from >= to || (from..to).any(|i| of_now.contains(&Some(i))) {
            continue;
        }
        let long = |t: &TempoMap, r: &[Raw]| r.iter().map(|r| beats(t, r.span)).sum::<f64>();
        let as_long = (long(ta, &a[from..to]) - long(tb, &b[start..j])).abs() < BEATS;
        // What ends with the song's last item ends where that rings out to.
        let open = |r: &[Raw]| r.last().is_some_and(|r| !r.section);
        let to_the_end = j == b.len() && (open(a) || open(b));
        if as_long || to_the_end {
            out.push(Run { then: from..to, now: start..j });
        }
    }
    out
}

/// Sections within another: matched and measured, their music said under the one around them.
fn nested(then: &Project, now: &Project, parts: &mut Vec<Part>, changes: &mut Vec<Change>) {
    let inner = |p: &Project| {
        let (rows, _) = section_rows(&p.props.sections);
        let within = p.props.sections.iter().zip(rows).filter(|(s, row)| *row > 0 && !s.is_marker());
        within.map(|(s, _)| s.clone()).collect::<Vec<_>>()
    };
    let (a, b) = (inner(then), inner(now));
    let (of_now, _) = pair(&a, &b, |x, y| x.id == y.id, |x, y| same_name(&x.name, &y.name));
    for (i, j) in merged(a.len(), &of_now) {
        let (x, y) = (i.map(|i| &a[i]), j.map(|j| &b[j]));
        let span = |s: &moody_model::Section| Span { start: s.start, end: s.end() };
        let Some(any) = y.or(x) else { continue };
        let about = About::Part(parts.len());
        parts.push(Part { name: any.name.clone(), section: true, then: x.map(span), now: y.map(span) });
        let what = match (x, y) {
            (None, Some(_)) => Some("New section".to_string()),
            (Some(_), None) => Some("No longer marked as a section".into()),
            (Some(x), Some(y)) => {
                let (was, is) = (bars(&then.props.tempo, span(x)), bars(&now.props.tempo, span(y)));
                ((was - is).abs() > BEATS).then(|| format!("{} → {}", count(was, "bar"), count(is, "bar")))
            }
            _ => None,
        };
        changes.extend(what.map(|what| Change { about, track: None, what, at: None }));
    }
}

fn items_in(p: &Project, s: Span) -> usize {
    let items = p.all_tracks().into_iter().flat_map(|t| t.items().collect::<Vec<_>>());
    items.filter(|i| !i.mute && i.click_pattern().is_none() && i.start >= s.start - 1e-3 && i.start < s.end - 1e-3).count()
}

/// The tempo, the signature and the key of each stretch; what is said of every one alike is
/// said of the song, once.
fn timing(then: &Project, now: &Project, compared: &[Compared], changes: &mut Vec<Change>) {
    let mut found: Vec<Vec<(About, String)>> = vec![Vec::new(); 3];
    for c in compared {
        let what = [tempo_of(then, now, c), signature_of(then, now, c), key_of(then, now, c)];
        for (kind, what) in found.iter_mut().zip(what) {
            kind.extend(what.map(|w| (c.about, w)));
        }
    }
    for kind in found {
        let all = kind.len() == compared.len() && kind.windows(2).all(|w| w[0].1 == w[1].1);
        let say = |(about, what): (About, String)| Change { about, track: None, what, at: None };
        match kind.into_iter().map(say).collect::<Vec<_>>() {
            mut same if all && !same.is_empty() => changes.push(Change { about: About::Song, ..same.remove(0) }),
            each => changes.extend(each),
        }
    }
}

fn tempo_of(then: &Project, now: &Project, c: &Compared) -> Option<String> {
    let (ta, tb) = (&then.props.tempo, &now.props.tempo);
    let (a0, b0) = (ta.beat_at(c.then.start), tb.beat_at(c.now.start));
    let (from, to) = (ta.bpm_at(a0 + 1e-6), tb.bpm_at(b0 + 1e-6));
    if (from - to).abs() > 0.005 {
        return Some(format!("Tempo {} → {}", short(from), short(to)));
    }
    // The same at its start: the same all the way, as far as both go?
    let long = beats(ta, c.then).min(beats(tb, c.now));
    let steps = (long.floor() as usize).min(4096);
    let differs = (1..=steps).map(|n| n as f64 - 1e-6).any(|n| (ta.bpm_at(a0 + n) - tb.bpm_at(b0 + n)).abs() > 0.05);
    differs.then(|| "The tempo goes another way".into())
}

fn signature_of(then: &Project, now: &Project, c: &Compared) -> Option<String> {
    let at = |t: &TempoMap, secs: f64| {
        let s = t.signature_at_bar(t.bar_at(t.beat_at(secs) + 1e-6).0);
        format!("{}/{}", s.beats_per_bar, s.beat_unit)
    };
    let (from, to) = (at(&then.props.tempo, c.then.start), at(&now.props.tempo, c.now.start));
    (from != to).then(|| format!("Signature {from} → {to}"))
}

fn key_of(then: &Project, now: &Project, c: &Compared) -> Option<String> {
    let at = |p: &Project, secs: f64| {
        let t = &p.props.tempo;
        key_at_bar(&p.props.keys, t.bar_at(t.beat_at(secs) + 1e-6).0).map(|k| k.key.name())
    };
    match (at(then, c.then.start), at(now, c.now.start)) {
        (from, to) if from == to => None,
        (Some(from), Some(to)) => Some(format!("Key {from} → {to}")),
        (None, Some(to)) => Some(format!("Key set: {to}")),
        (Some(from), None) => Some(format!("Key no longer set, was {from}")),
        (None, None) => None,
    }
}

fn arrangements(then: &Project, now: &Project, changes: &mut Vec<Change>) {
    let (a, b) = (&then.props.arrangements, &now.props.arrangements);
    let (of_now, _) = pair(a, b, |x, y| x.id == y.id, |x, y| same_name(&x.name, &y.name));
    for (i, j) in merged(a.len(), &of_now) {
        let what = match (i.map(|i| &a[i]), j.map(|j| &b[j])) {
            (None, Some(y)) => format!("Arrangement “{}” added", y.name),
            (Some(x), None) => format!("Arrangement “{}” taken out", x.name),
            (Some(x), Some(y)) if x.entries != y.entries => {
                format!("Arrangement “{}” plays other sections, or in another order", y.name)
            }
            _ => continue,
        };
        changes.push(Change { about: About::Song, track: None, what, at: None });
    }
}
