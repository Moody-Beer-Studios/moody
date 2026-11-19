//! Freezing a track (T-7): the frozen file is what the track hands its fader, aligned with
//! the timeline, so a mix with the track frozen nulls against the mix with it live, with
//! latency in its chain and elsewhere; the frozen track's fx are not made; a lost or stale
//! file leaves the track live. No audio device is opened.

use moody_engine::render::{Job, Outcome, Progress, Range, Scope, Settings, Source as From, file_names, run};
use moody_engine::{Audio, Engine, Fx, FxFactory, Media, Rack, builtin, freeze};
use moody_model::*;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

const RATE: u32 = 48_000;

fn fx(name: &str, params: &[(&str, f64)]) -> FxSlot {
    let params: BTreeMap<String, f64> = params.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    FxSlot::new(FxKind::Builtin { name: name.into(), params })
}

fn noise(secs: f64, seed: u32) -> Vec<f32> {
    let mut x = 0x2545_f491_u32 ^ seed;
    (0..(secs * RATE as f64) as usize)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            ((x as f32 / u32::MAX as f32) * 2.0 - 1.0) * 0.9
        })
        .collect()
}

struct Song {
    project: Project,
    media: Media,
}

impl Song {
    fn new() -> Self {
        Song { project: Project::new(), media: Media::new() }
    }

    /// A top-level track playing `secs` of noise from `at`, its props as `change` makes them.
    fn track(&mut self, name: &str, at: f64, secs: f64, seed: u32, change: impl FnOnce(&mut TrackProps)) -> TrackId {
        let source = SourceId::new();
        let channels = vec![noise(secs, seed), noise(secs, seed + 1)];
        let frames = channels[0].len() as u64;
        Op::AddSource(Source { id: source, path: String::new(), hash: format!("h{seed}"), rate: RATE, channels: 2, frames })
            .apply(&mut self.project)
            .unwrap();
        self.media.insert(source, Audio { rate: RATE, channels });
        let mut track = Track::new(name);
        change(&mut track.props);
        let (id, lane) = (track.id, track.lanes[0].id);
        let project = &self.project;
        let slot = TrackSlot { parent: Parent::Root, index: project.tracks.len() };
        Op::InsertTrack { slot, track }.apply(&mut self.project).unwrap();
        Op::InsertItem { lane, item: Item::new(source, at, secs, 0.0) }.apply(&mut self.project).unwrap();
        id
    }

    fn set(&mut self, id: TrackId, change: impl FnOnce(&mut TrackProps)) {
        let mut props = self.project.track(id).unwrap().props.clone();
        change(&mut props);
        Op::SetTrack { id, props }.apply(&mut self.project).unwrap();
    }

    /// Renders the master over the song, with `factory`'s fx: left and right.
    fn master(&self, factory: FxFactory) -> (Vec<f32>, Vec<f32>) {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings { depth: moody_engine::render::Depth::Float32, tail: Some(0.5), ..Settings::default() };
        let scope = Scope { project: &self.project, selection: None, name: "Freeze", date: "2026-11-13", rate: RATE };
        let files = file_names(&scope, &settings, &[(From::Master, Range::Song)], dir.path()).remove(0);
        let job =
            Job { project: self.project.clone(), media: self.media.clone(), settings, rate: RATE, files: vec![files.unwrap()] };
        let path = render(&job, factory);
        read(&path)
    }

    /// Freezes `track` as the window does: renders its file into `dir`, reads it into the
    /// media, and marks the track frozen.
    fn freeze(&mut self, track: TrackId, dir: &Path) -> SourceId {
        let id = SourceId::new();
        let job = freeze::job(&self.project, track, id, dir, RATE, &self.media).unwrap();
        let path = render(&job, builtins());
        assert_eq!(path, freeze::path(dir, id));
        let mut audio = Audio::load_wav(&path).unwrap();
        freeze::trim(&mut audio);
        self.media.insert(id, audio);
        let key = freeze::key(&self.project, self.project.track(track).unwrap());
        self.set(track, |p| p.freeze = Some(Freeze { id, key }));
        id
    }
}

