//! Two versions of a song held against each other (the design page's `#whatchanged`): their
//! sections and tracks matched, what differs said in a musician's words, and a place in one
//! found in the other. Read only: neither project is touched.
//!
//! A section or track is the one with the same id, as copies of a project keep them; what was
//! made anew goes by its name. The song is taken apart into parts: its sections, and what lies
//! between them. What a track plays is compared within a part, in beats from the part's start,
//! so that what only moved along with a longer verse, or with the tempo, is no change; where bars
//! were put into a part, or taken out of it, what follows them is compared from there.

mod mix;
mod parts;
mod played;

use moody_model::{Project, TempoMap, Track, TrackId};
use std::collections::HashMap;

/// A stretch of one version's timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// Seconds.
    pub start: f64,
    pub end: f64,
}

/// A section, or what lies between two, in the versions that have it.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// As the newer version calls it, where it has it.
    pub name: String,
    /// Whether it is a section, rather than what lies between.
    pub section: bool,
    pub then: Option<Span>,
    pub now: Option<Span>,
}

/// A track in the versions that have it.
#[derive(Clone, Debug, PartialEq)]
pub struct Matched {
    pub name: String,
    pub then: Option<TrackId>,
    pub now: Option<TrackId>,
}

/// What a change is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum About {
    Song,
    /// One of `WhatChanged::parts`.
    Part(usize),
    Mix,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub about: About,
    /// One of `WhatChanged::tracks`; none for the song, a part or the master.
    pub track: Option<usize>,
    /// In words, without the track or the part: "Fader up 2.0 dB: −2.0 → 0.0".
    pub what: String,
    /// Where it is, in the newer version, or in the older one where only that has the part.
    pub at: Option<Span>,
}

#[derive(Clone, Debug)]
pub struct WhatChanged {
    /// In the order of the newer version, those it no longer has after what they followed.
    pub parts: Vec<Part>,
    /// Likewise.
    pub tracks: Vec<Matched>,
    /// The song's, then each part's, then the mix's.
    pub changes: Vec<Change>,
    /// Whether they are versions of one song: a track or a section is the same one in both,
    /// not only alike in name.
    pub same_song: bool,
    compared: Vec<parts::Compared>,
    then: TempoMap,
    now: TempoMap,
}

/// What `now` has changed since `then`.
pub fn what_changed(then: &Project, now: &Project) -> WhatChanged {
    let mut changes = Vec::new();
    let found = parts::find(then, now);
    changes.extend(found.changes);
    let (tracks, same_track) = match_tracks(then, now);
    let sides = tracks.iter().map(|m| (m.then.and_then(|id| then.track(id)), m.now.and_then(|id| now.track(id))));
    let sides: Vec<(Option<&Track>, Option<&Track>)> = sides.collect();
    let names: HashMap<TrackId, usize> =
        tracks.iter().enumerate().flat_map(|(n, m)| m.then.into_iter().chain(m.now).map(move |id| (id, n))).collect();
    let both = sides.iter().enumerate().filter_map(|(n, (a, b))| Some((n, (*a)?, (*b)?)));
    let both: Vec<_> = both.map(|(n, a, b)| (n, played::Side::new(then, a), played::Side::new(now, b))).collect();
    let compared = parts::aligned(&found.compared, &both);
    for (n, old, new) in &both {
        played::compare(old, new, *n, &compared, &mut changes);
    }
    for (n, (a, b)) in sides.iter().enumerate() {
        let song = |what| Change { about: About::Song, track: Some(n), what, at: None };
        match (a, b) {
            (Some(a), Some(b)) => {
                mix::compare(a, b, n, &|id| names.get(&id).map(|n| tracks[*n].name.clone()), &mut changes);
                if a.props.name != b.props.name {
                    changes.push(song(format!("Renamed, was “{}”", a.props.name)));
                }
            }
            (None, Some(b)) => changes.push(song(format!("Track added{}", with_items(b.items().count())))),
            (Some(a), None) => changes.push(song(format!("Track taken out{}", with_items(a.items().count())))),
            (None, None) => {}
        }
    }
    mix::master(then, now, &mut changes);
    let order = |about: About| match about {
        About::Song => 0,
        About::Part(n) => n + 1,
        About::Mix => usize::MAX,
    };
    // Stable: within one, the part's own, then the tracks in their order.
    changes.sort_by_key(|c| (order(c.about), c.track.map_or(0, |t| t + 1)));
    WhatChanged {
        parts: found.parts,
        tracks,
        changes,
        compared,
        same_song: found.same || same_track,
        then: then.props.tempo.clone(),
        now: now.props.tempo.clone(),
    }
}

impl WhatChanged {
    /// The place in the newer version of `secs` in the older one: the same beat of the same
    /// music. None where the newer one has no such part, or not those bars.
    pub fn to_now(&self, secs: f64) -> Option<f64> {
        across(&self.compared, secs, |c| (c.then, c.now), &self.then, &self.now)
    }

    /// The place in the older version of `secs` in the newer one.
    pub fn to_then(&self, secs: f64) -> Option<f64> {
        across(&self.compared, secs, |c| (c.now, c.then), &self.now, &self.then)
    }

