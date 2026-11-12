//! Compiling a composition into a plan: an immutable, flat description of what to play,
//! prepared for one engine rate. Built off the audio thread and swapped in whole.

use crate::click::ClickSamples;
use crate::media::{Audio, Media};
use moody_dsp::db_to_gain;
use moody_dsp::resample::{Kernel, Quality};
use moody_model::{ClickSound, CompositionId, Content, Fade, Item, LaneId, Project, TempoMap, Track};
use std::collections::HashMap;
use std::sync::Arc;

pub struct Plan {
    pub rate: f64,
    /// The end of the last item, seconds.
    pub end: f64,
    pub(crate) tracks: Vec<PlanTrack>,
}

pub(crate) struct PlanTrack {
    /// Left and right gain, with the faders, pans and mutes of the track and of every
    /// folder above it already multiplied in.
    pub gain: [f32; 2],
    pub items: Vec<PlanItem>,
}

pub(crate) struct PlanItem {
    pub start: f64,
    pub end: f64,
    pub gain: f32,
    pub fade_in: Fade,
    pub fade_out: Fade,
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
        Self { rate, end: 0.0, tracks: Vec::new() }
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
    tempo: &'a TempoMap,
    /// The click sounds at this rate, made once per compile.
    sounds: HashMap<ClickSound, Arc<ClickSamples>>,
    out: Vec<PlanTrack>,
}

impl Compiler<'_> {
    /// `gain`, `muted` and `solo` are what the folders above pass down.
    fn track(&mut self, track: &Track, gain: [f32; 2], muted: bool, solo: bool) {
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
            let pieces = track.pieces(self.audition);
            let items: Vec<PlanItem> =
                pieces.iter().map(|piece| &piece.item).filter(|item| !item.mute).filter_map(|item| self.item(item)).collect();
            if !items.is_empty() {
                self.out.push(PlanTrack { gain, items });
            }
        }
        for child in &track.children {
            self.track(child, gain, muted, solo);
        }
    }

    fn item(&mut self, item: &Item) -> Option<PlanItem> {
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
        Some(PlanItem {
            start: item.start,
            end: item.end(),
            gain: db_to_gain(item.gain_db),
            fade_in: item.fade_in,
            fade_out: item.fade_out,
            content,
        })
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
    let Some(composition) = project.composition(composition) else { return Plan::empty(rate) };
    let any_solo = composition.tracks_flat().iter().any(|(t, _)| t.props.solo);
    let tempo = &composition.props.tempo;
    let sounds = HashMap::new();
    let mut compiler = Compiler { media, rate, quality, kernels, any_solo, audition, tempo, sounds, out: Vec::new() };
    for track in &composition.tracks {
        compiler.track(track, [1.0, 1.0], false, false);
    }
    Plan { rate, end: composition.end(), tracks: compiler.out }
}