fn builtins() -> FxFactory {
    moody_engine::builtins()
}

/// Renders the job's one file with fx from `factory`, and says where it is.
fn render(job: &Job, factory: FxFactory) -> std::path::PathBuf {
    let plan = Arc::new(job.compile(&mut Rack::new(factory)));
    let mut out = Vec::new();
    run(job, &plan, &Progress::default(), &[], |_, r| out.push(r));
    assert_eq!(out[0].outcome, Outcome::Wrote, "{:?}", out[0]);
    out.remove(0).path
}

fn read(path: &Path) -> (Vec<f32>, Vec<f32>) {
    let mut reader = hound::WavReader::open(path).unwrap();
    let samples: Vec<f32> = reader.samples::<f32>().map(|s| s.unwrap()).collect();
    (samples.iter().step_by(2).copied().collect(), samples.iter().skip(1).step_by(2).copied().collect())
}

/// The largest difference over the frames both have, and how loud `a` is.
fn residue(a: &(Vec<f32>, Vec<f32>), b: &(Vec<f32>, Vec<f32>)) -> (f32, f32) {
    let n = a.0.len().min(b.0.len());
    let diff = (0..n).map(|i| (a.0[i] - b.0[i]).abs().max((a.1[i] - b.1[i]).abs())).fold(0.0, f32::max);
    (diff, a.0.iter().fold(0f32, |m, x| m.max(x.abs())))
}

#[test]
fn a_frozen_track_nulls_against_the_live_one_with_latency_in_its_chain_and_elsewhere() {
    let mut song = Song::new();
    // A limiter looks ahead (latency) and is far from linear; the fader and pan come after
    // the freeze point and still work.
    let bass = song.track("Bass", 0.25, 1.0, 1, |p| {
        p.fx = vec![fx("eq", &[("gain_2", 6.0)]), fx("limiter", &[("input", 12.0), ("ceiling", -3.0)])];
        (p.gain_db, p.pan, p.phase) = (-4.0, 0.3, true);
    });
    // Another track with a latency of its own, and a send from the frozen one, pre fader.
    let drums = song.track("Drums", 0.0, 1.5, 7, |p| p.fx = vec![fx("limiter", &[("input", 6.0)])]);
    let room = song.track("Room", 0.0, 0.2, 9, |p| p.fx = vec![fx("reverb", &[])]);
    song.set(room, |p| p.gain_db = -6.0);
    let send = Send { pre: true, ..Send::new(room, -10.0) };
    song.set(bass, |p| p.sends.push(send));
    let _ = drums;
    let live = song.master(builtins());
    let dir = tempfile::tempdir().unwrap();
    song.freeze(bass, dir.path());
    let frozen = song.master(builtins());
    let (diff, peak) = residue(&live, &frozen);
    assert!(peak > 0.1, "something is heard: {peak}");
    assert!(diff < 1e-5, "frozen and live differ by {diff} (peak {peak})");
    assert!(live.0.len().abs_diff(frozen.0.len()) <= RATE as usize, "both run to their tails");
}