    /// The bars a change is at, counted from 1, as "bar 3" or "bars 3 – 6".
    pub fn bars(&self, change: &Change) -> Option<String> {
        let at = change.at?;
        let gone = matches!(change.about, About::Part(n) if self.parts[n].now.is_none());
        let tempo = if gone { &self.then } else { &self.now };
        // An end just past a bar line, as a note rung out has, is still the bar before.
        let first = (tempo.bar_at_secs(at.start) + 0.01).floor() as i64 + 1;
        let last = ((tempo.bar_at_secs(at.end) - 0.05).ceil() as i64).max(first);
        Some(if first == last { format!("bar {first}") } else { format!("bars {first} – {last}") })
    }

    /// All of it as lines of text, under a heading for the song, each part and the mix.
    pub fn text(&self) -> String {
        let mut out = String::new();
        let mut under = None;
        for c in &self.changes {
            if under != Some(c.about) {
                under = Some(c.about);
                let heading = match c.about {
                    About::Song => "The whole song",
                    About::Part(n) => &self.parts[n].name,
                    About::Mix => "Mix",
                };
                out += &format!("{}{heading}\n", if out.is_empty() { "" } else { "\n" });
            }
            let who = match (c.track, c.about) {
                (Some(t), _) => format!("{}: ", self.tracks[t].name),
                (None, About::Mix) => "Master: ".into(),
                _ => String::new(),
            };
            let bars = self.bars(c).map_or(String::new(), |b| format!(" ({b})"));
            out += &format!("  {who}{}{bars}\n", c.what);
        }
        out
    }
}

fn across(
    over: &[parts::Compared],
    secs: f64,
    sides: impl Fn(&parts::Compared) -> (Span, Span),
    from: &TempoMap,
    to: &TempoMap,
) -> Option<f64> {
    let (a, b) = over.iter().map(sides).find(|(a, _)| secs >= a.start - NEAR && secs < a.end - NEAR)?;
    let beats = from.beat_at(secs) - from.beat_at(a.start);
    let at = to.secs_at(to.beat_at(b.start) + beats);
    (at < b.end - NEAR).then_some(at)
}

/// Seconds closer than this are the same place.
const NEAR: f64 = 1e-6;

fn with_items(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => ", with 1 item".into(),
        n => format!(", with {n} items"),
    }
}

/// A number with at most two decimals: "4", "0.5".
fn short(n: f64) -> String {
    let n = (n * 100.0).round() / 100.0;
    format!("{n}")
}

/// `n` of a thing: "1 bar", "4 bars".
fn count(n: f64, one: &str) -> String {
    let text = short(n);
    if text == "1" { format!("1 {one}") } else { format!("{text} {one}s") }
}

/// Each of `now` with the one of `then` it was: the one with its id, else the first not yet
/// taken that `alike` says is it. As indices, by `now`, and whether an id was the same.
fn pair<A, B>(
    then: &[A],
    now: &[B],
    same: impl Fn(&A, &B) -> bool,
    alike: impl Fn(&A, &B) -> bool,
) -> (Vec<Option<usize>>, bool) {
    let mut taken = vec![false; then.len()];
    let mut out = vec![None; now.len()];
    let mut by_id = false;
    for ids in [true, false] {
        let test = |a: &A, b: &B| if ids { same(a, b) } else { alike(a, b) };
        for (j, b) in now.iter().enumerate().filter(|(j, _)| out[*j].is_none()).collect::<Vec<_>>() {
            if let Some(i) = (0..then.len()).find(|i| !taken[*i] && test(&then[*i], b)) {
                taken[i] = true;
                out[j] = Some(i);
                by_id |= ids;
            }
        }
    }
    (out, by_id)
}

/// A place in the older list and in the newer one, where they have it.
type Pairing = (Option<usize>, Option<usize>);

/// Where in the list of `now` those of `then` that are gone belong: after what they followed.
/// Gives pairs of indices, then and now.
fn merged(then: usize, of_now: &[Option<usize>]) -> Vec<Pairing> {
    let mut out: Vec<Pairing> = of_now.iter().enumerate().map(|(j, i)| (*i, Some(j))).collect();
    for i in 0..then {
        if of_now.contains(&Some(i)) {
            continue;
        }
        let after = i.checked_sub(1).and_then(|before| out.iter().position(|(a, _)| *a == Some(before)));
        out.insert(after.map_or(0, |p| p + 1), (Some(i), None));
    }
    out
}

fn same_name(a: &str, b: &str) -> bool {
    !a.trim().is_empty() && a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn match_tracks(then: &Project, now: &Project) -> (Vec<Matched>, bool) {
    let (a, b) = (then.all_tracks(), now.all_tracks());
    let alike = |x: &&Track, y: &&Track| {
        same_name(&x.props.name, &y.props.name)
            && x.takes_midi() == y.takes_midi()
            && x.is_click() == y.is_click()
            && x.children.is_empty() == y.children.is_empty()
    };
    let (of_now, same) = pair(&a, &b, |x, y| x.id == y.id, alike);
    let one = |(i, j): Pairing| {
        let (x, y) = (i.map(|i| a[i]), j.map(|j| b[j]));
        let name = y.or(x).map_or(String::new(), |t| t.props.name.clone());
        Matched { name, then: x.map(|t| t.id), now: y.map(|t| t.id) }
    };
    (merged(a.len(), &of_now).into_iter().map(one).collect(), same)
}
