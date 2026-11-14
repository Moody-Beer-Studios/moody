//! Takes and comps (SPEC C-1 to C-6). A track's first lane is its main lane and the others
//! are take lanes. The comp says, by time, which take lane is heard instead of the main
//! lane. Takes are lanes, comps are ranges: nothing here cuts an item, it only works out
//! which parts of which items are heard, the same way for the engine, the window and
//! flattening (ARCHITECTURE §4).

use crate::{CompId, Content, Error, Fade, FadeShape, Item, ItemId, Lane, LaneId, MIN_ITEM_LEN, Track};
use serde::{Deserialize, Serialize};

/// The crossfade a comp boundary has until it is given another (C-4).
pub const COMP_FADE: Fade = Fade { len: 0.02, shape: FadeShape::EqualPower, bend: 0.0 };

fn comp_fade() -> Fade {
    COMP_FADE
}

/// Positions closer than this are the same place.
const NEAR: f64 = 1e-9;

/// From `start` to `end`, seconds, the track plays the take lane `lane`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompSeg {
    pub start: f64,
    pub end: f64,
    pub lane: LaneId,
    /// The crossfade at `start`, centred on it.
    #[serde(default = "comp_fade")]
    pub fade: Fade,
    /// The crossfade at `end` when no segment follows straight on; when one does, that
    /// segment's `fade` is the one heard.
    #[serde(default = "comp_fade")]
    pub end_fade: Fade,
}

impl CompSeg {
    pub fn new(lane: LaneId, start: f64, end: f64) -> Self {
        Self { start, end, lane, fade: COMP_FADE, end_fade: COMP_FADE }
    }
}

/// A stretch of time in which one lane of a track is heard. The first runs from minus
/// infinity and the last to infinity. A fade is the crossfade centred on that edge; there
/// is none at the infinite ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub start: f64,
    pub end: f64,
    pub lane: LaneId,
    pub fade_in: Option<Fade>,
    pub fade_out: Option<Fade>,
}

/// Part of an item as it is heard: the same item (and id) with a later start or an
/// earlier end where a comp boundary cuts it off, and the crossfades as its fades. The
/// level of the comp (`Comp`) it is in is in the item's gain.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub lane: LaneId,
    pub item: Item,
    /// The fades of the comp the piece is in, which may run across several pieces, so
    /// they cannot be the piece's own.
    pub outer: Option<Envelope>,
}

/// A fade in from `start` and a fade out to `end`, laid over whatever plays between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Envelope {
    pub start: f64,
    pub end: f64,
    pub fade_in: Fade,
    pub fade_out: Fade,
}

impl Envelope {
    /// The gain, 0 to 1, at `t`.
    pub fn level(&self, t: f64) -> f64 {
        let mut level = 1.0;
        if self.fade_in.len > 0.0 && t < self.start + self.fade_in.len {
            level *= self.fade_in.gain((t - self.start) / self.fade_in.len);
        }
        if self.fade_out.len > 0.0 && t > self.end - self.fade_out.len {
            level *= self.fade_out.gain((self.end - t) / self.fade_out.len);
        }
        level
    }
}

/// A comp: takes that belong together, worked on as one item in the top row of a track
/// with takes, like a bus they play through. It has a level and fades of its own, laid
/// over whatever its takes play. A take is in it because it was recorded or put there,
/// not because it overlaps: membership is stored (`items`). `start` and `end` are the
/// span of its takes, which `settle` keeps them to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comp {
    pub id: CompId,
    pub start: f64,
    pub end: f64,
    #[serde(default)]
    pub gain_db: f64,
    #[serde(default)]
    pub fade_in: Fade,
    #[serde(default)]
    pub fade_out: Fade,
    /// Items of the track's take lanes; each take item is in exactly one comp.
    pub items: Vec<ItemId>,
}

impl Comp {
    /// A comp of `items` from `start` to `end`, at 0 dB with no fades.
    pub fn new(items: Vec<ItemId>, start: f64, end: f64) -> Self {
        Self { id: CompId::new(), start, end, gain_db: 0.0, fade_in: Fade::default(), fade_out: Fade::default(), items }
    }

    pub fn len(&self) -> f64 {
        self.end - self.start
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Shortens the fades so that together they fit in the comp.
    pub fn fit_fades(&mut self) {
        let len = self.len().max(0.0);
        self.fade_in.len = self.fade_in.len.clamp(0.0, len);
        self.fade_out.len = self.fade_out.len.clamp(0.0, len - self.fade_in.len);
    }

    /// The fades as an envelope, when there are any.
    pub fn envelope(&self) -> Option<Envelope> {
        (self.fade_in.len > 0.0 || self.fade_out.len > 0.0).then_some(Envelope {
            start: self.start,
            end: self.end,
            fade_in: self.fade_in,
            fade_out: self.fade_out,
        })
    }

    /// Whether `t` is inside it.
    pub fn holds(&self, t: f64) -> bool {
        self.start - NEAR <= t && t <= self.end + NEAR
    }
}

impl Track {
    /// The lane the track plays wherever the comp says nothing.
    pub fn main_lane(&self) -> &Lane {
        &self.lanes[0]
    }

