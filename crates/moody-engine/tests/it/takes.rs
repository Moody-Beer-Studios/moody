//! Takes and comps of audio through the actions the window runs, checked in the offline
//! render: an edit that should change nothing that is heard renders to the same samples,
//! and one that moves what is heard moves the samples.

use moody_core::{Recorded, Session, add_recordings};
use moody_engine::{Audio, KernelCache, Media, Quality, compile, render};
use moody_model::*;
use serde_json::{Value, json};
use std::sync::Arc;

const RATE: u32 = 48_000;

struct Rig {
    s: Session,
    media: Media,
    track: TrackId,
}

impl Rig {
    fn new() -> Self {
        let mut s = Session::new(Project::new());
        let root = Parent::Composition(s.view().composition);
        let track = Track::new("Vocal");
        let id = track.id;
        s.edit("Set up", |t| t.apply(Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track })).unwrap();
        Self { s, media: Media::new(), track: id }
    }

    /// A 20 s source that rises from `level` by 0.01 a second, so that every stretch of
    /// it is told from every other.
    fn source(&mut self, level: f32) -> Source {
        let id = SourceId::new();
        let frames = RATE as usize * 20;
        let channel = (0..frames).map(|i| level + i as f32 / RATE as f32 * 0.01).collect();
        self.media.insert(id, Audio { rate: RATE, channels: vec![channel] });
        Source { id, path: String::new(), hash: String::new(), rate: RATE, channels: 1, frames: frames as u64 }
    }

    /// A recording from `from` to `until`, its file beginning at `from`.
    fn record(&mut self, level: f32, from: f64, until: f64) -> ItemId {
        let source = self.source(level);
        let take = Recorded { track: self.track, source, file_start: from, from, until };
        add_recordings(&mut self.s, vec![take]).unwrap()[0]
    }

    /// An item on the main lane from `start`, `len` long, from the start of its source.
    fn main_item(&mut self, level: f32, start: f64, len: f64) -> ItemId {
        let source = self.source(level);
        let item = Item::new(source.id, start, len, 0.0);
        let (id, lane) = (item.id, self.track().lanes[0].id);
        self.s
            .edit("Add", |t| {
                t.apply(Op::AddSource(source))?;
                t.apply(Op::InsertItem { lane, item })
            })
            .unwrap();
        id
    }

    fn track(&self) -> &Track {
        self.s.project().track(self.track).unwrap()
    }

    fn run(&mut self, action: &str, args: Value) {
        self.s.run(action, args).unwrap_or_else(|e| panic!("{action}: {e}"));
    }

    fn select_comp(&mut self, n: usize) {
        let comp = self.track().comps[n].id;
        let selection = &mut self.s.view_mut().selection;
        (selection.comps, selection.items) = ([comp].into(), Default::default());
    }

    fn segs(&self) -> Vec<(f64, f64)> {
        self.track().comp.iter().map(|seg| (seg.start, seg.end)).collect()
    }

    /// The left channel of the first `secs` seconds.
    fn render(&self, secs: f64) -> Vec<f32> {
        let (project, composition) = (self.s.project(), self.s.view().composition);
        let plan = compile(project, composition, &self.media, RATE as f64, Quality::Offline, &mut KernelCache::default());
        render(Arc::new(plan), 0.0, secs).iter().step_by(2).copied().collect()
    }
}

fn frame(secs: f64) -> usize {
    (secs * RATE as f64).round() as usize
}

/// The first frame at which `a` and `b` differ by more than `tolerance`, in seconds.
fn differs(a: &[f32], b: &[f32], tolerance: f32) -> Option<f64> {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).position(|(x, y)| (x - y).abs() > tolerance).map(|i| i as f64 / RATE as f64)
}

#[test]
fn a_split_comp_sounds_as_before_and_a_half_moved_takes_all_it_played_along() {
    for at in [4.0, 6.0] {
        let mut rig = Rig::new();
        // Two takes, the second played whole.
        rig.record(0.1, 0.0, 10.0);
        rig.record(0.2, 0.0, 10.0);
        assert_eq!(rig.segs(), [(0.0, 10.0)]);
        let whole = rig.render(13.0);
        rig.select_comp(0);
        rig.run("item.split_at", json!({ "seconds": at }));
        assert_eq!(rig.track().comps.len(), 2);
        assert_eq!(differs(&whole, &rig.render(13.0), 0.0), None, "the split alone changes nothing that is heard");
        rig.select_comp(1);
        rig.run("item.move_by", json!({ "seconds": 2.0 }));
        assert_eq!(rig.segs(), [(0.0, at), (at + 2.0, 12.0)], "each half plays all of its take");
        let moved = rig.render(13.0);
        // The edges of the halves ramp for a moment where the audio ran on before.
        let ramp = frame(0.01);
        let (cut, end) = (frame(at), frame(10.0));
        assert_eq!(differs(&whole[..cut - ramp], &moved[..cut - ramp], 0.0), None, "the left half plays where it was");
        assert!(moved[cut + ramp..frame(at + 2.0)].iter().all(|v| *v == 0.0), "nothing plays in the gap");
        let (was, now) = (&whole[cut + ramp..end - ramp], &moved[frame(at + 2.0) + ramp..frame(12.0) - ramp]);
        assert_eq!(differs(was, now, 0.0), None, "the right half plays 2 s later, all of it");
    }
}

