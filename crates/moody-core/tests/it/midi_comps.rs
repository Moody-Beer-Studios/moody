//! Comping MIDI in the core (C-7): every take and comp action that works on audio takes
//! does the corresponding thing on MIDI takes, or says in words why not; and an edit
//! group of a MIDI track and an audio track (a trigger beside its mic) is comped as one.

use moody_core::{Recorded, RecordedMidi, Session, add_captures_with_midi, add_recordings_with_midi};
use moody_model::*;
use serde_json::{Value, json};

/// 120 bpm: a tick is this long, and a beat half a second.
const TICK: f64 = 0.5 / PPQ as f64;

struct Song {
    s: Session,
    track: TrackId,
}

/// Four quarter notes from beat 0, a semitone apart, from `pitch`.
fn phrase(pitch: u8) -> Clip {
    Clip::new((0..8).map(|i| Note::new(i * PPQ, PPQ, pitch + i as u8, 100)).collect(), Vec::new())
}

fn midi_take(track: TrackId, clip: &Clip, start: f64, len: f64) -> RecordedMidi {
    let secs = |tick: i64| start + tick as f64 * TICK;
    let notes = clip.notes.iter().map(|n| (secs(n.at), secs(n.end()), *n)).collect();
    let controls = clip.controls.iter().map(|c| (secs(c.at), *c)).collect();
    RecordedMidi { track, notes, controls, from: start, until: start + len }
}

impl Song {
    /// An instrument track with three takes from 0 to 4 s, their notes from C3, C4 and C5:
    /// the comp plays take 1 to 1 s, take 2 to 2 s and take 3 from there.
    fn new() -> Self {
        let mut s = Session::new(Project::new());
        s.run("track.add_instrument", json!({ "kind": "", "name": "Keys" })).unwrap();
        let track = *s.view().selection.tracks.iter().next().unwrap();
        let mut song = Self { s, track };
        for pitch in [48, 60, 72] {
            song.record(&phrase(pitch), 0.0, 4.0);
        }
        song.swipe(1, 0.0, 1.0);
        song.swipe(2, 1.0, 2.0);
        song
    }

    fn record(&mut self, clip: &Clip, start: f64, len: f64) -> ItemId {
        add_recordings_with_midi(&mut self.s, vec![], vec![midi_take(self.track, clip, start, len)], false).unwrap()[0]
    }

    fn track(&self) -> &Track {
        self.s.project().track(self.track).unwrap()
    }

    fn lane(&self, n: usize) -> String {
        self.track().lanes[n].id.to_string()
    }

    fn comp_id(&self) -> String {
        self.track().comps[0].id.to_string()
    }

    fn swipe(&mut self, take: usize, start: f64, end: f64) {
        self.s.run("comp.assign", json!({ "lane": self.lane(take), "start": start, "end": end })).unwrap();
    }

    /// The comp as (start, end, the lane's place).
    fn comp(&self) -> Vec<(f64, f64, usize)> {
        let t = self.track();
        t.comp.iter().map(|seg| (seg.start, seg.end, t.lanes.iter().position(|l| l.id == seg.lane).unwrap())).collect()
    }

    fn tempo(&self) -> TempoMap {
        self.s.project().compositions[0].props.tempo.clone()
    }

    /// What the track plays: (on, off, pitch, velocity), milliseconds rounded.
    fn played(&self) -> Vec<(i64, i64, u8, u8)> {
        played(self.track(), None, &self.tempo())
    }

    fn refused(&mut self, action: &str, args: Value) -> String {
        let before = self.s.project().clone();
        let e = self.s.run(action, args).unwrap_err().to_string();
        assert_eq!(*self.s.project(), before, "{action} changed nothing");
        e
    }

    /// Runs `action`, which is one undo step that brings back what was played.
    fn step(&mut self, action: &str, args: Value) {
        let (before, played) = (self.s.project().clone(), self.played());
        self.s.run(action, args).unwrap_or_else(|e| panic!("{action}: {e}"));
        let after = self.s.project().clone();
        assert!(self.s.undo(), "{action} is an undo step");
        assert_eq!(*self.s.project(), before, "{action} is one undo step");
        assert_eq!(self.played(), played);
        assert!(self.s.redo());
        assert_eq!(*self.s.project(), after);
    }
}

