//! An audio item's notes as a MIDI item (the design page's `#tomidi`). What plays one note at
//! a time gives the notes the Pitch view shows (`moody_analysis::item_notes`), with the cuts
//! and corrections made there; chords give those the network heard (`moody_analysis::Played`).
//! Both are placed where they are heard: through the item's trim, stretch, reverse and
//! transpose. The MIDI item goes on a new track under the audio's, which stays as it was; one
//! undo step.
//!
//! The frontend finds the pitch and the notes (`Session::set_pitch`, `set_played`); until they
//! are in, the action refuses.

use crate::Error;
use crate::actions::{ActionDef, TIMELINE, edit};
use crate::args::{Args, Param};
use crate::session::{Placed, Session, Txn};
use moody_analysis::{Analysis, Keep, Played, SHORTEST, Sung, curve, heard_centre, item_notes, midi_of, plays_several};
use moody_dsp::loudness::lufs;
use moody_model::{Clip, Control, ControlKind, Item, ItemId, MidiIn, Note, Op, SourceId, Track, TrackId, TrackSlot};
use std::collections::HashMap;
use std::sync::Arc;

/// The velocity of every note when they are all to be as loud.
const EVEN: u8 = 96;
/// The velocity of an item's loudest note, and of one `QUIET_DB` under it, the least there is.
const LOUDEST: f64 = 120.0;
const SOFTEST: f64 = 20.0;
const QUIET_DB: f64 = 30.0;
/// How much louder one velocity more is.
pub(crate) const DB_PER_VELOCITY: f64 = QUIET_DB / (LOUDEST - SOFTEST);
/// A note among others is as loud as the sound is in its first moments, seconds: later, what is
/// heard is the notes after it.
const STRUCK: f64 = 0.25;
/// A note's level is the loudest mean of this many steps of 10 ms.
const LEVEL_STEPS: usize = 5;
/// Digital silence, dB: a number to take from another.
const SILENT_DB: f64 = -200.0;
/// The bend range the pitch bend is written for, semitones: what instruments start with.
const BEND_RANGE: f64 = 2.0;
const BEND_CENTRE: f64 = 8192.0;
/// A bend is written once it is this far from the last one, semitones.
const BEND_STEP: f64 = 0.03;

const PARAMS: &[Param] = &[
    Param::text("items", "Audio items by their ids, by commas; empty is the selected ones", Some("")),
    Param::text(
        "plays",
        "\"one\" note at a time (a voice, a lead, a bass), \"several\" at once (chords, picking), or \"auto\" for what fits",
        Some("auto"),
    ),
    Param::text("keep", "Of several at once: \"fewer\" (the surest), \"normal\" or \"more\" (faint ones too)", Some("normal")),
    Param::flag("bends", "Of one at a time: scoops, slides and vibrato as pitch bend, 2 semitones either way", Some(false)),
    Param::flag("even", "Every note equally strong, velocity 96, instead of as loud as it was played", Some(false)),
    Param::text("colour", "The new track's colour as #rrggbb; empty is the audio track's own", Some("")),
];

pub(crate) const ALSO: &[(&str, &str)] =
    &[("item.make_notes_midi", "audio to midi, convert, melody, chords, transcribe, hum, sing to midi, notes to midi")];

pub(crate) fn actions() -> Vec<ActionDef> {
    vec![edit("item.make_notes_midi", "Make a MIDI item of the notes heard", TIMELINE, PARAMS, has_items, make)]
}

fn has_items(s: &Session) -> bool {
    !s.view().selection.items.is_empty()
}

/// How the notes are to be found and written.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asked {
    pub several: bool,
    pub keep: Keep,
    pub bends: bool,
    pub even: bool,
}

/// The notes of an item, in seconds of the timeline.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    /// Where each starts and ends, and the note itself (its ticks are not set).
    pub notes: Vec<(f64, f64, Note)>,
    /// Of several at once: those heard too faintly to be kept, with their pitches.
    pub left_out: Vec<(f64, f64, u8)>,
    /// Of one at a time: the pitch heard under each note, a MIDI pitch with cents.
    pub lines: Vec<Vec<(f64, f64)>>,
    pub bends: Vec<(f64, Control)>,
}

