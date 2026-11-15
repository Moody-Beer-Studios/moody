//! The model the spike tries: **a comp is an item that contains a small project.**
//!
//! A *row* is a list of items. A track is a row. A take is a row. Every item operation
//! (`move_to`, `trim_start`, `trim_end`, `slip`, `stretch_*`, `split`, `glue`, fades, gain)
//! is a function on a row, so it is the same code for an item on a track and for an item of
//! a take inside a comp. An item shows a window of its *contents*: for audio the contents
//! are a source file, for a comp they are takes and transitions on the comp's own local
//! timeline. `offset` says which contents time is at the item's start, `rate` how many
//! contents seconds pass per row second.
//!
//! What a row plays is defined once, by `eval_row`, as a list of `Span`s. The drawing, the
//! mixer and `flatten` all read that and nothing else.
//!
//! # What a comp plays: the fill rule
//!
//! The transitions are the *choice*: "from here on, this take". What *plays* at a local
//! time is the chosen take if it has an item there. If it has none, that time is in a gap
//! of the chosen take's stretch, and a gap is filled by the neighbour it touches: a gap at
//! the end of the stretch by the take chosen after it, reaching back; a gap at the start,
//! in the middle, or the whole stretch by the take chosen before it, carrying on. Each
//! falls back on the other side, and on takes chosen further away. Silence only when none
//! of them has anything (`Comp::playing_at`, `Comp::plan`). Transitions never move for it.
//!
//! # Invariants (`check` tests them)
//!
//! 1. An item has `len > 0`, `rate > 0`, fades `>= 0` and `fade_in + fade_out <= len`.
//! 2. Ids are unique within a row; take ids are unique within a comp.
//! 3. A comp has at least two takes and a take at least one item. All takes are equal:
//!    there is no main take. `tidy`, the one place for it, removes a take left empty and
//!    replaces a comp left with one take by plain items.
//! 4. A take's row holds audio items only (no comp inside a comp, in the spike).
//! 5. `first` and every transition name a take of the comp. A transition names a take
//!    (a row), never an item.
//! 6. Transitions are strictly ordered in local time, and none names the take that is
//!    already chosen before it. (That is a canonical form of the choice: it never looks at
//!    the takes' items.)
//! 7. Nothing links a transition to an item. No edit of a take's item (move, trim, slip,
//!    stretch, split, delete, mute, copy) changes a transition, and no edit of a transition
//!    changes an item. What an edit uncovers falls to the fill rule.
//! 8. A comp owns its contents: an edit inside one comp never changes another item. A
//!    split divides the contents between the halves; nothing is in both.
//!
//! Mute (`Item::muted`, `Take::muted`) is silence in place: a muted item or take still
//! holds its time for the fill rule, so nothing else is heard instead of it and
//! unmuting brings back exactly what was heard. `played` leaves muted spans out.
//!
//! What follows from these, and is tested: moving a comp changes what its row plays only by
//! a shift in time; slip by +x then -x is the identity; split then glue is the identity;
//! one time map (`offset`, `rate`) applies to every take, so takes stay in phase with each
//! other however the comp is slipped or stretched.

use std::f64::consts::FRAC_PI_2;

pub type Id = u64;

/// The shortest an operation leaves an item.
pub const MIN_LEN: f64 = 0.01;
/// The crossfade a new transition gets, in local seconds.
pub const DEFAULT_XFADE: f64 = 0.03;
/// The crossfade where a take's audio ends or starts inside a stretch and another take
/// carries on: short, so that it never clicks, and not something to set.
pub const CARRY_FADE: f64 = 0.01;
const EPS: f64 = 1e-9;
pub const MIN_RATE: f64 = 0.25;
pub const MAX_RATE: f64 = 4.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: Id,
    pub name: String,
    /// Where it starts on its row, and how long it is there, in the row's seconds.
    pub start: f64,
    pub len: f64,
    /// The contents time at `start`. Slip changes this and nothing else.
    pub offset: f64,
    /// Contents seconds per row second: 1 is unstretched, 2 plays twice as fast.
    pub rate: f64,
    pub gain: f32,
    pub fade_in: f64,
    pub fade_out: f64,
    /// Plays nothing, and is otherwise as it was: see the note on mute above.
    pub muted: bool,
    pub content: Content,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Audio { source: usize },
    Comp(Comp),
}

/// The contents of a comp item: takes, all equal, on a local timeline, and which of them
/// plays when.
#[derive(Clone, Debug, PartialEq)]
pub struct Comp {
    pub takes: Vec<Take>,
    /// The take that plays before the first transition.
    pub first: Id,
    pub transitions: Vec<Transition>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    pub id: Id,
    pub name: String,
    pub muted: bool,
    pub items: Vec<Item>,
}

/// "From `at` (local time) on, `take` plays", with a crossfade centred on `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub at: f64,
    pub take: Id,
    pub fade: f64,
}

/// A stretch of the choice: between two transitions, the take they name. Derived from the
/// transitions, never stored. The ends of the first and last are infinite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub start: f64,
    pub end: f64,
    pub take: Id,
}

/// A stretch of what plays: the take heard from `start` to `end` by the carry-on rule, or
/// silence. Derived, never stored. `fade_in` and `fade_out` are the crossfades with the
/// stretches beside it, each as the times it runs from and to (the same time twice: none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub start: f64,
    pub end: f64,
    pub take: Option<Id>,
    pub fade_in: (f64, f64),
    pub fade_out: (f64, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub tracks: Vec<Track>,
    /// Length of each source, seconds: how far an audio item can be trimmed open.
    pub source_lens: Vec<f64>,
    pub next_id: Id,
}

/// A row of the project: a track's, or a take's inside a comp on a track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowRef {
    Track(usize),
    Take { track: usize, comp: Id, take: Id },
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

/// One thing a row plays: `source` from `src_start` (seconds) at `rate` source seconds per
/// row second, between `out_start` and `out_end`, at `gain` times every ramp in `envs`.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub source: usize,
    pub out_start: f64,
    pub out_end: f64,
    pub src_start: f64,
    pub rate: f64,
    pub gain: f32,
    pub envs: Vec<Env>,
    /// From a muted item, take or comp: drawn, never played.
    pub muted: bool,
    /// The item of the row this comes from; for a comp, also the take and the take's item.
    pub item: Id,
    pub take: Option<Id>,
    pub inner: Option<Id>,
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
        if e - s <= EPS {
            return None;
        }
        self.src_start = self.src_at(s);
        self.out_start = s;
        self.out_end = e;
        Some(self)
    }
}