fn played(track: &Track, audition: Option<LaneId>, tempo: &TempoMap) -> Vec<(i64, i64, u8, u8)> {
    let ms = |t: f64| (t * 1e3).round() as i64;
    track.played_midi(audition, tempo).notes.iter().map(|n| (ms(n.on), ms(n.off), n.note.pitch, n.vel)).collect()
}

/// (on, off, pitch) of quarter notes on the beats `beats`, from `pitch` at beat 0.
fn quarters(pitch: u8, beats: std::ops::Range<i64>) -> Vec<(i64, i64, u8, u8)> {
    beats.map(|b| (b * 500, (b + 1) * 500, pitch + b as u8, 100)).collect()
}

fn all(parts: &[Vec<(i64, i64, u8, u8)>]) -> Vec<(i64, i64, u8, u8)> {
    parts.concat()
}

#[test]
fn recording_midi_over_midi_makes_takes_and_the_comp_plays_the_last() {
    let mut s = Session::new(Project::new());
    s.run("track.add_instrument", json!({ "kind": "", "name": "Keys" })).unwrap();
    let track = *s.view().selection.tracks.iter().next().unwrap();
    let mut song = Song { s, track };
    song.record(&phrase(48), 0.0, 4.0);
    assert!(!song.track().has_takes(), "the first is an ordinary item");
    song.record(&phrase(60), 0.0, 4.0);
    song.record(&phrase(72), 1.0, 2.0);
    let names: Vec<&str> = song.track().lanes.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Take 1", "Take 2", "Take 3", "Take 4"]);
    assert_eq!(song.comp(), [(0.0, 1.0, 2), (1.0, 3.0, 3), (3.0, 4.0, 2)]);
    assert_eq!(song.track().comps.len(), 1, "one comp of the three takes");
    // The third take's notes are counted from 1 s: its C on beat 2.
    assert_eq!(song.played(), all(&[quarters(60, 0..2), quarters(70, 2..6), quarters(60, 6..8)]));
    assert_eq!(song.s.undo_title(), Some("Record"));
}

#[test]
fn captured_passes_of_midi_become_takes_in_the_order_played() {
    let mut s = Session::new(Project::new());
    s.run("track.add_instrument", json!({ "kind": "", "name": "Keys" })).unwrap();
    let track = *s.view().selection.tracks.iter().next().unwrap();
    // Three times round a loop from 0 to 2 s, as the capture hands the passes out (the
    // engine's side of it is in its `midi_input` tests): the first pass's last note was
    // still held when the loop went round, and ends with its pass.
    let held = Clip::new(vec![Note::new(0, PPQ, 48, 100), Note::new(3 * PPQ, PPQ, 50, 100)], vec![]);
    let passes =
        vec![midi_take(track, &held, 0.0, 2.0), midi_take(track, &phrase(60), 0.0, 2.0), midi_take(track, &phrase(72), 0.0, 2.0)];
    add_captures_with_midi(&mut s, vec![], passes, false).unwrap();
    let song = Song { s, track };
    assert_eq!(song.s.undo_title(), Some("Capture"));
    assert_eq!(song.track().lanes.len(), 4, "a take each");
    assert_eq!(song.comp(), [(0.0, 2.0, 3)], "the comp plays the last one played");
    assert_eq!(song.played(), quarters(72, 0..4));
    let first = played(song.track(), Some(song.track().lanes[1].id), &song.tempo());
    assert_eq!(first, [(0, 500, 48, 100), (1500, 2000, 50, 100)], "the held note ends with its pass");
    let second = played(song.track(), Some(song.track().lanes[2].id), &song.tempo());
    assert_eq!(second, quarters(60, 0..4), "and is not played again at the start of the next");
}

#[test]
fn a_swipe_gives_a_range_to_a_midi_take_and_back_to_the_main_lane() {
    let mut song = Song::new();
    assert_eq!(song.comp(), [(0.0, 1.0, 1), (1.0, 2.0, 2), (2.0, 4.0, 3)]);
    assert_eq!(song.played(), all(&[quarters(48, 0..2), quarters(60, 2..4), quarters(72, 4..8)]));
    song.step("comp.assign", json!({ "lane": song.lane(1), "start": 1.5, "end": 3.0 }));
    assert_eq!(song.comp(), [(0.0, 1.0, 1), (1.0, 1.5, 2), (1.5, 3.0, 1), (3.0, 4.0, 3)]);
    assert_eq!(song.played(), all(&[quarters(48, 0..2), quarters(60, 2..3), quarters(48, 3..6), quarters(72, 6..8)]));
    // A swipe never reaches past the take's item, as on audio.
    song.s.run("comp.assign", json!({ "lane": song.lane(2), "start": 3.5, "end": 9.0 })).unwrap();
    assert_eq!(song.comp().last(), Some(&(3.5, 4.0, 2)));
    song.step("comp.assign", json!({ "lane": song.lane(0), "start": 0.0, "end": 1.0 }));
    assert_eq!(song.comp()[0], (1.0, 1.5, 2), "given back to the main lane, which has nothing there");
    assert!(song.played().iter().all(|n| n.0 >= 1000));
}