    /// Whether the track has lanes besides its main lane.
    pub fn has_takes(&self) -> bool {
        self.lanes.len() > 1
    }

    pub fn lane(&self, id: LaneId) -> Option<&Lane> {
        self.lanes.iter().find(|l| l.id == id)
    }

    /// Which lane is heard when, in order, covering all of time.
    pub fn regions(&self) -> Vec<Region> {
        let main = self.lanes[0].id;
        let mut out = Vec::new();
        let (mut from, mut fade_in) = (f64::NEG_INFINITY, None);
        for (n, seg) in self.comp.iter().enumerate() {
            if seg.start > from + NEAR {
                out.push(Region { start: from, end: seg.start, lane: main, fade_in, fade_out: Some(seg.fade) });
            }
            let next = self.comp.get(n + 1).filter(|next| next.start <= seg.end + NEAR);
            let fade_out = next.map_or(seg.end_fade, |next| next.fade);
            out.push(Region {
                start: seg.start,
                end: seg.end,
                lane: seg.lane,
                fade_in: Some(seg.fade),
                fade_out: Some(fade_out),
            });
            (from, fade_in) = (seg.end, Some(fade_out));
        }
        out.push(Region { start: from, end: f64::INFINITY, lane: main, fade_in, fade_out: None });
        out
    }

    /// What the track plays, lane by lane: what the comp picks, crossfaded at its
    /// boundaries, leaving out muted lanes. When `audition` is one of the track's lanes,
    /// that lane plays alone and whole instead. Muted items are included.
    pub fn pieces(&self, audition: Option<LaneId>) -> Vec<Piece> {
        let regions = match audition.filter(|a| self.lane(*a).is_some()) {
            Some(lane) => {
                vec![Region { start: f64::NEG_INFINITY, end: f64::INFINITY, lane, fade_in: None, fade_out: None }]
            }
            None => {
                let heard = self.regions().into_iter().filter(|r| self.lane(r.lane).is_some_and(|l| !l.mute));
                heard.flat_map(|r| self.within_comps(r)).collect()
            }
        };
        let crossfaded: Vec<(LaneId, Vec<Item>)> =
            self.lanes.iter().map(|lane| (lane.id, with_crossfades(&lane.items))).collect();
        let mut out = Vec::new();
        for region in regions {
            let Some((lane, items)) = crossfaded.iter().find(|(id, _)| *id == region.lane) else { continue };
            // What the main lane plays inside a comp goes through the comp like its takes:
            // the comp is the bus for all that is heard in it.
            let through = self.through(&region);
            out.extend(items.iter().filter_map(|item| clip(item, &region)).map(|mut item| {
                item.gain_db += through.map_or(0.0, |c| c.gain_db);
                Piece { lane: *lane, item, outer: through.and_then(Comp::envelope) }
            }));
        }
        // A piece keeps the id of its item, and so is in its item's comp.
        for piece in &mut out {
            if let Some(comp) = self.comp_with(piece.item.id) {
                piece.item.gain_db += comp.gain_db;
                piece.outer = comp.envelope();
            }
        }
        out
    }

    /// The comp that `region`, of the main lane, lies in and so plays through; the edges
    /// are as near as `within_comps` cuts them.
    pub(crate) fn through(&self, region: &Region) -> Option<&Comp> {
        let inside = |c: &&Comp| c.start - NEAR <= region.start && region.end <= c.end + NEAR;
        self.comps.iter().filter(|_| region.lane == self.lanes[0].id).find(inside)
    }

    /// `region` as it is, or when it is of the main lane and reaches across the edge of a
    /// comp, cut there without a fade: the part inside plays through the comp.
    pub(crate) fn within_comps(&self, region: Region) -> Vec<Region> {
        if region.lane != self.lanes[0].id {
            return vec![region];
        }
        let mut edges: Vec<f64> = self.comps.iter().flat_map(|c| [c.start, c.end]).collect();
        edges.retain(|e| *e > region.start + NEAR && *e < region.end - NEAR);
        edges.sort_by(f64::total_cmp);
        let mut out = Vec::with_capacity(edges.len() + 1);
        let mut rest = region;
        for edge in edges {
            out.push(Region { end: edge, fade_out: Some(Fade::default()), ..rest });
            rest = Region { start: edge, fade_in: Some(Fade::default()), ..rest };
        }
        out.push(rest);
        out
    }

    /// The items of the take lanes, which comps are made of.
    pub fn take_items(&self) -> impl Iterator<Item = &Item> {
        self.lanes.iter().skip(1).flat_map(|l| l.items.iter())
    }

    pub fn find_comp(&self, id: CompId) -> Option<&Comp> {
        self.comps.iter().find(|c| c.id == id)
    }

    /// The comp `item` is in.
    pub fn comp_with(&self, item: ItemId) -> Option<&Comp> {
        self.comps.iter().find(|c| c.items.contains(&item))
    }

