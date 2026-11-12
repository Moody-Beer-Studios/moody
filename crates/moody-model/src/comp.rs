//! Takes and comps (SPEC C-1 to C-6). A track's first lane is its main lane and the others
//! are take lanes. The comp says, by time, which take lane is heard instead of the main
//! lane. Takes are lanes, comps are ranges: nothing here cuts an item, it only works out
//! which parts of which items are heard, the same way for the engine, the window and
//! flattening (ARCHITECTURE §4).

use crate::{Content, Error, Fade, FadeShape, Item, ItemId, Lane, LaneId, MIN_ITEM_LEN, Track};
use serde::{Deserialize, Serialize};

/// The crossfade a comp boundary has until it is given another (C-4).
pub const COMP_FADE: Fade = Fade { len: 0.02, shape: FadeShape::EqualPower };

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
/// earlier end where a comp boundary cuts it off, and the crossfades as its fades.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub lane: LaneId,
    pub item: Item,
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
            None => self.regions().into_iter().filter(|r| self.lane(r.lane).is_some_and(|l| !l.mute)).collect(),
        };
        let crossfaded: Vec<(LaneId, Vec<Item>)> =
            self.lanes.iter().map(|lane| (lane.id, with_crossfades(&lane.items))).collect();
        let mut out = Vec::new();
        for region in regions {
            let Some((lane, items)) = crossfaded.iter().find(|(id, _)| *id == region.lane) else { continue };
            out.extend(items.iter().filter_map(|item| clip(item, &region)).map(|item| Piece { lane: *lane, item }));
        }
        out
    }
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
                out.extend(clip(&piece.item, region).map(|item| Piece { lane: piece.lane, item }));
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
        if matches!(item.content, Content::Click(_)) {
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
    if let Content::Audio { offset, .. } = &mut piece.content {
        *offset += start - item.start;
    }
    piece.start = start;
    piece.len = end - start;
    if let Some(fade) = region.fade_in {
        let len = region.start + fade.len * 0.5 - start;
        if cut_start || len > item.fade_in.len {
            piece.fade_in = Fade { len: len.max(0.0), shape: fade.shape };
        }
    }
    if let Some(fade) = region.fade_out {
        let len = end - (region.end - fade.len * 0.5);
        if cut_end || len > item.fade_out.len {
            piece.fade_out = Fade { len: len.max(0.0), shape: fade.shape };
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
        if seg.start < start - NEAR {
            out.push(CompSeg { end: start, ..*seg });
        }
        if seg.end > end + NEAR {
            out.push(CompSeg { start: end, ..*seg });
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
    let mut items: Vec<&Item> = lane.items.iter().collect();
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

/// The comp of `track` made to keep to the rule that a segment never extends past the
/// audio of the take it plays: each is cut back to its stretch of audio, split where a
/// gap in the take lies under it, and dropped where there is no audio. Only numbers in
/// the comp change; no item is touched. Given the track as it `before` an edit, a segment
/// that sat on the edge of an item that was since trimmed longer follows that edge, into
/// time no other segment has.
pub fn fit(track: &Track, before: Option<&Track>) -> Vec<CompSeg> {
    let mut out = Vec::with_capacity(track.comp.len());
    for (n, seg) in track.comp.iter().enumerate() {
        let (Some(lane), mut seg) = (track.lane(seg.lane), *seg) else {
            out.push(*seg);
            continue;
        };
        if let Some(was) = before.and_then(|b| b.lane(seg.lane)) {
            let lo = n.checked_sub(1).map_or(0.0, |p| track.comp[p].end);
            let hi = track.comp.get(n + 1).map_or(f64::INFINITY, |next| next.start);
            follow(&mut seg, was, lane, lo, hi);
        }
        for (start, end) in within(&spans(lane), seg.start, seg.end) {
            out.push(CompSeg { start, end, ..seg });
        }
    }
    tidy(&mut out);
    out
}