#[test]
fn a_boundary_moves_and_cuts_the_held_note_where_it_is_and_no_note_moves() {
    let mut song = Song::new();
    let notes = song.track().lanes[1].items[0].clone();
    song.step("comp.move_boundary", json!({ "track": song.track.to_string(), "at": 1.0, "to": 1.25 }));
    assert_eq!(song.comp(), [(0.0, 1.25, 1), (1.25, 2.0, 2), (2.0, 4.0, 3)]);
    assert_eq!(song.track().lanes[1].items[0], notes, "the take is as it was");
    // Take 1's third note is cut at the boundary; take 2's, begun before it, is not heard.
    assert_eq!(song.played(), all(&[quarters(48, 0..2), vec![(1000, 1250, 50, 100)], quarters(60, 3..4), quarters(72, 4..8)]));
    // It goes no further than the take that grows has an item, nor past the next boundary.
    song.s.run("comp.move_boundary", json!({ "track": song.track.to_string(), "at": 2.0, "to": 0.5 })).unwrap();
    assert!(song.comp()[1].1 > 1.25);
    assert_eq!(
        song.refused("comp.move_boundary", json!({ "track": song.track.to_string(), "at": 3.3, "to": 3.0 })),
        "there is no comp boundary at 3.300 s"
    );
}

#[test]
fn a_boundarys_crossfade_is_its_pickup_window_for_notes() {
    let mut song = Song::new();
    // Take 2's third note is played 10 ms early: 19 ticks.
    let early = Clip::new(vec![Note::new(2 * PPQ - 19, PPQ, 90, 100)], vec![]);
    let item = song.track().lanes[2].items[0].clone();
    let mut changed = item.clone();
    changed.content = Content::Midi(Midi::new(early));
    song.s.edit("Early", |t| t.apply(Op::SetItem(changed))).unwrap();
    assert_eq!(song.track().comp[1].fade, COMP_FADE, "20 ms as on audio");
    assert_eq!(song.played()[2], (1000, 1490, 90, 100), "picked up: played from the boundary to where it was let go");
    song.step("comp.set_fade", json!({ "track": song.track.to_string(), "at": 1.0, "len": 0.005 }));
    assert!(song.played().iter().all(|n| n.2 != 90), "5 ms do not reach it");
    assert_eq!(
        song.refused("comp.set_fade", json!({ "track": song.track.to_string(), "at": 1.0, "len": 11.0 })),
        "a crossfade is from 0 to 10 seconds long"
    );
}

#[test]
fn a_comps_level_is_heard_as_velocity_and_its_fades_are_refused_in_words() {
    let mut song = Song::new();
    song.step("comp.set_gain", json!({ "comp": song.comp_id(), "db": -6.0 }));
    assert_eq!(song.track().comps[0].gain_db, -6.0);
    assert!(song.played().iter().all(|n| n.3 == 50), "{:?}", song.played());
    for action in ["comp.set_fade_in", "comp.set_fade_out"] {
        let why = song.refused(action, json!({ "comp": song.comp_id(), "seconds": 0.5 }));
        assert_eq!(why, "a comp of MIDI takes has no fades: its notes' velocities say how loud they play");
    }
}

