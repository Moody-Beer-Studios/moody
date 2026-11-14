//! What a track plays of its MIDI (C-7): the one definition of it, which the engine's
//! plan, *Flatten comp*, the window's comp row and the export all read
//! (`Track::played_midi`).
//!
//! Without takes, or while a lane is auditioned, every item plays as it stands alone: a
//! note belongs to the item it starts in and is cut at its end (`Midi::heard`).
//!
//! With takes the comp decides, and a boundary is where it differs from audio, which
//! crossfades there:
//! - a note of the outgoing take that still sounds ends at the boundary;
//! - the boundary's crossfade length is its **pickup window**: a note of the incoming take
//!   that starts within it before the boundary is played, from the boundary (a downbeat
//!   played a little early is not lost to a boundary on the grid), and a note of the
//!   outgoing take that starts within it is not played when a take takes over there (it
//!   would be a blip before the same downbeat);
//! - controllers, pitch bend, pressure and the program are chased into the incoming
//!   take's own state wherever the lane that plays changes: what the incoming take last
//!   set before the boundary is sent there; what it never set goes back to rest when it
//!   is one of those MIDI's "reset all controllers" resets (bend, pressure, modulation,
//!   expression, the pedals), and is left alone otherwise (volume, pan, a filter, the
//!   program: nothing says what they should be);
//! - a sustain or sostenuto pedal that is down on both sides is lifted and pressed again
//!   at the boundary, so that the outgoing take's notes end there rather than ring on
//!   under the incoming take's pedal.
//!
//! With takes everything is played on the composition's ticks (`PPQ` to the quarter,
//! counted from beat 0), each event on the tick nearest to it: at most half a tick from
//! where its own item has it (a quarter of a millisecond at 120 bpm). That is what lets
//! *Flatten comp* write exactly what was heard into one item.

use crate::comp::Region;
use crate::{CompId, Control, ControlKind, ItemId, LaneId, Note, PPQ, TempoMap, Track};
use std::collections::BTreeMap;

/// A note as it is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayedNote {
    /// When it starts and ends, seconds.
    pub on: f64,
    pub off: f64,
    /// As its item has it: `vel` is what was written, `at` and `len` are in the item's ticks.
    pub note: Note,
    /// The velocity it is played with: the item's gain and its comp's level worked in.
    pub vel: u8,
    pub item: ItemId,
    pub lane: LaneId,
    /// Its place among `Played::pieces`.
    pub piece: usize,
    /// Where it starts in its take, seconds: before `on` when a boundary picked it up.
    pub from: f64,
    /// Whether a boundary or the end of its item ended it before its own end.
    pub cut: bool,
}

/// A controller event as it is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayedControl {
    pub at: f64,
    pub control: Control,
    pub item: ItemId,
    pub piece: usize,
    /// Sent by the chase at a boundary (or at the start of a range), not by the item.
    pub chased: bool,
}

/// A stretch of one item that plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayedPiece {
    pub item: ItemId,
    pub lane: LaneId,
    pub start: f64,
    pub end: f64,
    /// The item's own gain, and the comp whose level is laid over it.
    pub gain_db: f64,
    pub comp: Option<CompId>,
}

/// What a track plays of its MIDI: notes by start, controller events by time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Played {
    pub notes: Vec<PlayedNote>,
    pub controls: Vec<PlayedControl>,
    pub pieces: Vec<PlayedPiece>,
}

/// The velocity `vel` is played with at `gain_db`: scaled, 1 to 127.
pub fn velocity(vel: u8, gain_db: f64) -> u8 {
    let gain = if gain_db == f64::NEG_INFINITY { 0.0 } else { 10f64.powf(gain_db / 20.0) as f32 };
    ((vel as f32 * gain).round() as i32).clamp(1, 127) as u8
}

/// What a controller event sets, the bank of a program aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
    Cc(u8),
    Bend,
    Pressure,
    Program,
}