#[test]
fn a_frozen_tracks_fx_are_not_made_and_its_file_plays_on_through_the_tail() {
    let mut song = Song::new();
    let bass = song.track("Bass", 0.0, 0.5, 3, |p| p.fx = vec![fx("reverb", &[("decay", 1.0)]), fx("limiter", &[])]);
    let dir = tempfile::tempdir().unwrap();
    let id = song.freeze(bass, dir.path());
    // The file holds the reverb's tail past the item.
    let audio = song.media.get(id).unwrap().clone();
    assert!(audio.secs() > 0.5 + 1.0, "the tail is in the file: {} s", audio.secs());
    let made = Rc::new(Cell::new(0));
    let counted: FxFactory = {
        let made = made.clone();
        Rc::new(move |slot: &FxSlot| {
            made.set(made.get() + 1);
            match &slot.kind {
                FxKind::Builtin { name, .. } => builtin(name).map(|b| b.make() as Box<dyn Fx>),
                FxKind::Plugin { .. } => None,
            }
        })
    };
    let heard = song.master(counted.clone());
    assert_eq!(made.get(), 0, "no fx of a frozen track is made");
    // What plays past the end of the song is the tail from the file.
    let end = (0.5 * RATE as f64) as usize;
    let after = heard.0[end + 1000..end + 20_000].iter().fold(0f32, |m, x| m.max(x.abs()));
    assert!(after > 1e-3, "the frozen tail is heard after the item ends: {after}");
    // Thawed, it plays live again and its fx are made.
    let thawed = freeze::heard(&song.project, &[bass]).into_owned();
    let song = Song { project: thawed, media: song.media.clone() };
    song.master(counted);
    assert_eq!(made.get(), 2);
}

#[test]
fn a_frozen_file_that_is_lost_or_stale_leaves_the_track_live() {
    let mut song = Song::new();
    let bass = song.track("Bass", 0.0, 0.5, 3, |p| p.fx = vec![fx("limiter", &[])]);
    let other = song.track("Keys", 0.0, 0.5, 5, |_| {});
    let dir = tempfile::tempdir().unwrap();
    let id = song.freeze(bass, dir.path());
    // Read again as a render without a window does: all is well.
    let mut media = song.media.clone();
    assert!(freeze::load(&song.project, dir.path(), &mut media).is_empty());
    let mut fresh = Media::new();
    assert!(freeze::load(&song.project, dir.path(), &mut fresh).is_empty());
    assert!(fresh.get(id).is_some());
    // Lost: it plays live, and says why.
    std::fs::remove_file(freeze::path(dir.path(), id)).unwrap();
    let live = freeze::load(&song.project, dir.path(), &mut Media::new());
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].0, bass);
    assert!(live[0].1.contains("cannot be read"), "{}", live[0].1);
    // Stale: its items changed behind the freeze's back (a hand-edited file, say).
    let item = song.project.track(bass).unwrap().lanes[0].items[0].clone();
    Op::SetItem(Item { gain_db: -3.0, ..item }).apply(&mut song.project).unwrap();
    assert_eq!(freeze::stale(&song.project), vec![(bass, "it has changed since it was frozen".to_string())]);
    // What other tracks do does not make it stale; nor does its fader.
    song.set(other, |p| p.fx.push(fx("eq", &[])));
    song.set(bass, |p| p.gain_db = -12.0);
    let heard = freeze::heard(&song.project, &[bass]);
    assert!(heard.track(bass).unwrap().props.freeze.is_none());
    assert!(song.project.track(bass).unwrap().props.freeze.is_some(), "the document keeps it");
}

#[test]
fn a_folder_a_track_fed_by_sends_an_armed_or_empty_track_is_not_frozen() {
    let mut song = Song::new();
    let a = song.track("A", 0.0, 0.5, 1, |_| {});
    let b = song.track("B", 0.0, 0.5, 2, |_| {});
    let send = Send::new(b, 0.0);
    song.set(a, |p| p.sends.push(send));
    assert!(freeze::refusal(&song.project, a).is_none());
    assert!(freeze::refusal(&song.project, b).unwrap().contains("fed by sends"));
    song.set(a, |p| p.armed = true);
    assert!(freeze::refusal(&song.project, a).unwrap().contains("armed"));
    let empty = Track::new("Empty");
    let id = empty.id;
    let slot = TrackSlot { parent: Parent::Root, index: 2 };
    Op::InsertTrack { slot, track: empty }.apply(&mut song.project).unwrap();
    assert!(freeze::refusal(&song.project, id).unwrap().contains("nothing to freeze"));
    let child = Track::new("Child");
    Op::InsertTrack { slot: TrackSlot { parent: Parent::Track(id), index: 0 }, track: child }.apply(&mut song.project).unwrap();
    assert!(freeze::refusal(&song.project, id).unwrap().contains("folder"));
}

