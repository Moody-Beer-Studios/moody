//! Practising a section (#424): the stretch played over and over, a count-in before each
//! pass, slower at first and faster every few passes, up to a target.
//!
//! None of it is an edit. What is played is a song of its own (`lay_out`), made from the
//! document and given to the engine in its place: a stretch of time for every speed, one
//! after another, each with its count-in, and the order to play them in (`Practice::route`).
//! So the speeds follow each other to the frame, as an arrangement's sections do, with the
//! click, the notes and the audio on one tempo map; and the document has nothing to put
//! back when practice stops. A speed is a part of the song's own tempo, so a tempo change
//! inside the stretch stays where it is in the music.

use crate::ripple::{RangeClip, TrackClip, splice, take_of};
use crate::warp::{stretch_of, stretched};
use crate::{Error, Session};
use moody_model::ripple::BarPiece;
use moody_model::{ClickPattern, Content, Item, MIN_ITEM_LEN, Op, Parent, Project, TempoPoint, Track, TrackSlot, stretching};

/// The slowest and fastest a section is practised, of the song's own speed.
pub const SPEEDS: std::ops::RangeInclusive<f64> = 0.25..=1.5;
/// The most bars counted in.
pub const MAX_COUNT_IN: u32 = 4;
/// The most speeds on the way: each is a copy of the section, stretched.
pub const MAX_STEPS: usize = 30;
/// How many times the last speed comes round: it goes on until it is stopped, and the
/// engine's route is a list.
const ON_AND_ON: usize = 1000;
/// Speeds closer than this are one.
const NEAR: f64 = 1e-6;

/// How a section is practised.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Practising {
    /// The stretch of the song, seconds.
    pub from: f64,
    pub to: f64,
    /// Bars counted in before each pass, 0 for none.
    pub count_in: u32,
    /// The speed it starts at and the one it ends at, 1 the song's own.
    pub start: f64,
    pub target: f64,
    /// What is added to the speed (or taken off, towards a slower target) each time.
    pub step: f64,
    /// How many passes a speed is played before the next.
    pub every: u32,
}

impl Practising {
    /// The speeds in the order they come: from the start by the step, the last the target.
    pub fn speeds(&self) -> Result<Vec<f64>, Error> {
        let refused = |why: &str| Err(Error::Refused(why.into()));
        if !(SPEEDS.contains(&self.start) && SPEEDS.contains(&self.target)) {
            return refused("a section is practised at 25% to 150% of its speed");
        }
        let way = self.target - self.start;
        if way.abs() < NEAR {
            return Ok(vec![self.target]);
        }
        if !(self.step.is_finite() && self.step > NEAR) {
            return refused("the speed needs a step to get to its target");
        }
        if way.abs() / self.step > MAX_STEPS as f64 {
            return refused("that is too many small steps: make the step larger");
        }
        let mut out: Vec<f64> = (0..)
            .map(|n| self.start + way.signum() * self.step * n as f64)
            .take_while(|v| (self.target - v) * way.signum() > NEAR)
            .collect();
        out.push(self.target);
        Ok(out)
    }
}

/// One speed of the practice, as it lies in the song that is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lap {
    pub speed: f64,
    /// Where its count-in begins, the section in it, and where that ends, seconds.
    pub counts: f64,
    pub from: f64,
    pub to: f64,
}

/// Where the practice is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Of the document: where in the section. Its start, during a count-in.
    pub secs: f64,
    /// Seconds of the count-in left, in it.
    pub counting: Option<f64>,
}

/// A practice laid out to be played.
#[derive(Clone, Debug)]
pub struct Practice {
    pub how: Practising,
    /// What the engine plays in place of the document.
    pub project: Project,
    /// The speeds, in order.
    pub laps: Vec<Lap>,
}

impl Practice {
    /// The order to play in (`Engine::set_route`): each speed as often as asked, the last on
    /// and on.
    pub fn route(&self) -> Vec<(f64, f64)> {
        let every = self.how.every.max(1) as usize;
        let last = self.laps.len() - 1;
        let times = |n: usize| if n == last { ON_AND_ON } else { every };
        self.laps.iter().enumerate().flat_map(|(n, l)| std::iter::repeat_n((l.counts, l.to), times(n))).collect()
    }

    /// The speed stretch `leg` of the route plays (an index into `laps`), and which of its
    /// passes it is, from 0.
    pub fn pass(&self, leg: usize) -> (usize, usize) {
        let every = self.how.every.max(1) as usize;
        let lap = (leg / every).min(self.laps.len() - 1);
        (lap, leg - lap * every)
    }

