//! The groove of a performance, and putting it on other parts (`#groove`, issue 433). A groove
//! is, for each line of an eighth or sixteenth grid over a few bars, how far from the line it
//! was played and how much harder or softer than the rest. It is read from MIDI notes or from
//! an audio item's transients, which are left as they are.
//!
//! Put on a part, a note near a line goes to where the groove played that line; one between two
//! lines (a triplet, a roll) keeps its place between them. Notes on one line move together, so a
//! flam or a strummed chord stays one. Audio is moved with warp markers, as quantize does (D-9);
//! its accents, when they are asked for, go in its gain line.
//!
//! What was played is copied (`groove.copy`) as its hits, so that how often it repeats and its
//! grid can still be chosen where it is put (`groove.apply`).

use crate::Error;
use crate::actions::{ActionDef, TIMELINE, edit};
use crate::args::{Args, Param};
use crate::gain::RAMP;
use crate::quantize::{apply_to_unit, unit_hits, units, waiting, warped};
use crate::session::{Placed, Selection, Session, Txn};
use crate::tomidi::{DB_PER_VELOCITY, level, velocity};
use crate::transients;
use moody_analysis::Analysis;
use moody_model::{AutoPoint, Content, GAIN_LINE_RANGE, GAIN_POINT_GAP, GainLine, Item, ItemId, Note, Op, PPQ, Project};
use moody_model::{SourceId, TempoMap};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;

/// The longest a groove is when no length is asked, bars: a longer performance is averaged.
const LONGEST: usize = 4;
/// How near a line a note is on it, of a step: less than half, so that a note of a finer
/// division lies between lines.
const NEAR: f64 = 0.24;
/// How near the place the groove played a line a note is on that line too, beats: a part that
/// swings already.
const PLAYED: f64 = 0.0625;
/// Hits farther than this from every eighth, beats, are sixteenths.
const OFF_EIGHTHS: f64 = 0.2;
/// Two hits on one eighth farther apart than this, beats, are sixteenths: closer is a flam.
const FLAM: f64 = 0.0625;
/// How much of a hit's sound says how hard it was, seconds.
const STRUCK: f64 = 0.1;

/// A played hit: its beat in the song, and how hard, as a velocity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub beat: f64,
    pub vel: f64,
}

/// How a line of the grid was played.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Played {
    /// Beats from the line; positive is late.
    pub push: f64,
    /// Velocity from the mean of the groove; positive is harder.
    pub accent: f64,
}

/// The timing and accents of a pattern, over whole bars.
#[derive(Clone, Debug, PartialEq)]
pub struct Groove {
    /// The grid, beats: 0.5 eighths, 0.25 sixteenths.
    pub step: f64,
    /// Its bars, each with its lines; none where nothing was played on a line.
    pub bars: Vec<Vec<Option<Played>>>,
}

/// How a groove is read. What is not said is found from the performance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asked {
    pub bars: Option<usize>,
    pub step: Option<f64>,
}

/// How much of a groove is put on a part, each 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strength {
    pub timing: f64,
    pub accents: f64,
    /// Whether the accents go on audio too, as a change of its gain line at each hit.
    pub audio: bool,
}

/// What `groove.copy` took: the hits, and the bars they were played over.
#[derive(Clone, Debug, PartialEq)]
pub struct Copied {
    /// In order.
    pub hits: Vec<Hit>,
    /// The tempo they were played to, which the song may change later.
    pub tempo: TempoMap,
    /// The first bar, and the beat they end by.
    pub from: u32,
    pub end: f64,
    /// What they were copied from, in words: an item's name.
    pub name: String,
}

impl Copied {
    pub fn groove(&self, asked: Asked) -> Option<Groove> {
        Groove::of(&self.hits, &self.tempo, self.from, self.end, asked)
    }
}

/// The other names of the actions (see `ActionDef::also`).
pub(crate) const ALSO: &[(&str, &str)] = &[
    ("groove.copy", "extract groove, groove template, swing, feel, humanize, humanise, shuffle, midi, transients"),
    ("groove.apply", "groove template, swing, feel, humanize, humanise, shuffle, quantize to groove, paste groove"),
];