#[test]
fn a_frozen_track_plays_on_the_engine_without_allocating() {
    let mut song = Song::new();
    let bass = song.track("Bass", 0.0, 0.5, 3, |p| p.fx = vec![fx("limiter", &[])]);
    let dir = tempfile::tempdir().unwrap();
    song.freeze(bass, dir.path());
    let mut engine = Engine::simulated(moody_engine::Drive::Stepped);
    engine.set_project(&song.project, &song.media);
    engine.open().unwrap();
    engine.play();
    let heard = engine.advance_heard(0.4);
    assert!(heard.iter().any(|x| x.abs() > 0.01), "the frozen file is heard");
}

#[test]
fn a_reversed_item_freezes_as_it_plays_and_reversing_it_makes_the_file_stale() {
    let mut song = Song::new();
    let bass = song.track("Bass", 0.1, 0.8, 5, |p| p.fx = vec![fx("eq", &[("gain_2", 4.0)])]);
    let before = freeze::key(&song.project, song.project.track(bass).unwrap());
    let mut item = song.project.track(bass).unwrap().lanes[0].items[0].clone();
    item.reversed = true;
    Op::SetItem(item).apply(&mut song.project).unwrap();
    let key = freeze::key(&song.project, song.project.track(bass).unwrap());
    assert_ne!(key, before, "the flag is in what the file depends on");
    let live = song.master(builtins());
    let dir = tempfile::tempdir().unwrap();
    song.freeze(bass, dir.path());
    let frozen = song.master(builtins());
    let (diff, peak) = residue(&live, &frozen);
    assert!(peak > 0.1 && diff < 1e-5, "frozen and live differ by {diff} (peak {peak})");
}

/// The largest difference between the master with Bass live and with it frozen, and the
/// peak: Bass with a limiter (latency) before a utility whose gain and width are automated,
/// and with `fader` a lane on its fader too.
fn automated_bass(fader: bool) -> (f32, f32) {
    let mut song = Song::new();
    let utility = fx("utility", &[]);
    let (gain, width) =
        (AutoTarget::Param { fx: utility.id, param: "gain".into() }, AutoTarget::Param { fx: utility.id, param: "width".into() });
    let bass = song.track("Bass", 0.25, 1.0, 1, |p| p.fx = vec![fx("limiter", &[("input", 6.0)]), utility.clone()]);
    let mut fx_gain = AutoLane::new(gain, "Utility · Gain", Law::Linear, -60.0, 24.0);
    fx_gain.points = vec![AutoPoint::new(0.3, 0.0), AutoPoint::new(0.6, -18.0), AutoPoint::new(0.9, 3.0)];
    let mut fx_width = AutoLane::new(width, "Utility · Width", Law::Linear, 0.0, 200.0);
    fx_width.points = vec![AutoPoint::new(0.4, 100.0), AutoPoint::new(1.0, 0.0)];
    let mut lanes = vec![fx_gain, fx_width];
    if fader {
        let mut lane = AutoLane::mix(AutoTarget::Gain, "Gain");
        lane.points = vec![AutoPoint::new(0.5, -3.0), AutoPoint::new(1.1, -20.0)];
        lanes.push(lane);
    }
    let automation = Automation { lanes, ..Automation::default() };
    Op::SetAutomation { owner: AutoOwner::Track(bass), automation }.apply(&mut song.project).unwrap();
    song.track("Drums", 0.0, 1.5, 7, |_| {});
    let live = song.master(builtins());
    let dir = tempfile::tempdir().unwrap();
    song.freeze(bass, dir.path());
    residue(&live, &song.master(builtins()))
}