impl Item {
    pub fn audio(id: Id, name: &str, source: usize, start: f64, len: f64, offset: f64) -> Self {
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
            muted: false,
            content: Content::Audio { source },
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
        (self.offset, self.offset + self.len * self.rate)
    }

    pub fn comp(&self) -> Option<&Comp> {
        match &self.content {
            Content::Comp(c) => Some(c),
            Content::Audio { .. } => None,
        }
    }

    pub fn comp_mut(&mut self) -> Option<&mut Comp> {
        match &mut self.content {
            Content::Comp(c) => Some(c),
            Content::Audio { .. } => None,
        }
    }

    fn clamp_fades(&mut self) {
        self.fade_in = self.fade_in.clamp(0.0, self.len);
        self.fade_out = self.fade_out.clamp(0.0, self.len - self.fade_in);
    }

    /// A span of the contents (local time) as it lands on the item's row: through the
    /// item's time map and gain, not yet cut to its edges.
    pub fn map(&self, mut s: Span) -> Span {
        s.out_start = self.from_content(s.out_start);
        s.out_end = self.from_content(s.out_end);
        s.rate *= self.rate;
        s.gain *= self.gain;
        for e in &mut s.envs {
            e.from = self.from_content(e.from);
            e.to = self.from_content(e.to);
        }
        s.item = self.id;
        s
    }

    /// The part of the item between `a` and `b` on its row, or nothing. A cut edge has no
    /// fade.
    fn clipped(&self, a: f64, b: f64) -> Option<Item> {
        let (s, e) = (self.start.max(a), self.end().min(b));
        if e - s <= 1e-7 {
            return None;
        }
        let mut it = self.clone();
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
}

impl Comp {
    pub fn take(&self, id: Id) -> Option<&Take> {
        self.takes.iter().find(|t| t.id == id)
    }

    pub fn take_mut(&mut self, id: Id) -> Option<&mut Take> {
        self.takes.iter_mut().find(|t| t.id == id)
    }

    /// From the first start to the last end of anything in any take.
    pub fn extent(&self) -> Option<(f64, f64)> {
        let items = || self.takes.iter().flat_map(|t| t.items.iter());
        let start = items().map(|i| i.start).fold(f64::INFINITY, f64::min);
        let end = items().map(Item::end).fold(f64::NEG_INFINITY, f64::max);
        (end > start).then_some((start, end))
    }

    /// The take the transitions name at local time `c`: the choice, whether or not that
    /// take has anything there.
    pub fn take_at(&self, c: f64) -> Id {
        self.transitions.iter().rev().find(|t| t.at <= c).map_or(self.first, |t| t.take)
    }

    /// The stretches of the choice: what the transitions say, and no more.
    pub fn regions(&self) -> Vec<Region> {
        let mut out = Vec::with_capacity(self.transitions.len() + 1);
        let mut region = Region { start: f64::NEG_INFINITY, end: f64::INFINITY, take: self.first };
        for t in &self.transitions {
            region.end = t.at;
            out.push(region);
            region = Region { start: t.at, end: f64::INFINITY, take: t.take };
        }
        out.push(region);
        out
    }

    fn has(&self, take: Id, c: f64) -> bool {
        self.take(take).is_some_and(|t| t.items.iter().any(|i| i.start <= c && c < i.end()))
    }

    /// **The fill rule.** The take that plays at local time `c` is the chosen one if it has
    /// an item there. If not, `c` is in a gap of the chosen take's stretch, and a gap is
    /// filled by the neighbour it touches: a gap at the end of the stretch (and not at its
    /// start) by the takes chosen after it, nearest first, then by those chosen before; any
    /// other gap (at the start, in the middle, the whole stretch) by the takes chosen
    /// before it, nearest first, then by those chosen after; last, by a take chosen nowhere,
    /// in the order of the rows. No take has anything there: silence.
    pub fn playing_at(&self, c: f64) -> Option<Id> {
        let n = self.transitions.iter().take_while(|t| t.at <= c).count();
        let chosen = if n == 0 { self.first } else { self.transitions[n - 1].take };
        if self.has(chosen, c) {
            return Some(chosen);
        }
        // The gap around `c`, within the stretch.
        let from = if n == 0 { f64::NEG_INFINITY } else { self.transitions[n - 1].at };
        let to = self.transitions.get(n).map_or(f64::INFINITY, |t| t.at);
        let items = || self.take(chosen).into_iter().flat_map(|t| &t.items);
        let gap_from = items().map(Item::end).filter(|e| *e <= c).fold(from, f64::max);
        let gap_to = items().map(|i| i.start).filter(|s| *s > c).fold(to, f64::min);
        let at_end_only = gap_to >= to - EPS && gap_from > from + EPS;
        let before = self.transitions[..n.saturating_sub(1)].iter().rev().map(|t| t.take).chain((n > 0).then_some(self.first));
        let after = self.transitions[n..].iter().map(|t| t.take);
        let (before, after): (Vec<Id>, Vec<Id>) = (before.collect(), after.collect());
        let order = if at_end_only { [after, before] } else { [before, after] };
        // Last, a take that is chosen nowhere: there is silence only where no take has audio.
        order.into_iter().flatten().chain(self.takes.iter().map(|t| t.id)).find(|id| self.has(*id, c))
    }

    /// What plays when, by the fill rule, with the crossfades: derived, never stored.
    /// A change of take at a transition has that transition's crossfade, centred on it. A
    /// change where a take's audio starts or ends (a fill) has `CARRY_FADE`, placed on
    /// the side where both takes have audio. Next to silence there is none.
    pub fn plan(&self) -> Vec<Stretch> {
        let items = self.takes.iter().flat_map(|t| &t.items);
        let mut points: Vec<f64> = self.transitions.iter().map(|t| t.at).chain(items.flat_map(|i| [i.start, i.end()])).collect();
        points.sort_by(f64::total_cmp);
        points.dedup_by(|a, b| (*a - *b).abs() < EPS);
        // One time inside each stretch between two points.
        let mut inside = vec![points.first().map_or(0.0, |p| p - 1.0)];
        inside.extend(points.windows(2).map(|w| (w[0] + w[1]) / 2.0));
        inside.extend(points.last().map(|p| p + 1.0));
        let mut out: Vec<Stretch> = Vec::new();
        for (n, c) in inside.iter().enumerate() {
            let take = self.playing_at(*c);
            let start = if n == 0 { f64::NEG_INFINITY } else { points[n - 1] };
            let end = points.get(n).copied().unwrap_or(f64::INFINITY);
            match out.last_mut() {
                Some(last) if last.take == take => {
                    last.end = end;
                    last.fade_out = (end, end);
                }
                _ => out.push(Stretch { start, end, take, fade_in: (start, start), fade_out: (end, end) }),
            }
        }
        for n in 1..out.len() {
            let (a, b) = (out[n - 1], out[n]);
            let at = b.start;
            let room = (a.end - a.start).min(b.end - b.start);
            let window = match (self.transitions.iter().find(|t| (t.at - at).abs() < EPS), a.take, b.take) {
                (Some(t), _, _) => {
                    // Kept within the transitions beside it, whatever the takes hold: so
                    // that it is the same crossfade in both halves of a split.
                    let beside = self
                        .transitions
                        .iter()
                        .filter(|o| o.at != t.at)
                        .map(|o| (o.at - t.at).abs())
                        .fold(f64::INFINITY, f64::min);
                    let f = t.fade.min(beside).max(0.0);
                    (at - f / 2.0, at + f / 2.0)
                }
                (None, Some(_), Some(incoming)) => {
                    let f = CARRY_FADE.min(room / 2.0);
                    if self.has(incoming, at - f / 2.0) { (at - f, at) } else { (at, at + f) }
                }
                _ => continue,
            };
            if a.take.is_some() {
                out[n - 1].fade_out = window;
            }
            if b.take.is_some() {
                out[n].fade_in = window;
            }
        }
        out
    }

