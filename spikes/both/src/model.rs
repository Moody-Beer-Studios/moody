//! The model the spike tries: **a comp is an item on the track, and inside it are lanes of
//! ordinary items that each say whether they play.**
//!
//! Outside, a comp is an item like any other: `start`, `len`, a time map onto its contents
//! (`offset`, `rate`), gain, fades, `active`. Moving, copying, trimming, slipping,
//! stretching and splitting it is the same code as for an audio item, and nothing inside
//! knows where the comp is.
//!
//! Inside, on the comp's own local timeline, there is a lane per take, and on the lanes
//! ordinary items ("pieces"). What the comp plays is its active pieces, whatever lane they
//! are on, as if they lay on one row, cut off at the comp's edges (`Comp::plays`). Where
//! two overlap in part they crossfade over the overlap. Where none is active there is
//! silence. There is no list of transitions, no fill rule and no repair pass.
//!
//! Choosing is cutting and activating (`Comp::activate`): the pieces of one lane in a
//! range become active and what was active there is cut at the range's ends and made
//! inactive. Only those two things are cut, never a lane that does not change. A click
//! chooses a lane over the extent of what plays under the pointer, a piece or a gap
//! (`Comp::choose`), so nothing has to be cut in advance to be clicked later. A choice
//! never moves a piece, and trims one only to keep a crossfade (`Comp::reach`); cuts that
//! no longer separate anything are glued again (`Comp::heal`).
//!
//! Invariants (`Project::check`): an item has `len > 0`, `rate > 0` and fades that fit; an
//! audio item shows only what was recorded (`lo..hi`); ids are unique in the project; a
//! comp has at least two lanes and no lane is empty (`Track::tidy` removes an empty lane
//! and replaces a comp of one lane by that lane's pieces); a piece of a comp is audio.

use std::f64::consts::FRAC_PI_2;

pub type Id = u64;

/// The shortest an operation leaves an item.
pub const MIN_LEN: f64 = 0.01;
/// Within this two edges are the same.
pub const NEAR: f64 = 1e-6;
/// The end of a choice that falls within this of an edge of what plays is taken to mean
/// that edge, so that a choice beside a crossfade, or one aimed a little off, leaves no
/// sliver of the old piece playing.
pub const OVERHANG: f64 = 0.25;
/// What a recording keeps beyond the place it was punched in and out, so that its edges
/// can be moved, crossfaded and slipped a little.
pub const HANDLE: f64 = 0.5;
pub const MIN_RATE: f64 = 0.25;
pub const MAX_RATE: f64 = 4.0;
/// The lane that copies go to when their own take's lane is taken where they land.
pub const COPIES: &str = "Copies";

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: Id,
    pub name: String,
    /// Where it is on its row, in the row's seconds: a track's, or a comp's local time.
    pub start: f64,
    pub len: f64,
    /// The contents time at `start`: source time for audio, local time for a comp. Slip
    /// changes this and nothing else.
    pub offset: f64,
    /// Contents seconds per row second.
    pub rate: f64,
    pub gain: f32,
    pub fade_in: f64,
    pub fade_out: f64,
    /// Whether it plays. In a comp this is the choice; on a track it is mute.
    pub active: bool,
    pub source: usize,
    /// How far the contents reach: what was recorded, or from where to where a comp's
    /// lanes hold anything. Trim and slip stay inside.
    pub lo: f64,
    pub hi: f64,
    /// The lanes, if this item is a comp. `source` then means nothing.
    pub comp: Option<Comp>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comp {
    pub lanes: Vec<Lane>,
    /// A lane heard on its own instead of the active pieces: for auditioning.
    pub solo: Option<Id>,
}

/// A take: what one recording put down, and what became of it. Or the lane of copies.
#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub id: Id,
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String,
    pub items: Vec<Item>,
    /// The sources a simulated recording on this track draws from, and how many were made.
    pub pool: (usize, usize),
    pub takes: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub tracks: Vec<Track>,
    pub source_lens: Vec<f64>,
    pub next_id: Id,
}

/// A gain ramp: 0 at `from`, 1 at `to` (equal power), flat outside. `from > to` falls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Env {
    pub from: f64,
    pub to: f64,
}

impl Env {
    pub fn at(&self, t: f64) -> f32 {
        let x = ((t - self.from) / (self.to - self.from)).clamp(0.0, 1.0);
        (x * FRAC_PI_2).sin() as f32
    }
}

/// One thing a row plays: `source` from `src_start` at `rate` source seconds per row
/// second, between `out_start` and `out_end`, at `gain` times every ramp in `envs`.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub source: usize,
    pub out_start: f64,
    pub out_end: f64,
    pub src_start: f64,
    pub rate: f64,
    pub gain: f32,
    pub envs: Vec<Env>,
    /// The audio item it comes from: a plain item, or a piece of a comp.
    pub item: Id,
}