/// What is known of the sources.
#[derive(Clone, Copy)]
struct Known<'a> {
    analysis: &'a HashMap<SourceId, Arc<Analysis>>,
    sung: &'a HashMap<SourceId, Arc<Sung>>,
    played: &'a HashMap<SourceId, Arc<Played>>,
}

impl Session {
    /// The notes of an audio item as `asked`; none while they are not found yet.
    pub fn notes_heard(&self, item: &Item, asked: Asked) -> Option<Heard> {
        self.known().heard(item, asked)
    }

    /// Whether audio items play several notes at once; none until the notes of all are found.
    pub fn several_at_once(&self, items: &[&Item]) -> Option<bool> {
        self.known().several(items)
    }

    fn known(&self) -> Known<'_> {
        Known { analysis: self.analyses(), sung: self.all_sung(), played: self.all_played() }
    }
}

/// The stretch of its source an item plays, seconds, in order.
fn span(item: &Item) -> Option<(f64, f64)> {
    let (a, b) = (item.source_at(item.start)?, item.source_at(item.end())?);
    Some((a.min(b), a.max(b)))
}

/// The part of the source from `from` to `to` that is heard in the item: from and to in the
/// source, then on the timeline. None when hardly any of it is.
fn placed(item: &Item, from: f64, to: f64) -> Option<([f64; 2], [f64; 2])> {
    let (lo, hi) = span(item)?;
    let (from, to) = (from.max(lo), to.min(hi));
    // The very edges can fall outside by a rounding.
    let at = |s: f64| {
        let first = (s - lo < hi - s) != item.reversed;
        item.time_of_source(s).unwrap_or(if first { item.start } else { item.end() })
    };
    let (a, b) = (at(from), at(to));
    let (on, off) = (a.min(b), a.max(b));
    (to > from && off - on >= SHORTEST - 1e-6).then_some(([from, to], [on, off]))
}

/// How far the item moves the pitch of what it plays there, semitones.
fn moved(item: &Item, source: [f64; 2], heard: [f64; 2]) -> f64 {
    if item.varispeed { 12.0 * ((source[1] - source[0]) / (heard[1] - heard[0])).log2() } else { item.transpose }
}

fn key(midi: f64) -> u8 {
    midi.round().clamp(0.0, 127.0) as u8
}

/// The level heard between two places of the source, dB: the loudest 50 ms, its gain line in it.
pub(crate) fn level(analysis: &Analysis, item: &Item, from: f64, to: f64) -> f64 {
    let step = analysis.levels.step as f64 / analysis.rate.max(1) as f64;
    let energies = &analysis.levels.energies;
    let first = ((from / step).floor().max(0.0) as usize).min(energies.len());
    let last = ((to / step).ceil().max(0.0) as usize).clamp(first, energies.len());
    let heard: Vec<f64> = (first..last)
        .map(|i| {
            let gain = item.gain_line.gain_at((i as f64 + 0.5) * step) as f64;
            energies[i] as f64 * gain * gain
        })
        .collect();
    let mean = |w: &[f64]| w.iter().sum::<f64>() / w.len() as f64;
    lufs(heard.windows(LEVEL_STEPS.min(heard.len()).max(1)).map(mean).fold(0.0, f64::max)).max(SILENT_DB)
}

/// Gives the notes the velocities of their levels: the loudest `LOUDEST`, the rest under it.
fn set_velocities(notes: &mut [(f64, f64, Note)], levels: &[f64], even: bool) {
    let loudest = levels.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    for ((_, _, note), level) in notes.iter_mut().zip(levels) {
        note.vel = if even { EVEN } else { velocity(*level, loudest).round() as u8 };
    }
}

/// The velocity of a level among levels of which `loudest` is the highest, dB.
pub(crate) fn velocity(level: f64, loudest: f64) -> f64 {
    (LOUDEST - (loudest - level) * (LOUDEST - SOFTEST) / QUIET_DB).clamp(SOFTEST, LOUDEST)
}