/// Two takes from 0 to 10 s in one comp, the second played from `from` to `to` and the
/// main lane elsewhere, where it has one item from `start` to `end`.
fn comp_with_a_main_item(from: f64, to: f64, start: f64, end: f64) -> Rig {
    let mut rig = Rig::new();
    rig.record(0.1, 0.0, 10.0);
    rig.record(0.2, 0.0, 10.0);
    let main = rig.track().lanes[0].id.to_string();
    for (a, b) in [(0.0, from), (to, 10.0)] {
        if b > a {
            rig.run("comp.assign", json!({ "lane": main, "start": a, "end": b }));
        }
    }
    assert_eq!(rig.segs(), [(from, to)]);
    rig.main_item(0.5, start, end - start);
    rig
}

/// Flattens the track's comp and says where the render then differs by more than
/// `tolerance`, if it does.
fn flatten_differs(rig: &mut Rig, tolerance: f32) -> Option<f64> {
    let before = rig.render(11.0);
    rig.s.view_mut().selection.tracks = [rig.track].into();
    rig.run("comp.flatten", Value::Null);
    assert!(!rig.track().has_takes());
    differs(&before, &rig.render(11.0), tolerance)
}

#[test]
fn flattening_keeps_the_comps_level_on_a_main_lane_item_that_played_whole_inside_it() {
    let mut rig = comp_with_a_main_item(0.0, 4.0, 6.0, 8.0);
    let comp = rig.track().comps[0].id.to_string();
    rig.run("comp.set_gain", json!({ "comp": comp, "db": -6.0 }));
    assert_eq!(flatten_differs(&mut rig, 1e-6), None, "the flattened comp sounds as the comp did");
    let levels: Vec<f64> = rig.track().items().map(|i| i.gain_db).collect();
    assert_eq!(levels, [-6.0, -6.0], "the take's piece and the main lane's item");
}

#[test]
fn flattening_keeps_the_comps_fades_on_a_main_lane_item_that_played_whole_at_its_edge() {
    // The comp's fade out lies on the main lane's item, which ends with the comp.
    let mut rig = comp_with_a_main_item(0.0, 4.0, 6.0, 10.0);
    let comp = rig.track().comps[0].id.to_string();
    rig.run("comp.set_gain", json!({ "comp": comp, "db": -3.0 }));
    rig.run("comp.set_fade_out", json!({ "comp": comp, "seconds": 2.0, "shape": "linear" }));
    // A fade on an item replaces the 1.5 ms ramp at its edge, which the comp's fade was laid
    // over: within that ramp, where the fade is all but silent, the two differ a little.
    let ramp = 1e-3;
    assert_eq!(flatten_differs(&mut rig, ramp), None, "the fade out is the item's now");
    let fades: Vec<f64> = rig.track().items().map(|i| i.fade_out.len).collect();
    assert!(fades[0] < 0.1 && fades[1] == 2.0, "on the last item that played in the comp, not on the take's: {fades:?}");
    // And its fade in on one that begins with it.
    let mut rig = comp_with_a_main_item(6.0, 10.0, 0.0, 4.0);
    let comp = rig.track().comps[0].id.to_string();
    rig.run("comp.set_fade_in", json!({ "comp": comp, "seconds": 1.5, "shape": "linear" }));
    assert_eq!(flatten_differs(&mut rig, ramp), None, "the fade in is the item's now");
}

#[test]
fn a_tempo_change_leaves_what_is_heard_of_takes_that_keep_their_time() {
    for bpm in [60.0, 200.0] {
        let mut rig = Rig::new();
        rig.record(0.1, 0.0, 10.0);
        rig.record(0.2, 0.0, 10.0);
        let first = rig.track().lanes[1].id.to_string();
        rig.run("comp.assign", json!({ "lane": first, "start": 0.0, "end": 5.0 }));
        rig.s.view_mut().selection.items = rig.track().take_items().map(|i| i.id).collect();
        rig.run("item.set_timebase", json!({ "timebase": "absolute" }));
        assert_eq!(rig.segs(), [(0.0, 5.0), (5.0, 10.0)]);
        let before = rig.render(11.0);
        rig.run("tempo.set", json!({ "bpm": bpm }));
        assert_eq!(rig.segs(), [(0.0, 5.0), (5.0, 10.0)], "the boundary stays with the audio under it");
        assert_eq!(differs(&before, &rig.render(11.0), 0.0), None, "at {bpm} bpm the same is heard");
    }
}

#[test]
fn a_boundary_between_a_take_that_keeps_its_time_and_a_musical_one_stays_with_the_first() {
    let mut rig = Rig::new();
    rig.record(0.1, 0.0, 10.0);
    rig.record(0.2, 0.0, 10.0);
    let first = rig.track().lanes[1].id.to_string();
    rig.run("comp.assign", json!({ "lane": first, "start": 0.0, "end": 5.0 }));
    rig.s.view_mut().selection.items = [rig.track().lanes[1].items[0].id].into();
    rig.run("item.set_timebase", json!({ "timebase": "absolute" }));
    let before = rig.render(11.0);
    // The musical take starts on beat 0 and so stays where it is too; its end of the comp
    // follows its beats and is cut back to its audio.
    rig.run("tempo.set", json!({ "bpm": 60.0 }));
    assert_eq!(rig.segs(), [(0.0, 5.0), (5.0, 10.0)]);
    assert_eq!(differs(&before, &rig.render(11.0), 0.0), None);
}
