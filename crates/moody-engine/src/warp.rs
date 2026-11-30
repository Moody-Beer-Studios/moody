//! Warped items (D-10): the plan of grains an item plays its source through, made when the
//! plan is compiled and kept between compiles.
//!
//! Counterparts in an edit group (the same place and length on the group's other tracks,
//! the same map) share one plan, made from the sum of all their sources by the first of
//! them by id: the grains are where the kit as a whole lines up, and every mic reads its
//! own file at exactly those places, so the mics stay in phase however the audio is
//! stretched (D-9: "phase-locked within an edit group").

use crate::media::{Audio, Media};
use crate::tune::TuneCache;
use moody_dsp::stretch::{Grains, Input, Stretcher, Wsola};
use moody_model::{Item, LaneId, Piece, Project, SourceId, TrackId, Warp};
use std::collections::HashMap;
use std::sync::Arc;

/// The stretcher every warped item is played with: one setting for playback and renders,
/// so a render, a freeze and render in place hear what playback does.
pub(crate) const STRETCHER: Wsola = Wsola;
/// How far past what a tuned member's span reads its shifted sound is made for the plan,
/// seconds: past where the stretcher looks for attacks around the span (`stretch::LOOK`).
const GUIDE_MARGIN: f64 = 1.5;

/// How a warped item is played: the grains, planned in the frame of the item that made
/// them, where this item's `x` is `x + ahead` (a counterpart's offset may differ). Read at
/// `x * rate + shift` of its own file all the same.
///
/// A transposed item's grains are planned for the item stretched by its `ratio` (the
/// frame times `ratio`, pitch kept) and read `ratio` times as fast: its length is kept and
/// its pitch goes up by the ratio. Only a stretch of the source a grain long is read at
/// the other speed, so the seams are WSOLA's own.
#[derive(Clone)]
pub(crate) struct PlanWarp {
    pub grains: Arc<Grains>,
    pub ahead: f64,
    pub ratio: f64,
}

impl PlanWarp {
    /// The plan's position for frame `p` (source frames) of this item's unwarped frame.
    #[inline]
    pub fn x(&self, p: f64, src_rate: f64) -> f64 {
        (p / src_rate + self.ahead) * self.ratio
    }

    /// The frame of its file the grain `shift` frames ahead reads at frame `p`: as the
    /// lead reads at `x * rate + shift` of its file, which is this item's `ahead` later.
    #[inline]
    pub fn frame(&self, p: f64, shift: f64, src_rate: f64) -> f64 {
        if self.ratio == 1.0 { p + shift } else { p * self.ratio + self.ahead * (self.ratio - 1.0) * src_rate + shift }
    }
}

/// What a plan of grains depends on.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    guide: Vec<(SourceId, usize, i64)>,
    numbers: Vec<u64>,
}

/// Plans kept between compiles: a plan takes a while to make and depends only on the
/// sources, the map and the stretch of it played.
#[derive(Default)]
pub(crate) struct GrainCache(HashMap<Key, Arc<Grains>>);

/// The pieces each track of an edit group plays, for finding counterparts.
pub(crate) struct Partners {
    group: HashMap<TrackId, usize>,
    pieces: HashMap<TrackId, Vec<Piece>>,
}

impl Partners {
    pub fn new(project: &Project, audition: Option<LaneId>) -> Self {
        let mut group = HashMap::new();
        let mut pieces = HashMap::new();
        let tracks = project.tracks_flat();
        for (n, g) in project.edit_groups().iter().enumerate() {
            for id in &g.tracks {
                let Some((track, _)) = tracks.iter().find(|(t, _)| t.id == *id) else { continue };
                // Only tracks that play something warped need their pieces.
                if track.lanes.iter().any(|l| l.items.iter().any(|i| !i.warp.is_empty())) {
                    group.insert(*id, n);
                    pieces.insert(*id, track.played(audition));
                }
            }
        }
        Self { group, pieces }
    }