#[test]
fn trimming_and_moving_a_comp_trims_and_moves_its_midi_takes() {
    let mut song = Song::new();
    song.step("comp.trim", json!({ "comp": song.comp_id(), "edge": "start", "to": 0.5 }));
    let t = song.track();
    assert!(t.take_items().all(|i| i.start == 0.5 && i.end() == 4.0), "every take is cut back, its notes where they were");
    assert_eq!(song.comp()[0], (0.5, 1.0, 1));
    assert_eq!(song.played()[0], (500, 1000, 49, 100), "the first note is hidden behind the edge");
    song.step("comp.trim", json!({ "comp": song.comp_id(), "edge": "start", "to": 0.0 }));
    assert_eq!(song.played(), all(&[quarters(48, 0..2), quarters(60, 2..4), quarters(72, 4..8)]), "and comes back");
    song.step("comp.move", json!({ "comp": song.comp_id(), "seconds": 1.0 }));
    assert_eq!(song.comp(), [(1.0, 2.0, 1), (2.0, 3.0, 2), (3.0, 5.0, 3)], "the ranges ride along");
    let moved: Vec<_> = all(&[quarters(48, 0..2), quarters(60, 2..4), quarters(72, 4..8)])
        .iter()
        .map(|n| (n.0 + 1000, n.1 + 1000, n.2, n.3))
        .collect();
    assert_eq!(song.played(), moved);
}

#[test]
fn a_midi_take_moves_and_copies_among_the_lanes_and_to_the_main_lane() {
    let mut song = Song::new();
    let id = song.track().lanes[2].items[0].id;
    // In time on its own lane: the boundaries stay, the notes move under them.
    song.step("take.move_item", json!({ "item": id.to_string(), "lane": song.lane(2), "seconds": 0.5 }));
    assert_eq!(song.comp()[1], (1.0, 2.0, 2));
    assert_eq!(song.played()[2..4], [(1000, 1500, 61, 100), (1500, 2000, 62, 100)]);
    song.s.undo();
    // To a lane of its own.
    song.step("take.move_item", json!({ "item": id.to_string(), "lane": "new" }));
    assert_eq!(song.track().lanes.len(), 4, "its old lane, left empty, is gone");
    assert_eq!(song.comp(), [(0.0, 1.0, 1), (1.0, 2.0, 3), (2.0, 4.0, 2)]);
    assert_eq!(song.played(), all(&[quarters(48, 0..2), quarters(60, 2..4), quarters(72, 4..8)]), "heard as before");
    // A copy changes nothing that is heard.
    let before = song.played();
    song.step("take.copy_item", json!({ "item": id.to_string(), "lane": "new" }));
    assert_eq!(song.track().lanes.len(), 5);
    assert_eq!(song.played(), before);
    let copy = song.track().lanes[4].items[0].clone();
    assert_eq!(copy.midi().unwrap().clip, song.s.project().item(id).unwrap().item.midi().unwrap().clip);
    // To the main lane: an ordinary item, played where the comp leaves the main lane heard.
    song.step("take.move_item", json!({ "item": id.to_string(), "lane": song.lane(0) }));
    assert_eq!(song.track().lanes[0].items[0].id, id);
    assert!(song.track().comps.iter().all(|c| !c.items.contains(&id)));
}

#[test]
fn midi_takes_are_renamed_reordered_muted_removed_and_auditioned() {
    let mut song = Song::new();
    song.step("take.rename", json!({ "lane": song.lane(1), "name": "Verse" }));
    assert_eq!(song.track().lanes[1].name, "Verse");
    song.step("take.move", json!({ "lane": song.lane(1), "by": 2 }));
    assert_eq!(song.track().lanes[3].name, "Verse");
    assert_eq!(song.comp()[0], (0.0, 1.0, 3), "the comp names the lane, not its place");
    let whole = all(&[quarters(48, 0..2), quarters(60, 2..4), quarters(72, 4..8)]);
    assert_eq!(song.played(), whole);
    // Muted: its range is silent, and nothing is picked up or chased for it.
    song.step("take.toggle_mute", json!({ "lane": song.lane(1) }));
    assert_eq!(song.played(), all(&[quarters(48, 0..2), quarters(72, 4..8)]));
    song.s.undo();
    // Auditioned: the lane alone and whole, and no undo step.
    let lane = song.track().lanes[1].id;
    let steps = song.s.undo_title().map(String::from);
    song.s.run("take.audition", json!({ "lane": lane.to_string() })).unwrap();
    assert_eq!(song.s.view().audition, Some(lane));
    assert_eq!(song.s.undo_title().map(String::from), steps);
    assert_eq!(played(song.track(), song.s.view().audition, &song.tempo()), quarters(60, 0..8));
    song.s.run("take.audition", json!({ "lane": lane.to_string() })).unwrap();
    assert_eq!(song.s.view().audition, None);
    // Removed: the main lane, empty, plays there again.
    song.step("take.remove", json!({ "lane": lane.to_string() }));
    assert_eq!(song.track().lanes.len(), 3);
    assert_eq!(song.played(), all(&[quarters(48, 0..2), quarters(72, 4..8)]));
    song.s.view_mut().selection.tracks = [song.track].into();
    let shown = song.s.view().takes_shown.contains(&song.track);
    song.s.run("takes.toggle", Value::Null).unwrap();
    assert_eq!(song.s.view().takes_shown.contains(&song.track), !shown, "shown or hidden as audio takes are");
}