    /// The points where the playing take changes without a transition: where a gap is
    /// filled, at the edge of the audio that leaves or ends it. Derived from what plays,
    /// never stored, so they come and go with the gaps: an item moved away and back
    /// leaves the comp exactly as it was. The window shows them like transitions.
    pub fn fills(&self) -> Vec<f64> {
        let plan = self.plan();
        let stored = |at: f64| self.transitions.iter().any(|t| (t.at - at).abs() < EPS);
        plan.windows(2)
            .filter(|w| w[0].take.is_some() && w[1].take.is_some() && !stored(w[1].start))
            .map(|w| w[1].start)
            .collect()
    }

    /// Makes the fill point at `at` a stored transition, and returns its index: the takes
    /// that play on either side of it are chosen there outright, as far as the stretch
    /// and the next change of take go. What plays stays what played; there is nothing
    /// left to fill on those sides, and a transition that now only repeats the choice
    /// before it is gone (after a gap at the end of a stretch, the transition that ended
    /// that stretch; before a gap at its start, the one that began it). It keeps the short
    /// crossfade of a fill, centred now, until it is given another.
    pub fn realise(&mut self, at: f64) -> Option<usize> {
        let plan = self.plan();
        let n = plan.iter().position(|s| (s.start - at).abs() < EPS).filter(|n| *n > 0)?;
        let (before, after) = (plan[n - 1], plan[n]);
        let region = self.regions().into_iter().find(|r| r.start <= at && at < r.end)?;
        self.swipe(before.take?, before.start.max(region.start), at);
        self.swipe(after.take?, at, after.end.min(region.end));
        let i = self.transitions.iter().position(|t| (t.at - at).abs() < EPS)?;
        self.transitions[i].fade = CARRY_FADE;
        Some(i)
    }

    /// Makes the fill points that were not there `before` stored transitions. The window
    /// does this when an edit of a take's item ends, so that what the edit left is there
    /// to be seen and grabbed as transitions. The price: the item put back where it was
    /// does not take them away again.
    pub fn realise_new(&mut self, before: &[f64]) {
        let old = |at: f64| before.iter().any(|b| (b - at).abs() < EPS);
        for _ in 0..256 {
            let Some(at) = self.fills().into_iter().find(|at| !old(*at)) else { break };
            if self.realise(at).is_none() {
                break;
            }
        }
    }

    /// Makes the comp play, within `window`, what `was` says played there, where it would
    /// not by itself: there the take that played is chosen outright. For the operations
    /// that take audio or choices away from where the fill rule looks (a split, a glue, a
    /// take dropped), so that they change nothing that is heard. `points` are the times
    /// at which what played could change.
    fn keep(&mut self, was: &dyn Fn(f64) -> Option<Id>, points: &[f64], window: (f64, f64)) {
        let had: Vec<f64> = self.transitions.iter().map(|t| t.at).collect();
        for _ in 0..4 {
            let mut points: Vec<f64> =
                points.iter().copied().chain(self.plan().iter().map(|s| s.end)).chain([window.0, window.1]).collect();
            points.retain(|p| *p >= window.0 && *p <= window.1);
            points.sort_by(f64::total_cmp);
            points.dedup_by(|a, b| (*a - *b).abs() < EPS);
            let wrong: Vec<(Id, f64, f64)> = points
                .windows(2)
                .filter_map(|w| {
                    let mid = (w[0] + w[1]) / 2.0;
                    was(mid)
                        .filter(|take| self.playing_at(mid) != Some(*take) && self.take(*take).is_some())
                        .map(|take| (take, w[0], w[1]))
                })
                .collect();
            if wrong.is_empty() {
                break;
            }
            for (take, a, b) in wrong {
                self.swipe(take, a, b);
            }
        }
        // What was a fill had the short crossfade: so has the transition that replaces it.
        for t in self.transitions.iter_mut().filter(|t| !had.iter().any(|h| (h - t.at).abs() < EPS)) {
            t.fade = CARRY_FADE;
        }
    }

    /// Brings the transitions to their canonical form (invariant 6). Looks at nothing but
    /// the transitions.
    pub fn canonical(&mut self) {
        self.transitions.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut out: Vec<Transition> = Vec::with_capacity(self.transitions.len());
        for t in &self.transitions {
            // Two at one point: the later one is what plays from there.
            if out.last().is_some_and(|l| (l.at - t.at).abs() < EPS) {
                out.pop();
            }
            out.push(*t);
        }
        let mut playing = self.first;
        out.retain(|t| {
            let changes = t.take != playing;
            playing = t.take;
            changes
        });
        self.transitions = out;
    }

    /// The comping swipe: `take` plays from `a` to `b` (local time; either may be
    /// infinite). What played before `a` and after `b` still does.
    pub fn swipe(&mut self, take: Id, a: f64, b: f64) {
        let (a, b) = (a.min(b), a.max(b));
        if b - a <= EPS || self.take(take).is_none() {
            return;
        }
        let after = self.take_at(b);
        let fade_at = |at: f64| self.transitions.iter().find(|t| (t.at - at).abs() < EPS).map_or(DEFAULT_XFADE, |t| t.fade);
        let (fade_a, fade_b) = (fade_at(a), fade_at(b));
        self.transitions.retain(|t| t.at < a - EPS || t.at > b + EPS);
        if a.is_finite() {
            self.transitions.push(Transition { at: a, take, fade: fade_a });
        } else {
            self.first = take;
        }
        if b.is_finite() {
            self.transitions.push(Transition { at: b, take: after, fade: fade_b });
        }
        self.canonical();
    }

