//! Places of a recording touched up (`#touchup`): what is played is the repair, and the file and
//! every other sample stay as they were recorded.

use crate::hear::{hear, rms_db};
use moody_engine::{Audio, AudioCache, KernelCache, Media, Quality, compile, render};
use moody_model::*;
use std::f64::consts::TAU;

const RATE: u32 = 48_000;

/// A low E that rings: its overtones a little sharp as a string's are, each dying away.
fn string(secs: f64, peak: f64) -> Vec<f32> {
    let x = |n: usize| {
        let t = n as f64 / RATE as f64;
        let part = |k: f64| (TAU * 82.4 * k * (1.0 + 6e-5 * k * k) * t + k).sin() * (-t * (0.6 + 0.25 * k)).exp() / k;
        (1..=16).map(|k| part(k as f64)).sum::<f64>() * (t / 0.1).min(1.0)
    };
    let sound: Vec<f64> = (0..(secs * RATE as f64) as usize).map(x).collect();
    let most = sound.iter().fold(0.0f64, |a, b| a.max(b.abs()));
    sound.iter().map(|s| (s / most * peak) as f32).collect()
}

/// A song that plays a file of `channels`, which went wrong at `flaws`.
fn song(path: &str, channels: &[Vec<f32>], flaws: Vec<Flaw>) -> (Project, SourceId) {
    let mut project = Project::new();
    let frames = channels[0].len() as u64;
    let source =
        Source { id: SourceId::new(), path: path.into(), hash: "s".into(), rate: RATE, channels: channels.len() as u16, frames };
    let mut track = Track::new("Guitar");
    track.lanes[0].items.push(Item::new(source.id, 0.0, 0.0, frames as f64 / RATE as f64));
    (project.tracks, project.flaws) = (vec![track], Flaws::from([(source.id, flaws)]));
    let id = source.id;
    project.sources.push(source);
    (project, id)
}

/// The peaks of `sound` over full scale, as the recorder marks them, and the sound cut off there.
fn clip(sound: &[f32]) -> (Vec<f32>, Vec<Flaw>) {
    let mut flaws: Vec<Flaw> = Vec::new();
    for (n, s) in sound.iter().enumerate().filter(|(_, s)| s.abs() >= 1.0) {
        match flaws.last_mut().filter(|f| f.end() + 48 >= n as u64) {
            Some(last) => last.len = n as u64 + 1 - last.at,
            None => {
                let kind = if *s > 0.0 { FlawKind::Top } else { FlawKind::Bottom };
                flaws.push(Flaw { at: n as u64, len: 1, channel: 0, kind, touched: 0 });
            }
        }
    }
    (sound.iter().map(|s| s.clamp(-1.0, 1.0)).collect(), flaws)
}

fn hole(at: u64, len: u64) -> Flaw {
    Flaw { at, len, channel: 0, kind: FlawKind::Input, touched: 0 }
}

fn touch(project: &mut Project, which: impl Fn(&Flaw) -> bool, on: bool) {
    let flaws = project.flaws.values_mut().flatten().filter(|f| which(f));
    flaws.for_each(|f| f.touched = if on { TOUCH_UP } else { 0 });
}

/// How far `got` is from `real` in `range`, in dB under how loud `real` is there.
fn error_db(got: &[f32], real: &[f32], range: std::ops::Range<usize>) -> f64 {
    let off: Vec<f32> = range.clone().map(|n| got[n] - real[n]).collect();
    rms_db(&off) - rms_db(&real[range])
}

#[test]
fn a_touched_up_take_plays_the_repair_and_put_back_it_is_what_was_recorded() {
    let real = string(2.0, 1.4);
    let (cut, mut flaws) = clip(&real);
    let mut cut = cut;
    cut[60_000..60_480].fill(0.0);
    flaws.push(hole(60_000, 480));
    let (mut project, id) = song("g.wav", &[cut.clone()], flaws.clone());
    let mut media = Media::new();
    media.insert(id, Audio::new(RATE, vec![cut.clone()]));
    assert!(media.mend(&project).is_empty(), "nothing is asked for");

    touch(&mut project, |_| true, true);
    let changed = media.mend(&project);
    assert_eq!(changed.len(), 1);
    let now = media.get(id).unwrap().clone();
    let first = flaws[0].at as usize..flaws[0].end() as usize;
    assert!(error_db(&now.channels[0], &real, first.clone()) < -25.0);
    let most = now.channels[0].iter().fold(0.0f32, |a, b| a.max(b.abs()));
    assert!(most > 1.05, "a peak is over full scale again: {most}");
    assert!(error_db(&now.channels[0], &real, 60_000..60_480) < -12.0);
    let told = |n: usize| changed[0].1.iter().any(|r| r.contains(&n));
    assert!((0..cut.len()).all(|n| now.channels[0][n] == cut[n] || told(n)), "nothing else changes");
    assert!(media.mend(&project).is_empty(), "it is so already");

    // What is played is the repair.
    let plan = compile(&project, &media, RATE as f64, Quality::Offline, &mut KernelCache::default());
    let heard = render(plan.into(), 0.0, 2.0);
    let level = heard[2 * first.start] / now.channels[0][first.start];
    assert!(first.clone().all(|n| (heard[2 * n] - now.channels[0][n] * level).abs() < 1e-5));

    // One of them alone goes back.
    touch(&mut project, |f| !f.kind.clipped(), false);
    media.mend(&project);
    assert_eq!(media.get(id).unwrap().channels[0][60_100], 0.0);
    assert_ne!(media.get(id).unwrap().channels[0][first.start], cut[first.start]);
    touch(&mut project, |_| true, false);
    assert!(!media.mend(&project).is_empty());
    assert!(media.get(id).unwrap().channels[0] == cut);
}