pub(crate) fn actions() -> Vec<ActionDef> {
    const APPLY: &[Param] = &[
        Param::num("timing", "How far each hit goes to where the groove played it, 0 to 100 %; the default is 100", Some(100.0)),
        Param::num("accents", "How much louder and softer notes follow the groove, 0 to 100 %; the default is 100", Some(100.0)),
        Param::flag("audio", "The accents on recordings too, in their gain lines", Some(false)),
        Param::num("bars", "How many bars the groove repeats after; 0, the default, is as long as what was copied", Some(0.0)),
        Param::num("grid", "The note value of its grid, 8 or 16; 0, the default, is what the playing fits", Some(0.0)),
    ];
    vec![
        edit("groove.copy", "Copy groove", TIMELINE, &[], has_selection, |t, _| {
            let copied = read(t.project(), &t.view.selection, t.analysis)?;
            let groove = copied.groove(Asked::default()).ok_or_else(nothing_played)?;
            let bars = if groove.bars.len() == 1 { "1 bar".to_string() } else { format!("{} bars", groove.bars.len()) };
            let grid = if groove.step == 0.5 { "eighths" } else { "sixteenths" };
            let name = &copied.name;
            t.view.note = Some(format!("Copied the groove of {name}: {bars}, {grid}. Select a part and choose Apply groove…"));
            *t.groove_clip = Some(Arc::new(copied));
            Ok(())
        }),
        edit(
            "groove.apply",
            "Apply groove",
            TIMELINE,
            APPLY,
            |s| has_selection(s) && s.groove_clip().is_some(),
            |t, a| {
                let copied =
                    t.groove_clip.clone().ok_or_else(|| Error::Refused("copy the groove of a played part first".into()))?;
                let asked = asked(a)?;
                let groove = copied.groove(asked).ok_or_else(nothing_played)?;
                let of = |name| a.num(name) / 100.0;
                apply(t, &groove, Strength { timing: of("timing"), accents: of("accents"), audio: a.flag("audio") })
            },
        ),
    ]
}

fn has_selection(s: &Session) -> bool {
    let selection = &s.view().selection;
    !selection.items.is_empty() || !selection.notes.is_empty()
}

fn asked(a: &Args) -> Result<Asked, Error> {
    let (bars, grid) = (a.num("bars"), a.num("grid"));
    if bars.fract() != 0.0 || !(0.0..=16.0).contains(&bars) || !(grid == 0.0 || (4.0..=32.0).contains(&grid)) {
        return Err(Error::Refused("a groove is 1 to 16 whole bars, on a grid from quarters to thirty-seconds".into()));
    }
    Ok(Asked { bars: (bars > 0.0).then_some(bars as usize), step: (grid > 0.0).then_some(4.0 / grid) })
}

fn nothing_played() -> Error {
    Error::Refused("nothing is played there to take a groove from: select notes, or items with hits".into())
}

/// What the selection is called: its one item by its name.
fn called(project: &Project, selection: &Selection) -> String {
    let of_notes: BTreeSet<ItemId> = selection.notes.iter().map(|(id, _)| *id).collect();
    let ids = if of_notes.is_empty() { &selection.items } else { &of_notes };
    let items: Vec<&Item> = ids.iter().filter_map(|id| Some(project.item(*id)?.item)).collect();
    let [one] = items.as_slice() else { return format!("{} items", items.len()) };
    let file = || Path::new(&project.source(one.source()?)?.path).file_stem().map(|n| n.to_string_lossy().to_string());
    let name = one.name.clone().or_else(file).unwrap_or_else(|| "MIDI".into());
    if of_notes.is_empty() { name } else { format!("notes of {name}") }
}

/// A line of the grid: its bar, its place in the bar, and its beat in the song.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Line {
    bar: u32,
    n: usize,
    beat: f64,
}

/// Line `n` of `bar`; one at or past the bar's end is the first of the next.
fn line(tempo: &TempoMap, step: f64, bar: u32, n: usize) -> Line {
    let within = n as f64 * step;
    if within >= tempo.signature_at_bar(bar).bar_beats() - 1e-9 {
        return Line { bar: bar + 1, n: 0, beat: tempo.beat_of_bar(bar + 1) };
    }
    Line { bar, n, beat: tempo.beat_of_bar(bar) + within }
}

/// The lines before and after `beat`.
fn around(tempo: &TempoMap, step: f64, beat: f64) -> (Line, Line) {
    let (bar, within) = tempo.bar_at(beat.max(0.0));
    let n = (within / step + 1e-9).floor() as usize;
    (line(tempo, step, bar, n), line(tempo, step, bar, n + 1))
}