    /// Switches the whole stretch around local time `at` to `take`.
    pub fn switch(&mut self, at: f64, take: Id) {
        if let Some(r) = self.regions().into_iter().find(|r| r.start <= at && at < r.end) {
            self.swipe(take, r.start, r.end);
        }
    }

    /// Moves transition `i`, between its neighbours. No audio moves.
    pub fn move_transition(&mut self, i: usize, at: f64) {
        let lo = if i == 0 { f64::NEG_INFINITY } else { self.transitions[i - 1].at + MIN_LEN };
        let hi = self.transitions.get(i + 1).map_or(f64::INFINITY, |t| t.at - MIN_LEN);
        if let Some(t) = self.transitions.get_mut(i) {
            t.at = at.max(lo).min(hi);
        }
    }

    pub fn set_fade(&mut self, i: usize, fade: f64) {
        if let Some(t) = self.transitions.get_mut(i) {
            t.fade = fade.max(0.0);
        }
    }

    pub fn add_take(&mut self, id: Id, name: &str) -> &mut Take {
        self.takes.push(Take { id, name: name.to_string(), muted: false, items: Vec::new() });
        self.takes.last_mut().unwrap()
    }

    /// Removes a take. Where it was chosen, the choice before it carries on. False, and
    /// nothing done, when it is the last take. (`Project::remove_take` is the operation:
    /// it also turns a comp left with one take into plain items.)
    pub fn remove_take(&mut self, id: Id) -> bool {
        if self.takes.len() < 2 || self.take(id).is_none() {
            return false;
        }
        self.takes.retain(|t| t.id != id);
        if self.first == id {
            self.first = self.transitions.iter().find(|t| t.take != id).map_or(self.takes[0].id, |t| t.take);
        }
        self.transitions.retain(|t| t.take != id);
        self.canonical();
        true
    }
}

// ---- what a row plays ------------------------------------------------------------------

fn sorted(items: &[Item]) -> Vec<&Item> {
    let mut order: Vec<&Item> = items.iter().collect();
    order.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
    order
}

/// What a row holds as spans, those of muted things included and marked. Items that
/// overlap crossfade over the overlap: that is the ordinary item crossfade, and it is
/// derived here, not stored. What a row *plays* is these without the muted ones.
pub fn eval_row(items: &[Item]) -> Vec<Span> {
    let order = sorted(items);
    let mut out = Vec::new();
    for (i, it) in order.iter().enumerate() {
        let mut spans = eval_item(it);
        if i > 0 {
            let over = order[i - 1].end().min(it.end());
            if over > it.start + EPS {
                spans.iter_mut().for_each(|s| s.envs.push(Env { from: it.start, to: over }));
            }
        }
        if let Some(next) = order.get(i + 1) {
            let over = it.end().min(next.end());
            if over > next.start + EPS {
                spans.iter_mut().for_each(|s| s.envs.push(Env { from: over, to: next.start }));
            }
        }
        out.extend(spans);
    }
    out
}

/// What one item plays on its row, not counting crossfades with its neighbours.
pub fn eval_item(it: &Item) -> Vec<Span> {
    let mut spans = match &it.content {
        Content::Audio { source } => vec![Span {
            source: *source,
            out_start: it.start,
            out_end: it.end(),
            src_start: it.offset,
            rate: it.rate,
            gain: it.gain,
            envs: Vec::new(),
            muted: false,
            item: it.id,
            take: None,
            inner: None,
        }],
        Content::Comp(comp) => {
            let (w0, w1) = it.window();
            let mut out = Vec::new();
            for st in comp.plan() {
                // The stretch with its crossfades, inside the window.
                let (a, b) = (st.fade_in.0.max(w0), st.fade_out.1.min(w1));
                let Some(take) = st.take.and_then(|id| comp.take(id)).filter(|_| b - a > EPS) else { continue };
                for s in eval_row(&take.items) {
                    let Some(mut s) = s.clip(a, b) else { continue };
                    if st.fade_in.1 > st.fade_in.0 {
                        s.envs.push(Env { from: st.fade_in.0, to: st.fade_in.1 });
                    }
                    if st.fade_out.1 > st.fade_out.0 {
                        s.envs.push(Env { from: st.fade_out.1, to: st.fade_out.0 });
                    }
                    s.muted |= take.muted;
                    s.take = Some(take.id);
                    s.inner = Some(s.item);
                    out.push(it.map(s));
                }
            }
            out
        }
    };
    for s in &mut spans {
        s.muted |= it.muted;
        if it.fade_in > 0.0 {
            s.envs.push(Env { from: it.start, to: it.start + it.fade_in });
        }
        if it.fade_out > 0.0 {
            s.envs.push(Env { from: it.end(), to: it.end() - it.fade_out });
        }
    }
    spans
}

// ---- operations on an item of a row: the same for a track's row and a take's row -------

fn find(row: &mut [Item], id: Id) -> Option<&mut Item> {
    row.iter_mut().find(|i| i.id == id)
}

/// The contents an item could show: the whole source, or everything in the comp.
pub fn extent(it: &Item, lens: &[f64]) -> Option<(f64, f64)> {
    match &it.content {
        Content::Audio { source } => Some((0.0, lens.get(*source).copied().unwrap_or(0.0))),
        Content::Comp(c) => c.extent(),
    }
}

/// Move: only `start` changes. For a comp nothing inside changes, its contents being in
/// local time.
pub fn move_to(row: &mut [Item], id: Id, start: f64) {
    if let Some(it) = find(row, id) {
        it.start = start;
    }
}

/// Trims the start to `new_start`: reveals or hides contents, which stay where they are on
/// the row. Opens no further than the contents go.
pub fn trim_start(row: &mut [Item], id: Id, new_start: f64, lens: &[f64]) {
    let Some(it) = find(row, id) else { return };
    open_edge(it, new_start, false, lens);
    let open = extent(it, lens).map_or(0.0, |(a, _)| ((a - it.offset) / it.rate).min(0.0));
    let d = (new_start - it.start).min(it.len - MIN_LEN).max(open);
    it.offset += d * it.rate;
    it.start += d;
    it.len -= d;
    it.clamp_fades();
}

pub fn trim_end(row: &mut [Item], id: Id, new_end: f64, lens: &[f64]) {
    let Some(it) = find(row, id) else { return };
    open_edge(it, new_end, true, lens);
    let open = extent(it, lens).map_or(it.len, |(_, b)| ((b - it.offset) / it.rate).max(it.len));
    it.len = (new_end - it.start).max(MIN_LEN).min(open);
    it.clamp_fades();
}

/// A comp's edge trimmed outwards takes along the items of its takes that end exactly on
/// it, as far as their sources reach: so a comp opens the way an audio item does, in one
/// gesture, also over a cut that a split made. Inwards nothing inside changes.
fn open_edge(it: &mut Item, to: f64, end: bool, lens: &[f64]) {
    let edge = if end { it.end() } else { it.start };
    if (end && to <= edge) || (!end && to >= edge) {
        return;
    }
    let (edge, to) = (it.to_content(edge), it.to_content(to));
    let Some(comp) = it.comp_mut() else { return };
    for take in &mut comp.takes {
        let on_edge = |i: &Item| close(if end { i.end() } else { i.start }, edge);
        let ids: Vec<Id> = take.items.iter().filter(|i| on_edge(i)).map(|i| i.id).collect();
        for id in ids {
            if end {
                trim_end(&mut take.items, id, to, lens);
            } else {
                trim_start(&mut take.items, id, to, lens);
            }
        }
    }
}

/// Slip: the contents slide `d` row seconds later under the item's fixed edges. For a
/// comp that is every take and every transition together. Stops where the contents end.
/// Returns how far it went.
pub fn slip(row: &mut [Item], id: Id, d: f64, lens: &[f64]) -> f64 {
    let Some(it) = find(row, id) else { return 0.0 };
    let Some((a, b)) = extent(it, lens) else { return 0.0 };
    let shown = it.len * it.rate;
    // Between "contents start at the left edge" and "contents end at the right edge",
    // whichever way round those are, and never a jump from where it is now.
    let (lo, hi) = (a.min(b - shown).min(it.offset), a.max(b - shown).max(it.offset));
    let offset = (it.offset - d * it.rate).clamp(lo, hi);
    let went = (it.offset - offset) / it.rate;
    it.offset = offset;
    went
}

fn stretch(it: &mut Item, new_len: f64) {
    let min = it.len * it.rate / MAX_RATE;
    let max = it.len * it.rate / MIN_RATE;
    let new_len = new_len.clamp(min.max(MIN_LEN), max);
    let k = new_len / it.len;
    it.rate /= k;
    it.fade_in *= k;
    it.fade_out *= k;
    it.len = new_len;
}

/// Stretch by the end: the same contents in a new length. A comp's one time map covers
/// its takes and transitions alike, so they stay in step.
pub fn stretch_end(row: &mut [Item], id: Id, new_end: f64) {
    if let Some(it) = find(row, id) {
        stretch(it, new_end - it.start);
    }
}

pub fn stretch_start(row: &mut [Item], id: Id, new_start: f64) {
    if let Some(it) = find(row, id) {
        let end = it.end();
        stretch(it, end - new_start);
        it.start = end - it.len;
    }
}

pub fn set_fade_in(row: &mut [Item], id: Id, len: f64) {
    if let Some(it) = find(row, id) {
        it.fade_in = len.clamp(0.0, it.len - it.fade_out);
    }
}

pub fn set_fade_out(row: &mut [Item], id: Id, len: f64) {
    if let Some(it) = find(row, id) {
        it.fade_out = len.clamp(0.0, it.len - it.fade_in);
    }
}

pub fn toggle_mute(row: &mut [Item], id: Id) {
    if let Some(it) = find(row, id) {
        it.muted = !it.muted;
    }
}

pub fn set_gain(row: &mut [Item], id: Id, gain: f32) {
    if let Some(it) = find(row, id) {
        it.gain = gain.clamp(0.05, 4.0);
    }
}

/// Split at row time `at`: two items. The right one gets a new id, which is returned.
/// A comp is split through all its takes: each half holds its side of every take's items,
/// an item across the split being cut like a plain one (its piece can be trimmed back out
/// over the cut). Both halves keep every take and every transition; those past a half's
/// edge are dormant there.
pub fn split(row: &mut Vec<Item>, id: Id, at: f64, next_id: &mut Id) -> Option<Id> {
    let i = row.iter().position(|i| i.id == id)?;
    let it = &mut row[i];
    if at - it.start < MIN_LEN || it.end() - at < MIN_LEN {
        return None;
    }
    let mut right = it.clone();
    right.id = *next_id;
    *next_id += 1;
    right.offset = it.to_content(at);
    right.len = it.end() - at;
    right.start = at;
    right.fade_in = 0.0;
    right.clamp_fades();
    it.len = at - it.start;
    it.fade_out = 0.0;
    it.clamp_fades();
    let (from, to) = (it.offset, right.window().1);
    if let (Content::Comp(l), Content::Comp(r)) = (&mut it.content, &mut right.content) {
        let cut = right.offset;
        let whole = l.clone();
        for take in &mut l.takes {
            take.items = take.items.iter().filter_map(|i| i.clipped(f64::NEG_INFINITY, cut)).collect();
        }
        for take in &mut r.takes {
            take.items = take.items.iter().filter_map(|i| i.clipped(cut, f64::INFINITY)).collect();
            for piece in take
                .items
                .iter_mut()
                .filter(|i| close(i.start, cut) && l.takes.iter().flat_map(|t| &t.items).any(|p| p.id == i.id))
            {
                piece.id = *next_id;
                *next_id += 1;
            }
        }
        // The fill rule looks at where a take's audio is in its stretch, and each half has
        // lost the other's: where a half would fill a gap otherwise, what played is chosen.
        let points: Vec<f64> = whole.plan().iter().map(|s| s.end).collect();
        l.keep(&|c| whole.playing_at(c), &points, (from, cut));
        r.keep(&|c| whole.playing_at(c), &points, (cut, to));
    }
    let new = right.id;
    row.insert(i + 1, right);
    Some(new)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Glue `b` onto the end of `a`: the inverse of split. The two must touch. Returns the id
/// of the item that results.
///
/// - Audio and audio: it must carry on in the source, at one rate and gain.
/// - Comp and comp: one comp of what each showed. Takes with the same id are one row (the
///   halves of a split). Of two comps that share no take, takes that use the same source
///   share a row, and every other take keeps a row and its name; where the comp so made
///   would fill a gap otherwise than the two did, the take that played is chosen there
///   outright, so that it plays what the two played. Items cut at the join become whole
///   again when they carry on. What `a` had past the join and `b` before it is dropped.
/// - Audio and comp: refused.
///
/// A fade either had at the join is dropped.
pub fn glue(row: &mut Vec<Item>, a: Id, b: Id) -> Result<Id, &'static str> {
    let ia = row.iter().position(|i| i.id == a).ok_or("no such item")?;
    let ib = row.iter().position(|i| i.id == b).ok_or("no such item")?;
    let (left, right) = (&row[ia], &row[ib]);
    if !close(left.end(), right.start) {
        return Err("Glue: the items do not touch.");
    }
    let same_map = close(left.rate, right.rate) && (left.gain - right.gain).abs() < 1e-6;
    let join = left.to_content(left.end());
    let mut out = left.clone();
    match (&left.content, &right.content) {
        (Content::Audio { source: s }, Content::Audio { source: t }) => {
            if !same_map || s != t || !close(join, right.offset) || left.muted != right.muted {
                return Err("Glue: the audio does not carry on from one item into the other.");
            }
        }
        (Content::Comp(l), Content::Comp(r)) => {
            if !same_map || left.muted != right.muted {
                return Err("Glue: the comps differ in stretch, gain or mute.");
            }
            let shift = join - right.offset;
            out.content = Content::Comp(glue_comps(l, r, join, shift, (left.offset, right.window().1 + shift)));
        }
        _ => {
            return Err(
                "Glue: a comp and a plain item do not glue. Record over the item to make it a comp, or flatten the comp.",
            );
        }
    }
    out.fade_out = right.fade_out;
    out.len = left.len + right.len;
    out.clamp_fades();
    let id = out.id;
    row[ia] = out;
    row.remove(ib);
    Ok(id)
}

/// Whether `q` carries on where `p` ends: one piece of audio cut in two.
fn carries_on(p: &Item, q: &Item) -> bool {
    p.content == q.content
        && p.muted == q.muted
        && close(p.end(), q.start)
        && close(p.to_content(p.end()), q.offset)
        && close(p.rate, q.rate)
        && p.gain == q.gain
}

/// Adds `it` to a row, as one with the item it carries on from at `join`, if there is one.
fn rejoin(items: &mut Vec<Item>, it: Item, join: f64) {
    match items.iter_mut().find(|p| close(p.end(), join) && carries_on(p, &it)) {
        Some(p) => {
            p.len += it.len;
            p.fade_out = it.fade_out;
        }
        None => items.push(it),
    }
}

/// The sources a take uses, in order.
fn sources(take: &Take) -> Vec<usize> {
    let mut out: Vec<usize> =
        take.items.iter().filter_map(|i| if let Content::Audio { source } = i.content { Some(source) } else { None }).collect();
    out.sort();
    out.dedup();
    out
}

/// `l` up to local time `join`, then `r` (whose local time is `shift` behind `l`'s).
/// `window` is what the glued comp shows.
fn glue_comps(l: &Comp, r: &Comp, join: f64, shift: f64, window: (f64, f64)) -> Comp {
    // Which row each take of `r` lands on: its own from the split, else one of `l` that
    // uses the same source and is not yet taken, else a row of its own.
    let related = r.takes.iter().any(|t| l.take(t.id).is_some());
    let mut rows: Vec<(Id, Id)> = Vec::new();
    for t in &r.takes {
        let free = |id: Id| r.take(id).is_none() && !rows.iter().any(|(_, row)| *row == id);
        let shared = l.takes.iter().find(|o| !related && free(o.id) && sources(o) == sources(t)).map(|o| o.id);
        rows.push((t.id, if l.take(t.id).is_some() { t.id } else { shared.unwrap_or(t.id) }));
    }
    let row_of = |id: Id| rows.iter().find(|(from, _)| *from == id).map_or(id, |(_, row)| *row);
    let mut out = Comp { takes: Vec::new(), first: l.first, transitions: Vec::new() };
    for t in &l.takes {
        let items = t.items.iter().filter_map(|i| i.clipped(f64::NEG_INFINITY, join)).collect();
        out.takes.push(Take { id: t.id, name: t.name.clone(), muted: t.muted, items });
    }
    for t in &r.takes {
        let row = row_of(t.id);
        if out.take(row).is_none() {
            out.add_take(row, &t.name).muted = t.muted;
        }
        let items = &mut out.take_mut(row).unwrap().items;
        for i in &t.items {
            let mut i = i.clone();
            i.start += shift;
            if let Some(i) = i.clipped(join, f64::INFINITY) {
                rejoin(items, i, join);
            }
        }
    }
    out.transitions.extend(l.transitions.iter().filter(|t| t.at < join - EPS));
    let before = r.transitions.iter().rev().find(|t| t.at + shift < join - EPS).map_or(r.first, |t| t.take);
    out.transitions.push(Transition { at: join, take: row_of(before), fade: 0.0 });
    let after = r.transitions.iter().filter(|t| t.at + shift >= join - EPS);
    out.transitions.extend(after.map(|t| Transition { at: t.at + shift, take: row_of(t.take), fade: t.fade }));
    out.canonical();
    if !related {
        // Two comps bring two histories of choices, and a gap is filled from the history.
        // Where the one comp would fill a gap otherwise than the two did, the take that
        // played is chosen there, so that the glue changes nothing that is heard.
        let played = |c: f64| if c < join { l.playing_at(c) } else { r.playing_at(c - shift).map(row_of) };
        let points: Vec<f64> =
            l.plan().iter().map(|s| s.end).chain(r.plan().iter().map(|s| s.end + shift)).chain([join]).collect();
        out.keep(&played, &points, window);
    }
    out
}

/// A copy of an item at `start` on the same row, with a new id, which is returned. A copy
/// of a comp is a comp of its own: new take ids and item ids throughout, so nothing ties
/// it to the original (gluing the two goes by the rule for comps that share no take).
pub fn duplicate(row: &mut Vec<Item>, id: Id, start: f64, next_id: &mut Id) -> Option<Id> {
    let mut copy = row.iter().find(|i| i.id == id)?.clone();
    let mut fresh = || {
        *next_id += 1;
        *next_id - 1
    };
    copy.id = fresh();
    copy.start = start;
    if let Content::Comp(c) = &mut copy.content {
        for n in 0..c.takes.len() {
            let (old, new) = (c.takes[n].id, fresh());
            c.takes[n].id = new;
            c.takes[n].items.iter_mut().for_each(|i| i.id = fresh());
            if c.first == old {
                c.first = new;
            }
            // Old ids are all smaller than new ones, so no renamed take is renamed again.
            c.transitions.iter_mut().filter(|t| t.take == old).for_each(|t| t.take = new);
        }
    }
    let new = copy.id;
    row.push(copy);
    Some(new)
}

pub fn delete(row: &mut Vec<Item>, id: Id) {
    row.retain(|i| i.id != id);
}

/// After `id` was moved or trimmed: an item it now covers goes, an item it lies inside is
/// cut in two around it. A partial overlap stays: that is a crossfade.
pub fn resolve(row: &mut Vec<Item>, id: Id, next_id: &mut Id) {
    let Some((s, e)) = row.iter().find(|i| i.id == id).map(|i| (i.start, i.end())) else { return };
    row.retain(|i| i.id == id || !(i.start >= s - EPS && i.end() <= e + EPS));
    let around: Vec<Id> = row.iter().filter(|i| i.id != id && i.start < s && i.end() > e).map(|i| i.id).collect();
    for other in around {
        split(row, other, e, next_id);
        if let Some(mid) = split(row, other, s, next_id) {
            delete(row, mid);
        } else if let Some(i) = find(row, other) {
            // Too little left before it to split off: it just ends there.
            i.len = (s - i.start).max(1e-6);
            i.clamp_fades();
        }
    }
}

/// Replaces a comp by plain items of what it plays, each crossfade becoming an overlap.
/// The comp's own fades land on the first and last of them, which is not the same thing
/// when a fade is longer than that piece.
pub fn flatten(row: &mut Vec<Item>, id: Id, next_id: &mut Id) -> bool {
    flatten_as(row, id, next_id, true)
}

fn flatten_as(row: &mut Vec<Item>, id: Id, next_id: &mut Id, name_by_take: bool) -> bool {
    let Some(i) = row.iter().position(|i| i.id == id) else { return false };
    let it = row[i].clone();
    let Content::Comp(comp) = &it.content else { return false };
    let (w0, w1) = it.window();
    // Pieces in local time, with the crossfade a cut edge has to make up for.
    let mut pieces: Vec<(Item, f64, f64, Id)> = Vec::new();
    for st in comp.plan() {
        let (a, b) = (st.fade_in.0.max(w0), st.fade_out.1.min(w1));
        let Some(take) = st.take.and_then(|id| comp.take(id)) else { continue };
        for x in sorted(&take.items) {
            let Some(p) = x.clipped(a, b) else { continue };
            let cut_in = if p.start > x.start && close(p.start, st.fade_in.0) { st.fade_in.1 - st.fade_in.0 } else { 0.0 };
            let cut_out = if p.end() < x.end() && close(p.end(), st.fade_out.1) { st.fade_out.1 - st.fade_out.0 } else { 0.0 };
            pieces.push((p, cut_in, cut_out, take.id));
        }
    }
    let bounds: Vec<(f64, f64)> = pieces.iter().map(|(p, ..)| (p.start, p.end())).collect();
    let met = |n: usize, a: f64, b: f64| bounds.iter().enumerate().any(|(m, (s, e))| m != n && *s < b - EPS && *e > a + EPS);
    let mut out = Vec::new();
    for (n, (mut p, cut_in, cut_out, take)) in pieces.into_iter().enumerate() {
        // A crossfade into silence has no overlap to come from: it becomes a fade.
        if cut_in > 0.0 && !met(n, p.start, p.start + cut_in) {
            p.fade_in = cut_in;
        }
        if cut_out > 0.0 && !met(n, p.end() - cut_out, p.end()) {
            p.fade_out = cut_out;
        }
        if name_by_take {
            p.name = comp.take(take).map_or(p.name.clone(), |t| t.name.clone());
        }
        p.muted |= it.muted || comp.take(take).is_some_and(|t| t.muted);
        p.len /= it.rate;
        p.fade_in /= it.rate;
        p.fade_out /= it.rate;
        p.start = it.from_content(p.start);
        p.rate *= it.rate;
        p.gain *= it.gain;
        if p.start < it.start + it.fade_in {
            p.fade_in = p.fade_in.max(it.start + it.fade_in - p.start);
        }
        if p.end() > it.end() - it.fade_out {
            p.fade_out = p.fade_out.max(p.end() - (it.end() - it.fade_out));
        }
        p.fade_in = p.fade_in.min(p.len);
        p.clamp_fades();
        p.id = *next_id;
        *next_id += 1;
        out.push(p);
    }
    row.splice(i..=i, out);
    true
}

/// The one place that keeps invariant 3, to be called after every edit: a take with no
/// item left is removed (the choice falls to the takes beside it, as for any removed
/// take), and a comp with one take left becomes plain items of that take, as `flatten`
/// makes them. True when a comp went.
pub fn tidy(row: &mut Vec<Item>, next_id: &mut Id) -> bool {
    let mut collapsed = false;
    for id in row.iter().filter(|i| i.comp().is_some()).map(|i| i.id).collect::<Vec<_>>() {
        let Some(it) = find(row, id) else { continue };
        let window = it.window();
        let Some(comp) = it.comp_mut() else { continue };
        let was = comp.clone();
        while let Some(empty) = comp.takes.iter().find(|t| t.items.is_empty()).map(|t| t.id) {
            if !comp.remove_take(empty) {
                break;
            }
        }
        if comp.takes.len() != was.takes.len() {
            // With a take gone the choices are other ones: what played still plays.
            let points: Vec<f64> = was.plan().iter().map(|s| s.end).collect();
            comp.keep(&|c| was.playing_at(c), &points, window);
        }
        if comp.takes.len() == 1 {
            // The items keep their own names: they are what the take held.
            flatten_as(row, id, next_id, false);
            collapsed = true;
        }
    }
    collapsed
}

// ---- the project -----------------------------------------------------------------------

impl Project {
    pub fn id(&mut self) -> Id {
        self.next_id += 1;
        self.next_id - 1
    }

