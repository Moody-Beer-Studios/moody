//! The engine on the simulated device, stepped by hand: playback, track and input meters,
//! recording and a lost device, through the same code a real device runs.

use moody_engine::sim::{self, INPUT_LATENCY_NS, OUTPUT_LATENCY_NS, RATE};
use moody_engine::{Audio, Drive, Engine, Event, LIVE_BINS_PER_SECOND, Media, TakeSpec};
use moody_model::*;
use std::path::PathBuf;

// Any allocation inside the simulated callbacks aborts the test run (B-5).
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("moody-sim-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

struct Doc {
    project: Project,
    media: Media,
    source: SourceId,
}

impl Doc {
    /// A project with one source: two seconds of a constant 0.5.
    fn new() -> Self {
        let mut project = Project::new();
        let source = SourceId::new();
        let samples = vec![0.5f32; 2 * RATE as usize];
        let op = Op::AddSource(Source {
            id: source,
            path: String::new(),
            hash: String::new(),
            rate: RATE,
            channels: 1,
            frames: samples.len() as u64,
        });
        op.apply(&mut project).unwrap();
        let mut media = Media::new();
        media.insert(source, Audio { rate: RATE, channels: vec![samples] });
        Self { project, media, source }
    }

    /// Adds a track, under `parent` or at the top, with the source on it when `item`.
    fn track(&mut self, parent: Option<TrackId>, item: bool, change: impl FnOnce(&mut TrackProps)) -> TrackId {
        let mut track = Track::new("Track");
        change(&mut track.props);
        let (id, lane) = (track.id, track.lanes[0].id);
        let composition = &self.project.compositions[0];
        let (parent, index) = match parent {
            Some(p) => (Parent::Track(p), self.project.track(p).unwrap().children.len()),
            None => (Parent::Composition(composition.id), composition.tracks.len()),
        };
        Op::InsertTrack { slot: TrackSlot { parent, index }, track }.apply(&mut self.project).unwrap();
        if item {
            Op::InsertItem { lane, item: Item::new(self.source, 0.0, 2.0, 0.0) }.apply(&mut self.project).unwrap();
        }
        id
    }

    fn engine(&self) -> Engine {
        let mut engine = Engine::simulated(Drive::Stepped);
        engine.set_project(&self.project, self.project.compositions[0].id, &self.media);
        let opened = engine.open().unwrap();
        assert_eq!(opened, Event::Opened { device: "Simulated".into(), rate: RATE, channels: 2 });
        engine
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn the_simulated_device_plays_exactly_what_was_stepped_and_meters_every_track() {
    let mut doc = Doc::new();
    let plain = doc.track(None, true, |_| {});
    let lower = doc.track(None, true, |p| p.gain_db = -6.0);
    let muted = doc.track(None, true, |p| p.mute = true);
    let empty = doc.track(None, false, |_| {});
    let left = doc.track(None, true, |p| p.pan = -1.0);
    let folder = doc.track(None, false, |p| p.gain_db = -6.0);
    let child = doc.track(Some(folder), true, |p| p.pan = 1.0);
    let mut engine = doc.engine();
    assert_eq!((engine.device(), engine.rate()), (Some("Simulated"), Some(RATE)));

    engine.play();
    engine.advance(0.5);
    assert_eq!(engine.pos(), 0.5, "the transport moves by exactly what was stepped");
    engine.advance(0.25);
    assert_eq!(engine.pos(), 0.75);
    let peaks = engine.take_track_peaks();
    let ids: Vec<TrackId> = peaks.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, [plain, lower, muted, empty, left, folder, child], "every track, in the order of the tree");
    let half_down = 0.5 * 10f32.powf(-6.0 / 20.0);
    let expect = [[0.5, 0.5], [half_down; 2], [0.0; 2], [0.0; 2], [0.5, 0.0], [0.0, half_down], [0.0, half_down]];
    for ((id, got), want) in peaks.iter().zip(expect) {
        assert!(near(got[0], want[0]) && near(got[1], want[1]), "{id:?}: {got:?}, expected {want:?}");
    }
    // The master is their sum.
    let master = engine.take_peak();
    assert!(near(master[0], 0.5 + half_down + 0.5) && near(master[1], 0.5 + 2.0 * half_down), "{master:?}");

    // Read again: only what came since.
    assert!(engine.take_track_peaks().iter().all(|(_, p)| *p == [0.0, 0.0]));
    // An edit swaps the plan; the meters carry on.
    let mut props = doc.project.track(plain).unwrap().props.clone();
    props.gain_db = -12.0;
    Op::SetTrack { id: plain, props }.apply(&mut doc.project).unwrap();
    engine.set_project(&doc.project, doc.project.compositions[0].id, &doc.media);
    engine.advance(0.1);
    let quarter = 0.5 * 10f32.powf(-12.0 / 20.0);
    assert!(near(engine.take_track_peaks()[0].1[0], quarter));

    engine.stop();
    engine.advance(0.2);
    assert_eq!(engine.pos(), 0.85, "stopped, the transport stays");
    assert!(engine.take_track_peaks().iter().all(|(_, p)| *p == [0.0, 0.0]), "stopped, every meter is 0");
    assert!(engine.load().callbacks > 0);
}

#[test]
fn input_peaks_per_channel_follow_the_simulated_signal() {
    let mut engine = Doc::new().engine();
    assert!(engine.take_input_peaks().is_empty(), "no input yet");
    assert_eq!(engine.input_channels(), Some(2));
    engine.open_input().unwrap();
    assert_eq!(engine.input(), Some(("Simulated", RATE, 2)));
    engine.advance(1.0);
    let peaks = engine.take_input_peaks();
    assert_eq!(peaks.len(), 2);
    for (got, want) in peaks.iter().zip(sim::LEVELS) {
        assert!((got / want - 1.0).abs() < 0.02, "{got} for a level of {want}");
    }
    assert!((engine.take_input_peak() / sim::LEVELS[0] - 1.0).abs() < 0.02);
    // In the gap between two plucks there is nothing.
    engine.advance(0.42);
    let _ = engine.take_input_peaks();
    engine.advance(0.07);
    assert!(engine.take_input_peaks().iter().all(|p| *p == 0.0));
}

/// Bins of `samples` as `LiveTake` lays them out.
fn bins(samples: &[f32], count: usize) -> Vec<(f32, f32)> {
    let per = RATE as f64 / LIVE_BINS_PER_SECOND;
    (0..count)
        .map(|i| {
            let (a, b) = ((i as f64 * per) as usize, ((i + 1) as f64 * per) as usize);
            samples[a..b].iter().fold((0.0f32, 0.0f32), |(lo, hi), v| (lo.min(*v), hi.max(*v)))
        })
        .collect()
}

#[test]
fn a_recording_on_the_simulated_device_has_its_signal_and_lands_where_the_transport_was() {
    let dir = scratch("record");
    let mut engine = Doc::new().engine();
    engine.seek(10.0);
    engine.play();
    engine.open_input().unwrap();
    engine.advance(0.3);
    let (began, clock) = (engine.pos(), (0.3 * RATE as f64) as i64);
    assert!(engine.live_takes(0).is_empty(), "nothing is recorded yet");
    let takes = vec![
        TakeSpec { path: dir.join("both.wav"), first: 0, count: 2 },
        TakeSpec { path: dir.join("second.wav"), first: 1, count: 1 },
    ];
    engine.record(takes).unwrap();

    // The waveform grows while recording; the caller keeps what it has and asks for more.
    let mut have: Vec<Vec<Vec<(f32, f32)>>> = vec![vec![Vec::new(); 2], vec![Vec::new()]];
    let mut recording = None;
    for _ in 0..7 {
        engine.advance(0.1);
        let live = engine.live_takes(have[0][0].len());
        assert_eq!(live.len(), 2);
        assert_eq!(*recording.get_or_insert(live[0].recording), live[0].recording);
        assert_eq!((live[0].rate, live[0].first), (RATE, have[0][0].len()));
        assert!(!live[0].channels[0].is_empty(), "the waveform grows");
        for (kept, take) in have.iter_mut().zip(&live) {
            for (kept, new) in kept.iter_mut().zip(&take.channels) {
                kept.extend_from_slice(new);
            }
        }
    }
    let live = engine.live_takes(0);
    let expected = began - (OUTPUT_LATENCY_NS + INPUT_LATENCY_NS) as f64 / 1e9;
    assert!((live[0].start.unwrap() - expected).abs() < 0.1 / RATE as f64, "live start {:?}", live[0].start);
    assert_eq!(live[0].frames, (0.7 * RATE as f64) as u64);

    let done = engine.finish();
    assert!(engine.live_takes(0).is_empty(), "nothing is live after finishing");
    let both = done[0].as_ref().unwrap();
    assert_eq!((both.rate, both.channels, both.frames, both.lost), (RATE, 2, (0.7 * RATE as f64) as u64, 0));
    let start = both.start.unwrap();
    assert!((start - expected).abs() < 0.1 / RATE as f64, "placed at {start}, expected {expected}");
    assert!((both.round_trip - 0.012).abs() < 1e-9);

    // The files hold the signal captured from one input latency before recording began.
    let first = clock - (INPUT_LATENCY_NS * RATE as u64 / 1_000_000_000) as i64;
    let audio = Audio::load_wav(&both.path).unwrap();
    let second = Audio::load_wav(&dir.join("second.wav")).unwrap();
    for (c, channel) in audio.channels.iter().enumerate() {
        assert!(channel.iter().enumerate().all(|(i, s)| *s == sim::signal(c, first + i as i64)), "channel {c}");
    }
    assert_eq!(second.channels[0], audio.channels[1]);

    // The live waveform is the file's.
    let n = have[0][0].len();
    assert!(n >= 690, "{n} bins");
    assert_eq!(have[0][0], bins(&audio.channels[0], n));
    assert_eq!(have[0][1], bins(&audio.channels[1], n));
    assert_eq!(have[1][0], bins(&second.channels[0], n));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unplugging_the_simulated_device_is_reported_by_tick_and_it_comes_back() {
    let mut engine = Doc::new().engine();
    engine.open_input().unwrap();
    engine.play();
    engine.advance(0.1);
    engine.sim_unplug();
    engine.advance(0.1);
    assert_eq!(engine.pos(), 0.1, "an unplugged device makes no callbacks");
    let events = engine.tick();
    assert!(events.contains(&Event::InputLost) && events.contains(&Event::Changed), "{events:?}");
    assert_eq!(engine.input(), None);
    assert_eq!(engine.tick(), [Event::Opened { device: "Simulated".into(), rate: RATE, channels: 2 }]);
    engine.advance(0.1);
    assert!((engine.pos() - 0.2).abs() < 1e-9);
}

#[test]
fn the_simulated_device_offers_only_its_own_rate() {
    let mut engine = Doc::new().engine();
    assert!(engine.set_rate(Some(44_100)).is_err());
    assert_eq!(engine.rate(), Some(RATE), "it reopens at its own rate");
}

#[test]
fn the_simulated_device_runs_on_its_own_in_real_time() {
    let mut engine = Engine::simulated(Drive::RealTime);
    engine.open().unwrap();
    engine.play();
    engine.advance(10.0);
    assert!(engine.pos() < 0.1, "a device running in real time is not stepped by hand");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let pos = engine.pos();
    assert!(pos > 0.15 && pos < 1.0, "{pos}");
    engine.close();
    let closed = engine.pos();
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(engine.pos(), closed);
}
