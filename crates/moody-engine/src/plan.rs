//! Compiling a composition into a plan: an immutable, flat description of what to play,
//! prepared for one engine rate. Built off the audio thread and swapped in whole.

use crate::click::ClickSamples;
use crate::media::{Audio, Media};
use crate::monitor::{Hear, Monitor};
use moody_dsp::db_to_gain;
use moody_dsp::resample::{Kernel, Quality};
use moody_model::{
    ClickSound, CompositionId, Content, Envelope, Fade, FadeShape, LaneId, Piece, Project, TempoMap, Track, TrackId,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The ramp an item edge gets when it has no fade of its own and does not carry straight
/// on from another item (DESIGN §8, rule 4): too short to hear, long enough to take the
/// click out of a cut that lands off a zero crossing.
const ANTI_CLICK: Fade = Fade { len: 0.0015, shape: FadeShape::Linear, bend: 0.0 };

/// A track that is being recorded over: silent from `from` to `until`, or to the end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordMute {
    pub track: TrackId,
    pub from: f64,
    pub until: Option<f64>,
}

pub struct Plan {
    pub rate: f64,
    /// The end of the last item, seconds.
    pub end: f64,
    pub(crate) tracks: Vec<PlanTrack>,
    /// Whether any track hears the input, so that a stopped transport still mixes.
    pub(crate) monitoring: bool,
}

pub(crate) struct PlanTrack {
    /// Left and right gain, with the faders, pans and mutes of the track and of every
    /// folder above it already multiplied in.
    pub gain: [f32; 2],
    pub items: Vec<PlanItem>,
    /// The input this track hears, if it monitors one.
    pub monitor: Option<PlanMonitor>,
    /// Where the audio thread leaves the track's level.
    pub meter: Arc<Meter>,
}

/// A track's left and right peak since it was last read: f32 bits, raised by the audio
/// thread and swapped to 0 by the reader.
#[derive(Default)]
pub(crate) struct Meter([AtomicU32; 2]);

impl Meter {
    pub fn raise(&self, peak: [f32; 2]) {
        for (slot, now) in self.0.iter().zip(peak) {
            let old = f32::from_bits(slot.load(Relaxed));
            if now > old {
                slot.store(now.to_bits(), Relaxed);
            }
        }
    }

    pub fn take(&self) -> [f32; 2] {
        [f32::from_bits(self.0[0].swap(0, Relaxed)), f32::from_bits(self.0[1].swap(0, Relaxed))]
    }
}

/// The meters of every track of the composition, in the order of the track tree. Kept by
/// the engine across compiles and keyed by track, so that a plan swapped in on an edit
/// writes to the same atomics as the one before and no metering is lost.
#[derive(Default)]
pub(crate) struct Meters {
    by_id: HashMap<TrackId, Arc<Meter>>,
    /// Each track with its meter and the index of its folder in this list.
    order: Vec<(TrackId, Arc<Meter>, Option<usize>)>,
}

impl Meters {
    fn get(&mut self, id: TrackId, parent: Option<usize>) -> Arc<Meter> {
        let meter = self.by_id.entry(id).or_default().clone();
        self.order.push((id, meter.clone(), parent));
        meter
    }

    /// Every track's left and right peak since the last call. A folder has no bus yet,
    /// so it shows the loudest of what is under it.
    pub fn take(&self) -> Vec<(TrackId, [f32; 2])> {
        let mut out: Vec<(TrackId, [f32; 2])> = self.order.iter().map(|(id, meter, _)| (*id, meter.take())).collect();
        // Children come after their folder, so going backwards finishes each child first.
        for i in (0..out.len()).rev() {
            if let Some(parent) = self.order[i].2 {
                let [l, r] = out[i].1;
                let p = &mut out[parent].1;
                *p = [p[0].max(l), p[1].max(r)];
            }
        }
        out
    }
}

/// A track's monitored input: channels from `first` (counted from 0), one or two.
#[derive(Clone, Copy)]
pub(crate) struct PlanMonitor {
    pub first: usize,
    pub stereo: bool,
    pub when: Hear,
}

pub(crate) struct PlanItem {
    pub start: f64,
    pub end: f64,
    pub gain: f32,
    pub fade_in: Fade,
    pub fade_out: Fade,
    /// The fades of the comp the item is in, laid over its own (DESIGN §7, Takes).
    pub outer: Option<Envelope>,
    pub content: PlanContent,
}

pub(crate) enum PlanContent {
    Audio {
        audio: Arc<Audio>,
        /// None when the source is already at the engine rate: the resampler is bypassed.
        kernel: Option<Arc<Kernel>>,
        offset: f64,
    },
    /// The clicks the item lets through, in order. A click that starts before the item is
    /// kept when its tail reaches into it, so that a split does not cut it short. Only
    /// the times are listed: a long region costs bytes per click, not per sample.
    Click { clicks: Vec<PlanClick>, sound: Arc<ClickSamples> },
}