impl Span {
    pub fn amp(&self, t: f64) -> f32 {
        self.envs.iter().fold(self.gain, |g, e| g * e.at(t))
    }

    pub fn src_at(&self, t: f64) -> f64 {
        self.src_start + (t - self.out_start) * self.rate
    }

    fn clip(mut self, a: f64, b: f64) -> Option<Span> {
        let (s, e) = (self.out_start.max(a), self.out_end.min(b));
        if e - s <= NEAR {
            return None;
        }
        self.src_start = self.src_at(s);
        self.out_start = s;
        self.out_end = e;
        Some(self)
    }
}

/// Where two active pieces of a comp meet: they touch, or overlap in part (a crossfade of
/// `fade`). Local time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub at: f64,
    pub left: Id,
    pub right: Id,
    pub fade: f64,
}

fn fresh(next: &mut Id) -> Id {
    *next += 1;
    *next - 1
}

impl Item {
    /// `reach` is from where to where the contents go.
    pub fn audio(id: Id, name: &str, source: usize, start: f64, len: f64, offset: f64, reach: (f64, f64)) -> Self {
        Self {
            id,
            name: name.to_string(),
            start,
            len,
            offset,
            rate: 1.0,
            gain: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            active: true,
            source,
            lo: reach.0,
            hi: reach.1,
            comp: None,
        }
    }

    pub fn end(&self) -> f64 {
        self.start + self.len
    }

    /// The contents time at row time `t`.
    pub fn to_content(&self, t: f64) -> f64 {
        self.offset + (t - self.start) * self.rate
    }

    /// The row time at contents time `c`.
    pub fn from_content(&self, c: f64) -> f64 {
        self.start + (c - self.offset) / self.rate
    }

    /// The contents the item shows, from and to.
    pub fn window(&self) -> (f64, f64) {
        (self.offset, self.to_content(self.end()))
    }

    fn overlaps(&self, a: f64, b: f64) -> bool {
        self.start < b - NEAR && self.end() > a + NEAR
    }

    fn clamp_fades(&mut self) {
        self.fade_in = self.fade_in.clamp(0.0, self.len);
        self.fade_out = self.fade_out.clamp(0.0, self.len - self.fade_in);
    }

    pub fn move_to(&mut self, start: f64) {
        self.start = start;
    }

    /// The left edge to `to`, as far as the contents reach; the contents stay in place.
    pub fn trim_start(&mut self, to: f64) {
        let to = to.min(self.end() - MIN_LEN).max(self.start - (self.offset - self.lo).max(0.0) / self.rate);
        let end = self.end();
        self.offset = self.to_content(to);
        self.start = to;
        self.len = end - to;
        self.clamp_fades();
    }

    pub fn trim_end(&mut self, to: f64) {
        let reach = (self.hi - self.offset) / self.rate;
        self.len = (to - self.start).min(reach.max(self.len)).max(MIN_LEN);
        self.clamp_fades();
    }

    /// The contents move `d` row seconds later under the fixed edges, as far as they
    /// reach. Returns how far they went.
    pub fn slip(&mut self, d: f64) -> f64 {
        let (min, max) = (self.lo.min(self.offset), (self.hi - self.len * self.rate).max(self.offset));
        let to = (self.offset - d * self.rate).clamp(min, max);
        let went = (self.offset - to) / self.rate;
        self.offset = to;
        went
    }

    fn stretch(&mut self, len: f64) {
        let content = self.len * self.rate;
        self.rate = (content / len.max(MIN_LEN)).clamp(MIN_RATE, MAX_RATE);
        self.len = content / self.rate;
        self.clamp_fades();
    }

    /// The right edge to `to`, with the same contents between the edges.
    pub fn stretch_end(&mut self, to: f64) {
        self.stretch(to - self.start);
    }

    pub fn stretch_start(&mut self, to: f64) {
        let end = self.end();
        self.stretch(end - to);
        self.start = end - self.len;
    }

    pub fn set_gain(&mut self, gain: f32) {
        self.gain = gain.clamp(0.05, 4.0);
    }

    pub fn set_fade_in(&mut self, len: f64) {
        self.fade_in = len.clamp(0.0, self.len - self.fade_out);
    }

    pub fn set_fade_out(&mut self, len: f64) {
        self.fade_out = len.clamp(0.0, self.len - self.fade_in);
    }

    /// Makes room for `a..b` on the row: the edges move out, the contents stay in place.
    pub fn grow(&mut self, a: f64, b: f64) {
        if a < self.start {
            self.offset = self.to_content(a);
            self.len += self.start - a;
            self.start = a;
        }
        if b > self.end() {
            self.len = b - self.start;
        }
    }