impl Known<'_> {
    fn several(self, items: &[&Item]) -> Option<bool> {
        let (mut one, mut two) = (0.0, 0.0);
        for item in items {
            let played = self.played.get(&item.source()?)?;
            let (from, to) = span(item)?;
            let part = played.sounding(from, to);
            (one, two) = (one + part.0, two + part.1);
        }
        Some(plays_several((one, two)))
    }

    fn heard(self, item: &Item, asked: Asked) -> Option<Heard> {
        let source = item.source()?;
        let analysis = self.analysis.get(&source)?;
        match asked.several {
            true => Some(several(self.played.get(&source)?, analysis, item, asked)),
            false => Some(one(self.sung.get(&source)?, analysis, item, asked)),
        }
    }
}

fn several(played: &Played, analysis: &Analysis, item: &Item, asked: Asked) -> Heard {
    let (mut heard, mut levels) = (Heard::default(), Vec::new());
    let kept = played.notes(asked.keep);
    for n in kept {
        let Some((source, at)) = placed(item, n.from, n.to) else { continue };
        heard.notes.push((at[0], at[1], Note::new(0, 1, key(n.pitch as f64 + moved(item, source, at)), EVEN)));
        levels.push(level(analysis, item, source[0], source[1].min(source[0] + STRUCK)));
    }
    set_velocities(&mut heard.notes, &levels, asked.even);
    let faint = |n: &&moody_analysis::PlayedNote| !kept.iter().any(|k| k.pitch == n.pitch && k.from < n.to && k.to > n.from);
    for n in played.notes(Keep::More).iter().filter(faint) {
        if let Some((source, at)) = placed(item, n.from, n.to) {
            heard.left_out.push((at[0], at[1], key(n.pitch as f64 + moved(item, source, at))));
        }
    }
    heard
}

fn one(sung: &Sung, analysis: &Analysis, item: &Item, asked: Asked) -> Heard {
    let (mut heard, mut levels) = (Heard::default(), Vec::new());
    let pitch = &sung.pitch;
    let shift = curve(sung, &item.pitch);
    for n in item_notes(sung, &item.pitch) {
        let Some((source, at)) = placed(item, n.from, n.to) else { continue };
        let moved = moved(item, source, at);
        let row = key(heard_centre(n.centre, &item.pitch.values_in(n.from, n.to)) + moved);
        heard.notes.push((at[0], at[1], Note::new(0, 1, row, EVEN)));
        levels.push(level(analysis, item, source[0], source[1]));
        let hop = pitch.hop_secs();
        let frames = (source[0] / hop).ceil() as usize..((source[1] / hop).ceil() as usize).min(pitch.track.len());
        let mut line: Vec<(f64, f64)> = frames
            .filter_map(|i| {
                let t = item.time_of_source(pitch.time(i))?;
                Some((t, midi_of(pitch.track.hz(i)?) + shift.values()[i] + moved))
            })
            .collect();
        line.sort_by(|a, b| a.0.total_cmp(&b.0));
        if asked.bends {
            heard.bends.extend(bends(&line, at[0], row));
        }
        heard.lines.push(line);
    }
    set_velocities(&mut heard.notes, &levels, asked.even);
    heard
}

/// The pitch bend that takes a note on `row` along `line`: from where the note starts, so that
/// it does not start where the one before it was bent to.
fn bends(line: &[(f64, f64)], on: f64, row: u8) -> Vec<(f64, Control)> {
    let bend = |at: f64, by: f64| {
        let value = (BEND_CENTRE + by / BEND_RANGE * BEND_CENTRE).round().clamp(0.0, 16_383.0) as u16;
        (at, Control { at: 0, ch: 0, kind: ControlKind::PitchBend, value })
    };
    let mut out: Vec<(f64, Control)> = Vec::new();
    let mut last = f64::INFINITY;
    for (t, midi) in line {
        let by = midi - row as f64;
        if (by - last).abs() > BEND_STEP {
            out.push(bend(if out.is_empty() { on } else { *t }, by));
            last = by;
        }
    }
    if out.is_empty() { vec![bend(on, 0.0)] } else { out }
}