    pub fn item(&self, track: usize, id: Id) -> Option<&Item> {
        self.tracks.get(track)?.items.iter().find(|i| i.id == id)
    }

    pub fn item_mut(&mut self, track: usize, id: Id) -> Option<&mut Item> {
        self.tracks.get_mut(track)?.items.iter_mut().find(|i| i.id == id)
    }

    pub fn comp_mut(&mut self, track: usize, id: Id) -> Option<&mut Comp> {
        self.item_mut(track, id)?.comp_mut()
    }

    pub fn row(&self, r: RowRef) -> Option<&Vec<Item>> {
        match r {
            RowRef::Track(t) => self.tracks.get(t).map(|t| &t.items),
            RowRef::Take { track, comp, take } => self.item(track, comp)?.comp()?.take(take).map(|t| &t.items),
        }
    }

    pub fn row_mut(&mut self, r: RowRef) -> Option<&mut Vec<Item>> {
        match r {
            RowRef::Track(t) => self.tracks.get_mut(t).map(|t| &mut t.items),
            RowRef::Take { track, comp, take } => self.comp_mut(track, comp)?.take_mut(take).map(|t| &mut t.items),
        }
    }

    /// What a track plays: the one definition the drawing and the mixer read.
    pub fn played(&self, track: usize) -> Vec<Span> {
        let mut spans = self.tracks.get(track).map(|t| eval_row(&t.items)).unwrap_or_default();
        spans.retain(|s| !s.muted);
        spans
    }