fn slot(kind: ControlKind) -> Slot {
    match kind {
        ControlKind::Cc(n) => Slot::Cc(n),
        ControlKind::PitchBend => Slot::Bend,
        ControlKind::Pressure => Slot::Pressure,
        ControlKind::Program { .. } => Slot::Program,
    }
}

/// Where a controller rests, for those MIDI's "reset all controllers" puts back.
fn rest(slot: Slot) -> Option<(ControlKind, u16)> {
    match slot {
        Slot::Cc(1) => Some((ControlKind::Cc(1), 0)),
        Slot::Cc(11) => Some((ControlKind::Cc(11), 127)),
        Slot::Cc(n @ 64..=69) => Some((ControlKind::Cc(n), 0)),
        Slot::Bend => Some((ControlKind::PitchBend, 8192)),
        Slot::Pressure => Some((ControlKind::Pressure, 0)),
        _ => None,
    }
}

/// The pedals that hold notes: sustain and sostenuto.
fn holds(slot: Slot) -> bool {
    matches!(slot, Slot::Cc(64) | Slot::Cc(66))
}

type State = BTreeMap<(u8, Slot), (ControlKind, u16)>;

/// A tick far beyond any song, for a region that runs on for ever.
const FAR: i64 = i64::MAX / 4;

/// The composition's tick nearest to `secs`.
fn tick_of(tempo: &TempoMap, secs: f64) -> i64 {
    if secs == f64::INFINITY {
        FAR
    } else if secs == f64::NEG_INFINITY {
        -FAR
    } else {
        (tempo.beat_at(secs) * PPQ as f64).round() as i64
    }
}

fn secs_of(tempo: &TempoMap, tick: i64) -> f64 {
    tempo.secs_at(tick as f64 / PPQ as f64)
}

/// A piece while it is worked out, in the composition's ticks.
struct Raw {
    item: ItemId,
    lane: LaneId,
    start: i64,
    end: i64,
    gain_db: f64,
    comp: Option<CompId>,
    notes: Vec<RawNote>,
    controls: Vec<(i64, Control)>,
    /// What the item set last before the piece begins.
    before: State,
}

struct RawNote {
    on: i64,
    off: i64,
    note: Note,
    from: f64,
    cut: bool,
    picked: bool,
}

impl Track {
    /// What the track plays of its MIDI, as the engine plays it: what the comp picks,
    /// leaving out muted lanes and muted items; with `audition` one of its lanes, that
    /// lane alone and whole. See the module for what happens at comp boundaries.
    pub fn played_midi(&self, audition: Option<LaneId>, tempo: &TempoMap) -> Played {
        match audition.and_then(|a| self.lane(a)) {
            Some(lane) => self.whole(lane.id, tempo),
            None if !self.has_takes() => match self.lanes[0].mute {
                true => Played::default(),
                false => self.whole(self.lanes[0].id, tempo),
            },
            None => self.comped(tempo),
        }
    }

    /// As `played_midi`, with nothing played from `from` to `until` (to the end when
    /// `None`): the track is being recorded over. A note that sounds at `from` ends there,
    /// and what the controllers were set to meanwhile is sent at `until`.
    pub fn played_midi_silent(&self, audition: Option<LaneId>, from: f64, until: Option<f64>, tempo: &TempoMap) -> Played {
        let mut played = self.played_midi(audition, tempo);
        let end = until.unwrap_or(f64::INFINITY);
        played.notes.retain(|n| n.on < from || n.on >= end);
        for note in played.notes.iter_mut().filter(|n| n.on < from && n.off > from) {
            (note.off, note.cut) = (from, true);
        }
        let mut last: BTreeMap<(u8, Slot), PlayedControl> = BTreeMap::new();
        played.controls.retain(|c| {
            let silent = c.at >= from && c.at < end;
            if silent {
                last.insert((c.control.ch, slot(c.control.kind)), *c);
            }
            !silent
        });
        if until.is_some() {
            let at = played.controls.partition_point(|c| c.at < end);
            let chased = last.into_values().map(|c| PlayedControl { at: end, chased: true, ..c });
            played.controls.splice(at..at, chased);
        }
        played
    }