/// The items the action works on, each track's in the order of time.
fn asked_items(t: &Txn, text: &str) -> Result<Vec<Placed>, Error> {
    let ids: Vec<ItemId> = (text.split(',').map(str::trim).filter(|id| !id.is_empty()))
        .map(|id| id.parse().map_err(|_| Error::Refused(format!("“{id}” is not an item's id"))))
        .collect::<Result<_, _>>()?;
    let items =
        if ids.is_empty() { t.selected_items() } else { t.items().into_iter().filter(|p| ids.contains(&p.item.id)).collect() };
    let audio: Vec<Placed> = items.into_iter().filter(|p| p.item.source().is_some()).collect();
    if audio.is_empty() {
        return Err(Error::Refused("select an audio item to take the notes of".into()));
    }
    Ok(audio)
}

fn item_name(t: &Txn, item: &Item) -> String {
    let file = item.source().and_then(|id| t.project().source(id)).map(|s| crate::drums::file_name(&s.path));
    item.name.clone().or(file).unwrap_or_else(|| "Audio".into())
}

fn make(t: &mut Txn, a: &Args) -> Result<(), Error> {
    let items = asked_items(t, a.text("items"))?;
    let known = Known { analysis: t.analysis, sung: t.sung, played: t.played };
    let not_found = || Error::Refused("the notes are not found yet: Notes to MIDI… listens for them".into());
    let several = match a.text("plays").trim() {
        "one" => false,
        "several" => true,
        "auto" | "" => known.several(&items.iter().map(|p| &p.item).collect::<Vec<_>>()).ok_or_else(not_found)?,
        other => return Err(Error::Refused(format!("“{other}” is not one, several or auto"))),
    };
    let keep = match a.text("keep").trim() {
        "fewer" => Keep::Fewer,
        "normal" | "" => Keep::Normal,
        "more" => Keep::More,
        other => return Err(Error::Refused(format!("“{other}” is not fewer, normal or more"))),
    };
    let colour = match a.text("colour").trim() {
        "" => None,
        text => Some(crate::actions::parse_colour(text).ok_or_else(|| Error::Refused(format!("“{text}” is not a colour")))?),
    };
    let asked = Asked { several, keep, bends: a.flag("bends"), even: a.flag("even") };
    let mut made: Vec<(TrackId, Vec<Item>)> = Vec::new();
    let mut count = 0;
    for p in &items {
        let heard = known.heard(&p.item, asked).ok_or_else(not_found)?;
        if heard.notes.is_empty() {
            continue;
        }
        count += heard.notes.len();
        let clip = Clip::from_secs(&heard.notes, &heard.bends, p.item.start, &t.project().props.tempo);
        let mut item = Item::new_midi(clip, p.item.start, p.item.len);
        item.name = Some(format!("{} notes", item_name(t, &p.item)));
        item.timebase = p.item.timebase;
        match made.iter_mut().find(|(track, _)| *track == p.track) {
            Some((_, items)) => items.push(item),
            None => made.push((p.track, vec![item])),
        }
    }
    if made.is_empty() {
        return Err(Error::Refused("no notes were found in it".into()));
    }
    let s = if count == 1 { "" } else { "s" };
    let (where_to, whose) = match made.as_slice() {
        [_] => ("a new track under it", "its instrument in its header"),
        _ => ("new tracks under theirs", "their instruments in their headers"),
    };
    let from =
        if items.len() == 1 { format!("“{}”", item_name(t, &items[0].item)) } else { format!("{} items", items.len()) };
    t.view.note = Some(format!("{count} note{s} from {from} on {where_to}: choose {whose}"));
    t.view.selection.items.clear();
    t.view.selection.tracks.clear();
    for (source, items) in made {
        let of = t.project().track(source).expect("its items were just found").props.clone();
        // One item gives the track its name; several are the track's.
        let name = match items.as_slice() {
            [one] => one.name.clone().unwrap_or_default(),
            _ => format!("{} notes", of.name),
        };
        let mut track = Track::new(name);
        track.props.midi_in = Some(MidiIn::default());
        track.props.colour = colour.or(of.colour);
        let id = track.id;
        let slot = t.project().slot_of(source).map(|slot| TrackSlot { index: slot.index + 1, ..slot });
        let slot = slot.unwrap_or_else(|| crate::actions::new_track_slot(t));
        t.apply(Op::InsertTrack { slot, track })?;
        t.view.selection.tracks.insert(id);
        for item in items {
            t.view.selection.items.insert(item.id);
            crate::takes::land(t, id, item)?;
        }
    }
    Ok(())
}