fn nearest(tempo: &TempoMap, step: f64, beat: f64) -> Line {
    let (before, after) = around(tempo, step, beat);
    if beat - before.beat <= after.beat - beat { before } else { after }
}

/// The bar a part that starts at `beat` begins with: the next one when it starts just before it,
/// as a take does.
fn bar_from(tempo: &TempoMap, beat: f64) -> u32 {
    tempo.bar_at(beat.max(0.0) + PLAYED).0
}

/// Eighths where every hit is near one and each has one hit, else sixteenths.
fn step_of(hits: &[Hit], tempo: &TempoMap) -> f64 {
    let mut last: Option<(Line, f64)> = None;
    for h in hits {
        let on = nearest(tempo, 0.5, h.beat);
        let second = last.is_some_and(|(l, first)| l == on && h.beat - first > FLAM);
        if (h.beat - on.beat).abs() > OFF_EIGHTHS || second {
            return 0.25;
        }
        if last.is_none_or(|(l, _)| l != on) {
            last = Some((on, h.beat));
        }
    }
    0.5
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (n, sum) = values.fold((0, 0.0), |(n, sum), v| (n + 1, sum + v));
    (n > 0).then_some(sum / n as f64)
}

impl Groove {
    /// The groove of `hits` (in order), whose first bar is `from` and which end by `end` (a beat).
    /// A line played more than once, where the pattern comes round, has the mean. None without
    /// hits.
    pub fn of(hits: &[Hit], tempo: &TempoMap, from: u32, end: f64, asked: Asked) -> Option<Groove> {
        let last = hits.last()?;
        let step = asked.step.unwrap_or_else(|| step_of(hits, tempo));
        let length = || {
            // A hit just before the end is the next time round's.
            let end = tempo.bar_at((end - PLAYED).max(0.0)).0.min(nearest(tempo, step, last.beat).bar);
            (end.saturating_sub(from) as usize + 1).min(LONGEST)
        };
        let count = asked.bars.unwrap_or_else(length).max(1);
        // The loudest hit on a line says how it was played: a flam's main stroke, not its grace.
        let mut lines: Vec<(Line, Hit)> = Vec::new();
        for h in hits {
            let on = nearest(tempo, step, h.beat);
            match lines.iter_mut().rev().take(2).find(|(l, _)| *l == on) {
                Some((_, kept)) if h.vel > kept.vel => *kept = *h,
                Some(_) => {}
                None => lines.push((on, *h)),
            }
        }
        let usual = mean(lines.iter().map(|(_, h)| h.vel))?;
        let mut cells: BTreeMap<(usize, usize), Vec<Played>> = BTreeMap::new();
        for (on, h) in lines {
            let bar = (on.bar as i64 - from as i64).rem_euclid(count as i64) as usize;
            cells.entry((bar, on.n)).or_default().push(Played { push: h.beat - on.beat, accent: h.vel - usual });
        }
        let mut bars: Vec<Vec<Option<Played>>> = (0..count)
            .map(|b| vec![None; (tempo.signature_at_bar(from + b as u32).bar_beats() / step - 1e-9).ceil() as usize])
            .collect();
        for ((bar, n), all) in cells {
            let bar = &mut bars[bar];
            // A bar of another length came round to this one.
            if n >= bar.len() {
                bar.resize(n + 1, None);
            }
            let push = mean(all.iter().map(|p| p.push))?;
            bar[n] = Some(Played { push, accent: mean(all.iter().map(|p| p.accent))? });
        }
        Some(Groove { step, bars })
    }

    /// How line `n` of `bar` (counted from the groove's first, and coming round) is played. A
    /// line that was not has what its place has in the other bars, then in the other beats.
    /// Where that place was never played there is no accent, and its push lies between those of
    /// the places beside it.
    fn played(&self, bar: usize, n: usize) -> (f64, Option<f64>) {
        let at = |b: &Vec<Option<Played>>, n: usize| b.get(n).copied().flatten();
        if let Some(p) = at(&self.bars[bar % self.bars.len()], n) {
            return (p.push, Some(p.accent));
        }
        let of = |all: Vec<Played>| Some((mean(all.iter().map(|p| p.push))?, mean(all.iter().map(|p| p.accent))?));
        if let Some((push, accent)) = of(self.bars.iter().filter_map(|b| at(b, n)).collect()) {
            return (push, Some(accent));
        }
        let beat = (1.0 / self.step).round().max(1.0) as usize;
        let place =
            |k: usize| of(self.bars.iter().flat_map(|b| b.iter().skip(k % beat).step_by(beat)).copied().flatten().collect());
        if let Some((push, accent)) = place(n) {
            return (push, Some(accent));
        }
        let before = (1..beat).find_map(|d| Some((d as f64, place(n + beat - d)?.0)));
        let after = (1..beat).find_map(|d| Some((d as f64, place(n + d)?.0)));
        match (before, after) {
            (Some((d, a)), Some((e, b))) => (a + (b - a) * d / (d + e), None),
            _ => (0.0, None),
        }
    }