    pub fn end(&self) -> f64 {
        self.tracks.iter().flat_map(|t| &t.items).map(Item::end).fold(0.0, f64::max)
    }

    /// A recording of `source` lands on `track` from `start` for `len` seconds.
    ///
    /// - Over nothing: a plain item.
    /// - Over plain items: they and the recording become one comp. Its first take is the
    ///   old items as they were, its second the recording; neither is special.
    /// - Over a comp: one more take in it. The comp grows over the recording where it
    ///   overhangs, as far as the items beside it allow.
    ///
    /// The new take plays over the stretch it was recorded on. Returns the item's id.
    pub fn record(&mut self, track: usize, start: f64, len: f64, source: usize) -> Option<Id> {
        self.record_at(track, start, len, source, 0.0)
    }

    /// `record`, of the source from `offset` seconds in.
    pub fn record_at(&mut self, track: usize, start: f64, len: f64, source: usize, offset: f64) -> Option<Id> {
        let end = start + len;
        let rec = self.id();
        let take_id = self.id();
        let items = &mut self.tracks.get_mut(track)?.items;
        let under = |i: &Item| i.start < end - EPS && i.end() > start + EPS;
        if let Some(n) = items.iter().position(|i| under(i) && i.comp().is_some()) {
            let id = items[n].id;
            // Its neighbours on the row, which it must not grow over.
            let lo = items.iter().filter(|i| i.id != id && i.end() <= items[n].start + EPS).map(Item::end).fold(0.0, f64::max);
            let hi = items
                .iter()
                .filter(|i| i.id != id && i.start >= items[n].end() - EPS)
                .map(|i| i.start)
                .fold(f64::INFINITY, f64::min);
            let it = &mut items[n];
            // Inside a stretched comp the recording is stretched the other way, so that
            // it plays as it was played.
            let mut new = Item::audio(rec, "rec", source, it.to_content(start), len * it.rate, offset);
            new.rate = 1.0 / it.rate;
            let (a, b) = (new.start, new.end());
            let (new_start, new_end) = (it.start.min(start).max(lo.min(it.start)), it.end().max(end).min(hi.max(it.end())));
            it.offset = it.to_content(new_start);
            it.start = new_start;
            it.len = new_end - new_start;
            let comp = it.comp_mut()?;
            let name = format!("Take {}", comp.takes.len() + 1);
            new.name = name.clone();
            comp.add_take(take_id, &name).items.push(new);
            comp.swipe(take_id, a, b);
            return Some(id);
        }
        let mut new = Item::audio(rec, "Take 2", source, start, len, offset);
        let old: Vec<Item> = items.iter().filter(|i| under(i)).cloned().collect();
        if old.is_empty() {
            new.name = "rec".into();
            items.push(new);
            return Some(rec);
        }
        items.retain(|i| !under(i));
        let from = old.iter().map(|i| i.start).fold(start, f64::min);
        let to = old.iter().map(Item::end).fold(end, f64::max);
        let old_take = self.next_id;
        let comp_id = self.next_id + 1;
        self.next_id += 2;
        let name = old[0].name.clone();
        // Local time is the row's time as it was: nothing has to be shifted.
        let mut comp = Comp { takes: Vec::new(), first: old_take, transitions: Vec::new() };
        comp.add_take(old_take, "Take 1").items = old;
        comp.add_take(take_id, "Take 2").items.push(new);
        comp.swipe(take_id, start, end);
        self.tracks[track].items.push(Item {
            id: comp_id,
            name,
            start: from,
            len: to - from,
            offset: from,
            rate: 1.0,
            gain: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            muted: false,
            content: Content::Comp(comp),
        });
        Some(comp_id)
    }

