//! Real recording and the metronome, fed synthetic buffers: no device is opened here.

use moody_comps_spike::rec::*;
use std::path::PathBuf;

fn ramp(n: usize) -> Vec<f32> {
    (0..n).map(|i| i as f32).collect()
}

#[test]
fn a_resampler_fed_in_chunks_gives_what_it_gives_fed_at_once() {
    let x: Vec<f32> = (0..10_000).map(|i| (i as f32 * 0.01).sin()).collect();
    for (from, to) in [(48_000.0, 24_000.0), (44_100.0, 24_000.0), (16_000.0, 24_000.0)] {
        let mut whole = Vec::new();
        Resampler::new(from, to).feed(&x, &mut whole);
        let mut parts = Vec::new();
        let mut r = Resampler::new(from, to);
        for chunk in x.chunks(37) {
            r.feed(chunk, &mut parts);
        }
        assert_eq!(whole.len(), parts.len(), "{from} to {to}");
        assert!(whole.iter().zip(&parts).all(|(a, b)| (a - b).abs() < 1e-5), "{from} to {to}");
    }
}

#[test]
fn from_48_to_24_khz_a_ramp_is_half_as_long_and_still_straight() {
    let mut out = Vec::new();
    Resampler::new(48_000.0, 24_000.0).feed(&ramp(4800), &mut out);
    assert_eq!(out.len(), 2400);
    assert!(out.iter().enumerate().all(|(i, v)| *v == 2.0 * i as f32));
    let mut up = Vec::new();
    Resampler::new(16_000.0, 24_000.0).feed(&ramp(1600), &mut up);
    assert!((up.len() as i64 - 2400).abs() <= 2, "{}", up.len());
    assert!((up[3] - 2.0).abs() < 1e-5, "between samples by a straight line: {}", up[3]);
}

#[test]
fn at_the_same_rate_the_samples_pass_through() {
    let mut out = Vec::new();
    let mut r = Resampler::new(24_000.0, 24_000.0);
    r.feed(&ramp(100), &mut out);
    r.feed(&ramp(100), &mut out);
    assert_eq!(&out[..99], &ramp(99)[..]);
    assert_eq!(out.len(), 199, "the last sample waits for the next chunk");
}

#[test]
fn the_first_channel_of_interleaved_frames_is_what_is_kept() {
    let mut out = Vec::new();
    first_channel(&[1.0, 9.0, 2.0, 9.0, 3.0, 9.0], 2, &mut out);
    first_channel(&[4.0, 5.0], 1, &mut out);
    assert_eq!(out, vec![1.0, 2.0, 3.0, 4.0, 5.0]);
}

#[test]
fn a_take_captured_before_what_was_heard_with_it_is_placed_that_much_earlier() {
    // The output plays bar 2 (4 s) at 10 s on the host clock; the first input sample was
    // captured 25 ms before that: the latencies of the input and the output together.
    let anchor = Some((10_000_000_000u128, 4.0));
    let t = place(Some(9_975_000_000), anchor, 4.0);
    assert!((t - (4.0 - 0.025 - EXTRA_LATENCY)).abs() < 1e-9, "{t}");
    // Captured later, during playback: later on the timeline by as much.
    let t = place(Some(12_000_000_000), anchor, 4.0);
    assert!((t - (6.0 - EXTRA_LATENCY)).abs() < 1e-9, "{t}");
}

#[test]
fn without_an_output_or_a_first_sample_a_take_starts_where_it_was_started() {
    assert_eq!(place(Some(5), None, 3.0), 3.0 - EXTRA_LATENCY);
    assert_eq!(place(None, Some((5, 1.0)), 3.0), 3.0 - EXTRA_LATENCY);
}

#[test]
fn a_take_lies_on_the_timeline_after_silence_up_to_where_it_was_played() {
    let s = on_timeline(&[1.0, 2.0, 3.0], 10.0, 0.5);
    assert_eq!(s, vec![0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0]);
    assert_eq!(on_timeline(&[1.0, 2.0, 3.0], 10.0, -0.1), vec![2.0, 3.0], "before zero is cut off");
    assert!(on_timeline(&[1.0], 10.0, -5.0).is_empty());
}

#[test]
fn only_zeros_count_as_silence() {
    assert!(is_silent(&[0.0; 64]));
    assert!(!is_silent(&[0.0, 1e-6, 0.0]));
}

#[test]
fn from_inside_a_bar_a_step_back_lands_on_its_start_and_a_step_on_on_the_next_line() {
    assert_eq!(step_bars(5.0, -1, 2.0, 0.0, 0.0), 4.0);
    assert_eq!(step_bars(5.0, 1, 2.0, 0.0, 0.0), 6.0);
    assert_eq!(step_bars(4.0, -1, 2.0, 0.0, 0.0), 2.0, "on a line: a bar back");
    assert_eq!(step_bars(4.0, 1, 2.0, 0.0, 0.0), 6.0);
    assert_eq!(step_bars(5.0, 4, 2.0, 0.0, 0.0), 12.0);
    assert_eq!(step_bars(1.0, -4, 2.0, 0.0, 0.0), 0.0, "never before zero");
    assert_eq!(step_bars(3.0, -1, 2.0, 1.0, 0.0), 1.0, "bar lines counted from the origin");
}

