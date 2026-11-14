//! Comping MIDI as it is heard (C-7): a comp across MIDI takes rendered through the test
//! instrument. A note held into a boundary ends there, the incoming take's early note is
//! picked up, controllers are chased into the incoming take's state, no note is left
//! sounding, and *Flatten comp* leaves an item that renders to the same samples.

use crate::midi::{Heard, RATE, factory, frequency, hz, onset, synth_slot};
use moody_core::{RecordedMidi, Session, add_recordings_with_midi};
use moody_engine::{KernelCache, Media, Quality, Rack, compile_in, render};
use moody_model::*;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

/// 120 bpm: a tick is this long, and a beat half a second.
const TICK: f64 = 0.5 / PPQ as f64;

fn frame(secs: f64) -> usize {
    (secs * RATE as f64).round() as usize
}

fn cc(at: i64, n: u8, value: u16) -> Control {
    Control { at, ch: 0, kind: ControlKind::Cc(n), value }
}

fn bend(at: i64, value: u16) -> Control {
    Control { at, ch: 0, kind: ControlKind::PitchBend, value }
}

pub struct Takes {
    pub s: Session,
    pub track: TrackId,
    pub heard: Arc<Heard>,
}

impl Takes {
    /// An instrument track playing the test synth.
    pub fn new() -> Self {
        let mut s = Session::new(Project::new());
        s.run("track.add_instrument", json!({ "kind": "", "name": "Keys" })).unwrap();
        let track = *s.view().selection.tracks.iter().next().unwrap();
        let mut props = s.project().track(track).unwrap().props.clone();
        props.fx = vec![synth_slot()];
        s.edit("Synth", |t| t.apply(Op::SetTrack { id: track, props })).unwrap();
        let heard = Arc::new(Heard::default());
        heard.log.lock().unwrap().reserve(1 << 16);
        Self { s, track, heard }
    }

    /// Records `clip`, its ticks counted from `start`, as an item from `start`, `len`
    /// seconds long: the first on the main lane, each later one a take over it.
    pub fn record(&mut self, clip: &Clip, start: f64, len: f64) -> ItemId {
        let secs = |tick: i64| start + tick as f64 * TICK;
        let notes = clip.notes.iter().map(|n| (secs(n.at), secs(n.end()), *n)).collect();
        let controls = clip.controls.iter().map(|c| (secs(c.at), *c)).collect();
        let take = RecordedMidi { track: self.track, notes, controls, from: start, until: start + len };
        add_recordings_with_midi(&mut self.s, vec![], vec![take], false).unwrap()[0]
    }

    /// Three takes from 0 to 4 s, the comp playing the last.
    pub fn of(clips: [&Clip; 3]) -> Self {
        let mut takes = Self::new();
        for clip in clips {
            takes.record(clip, 0.0, 4.0);
        }
        takes
    }

    pub fn track(&self) -> &Track {
        self.s.project().track(self.track).unwrap()
    }

    /// Take lane `n`, from 1.
    pub fn lane(&self, n: usize) -> LaneId {
        self.track().lanes[n].id
    }

    pub fn run(&mut self, action: &str, args: Value) {
        self.s.run(action, args).unwrap_or_else(|e| panic!("{action}: {e}"));
    }

    pub fn swipe(&mut self, take: usize, start: f64, end: f64) {
        self.run("comp.assign", json!({ "lane": self.lane(take).to_string(), "start": start, "end": end }));
    }

    /// The left channel of `secs` of `project` from 0, and every message the instrument got.
    pub fn render_of(&self, project: &Project, secs: f64) -> (Vec<f32>, Vec<(u64, [u8; 3])>) {
        self.heard.log.lock().unwrap().clear();
        let mut rack = Rack::new(factory(self.heard.clone()));
        let composition = project.compositions[0].id;
        let mut kernels = KernelCache::default();
        let plan = compile_in(project, composition, &Media::new(), RATE as f64, Quality::Offline, &mut kernels, &mut rack);
        let out = render(Arc::new(plan), 0.0, secs);
        let log = self.heard.log.lock().unwrap().clone();
        assert_eq!(self.heard.sounding.load(Relaxed), 0, "no note is left sounding");
        no_hanging(&log);
        (out.iter().step_by(2).copied().collect(), log)
    }