    /// The comp that `at` is in. Where two meet, the later one.
    pub fn comp_at(&self, at: f64) -> Option<&Comp> {
        self.comps.iter().rev().find(|c| c.holds(at))
    }
}

/// The comps of `track` put right after an edit, given the track as it was `before` it
/// (`None` when it is new or just loaded). Run after every action (`Txn::fit_comps`):
/// - members that are gone, or no longer on a take lane, leave their comp;
/// - a take item in no comp joins the comp whose span (before or now) it overlaps most,
///   else founds one of its own;
/// - a comp without members goes, and each spans its members;
/// - comps that come to overlap are merged. The one this edit changed keeps its id and
///   level (the earlier one when both or neither changed); the fade in is the earlier
///   one's and the fade out the later one's;
/// - fades are shortened to fit.
pub fn settle(track: &Track, before: Option<&Track>) -> Vec<Comp> {
    let mut takes: Vec<&Item> = track.take_items().collect();
    takes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
    let item = |id: ItemId| takes.iter().find(|i| i.id == id).copied();
    let mut placed: Vec<ItemId> = Vec::with_capacity(takes.len());
    let mut comps: Vec<Comp> = track.comps.clone();
    for comp in &mut comps {
        comp.items.retain(|id| {
            let keep = item(*id).is_some() && !placed.contains(id);
            if keep {
                placed.push(*id);
            }
            keep
        });
    }
    let over = |c: &Comp, i: &Item| {
        let hull = span(c.items.iter().filter_map(|id| item(*id)));
        let (lo, hi) = hull.map_or((c.start, c.end), |(lo, hi)| (lo.min(c.start), hi.max(c.end)));
        i.end().min(hi) - i.start.max(lo)
    };
    for orphan in takes.iter().filter(|i| !placed.contains(&i.id)) {
        let best = comps.iter_mut().filter(|c| over(c, orphan) > OVERLAP_MIN).max_by(|a, b| {
            let (a, b) = (over(a, orphan), over(b, orphan));
            a.total_cmp(&b)
        });
        match best {
            Some(comp) => {
                comp.items.push(orphan.id);
                (comp.start, comp.end) = (comp.start.min(orphan.start), comp.end.max(orphan.end()));
            }
            None => comps.push(Comp::new(vec![orphan.id], orphan.start, orphan.end())),
        }
    }
    comps.retain(|c| !c.items.is_empty());
    for comp in &mut comps {
        let (start, end) = span(comp.items.iter().filter_map(|id| item(*id))).expect("a comp left has members");
        (comp.start, comp.end) = (start, end);
    }
    comps.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
    let edited = |c: &Comp| {
        let was = before.and_then(|b| b.find_comp(c.id));
        was.is_none_or(|was| was.start != c.start || was.end != c.end || was.items != c.items)
    };
    let mut out: Vec<Comp> = Vec::with_capacity(comps.len());
    for comp in comps {
        match out.last_mut() {
            Some(last) if comp.start < last.end - OVERLAP_MIN => {
                let fade_in = if comp.start < last.start { comp.fade_in } else { last.fade_in };
                let fade_out = if comp.end > last.end { comp.fade_out } else { last.fade_out };
                let (start, end) = (last.start.min(comp.start), last.end.max(comp.end));
                if edited(&comp) && !edited(last) {
                    (last.id, last.gain_db) = (comp.id, comp.gain_db);
                }
                let mut items = std::mem::take(&mut last.items);
                items.extend(&comp.items);
                (last.start, last.end, last.fade_in, last.fade_out, last.items) = (start, end, fade_in, fade_out, items);
            }
            _ => out.push(comp),
        }
    }
    for comp in &mut out {
        comp.fit_fades();
    }
    out
}

/// `comps` with `incoming` among them: a comp it comes over becomes one with it, as when
/// an edit makes comps meet (`settle`). The result keeps the id, level and items of
/// `incoming`, gets the fade in of the earlier and the fade out of the later, and holds
/// the members of all.
pub fn join(comps: &[Comp], incoming: Comp) -> Vec<Comp> {
    let (hit, mut out): (Vec<&Comp>, Vec<Comp>) = {
        let hit = |c: &&Comp| c.start < incoming.end - OVERLAP_MIN && incoming.start < c.end - OVERLAP_MIN;
        (comps.iter().filter(hit).collect(), comps.iter().filter(|c| !hit(c)).cloned().collect())
    };
    let mut joined = incoming;
    for other in hit {
        if other.start < joined.start {
            joined.fade_in = other.fade_in;
        }
        if other.end > joined.end {
            joined.fade_out = other.fade_out;
        }
        joined.start = joined.start.min(other.start);
        joined.end = joined.end.max(other.end);
        joined.items.extend(&other.items);
    }
    joined.fit_fades();
    out.push(joined);
    out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
    out
}

/// From the start of the first of `items` to the end of the last.
fn span<'a>(items: impl Iterator<Item = &'a Item>) -> Option<(f64, f64)> {
    items.fold(None, |acc, i| Some(acc.map_or((i.start, i.end()), |(lo, hi): (f64, f64)| (lo.min(i.start), hi.max(i.end())))))
}