    /// The items that play with `item` (on `track`) as one: itself and its counterparts
    /// with the same map, each with how much later its frame is than `item`'s.
    fn of(&self, track: TrackId, item: &Item) -> Vec<(Item, f64)> {
        const NEAR: f64 = 1e-6;
        let mut out = vec![(item.clone(), 0.0)];
        // A transposed item reads its grains at another speed than its mics would: it is
        // planned alone.
        if item.transpose != 0.0 {
            return out;
        }
        let Some(g) = self.group.get(&track) else { return out };
        let offset = item.offset().unwrap_or(0.0);
        for (other, pieces) in &self.pieces {
            if *other == track || self.group.get(other) != Some(g) {
                continue;
            }
            for p in pieces {
                let i = &p.item;
                let Some(o) = i.offset() else { continue };
                let d = o - offset;
                let same = (i.start - item.start).abs() < NEAR
                    && (i.len - item.len).abs() < NEAR
                    && i.reversed == item.reversed
                    && !i.varispeed
                    && i.transpose == 0.0
                    && !i.mute
                    && same_map(&item.warp.shifted(d), &i.warp);
                if same {
                    out.push((i.clone(), d));
                }
            }
        }
        out
    }
}

fn same_map(a: &Warp, b: &Warp) -> bool {
    const NEAR: f64 = 1e-9;
    let (a, b) = (a.markers(), b.markers());
    a.len() == b.len() && a.iter().zip(b).all(|(m, n)| (m.at - n.at).abs() < NEAR && (m.src - n.src).abs() < NEAR)
}

/// How `item` (on `track`, with `audio`) is played through its warp; none when it has
/// none, or its map only slips it (`Warp::plain`, played as before), and it is not
/// transposed. A tuned member (16a) guides the plan by its shifted sound, which is what
/// its grains will read.
pub(crate) fn plan(
    cache: &mut GrainCache,
    tunes: &mut TuneCache,
    media: &Media,
    partners: &Partners,
    track: TrackId,
    item: &Item,
    audio: &Arc<Audio>,
) -> Option<PlanWarp> {
    let ratio = item.transpose_ratio();
    let slip = item.warp.plain();
    if slip.is_some() && ratio == 1.0 {
        return None;
    }
    let mut members = partners.of(track, item);
    // Every member plays the plan of the first by id, so all make the same one.
    members.sort_by_key(|(i, _)| i.id);
    let (lead_item, lead) = members[0].clone();
    let rate = audio.rate as f64;
    // Each member's audio, where it stands in the lead's frame, and its tuning.
    let mut parts = Vec::new();
    let mut key = Key { guide: Vec::new(), numbers: Vec::new() };
    let mut tuned = Vec::new();
    for (member, d) in &members {
        let Some(a) = member.source().and_then(|s| media.get(s)) else { continue };
        if a.rate != audio.rate {
            continue;
        }
        // The member reads `d - lead` later in its file than the lead does.
        let at = -((d - lead) * rate).round() as i64;
        let tune = crate::tune::plan(tunes, media, member, a);
        match &tune {
            Some(t) => {
                key.guide.push((member.source()?, usize::MAX, at));
                tuned.extend(t.key.iter().copied());
            }
            None => {
                (0..a.channels.len()).for_each(|c| key.guide.push((member.source().unwrap(), Arc::as_ptr(a) as usize + c, at)))
            }
        }
        parts.push((member, a, at, tune));
    }
    let warp = &lead_item.warp;
    // A map that only slips is played from the slipped frame (the plan's offset has the
    // slip), where it is no map at all.
    let offset = lead_item.offset().unwrap_or(0.0) + slip.unwrap_or(0.0);
    let span = (offset * ratio, (offset + lead_item.len) * ratio);
    key.numbers = [rate, ratio, span.0, span.1]
        .into_iter()
        .chain(warp.markers().iter().flat_map(|m| [m.at, m.src]))
        .map(f64::to_bits)
        .chain(tuned)
        .collect();
    let grains = match cache.0.get(&key) {
        Some(g) => g.clone(),
        None => {
            // A tuned member's shifted sound over what its span reads, and a margin for
            // where the plan looks around it.
            let rendered: Vec<(Vec<f32>, i64)> = (parts.iter())
                .filter_map(|(member, a, at, tune)| {
                    let tune = tune.as_ref()?;
                    let o = member.offset().unwrap_or(0.0);
                    let ends = [member.warp.source(o), member.warp.source(o + member.len)];
                    let frame = |s: f64| ((s * rate).max(0.0) as usize).min(a.frames());
                    let (from, to) = (frame(ends[0].min(ends[1]) - GUIDE_MARGIN), frame(ends[0].max(ends[1]) + GUIDE_MARGIN));
                    Some((crate::tune::guide(tune, a, from, to), at + from as i64))
                })
                .collect();
            let mut guide: Vec<(&[f32], i64)> = rendered.iter().map(|(x, at)| (x.as_slice(), *at)).collect();
            for (_, a, at, tune) in &parts {
                if tune.is_none() {
                    guide.extend(a.channels.iter().map(|data| (data.as_slice(), *at)));
                }
            }
            let markers = if slip.is_some() { &[][..] } else { warp.markers() };
            let anchors: Vec<f64> = markers.iter().map(|m| m.at * ratio).collect();
            let map = |x: f64| if slip.is_some() { x / ratio } else { warp.source(x / ratio) };
            let inverse = |s: f64| if slip.is_some() { s * ratio } else { warp.position(s) * ratio };
            let input = Input { guide: &guide, rate, map: &map, inverse: &inverse, anchors: &anchors, span };
            let g = Arc::new(STRETCHER.plan(&input));
            if cache.0.len() > 512 {
                cache.0.clear();
            }
            cache.0.insert(key, g.clone());
            g
        }
    };
    Some(PlanWarp { grains, ahead: lead, ratio })
}