    /// One lane, each of its items as it plays alone.
    fn whole(&self, lane: LaneId, tempo: &TempoMap) -> Played {
        let mut out = Played::default();
        let Some(found) = self.lane(lane) else { return out };
        for item in found.items.iter().filter(|i| !i.mute) {
            let Some(midi) = item.midi() else { continue };
            let comp = self.comp_with(item.id);
            let gain = item.gain_db + comp.map_or(0.0, |c| c.gain_db);
            let piece = out.pieces.len();
            out.pieces.push(PlayedPiece {
                item: item.id,
                lane,
                start: item.start,
                end: item.end(),
                gain_db: item.gain_db,
                comp: comp.map(|c| c.id),
            });
            for (on, off, note) in midi.heard(item.start, item.end(), tempo) {
                let cut = (note.end() as f64) > midi.tick_at(item.start, item.end(), tempo) + 1e-6;
                let vel = velocity(note.vel, gain);
                out.notes.push(PlayedNote { on, off, note, vel, item: item.id, lane, piece, from: on, cut });
            }
            for (at, control) in midi.heard_controls(item.start, item.end(), tempo) {
                out.controls.push(PlayedControl { at, control, item: item.id, piece, chased: false });
            }
        }
        out.notes.sort_by(|a, b| a.on.total_cmp(&b.on));
        out.controls.sort_by(|a, b| a.at.total_cmp(&b.at));
        out
    }