    pub fn render(&self, secs: f64) -> (Vec<f32>, Vec<(u64, [u8; 3])>) {
        self.render_of(self.s.project(), secs)
    }

    /// The project with the track's comp flattened.
    pub fn flattened(&self) -> Project {
        let mut s = Session::new(self.s.project().clone());
        s.view_mut().selection.tracks = [self.track].into();
        s.run("comp.flatten", Value::Null).unwrap();
        s.project().clone()
    }
}

/// Every note-on that reached the instrument has its note-off, and no key is played
/// again while it sounds.
pub fn no_hanging(log: &[(u64, [u8; 3])]) {
    let mut sounding = [[false; 128]; 16];
    for (at, b) in log {
        let (ch, pitch) = ((b[0] & 15) as usize, (b[1] & 127) as usize);
        match b[0] & 0xf0 {
            0x90 if b[2] > 0 => {
                assert!(!sounding[ch][pitch], "key {pitch} played again at frame {at} while it sounds: {log:?}");
                sounding[ch][pitch] = true;
            }
            0x80 | 0x90 => sounding[ch][pitch] = false,
            _ => {}
        }
    }
    let left: Vec<usize> = (0..128).filter(|p| sounding.iter().any(|ch| ch[*p])).collect();
    assert!(left.is_empty(), "notes left sounding: {left:?}");
}

/// The messages at `frame`, in the order the instrument got them.
fn at(log: &[(u64, [u8; 3])], frame: usize) -> Vec<[u8; 3]> {
    log.iter().filter(|(f, _)| *f == frame as u64).map(|(_, b)| *b).collect()
}

fn note(at: i64, len: i64, pitch: u8) -> Note {
    Note::new(at, len, pitch, 100)
}

#[test]
fn a_note_held_into_a_boundary_ends_there_and_the_incoming_take_plays_from_it() {
    // Take 1 holds C for 3 beats; take 2 plays G on beat 2 and held E from beat 0.
    let a = Clip::new(vec![note(0, 3 * PPQ, 60)], vec![]);
    let b = Clip::new(vec![note(0, 4 * PPQ, 64), note(2 * PPQ, 2 * PPQ, 67)], vec![]);
    let mut t = Takes::of([&a, &b, &Clip::default()]);
    t.swipe(1, 0.0, 1.0);
    t.swipe(2, 1.0, 2.0);
    let (x, log) = t.render(3.0);
    assert_eq!(onset(&x, 0), Some(0));
    assert!((frequency(&x, frame(0.1), frame(0.9)) - hz(60)).abs() < 0.5, "take 1's C up to the boundary");
    assert!((frequency(&x, frame(1.1), frame(1.9)) - hz(67)).abs() < 0.5, "then take 2's G alone: its held E began before");
    assert_eq!(at(&log, frame(1.0)), [[0x80, 60, 64], [0x90, 67, 100]], "the C ends on the boundary, before the G begins");
    assert!(x[frame(2.0)..].iter().all(|s| *s == 0.0), "take 3, empty, from 2 s");
    assert_eq!(log.len(), 4, "{log:?}");
}