    /// Where a note at `beat` goes at full strength in a part that begins with bar `from`: the
    /// line it is on (its beat; none between lines), its new beat, and the accent there.
    fn place(&self, tempo: &TempoMap, from: u32, beat: f64) -> (Option<f64>, f64, Option<f64>) {
        let (before, after) = around(tempo, self.step, beat);
        let played = |l: Line| self.played((l.bar as i64 - from as i64).rem_euclid(self.bars.len() as i64) as usize, l.n);
        let ((a, a_accent), (b, b_accent)) = (played(before), played(after));
        let lines = [(before.beat, a, a_accent), (after.beat, b, b_accent)];
        let near = lines.iter().find(|(l, ..)| (beat - l).abs() <= self.step * NEAR);
        match near.or_else(|| lines.iter().find(|(l, push, _)| (beat - l - push).abs() <= PLAYED)) {
            Some((l, push, accent)) => (Some(*l), l + push, *accent),
            None => {
                let along = (beat - before.beat) / (after.beat - before.beat).max(1e-9);
                (None, beat + a + (b - a) * along, None)
            }
        }
    }

    /// Where each of `hits` goes by `timing` (0 to 1), in beats, and the accent of its line. Those
    /// on one line move together, by the hardest of them.
    pub fn moves(&self, hits: &[Hit], tempo: &TempoMap, from: u32, timing: f64) -> Vec<(f64, Option<f64>)> {
        let places: Vec<_> = hits.iter().map(|h| self.place(tempo, from, h.beat)).collect();
        let key = |l: f64| (l * PPQ as f64).round() as i64;
        let mut leads: BTreeMap<i64, usize> = BTreeMap::new();
        for (i, (on, ..)) in places.iter().enumerate() {
            let Some(on) = on else { continue };
            let lead = leads.entry(key(*on)).or_insert(i);
            if hits[i].vel > hits[*lead].vel {
                *lead = i;
            }
        }
        (hits.iter().zip(&places))
            .map(|(h, (on, to, accent))| {
                let by = match on.map(|on| leads[&key(on)]) {
                    Some(lead) => places[lead].1 - hits[lead].beat,
                    None => to - h.beat,
                };
                (h.beat + timing * by, *accent)
            })
            .collect()
    }
}

/// The hits an item plays, in order: its notes, or its transients as hard as they are loud.
fn hits_of(analysis: &HashMap<SourceId, Arc<Analysis>>, item: &Item, tempo: &TempoMap) -> Result<Vec<(f64, Strike)>, Error> {
    match &item.content {
        Content::Midi(midi) => Ok(midi
            .heard(item.start, item.end(), tempo)
            .into_iter()
            .map(|(on, _, n)| (tempo.beat_at(on), Strike::Vel(n.vel as f64)))
            .collect()),
        Content::Audio { source, .. } => {
            let a = analysis.get(source).ok_or_else(|| waiting(1))?;
            let at = transients::of_item(a, item);
            let ends = at.iter().skip(1).copied().chain([item.end()]);
            let struck = at.iter().zip(ends).filter_map(|(&on, next)| {
                let (from, to) = (item.source_at(on)?, item.source_at(next.min(on + STRUCK).min(item.end()))?);
                Some((tempo.beat_at(on), Strike::Level(level(a, item, from.min(to), from.max(to)))))
            });
            Ok(struck.collect())
        }
        Content::Click(_) => Ok(Vec::new()),
    }
}

/// How hard a hit is, as its source says it.
#[derive(Clone, Copy)]
enum Strike {
    Vel(f64),
    /// dB, among the others heard.
    Level(f64),
}