/// The items of `track` that `comp`, which it had, is worked into: those of its take
/// lanes, or, once it has none, those that were not on its main lane `before` the edit
/// (what flattening left) and those of the main lane that `played` there whole inside the
/// comp, and so through it.
fn shaped_items<'a>(track: &'a Track, before: &Track, played: &[Piece], comp: &Comp) -> Vec<&'a Item> {
    if track.has_takes() {
        return track.take_items().collect();
    }
    let main = &before.lanes[0];
    let through = |i: &Item| {
        let whole = |p: &Piece| (p.item.start - i.start).abs() <= NEAR && (p.item.len - i.len).abs() <= NEAR;
        played.iter().any(|p| p.lane == main.id && p.item.id == i.id && whole(p) && comp.holds((i.start + i.end()) * 0.5))
    };
    track.items().filter(|i| main.items.iter().all(|m| m.id != i.id) || through(i)).collect()
}

/// The items of `track` that change when `comps` are worked into them, for a track that
/// is left with no takes and so has nowhere to keep them: the level goes into every item
/// in the comp's span, the fade in onto its first item and the fade out onto its last,
/// as far as they fit there and where they are longer than the item's own. An item that
/// was on the main lane `before` the edit takes part when it was heard whole inside the comp:
/// the comp is the bus for all that plays in it (`Track::pieces`).
pub fn bake(track: &Track, before: &Track, comps: &[Comp]) -> Vec<Item> {
    let mut out = Vec::new();
    let played = if comps.is_empty() { Vec::new() } else { before.pieces(None) };
    for comp in comps {
        let mut items: Vec<Item> = shaped_items(track, before, &played, comp)
            .into_iter()
            .filter(|i| comp.holds((i.start + i.end()) * 0.5))
            .cloned()
            .collect();
        items.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
        let count = items.len();
        for (n, item) in items.iter_mut().enumerate() {
            item.gain_db += comp.gain_db;
            // MIDI items have no fades: the level, heard as velocity, is all they take.
            if item.is_midi() {
                continue;
            }
            if n == 0 && comp.fade_in.len > item.fade_in.len {
                item.fade_in = Fade { len: comp.fade_in.len.min(item.len - item.fade_out.len).max(0.0), ..comp.fade_in };
            }
            if n + 1 == count && comp.fade_out.len > item.fade_out.len {
                item.fade_out = Fade { len: comp.fade_out.len.min(item.len - item.fade_in.len).max(0.0), ..comp.fade_out };
            }
        }
        out.extend(items.into_iter().filter(|item| track.items().all(|was| was != item)));
    }
    out
}

/// Why `comps` cannot be the comps of a track, if they cannot: each runs from a time to a
/// later one, in order without overlapping, with fades that fit and a level that is a
/// number, and no item is in two.
pub fn check_comps(comps: &[Comp]) -> Result<(), Error> {
    for (n, comp) in comps.iter().enumerate() {
        if !(comp.start.is_finite() && comp.end.is_finite() && comp.start >= 0.0 && comp.end > comp.start) {
            return Err(Error::Invalid("a comp runs from a time to a later one".into()));
        }
        let fades = [comp.fade_in.len, comp.fade_out.len];
        if fades.iter().any(|f| !f.is_finite() || *f < 0.0) || fades[0] + fades[1] > comp.len() + 1e-9 {
            return Err(Error::Invalid("the fades of a comp are negative or longer than the comp".into()));
        }
        if comp.gain_db.is_nan() || comp.gain_db == f64::INFINITY {
            return Err(Error::Invalid("the level of a comp is not a number".into()));
        }
        if comps.get(n + 1).is_some_and(|next| next.start < comp.end - OVERLAP_MIN) {
            return Err(Error::Invalid("comps must be in order and not overlap".into()));
        }
        let later = &comps[n + 1..];
        if later.iter().any(|c| c.id == comp.id) {
            return Err(Error::Invalid(format!("comp {} is there twice", comp.id)));
        }
        if comp
            .items
            .iter()
            .enumerate()
            .any(|(k, id)| comp.items[k + 1..].contains(id) || later.iter().any(|c| c.items.contains(id)))
        {
            return Err(Error::Invalid("an item is in one comp at most".into()));
        }
    }
    Ok(())
}

impl Track {
    /// As `pieces`, with nothing heard from `from` to `until` (to the end when `None`): the
    /// track is being recorded over. The cuts are clipped as comp boundaries are, with the
    /// same short crossfade as a fade.
    pub fn pieces_silent(&self, audition: Option<LaneId>, from: f64, until: Option<f64>) -> Vec<Piece> {
        let outside = [
            Region { start: f64::NEG_INFINITY, end: from, lane: LaneId::new(), fade_in: None, fade_out: Some(COMP_FADE) },
            Region {
                start: until.unwrap_or(f64::INFINITY),
                end: f64::INFINITY,
                lane: LaneId::new(),
                fade_in: Some(COMP_FADE),
                fade_out: None,
            },
        ];
        let outside = &outside[..if until.is_some() { 2 } else { 1 }];
        let mut out = Vec::new();
        for piece in self.pieces(audition) {
            for region in outside {
                out.extend(clip(&piece.item, region).map(|item| Piece { lane: piece.lane, item, outer: piece.outer }));
            }
        }
        out
    }
}