    /// Cuts the item at `t` and returns the right half, or nothing if `t` is not inside.
    /// A cut edge has no fade. A comp's halves both hold all of its lanes.
    fn split_off(&mut self, t: f64, id: Id) -> Option<Item> {
        if t <= self.start + MIN_LEN || t >= self.end() - MIN_LEN {
            return None;
        }
        let mut right = self.clone();
        right.id = id;
        right.offset = self.to_content(t);
        right.start = t;
        right.len = self.end() - t;
        right.fade_in = 0.0;
        self.len = t - self.start;
        self.fade_out = 0.0;
        self.clamp_fades();
        right.clamp_fades();
        Some(right)
    }

    /// The part between `a` and `b`, as an item of its own, or nothing.
    fn clipped(&self, a: f64, b: f64, id: Id) -> Option<Item> {
        let (s, e) = (self.start.max(a), self.end().min(b));
        if e - s < MIN_LEN {
            return None;
        }
        let mut it = self.clone();
        it.id = id;
        if s > self.start {
            it.offset = self.to_content(s);
            it.fade_in = 0.0;
        }
        if e < self.end() {
            it.fade_out = 0.0;
        }
        it.start = s;
        it.len = e - s;
        it.clamp_fades();
        Some(it)
    }

    /// Whether `next` carries on where this stops, with nothing to tell them apart: then
    /// the cut between them separates nothing.
    fn seamless(&self, next: &Item) -> bool {
        self.source == next.source
            && self.active == next.active
            && self.gain == next.gain
            && (self.rate - next.rate).abs() < NEAR
            && (self.end() - next.start).abs() < NEAR
            && (self.to_content(self.end()) - next.offset).abs() < NEAR
            && self.fade_out == 0.0
            && next.fade_in == 0.0
    }

    /// An audio item as what it plays on its row, its own fades included.
    pub fn span(&self) -> Span {
        let mut envs = Vec::new();
        self.fades(&mut envs);
        Span {
            source: self.source,
            out_start: self.start,
            out_end: self.end(),
            src_start: self.offset,
            rate: self.rate,
            gain: self.gain,
            envs,
            item: self.id,
        }
    }

    fn fades(&self, envs: &mut Vec<Env>) {
        if self.fade_in > 0.0 {
            envs.push(Env { from: self.start, to: self.start + self.fade_in });
        }
        if self.fade_out > 0.0 {
            envs.push(Env { from: self.end(), to: self.end() - self.fade_out });
        }
    }

    /// A span of a comp's contents (local time) as it lands on the comp's row: through
    /// the time map and the gain, not yet cut to the edges.
    pub fn map(&self, mut s: Span) -> Span {
        s.out_start = self.from_content(s.out_start);
        s.out_end = self.from_content(s.out_end);
        s.rate *= self.rate;
        s.gain *= self.gain;
        for e in &mut s.envs {
            e.from = self.from_content(e.from);
            e.to = self.from_content(e.to);
        }
        s
    }

    /// Everything the item holds on its row, playing or not: for an audio item itself, for
    /// a comp what it plays, cut to its edges, under its gain and fades.
    pub fn spans(&self) -> Vec<Span> {
        let Some(comp) = &self.comp else { return vec![self.span()] };
        let mut out: Vec<Span> = comp.plays().into_iter().filter_map(|s| self.map(s).clip(self.start, self.end())).collect();
        out.iter_mut().for_each(|s| self.fades(&mut s.envs));
        out
    }

    /// A copy under new ids, lanes and pieces included.
    fn duplicate(&self, next: &mut Id) -> Item {
        let mut it = self.clone();
        it.id = fresh(next);
        if let Some(comp) = &mut it.comp {
            for lane in &mut comp.lanes {
                let id = fresh(next);
                if comp.solo == Some(lane.id) {
                    comp.solo = Some(id);
                }
                lane.id = id;
                lane.items.iter_mut().for_each(|i| i.id = fresh(next));
            }
        }
        it
    }
}

/// What items play as if they lay on one row: each as it is, and where two overlap in part
/// they crossfade over the overlap.
pub fn spans(items: &[&Item]) -> Vec<Span> {
    let mut order = items.to_vec();
    order.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
    let mut out = Vec::new();
    for (i, it) in order.iter().enumerate() {
        let mut found = it.spans();
        if i > 0 {
            let over = order[i - 1].end().min(it.end());
            if over > it.start + NEAR {
                found.iter_mut().for_each(|s| s.envs.push(Env { from: it.start, to: over }));
            }
        }
        if let Some(next) = order.get(i + 1) {
            let over = it.end().min(next.end());
            if over > next.start + NEAR {
                found.iter_mut().for_each(|s| s.envs.push(Env { from: over, to: next.start }));
            }
        }
        out.extend(found);
    }
    out
}

fn merged(mut stretches: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    stretches.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for s in stretches {
        match out.last_mut() {
            Some(last) if s.0 <= last.1 + NEAR => last.1 = last.1.max(s.1),
            _ => out.push(s),
        }
    }
    out
}