    /// The first stretch of the route that plays `lap`: where to go for that speed.
    pub fn leg_of(&self, lap: usize) -> usize {
        lap.min(self.laps.len() - 1) * self.how.every.max(1) as usize
    }

    /// Where `secs` of the song that is played is in the document, in the speed `lap`.
    pub fn place(&self, lap: usize, secs: f64) -> Place {
        let lap = &self.laps[lap.min(self.laps.len() - 1)];
        if secs < lap.from {
            return Place { secs: self.how.from, counting: Some(lap.from - secs.max(lap.counts)) };
        }
        Place { secs: (self.how.from + (secs - lap.from) * lap.speed).min(self.how.to), counting: None }
    }
}

/// `project` as `how` practises it. Refused, saying why, where it cannot be played so.
pub fn lay_out(project: &Project, how: Practising) -> Result<Practice, Error> {
    if !(how.from >= 0.0 && how.to.is_finite() && how.to - how.from >= MIN_ITEM_LEN) {
        return Err(Error::Refused("select what to practise first".into()));
    }
    if how.count_in > MAX_COUNT_IN {
        return Err(Error::Refused(format!("at most {MAX_COUNT_IN} bars are counted in")));
    }
    let speeds = how.speeds()?;
    let section = independent(take_of(project, how.from, how.to));

    // The song with nothing in its time: tracks, fx and levels as they are.
    let mut bare = project.clone();
    bare.props.sections.clear();
    bare.props.arrangements.clear();
    bare.props.keys.clear();
    bare.props.master.automation.lanes.iter_mut().for_each(|l| l.points.clear());
    empty(&mut bare.tracks);
    let counter = counter(project);
    let mut session = Session::new(bare);
    let mut laps = Vec::with_capacity(speeds.len());
    session.edit("Practise", |t| {
        t.apply(Op::InsertTrack {
            slot: TrackSlot { parent: Parent::Root, index: t.project().tracks.len() },
            track: counter.clone(),
        })?;
        let mut at = 0.0;
        for speed in speeds {
            let (clip, counted) = counted_in(project, at_speed(&section, project, speed)?, how, speed, &counter);
            splice(t, at, 0.0, Some(&clip))?;
            laps.push(Lap { speed, counts: at, from: at + counted, to: at + clip.len });
            at += clip.len;
        }
        Ok(())
    })?;
    Ok(Practice { how, project: session.project().clone(), laps })
}

/// Takes what lies in time off `tracks`. A frozen track plays live: its file is the whole
/// song at its own speed.
fn empty(tracks: &mut [Track]) {
    for track in tracks {
        track.lanes.iter_mut().for_each(|l| l.items.clear());
        track.automation.lanes.iter_mut().for_each(|l| l.points.clear());
        track.props.freeze = None;
        empty(&mut track.children);
    }
}

/// `clip` with items that nothing else changes: not linked, not made from another track.
fn independent(mut clip: RangeClip) -> RangeClip {
    clip.sections.clear();
    for item in clip.tracks.iter_mut().flat_map(|t| &mut t.lanes).flat_map(|l| &mut l.items) {
        (item.link, item.follow) = (None, None);
    }
    clip
}

/// The track that counts in: where the song's click goes and as loud, heard also while the
/// click is muted or another track is soloed.
fn counter(project: &Project) -> Track {
    let tracks = project.all_tracks();
    let click = tracks.iter().find(|t| t.items().any(|i| matches!(i.content, Content::Click(_))));
    let mut track = Track::new("Count-in");
    if let Some(click) = click {
        track.props.gain_db = click.props.gain_db;
        track.props.output = click.props.output;
    }
    track.props.solo = tracks.iter().any(|t| t.props.solo);
    track
}