#[derive(Clone, Copy)]
pub(crate) struct PlanClick {
    pub secs: f64,
    pub level: f32,
    pub accent: bool,
}

/// Resampling kernels are costly to build and depend only on the two rates, so they are
/// kept between compiles.
#[derive(Default)]
pub struct KernelCache(HashMap<(u32, u64, Quality), Arc<Kernel>>);

impl KernelCache {
    fn get(&mut self, src_rate: u32, rate: f64, quality: Quality) -> Arc<Kernel> {
        let build = || Arc::new(Kernel::new(src_rate as f64, rate, quality));
        self.0.entry((src_rate, rate.to_bits(), quality)).or_insert_with(build).clone()
    }
}

impl Plan {
    pub fn empty(rate: f64) -> Self {
        Self { rate, end: 0.0, tracks: Vec::new(), monitoring: false }
    }
}

/// Left and right gain for a pan position: unity at the centre, and turning to one side
/// only lowers the other.
fn balance(pan: f64) -> [f32; 2] {
    [(1.0 - pan).clamp(0.0, 1.0) as f32, (1.0 + pan).clamp(0.0, 1.0) as f32]
}

struct Compiler<'a> {
    media: &'a Media,
    rate: f64,
    quality: Quality,
    kernels: &'a mut KernelCache,
    any_solo: bool,
    /// The lane that plays alone and whole on its track (C-6).
    audition: Option<LaneId>,
    mutes: &'a [RecordMute],
    monitors: &'a [Monitor],
    tempo: &'a TempoMap,
    /// The click sounds at this rate, made once per compile.
    sounds: HashMap<ClickSound, Arc<ClickSamples>>,
    out: Vec<PlanTrack>,
    meters: &'a mut Meters,
}

impl Compiler<'_> {
    /// `gain`, `muted` and `solo` are what the folders above pass down; `parent` is the
    /// folder's place in the meters.
    fn track(&mut self, track: &Track, gain: [f32; 2], muted: bool, solo: bool, parent: Option<usize>) {
        let index = self.meters.order.len();
        let meter = self.meters.get(track.id, parent);
        let props = &track.props;
        let fader = db_to_gain(props.gain_db);
        let pan = balance(props.pan);
        let gain = [gain[0] * fader * pan[0], gain[1] * fader * pan[1]];
        // Solo wins over mute: a soloed track plays even if it, or a folder above it, is
        // muted, and falls silent again when the solo is taken off. Tracks inside a
        // soloed folder keep their own mutes.
        let muted = !props.solo && (muted || props.mute);
        let solo = solo || props.solo;
        if !muted && (solo || !self.any_solo) && gain != [0.0, 0.0] {
            // What the comp picks, cut at its boundaries and crossfaded there (C-2 to C-4).
            let pieces = match self.mutes.iter().find(|m| m.track == track.id) {
                Some(m) => track.pieces_silent(self.audition, m.from, m.until),
                None => track.pieces(self.audition),
            };
            let items: Vec<PlanItem> =
                pieces.iter().filter(|piece| !piece.item.mute).filter_map(|piece| self.item(piece, &pieces)).collect();
            let monitor = self.monitors.iter().find(|m| m.track == track.id).map(|m| PlanMonitor {
                first: m.input.first.saturating_sub(1) as usize,
                stereo: m.input.count >= 2,
                when: m.when,
            });
            if !items.is_empty() || monitor.is_some() {
                self.out.push(PlanTrack { gain, items, monitor, meter });
            }
        }
        for child in &track.children {
            self.track(child, gain, muted, solo, Some(index));
        }
    }

    fn item(&mut self, piece: &Piece, pieces: &[Piece]) -> Option<PlanItem> {
        let item = &piece.item;
        let content = match &item.content {
            Content::Audio { source, offset } => {
                let audio = self.media.get(*source)?.clone();
                let kernel = (audio.rate as f64 != self.rate).then(|| self.kernels.get(audio.rate, self.rate, self.quality));
                PlanContent::Audio { audio, kernel, offset: *offset }
            }
            Content::Click(pattern) => {
                let rate = self.rate;
                let sound = self.sounds.entry(pattern.sound).or_insert_with(|| Arc::new(ClickSamples::new(pattern.sound, rate)));
                let clicks = pattern.clicks(self.tempo, item.start - sound.secs(), item.end());
                let clicks = clicks.iter().map(|c| PlanClick { secs: c.secs, level: c.level as f32, accent: c.accent }).collect();
                PlanContent::Click { clicks, sound: sound.clone() }
            }
        };
        // Clicks decay on their own, and an edge that continues the audio of its
        // neighbour (a split) is not an edge at all.
        let ramp = |fade: Fade, joined: bool| match (&item.content, fade.len > 0.0 || joined) {
            (Content::Audio { .. }, false) => Fade { len: ANTI_CLICK.len.min(item.len * 0.5), ..ANTI_CLICK },
            _ => fade,
        };
        let joined = |before: bool| pieces.iter().any(|other| continues_on(piece, other, before));
        Some(PlanItem {
            start: item.start,
            end: item.end(),
            gain: db_to_gain(item.gain_db),
            fade_in: ramp(item.fade_in, joined(true)),
            fade_out: ramp(item.fade_out, joined(false)),
            outer: piece.outer,
            content,
        })
    }
}