impl Comp {
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.lanes.iter().flat_map(|l| l.items.iter())
    }

    fn items_mut(&mut self) -> impl Iterator<Item = &mut Item> {
        self.lanes.iter_mut().flat_map(|l| l.items.iter_mut())
    }

    pub fn item(&self, id: Id) -> Option<&Item> {
        self.items().find(|i| i.id == id)
    }

    pub fn item_mut(&mut self, id: Id) -> Option<&mut Item> {
        self.items_mut().find(|i| i.id == id)
    }

    /// The index of the lane that holds the piece.
    pub fn lane_of(&self, id: Id) -> Option<usize> {
        self.lanes.iter().position(|l| l.items.iter().any(|i| i.id == id))
    }

    /// From where to where the lanes hold anything, in local time.
    pub fn extent(&self) -> Option<(f64, f64)> {
        self.items().map(|i| (i.start, i.end())).reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
    }

    /// What is heard, as pieces in order: the active pieces of every lane, or every piece
    /// of the lane that is soloed.
    pub fn sounding(&self) -> Vec<&Item> {
        let mut out: Vec<&Item> = match self.solo.and_then(|id| self.lanes.iter().find(|l| l.id == id)) {
            Some(lane) => lane.items.iter().collect(),
            None => self.items().filter(|i| i.active).collect(),
        };
        out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
        out
    }

    /// What the comp plays, in local time.
    pub fn plays(&self) -> Vec<Span> {
        spans(&self.sounding())
    }

    /// Where neighbouring pieces of what is heard meet.
    pub fn cuts(&self) -> Vec<Cut> {
        let order = self.sounding();
        order
            .windows(2)
            .filter(|w| w[1].start <= w[0].end() + NEAR && w[1].start > w[0].start + NEAR && w[1].end() > w[0].end() + NEAR)
            .map(|w| {
                let fade = (w[0].end() - w[1].start).max(0.0);
                Cut { at: w[1].start + fade / 2.0, left: w[0].id, right: w[1].id, fade }
            })
            .collect()
    }

    /// The stretch of what plays at `c`: the active piece there, or the gap there, which
    /// ends at the pieces beside it or at `window`.
    pub fn stretch_at(&self, c: f64, window: (f64, f64)) -> (f64, f64) {
        let active: Vec<&Item> = self.items().filter(|i| i.active).collect();
        if let Some(it) = active.iter().filter(|i| i.start <= c && i.end() > c).max_by(|a, b| a.start.total_cmp(&b.start)) {
            return (it.start, it.end());
        }
        let before = active.iter().map(|i| i.end()).filter(|e| *e <= c).fold(window.0, f64::max);
        let after = active.iter().map(|i| i.start).filter(|s| *s > c).fold(window.1, f64::min);
        (before, after)
    }

    /// Cuts one piece at `t`; the right half's id.
    pub fn split(&mut self, id: Id, t: f64, next: &mut Id) -> Option<Id> {
        let lane = self.lane_of(id)?;
        let it = self.lanes[lane].items.iter_mut().find(|i| i.id == id)?;
        let right = it.split_off(t, *next)?;
        *next += 1;
        let made = right.id;
        self.lanes[lane].items.push(right);
        Some(made)
    }

    /// Cuts every piece of every lane that lies across `t`.
    pub fn split_all(&mut self, t: f64, next: &mut Id) {
        let ids: Vec<Id> = self.items().map(|i| i.id).collect();
        for id in ids {
            self.split(id, t, next);
        }
    }

    /// The ends of a choice, each moved to an edge of what plays if one is within
    /// `OVERHANG`: the start to the start of an active piece, the end to the end of one.
    fn snap(&self, a: f64, b: f64, keep: &[Id]) -> (f64, f64) {
        let near = |t: f64, edge: fn(&Item) -> f64| {
            self.items()
                .filter(|i| i.active && !keep.contains(&i.id) && i.overlaps(a, b))
                .map(edge)
                .filter(|e| (e - t).abs() <= OVERHANG)
                .min_by(|x, y| (x - t).abs().total_cmp(&(y - t).abs()))
                .unwrap_or(t)
        };
        (near(a, |i| i.start), near(b, Item::end))
    }

    /// Makes what is active between `c` and `d` inactive, but the pieces in `keep`. A
    /// piece that lies across an end is cut there. A piece beside the range that only
    /// reaches a little into it (its side of a crossfade) is left alone. Returns the lanes
    /// it changed.
    fn displace(&mut self, c: f64, d: f64, keep: &[Id], next: &mut Id) -> Vec<Id> {
        let reaches_in =
            |i: &Item| (i.start < c - NEAR && i.end() - c <= OVERHANG) || (i.end() > d + NEAR && d - i.start <= OVERHANG);
        let ids: Vec<Id> = self
            .items()
            .filter(|i| i.active && !keep.contains(&i.id) && i.start < d - MIN_LEN && i.end() > c + MIN_LEN && !reaches_in(i))
            .map(|i| i.id)
            .collect();
        let mut touched = Vec::new();
        for mut id in ids {
            let (start, end) = self.item(id).map(|i| (i.start, i.end())).unwrap();
            // A cut that cannot be made (the range is too short) leaves the piece playing.
            if start < c - NEAR {
                match self.split(id, c, next) {
                    Some(right) => id = right,
                    None => continue,
                }
            }
            if end > d + NEAR && self.split(id, d, next).is_none() {
                continue;
            }
            self.item_mut(id).unwrap().active = false;
            touched.extend(self.lane_of(id).map(|k| self.lanes[k].id));
        }
        touched
    }

    /// What lands between `a` and `b` (the pieces in `keep`) becomes what plays there.
    /// Returns from where to where what played was silenced.
    fn make_room(&mut self, a: f64, b: f64, keep: &[Id], next: &mut Id) -> (f64, f64) {
        let (c, d) = self.snap(a, b, keep);
        let mut touched = self.displace(c, d, keep, next);
        touched.extend(keep.iter().filter_map(|id| self.lane_of(*id)).map(|k| self.lanes[k].id));
        self.heal(c.min(a), d.max(b), &touched);
        (c, d)
    }

    /// Where what was silenced between `c` and `d` crossfaded with a neighbour that still
    /// plays, the pieces in `ids` that take its place reach as far as it did, if their
    /// recordings do: the crossfade at a cut survives another choice beside it.
    fn reach(&mut self, ids: &[Id], c: f64, d: f64) {
        let crossfades = |comp: &Comp, t: f64| {
            comp.items().any(|i| i.active && !ids.contains(&i.id) && i.start < t - NEAR && i.end() > t + NEAR)
        };
        let (at_start, at_end) = (crossfades(self, c), crossfades(self, d));
        let first =
            self.items().filter(|i| ids.contains(&i.id)).min_by(|x, y| x.start.total_cmp(&y.start)).map(|i| (i.id, i.start));
        let last =
            self.items().filter(|i| ids.contains(&i.id)).max_by(|x, y| x.end().total_cmp(&y.end())).map(|i| (i.id, i.end()));
        if let Some((id, _)) = first.filter(|(_, start)| at_start && c < *start && start - c <= OVERHANG) {
            self.item_mut(id).unwrap().trim_start(c);
        }
        if let Some((id, _)) = last.filter(|(_, end)| at_end && d > *end && d - end <= OVERHANG) {
            self.item_mut(id).unwrap().trim_end(d);
        }
    }

    /// The pieces of one lane between `a` and `b` become what plays there. The lane is cut
    /// at the ends of each stretch it has material in and those pieces are made active;
    /// what was active there on other lanes is cut at the same ends and made inactive.
    /// No other lane is cut. Returns the pieces made active.
    pub fn activate(&mut self, lane: Id, a: f64, b: f64, next: &mut Id) -> Vec<Id> {
        let Some(li) = self.lanes.iter().position(|l| l.id == lane) else { return Vec::new() };
        let own: Vec<Id> = self.lanes[li].items.iter().map(|i| i.id).collect();
        let (a, b) = self.snap(a, b, &own);
        // Only where the lane has something that does not play yet: a choice makes no
        // silence of its own, and cuts nothing that plays already.
        let silent = |i: &&Item| !i.active && i.overlaps(a, b);
        let stretches = merged(self.lanes[li].items.iter().filter(silent).map(|i| (i.start.max(a), i.end().min(b))).collect());
        let mut made = Vec::new();
        for (c, d) in stretches {
            if d - c < 4.0 * MIN_LEN {
                continue;
            }
            for t in [c, d] {
                let across: Vec<Id> = self.lanes[li].items.iter().filter(|i| !i.active).map(|i| i.id).collect();
                for id in across {
                    self.split(id, t, next);
                }
            }
            let inside = |i: &&Item| !i.active && i.start >= c - MIN_LEN && i.end() <= d + MIN_LEN;
            let ids: Vec<Id> = self.lanes[li].items.iter().filter(inside).map(|i| i.id).collect();
            self.lanes[li].items.iter_mut().filter(|i| ids.contains(&i.id)).for_each(|i| i.active = true);
            let (from, till) = self.make_room(c, d, &ids, next);
            let now: Vec<Id> = self.lanes[li].items.iter().filter(|i| i.active && i.overlaps(c, d)).map(|i| i.id).collect();
            self.reach(&now, from, till);
            made.extend(self.lanes[li].items.iter().filter(|i| i.active && i.overlaps(c, d)).map(|i| i.id));
        }
        made
    }

    /// A click on a piece: its lane plays over the stretch of what plays at `c` (a piece or
    /// a gap), or with `whole` over the clicked piece's own length.
    pub fn choose(&mut self, id: Id, c: f64, whole: bool, window: (f64, f64), next: &mut Id) -> Vec<Id> {
        let Some((lane, own)) = self.lane_of(id).zip(self.item(id)).map(|(k, i)| (self.lanes[k].id, (i.start, i.end()))) else {
            return Vec::new();
        };
        let (a, b) = if whole { own } else { self.stretch_at(c, window) };
        self.activate(lane, a, b, next)
    }

    /// Takes out the cuts on `lanes` between `a` and `b` (the ends included) that separate
    /// nothing any more: the two pieces carry on and differ in nothing.
    pub fn heal(&mut self, a: f64, b: f64, lanes: &[Id]) {
        for lane in self.lanes.iter_mut().filter(|l| lanes.contains(&l.id)) {
            lane.items.sort_by(|x, y| x.start.total_cmp(&y.start));
            let mut n = 0;
            while n + 1 < lane.items.len() {
                let (l, r) = (&lane.items[n], &lane.items[n + 1]);
                if l.seamless(r) && r.start >= a - NEAR && r.start <= b + NEAR {
                    let r = lane.items.remove(n + 1);
                    let l = &mut lane.items[n];
                    l.len = r.end() - l.start;
                    l.fade_out = r.fade_out;
                    l.lo = l.lo.min(r.lo);
                    l.hi = l.hi.max(r.hi);
                } else {
                    n += 1;
                }
            }
        }
    }

    /// A recording: a lane of its own, named after it, and it plays where it lies.
    pub fn add_take(&mut self, piece: Item, next: &mut Id) -> Id {
        let (id, start, end) = (piece.id, piece.start, piece.end());
        self.lanes.push(Lane { id: fresh(next), name: piece.name.clone(), items: vec![piece] });
        let (from, till) = self.make_room(start, end, &[id], next);
        self.reach(&[id], from, till);
        id
    }

    /// Copies land on the lane they come from if it is free where they land, else on the
    /// lane of copies; they play where they lie, whatever the original did.
    fn land_copies(&mut self, copies: Vec<(usize, Item)>, next: &mut Id) -> Vec<Id> {
        let made: Vec<Id> = copies.iter().map(|(_, c)| c.id).collect();
        for (from, mut copy) in copies {
            copy.active = true;
            let free = |l: &Lane| !l.items.iter().any(|i| i.overlaps(copy.start, copy.end()));
            let to = if free(&self.lanes[from]) {
                from
            } else {
                match self.lanes.iter().position(|l| l.name.starts_with(COPIES) && free(l)) {
                    Some(k) => k,
                    None => {
                        let n = self.lanes.iter().filter(|l| l.name.starts_with(COPIES)).count();
                        let name = if n == 0 { COPIES.to_string() } else { format!("{COPIES} {}", n + 1) };
                        self.lanes.push(Lane { id: fresh(next), name, items: Vec::new() });
                        self.lanes.len() - 1
                    }
                }
            };
            self.lanes[to].items.push(copy);
        }
        let landed = merged(self.items().filter(|i| made.contains(&i.id)).map(|i| (i.start, i.end())).collect());
        for (a, b) in landed {
            self.make_room(a, b, &made, next);
        }
        made
    }

    /// Copies of pieces, `delta` local seconds later, heard where they land.
    pub fn copy_pieces(&mut self, ids: &[Id], delta: f64, next: &mut Id) -> Vec<Id> {
        let mut copies = Vec::new();
        for (k, lane) in self.lanes.iter().enumerate() {
            for it in lane.items.iter().filter(|i| ids.contains(&i.id)) {
                let mut copy = it.clone();
                copy.id = fresh(next);
                copy.start += delta;
                copies.push((k, copy));
            }
        }
        self.land_copies(copies, next)
    }

    /// What plays between `a` and `b`, copied `delta` local seconds later as pieces of
    /// this comp. Nothing is cut where it is copied from.
    pub fn copy_range(&mut self, a: f64, b: f64, delta: f64, next: &mut Id) -> Vec<Id> {
        let mut copies = Vec::new();
        for (k, lane) in self.lanes.iter().enumerate() {
            for it in lane.items.iter().filter(|i| i.active) {
                if let Some(mut copy) = it.clipped(a, b, *next) {
                    *next += 1;
                    copy.start += delta;
                    copies.push((k, copy));
                }
            }
        }
        self.land_copies(copies, next)
    }

    /// Moves a cut to `to`: the end of the piece before it and the start of the piece after
    /// it, as far as both recordings reach, and with them the edges of the inactive pieces
    /// that were cut at the same place.
    pub fn move_cut(&mut self, left: Id, right: Id, to: f64) {
        let (Some(l), Some(r)) = (self.item(left), self.item(right)) else { return };
        let at = (r.start + l.end()) / 2.0;
        let d = (to - at)
            .min((l.hi - l.to_content(l.end())) / l.rate)
            .min(r.len - MIN_LEN)
            .max(MIN_LEN - l.len)
            .max(-(r.offset - r.lo) / r.rate);
        let (from, till) = (r.start - NEAR, l.end() + NEAR);
        let (l_end, r_start) = (l.end() + d, r.start + d);
        for it in self.items_mut() {
            if it.id == left {
                it.trim_end(l_end);
            } else if it.id == right {
                it.trim_start(r_start);
            } else if !it.active && it.start >= from && it.start <= till {
                it.trim_start(it.start + d);
            } else if !it.active && it.end() >= from && it.end() <= till {
                it.trim_end(it.end() + d);
            }
        }
    }

    /// The crossfade at a cut: both pieces reach `fade / 2` past it, as far as they can.
    pub fn set_cut_fade(&mut self, left: Id, right: Id, fade: f64) {
        let (Some(l), Some(r)) = (self.item(left), self.item(right)) else { return };
        let at = (r.start + l.end()) / 2.0;
        let half = (fade / 2.0).clamp(0.0, (l.len.min(r.len) / 2.0 - MIN_LEN).max(0.0));
        self.item_mut(left).unwrap().trim_end(at + half);
        self.item_mut(right).unwrap().trim_start(at - half);
    }

    pub fn delete(&mut self, ids: &[Id]) {
        self.lanes.iter_mut().for_each(|l| l.items.retain(|i| !ids.contains(&i.id)));
    }

    /// What does not play is deleted.
    pub fn clean_up(&mut self) {
        self.lanes.iter_mut().for_each(|l| l.items.retain(|i| i.active));
        self.solo = None;
    }
}