#[test]
fn while_playing_a_step_back_just_after_a_line_goes_past_it() {
    assert_eq!(step_bars(4.1, -1, 2.0, 0.0, 0.0), 4.0);
    assert_eq!(step_bars(4.1, -1, 2.0, 0.0, GRACE), 2.0);
    assert_eq!(step_bars(4.5, -1, 2.0, 0.0, GRACE), 4.0, "beyond the grace: the line it is past");
}

/// Where each tick starts, in frames, and how loud it gets.
fn ticks(out: &[f32], rate: f64) -> Vec<(usize, f32)> {
    let len = (TICK * rate) as usize;
    let mut found: Vec<(usize, f32)> = Vec::new();
    for (i, v) in out.iter().enumerate() {
        if *v == 0.0 {
            continue;
        }
        match found.last_mut() {
            Some((at, peak)) if i < *at + len + 2 => *peak = peak.max(v.abs()),
            _ => found.push((i.saturating_sub(1), v.abs())),
        }
    }
    found
}

#[test]
fn the_click_ticks_on_every_beat_and_nowhere_else_higher_on_the_bar() {
    let rate = 1000.0;
    let mut out = vec![0.0; 4000];
    // From 0.75 s: beats at 1.0, 1.5, ... and bars (four beats of 0.5 s) at 2.0 and 4.0.
    click_into(&mut out, rate, 0.75, 0.5, 4, 0.0);
    let found = ticks(&out, rate);
    let at: Vec<usize> = found.iter().map(|t| t.0).collect();
    assert_eq!(at, vec![250, 750, 1250, 1750, 2250, 2750, 3250, 3750]);
    let loud: Vec<bool> = found.iter().map(|t| t.1 > 0.35).collect();
    assert_eq!(loud, vec![false, false, true, false, false, false, true, false]);
    assert!(out.iter().all(|v| v.abs() <= 0.5));
}

#[test]
fn the_click_is_the_same_rendered_in_one_buffer_or_in_many() {
    let rate = 48_000.0;
    let mut whole = vec![0.0; 96_000];
    click_into(&mut whole, rate, 1.9, 0.5, 4, 0.0);
    let mut parts = vec![0.0; 96_000];
    for (k, chunk) in parts.chunks_mut(512).enumerate() {
        click_into(chunk, rate, 1.9 + (k * 512) as f64 / rate, 0.5, 4, 0.0);
    }
    assert!(whole.iter().zip(&parts).all(|(a, b)| (a - b).abs() < 1e-4));
}

#[test]
fn a_take_is_written_as_it_comes_at_the_rate_of_the_device() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a_take_is_written_as_it_comes_at_the_rate_of_the_device");
    let _ = std::fs::remove_dir_all(&dir);
    let path = wav_path(&dir, "Lead vocal", 3);
    assert!(path.file_name().unwrap().to_string_lossy().ends_with("-lead-vocal-3.wav"), "{path:?}");
    let input: Vec<f32> = (0..9600).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
    let mut take = Take::new(48_000.0, 24_000.0, Some(path.clone()));
    for chunk in input.chunks(480) {
        take.feed(chunk);
    }
    // Before it is finished, the file already says how long it is.
    let reader = hound::WavReader::open(&path).unwrap();
    assert_eq!(reader.duration(), 9600);
    assert_eq!(take.peaks.len(), 20, "a peak every 10 ms");
    let (samples, written, error) = take.finish();
    assert_eq!((written, error), (Some(path.clone()), None));
    assert_eq!(samples.len(), 4800, "at the project's rate");
    let mut reader = hound::WavReader::open(&path).unwrap();
    assert_eq!(reader.spec().sample_rate, 48_000);
    assert_eq!(reader.spec().channels, 1);
    let back: Vec<f32> = reader.samples::<f32>().map(Result::unwrap).collect();
    assert_eq!(back, input);
}

#[test]
fn a_take_that_cannot_write_its_file_still_records_and_says_why() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("a_take_that_cannot_write_its_file_still_records_and_says_why");
    std::fs::create_dir_all(&dir).unwrap();
    // A file where the folder should be.
    let blocker = dir.join("blocked");
    std::fs::write(&blocker, b"").unwrap();
    let mut take = Take::new(24_000.0, 24_000.0, Some(blocker.join("x.wav")));
    take.feed(&[0.5; 1000]);
    let (samples, _, error) = take.finish();
    assert_eq!(samples.len(), 999);
    assert!(error.is_some());
}