#[test]
fn a_note_played_just_before_a_boundary_is_picked_up_and_one_of_the_outgoing_take_there_is_not_played() {
    // 19 ticks are just under 10 ms, 58 ticks 30 ms.
    let a = Clip::new(vec![note(0, PPQ, 60), note(2 * PPQ - 10, PPQ, 62)], vec![]);
    let b = Clip::new(vec![note(2 * PPQ - 58, 40, 65), note(2 * PPQ - 19, PPQ, 67)], vec![]);
    let mut t = Takes::of([&a, &b, &Clip::default()]);
    t.swipe(1, 0.0, 1.0);
    t.swipe(2, 1.0, 2.0);
    let (x, log) = t.render(3.0);
    let ons: Vec<(u64, u8)> = log.iter().filter(|(_, b)| b[0] == 0x90).map(|(f, b)| (*f, b[1])).collect();
    assert_eq!(ons, [(0, 60), (frame(1.0) as u64, 67)], "the G, 10 ms early, from the boundary; the D, 5 ms before it, not");
    assert!((frequency(&x, frame(1.05), frame(1.45)) - hz(67)).abs() < 0.5);
    let off = log.iter().find(|(_, b)| *b == [0x80, 67, 64]).unwrap().0;
    assert_eq!(off, frame(1.0 + (PPQ - 19) as f64 * TICK) as u64, "it ends where it was let go");

    // The crossfade's length is the window: none picks nothing up, 50 ms the F too, for
    // as long as it was held.
    let boundary = json!({ "track": t.track.to_string(), "at": 1.0 });
    t.run("comp.set_fade", json!({ "track": t.track.to_string(), "at": 1.0, "len": 0.0 }));
    let (_, log) = t.render(3.0);
    let ons: Vec<(u64, u8)> = log.iter().filter(|(_, b)| b[0] == 0x90).map(|(f, b)| (*f, b[1])).collect();
    assert_eq!(ons, [(0, 60), (frame(1.0 - 10.0 * TICK) as u64, 62)], "no window: the outgoing D sounds to the boundary");
    let mut wide = boundary.clone();
    wide["len"] = json!(0.05);
    t.run("comp.set_fade", wide);
    let (_, log) = t.render(3.0);
    let b: Vec<(u64, [u8; 3])> = log.into_iter().filter(|(f, _)| *f >= frame(1.0) as u64).collect();
    assert_eq!(b[..2], [(frame(1.0) as u64, [0x90, 65, 100]), (frame(1.0) as u64, [0x90, 67, 100])]);
    assert_eq!(b[2], (frame(1.0 + 40.0 * TICK) as u64, [0x80, 65, 64]), "the F keeps its 40 ticks");
}

#[test]
fn controllers_are_chased_into_the_incoming_take_at_a_boundary() {
    // Take 1 presses the pedal, bends up, turns the filter and the modulation wheel.
    let a = Clip::new(vec![note(0, 3 * PPQ, 60)], vec![cc(PPQ, 64, 127), bend(PPQ, 12000), cc(PPQ, 74, 50), cc(PPQ, 1, 90)]);
    // Take 2 set its own bend before the boundary and nothing else.
    let b = Clip::new(vec![note(2 * PPQ, PPQ, 67)], vec![bend(0, 9000)]);
    let mut t = Takes::of([&a, &b, &Clip::default()]);
    t.swipe(1, 0.0, 1.0);
    t.swipe(2, 1.0, 2.0);
    let (_, log) = t.render(3.0);
    assert_eq!(
        at(&log, frame(1.0)),
        [[0x80, 60, 64], [0xb0, 1, 0], [0xb0, 64, 0], [0xe0, (9000 & 127) as u8, (9000 >> 7) as u8], [0x90, 67, 100]],
        "the note ends, the wheel and the pedal go back to rest, the bend to take 2's; the filter is left"
    );
    // Into take 3, which set nothing: the bend goes back to the centre.
    assert_eq!(at(&log, frame(2.0)), [[0xe0, 0, 64]]);
}

#[test]
fn a_pedal_down_on_both_sides_is_lifted_and_pressed_again_so_the_outgoing_notes_end() {
    let a = Clip::new(vec![note(0, 3 * PPQ, 60)], vec![cc(0, 64, 127)]);
    let b = Clip::new(vec![note(2 * PPQ, PPQ, 67)], vec![cc(10, 64, 127)]);
    let mut t = Takes::of([&a, &b, &Clip::default()]);
    t.swipe(1, 0.0, 1.0);
    t.swipe(2, 1.0, 2.0);
    let (_, log) = t.render(3.0);
    assert_eq!(at(&log, frame(1.0)), [[0x80, 60, 64], [0xb0, 64, 0], [0xb0, 64, 127], [0x90, 67, 100]]);
}

#[test]
fn a_program_with_its_bank_is_chased_into_the_incoming_take() {
    let program = |at: i64, bank: u16, value: u16| Control { at, ch: 0, kind: ControlKind::Program { bank: Some(bank) }, value };
    let a = Clip::new(vec![], vec![program(0, 1, 5)]);
    let b = Clip::new(vec![], vec![program(0, 130, 9)]);
    let mut t = Takes::of([&a, &b, &Clip::default()]);
    t.swipe(1, 0.0, 1.0);
    t.swipe(2, 1.0, 2.0);
    let (_, log) = t.render(3.0);
    assert_eq!(at(&log, 0), [[0xb0, 0, 0], [0xb0, 32, 1], [0xc0, 5, 0]]);
    assert_eq!(at(&log, frame(1.0)), [[0xb0, 0, 1], [0xb0, 32, 2], [0xc0, 9, 0]], "take 2's program, set before the boundary");
    assert_eq!(at(&log, frame(2.0)), [] as [[u8; 3]; 0], "take 3 has none: the program is left");
}