/// `clip` played at `speed`: every time in it further apart or closer, its tempo with it.
/// Audio keeps its pitch, that of a varispeed item included.
fn at_speed(clip: &RangeClip, project: &Project, speed: f64) -> Result<RangeClip, Error> {
    let mut out = clip.clone();
    if (speed - 1.0).abs() < NEAR {
        return Ok(out);
    }
    out.len /= speed;
    for point in &mut out.tempo.points {
        point.bpm *= speed;
        if !moody_model::BPM_RANGE.contains(&point.bpm) {
            let (low, high) = (moody_model::BPM_RANGE.start(), moody_model::BPM_RANGE.end());
            return Err(Error::Refused(format!(
                "at {:.0}% the tempo would be {:.0}: it is between {low} and {high}",
                speed * 100.0,
                point.bpm
            )));
        }
    }
    let curves = out.tracks.iter_mut().flat_map(|t| &mut t.automation).chain(&mut out.master);
    curves.flat_map(|(_, points)| points).for_each(|p| p.t /= speed);
    for track in &mut out.tracks {
        for item in track.lanes.iter_mut().flat_map(|l| &mut l.items) {
            *item = item_at_speed(item, speed).map_err(|_| {
                let name = item.name.clone().or_else(|| Some(source_name(project, item)?.to_string()));
                let which = name.unwrap_or_else(|| track.name.clone());
                Error::Refused(format!("“{which}” is stretched too far already to play at {:.0}%", speed * 100.0))
            })?;
        }
    }
    Ok(out)
}

fn source_name<'a>(project: &'a Project, item: &Item) -> Option<&'a str> {
    let id = item.source()?;
    project.sources.iter().find(|s| s.id == id)?.path.rsplit('/').next()
}

fn item_at_speed(item: &Item, speed: f64) -> Result<Item, Error> {
    let (start, end) = (item.start / speed, item.end() / speed);
    if item.source().is_some() {
        let mut out = stretched(item, start, end)?;
        if item.warp.is_empty() && item.transpose == 0.0 {
            out.stretch_version = stretching::newest();
        }
        if item.varispeed {
            // The pitch its own speed gives it, now with the length kept: where that speed
            // changes within the item, the pitch it has over the whole.
            out.varispeed = false;
            out.transpose = -12.0 * stretch_of(item).log2();
        }
        return Ok(out);
    }
    let mut out = item.clone();
    (out.start, out.len) = (start, end - start);
    out.fade_in.len /= speed;
    out.fade_out.len /= speed;
    if let Content::Midi(midi) = &mut out.content {
        midi.offset /= speed;
    }
    Ok(out)
}

/// `clip` with its count-in before it, and how long that is: whole bars of the signature the
/// section begins in, at the tempo it begins at.
fn counted_in(project: &Project, mut clip: RangeClip, how: Practising, speed: f64, counter: &Track) -> (RangeClip, f64) {
    let tempo = &project.props.tempo;
    let signature = tempo.signature_at_bar(tempo.bar_at(tempo.beat_at(how.from) + NEAR).0);
    let bpm = tempo.bpm_at(tempo.beat_at(how.from)) * speed;
    let beats = signature.bar_beats() * how.count_in as f64;
    let secs = beats * 60.0 / bpm;
    if how.count_in == 0 {
        return (clip, 0.0);
    }
    clip.len += secs;
    clip.tempo.beats += beats;
    clip.tempo.points.iter_mut().for_each(|p| p.beat += beats);
    clip.tempo.points.insert(0, TempoPoint::new(0.0, bpm, false));
    let bars = (0..how.count_in).map(|n| BarPiece {
        beats: signature.bar_beats(),
        beats_per_bar: signature.beats_per_bar,
        beat_unit: signature.beat_unit,
        // Numbers no bar of the song has.
        bar: u32::MAX - n,
        starts: true,
        ends: true,
    });
    clip.tempo.bars.splice(0..0, bars);
    let curves = clip.tracks.iter_mut().flat_map(|t| &mut t.automation).chain(&mut clip.master);
    curves.flat_map(|(_, points)| points).for_each(|p| p.t += secs);
    clip.tracks.iter_mut().flat_map(|t| &mut t.lanes).flat_map(|l| &mut l.items).for_each(|i| i.start += secs);

    // The song's own click, as it is without the bars that have a pattern of their own.
    let own = project.all_tracks().into_iter().flat_map(|t| t.items()).find_map(|i| match &i.content {
        Content::Click(pattern) => {
            Some(ClickPattern { bars: Vec::new(), subdivision: 1, accents: Vec::new(), ..pattern.clone() })
        }
        _ => None,
    });
    let pattern = ClickPattern { pitches: Vec::new(), ..own.unwrap_or_default() };
    let lane = moody_model::Lane { items: vec![Item::click(pattern, 0.0, secs)], ..counter.lanes[0].clone() };
    clip.tracks.push(TrackClip {
        track: counter.id,
        name: counter.props.name.clone(),
        lanes: vec![lane],
        automation: Vec::new(),
    });
    (clip, secs)
}