/// Makes `solo` the render of `track` of `project` alone: `own` (the track, or the layers
/// that stand for it) and its guides. Their edit group is kept as one made by hand, since
/// a folder's goes with the folder; the other groups go with their tracks.
pub(crate) fn set_alone(solo: &mut Project, project: &Project, track: TrackId, own: Vec<moody_model::Track>) {
    solo.props.groups = match project.edit_group_of(track) {
        Some((_, group)) => {
            let layers = own.iter().map(|t| t.id).filter(|id| !group.tracks.contains(id));
            let tracks = group.tracks.iter().copied().chain(layers).collect();
            vec![moody_model::EditGroup::new(group.name, tracks)]
        }
        None => Vec::new(),
    };
    solo.tracks = [own, guides(project, track)].concat();
}

/// The other tracks of `track`'s edit group, muted and with nothing of their own but their
/// lanes, for a render of `track` alone (freeze, render in place): they make no sound, but
/// the warped items they share a plan with are there to make it, so the render hears the
/// grains playback does.
fn guides(project: &Project, track: TrackId) -> Vec<moody_model::Track> {
    let Some((_, group)) = project.edit_group_of(track) else { return Vec::new() };
    let flat = project.tracks_flat();
    let warped = |t: &moody_model::Track| t.lanes.iter().any(|l| l.items.iter().any(|i| !i.warp.is_empty()));
    flat.iter()
        .filter(|(t, _)| t.id != track && group.tracks.contains(&t.id) && warped(t))
        .map(|(t, _)| {
            let mut quiet = (*t).clone();
            quiet.children.clear();
            quiet.automation = Default::default();
            let props = &mut quiet.props;
            (props.mute, props.solo, props.output, props.freeze, props.input, props.armed) =
                (true, false, None, None, None, false);
            props.fx.clear();
            props.sends.clear();
            quiet
        })
        .collect()
}