#[test]
fn flattening_a_midi_comp_leaves_one_item_that_plays_what_the_comp_played() {
    let mut song = Song::new();
    // Take 1 holds a note across the first boundary, with the pedal down.
    let item = song.track().lanes[1].items[0].clone();
    let mut held = item.clone();
    let pedal = Control { at: 10, ch: 0, kind: ControlKind::Cc(64), value: 127 };
    held.content = Content::Midi(Midi::new(Clip::new(vec![Note::new(PPQ, 3 * PPQ, 40, 100)], vec![pedal])));
    song.s.edit("Held", |t| t.apply(Op::SetItem(held))).unwrap();
    let before = song.played();
    assert_eq!(before[0], (500, 1000, 40, 100), "cut at the boundary");
    song.s.view_mut().selection.tracks = [song.track].into();
    song.step("comp.flatten", Value::Null);
    let t = song.track();
    assert!(!t.has_takes() && t.comp.is_empty() && t.comps.is_empty());
    assert_eq!(t.lanes[0].items.len(), 1, "one item");
    let flat = &t.lanes[0].items[0];
    assert_eq!((flat.start, flat.len, flat.name.as_deref()), (0.0, 4.0, None));
    assert_eq!(song.played(), before, "what plays is what played");
    let clip = &flat.midi().unwrap().clip;
    assert_eq!((clip.notes[0].at, clip.notes[0].len), (PPQ, PPQ), "the held note is written as it was heard");
    let lift = Control { at: 2 * PPQ, ch: 0, kind: ControlKind::Cc(64), value: 0 };
    assert_eq!(clip.controls, [pedal, lift], "and the pedal's release at the boundary is written with it");
}

#[test]
fn flattening_leaves_a_main_lane_item_that_plays_whole_as_it_is() {
    let mut song = Song::new();
    let main = song.track().lanes[0].id;
    let item = Item::new_midi(phrase(30), 6.0, 2.0);
    let id = item.id;
    song.s.edit("Add", |t| t.apply(Op::InsertItem { lane: main, item })).unwrap();
    let before = song.played();
    song.s.view_mut().selection.tracks = [song.track].into();
    song.s.run("comp.flatten", Value::Null).unwrap();
    let items = &song.track().lanes[0].items;
    assert_eq!(items.len(), 2);
    assert!(items.iter().any(|i| i.id == id), "it keeps its id");
    assert_eq!(song.played(), before);
}

/// A trigger track of MIDI and a mic track of audio, each with three takes from 0 to 4 s,
/// in one edit group.
struct Kit {
    s: Session,
    trigger: TrackId,
    mic: TrackId,
}

fn kit() -> Kit {
    let mut s = Session::new(Project::new());
    s.run("track.add_instrument", json!({ "kind": "", "name": "Trigger" })).unwrap();
    let trigger = *s.view().selection.tracks.iter().next().unwrap();
    s.run("track.add", json!({ "name": "Kick" })).unwrap();
    let mic = *s.view().selection.tracks.iter().next().unwrap();
    assert_ne!(trigger, mic);
    for (n, pitch) in [36u8, 38, 40].into_iter().enumerate() {
        let source = Source {
            id: SourceId::new(),
            path: format!("kick{n}.wav"),
            hash: format!("kick{n}"),
            rate: 48_000,
            channels: 1,
            frames: 480_000,
        };
        let audio = Recorded { track: mic, source, file_start: -1.0, from: 0.0, until: 4.0 };
        add_recordings_with_midi(&mut s, vec![audio], vec![midi_take(trigger, &phrase(pitch), 0.0, 4.0)], true).unwrap();
    }
    Kit { s, trigger, mic }
}

impl Kit {
    fn track(&self, id: TrackId) -> &Track {
        self.s.project().track(id).unwrap()
    }