#[test]
fn a_frozen_track_with_automated_fx_and_fader_nulls_against_the_live_one() {
    // The fx's lanes are in the file, read where the live chain reads them.
    let (diff, peak) = automated_bass(false);
    assert!(peak > 0.1, "something is heard: {peak}");
    assert!(diff < 1e-5, "frozen and live differ by {diff} (peak {peak})");
    // The fader's lane plays live on both. Its gain is ramped between values taken every
    // 64 frames; live, it is read as late as the limiter's latency, so those frames fall
    // elsewhere and a corner of the curve is cut a little differently: under −80 dB.
    let (diff, peak) = automated_bass(true);
    assert!(diff < 1e-4 * peak, "frozen and live differ by {diff} (peak {peak})");
}

#[test]
fn a_warped_item_in_an_edit_group_freezes_as_it_plays() {
    warped_pair_freezes_as_it_plays(false);
}

#[test]
fn a_warped_item_in_a_folder_edited_as_one_freezes_as_it_plays() {
    warped_pair_freezes_as_it_plays(true);
}

/// Two mics of a kit, warped alike: their plan is made from both (D-10), so the frozen
/// track's render has to hear the other one too, silently. Grouped by hand, or as the
/// tracks of a folder edited as one, which the render of one track alone leaves behind.
fn warped_pair_freezes_as_it_plays(folder: bool) {
    let mut song = Song::new();
    let kick = song.track("Kick", 0.1, 1.5, 7, |p| p.fx = vec![fx("eq", &[("gain_2", 4.0)])]);
    let room = song.track("Room", 0.1, 1.5, 9, |_| {});
    if folder {
        let mut kit = Track::new("Kit");
        kit.props.edit_as_one = true;
        let at = song.project.tracks.iter().position(|t| t.id == kick).unwrap();
        kit.children = song.project.tracks.drain(at..).collect();
        assert_eq!(kit.children.len(), 2);
        song.project.tracks.push(kit);
    } else {
        song.project.props.groups = vec![EditGroup::new("Kit", vec![kick, room])];
    }
    assert_eq!(song.project.edit_groups()[0].tracks, [kick, room]);
    for track in [kick, room] {
        let mut item = song.project.track(track).unwrap().lanes[0].items[0].clone();
        item.warp =
            Warp(vec![WarpMarker { at: 0.0, src: 0.0 }, WarpMarker { at: 0.6, src: 0.7 }, WarpMarker { at: 1.5, src: 1.5 }]);
        Op::SetItem(item).apply(&mut song.project).unwrap();
    }
    let live = song.master(builtins());
    let dir = tempfile::tempdir().unwrap();
    song.freeze(kick, dir.path());
    let frozen = song.master(builtins());
    let (diff, peak) = residue(&live, &frozen);
    assert!(peak > 0.1 && diff < 1e-5, "frozen and live differ by {diff} (peak {peak})");
}