#[test]
fn a_comp_level_and_an_item_gain_are_heard_as_velocity_and_a_muted_take_is_silent() {
    let a = Clip::new(vec![note(0, PPQ, 60)], vec![]);
    let b = Clip::new(vec![note(2 * PPQ, PPQ, 67)], vec![]);
    let mut t = Takes::of([&a, &b, &Clip::default()]);
    t.swipe(1, 0.0, 1.0);
    t.swipe(2, 1.0, 2.0);
    let comp = t.track().comps[0].id;
    t.run("comp.set_gain", json!({ "comp": comp.to_string(), "db": -6.0 }));
    let (_, log) = t.render(3.0);
    let vel = (100.0 * moody_dsp::db_to_gain(-6.0)).round() as u8;
    assert_eq!(at(&log, 0), [[0x90, 60, vel]]);
    assert_eq!(at(&log, frame(1.0)), [[0x90, 67, vel]]);
    t.run("take.toggle_mute", json!({ "lane": t.lane(2).to_string() }));
    let (x, log) = t.render(3.0);
    assert_eq!(log.len(), 2, "take 1's note alone: {log:?}");
    assert!(x[frame(1.0)..].iter().all(|s| *s == 0.0));
}

/// The comp and what flattening it leaves render to the same samples, and the same
/// messages reach the instrument on the same frames.
fn flattens_to_the_same(t: &Takes, secs: f64, why: &str) {
    let (before, log) = t.render(secs);
    let flat = t.flattened();
    let (after, flat_log) = t.render_of(&flat, secs);
    assert_eq!(log, flat_log, "{why}: the instrument gets the same messages");
    assert!(before == after, "{why}: the same samples");
    assert!(!flat.track(t.track).unwrap().has_takes());
}

#[test]
fn a_flattened_comp_is_one_item_that_renders_sample_for_sample_as_the_comp_did() {
    // Takes that start off the grid and off each other's ticks, boundaries anywhere.
    let a = Clip::new(vec![note(0, 3 * PPQ, 60), note(3 * PPQ, PPQ, 62)], vec![cc(PPQ, 64, 127), bend(PPQ, 12000)]);
    let b = Clip::new(vec![note(10, PPQ, 64), note(2 * PPQ - 15, 2 * PPQ, 67)], vec![bend(0, 9000), cc(3 * PPQ, 64, 100)]);
    let c = Clip::new((0..16).map(|i| note(i * PPQ / 2, PPQ / 2, 72 + (i % 5) as u8)).collect(), vec![cc(5, 1, 40)]);
    let mut t = Takes::new();
    t.record(&a, 0.0, 4.0);
    t.record(&b, 0.01237, 3.9);
    t.record(&c, 0.3001, 3.5);
    t.swipe(1, 0.0, 0.98765);
    t.swipe(2, 0.98765, 2.2222);
    let (x, _) = t.render(5.0);
    assert!(x.iter().any(|s| *s != 0.0));
    flattens_to_the_same(&t, 5.0, "three takes");
    let flat = t.flattened();
    let items = &flat.track(t.track).unwrap().lanes[0].items;
    assert_eq!(items.len(), 1, "one item");
    assert!((items[0].start - 0.0).abs() < 1e-9 && (items[0].end() - 4.0).abs() < TICK);
    // The note the first boundary cut is cut in the clip, and the chase is written at it.
    let clip = &items[0].midi().unwrap().clip;
    let cut = clip.notes.iter().find(|n| n.pitch == 60).unwrap();
    assert_eq!((cut.at, cut.len), (0, (0.98765 / TICK).round() as i64));
    assert!(clip.controls.iter().any(|c| c.at == cut.len && c.kind == ControlKind::Cc(64) && c.value == 0), "{clip:?}");
}