    fn lane(&self, id: TrackId, n: usize) -> String {
        self.track(id).lanes[n].id.to_string()
    }

    /// The comp of a track as (start, end, the lane's place, the crossfade's length).
    fn comp(&self, id: TrackId) -> Vec<(f64, f64, usize, f64)> {
        let t = self.track(id);
        let place = |lane: LaneId| t.lanes.iter().position(|l| l.id == lane).unwrap();
        t.comp.iter().map(|seg| (seg.start, seg.end, place(seg.lane), seg.fade.len)).collect()
    }

    fn same(&self, why: &str) {
        assert_eq!(self.comp(self.trigger), self.comp(self.mic), "{why}");
        let spans = |id: TrackId| self.track(id).comps.iter().map(|c| (c.start, c.end)).collect::<Vec<_>>();
        assert_eq!(spans(self.trigger), spans(self.mic), "{why}");
        let mutes = |id: TrackId| self.track(id).lanes.iter().map(|l| l.mute).collect::<Vec<_>>();
        assert_eq!(mutes(self.trigger), mutes(self.mic), "{why}");
    }
}

#[test]
fn a_midi_track_grouped_with_an_audio_track_is_comped_with_it_to_the_same_boundaries() {
    let mut k = kit();
    assert_eq!(k.s.project().compositions[0].props.groups.len(), 1, "recorded together, they are a group");
    k.same("as recorded");
    // A swipe on the MIDI track's take comps the mic to the same take over the same range.
    k.s.run("comp.assign", json!({ "lane": k.lane(k.trigger, 1), "start": 0.0, "end": 1.0 })).unwrap();
    assert_eq!(k.comp(k.mic)[0], (0.0, 1.0, 1, 0.02));
    k.same("a swipe on the trigger");
    assert!(k.s.undo());
    k.same("one undo step");
    assert!(k.s.redo());
    // And one on the mic's take comps the trigger.
    k.s.run("comp.assign", json!({ "lane": k.lane(k.mic, 2), "start": 1.0, "end": 2.0 })).unwrap();
    assert_eq!(k.comp(k.trigger)[1], (1.0, 2.0, 2, 0.02));
    k.same("a swipe on the mic");
    k.s.run("comp.move_boundary", json!({ "track": k.trigger.to_string(), "at": 1.0, "to": 1.25 })).unwrap();
    assert_eq!(k.comp(k.mic)[0].1, 1.25);
    k.same("a boundary moved");
    // The crossfade set on one is the mic's crossfade and the trigger's pickup window.
    k.s.run("comp.set_fade", json!({ "track": k.mic.to_string(), "at": 1.25, "len": 0.05 })).unwrap();
    assert_eq!(k.comp(k.trigger)[1].3, 0.05);
    k.same("a crossfade set");
    k.s.run("take.toggle_mute", json!({ "lane": k.lane(k.trigger, 3) })).unwrap();
    k.same("a take muted");
    k.s.run("take.toggle_mute", json!({ "lane": k.lane(k.mic, 3) })).unwrap();
    let comp = |k: &Kit, id: TrackId| k.track(id).comps[0].id.to_string();
    k.s.run("comp.trim", json!({ "comp": comp(&k, k.trigger), "edge": "end", "to": 3.5 })).unwrap();
    assert!(k.track(k.mic).take_items().all(|i| i.end() == 3.5));
    k.same("a comp trimmed");
    k.s.run("comp.move", json!({ "comp": comp(&k, k.mic), "seconds": 0.5 })).unwrap();
    assert!(k.track(k.trigger).take_items().all(|i| i.start == 0.5));
    k.same("a comp moved");
    // The level is each track's own: the mics are balanced by it.
    k.s.run("comp.set_gain", json!({ "comp": comp(&k, k.trigger), "db": -3.0 })).unwrap();
    assert_eq!((k.track(k.trigger).comps[0].gain_db, k.track(k.mic).comps[0].gain_db), (-3.0, 0.0));
}