    /// What the comp plays (see the module).
    fn comped(&self, tempo: &TempoMap) -> Played {
        let main = self.lanes[0].id;
        let plays = |lane: LaneId| self.lane(lane).is_some_and(|l| !l.mute);
        let regions: Vec<Region> = self.regions().into_iter().flat_map(|r| self.within_comps(r)).collect();
        let tick = |secs: f64| tick_of(tempo, secs);
        let mut raws: Vec<Raw> = Vec::new();
        for (n, region) in regions.iter().enumerate().filter(|(_, r)| plays(r.lane)) {
            let lane = self.lane(region.lane).expect("it plays");
            let (rs, re) = (tick(region.start), tick(region.end));
            // Whether a take takes over where this region ends: another lane that plays
            // and has an item there.
            let next = regions.get(n + 1).filter(|next| next.lane != region.lane && plays(next.lane));
            let taken_over = next.is_some_and(|next| {
                let items = &self.lane(next.lane).expect("it plays").items;
                items.iter().any(|i| !i.mute && i.is_midi() && tick(i.start) <= re && tick(i.end()) > re)
            });
            for item in lane.items.iter().filter(|i| !i.mute) {
                let Some(midi) = item.midi() else { continue };
                let (is, ie) = (tick(item.start), tick(item.end()));
                let (start, end) = (is.max(rs), ie.min(re));
                if end <= start {
                    continue;
                }
                // The boundary cuts into the item: its window reaches back from there.
                let pick_from = match region.fade_in.filter(|_| rs > is) {
                    Some(fade) => tick(region.start - fade.len.max(0.0)).max(is),
                    None => start,
                };
                let drop_from = match region.fade_out.filter(|_| re < ie && taken_over) {
                    Some(fade) => tick(region.end - fade.len.max(0.0)).max(start),
                    None => end,
                };
                let window_ticks = (start - pick_from).max(1);
                let window = midi.window(item.start, item.end(), tempo);
                let origin = midi.origin_beat(item.start, tempo);
                let global = |t: i64| ((origin * PPQ as f64) + t as f64).round() as i64;
                let mut notes: Vec<RawNote> = Vec::new();
                for note in midi.clip.notes.iter().filter(|n| crate::Midi::starts_in(n.at, window)) {
                    let (at, own_end) = (global(note.at), global(note.end()));
                    // Where the item itself begins there is no window: only rounding.
                    let at = if rs > is { at } else { at.max(start) };
                    if at >= drop_from || at < pick_from {
                        continue;
                    }
                    let picked = at < start;
                    let on = at.max(start);
                    let mut off = own_end.min(end);
                    if off <= on {
                        // Picked up after it ended: it keeps its length, the window's at most.
                        off = (on + note.len.min(window_ticks).max(1)).min(end);
                    }
                    if off > on {
                        let from = tempo.secs_at(origin + note.at as f64 / PPQ as f64);
                        notes.push(RawNote { on, off, note: *note, from, cut: own_end > end, picked });
                    }
                }
                tidy_picked(&mut notes);
                let mut before = State::new();
                let mut controls = Vec::new();
                for c in midi.clip.controls.iter().filter(|c| crate::Midi::starts_in(c.at, window)) {
                    let at = global(c.at);
                    let at = if rs > is { at } else { at.max(start) };
                    if at < start {
                        before.insert((c.ch, slot(c.kind)), (c.kind, c.value));
                    } else if at < end {
                        controls.push((at, *c));
                    }
                }
                // What the main lane plays inside a comp goes through the comp, as its takes do.
                let through = self.comps.iter().find(|c| region.lane == main && c.start <= region.start && region.end <= c.end);
                let comp = self.comp_with(item.id).or(through);
                raws.push(Raw {
                    item: item.id,
                    lane: lane.id,
                    start,
                    end,
                    gain_db: item.gain_db,
                    comp: comp.map(|c| c.id),
                    notes,
                    controls,
                    before,
                });
            }
        }
        raws.sort_by_key(|r| r.start);
        self.chase(&mut raws);
        let mut out = Played::default();
        for (piece, raw) in raws.into_iter().enumerate() {
            let level = raw.comp.and_then(|id| self.find_comp(id)).map_or(0.0, |c| c.gain_db);
            let (item, lane) = (raw.item, raw.lane);
            out.pieces.push(PlayedPiece {
                item,
                lane,
                start: secs_of(tempo, raw.start),
                end: secs_of(tempo, raw.end),
                gain_db: raw.gain_db,
                comp: raw.comp,
            });
            out.notes.extend(raw.notes.into_iter().map(|n| PlayedNote {
                on: secs_of(tempo, n.on),
                off: secs_of(tempo, n.off),
                note: n.note,
                vel: velocity(n.note.vel, raw.gain_db + level),
                item,
                lane,
                piece,
                from: n.from,
                cut: n.cut,
            }));
            out.controls.extend(raw.controls.into_iter().map(|(at, control)| {
                let chased = control.at == CHASED;
                let control = Control { at: if chased { 0 } else { control.at }, ..control };
                PlayedControl { at: secs_of(tempo, at), control, item, piece, chased }
            }));
        }
        // The order a clip keeps them in, so that a flattened item plays them in the same.
        out.notes.sort_by(|a, b| {
            let (key, rest) = (|n: &PlayedNote| (n.note.pitch, n.note.ch), |n: &PlayedNote| (n.note.vel, n.note.off_vel));
            a.on.total_cmp(&b.on).then(key(a).cmp(&key(b))).then(a.off.total_cmp(&b.off)).then(rest(a).cmp(&rest(b)))
        });
        out.controls.sort_by(|a, b| {
            let key = |c: &PlayedControl| (c.control.ch, c.control.kind, c.control.value);
            a.at.total_cmp(&b.at).then(key(a).cmp(&key(b)))
        });
        out
    }