#[test]
fn takes_with_gains_of_their_own_flatten_to_an_item_each_and_still_render_the_same() {
    let a = Clip::new(vec![note(0, 3 * PPQ, 60)], vec![]);
    let b = Clip::new(vec![note(2 * PPQ - 5, PPQ, 67)], vec![]);
    let mut t = Takes::of([&a, &b, &Clip::new(vec![note(4 * PPQ, PPQ, 72)], vec![])]);
    t.swipe(1, 0.0, 1.0);
    t.swipe(2, 1.0, 2.0);
    let first = t.track().lanes[1].items[0].id;
    t.s.view_mut().selection.items = [first].into();
    t.run("item.set_gain", json!({ "db": -9.0 }));
    let comp = t.track().comps[0].id;
    t.run("comp.set_gain", json!({ "comp": comp.to_string(), "db": 3.0 }));
    flattens_to_the_same(&t, 5.0, "a take 9 dB down in a comp 3 dB up");
    let flat = t.flattened();
    let items = &flat.track(t.track).unwrap().lanes[0].items;
    let gains: Vec<f64> = items.iter().map(|i| i.gain_db).collect();
    assert_eq!(gains, [-6.0, 3.0], "the gain stays on the items, the comp's level worked in");
}

/// A small generator, so that the run is the same every time.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn unit(&mut self) -> f64 {
        (self.next() % 1_000_000) as f64 / 1e6
    }
}

/// A take of up to `n` notes and some controller moves, by `rng`.
fn random_take(rng: &mut Rng, n: usize) -> Clip {
    let mut notes = Vec::new();
    for _ in 0..n {
        let at = rng.below(8 * PPQ as u64) as i64;
        let len = 20 + rng.below(2 * PPQ as u64) as i64;
        let note = Note::new(at, len, 48 + rng.below(30) as u8, 30 + rng.below(90) as u8);
        // A key cannot be played while it is held.
        if notes.iter().all(|n: &Note| n.pitch != note.pitch || n.end() <= note.at || note.end() <= n.at) {
            notes.push(note);
        }
    }
    let mut controls = Vec::new();
    for _ in 0..12 {
        let at = rng.below(8 * PPQ as u64) as i64;
        controls.push(match rng.below(5) {
            0 => cc(at, 64, if rng.below(2) == 0 { 0 } else { 127 }),
            1 => bend(at, rng.below(16384) as u16),
            2 => cc(at, 1, rng.below(128) as u16),
            3 => cc(at, 7, rng.below(128) as u16),
            _ => Control {
                at,
                ch: 0,
                kind: ControlKind::Program { bank: Some(rng.below(300) as u16) },
                value: rng.below(128) as u16,
            },
        });
    }
    Clip::new(notes, controls)
}