impl Track {
    pub fn new(name: &str, pool: (usize, usize)) -> Self {
        Self { name: name.to_string(), items: Vec::new(), pool, takes: 0 }
    }

    /// The performance the next simulated recording on this track is of.
    pub fn next_source(&self) -> usize {
        self.pool.0 + self.takes % (self.pool.1 - self.pool.0).max(1)
    }

    pub fn item(&self, id: Id) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn item_mut(&mut self, id: Id) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    pub fn comp(&self, id: Id) -> Option<&Comp> {
        self.item(id).and_then(|i| i.comp.as_ref())
    }

    pub fn comp_mut(&mut self, id: Id) -> Option<&mut Comp> {
        self.item_mut(id).and_then(|i| i.comp.as_mut())
    }

    /// What the track plays: its active items as one row.
    pub fn played(&self) -> Vec<Span> {
        spans(&self.items.iter().filter(|i| i.active).collect::<Vec<_>>())
    }

    pub fn end(&self) -> f64 {
        self.items.iter().map(Item::end).fold(0.0, f64::max)
    }

    /// The one place after every edit: an empty lane goes, a comp of one lane becomes that
    /// lane's pieces as plain items, and a comp knows how far its lanes reach.
    pub fn tidy(&mut self) {
        let mut out = Vec::new();
        for mut it in std::mem::take(&mut self.items) {
            let Some(comp) = &mut it.comp else {
                out.push(it);
                continue;
            };
            comp.lanes.retain(|l| !l.items.is_empty());
            if comp.solo.is_some_and(|s| !comp.lanes.iter().any(|l| l.id == s)) {
                comp.solo = None;
            }
            match comp.lanes.len() {
                0 => {}
                1 => out.extend(collapse(&it)),
                _ => {
                    if let Some((lo, hi)) = comp.extent() {
                        (it.lo, it.hi) = (lo, hi);
                    }
                    out.push(it);
                }
            }
        }
        self.items = out;
    }