/// Overlaps shorter than this are not crossfades: items that meet are rounded into one
/// another by the arithmetic of seconds.
pub const OVERLAP_MIN: f64 = 1e-6;

/// Where two items on one lane overlap, and so crossfade (SPEC D-3). There is no object
/// for it in the document: it is the overlap, the earlier item's fade out and the later
/// item's fade in, whose shapes it uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossfade {
    pub earlier: ItemId,
    pub later: ItemId,
    /// The start of the later item.
    pub start: f64,
    /// The end of the earlier item.
    pub end: f64,
}

impl Crossfade {
    pub fn len(&self) -> f64 {
        self.end - self.start
    }

    pub fn is_empty(&self) -> bool {
        self.len() <= 0.0
    }
}

/// The overlapping pairs of audio items, as indices into `items`, which are in order of
/// start. Each item crossfades with the one before it that it runs past; an item that
/// lies wholly inside another is not crossfaded at all (it plays with its own fades, and
/// the item around it carries on under it), and an item that overlaps two at once
/// crossfades with the one that starts later.
fn overlaps(items: &[&Item]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut prev: Option<usize> = None;
    for (n, item) in items.iter().enumerate() {
        // Clicks and notes do not crossfade.
        if !matches!(item.content, Content::Audio { .. }) {
            continue;
        }
        let Some(p) = prev else {
            prev = Some(n);
            continue;
        };
        let before = items[p];
        if item.start >= before.end() - OVERLAP_MIN {
            prev = Some(n);
        } else if item.end() > before.end() + OVERLAP_MIN && item.start > before.start + OVERLAP_MIN {
            out.push((p, n));
            prev = Some(n);
        }
    }
    out
}

/// The crossfades of a lane's `items`, by start.
pub fn crossfades(items: &[Item]) -> Vec<Crossfade> {
    let mut sorted: Vec<&Item> = items.iter().collect();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.id.cmp(&b.id)));
    let pair = |(a, b): (usize, usize)| Crossfade {
        earlier: sorted[a].id,
        later: sorted[b].id,
        start: sorted[b].start,
        end: sorted[a].end(),
    };
    overlaps(&sorted).into_iter().map(pair).collect()
}

/// `items` as they are heard: within an overlap the earlier item fades out and the later
/// fades in over the whole of it, each in its own shape. Muted items take no part, and
/// where the other fade of an item would run into the crossfade it is shortened.
pub fn with_crossfades(items: &[Item]) -> Vec<Item> {
    let mut out = items.to_vec();
    let live: Vec<usize> = (0..out.len()).filter(|n| !out[*n].mute).collect();
    let mut order = live.clone();
    order.sort_by(|a, b| out[*a].start.total_cmp(&out[*b].start).then(out[*a].id.cmp(&out[*b].id)));
    let sorted: Vec<&Item> = order.iter().map(|n| &items[*n]).collect();
    let pairs = overlaps(&sorted);
    let (mut fixed_in, mut fixed_out) = (vec![false; out.len()], vec![false; out.len()]);
    for (a, b) in pairs {
        let (a, b) = (order[a], order[b]);
        let len = out[a].end() - out[b].start;
        out[a].fade_out.len = len;
        out[b].fade_in.len = len;
        fixed_out[a] = true;
        fixed_in[b] = true;
    }
    for (n, item) in out.iter_mut().enumerate() {
        match (fixed_in[n], fixed_out[n]) {
            (true, false) => item.fade_out.len = item.fade_out.len.min((item.len - item.fade_in.len).max(0.0)),
            (false, true) => item.fade_in.len = item.fade_in.len.min((item.len - item.fade_out.len).max(0.0)),
            (true, true) => {
                let both = item.fade_in.len + item.fade_out.len;
                if both > item.len {
                    item.fade_in.len *= item.len / both;
                    item.fade_out.len *= item.len / both;
                }
            }
            (false, false) => {}
        }
    }
    out
}

impl Lane {
    /// Where items of this lane overlap.
    pub fn crossfades(&self) -> Vec<Crossfade> {
        crossfades(&self.items)
    }
}