#[test]
fn a_comp_fade_in_a_mixed_group_fades_the_audio_and_passes_the_midi_over() {
    let mut k = kit();
    let comp = |k: &Kit, id: TrackId| k.track(id).comps[0].id.to_string();
    // Asked of either track: the mic's comp fades, the trigger's has no fades.
    k.s.run("comp.set_fade_in", json!({ "comp": comp(&k, k.mic), "seconds": 0.5 })).unwrap();
    assert_eq!((k.track(k.mic).comps[0].fade_in.len, k.track(k.trigger).comps[0].fade_in.len), (0.5, 0.0));
    k.s.run("comp.set_fade_out", json!({ "comp": comp(&k, k.trigger), "seconds": 0.25 })).unwrap();
    assert_eq!((k.track(k.mic).comps[0].fade_out.len, k.track(k.trigger).comps[0].fade_out.len), (0.25, 0.0));
    // Comp edits go on as one afterwards: the fades do not count as a difference.
    k.s.run("comp.assign", json!({ "lane": k.lane(k.trigger, 1), "start": 0.0, "end": 1.0 })).unwrap();
    k.same("a swipe after the fade");
    // A fade on the mic's take item passes its MIDI counterpart over too.
    let take = k.track(k.mic).lanes[1].items[0].id;
    k.s.view_mut().selection.items = [take].into();
    k.s.run("item.set_fade_in", json!({ "seconds": 0.1 })).unwrap();
    assert_eq!(k.track(k.mic).lanes[1].items[0].fade_in.len, 0.1);
    assert_eq!(k.track(k.trigger).lanes[1].items[0].fade_in.len, 0.0);
    // With the group suspended the MIDI comp alone still says why not.
    k.s.run("group.toggle_suspended", Value::Null).unwrap();
    let why = k.s.run("comp.set_fade_in", json!({ "comp": comp(&k, k.trigger), "seconds": 0.5 })).unwrap_err().to_string();
    assert_eq!(why, "a comp of MIDI takes has no fades: its notes' velocities say how loud they play");
}

#[test]
fn flattening_one_track_of_a_mixed_group_flattens_both() {
    let mut k = kit();
    k.s.run("comp.assign", json!({ "lane": k.lane(k.trigger, 1), "start": 0.0, "end": 1.0 })).unwrap();
    k.s.run("comp.assign", json!({ "lane": k.lane(k.mic, 2), "start": 1.0, "end": 2.0 })).unwrap();
    let tempo = k.s.project().compositions[0].props.tempo.clone();
    let before = played(k.track(k.trigger), None, &tempo);
    k.s.view_mut().selection.tracks = [k.trigger].into();
    k.s.run("comp.flatten", Value::Null).unwrap();
    assert!(!k.track(k.trigger).has_takes() && !k.track(k.mic).has_takes());
    assert_eq!(k.track(k.trigger).lanes[0].items.len(), 1, "the MIDI as one item");
    assert_eq!(k.track(k.mic).lanes[0].items.len(), 3, "the audio as the pieces that played");
    assert_eq!(played(k.track(k.trigger), None, &tempo), before);
    assert!(k.s.undo());
    assert!(k.track(k.trigger).has_takes() && k.track(k.mic).has_takes(), "one step");
}

#[test]
fn a_selected_midi_comp_is_split_muted_duplicated_and_deleted_with_all_its_takes() {
    let mut song = Song::new();
    let whole = song.played();
    let select = |song: &mut Song| {
        let comps = song.track().comps.iter().map(|c| c.id).collect();
        song.s.view_mut().selection = moody_core::Selection { comps, ..Default::default() };
    };
    select(&mut song);
    // Split: two comps, every take cut, and the note sounding at the cut ends on it.
    song.step("item.split_at", json!({ "seconds": 2.25 }));
    assert_eq!(song.track().comps.len(), 2);
    assert!(song.track().lanes[1..].iter().all(|l| l.items.len() == 2));
    let cut: Vec<_> = whole.iter().map(|n| if n.0 == 2000 { (2000, 2250, n.2, n.3) } else { *n }).collect();
    assert_eq!(song.played(), cut, "as in any split MIDI item");
    assert!(song.s.undo());
    select(&mut song);
    song.step("item.toggle_mute", Value::Null);
    assert!(song.track().take_items().all(|i| i.mute) && song.played().is_empty());
    assert!(song.s.undo());
    select(&mut song);
    song.step("item.duplicate", Value::Null);
    assert!(song.track().lanes[1..].iter().all(|l| l.items.len() == 2), "a copy of every take, after it");
    assert_eq!(song.played().len(), 2 * whole.len(), "the copy is comped as the comp was");
    assert!(song.s.undo());
    select(&mut song);
    song.step("item.delete", Value::Null);
    assert!(!song.track().has_takes() && song.played().is_empty(), "the takes and their lanes go");
}