#[test]
fn after_any_run_of_comp_edits_the_flattened_comp_renders_as_the_comp_does() {
    for seed in [0x9e37_79b9_7f4a_7c15u64, 0x1234_5678_9abc_def1, 0x0bad_cafe_f00d_d00d] {
        let mut rng = Rng(seed);
        let mut t = Takes::new();
        t.record(&random_take(&mut rng, 30), 0.0, 4.0);
        t.record(&random_take(&mut rng, 30), 0.0171, 3.9);
        t.record(&random_take(&mut rng, 30), 0.25, 3.7);
        flattens_to_the_same(&t, 5.0, "as recorded");
        let mut made = 0;
        for step in 0..30 {
            let track = t.track().clone();
            let lanes = track.lanes.len();
            let take = 1 + rng.below(lanes as u64 - 1) as usize;
            let lane = track.lanes[take].id.to_string();
            let (a, b) = (rng.unit() * 4.0, rng.unit() * 4.0);
            let comp = track.comps.first().map(|c| c.id.to_string()).unwrap_or_default();
            let boundaries = moody_model::comp::boundaries(&track.comp);
            let boundary = boundaries.get(rng.below(boundaries.len().max(1) as u64) as usize).copied().unwrap_or(0.0);
            let item = track.lanes[take].items.first().map(|i| i.id);
            let (action, args) = match rng.below(10) {
                0..=2 => ("comp.assign", json!({ "lane": lane, "start": a.min(b), "end": a.max(b) + 0.05 })),
                3 => ("comp.assign", json!({ "lane": track.lanes[0].id.to_string(), "start": a.min(b), "end": a.max(b) + 0.05 })),
                4 => ("comp.move_boundary", json!({ "track": track.id.to_string(), "at": boundary, "to": a })),
                5 => ("comp.set_fade", json!({ "track": track.id.to_string(), "at": boundary, "len": rng.unit() * 0.08 })),
                6 => ("take.toggle_mute", json!({ "lane": lane })),
                7 => ("comp.set_gain", json!({ "comp": comp, "db": -12.0 + rng.unit() * 18.0 })),
                8 => match rng.below(3) {
                    0 => ("comp.move", json!({ "comp": comp, "seconds": rng.unit() * 0.4 - 0.2 })),
                    1 => ("comp.trim", json!({ "comp": comp, "edge": "start", "to": rng.unit() * 0.5 })),
                    _ => ("comp.trim", json!({ "comp": comp, "edge": "end", "to": 3.5 + rng.unit() * 0.5 })),
                },
                _ => match item {
                    // Now and then to the main lane, an ordinary item beside the comp.
                    Some(id) if rng.below(4) == 0 => {
                        let main = track.lanes[0].id.to_string();
                        ("take.move_item", json!({ "item": id.to_string(), "lane": main, "seconds": rng.unit() * 0.3 - 0.1 }))
                    }
                    Some(id) => {
                        ("take.move_item", json!({ "item": id.to_string(), "lane": lane, "seconds": rng.unit() * 0.3 - 0.1 }))
                    }
                    None => continue,
                },
            };
            // Some of them are refused (no boundary there, no comp): then nothing changed.
            let done = t.s.run(action, args.clone()).is_ok();
            made += done as usize;
            if t.track().has_takes() {
                flattens_to_the_same(&t, 5.0, &format!("seed {seed:x} step {step}: {action} {args} (done: {done})"));
            }
        }
        eprintln!("seed {seed:x}: {made} of 30 edits made, {} lanes left", t.track().lanes.len());
        assert!(made >= 15, "most of the edits are made: {made}");
    }
}

#[test]
fn a_note_held_across_the_loop_point_ends_with_its_pass_and_is_not_played_again_in_the_next() {
    use moody_engine::{Drive, Engine, SIM_INPUT};
    let mut song = crate::midi::Song::new();
    let mut props = song.project.track(song.track).unwrap().props.clone();
    props.armed = true;
    Op::SetTrack { id: song.track, props }.apply(&mut song.project).unwrap();
    let mut engine = Engine::simulated(Drive::Stepped);
    engine.set_fx_factory(factory(song.heard.clone()));
    engine.set_project(&song.project, song.project.compositions[0].id, &Media::new());
    engine.open().unwrap();
    engine.open_midi();
    engine.set_midi_capture(300.0, vec![(song.track, MidiIn::default())]);
    // Round a loop from 1 s to 2 s: a note played 0.3 s before the loop point and let go
    // 0.2 s after it, then one wholly in the second pass.
    engine.set_loop(Some((1.0, 2.0)));
    engine.seek(1.0);
    engine.play();
    engine.advance(0.5);
    let now = engine.pos();
    let to_loop = 2.0 - now;
    engine.sim_midi(SIM_INPUT, to_loop - 0.3, [0x90, 60, 100]);
    engine.sim_midi(SIM_INPUT, to_loop + 0.2, [0x80, 60, 0]);
    engine.sim_midi(SIM_INPUT, to_loop + 0.4, [0x90, 64, 100]);
    engine.sim_midi(SIM_INPUT, to_loop + 0.6, [0x80, 64, 0]);
    engine.advance(to_loop + 0.8);
    let takes = engine.capture_midi();
    assert_eq!(takes.len(), 2, "a take for each pass: {takes:?}");
    let latency = moody_engine::sim::OUTPUT_LATENCY_NS as f64 / 1e9;
    let (on, off, n) = takes[0].notes[0];
    assert_eq!((takes[0].notes.len(), n.pitch), (1, 60));
    assert!((on - (1.7 - latency)).abs() < 0.002, "{on}");
    assert!((off - 2.0).abs() < 1e-6 && (takes[0].until - 2.0).abs() < 1e-6, "it ends where its pass ended: {off}");
    let second: Vec<u8> = takes[1].notes.iter().map(|(_, _, n)| n.pitch).collect();
    assert_eq!(second, [64], "and is not played again at the start of the next pass");
}