/// `item` as far as it is heard in `region`: each side runs half a crossfade past the
/// region's edge and fades there. Where the item itself begins or ends inside a
/// crossfade, its fade reaches to where the crossfade ends, unless its own is longer.
fn clip(item: &Item, region: &Region) -> Option<Item> {
    // Notes do not crossfade: a MIDI item is cut on the boundary itself (`played.rs`).
    if item.is_midi() {
        let (start, end) = (item.start.max(region.start), item.end().min(region.end));
        if end - start <= NEAR {
            return None;
        }
        let mut piece = item.clone();
        if start > item.start || end < item.end() {
            piece.cut_source(item, start, end);
            (piece.start, piece.len) = (start, end - start);
        }
        return Some(piece);
    }
    let half = |fade: Option<Fade>| fade.map_or(0.0, |f| f.len * 0.5);
    let (lo, hi) = (region.start - half(region.fade_in), region.end + half(region.fade_out));
    let (start, end) = (item.start.max(lo), item.end().min(hi));
    if end - start <= NEAR {
        return None;
    }
    let (cut_start, cut_end) = (start > item.start, end < item.end());
    let mut piece = item.clone();
    if !cut_start && !cut_end {
        return Some(piece);
    }
    piece.cut_source(item, start, end);
    piece.start = start;
    piece.len = end - start;
    if let Some(fade) = region.fade_in {
        let len = region.start + fade.len * 0.5 - start;
        if cut_start || len > item.fade_in.len {
            piece.fade_in = Fade { len: len.max(0.0), shape: fade.shape, ..Default::default() };
        }
    }
    if let Some(fade) = region.fade_out {
        let len = end - (region.end - fade.len * 0.5);
        if cut_end || len > item.fade_out.len {
            piece.fade_out = Fade { len: len.max(0.0), shape: fade.shape, ..Default::default() };
        }
    }
    let both = piece.fade_in.len + piece.fade_out.len;
    if both > piece.len {
        let scale = piece.len / both;
        piece.fade_in.len *= scale;
        piece.fade_out.len *= scale;
    }
    Some(piece)
}

/// Why `comp` cannot be the comp of `track`, if it cannot: segments are in order, do not
/// overlap, have a length, and each names a take lane of the track.
pub fn check(track: &Track, comp: &[CompSeg]) -> Result<(), Error> {
    for (n, seg) in comp.iter().enumerate() {
        let fades = [seg.fade.len, seg.end_fade.len];
        if !(seg.start.is_finite() && seg.end.is_finite() && seg.start >= 0.0 && seg.end > seg.start) {
            return Err(Error::Invalid("a comp segment runs from a time to a later one".into()));
        }
        if fades.iter().any(|f| !f.is_finite() || *f < 0.0) {
            return Err(Error::Invalid("a comp crossfade has a length that is negative or not a number".into()));
        }
        if !track.lanes.iter().skip(1).any(|l| l.id == seg.lane) {
            return Err(Error::Invalid(format!(
                "the comp of track {} names {}, which is not one of its take lanes",
                track.id, seg.lane
            )));
        }
        if comp.get(n + 1).is_some_and(|next| next.start < seg.end - NEAR) {
            return Err(Error::Invalid("comp segments must be in order and not overlap".into()));
        }
    }
    Ok(())
}