    /// Removes a take of a comp. Where it was chosen, the choice before it carries on. A
    /// comp left with one take becomes plain items: true when that happened.
    pub fn remove_take(&mut self, track: usize, comp: Id, take: Id) -> Option<bool> {
        if !self.comp_mut(track, comp)?.remove_take(take) {
            return None;
        }
        Some(self.tidy())
    }

    /// `tidy` for every track.
    pub fn tidy(&mut self) -> bool {
        let mut next = self.next_id;
        let mut collapsed = false;
        for t in &mut self.tracks {
            collapsed |= tidy(&mut t.items, &mut next);
        }
        self.next_id = next;
        collapsed
    }

    /// Tests the invariants at the top of this file.
    pub fn check(&self) -> Result<(), String> {
        for (n, t) in self.tracks.iter().enumerate() {
            check_row(&t.items, false).map_err(|e| format!("track {n}: {e}"))?;
        }
        Ok(())
    }
}

fn check_row(items: &[Item], inside: bool) -> Result<(), String> {
    for (n, it) in items.iter().enumerate() {
        let name = &it.name;
        if !(it.len > 0.0 && it.rate > 0.0 && it.start.is_finite() && it.offset.is_finite()) {
            return Err(format!("{name}: start {} len {} rate {} offset {}", it.start, it.len, it.rate, it.offset));
        }
        if it.fade_in < 0.0 || it.fade_out < 0.0 || it.fade_in + it.fade_out > it.len + 1e-6 {
            return Err(format!("{name}: fades {} + {} in {}", it.fade_in, it.fade_out, it.len));
        }
        if items[..n].iter().any(|o| o.id == it.id) {
            return Err(format!("{name}: id {} twice in a row", it.id));
        }
        let Content::Comp(c) = &it.content else { continue };
        if inside {
            return Err(format!("{name}: a comp inside a comp"));
        }
        if c.takes.len() < 2 {
            return Err(format!("{name}: a comp with {} take", c.takes.len()));
        }
        if c.take(c.first).is_none() {
            return Err(format!("{name}: plays a take it has not got first"));
        }
        let mut playing = c.first;
        let mut at = f64::NEG_INFINITY;
        for t in &c.transitions {
            if c.take(t.take).is_none() || t.take == playing || t.at <= at || !t.at.is_finite() || t.fade < 0.0 {
                return Err(format!("{name}: transition {t:?} after {at} playing {playing}"));
            }
            (playing, at) = (t.take, t.at);
        }
        for (k, take) in c.takes.iter().enumerate() {
            if c.takes[..k].iter().any(|o| o.id == take.id) {
                return Err(format!("{name}: take id {} twice", take.id));
            }
            if take.items.is_empty() {
                return Err(format!("{name}: take {} has no item", take.name));
            }
            check_row(&take.items, true).map_err(|e| format!("{name} / {}: {e}", take.name))?;
        }
    }
    Ok(())
}