/// What the selected notes play, or the selected items where none are.
fn read(project: &Project, selection: &Selection, analysis: &HashMap<SourceId, Arc<Analysis>>) -> Result<Copied, Error> {
    let tempo = &project.props.tempo;
    let mut struck: Vec<(f64, Strike)> = Vec::new();
    let (mut start, mut end) = (f64::INFINITY, 0.0f64);
    if selection.notes.is_empty() {
        for item in selection.items.iter().filter_map(|id| project.item(*id)).map(|p| p.item) {
            struck.extend(hits_of(analysis, item, tempo)?);
            (start, end) = (start.min(tempo.beat_at(item.start)), end.max(tempo.beat_at(item.end())));
        }
    } else {
        for (id, n) in &selection.notes {
            let Some(item) = project.item(*id).map(|p| p.item) else { continue };
            let Some((midi, note)) = item.midi().and_then(|m| Some((m, m.clip.notes.get(*n)?))) else { continue };
            if note.mute {
                continue;
            }
            let beat = midi.origin_beat(item.start, tempo) + note.at as f64 / PPQ as f64;
            struck.push((beat, Strike::Vel(note.vel as f64)));
            (start, end) = (start.min(beat), end.max(beat + 2.0 * PLAYED));
        }
    }
    let levels = struck.iter().filter_map(|(_, s)| if let Strike::Level(db) = s { Some(*db) } else { None });
    let loudest = levels.fold(f64::NEG_INFINITY, f64::max);
    let mut hits: Vec<Hit> = struck
        .into_iter()
        .map(|(beat, s)| match s {
            Strike::Vel(vel) => Hit { beat, vel },
            Strike::Level(db) => Hit { beat, vel: velocity(db, loudest) },
        })
        .collect();
    if hits.is_empty() {
        return Err(nothing_played());
    }
    hits.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    Ok(Copied { hits, tempo: tempo.clone(), from: bar_from(tempo, start), end, name: called(project, selection) })
}

impl Session {
    /// The groove of the selected notes, or of the selected items where none are.
    pub fn groove(&self, asked: Asked) -> Result<Groove, Error> {
        read(self.project(), &self.view().selection, self.analyses())?.groove(asked).ok_or_else(nothing_played)
    }

    /// What `selection` plays, its notes or its items where it has none, as `groove.copy` takes
    /// it: what a window draws of the part a groove is put on.
    pub fn plays(&self, selection: &Selection) -> Result<Copied, Error> {
        read(self.project(), selection, self.analyses())
    }
}

