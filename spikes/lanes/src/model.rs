//! The model the spike tries: **there is no comp. A track has lanes, a recording is an
//! ordinary item on a lane, and every item says for itself whether it plays.**
//!
//! What a track plays is its active items, whatever lane they are on, as if they lay on one
//! row (`Track::played`). Where two of them overlap in part they crossfade over the
//! overlap; that is the only crossfade there is, and it is derived, not stored.
//!
//! Choosing is cutting and activating (`Track::activate`): the pieces of one lane in a
//! range become active, and whatever was active there on other lanes is cut at the range's
//! ends and made inactive (`Track::displace`). A recording and a copy land the same way.
//! Nothing else looks at lanes: move, trim, slip, stretch, split, fade and gain are each
//! an item's own.
//!
//! A "cut" (`Track::cuts`) is where two active pieces meet. It is derived too: moving it
//! trims both pieces, and the inactive pieces that were cut at the same place follow.
//!
//! Invariants (`Project::check`): an item has `len > 0`, `rate > 0`, fades that fit and a
//! window inside what was recorded (`lo..hi`); ids are unique in the project; a group id on
//! an item names a group of its track. That active pieces do not pile up is *not* an
//! invariant: any move can make them overlap, and then they crossfade or both sound.

use std::f64::consts::FRAC_PI_2;

pub type Id = u64;

/// The shortest an operation leaves an item.
pub const MIN_LEN: f64 = 0.01;
/// Within this two edges are the same.
pub const NEAR: f64 = 1e-6;
/// An active piece that reaches less than this past the end of a range being chosen is a
/// crossfade's overhang, not a piece: it is trimmed away and the newly chosen piece takes
/// the overhang over, so a crossfade at a cut survives a change of choice.
pub const OVERHANG: f64 = 0.25;
/// What a recording keeps beyond the place it was punched in and out (Cubase: pre-record),
/// so that its edges can be moved, crossfaded and slipped a little.
pub const HANDLE: f64 = 0.5;
pub const MIN_RATE: f64 = 0.25;
pub const MAX_RATE: f64 = 4.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: Id,
    pub name: String,
    pub source: usize,
    pub start: f64,
    pub len: f64,
    /// The source time at `start`. Slip changes this and nothing else.
    pub offset: f64,
    /// Source seconds per track second.
    pub rate: f64,
    pub gain: f32,
    pub fade_in: f64,
    pub fade_out: f64,
    /// Whether it plays. The one thing that decides what is heard where lanes overlap.
    pub active: bool,
    /// The comp it belongs to, if any: see `Group`.
    pub group: Option<Id>,
    /// What was recorded, in source time: trim and slip stay inside.
    pub lo: f64,
    pub hi: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub id: Id,
    pub name: String,
    pub items: Vec<Item>,
}

/// A comp, as far as the spike has one: a name over items of one track, active or not, on
/// any lanes. It does nothing to what plays. It is a handle: its strip on the track moves
/// and copies its members together.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: Id,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String,
    pub lanes: Vec<Lane>,
    /// A lane heard on its own, instead of the active pieces: for auditioning.
    pub solo: Option<Id>,
    pub groups: Vec<Group>,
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

/// One thing a track plays: `source` from `src_start` at `rate` source seconds per track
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
    pub item: Id,
}

impl Span {
    pub fn amp(&self, t: f64) -> f32 {
        self.envs.iter().fold(self.gain, |g, e| g * e.at(t))
    }

    pub fn src_at(&self, t: f64) -> f64 {
        self.src_start + (t - self.out_start) * self.rate
    }
}

/// Where two active pieces meet: they touch, or overlap in part (a crossfade of `fade`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub at: f64,
    pub left: Id,
    pub right: Id,
    pub fade: f64,
}

/// What `displace` found hanging over the ends of the range, and the group of what it
/// made inactive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Displaced {
    pub lo: f64,
    pub hi: f64,
    pub group: Option<Id>,
}

impl Item {
    pub fn end(&self) -> f64 {
        self.start + self.len
    }

    pub fn src_at(&self, t: f64) -> f64 {
        self.offset + (t - self.start) * self.rate
    }

    fn overlaps(&self, a: f64, b: f64) -> bool {
        self.start < b - NEAR && self.end() > a + NEAR
    }