#[test]
fn a_choice_across_warped_takes_one_of_them_reversed_freezes_and_renders_in_place_as_it_plays() {
    use moody_core::{Recorded, Session, add_recordings};
    let mut song = Song::new();
    let track = song.track("Gtr", 0.0, 3.0, 21, |p| p.fx = vec![fx("eq", &[("gain_2", 4.0)])]);
    // A take over it from 0.5 to 2.5 s, then the first take chosen again for half a second.
    let source =
        Source { id: SourceId::new(), path: String::new(), hash: "take".into(), rate: RATE, channels: 2, frames: 96_000 };
    song.media.insert(source.id, Audio { rate: RATE, channels: vec![noise(2.0, 31), noise(2.0, 32)] });
    let warp = |i: &Item, by: f64| {
        let (lo, hi) = (i.offset().unwrap(), i.offset().unwrap() + i.len);
        let mid = (lo + hi) / 2.0;
        Warp(vec![WarpMarker { at: lo, src: lo }, WarpMarker { at: mid, src: mid + by }, WarpMarker { at: hi, src: hi }])
    };
    // The first take is warped before it is recorded over: its pieces keep its warp.
    let first = song.project.track(track).unwrap().lanes[0].items[0].clone();
    Op::SetItem(Item { warp: warp(&first, 0.2), ..first.clone() }).apply(&mut song.project).unwrap();
    let mut s = Session::new(song.project.clone());
    add_recordings(&mut s, vec![Recorded { track, source, file_start: 0.5, from: 0.5, until: 2.5 }]).unwrap();
    let lanes = s.project().track(track).unwrap().lanes.clone();
    assert_eq!((lanes.len(), lanes[0].items.len()), (2, 3), "the first take cut under the second, which is on its own lane");
    let second = lanes[1].items[0].clone();
    s.edit("Warp", |t| t.apply(Op::SetItem(Item { warp: warp(&second, -0.15), reversed: true, ..second.clone() }))).unwrap();
    s.run("lanes.activate", serde_json::json!({ "lane": lanes[0].id.to_string(), "start": 1.2, "end": 1.7 })).unwrap();
    song.project = s.project().clone();
    let live = song.master(builtins());
    // In place: the run's file is what the track plays there, before its fader.
    let t = song.project.track(track).unwrap().clone();
    // All it plays, so that the run begins in silence as the song does: the fx start afresh.
    let runs = moody_engine::inplace::runs(&t, &[(0.2, 2.8)]);
    assert_eq!((runs[0].from, runs[0].to), (0.0, 3.0));
    let dir = tempfile::tempdir().unwrap();
    let paths = vec![dir.path().join("in place.wav")];
    let job = moody_engine::inplace::job(&song.project, track, &runs, &paths, RATE, &song.media).unwrap();
    let rendered = read(&render(&job, builtins()));
    let from = (runs[0].from * RATE as f64).round() as usize;
    let there = (live.0[from..].to_vec(), live.1[from..].to_vec());
    let (diff, peak) = residue(&there, &rendered);
    assert!(peak > 0.1 && diff < 1e-5, "rendered in place and live differ by {diff} (peak {peak}) from {}", runs[0].from);
    song.freeze(track, dir.path());
    let frozen = song.master(builtins());
    let (diff, peak) = residue(&live, &frozen);
    assert!(peak > 0.1 && diff < 1e-5, "frozen and live differ by {diff} (peak {peak})");
}

#[test]
fn a_choice_of_take_on_any_lane_makes_the_frozen_file_stale() {
    let mut song = Song::new();
    let bass = song.track("Bass", 0.1, 0.8, 5, |_| {});
    // A second take on a lane of its own, muted under the first.
    let first = song.project.track(bass).unwrap().lanes[0].items[0].clone();
    let lane = Lane::new("Take 2");
    let id = lane.id;
    let take = Item { id: ItemId::new(), mute: true, ..first.clone() };
    Op::InsertLane { track: bass, index: 1, lane }.apply(&mut song.project).unwrap();
    Op::InsertItem { lane: id, item: take.clone() }.apply(&mut song.project).unwrap();
    let key = |song: &Song| freeze::key(&song.project, song.project.track(bass).unwrap());
    let before = key(&song);
    assert_eq!(key(&song), before, "the same track keys the same");
    // The other take plays instead: the first lane is as it was but for a mute.
    Op::SetItem(Item { mute: true, ..first }).apply(&mut song.project).unwrap();
    Op::SetItem(Item { mute: false, ..take.clone() }).apply(&mut song.project).unwrap();
    let chosen = key(&song);
    assert_ne!(chosen, before, "what plays changed on the second lane");
    // The lanes change places: nothing else is heard, and the key says so all the same.
    Op::MoveLane { id, index: 0 }.apply(&mut song.project).unwrap();
    assert_ne!(key(&song), chosen);
}
