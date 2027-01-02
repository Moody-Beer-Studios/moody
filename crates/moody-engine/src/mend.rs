//! What is touched up in a recording (`#touchup`), made from the recording each time: the places
//! are in the project (`Flaw::touched`), what is drawn in them is nowhere but in memory. The file
//! is never written, so a place put back is what was recorded, to the sample.

use crate::media::Audio;
use crate::recorder::CLIPPED;
use moody_dsp::mend::{Patch, fill, unclip};
use moody_model::Flaw;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// A source with places touched up, and what it was before.
#[derive(Clone)]
pub(crate) struct Mended {
    pub recorded: Arc<Audio>,
    /// Each set of places there was since it was loaded, kept: what is stretched from a sound is
    /// remembered by where that sound is in memory, so none may go and another come in its place.
    /// A mapped file's take no more than the pages that differ.
    made: Vec<Version>,
    /// The version heard; none is the recording.
    now: Option<usize>,
    /// The holes filled so far, by channel, from and to: each takes some 20 ms.
    filled: HashMap<(usize, usize, usize), Arc<Patch>>,
}

#[derive(Clone)]
struct Version {
    touched: Vec<Flaw>,
    audio: Arc<Audio>,
    frames: Vec<Range<usize>>,
}

impl Mended {
    pub fn new(recorded: Arc<Audio>) -> Self {
        Self { recorded, made: Vec::new(), now: None, filled: HashMap::new() }
    }

    /// The sound with what is touched up of `flaws`, and the frames where it is not what it was;
    /// none when it is that already.
    pub fn heard(&mut self, flaws: &[Flaw]) -> Option<(Arc<Audio>, Vec<Range<usize>>)> {
        let wanted = || flaws.iter().filter(|f| f.touched > 0);
        let before = self.now.map(|n| &self.made[n]);
        if before.map_or(wanted().next().is_none(), |v| v.touched.iter().eq(wanted())) {
            return None;
        }
        let mut frames = before.map(|v| v.frames.clone()).unwrap_or_default();
        if wanted().next().is_none() {
            self.now = None;
            return Some((Arc::clone(&self.recorded), frames));
        }
        let n = self.made.iter().position(|v| v.touched.iter().eq(wanted())).unwrap_or_else(|| {
            let version = self.make(wanted().copied().collect());
            self.made.push(version);
            self.made.len() - 1
        });
        self.now = Some(n);
        frames.extend(self.made[n].frames.iter().cloned());
        Some((Arc::clone(&self.made[n].audio), frames))
    }

    fn make(&mut self, touched: Vec<Flaw>) -> Version {
        let sound = Arc::clone(&self.recorded);
        let (rate, len) = (sound.rate, sound.frames());
        let span = |f: &Flaw| (f.at.min(len as u64) as usize, f.end().min(len as u64) as usize);
        let mut patches: Vec<(usize, Patch)> = Vec::new();
        for (c, samples) in sound.channels.iter().enumerate() {
            let places = touched.iter().filter(|f| f.kind.clipped() && f.channel as usize == c).map(span);
            // A flaw may have runs of less than full scale between its peaks: those are as they were.
            let mut cut: Vec<usize> = places.flat_map(|(a, b)| (a..b).filter(|n| samples[*n].abs() >= CLIPPED)).collect();
            cut.sort_unstable();
            cut.dedup();
            patches.extend(unclip(samples, rate, &cut).into_iter().map(|p| (c, p)));
        }
        // After the peaks, so that a hole with a peak beside it is a hole.
        let holes = touched.iter().filter(|f| !f.kind.clipped()).map(span).filter(|(a, b)| a < b);
        let holes: Vec<_> = holes.flat_map(|(a, b)| (0..sound.channels.len()).map(move |c| (c, a, b))).collect();
        self.fill(&holes);
        patches.extend(holes.iter().map(|hole| (hole.0, Patch::clone(&self.filled[hole]))));
        let frames = patches.iter().map(|(_, p)| p.at..p.at + p.samples.len()).collect();
        Version { touched, audio: Arc::new(sound.with(&patches)), frames }
    }

    /// Has every one of `holes` in `filled`, a few at a time where there are many.
    fn fill(&mut self, holes: &[(usize, usize, usize)]) {
        let sound = &self.recorded;
        let new: Vec<_> = holes.iter().filter(|h| !self.filled.contains_key(h)).copied().collect();
        let make = |(c, a, b): (usize, usize, usize)| ((c, a, b), Arc::new(fill(&sound.channels[c], sound.rate, a, b)));
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let made: Vec<_> = match new.len() {
            0..4 => new.into_iter().map(make).collect(),
            many => std::thread::scope(|s| {
                let parts = new.chunks(many.div_ceil(threads));
                let parts: Vec<_> = parts.map(|p| s.spawn(move || p.iter().copied().map(make).collect::<Vec<_>>())).collect();
                parts.into_iter().flat_map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
            }),
        };
        self.filled.extend(made);
    }
}