#[test]
fn the_file_is_never_written_and_a_long_take_stays_mapped() {
    let dir = tempfile::tempdir().unwrap();
    let cache = AudioCache::new(&dir.path().join("cache"));
    let sound = string(0.5, 0.5);
    let mut cut = sound.clone();
    cut[9_000..9_240].fill(0.0);
    // One channel is mapped as it lies, two from the cache.
    for channels in [1, 2] {
        let name = format!("{channels}.wav");
        let path = dir.path().join(&name);
        let spec = hound::WavSpec { channels, sample_rate: RATE, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        cut.iter().for_each(|s| (0..channels).for_each(|_| writer.write_sample(*s).unwrap()));
        writer.finalize().unwrap();
        let before = std::fs::read(&path).unwrap();
        let (mut project, id) = song(&name, &vec![cut.clone(); channels as usize], vec![hole(9_000, 240)]);
        project.sources[0].hash = format!("h{channels}");
        touch(&mut project, |_| true, true);
        let mut media = Media::new();
        assert!(media.open(&project, dir.path(), &cache).is_empty());
        let now = media.get(id).unwrap().clone();
        assert_eq!(now.mapped(), cfg!(target_endian = "little"));
        for channel in &now.channels {
            assert!(error_db(channel, &sound, 9_000..9_240) < -12.0);
            assert!(channel[..8_000] == cut[..8_000]);
        }
        assert!(std::fs::read(&path).unwrap() == before);
        touch(&mut project, |_| true, false);
        media.mend(&project);
        assert!(media.get(id).unwrap().channels.iter().all(|c| *c == cut));
        // Opened again, the cache holds what was recorded.
        let mut media = Media::new();
        media.open(&project, dir.path(), &cache);
        assert!(media.get(id).unwrap().channels.iter().all(|c| *c == cut));
    }
}

#[test]
fn a_frozen_track_is_out_of_date_once_a_place_in_it_is_touched_up() {
    let (mut project, _) = song("g.wav", &[vec![0.0; 48_000]], vec![hole(9_000, 240)]);
    let key = |p: &Project| moody_engine::freeze::key(p, &p.tracks[0]);
    let before = key(&project);
    touch(&mut project, |_| true, true);
    assert_ne!(key(&project), before);
    touch(&mut project, |_| true, false);
    assert_eq!(key(&project), before);
}

/// For the ear: `target/tmp/listen/touch_up/`, a string that clipped and one with holes, each as
/// it should be, as it was recorded, and touched up.
#[test]
fn a_clipped_string_and_one_with_holes_before_and_after() {
    let clipped = string(3.0, 1.5);
    let gapped = string(3.0, 0.7);
    let (cut, flaws) = clip(&clipped);
    let holes: Vec<Flaw> = [(0.5, 0.005), (1.0, 0.011), (1.6, 0.03), (2.2, 0.05)]
        .map(|(at, len): (f64, f64)| hole((at * RATE as f64) as u64, (len * RATE as f64) as u64))
        .into();
    let mut silent = gapped.clone();
    holes.iter().for_each(|h| silent[h.at as usize..h.end() as usize].fill(0.0));
    for (name, real, recorded, flaws) in [("clipped", clipped, cut, flaws), ("holes", gapped, silent, holes)] {
        let (mut project, id) = song("g.wav", std::slice::from_ref(&recorded), flaws.clone());
        touch(&mut project, |_| true, true);
        let mut media = Media::new();
        media.insert(id, Audio::new(RATE, vec![recorded.clone()]));
        media.mend(&project);
        let now = &media.get(id).unwrap().channels[0];
        // 6 dB down, so that a file has room for the peaks.
        let stereo = |x: &[f32]| x.iter().flat_map(|s| [*s * 0.5; 2]).collect::<Vec<f32>>();
        for (kind, x) in [("real", &real[..]), ("recorded", &recorded[..]), ("touched-up", now)] {
            hear("touch_up", &format!("{name}-{kind}"), &stereo(x), RATE);
        }
        for f in &flaws {
            let at = f.at as usize..f.end() as usize;
            let (before, after) = (error_db(&recorded, &real, at.clone()), error_db(now, &real, at));
            assert!(after < -40.0, "{name} at {}: {before:.1} dB before, {after:.1} after", f.at);
        }
    }
}