/// Whether `other`, heard on the same lane, runs into `piece` (`before`) or on from it
/// without a gap and without a jump in the source.
fn continues_on(piece: &Piece, other: &Piece, before: bool) -> bool {
    const NEAR: f64 = 1e-6;
    let (a, b) = if before { (&other.item, &piece.item) } else { (&piece.item, &other.item) };
    if other.lane != piece.lane || other.item.id == piece.item.id || other.item.mute {
        return false;
    }
    match (&a.content, &b.content) {
        (Content::Audio { source: s, offset: at }, Content::Audio { source: t, offset: bt }) => {
            s == t && (a.end() - b.start).abs() < NEAR && (bt - (at + a.len)).abs() < NEAR
        }
        _ => false,
    }
}

/// Compiles one composition for an engine running at `rate`. Items whose source has no
/// audio in `media` are left out.
pub fn compile(
    project: &Project,
    composition: CompositionId,
    media: &Media,
    rate: f64,
    quality: Quality,
    kernels: &mut KernelCache,
) -> Plan {
    compile_auditioning(project, composition, media, rate, quality, kernels, None)
}

/// As `compile`, with the track that has the lane `audition` playing that lane alone and
/// whole, in place of its comp.
pub fn compile_auditioning(
    project: &Project,
    composition: CompositionId,
    media: &Media,
    rate: f64,
    quality: Quality,
    kernels: &mut KernelCache,
    audition: Option<LaneId>,
) -> Plan {
    compile_with(project, composition, media, rate, quality, kernels, audition, &[])
}

/// As `compile_auditioning`, with the tracks of `mutes` silent where they are recorded over.
#[allow(clippy::too_many_arguments)]
pub fn compile_with(
    project: &Project,
    composition: CompositionId,
    media: &Media,
    rate: f64,
    quality: Quality,
    kernels: &mut KernelCache,
    audition: Option<LaneId>,
    mutes: &[RecordMute],
) -> Plan {
    compile_metered(project, composition, media, rate, quality, kernels, audition, mutes, &[], &mut Meters::default())
}

/// As `compile_with`, with the tracks of `monitors` hearing the input (never in a render)
/// and the tracks' levels going to `meters`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn compile_metered(
    project: &Project,
    composition: CompositionId,
    media: &Media,
    rate: f64,
    quality: Quality,
    kernels: &mut KernelCache,
    audition: Option<LaneId>,
    mutes: &[RecordMute],
    monitors: &[Monitor],
    meters: &mut Meters,
) -> Plan {
    meters.order.clear();
    let plan = compile_tracks(project, composition, media, rate, quality, kernels, audition, mutes, monitors, meters);
    // Forget the tracks that are gone.
    let Meters { by_id, order } = meters;
    by_id.retain(|id, _| order.iter().any(|(o, _, _)| o == id));
    plan
}

#[allow(clippy::too_many_arguments)]
fn compile_tracks(
    project: &Project,
    composition: CompositionId,
    media: &Media,
    rate: f64,
    quality: Quality,
    kernels: &mut KernelCache,
    audition: Option<LaneId>,
    mutes: &[RecordMute],
    monitors: &[Monitor],
    meters: &mut Meters,
) -> Plan {
    let Some(composition) = project.composition(composition) else { return Plan::empty(rate) };
    let any_solo = composition.tracks_flat().iter().any(|(t, _)| t.props.solo);
    let tempo = &composition.props.tempo;
    let sounds = HashMap::new();
    let mut compiler =
        Compiler { media, rate, quality, kernels, any_solo, audition, mutes, monitors, tempo, sounds, out: Vec::new(), meters };
    for track in &composition.tracks {
        compiler.track(track, [1.0, 1.0], false, false, None);
    }
    let monitoring = compiler.out.iter().any(|t| t.monitor.is_some());
    Plan { rate, end: composition.end(), tracks: compiler.out, monitoring }
}