    /// A recording between `start` and `end`. On empty track it is a plain item. Over an
    /// item it becomes a take of it: a plain item turns into a comp of two takes, a comp
    /// gets one more, and the comp grows to hold all of the recording. Returns the item
    /// on the track and the recording itself.
    pub fn record(&mut self, start: f64, end: f64, source: usize, source_len: f64, next: &mut Id) -> (Id, Id) {
        self.takes += 1;
        let name = format!("Take {}", self.takes);
        let (lo, hi) = ((start - HANDLE).max(0.0), (end + HANDLE).min(source_len));
        let mut piece = Item::audio(fresh(next), &name, source, start, end - start, start, (lo, hi));
        // A comp before a plain item: the recording belongs with the takes that are there.
        let over = |i: &Item| i.active && i.overlaps(start, end);
        let found = self.items.iter().position(|i| i.comp.is_some() && over(i)).or_else(|| self.items.iter().position(over));
        let Some(n) = found else {
            let id = piece.id;
            self.items.push(piece);
            return (id, id);
        };
        if self.items[n].comp.is_none() {
            // The item becomes the first take of a comp that sits where it sat: local time
            // is the track's time, for now.
            let first = self.items[n].clone();
            let lane = Lane { id: fresh(next), name: first.name.clone(), items: vec![first.clone()] };
            let mut comp = Item::audio(fresh(next), "Comp", 0, first.start, first.len, first.start, (first.start, first.end()));
            comp.comp = Some(Comp { lanes: vec![lane], solo: None });
            self.items[n] = comp;
        }
        let it = &mut self.items[n];
        it.grow(start, end);
        piece.start = it.to_content(start);
        piece.len *= it.rate;
        piece.rate = 1.0 / it.rate;
        let made = it.comp.as_mut().unwrap().add_take(piece, next);
        let id = it.id;
        self.tidy();
        (id, made)
    }

