//! Recording without a device: buffers are handed to the processor and to the recorder
//! with made-up timestamps, as the two callbacks would.

use moody_engine::{Audio, Cmd, Drive, Engine, LiveTake, Plan, Processor, Recorder, Take, TakeSpec};
use moody_model::{Flaw, FlawKind, troubles};
use std::path::PathBuf;
use std::sync::Arc;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("moody-recorder-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const OUT_RATE: u32 = 48_000;
const IN_RATE: u32 = 44_100;
const OUT_LATENCY_NS: u64 = 2_000_000;
const IN_LATENCY_NS: u64 = 3_000_000;

/// Runs the output for two seconds of made-up time: stopped for the first half second,
/// then playing from 10 s. Returns the time of the buffer playback started in.
fn run_output(processor: &mut Processor, control: &mut moody_engine::Control) -> u64 {
    let mut out = vec![0.0f32; 480 * 2];
    let mut played_at = 0;
    for k in 0..200u64 {
        let at = 1_000_000_000 + k * 10_000_000;
        if k == 50 {
            control.send(Cmd::Seek(10.0));
            control.send(Cmd::Play);
            played_at = at;
        }
        processor.stamp(at, OUT_LATENCY_NS);
        processor.process(&mut out, 2);
    }
    played_at
}

#[test]
fn a_take_is_written_and_placed_from_timestamps() {
    let dir = scratch("placed");
    let (mut processor, mut control) = Processor::new(Arc::new(Plan::empty(OUT_RATE as f64)));
    let recorder = Recorder::spawn(control.syncs.take().unwrap());
    let mut feed = recorder.open(IN_RATE, 2);
    let played_at = run_output(&mut processor, &mut control);

    let takes = vec![
        TakeSpec { path: dir.join("left.wav"), first: 0, count: 1 },
        TakeSpec { path: dir.join("both.wav"), first: 0, count: 2 },
        TakeSpec { path: dir.join("right.wav"), first: 1, count: 1 },
        TakeSpec { path: dir.join("none.wav"), first: 2, count: 1 },
    ];
    recorder.start(takes, None);
    // Once the worker has begun the take: a sleep was not always long enough.
    recorder.pump();

    // Input buffers of 10 ms, the first one handed over 0.3 s after playback started.
    let first_at = played_at + 300_000_000 + 1_234_567;
    let mut n = 0u32;
    for j in 0..50u64 {
        let buffer: Vec<f32> = (0..441).flat_map(|i| [(n + i) as f32 * 1e-5, -((n + i) as f32) * 1e-5]).collect();
        feed.push(&buffer, first_at + j * 10_000_000, IN_LATENCY_NS);
        n += 441;
    }
    let done = recorder.stop();
    assert_eq!(done.len(), 4);
    assert!(done[3].as_ref().is_err_and(|e| e.to_string().contains("no channel 3")), "{:?}", done[3]);

    // The first frame belongs where the output was one round trip before it was handed over.
    let round_trip = (OUT_LATENCY_NS + IN_LATENCY_NS) as f64 / 1e9;
    let expected = 10.0 + (first_at - played_at) as f64 / 1e9 - round_trip;
    for take in done.iter().take(3) {
        let take = take.as_ref().unwrap();
        assert_eq!((take.rate, take.frames, take.lost), (IN_RATE, 50 * 441, 0));
        assert!((take.round_trip - round_trip).abs() < 1e-9);
        let start = take.start.unwrap();
        assert!((start - expected).abs() < 0.1 / IN_RATE as f64, "placed at {start}, expected {expected}");
    }

    let left = Audio::load_wav(&dir.join("left.wav")).unwrap();
    let both = Audio::load_wav(&dir.join("both.wav")).unwrap();
    let right = Audio::load_wav(&dir.join("right.wav")).unwrap();
    assert_eq!((left.rate, left.channels.len(), left.frames()), (IN_RATE, 1, 50 * 441));
    assert_eq!(both.channels.len(), 2);
    assert_eq!(left.channels[0][12_345], 12_345.0 * 1e-5);
    assert_eq!(right.channels[0][12_345], -12_345.0 * 1e-5);
    assert_eq!(both.channels[0], left.channels[0]);
    assert_eq!(both.channels[1], right.channels[0]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_measured_round_trip_replaces_the_reported_one() {
    let dir = scratch("measured");
    let (mut processor, mut control) = Processor::new(Arc::new(Plan::empty(OUT_RATE as f64)));
    let recorder = Recorder::spawn(control.syncs.take().unwrap());
    let mut feed = recorder.open(IN_RATE, 1);
    let played_at = run_output(&mut processor, &mut control);
    recorder.start(vec![TakeSpec { path: dir.join("take.wav"), first: 0, count: 1 }], Some(0.020));
    // Once the worker has begun the take: a sleep was not always long enough.
    recorder.pump();
    let first_at = played_at + 500_000_000;
    for j in 0..20u64 {
        feed.push(&[0.0; 441], first_at + j * 10_000_000, IN_LATENCY_NS);
    }
    let take = recorder.stop().remove(0).unwrap();
    assert!((take.start.unwrap() - (10.5 - 0.020)).abs() < 0.1 / IN_RATE as f64);
    assert_eq!(take.round_trip, 0.020);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn audio_the_ring_had_no_room_for_becomes_silence_of_the_same_length() {
    let dir = scratch("lost");
    let (_processor, mut control) = Processor::new(Arc::new(Plan::empty(OUT_RATE as f64)));
    let recorder = Recorder::spawn(control.syncs.take().unwrap());
    // Room for two seconds; three seconds arrive before the worker is allowed to look.
    let mut feed = recorder.open(1_000, 1);
    recorder.start(vec![TakeSpec { path: dir.join("take.wav"), first: 0, count: 1 }], None);
    // Once the worker has begun the take: a sleep was not always long enough.
    recorder.pump();
    let mut pushed = 0u64;
    for j in 0..3_000u64 {
        feed.push(&[1.0], j * 1_000_000, 0);
        pushed += 1;
    }
    recorder.pump();
    feed.push(&[1.0], 3_000_000_000, 0);
    pushed += 1;
    let take = recorder.stop().remove(0).unwrap();
    assert_eq!(take.frames, pushed, "the take keeps its length");
    assert_eq!(take.start, None, "the transport never ran");
    let audio = Audio::load_wav(&dir.join("take.wav")).unwrap();
    assert_eq!(audio.frames() as u64, pushed);
    assert_eq!(audio.channels[0].iter().filter(|s| **s == 0.0).count() as u64, take.lost);
    let flaw = |at, len, kind| Flaw { at, len, channel: 0, kind, touched: 0 };
    let clipped = [flaw(0, 2_000, FlawKind::Top), flaw(3_000, 1, FlawKind::Top)];
    let hole = flaw(2_000, 1_000, FlawKind::Input);
    assert_eq!(take.flaws, [clipped[0], hole, clipped[1]], "at full scale but for where the ring was full");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_round_trip_is_found_in_a_recording_of_the_probe() {
    let probe = moody_engine::probe(48_000);
    assert_eq!(probe.project.sources[0].frames as usize, probe.reference.len());
    // The recording begins 0.2 s and a third of a sample into the timeline, hears the
    // signal 209 samples late and at a third of the level, over a hum.
    let (start, late) = (0.2 + 1.0 / 3.0 / 48_000.0, 209usize);
    let skip = 9_600;
    let recorded: Vec<f32> = (0..96_000usize)
        .map(|n| {
            let heard = (n + skip).checked_sub(late).and_then(|i| probe.reference.get(i)).copied().unwrap_or(0.0);
            0.3 * heard + 0.01 * (n as f32 * 0.0065).sin()
        })
        .collect();
    let (secs, clear) = moody_engine::round_trip(&probe.reference, &recorded, 48_000, start).unwrap();
    // The recording says frame 0 is at `start`, a third of a sample later than it is.
    let expected = (late as f64 + 1.0 / 3.0) / 48_000.0;
    assert!((secs - expected).abs() < 0.2 / 48_000.0, "{} samples", secs * 48_000.0);
    assert!(clear > 3.0, "{clear}");

    // An input that hears nothing of the output gives no clear answer.
    let hum: Vec<f32> = (0..96_000).map(|n| 0.01 * (n as f32 * 0.0065).sin()).collect();
    assert!(moody_engine::round_trip(&probe.reference, &hum, 48_000, start).is_none_or(|(_, clear)| clear < 3.0));
}

#[test]
fn a_take_says_where_it_clipped_and_a_hole_the_input_reports_becomes_silence() {
    let dir = scratch("trouble");
    let mut engine = Engine::simulated(Drive::Stepped);
    engine.open().unwrap();
    engine.record(vec![TakeSpec { path: dir.join("take.wav"), first: 0, count: 2 }]).unwrap();
    engine.play();
    engine.advance(1.0);
    // Loud for one pluck, which rings at full scale for many cycles: one place.
    engine.sim_input_level(4.0);
    engine.advance(0.3);
    engine.sim_input_level(1.0);
    engine.advance(0.7);
    engine.sim_input_xrun();
    engine.advance(1.0);
    let take = engine.finish().remove(0).unwrap();
    let rate = take.rate as f64;
    let [clip, hole] = troubles(&take.flaws, take.rate)[..] else { panic!("{take:?}") };
    assert!(clip.kind.clipped() && clip.count > 10, "each peak is kept: {clip:?}");
    assert!((clip.from as f64 / rate - 1.0).abs() < 0.05, "{clip:?}");
    assert_eq!((hole.kind, hole.to - hole.from), (FlawKind::Input, 256), "{hole:?}");
    assert!((hole.from as f64 / rate - 2.0).abs() < 0.02, "{hole:?}");
    // One buffer never came. What follows it lies where it would have without the hole.
    assert_eq!(take.lost, 256);
    assert_eq!(take.frames, 3 * 48_000);
    let audio = Audio::load_wav(&dir.join("take.wav")).unwrap();
    let at = hole.from as usize;
    assert!(audio.channels[0][at..at + 256].iter().all(|s| *s == 0.0));
    let early = &audio.channels[0][at + 24_000 - 48_000..at + 40_000 - 48_000];
    let late = &audio.channels[0][at + 24_000..at + 40_000];
    // The pluck of the second before was not loud any more; a period of the plucks is half a second.
    let far = early.iter().zip(late).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(far < 1e-3, "{far}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A recording of `frames` frames on two channels as `sample` has them, and what was known of it
/// just before it ended.
fn recorded(name: &str, frames: u64, sample: impl Fn(u64, usize) -> f32) -> (Take, LiveTake) {
    let dir = scratch(name);
    let (_processor, mut control) = Processor::new(Arc::new(Plan::empty(OUT_RATE as f64)));
    let recorder = Recorder::spawn(control.syncs.take().unwrap());
    let mut feed = recorder.open(48_000, 2);
    recorder.start(vec![TakeSpec { path: dir.join("take.wav"), first: 0, count: 2 }], None);
    recorder.pump();
    for n in 0..frames.div_ceil(480) {
        let block: Vec<f32> = (n * 480..(n + 1) * 480).flat_map(|i| [sample(i, 0), sample(i, 1)]).collect();
        feed.push(&block, n * 10_000_000, 0);
        recorder.pump();
    }
    let live = recorder.live(0).remove(0);
    let take = recorder.stop().remove(0).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (take, live)
}

#[test]
fn each_clipped_peak_is_kept_with_its_channel_and_side_and_known_while_it_records() {
    let sample = |i, c| match (i, c) {
        // Three samples at the top, with a ripple between them.
        (1_000 | 1_002 | 1_003, 0) => 1.0,
        // The swing back of the same note is a peak of its own.
        (1_100, 0) => -1.0,
        (4_000, 1) => 1.0,
        _ => 0.2,
    };
    let (take, live) = recorded("peaks", 4_800, sample);
    let flaw = |at, len, channel, kind| Flaw { at, len, channel, kind, touched: 0 };
    let all = [flaw(1_000, 4, 0, FlawKind::Top), flaw(1_100, 1, 0, FlawKind::Bottom), flaw(4_000, 1, 1, FlawKind::Top)];
    assert_eq!(take.flaws, all);
    assert_eq!(live.flaws, all, "the window has them before it ends");
}

#[test]
fn an_hour_of_distortion_keeps_no_more_marks_than_can_be_read() {
    // A square wave of 100 Hz for a minute: 12 000 peaks.
    let (take, _) = recorded("distorted", 48_000 * 60, |i, _| if i / 240 % 2 == 0 { 1.0 } else { -1.0 });
    assert!((4..=1_000).contains(&take.flaws.len()), "{}", take.flaws.len());
    assert_eq!(take.flaws.iter().map(Flaw::end).max(), Some(48_000 * 60), "to the end of it");
}