    fn clamp_fades(&mut self) {
        self.fade_in = self.fade_in.clamp(0.0, self.len);
        self.fade_out = self.fade_out.clamp(0.0, self.len - self.fade_in);
    }

    pub fn move_to(&mut self, start: f64) {
        self.start = start.max(0.0);
    }

    /// The left edge to `to`, as far as the recording reaches; the audio stays in place.
    pub fn trim_start(&mut self, to: f64) {
        let to = to.min(self.end() - MIN_LEN).max(self.start - (self.offset - self.lo) / self.rate).max(0.0);
        let end = self.end();
        self.offset = self.src_at(to);
        self.start = to;
        self.len = end - to;
        self.clamp_fades();
    }

    pub fn trim_end(&mut self, to: f64) {
        let to = to.max(self.start + MIN_LEN).min(self.start + (self.hi - self.offset) / self.rate);
        self.len = to - self.start;
        self.clamp_fades();
    }

    /// The audio moves `d` seconds later under the fixed edges, as far as the recording
    /// reaches. Returns how far it went.
    pub fn slip(&mut self, d: f64) -> f64 {
        let to = (self.offset - d * self.rate).clamp(self.lo, (self.hi - self.len * self.rate).max(self.lo));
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

    /// The right edge to `to`, with the same audio between the edges.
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

    /// Cuts the item at `t` and returns the right half, or nothing if `t` is not inside.
    /// A cut edge has no fade.
    fn split_off(&mut self, t: f64, id: Id) -> Option<Item> {
        if t <= self.start + MIN_LEN || t >= self.end() - MIN_LEN {
            return None;
        }
        let mut right = self.clone();
        right.id = id;
        right.offset = self.src_at(t);
        right.start = t;
        right.len = self.end() - t;
        right.fade_in = 0.0;
        self.len = t - self.start;
        self.fade_out = 0.0;
        self.clamp_fades();
        right.clamp_fades();
        Some(right)
    }

    /// Whether `next` carries on where this stops, with nothing to tell them apart: then
    /// the cut between them says nothing and can go.
    fn seamless(&self, next: &Item) -> bool {
        self.source == next.source
            && self.active == next.active
            && self.group == next.group
            && self.gain == next.gain
            && (self.rate - next.rate).abs() < NEAR
            && (self.end() - next.start).abs() < NEAR
            && (self.src_at(self.end()) - next.offset).abs() < NEAR
            && self.fade_out == 0.0
            && next.fade_in == 0.0
    }

    pub fn span(&self) -> Span {
        let mut envs = Vec::new();
        if self.fade_in > 0.0 {
            envs.push(Env { from: self.start, to: self.start + self.fade_in });
        }
        if self.fade_out > 0.0 {
            envs.push(Env { from: self.end(), to: self.end() - self.fade_out });
        }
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
}

fn fresh(next: &mut Id) -> Id {
    *next += 1;
    *next - 1
}

/// What items play as if they lay on one row: each as it is, and where two overlap in part
/// they crossfade over the overlap.
pub fn spans(items: &[&Item]) -> Vec<Span> {
    let mut order = items.to_vec();
    order.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
    let mut out = Vec::new();
    for (i, it) in order.iter().enumerate() {
        let mut s = it.span();
        if i > 0 {
            let over = order[i - 1].end().min(it.end());
            if over > it.start + NEAR {
                s.envs.push(Env { from: it.start, to: over });
            }
        }
        if let Some(next) = order.get(i + 1) {
            let over = it.end().min(next.end());
            if over > next.start + NEAR {
                s.envs.push(Env { from: over, to: next.start });
            }
        }
        out.push(s);
    }
    out
}

impl Track {
    pub fn new(name: &str, pool: (usize, usize)) -> Self {
        Self { name: name.to_string(), lanes: Vec::new(), solo: None, groups: Vec::new(), pool, takes: 0 }
    }

    /// The performance the next simulated recording on this track is of.
    pub fn next_source(&self) -> usize {
        self.pool.0 + self.takes % (self.pool.1 - self.pool.0).max(1)
    }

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

    /// The index of the lane that holds the item.
    pub fn lane_of(&self, id: Id) -> Option<usize> {
        self.lanes.iter().position(|l| l.items.iter().any(|i| i.id == id))
    }

    /// What is heard, as items in order: the active pieces of every lane, or every piece of
    /// the lane that is soloed.
    pub fn sounding(&self) -> Vec<&Item> {
        let mut out: Vec<&Item> = match self.solo.and_then(|id| self.lanes.iter().find(|l| l.id == id)) {
            Some(lane) => lane.items.iter().collect(),
            None => self.items().filter(|i| i.active).collect(),
        };
        out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
        out
    }

    pub fn played(&self) -> Vec<Span> {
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

    pub fn end(&self) -> f64 {
        self.items().map(Item::end).fold(0.0, f64::max)
    }

    /// From where to where the items of a group lie.
    pub fn group_extent(&self, group: Id) -> Option<(f64, f64)> {
        let mut members = self.items().filter(|i| i.group == Some(group)).peekable();
        members.peek()?;
        Some(members.fold((f64::MAX, f64::MIN), |(a, b), i| (a.min(i.start), b.max(i.end()))))
    }

    pub fn members(&self, group: Id) -> Vec<Id> {
        self.items().filter(|i| i.group == Some(group)).map(|i| i.id).collect()
    }

    /// The first lane with nothing between `a` and `b`, or a new one at the bottom.
    fn free_lane(&mut self, a: f64, b: f64, next: &mut Id) -> usize {
        if let Some(n) = self.lanes.iter().position(|l| !l.items.iter().any(|i| i.overlaps(a, b))) {
            return n;
        }
        self.add_lane(next)
    }

    fn add_lane(&mut self, next: &mut Id) -> usize {
        let name = format!("Lane {}", self.lanes.len() + 1);
        self.lanes.push(Lane { id: fresh(next), name, items: Vec::new() });
        self.lanes.len() - 1
    }

    /// Cuts one item at `t`; the right half's id.
    pub fn split(&mut self, id: Id, t: f64, next: &mut Id) -> Option<Id> {
        let lane = self.lane_of(id)?;
        let it = self.lanes[lane].items.iter_mut().find(|i| i.id == id)?;
        let right = it.split_off(t, *next)?;
        *next += 1;
        let made = right.id;
        self.lanes[lane].items.push(right);
        Some(made)
    }

    /// Cuts every item of every lane that lies across `t`, but those in `keep`.
    pub fn split_all(&mut self, t: f64, keep: &[Id], next: &mut Id) {
        let ids: Vec<Id> = self.items().filter(|i| !keep.contains(&i.id)).map(|i| i.id).collect();
        for id in ids {
            self.split(id, t, next);
        }
    }

    /// Makes what is active between `c` and `d` inactive, but the items in `keep`: an
    /// active piece that lies across an end is cut there, and one that only hangs over an
    /// end a little (a crossfade's overhang) is trimmed to the end instead. A piece beside
    /// the range that only reaches a little into it (its neighbour's side of a crossfade)
    /// is left alone.
    pub fn displace(&mut self, c: f64, d: f64, keep: &[Id], next: &mut Id) -> Displaced {
        let mut found = Displaced { lo: c, hi: d, group: None };
        let reaches_in =
            |i: &Item| (i.start < c - NEAR && i.end() - c <= OVERHANG) || (i.end() > d + NEAR && d - i.start <= OVERHANG);
        let ids: Vec<Id> = self
            .items()
            .filter(|i| i.active && !keep.contains(&i.id) && i.start < d - MIN_LEN && i.end() > c + MIN_LEN && !reaches_in(i))
            .map(|i| i.id)
            .collect();
        for mut id in ids {
            let (start, end) = self.item(id).map(|i| (i.start, i.end())).unwrap();
            // A cut that cannot be made (the range is too short) leaves the piece playing.
            if start < c - NEAR {
                if c - start <= OVERHANG {
                    found.lo = found.lo.min(start);
                    self.item_mut(id).unwrap().trim_start(c);
                } else {
                    match self.split(id, c, next) {
                        Some(right) => id = right,
                        None => continue,
                    }
                }
            }
            if end > d + NEAR {
                if end - d <= OVERHANG {
                    found.hi = found.hi.max(end);
                    self.item_mut(id).unwrap().trim_end(d);
                } else if self.split(id, d, next).is_none() {
                    continue;
                }
            }
            let it = self.item_mut(id).unwrap();
            it.active = false;
            found.group = found.group.or(it.group);
        }
        found
    }

    /// The pieces of one lane between `a` and `b` become what plays there: the lane is cut
    /// at the ends of each stretch it has material in, those pieces are made active, and
    /// what was active there on other lanes is displaced. With `grid`, every other lane is
    /// cut at the ends too (the comp tool's swipe), so that a click on any lane's piece
    /// then switches the same stretch. Returns the pieces made active.
    pub fn activate(&mut self, lane: Id, a: f64, b: f64, grid: bool, next: &mut Id) -> Vec<Id> {
        let Some(li) = self.lanes.iter().position(|l| l.id == lane) else { return Vec::new() };
        // Only where the lane has something: a choice never makes silence.
        let mut stretches: Vec<(f64, f64)> =
            self.lanes[li].items.iter().filter(|i| i.overlaps(a, b)).map(|i| (i.start.max(a), i.end().min(b))).collect();
        stretches.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut merged: Vec<(f64, f64)> = Vec::new();
        for s in stretches {
            match merged.last_mut() {
                Some(last) if s.0 <= last.1 + NEAR => last.1 = last.1.max(s.1),
                _ => merged.push(s),
            }
        }
        let mut made = Vec::new();
        for (c, d) in merged {
            if d - c < 4.0 * MIN_LEN {
                continue;
            }
            for t in [c, d] {
                let across: Vec<Id> = self.lanes[li].items.iter().map(|i| i.id).collect();
                for id in across {
                    self.split(id, t, next);
                }
            }
            let ids: Vec<Id> =
                self.lanes[li].items.iter().filter(|i| i.start >= c - MIN_LEN && i.end() <= d + MIN_LEN).map(|i| i.id).collect();
            let found = self.displace(c, d, &ids, next);
            for it in self.lanes[li].items.iter_mut().filter(|i| ids.contains(&i.id)) {
                it.active = true;
                it.group = it.group.or(found.group);
                // The crossfades of what played here before are taken over.
                if found.lo < c && (it.start - c).abs() < NEAR {
                    it.trim_start(found.lo);
                }
                if found.hi > d && (it.end() - d).abs() < NEAR {
                    it.trim_end(found.hi);
                }
            }
            if grid {
                self.split_all(c, &ids, next);
                self.split_all(d, &ids, next);
            }
            self.heal(c, d);
            made.extend(self.lanes[li].items.iter().filter(|i| i.active && i.overlaps(c, d)).map(|i| i.id));
        }
        made
    }

    /// Takes out the cuts that a choice between `a` and `b` left without a meaning. Inside
    /// the range: on each lane, where the two pieces carry on and differ in nothing. At
    /// the range's ends: only when that holds on every lane cut there, so that the ends of
    /// a swipe stay cut on all lanes for as long as one lane changes at them.
    pub fn heal(&mut self, a: f64, b: f64) {
        let joins = |lane: &Lane| -> Vec<(Id, Id, f64, bool)> {
            let mut order: Vec<&Item> = lane.items.iter().collect();
            order.sort_by(|x, y| x.start.total_cmp(&y.start));
            order
                .windows(2)
                .filter(|w| (w[0].end() - w[1].start).abs() < NEAR)
                .map(|w| (w[0].id, w[1].id, w[1].start, w[0].seamless(w[1])))
                .collect()
        };
        let all: Vec<(Id, Id, f64, bool)> = self.lanes.iter().flat_map(joins).collect();
        let at_end = |t: f64| (t - a).abs() < NEAR || (t - b).abs() < NEAR;
        let end_free = |end: f64| all.iter().filter(|j| (j.2 - end).abs() < NEAR).all(|j| j.3);
        let (free_a, free_b) = (end_free(a), end_free(b));
        // From the right, so that a piece glued to its left neighbour has its own right one already.
        for (left, right, t, seamless) in all.into_iter().rev() {
            let inside = t > a + NEAR && t < b - NEAR;
            let at = if (t - a).abs() < NEAR { free_a } else { free_b };
            if seamless && (inside || (at_end(t) && at)) {
                self.glue(left, right);
            }
        }
    }

    /// Two pieces of a lane that carry on become one. The caller knows that they do.
    fn glue(&mut self, left: Id, right: Id) {
        let Some(lane) = self.lane_of(right) else { return };
        let Some(n) = self.lanes[lane].items.iter().position(|i| i.id == right) else { return };
        let r = self.lanes[lane].items.remove(n);
        if let Some(l) = self.lanes[lane].items.iter_mut().find(|i| i.id == left) {
            l.len = r.end() - l.start;
            l.fade_out = r.fade_out;
            l.lo = l.lo.min(r.lo);
            l.hi = l.hi.max(r.hi);
        }
    }

    /// A recording between `start` and `end`: an item on the first lane free there, active
    /// where it lies. The source is the performance at the track's own time.
    pub fn record(&mut self, start: f64, end: f64, source: usize, source_len: f64, next: &mut Id) -> Id {
        self.takes += 1;
        let item = Item {
            id: fresh(next),
            name: format!("Take {}", self.takes),
            source,
            start,
            len: end - start,
            offset: start,
            rate: 1.0,
            gain: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            active: true,
            group: None,
            lo: (start - HANDLE).max(0.0),
            hi: (end + HANDLE).min(source_len),
        };
        self.land(item, next)
    }

    /// Puts a new item on the first lane free where it lies, and makes it what plays there.
    pub fn land(&mut self, item: Item, next: &mut Id) -> Id {
        let (id, start, end) = (item.id, item.start, item.end());
        let lane = self.free_lane(start, end, next);
        self.lanes[lane].items.push(item);
        let found = self.displace(start, end, &[id], next);
        let it = self.item_mut(id).unwrap();
        it.group = it.group.or(found.group);
        if found.lo < start {
            it.trim_start(found.lo);
        }
        if found.hi > end {
            it.trim_end(found.hi);
        }
        self.heal(start, end);
        id
    }

    /// Moves a cut to `to`: the end of the piece before it and the start of the piece after
    /// it, as far as both recordings reach, and with them the edges of the inactive pieces
    /// that were cut at the same place.
    pub fn move_cut(&mut self, left: Id, right: Id, to: f64) {
        let (Some(l), Some(r)) = (self.item(left), self.item(right)) else { return };
        let at = (r.start + l.end()) / 2.0;
        let d = (to - at)
            .min((l.hi - l.src_at(l.end())) / l.rate)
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

    /// Copies of the items, `delta` seconds later. Each lane's copies go to the same lane if
    /// it is free where they land, else to a new lane; a group among them becomes a group of
    /// its own; and the active ones become what plays where they land.
    pub fn copy(&mut self, ids: &[Id], delta: f64, next: &mut Id) -> Vec<Id> {
        let mut made = Vec::new();
        let mut groups: Vec<(Id, Id)> = Vec::new();
        for li in 0..self.lanes.len() {
            let mut copies: Vec<Item> = self.lanes[li].items.iter().filter(|i| ids.contains(&i.id)).cloned().collect();
            if copies.is_empty() {
                continue;
            }
            for c in &mut copies {
                c.id = fresh(next);
                c.start += delta;
                if let Some(g) = c.group {
                    let to = match groups.iter().find(|(from, _)| *from == g) {
                        Some((_, to)) => *to,
                        None => {
                            let name =
                                self.groups.iter().find(|x| x.id == g).map_or("Comp".into(), |x| format!("{} copy", x.name));
                            let to = fresh(next);
                            self.groups.push(Group { id: to, name });
                            groups.push((g, to));
                            to
                        }
                    };
                    c.group = Some(to);
                }
            }
            let free = copies.iter().all(|c| !self.lanes[li].items.iter().any(|i| i.overlaps(c.start, c.end())));
            let to = if free { li } else { self.add_lane(next) };
            made.extend(copies.iter().map(|c| c.id));
            self.lanes[to].items.extend(copies);
        }
        // Where the copies play, as stretches: displaced once each, not once per piece.
        let mut landed: Vec<(f64, f64)> =
            self.items().filter(|i| made.contains(&i.id) && i.active).map(|i| (i.start, i.end())).collect();
        landed.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut stretches: Vec<(f64, f64)> = Vec::new();
        for s in landed {
            match stretches.last_mut() {
                Some(last) if s.0 <= last.1 + NEAR => last.1 = last.1.max(s.1),
                _ => stretches.push(s),
            }
        }
        for (a, b) in stretches {
            self.displace(a, b, &made, next);
        }
        made
    }

    pub fn group(&mut self, ids: &[Id], next: &mut Id) -> Id {
        let id = fresh(next);
        let n = self.groups.iter().filter(|g| !g.name.ends_with("copy")).count() + 1;
        self.groups.push(Group { id, name: format!("Comp {n}") });
        self.items_mut().filter(|i| ids.contains(&i.id)).for_each(|i| i.group = Some(id));
        self.drop_empty_groups();
        id
    }

    /// Everything between `a` and `b` on every lane becomes a group; what lies across an
    /// end is cut there.
    pub fn group_range(&mut self, a: f64, b: f64, next: &mut Id) -> Option<Id> {
        self.split_all(a, &[], next);
        self.split_all(b, &[], next);
        let ids: Vec<Id> = self.items().filter(|i| i.start >= a - MIN_LEN && i.end() <= b + MIN_LEN).map(|i| i.id).collect();
        (!ids.is_empty()).then(|| self.group(&ids, next))
    }

    pub fn ungroup(&mut self, group: Id) {
        self.items_mut().filter(|i| i.group == Some(group)).for_each(|i| i.group = None);
        self.drop_empty_groups();
    }

    fn drop_empty_groups(&mut self) {
        let used: Vec<Id> = self.items().filter_map(|i| i.group).collect();
        self.groups.retain(|g| used.contains(&g.id));
    }

    pub fn delete(&mut self, ids: &[Id]) {
        self.lanes.iter_mut().for_each(|l| l.items.retain(|i| !ids.contains(&i.id)));
        self.drop_empty_groups();
    }

    /// Cubase's "clean up lanes", and its "delete overlaps" with it: what does not play is
    /// deleted, what plays moves up to the first lane it fits on, and empty lanes go.
    pub fn clean_up(&mut self, next: &mut Id) {
        let mut items: Vec<Item> = self.lanes.iter_mut().flat_map(|l| l.items.drain(..)).filter(|i| i.active).collect();
        items.sort_by(|a, b| a.start.total_cmp(&b.start));
        self.lanes.clear();
        for it in items {
            let lane = self.free_lane(it.start, it.end(), next);
            self.lanes[lane].items.push(it);
        }
        self.solo = None;
        self.drop_empty_groups();
    }

    /// The items go, `item` comes in their place, and lanes left empty go too: a flatten.
    pub fn replace(&mut self, ids: &[Id], item: Item, next: &mut Id) -> Id {
        self.delete(ids);
        self.lanes.retain(|l| !l.items.is_empty());
        for (n, l) in self.lanes.iter_mut().enumerate() {
            l.name = format!("Lane {}", n + 1);
        }
        self.land(item, next)
    }
}

impl Project {
    pub fn id(&mut self) -> Id {
        fresh(&mut self.next_id)
    }

    /// A track and the id counter, to call the track's operations with.
    pub fn tr(&mut self, track: usize) -> (&mut Track, &mut Id) {
        (&mut self.tracks[track], &mut self.next_id)
    }

    pub fn played(&self, track: usize) -> Vec<Span> {
        self.tracks[track].played()
    }

    pub fn end(&self) -> f64 {
        self.tracks.iter().map(Track::end).fold(0.0, f64::max)
    }

    pub fn check(&self) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for tr in &self.tracks {
            for lane in &tr.lanes {
                if !seen.insert(lane.id) {
                    return Err(format!("lane id {} twice", lane.id));
                }
            }
            for it in tr.items() {
                let name = format!("{} ({})", it.name, it.id);
                if !seen.insert(it.id) {
                    return Err(format!("{name}: id twice"));
                }
                if it.len <= 0.0 || it.rate <= 0.0 || it.start < -NEAR {
                    return Err(format!("{name}: len {} rate {} start {}", it.len, it.rate, it.start));
                }
                if it.fade_in < 0.0 || it.fade_out < 0.0 || it.fade_in + it.fade_out > it.len + NEAR {
                    return Err(format!("{name}: fades {} + {} in {}", it.fade_in, it.fade_out, it.len));
                }
                if it.offset < it.lo - NEAR || it.src_at(it.end()) > it.hi + NEAR {
                    return Err(format!("{name}: shows {}..{} of {}..{}", it.offset, it.src_at(it.end()), it.lo, it.hi));
                }
                if it.group.is_some_and(|g| !tr.groups.iter().any(|x| x.id == g)) {
                    return Err(format!("{name}: its group is not one of the track's"));
                }
            }
        }
        Ok(())
    }
}