    /// Cuts an item of the track at `t`. A comp's halves each keep the lanes that have
    /// something on their side.
    pub fn split(&mut self, id: Id, t: f64, next: &mut Id) -> Option<Id> {
        let it = self.items.iter_mut().find(|i| i.id == id)?;
        let mut right = it.split_off(t, 0)?;
        for half in [&mut *it, &mut right] {
            let (w0, w1) = half.window();
            if let Some(comp) = &mut half.comp {
                comp.lanes.retain(|l| l.items.iter().any(|i| i.overlaps(w0, w1)));
            }
        }
        let right = right.duplicate(next);
        let made = right.id;
        self.items.push(right);
        self.tidy();
        Some(made)
    }

    /// Copies of items of the track, `delta` seconds later: comps of their own.
    pub fn copy(&mut self, ids: &[Id], delta: f64, next: &mut Id) -> Vec<Id> {
        let copies: Vec<Item> = self
            .items
            .iter()
            .filter(|i| ids.contains(&i.id))
            .map(|i| {
                let mut c = i.duplicate(next);
                c.start += delta;
                c
            })
            .collect();
        let made = copies.iter().map(|c| c.id).collect();
        self.items.extend(copies);
        made
    }

    pub fn delete(&mut self, ids: &[Id]) {
        self.items.retain(|i| !ids.contains(&i.id));
    }
}