/// Puts `groove` on the selected notes, or on the selected items where none are; its first bar
/// falls on the first bar of the selection. Audio takes the accents only where they are asked for.
pub fn apply(t: &mut Txn, groove: &Groove, strength: Strength) -> Result<(), Error> {
    if ![strength.timing, strength.accents].iter().all(|s| (0.0..=1.0).contains(s)) {
        return Err(Error::Refused("a strength is from 0 to 100 %".into()));
    }
    let tempo = t.project().props.tempo.clone();
    let mut notes: BTreeMap<ItemId, BTreeSet<usize>> = BTreeMap::new();
    for (id, n) in &t.view.selection.notes {
        notes.entry(*id).or_default().insert(*n);
    }
    let mut audio: Vec<Placed> = Vec::new();
    let from = match notes.is_empty() {
        false => first_note(t.project(), &notes, &tempo),
        true => {
            let items = t.selected_items();
            let start = items.iter().map(|p| p.item.start).min_by(f64::total_cmp);
            for p in items {
                match &p.item.content {
                    Content::Midi(midi) => _ = notes.insert(p.item.id, (0..midi.clip.notes.len()).collect()),
                    Content::Audio { .. } if !p.item.reversed => audio.push(p),
                    _ => {}
                }
            }
            start.map(|s| tempo.beat_at(s))
        }
    };
    let Some(from) = from.filter(|_| !notes.is_empty() || !audio.is_empty()) else {
        return Err(Error::Refused("select the notes or items to put the groove on; a reversed item has no hits".into()));
    };
    if notes.is_empty() && strength.timing == 0.0 && !strength.audio {
        return Err(Error::Refused("the accents go on a recording only when they are asked to".into()));
    }
    let from = bar_from(&tempo, from);
    let by_notes = !t.view.selection.notes.is_empty();
    let mut selected = BTreeSet::new();
    let mut changed = false;
    for (id, chosen) in notes {
        let Some(item) = t.project().item(id).map(|p| p.item.clone()) else { continue };
        let (after, places) = with_notes(&item, &chosen, groove, &tempo, from, strength);
        selected.extend(places.into_iter().map(|n| (id, n)));
        if after != item {
            t.apply(Op::SetItem(after))?;
            changed = true;
        }
    }
    if by_notes {
        t.view.selection.notes = selected;
    }
    let accents = if strength.audio { strength.accents } else { 0.0 };
    if strength.timing > 0.0 || accents > 0.0 {
        for (lead, unit) in units(t, audio) {
            let Some(lead) = unit.iter().find(|p| p.item.id == lead).or(unit.first()).map(|p| p.item.clone()) else { continue };
            let at = unit_hits(t.analysis, &unit)?;
            // Of hits as hard as each other the first on a line leads.
            let hits: Vec<Hit> = at.iter().map(|s| Hit { beat: tempo.beat_at(*s), vel: 0.0 }).collect();
            let to = groove.moves(&hits, &tempo, from, strength.timing);
            let levels: Vec<f64> = to.iter().map(|(_, accent)| accent.unwrap_or(0.0) * DB_PER_VELOCITY * accents).collect();
            // The mics of a kit alike, so that their balance stays.
            let lines: Vec<GainLine> = unit.iter().map(|p| accented(&p.item, &at, &levels)).collect();
            let moves: Vec<(f64, f64)> = at.iter().zip(to).map(|(&s, (beat, _))| (s, tempo.secs_at(beat))).collect();
            if moves.iter().any(|(from, to)| (to - from).abs() > 1e-7) {
                apply_to_unit(t, &lead, &unit, &warped(&lead, &moves))?;
                changed = true;
            }
            for (p, gain_line) in unit.iter().zip(lines).filter(|(p, line)| p.item.gain_line != *line) {
                let Some(item) = t.project().item(p.item.id).map(|p| p.item.clone()) else { continue };
                t.apply(Op::SetItem(Item { gain_line, ..item }))?;
                changed = true;
            }
        }
    }
    if changed { Ok(()) } else { Err(Error::Refused("it is played that way already".into())) }
}

/// The gain line of `item` with each of `hits` (times on the timeline, in order) louder by its
/// `db`, from the hit until the next one. The line is kept in the source's seconds, so it stays
/// on the hits when they move.
fn accented(item: &Item, hits: &[f64], db: &[f64]) -> GainLine {
    let was = &item.gain_line;
    let heard = hits.iter().zip(db).filter(|(s, _)| (item.start..item.end()).contains(*s));
    let hits: Vec<(f64, f64)> = heard.filter_map(|(s, db)| Some((item.source_at(*s)?, *db))).collect();
    if hits.iter().all(|(_, db)| db.abs() < 0.05) {
        return was.clone();
    }
    // Where each hit's level is reached, and where the way to it begins.
    let ramps: Vec<f64> =
        (0..hits.len()).map(|i| i.checked_sub(1).map_or(RAMP, |before| RAMP.min((hits[i].0 - hits[before].0) / 2.0))).collect();
    let by = |s: f64| hits.partition_point(|(at, _)| *at <= s).checked_sub(1).map_or(0.0, |n| hits[n].1);
    let point = |s: f64, was_db: f64, by: f64| AutoPoint::new(s, (was_db + by).clamp(GAIN_LINE_RANGE.0, GAIN_LINE_RANGE.1));
    let in_ramp =
        |s: f64| hits.iter().zip(&ramps).any(|((at, _), ramp)| s > at - ramp - GAIN_POINT_GAP && s < at + GAIN_POINT_GAP);
    let mut points: Vec<AutoPoint> =
        (was.points().iter().filter(|p| !in_ramp(p.t))).map(|p| AutoPoint { v: point(p.t, p.v, by(p.t)).v, ..*p }).collect();
    for (n, ((at, db), ramp)) in hits.iter().zip(&ramps).enumerate() {
        let before = n.checked_sub(1).map_or(0.0, |n| hits[n].1);
        points.push(point(at - ramp, was.db_at(at - ramp), before));
        points.push(point(*at, was.db_at(*at), *db));
    }
    points.sort_by(|a, b| a.t.total_cmp(&b.t));
    GainLine(points).tidy()
}