/// `comp` with `start..end` played by `lane`, or, when `lane` is the main lane, given back
/// to it. What was there before is cut back; neighbours on the same lane are joined.
pub fn assign(comp: &[CompSeg], main: LaneId, lane: LaneId, start: f64, end: f64) -> Vec<CompSeg> {
    let mut out = Vec::new();
    for seg in comp {
        if seg.end <= start + NEAR || seg.start >= end - NEAR {
            out.push(*seg);
            continue;
        }
        // Where the range cuts a segment there is a new boundary, with the usual crossfade.
        if seg.start < start - NEAR {
            out.push(CompSeg { end: start, end_fade: COMP_FADE, ..*seg });
        }
        if seg.end > end + NEAR {
            out.push(CompSeg { start: end, fade: COMP_FADE, ..*seg });
        }
    }
    if lane != main {
        out.push(CompSeg::new(lane, start, end));
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    tidy(&mut out);
    out
}

/// Joins segments of the same lane that meet, and drops empty ones.
pub fn tidy(comp: &mut Vec<CompSeg>) {
    comp.retain(|seg| seg.end - seg.start > NEAR);
    let mut out: Vec<CompSeg> = Vec::with_capacity(comp.len());
    for seg in comp.drain(..) {
        match out.last_mut() {
            Some(prev) if prev.lane == seg.lane && seg.start <= prev.end + NEAR => {
                prev.end = prev.end.max(seg.end);
                prev.end_fade = seg.end_fade;
            }
            _ => out.push(seg),
        }
    }
    *comp = out;
}

/// The times at which a comp switches from one lane to another, in order.
pub fn boundaries(comp: &[CompSeg]) -> Vec<f64> {
    let mut out: Vec<f64> = comp.iter().flat_map(|seg| [seg.start, seg.end]).collect();
    out.dedup_by(|a, b| (*a - *b).abs() <= NEAR);
    out
}

/// An edge of a segment this close to the edge of its item sits on it.
const EDGE: f64 = 1e-4;

/// The stretches of time in which `lane` has audio: its items, with those that touch or
/// overlap run together, since the sound goes on across them. A comp segment plays one
/// such stretch at most (it may not extend past the audio of its take).
pub fn spans(lane: &Lane) -> Vec<(f64, f64)> {
    spans_of(lane.items.iter().collect())
}

fn spans_of(mut items: Vec<&Item>) -> Vec<(f64, f64)> {
    items.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for item in items {
        match out.last_mut() {
            Some(last) if item.start <= last.1 + OVERLAP_MIN => last.1 = last.1.max(item.end()),
            _ => out.push((item.start, item.end())),
        }
    }
    out
}

/// What of `start..end` lies in `spans`, one range for each span it reaches, leaving out
/// bits shorter than an item can be. A rounding error past an edge is let be.
pub fn within(spans: &[(f64, f64)], start: f64, end: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for (s, e) in spans {
        let from = if start < s - NEAR { *s } else { start };
        let to = if end > e + NEAR { *e } else { end };
        if to - from >= MIN_ITEM_LEN - EDGE * 0.01 {
            out.push((from, to));
        }
    }
    out
}

/// No crossfade: where a segment begins or ends on the edge of its item, inside a stretch
/// the main lane plays, the item's own fade is all there is to hear.
const NO_FADE: Fade = Fade { len: 0.0, shape: FadeShape::EqualPower, bend: 0.0 };

/// The segments that have `lane` play `items` wherever the main lane of `track` plays
/// them now, so that taking them off the main lane and onto `lane` changes nothing that
/// is heard: the crossfades at existing boundaries are kept, and none is added at the
/// edges of the items.
pub fn keep_heard(track: &Track, items: &[Item], lane: LaneId) -> Vec<CompSeg> {
    let main = track.lanes[0].id;
    let mut out = Vec::new();
    for region in track.regions().iter().filter(|r| r.lane == main) {
        for (s, e) in spans_of(items.iter().collect()) {
            let (start, end) = (s.max(region.start), e.min(region.end));
            if end - start <= NEAR {
                continue;
            }
            // At a boundary of the comp its crossfade stays what is heard there.
            let fade = region.fade_in.filter(|_| (start - region.start).abs() <= NEAR).unwrap_or(NO_FADE);
            let end_fade = region.fade_out.filter(|_| (end - region.end).abs() <= NEAR).unwrap_or(NO_FADE);
            out.push(CompSeg { start, end, lane, fade, end_fade });
        }
    }
    out
}

impl Track {
    /// The stretch of audio that `seg` is in, from where the audio of its take starts
    /// to where it ends; `None` when it is over silence or its lane is not here.
    pub fn span_of(&self, seg: &CompSeg) -> Option<(f64, f64)> {
        let mid = (seg.start + seg.end) * 0.5;
        spans(self.lane(seg.lane)?).into_iter().find(|(s, e)| *s <= mid && mid <= *e)
    }
}

/// Lets `seg` follow the edge of the item it was on out to where the trim in `after` put
/// it, but no further than `lo` and `hi`. Only an item trimmed at one edge is followed.
fn follow(seg: &mut CompSeg, before: &Lane, after: &Lane, lo: f64, hi: f64) {
    let Some(was) = before.items.iter().find(|i| i.start <= seg.start + EDGE && i.end() >= seg.end - EDGE) else { return };
    let Some(now) = after.items.iter().find(|i| i.id == was.id) else { return };
    let same = |a: f64, b: f64| (a - b).abs() <= EDGE;
    if same(seg.start, was.start) && now.start < was.start - EDGE && same(now.end(), was.end()) {
        seg.start = now.start.max(lo).min(seg.start);
    }
    if same(seg.end, was.end()) && now.end() > was.end() + EDGE && same(now.start, was.start) {
        seg.end = now.end().min(hi).max(seg.end);
    }
}

/// The comp of `track` with the segments of every comp (`Comp`) that was moved as a whole
/// moved with it, given the track as it was `before` the edit: all of its takes are still
/// there, unchanged but for their start, and went the same way by the same amount. What
/// goes with a comp is what of the segments lay within it. Moved
/// segments win over those that stayed where they overlap. A take moved on its own leaves
/// the segments where they are: the comp says which take is heard when, and its audio
/// moves under them. `None` when no comp moved.
fn ride(track: &Track, before: &Track) -> Option<Vec<CompSeg>> {
    let shift_of = |id: &ItemId| {
        let old = before.take_items().find(|i| i.id == *id)?;
        let new = track.take_items().find(|i| i.id == *id)?;
        ((new.len - old.len).abs() <= NEAR && new.content == old.content).then_some(new.start - old.start)
    };
    // Where each moved comp was, and by how much it went.
    let shifts: Vec<(f64, f64, f64)> = before
        .comps
        .iter()
        .filter_map(|comp| {
            let by = shift_of(comp.items.first()?)?;
            let together = comp.items.iter().all(|id| shift_of(id).is_some_and(|other| (other - by).abs() <= NEAR));
            (together && by.abs() > NEAR).then_some((comp.start, comp.end, by))
        })
        .collect();
    // A segment that runs across the edge of a moved comp (the audio of a take runs on
    // into the comp beside it, as after a split) is cut there: only what is in the comp
    // goes with it. The cut is on the edges of items, so no crossfade is added.
    let mut parts: Vec<CompSeg> = track.comp.clone();
    for edge in shifts.iter().flat_map(|(start, end, _)| [*start, *end]) {
        let across = |seg: &CompSeg| seg.start < edge - NEAR && edge < seg.end - NEAR;
        parts = parts
            .into_iter()
            .flat_map(|seg| match across(&seg) {
                true => vec![CompSeg { end: edge, end_fade: NO_FADE, ..seg }, CompSeg { start: edge, fade: NO_FADE, ..seg }],
                false => vec![seg],
            })
            .collect();
    }
    let mut stayed = Vec::new();
    let mut moved = Vec::new();
    for seg in parts {
        let mid = (seg.start + seg.end) * 0.5;
        match shifts.iter().find(|(start, end, _)| *start <= mid && mid <= *end) {
            Some((_, _, by)) => moved.push(CompSeg { start: seg.start + by, end: seg.end + by, ..seg }),
            None => stayed.push(seg),
        }
    }
    if moved.is_empty() {
        return None;
    }
    let mut out = stayed;
    for seg in moved {
        out = overlay(&out, seg);
    }
    Some(out)
}

/// `comp` with `seg` laid over it: what was under it is cut back.
pub fn overlay(comp: &[CompSeg], seg: CompSeg) -> Vec<CompSeg> {
    let mut out = Vec::with_capacity(comp.len() + 1);
    for old in comp {
        if old.end <= seg.start + NEAR || old.start >= seg.end - NEAR {
            out.push(*old);
            continue;
        }
        if old.start < seg.start - NEAR {
            out.push(CompSeg { end: seg.start, ..*old });
        }
        if old.end > seg.end + NEAR {
            out.push(CompSeg { start: seg.end, ..*old });
        }
    }
    out.push(seg);
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// The comp of `track` made to keep to the rule that a segment never extends past the
/// audio of the take it plays: each is cut back to its stretch of audio, split where a
/// gap in the take lies under it, and dropped where there is no audio. Only numbers in
/// the comp change; no item is touched. Given the track as it `before` an edit, a segment
/// that sat on the edge of an item that was since trimmed longer follows that edge, into
/// time no other segment has; and, unless the edit set the comp itself, the segments of a
/// comp that was moved as a whole go with it (`ride`).
pub fn fit(track: &Track, before: Option<&Track>) -> Vec<CompSeg> {
    let ridden = before.filter(|b| b.comp == track.comp).and_then(|b| ride(track, b));
    let comp = ridden.as_ref().unwrap_or(&track.comp);
    let mut out = Vec::with_capacity(comp.len());
    for (n, seg) in comp.iter().enumerate() {
        let (Some(lane), mut seg) = (track.lane(seg.lane), *seg) else {
            out.push(*seg);
            continue;
        };
        // Following a trimmed edge goes by where the segment was, which a move changed.
        if let Some(was) = before.and_then(|b| b.lane(seg.lane)).filter(|_| ridden.is_none()) {
            let lo = n.checked_sub(1).map_or(0.0, |p| comp[p].end);
            let hi = comp.get(n + 1).map_or(f64::INFINITY, |next| next.start);
            follow(&mut seg, was, lane, lo, hi);
        }
        let kept = within(&spans(lane), seg.start, seg.end);
        // A take that was moved on its own leaves its boundaries where they are. Where it
        // no longer reaches one, the take heard on the other side of it carries on up to
        // the moved take's audio, so that the move opens no hole.
        let (from, to) = (kept.first().map_or(seg.end, |k| k.0), kept.last().map_or(seg.end, |k| k.1));
        let shifted = ridden.is_none() && before.is_some_and(|b| moved_alone(track, b, seg.lane));
        let fill = |out: &mut Vec<CompSeg>, other: Option<&CompSeg>, start: f64, end: f64| {
            let Some(other) = other.filter(|o| shifted && o.lane != seg.lane && end - start > NEAR) else { return };
            let Some(audio) = track.lane(other.lane) else { return };
            out.extend(within(&spans(audio), start, end).into_iter().map(|(start, end)| CompSeg { start, end, ..*other }));
        };
        let prev = n.checked_sub(1).map(|p| &comp[p]).filter(|p| (p.end - seg.start).abs() <= NEAR);
        fill(&mut out, prev, seg.start, from);
        for (start, end) in kept {
            out.push(CompSeg { start, end, ..seg });
        }
        let next = comp.get(n + 1).filter(|next| (next.start - seg.end).abs() <= NEAR);
        fill(&mut out, next, to, seg.end);
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    tidy(&mut out);
    out
}

/// Whether an item of `lane` is where it was not `before`, unchanged otherwise.
fn moved_alone(track: &Track, before: &Track, lane: LaneId) -> bool {
    let (Some(was), Some(now)) = (before.lane(lane), track.lane(lane)) else { return false };
    was.items.iter().any(|old| {
        now.items.iter().any(|new| {
            new.id == old.id
                && (new.len - old.len).abs() <= NEAR
                && new.content == old.content
                && (new.start - old.start).abs() > NEAR
        })
    })
}
