//! The count-in of a render (#426): whole bars before the range, at the tempo and in the
//! signature it begins with, in every file of the job alike, so that stems, click and
//! `.mid` files still start together. The rest of a file is what it is without one, sample
//! for sample: the count-in is made apart, by a small song of the click tracks alone, and
//! goes before it.

use super::{Job, Planned, Source};
use crate::plan::{KernelCache, compile_in};
use crate::processor::{Processor, Tap};
use crate::rack::Rack;
use moody_dsp::resample::Quality;
use moody_model::{ClickPattern, Content, FxKind, Item, PPQ, Project, TempoMap, Track};
use std::sync::Arc;

/// The most bars a render counts in, as practising does.
pub const MAX_COUNT_IN: u32 = 4;

/// Beside a rounding error, in beats.
const NEAR: f64 = 1e-6;

impl Planned {
    /// The quarter notes counted in before the range, and the tempo they go at.
    fn lead(&self, tempo: &TempoMap) -> (f64, f64) {
        let beat = tempo.beat_at(self.starts());
        let signature = tempo.signature_at_bar(tempo.bar_at(beat + NEAR).0);
        (signature.bar_beats() * self.count_in as f64, tempo.bpm_at(beat))
    }

    /// Where in the song the music of the file begins.
    fn starts(&self) -> f64 {
        self.route.first().map_or(self.from, |(from, _)| *from)
    }

    /// How long the count-in is, seconds.
    pub fn lead_secs(&self, tempo: &TempoMap) -> f64 {
        let (beats, bpm) = self.lead(tempo);
        beats * 60.0 / bpm
    }

    pub(super) fn lead_ticks(&self, tempo: &TempoMap) -> i64 {
        (self.lead(tempo).0 * PPQ as f64).round() as i64
    }
}

impl Job {
    /// The frames counted in before the music of `file`.
    pub(super) fn lead_frames(&self, file: &Planned) -> usize {
        (file.lead_secs(&self.project.props.tempo) * self.rate as f64).round() as usize
    }
}

/// Whether `track` or one under it is a click track.
fn clicks(track: &Track) -> bool {
    track.is_click() || track.children.iter().any(clicks)
}

/// The song the count-in is heard from: every click track with one region over it, beats
/// only, in its own sound, through the mix as it is (mute and solo, faders, Moody's own fx).
/// Plug-ins are left out: their instances are the render's, in the middle of its files.
fn counting(job: &Job, file: &Planned, dry: bool) -> Project {
    let mut project = job.heard().into_owned();
    let start = file.starts();
    let (_, bpm) = file.lead(&project.props.tempo);
    let secs = file.lead_secs(&project.props.tempo);
    let tempo = &project.props.tempo;
    let signature = tempo.signature_at_bar(tempo.bar_at(tempo.beat_at(start) + NEAR).0);
    let fed: Vec<_> = project.all_tracks().iter().flat_map(|t| t.props.sends.iter().map(|s| s.to)).collect();
    if let Ok(tempo) = TempoMap::constant(bpm, signature.beats_per_bar, signature.beat_unit) {
        project.props.tempo = tempo;
    }
    let plugin = |slot: &moody_model::FxSlot| matches!(slot.kind, FxKind::Plugin { .. });
    fn each(tracks: &mut [Track], change: &mut impl FnMut(&mut Track)) {
        for track in tracks {
            change(track);
            each(&mut track.children, change);
        }
    }
    each(&mut project.tracks, &mut |track| {
        // The region the music starts in, or the first there is.
        let pattern = |at: bool| {
            let mut items = track.items().filter(|i| !at || (i.start <= start + NEAR && i.end() > start + NEAR));
            items.find_map(|i| match &i.content {
                Content::Click(pattern) => Some(pattern.clone()),
                _ => None,
            })
        };
        let pattern = track.is_click().then(|| pattern(true).or_else(|| pattern(false))).flatten();
        let carries = clicks(track);
        track.automation = Default::default();
        track.props.freeze = None;
        track.lanes.iter_mut().for_each(|l| l.items.clear());
        if let (Some(pattern), Some(lane)) = (pattern, track.lanes.first_mut()) {
            let pattern = ClickPattern { subdivision: 1, accents: Vec::new(), pitches: Vec::new(), bars: Vec::new(), ..pattern };
            lane.items.push(Item::click(pattern, 0.0, secs));
        }
        // What the click does not go through is silent, a return that lost its plug-in too:
        // it would pass the click on dry.
        if !carries && (!fed.contains(&track.id) || track.props.fx.iter().any(plugin)) {
            track.props.mute = true;
        }
        track.props.fx.retain(|slot| !plugin(slot) && !dry);
    });
    project.props.master.fx.retain(|slot| !plugin(slot));
    project
}

/// The count-in of each of `files`, which share a range: `frames` of left and right.
pub(super) fn sound(job: &Job, files: &[&Planned], frames: usize) -> Vec<(Vec<f32>, Vec<f32>)> {
    let silence = || (vec![0.0; frames], vec![0.0; frames]);
    let Some(first) = files.first() else { return Vec::new() };
    // The stems of a pass are all with their fx or all without.
    let dry = !job.settings.stem_fx && matches!(first.source, Source::Track(_));
    let project = counting(job, first, dry);
    if !project.tracks.iter().any(|t| t.items().next().is_some() || !t.children.is_empty()) {
        return files.iter().map(|_| silence()).collect();
    }
    let mut rack = Rack::default();
    let plan = compile_in(&project, &job.media, job.rate as f64, Quality::Offline, &mut KernelCache::default(), &mut rack);
    let plan = Arc::new(plan);
    let (mut processor, _control) = Processor::new(plan.clone());
    let secs = frames as f64 / job.rate as f64;
    let through = job.settings.through_master;
    let heard = |file: &&Planned| {
        let (tap, latency) = match file.source {
            Source::Master => (Tap::MASTER, plan.latency),
            Source::Track(id) => {
                let Some(n) = plan.tracks.iter().position(|t| t.id == id) else { return silence() };
                let latency = plan.tracks[n].out_latency + if through { plan.master_latency } else { 0 };
                (Tap { track: Some(n), master: through }, latency)
            }
        };
        processor.start_render(0.0, secs, tap);
        let (mut l, mut r) = (vec![0.0; frames + latency], vec![0.0; frames + latency]);
        for (l, r) in l.chunks_mut(super::run::BLOCK).zip(r.chunks_mut(super::run::BLOCK)) {
            processor.render_block(l, r);
        }
        (l.split_off(latency), r.split_off(latency))
    };
    files.iter().map(heard).collect()
}