/// The beat of the first of the chosen notes.
fn first_note(project: &Project, notes: &BTreeMap<ItemId, BTreeSet<usize>>, tempo: &TempoMap) -> Option<f64> {
    let beats = notes.iter().filter_map(|(id, chosen)| {
        let item = project.item(*id)?.item;
        let midi = item.midi()?;
        let first = chosen.iter().filter_map(|n| midi.clip.notes.get(*n)).map(|n| n.at).min()?;
        Some(midi.origin_beat(item.start, tempo) + first as f64 / PPQ as f64)
    });
    beats.min_by(f64::total_cmp)
}

/// `item` with the groove on its `chosen` notes, each in the place it had in the clip.
fn moved_notes(item: &Item, chosen: &BTreeSet<usize>, groove: &Groove, tempo: &TempoMap, from: u32, by: Strength) -> Vec<Note> {
    let Some(midi) = item.midi() else { return Vec::new() };
    let (first, end) = midi.window(item.start, item.end(), tempo);
    let origin = midi.origin_beat(item.start, tempo);
    let was = &midi.clip.notes;
    let mut now = was.clone();
    // Notes outside the item are not heard and stay as they are.
    let places: Vec<usize> = chosen
        .iter()
        .copied()
        .filter(|n| was.get(*n).is_some_and(|n| moody_model::Midi::starts_in(n.at, (first, end))))
        .collect();
    let hits: Vec<Hit> =
        places.iter().map(|n| Hit { beat: origin + was[*n].at as f64 / PPQ as f64, vel: was[*n].vel as f64 }).collect();
    let moves = groove.moves(&hits, tempo, from, by.timing);
    // The hardest note of each key on each line, with its accent: a flam's grace goes along with it.
    let mut strokes: BTreeMap<(u8, u8), BTreeMap<i64, (f64, f64)>> = BTreeMap::new();
    let on = |h: &Hit| groove.place(tempo, from, h.beat).0.map(|l| (l * PPQ as f64).round() as i64);
    for ((n, h), (_, accent)) in places.iter().zip(&hits).zip(&moves) {
        let (Some(line), Some(accent)) = (on(h), accent) else { continue };
        let stroke = strokes.entry((was[*n].pitch, was[*n].ch)).or_default().entry(line).or_insert((h.vel, *accent));
        stroke.0 = stroke.0.max(h.vel);
    }
    for ((n, h), (beat, _)) in places.iter().zip(&hits).zip(&moves) {
        let note = &mut now[*n];
        let by_ticks = ((beat - h.beat) * PPQ as f64).round() as i64;
        // Inside the item still: a note that starts before it is not heard.
        note.at = (note.at + by_ticks).clamp(first.ceil() as i64, (end.ceil() as i64 - 1).max(first.ceil() as i64));
        let key = strokes.get(&(note.pitch, note.ch));
        let stroke = key.and_then(|k| on(h).and_then(|l| k.get(&l)));
        if let (Some(key), Some((vel, accent))) = (key, stroke) {
            // Round the key's own level: a hat stays under the snare.
            let usual = mean(key.values().map(|(v, _)| *v)).unwrap_or(*vel);
            note.vel = (note.vel as f64 + by.accents * (usual + accent - vel)).round().clamp(1.0, 127.0) as u8;
        }
    }
    // A key let go before it was struck again still is.
    let mut last: HashMap<(u8, u8), usize> = HashMap::new();
    for n in 0..was.len() {
        if let Some(before) = last.insert((was[n].pitch, was[n].ch), n)
            && was[before].end() <= was[n].at
            && now[before].end() > now[n].at
        {
            now[before].len = (now[n].at - now[before].at).max(1);
        }
    }
    now
}

/// `item` with the groove on its `chosen` notes, and their places now.
fn with_notes(
    item: &Item,
    chosen: &BTreeSet<usize>,
    groove: &Groove,
    tempo: &TempoMap,
    from: u32,
    by: Strength,
) -> (Item, Vec<usize>) {
    let mut after = item.clone();
    let now = moved_notes(item, chosen, groove, tempo, from, by);
    let left: Vec<Note> = chosen.iter().filter_map(|n| now.get(*n).copied()).collect();
    let mut places = Vec::new();
    if let Content::Midi(midi) = &mut after.content {
        if midi.clip.notes != now {
            let clip = midi.clip_mut();
            clip.notes = now;
            clip.sort();
        }
        for note in &left {
            places.extend(midi.clip.notes.iter().enumerate().position(|(i, n)| n == note && !places.contains(&i)));
        }
    }
    (after, places)
}