    /// Chases the controllers into each piece that begins on another lane than the one
    /// before it played (see the module): the events are put among the piece's own, at
    /// its start, marked by `CHASED` as their tick.
    fn chase(&self, raws: &mut [Raw]) {
        let mut state = State::new();
        let mut lane: Option<LaneId> = None;
        // Every event of the pieces so far, to bring the state up to where a piece begins.
        let mut pending: Vec<(i64, Control)> = Vec::new();
        for raw in raws.iter_mut() {
            pending.sort_by_key(|(at, c)| (*at, c.ch, c.kind, c.value));
            let due = pending.partition_point(|(at, _)| *at < raw.start);
            for (_, c) in pending.drain(..due) {
                state.insert((c.ch, slot(c.kind)), (c.kind, c.value));
            }
            if lane != Some(raw.lane) {
                let own = |key: &(u8, Slot)| raw.controls.iter().any(|(at, c)| *at == raw.start && (c.ch, slot(c.kind)) == *key);
                let mut sent: Vec<Control> = Vec::new();
                let mut send = |key: (u8, Slot), (kind, value): (ControlKind, u16)| {
                    sent.push(Control { at: CHASED, ch: key.0, kind, value });
                };
                for (key, now) in state.clone() {
                    let wanted = raw.before.get(&key).copied().or(rest(key.1)).unwrap_or(now);
                    if wanted != now {
                        if !own(&key) {
                            send(key, wanted);
                        }
                        state.insert(key, wanted);
                    } else if holds(key.1) && now.1 >= 64 && lane.is_some() {
                        // Down on both sides: lifted and pressed again, so what rang ends.
                        send(key, (now.0, 0));
                        send(key, now);
                    }
                }
                for (key, wanted) in &raw.before {
                    if !state.contains_key(key) && rest(key.1) != Some(*wanted) {
                        if !own(key) {
                            send(*key, *wanted);
                        }
                        state.insert(*key, *wanted);
                    }
                }
                raw.controls.extend(sent.into_iter().map(|c| (raw.start, c)));
            }
            lane = Some(raw.lane);
            pending.extend(raw.controls.iter().filter(|(_, c)| c.at != CHASED).copied());
        }
    }
}

/// The tick of an event the chase made, which no item has.
const CHASED: i64 = i64::MIN;

/// Notes a boundary picked up all start on it: of those on one key the last one played
/// is kept, and it ends where the next note on its key starts.
fn tidy_picked(notes: &mut Vec<RawNote>) {
    if !notes.iter().any(|n| n.picked) {
        return;
    }
    notes.sort_by_key(|n| (n.on, n.note.at));
    let key = |n: &RawNote| (n.note.ch, n.note.pitch);
    let mut keep = vec![true; notes.len()];
    for i in 0..notes.len() {
        if !notes[i].picked {
            continue;
        }
        if let Some(next) = (i + 1..notes.len()).find(|j| key(&notes[*j]) == key(&notes[i])) {
            if notes[next].on <= notes[i].on {
                keep[i] = false;
            } else if notes[next].on < notes[i].off {
                notes[i].off = notes[next].on;
            }
        }
    }
    let mut kept = keep.into_iter();
    notes.retain(|_| kept.next().unwrap_or(true));
}

impl Played {
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty() && self.controls.is_empty()
    }

    /// What is played from `from` to `to`, as a start at `from` plays it: the notes that
    /// start in the range, ended at `to` at the latest (one that began before is not
    /// heard), and the controller events in it, after the last value each controller had
    /// before `from`, sent at `from`.
    pub fn range(&self, from: f64, to: f64) -> Played {
        let mut out = Played { pieces: self.pieces.clone(), ..Default::default() };
        for note in self.notes.iter().filter(|n| n.on >= from && n.on < to) {
            out.notes.push(PlayedNote { off: note.off.min(to), cut: note.cut || note.off > to, ..*note });
        }
        let mut last: BTreeMap<(u8, Slot), PlayedControl> = BTreeMap::new();
        for c in self.controls.iter().filter(|c| c.at < from) {
            last.insert((c.control.ch, slot(c.control.kind)), *c);
        }
        out.controls.extend(last.into_values().map(|c| PlayedControl { at: from, chased: true, ..c }));
        out.controls.extend(self.controls.iter().filter(|c| c.at >= from && c.at < to).copied());
        out
    }

    /// The notes (on, off, the note with the velocity it is played at) and controller
    /// events in seconds, as `Clip::from_secs` takes them.
    #[allow(clippy::type_complexity)]
    pub fn in_secs(&self) -> (Vec<(f64, f64, Note)>, Vec<(f64, Control)>) {
        let notes = self.notes.iter().map(|n| (n.on, n.off, Note { vel: n.vel, ..n.note })).collect();
        (notes, self.controls.iter().map(|c| (c.at, c.control)).collect())
    }
}