/// A comp of one lane as plain items: that lane's pieces inside the comp's edges, through
/// its time map and gain. The comp's own fades are dropped.
fn collapse(it: &Item) -> Vec<Item> {
    let Some(comp) = &it.comp else { return vec![it.clone()] };
    let (w0, w1) = it.window();
    comp.lanes[0]
        .items
        .iter()
        .filter_map(|p| p.clipped(w0, w1, p.id))
        .map(|mut p| {
            p.start = it.from_content(p.start);
            p.len /= it.rate;
            p.rate *= it.rate;
            p.gain *= it.gain;
            p.active &= it.active;
            p
        })
        .collect()
}

impl Project {
    pub fn id(&mut self) -> Id {
        fresh(&mut self.next_id)
    }

    /// A track and the id counter, to call the track's operations with.
    pub fn tr(&mut self, track: usize) -> (&mut Track, &mut Id) {
        (&mut self.tracks[track], &mut self.next_id)
    }

    /// A comp of a track and the id counter.
    pub fn comp(&mut self, track: usize, id: Id) -> Option<(&mut Comp, &mut Id)> {
        let comp = self.tracks[track].comp_mut(id)?;
        Some((comp, &mut self.next_id))
    }

    pub fn played(&self, track: usize) -> Vec<Span> {
        self.tracks[track].played()
    }

    pub fn end(&self) -> f64 {
        self.tracks.iter().map(Track::end).fold(0.0, f64::max)
    }

    pub fn tidy(&mut self) {
        self.tracks.iter_mut().for_each(Track::tidy);
    }

    pub fn check(&self) -> Result<(), String> {
        fn item(it: &Item, piece: bool, seen: &mut std::collections::HashSet<Id>) -> Result<(), String> {
            let name = format!("{} ({})", it.name, it.id);
            if !seen.insert(it.id) {
                return Err(format!("{name}: id twice"));
            }
            if it.len <= 0.0 || it.rate <= 0.0 {
                return Err(format!("{name}: len {} rate {}", it.len, it.rate));
            }
            if it.fade_in < 0.0 || it.fade_out < 0.0 || it.fade_in + it.fade_out > it.len + NEAR {
                return Err(format!("{name}: fades {} + {} in {}", it.fade_in, it.fade_out, it.len));
            }
            let Some(comp) = &it.comp else {
                if it.offset < it.lo - NEAR || it.to_content(it.end()) > it.hi + NEAR {
                    return Err(format!("{name}: shows {}..{} of {}..{}", it.offset, it.to_content(it.end()), it.lo, it.hi));
                }
                return Ok(());
            };
            if piece {
                return Err(format!("{name}: a comp inside a comp"));
            }
            if comp.lanes.len() < 2 {
                return Err(format!("{name}: a comp of {} lanes", comp.lanes.len()));
            }
            for lane in &comp.lanes {
                if !seen.insert(lane.id) {
                    return Err(format!("{name}: lane id {} twice", lane.id));
                }
                if lane.items.is_empty() {
                    return Err(format!("{name}: lane {} is empty", lane.name));
                }
                lane.items.iter().try_for_each(|p| item(p, true, seen))?;
            }
            Ok(())
        }
        let mut seen = std::collections::HashSet::new();
        self.tracks.iter().flat_map(|t| &t.items).try_for_each(|it| item(it, false, &mut seen))
    }
}
