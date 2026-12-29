//! Holding the mix against a finished recording (the design page's `reference`): it is heard
//! in the mix's place and as loud, the window says so, and the song goes on from where it stood.

use crate::rig::*;
use eframe::egui::{Key, Rect, pos2, vec2};
use moody_ui::ReferenceLayout;
use std::path::PathBuf;

const RATE: u32 = 48_000;

/// A tone in both channels: `(seconds, level)` one after another.
fn tone(name: &str, hz: f64, parts: &[(f64, f32)]) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let mut x = Vec::new();
    for (secs, level) in parts {
        for _ in 0..(secs * RATE as f64) as usize {
            let at = (x.len() / 2) as f64 / RATE as f64;
            let y = (at * hz * std::f64::consts::TAU).sin() as f32 * level;
            x.extend([y, y]);
        }
    }
    moody_engine::save_wav(&path, RATE, &x).unwrap();
    path
}

/// A song of a quiet tone, 12 s long, on the simulated device.
fn song(test: &str) -> Rig {
    Rig::simulated(test, vec![tone(&format!("{test}-song.wav"), 440.0, &[(12.0, 0.1)])])
}

/// A record 60 s long: 12 dB louder than the song, and its last 30 s 6 dB louder than that.
fn record(test: &str) -> PathBuf {
    tone(&format!("{test}-A record.wav"), 1000.0, &[(30.0, 0.2), (30.0, 0.4)])
}

fn read(rig: &mut Rig) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        rig.frame(vec![], NONE);
        if !rig.app.reading_reference() {
            // What was taken in shows from the next frame on.
            return rig.frame(vec![], NONE);
        }
        assert!(std::time::Instant::now() < until, "the recording was never read");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn layout(rig: &Rig) -> ReferenceLayout {
    rig.app.reference_layout().expect("the window is shown")
}

/// The song with a record on its list, the window closed again.
fn with_record(test: &str) -> Rig {
    let mut rig = song(test);
    rig.key(Key::B, SHIFT);
    let zone = layout(&rig).zone;
    rig.drop_file(&record(test), zone.center());
    read(&mut rig);
    rig.app.run_menu("view.reference");
    rig.frame(vec![], NONE);
    assert!(rig.app.reference_layout().is_none());
    rig
}

fn ref_word(rig: &Rig) -> Rect {
    rig.app.layout().pinned.and_then(|p| p.monitor).and_then(|m| m.reference).expect("Ref in the monitor's row")
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

fn says(rig: &Rig, part: &str) -> bool {
    rig.texts().iter().any(|(_, t)| t.contains(part))
}

#[test]
fn the_reference_is_heard_in_the_mix_s_place_as_loud_and_the_song_goes_on_from_where_it_stood() {
    let mut rig = with_record("reference-heard");
    rig.key(Key::Space, NONE);
    rig.wait(3.0);
    let mix = rms(&rig.listen(0.5));
    let stood = rig.cursor();
    rig.key(Key::B, SHIFT);
    assert!(rig.app.reference_heard() && !rig.app.playing(), "{}", rig.app.message());
    assert!((rig.cursor() - stood).abs() < 0.03, "the song stands still at {stood}: {}", rig.cursor());
    rig.wait(0.2);
    let heard = rig.listen(0.5);
    let gain = 20.0 * (rms(&heard) / mix).log10();
    assert!(gain.abs() < 1.0, "it is {gain:.1} dB from the mix");
    // The record's tone and not the song's: it crosses zero a thousand times a second.
    let left: Vec<f32> = heard.chunks(2).map(|c| c[0]).collect();
    let crossed = left.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!((495..=505).contains(&crossed), "{crossed} periods in half a second");
    let still = rig.cursor();
    rig.wait(1.0);
    assert_eq!(rig.cursor(), still, "the song waits");

    // The display and the bar say which one it is.
    assert!(rig.shows("REFERENCE") && says(&rig, "reference-heard-A record"), "{:?}", rig.texts());
    let (bar, back) = rig.app.reference_notice().expect("the bar over the lanes");
    assert!(rig.app.layout().lanes.contains_rect(bar), "{bar:?}");
    assert!(rig.texts_in(bar).iter().any(|t| t.contains("not the mix")), "{:?}", rig.texts_in(bar));

    // Space is the reference's now.
    rig.key(Key::Space, NONE);
    rig.wait(0.2);
    assert!(rms(&rig.listen(0.2)) < 1e-4, "stopped");
    assert!(rig.app.reference_heard() && !rig.app.playing());
    rig.key(Key::Space, NONE);
    rig.wait(0.2);
    assert!(rms(&rig.listen(0.2)) > 0.01, "and on again");

    rig.click(back.center(), NONE);
    assert!(!rig.app.reference_heard() && rig.app.playing(), "the song goes on");
    assert!(rig.app.reference_notice().is_none() && !rig.shows("REFERENCE"));
    assert!((rig.cursor() - still).abs() < 0.03, "from where it stood");
    rig.wait(1.0);
    assert!((rig.cursor() - still - 1.0).abs() < 0.1, "{} after {still}", rig.cursor());
    assert!(rig.undo_title().is_none_or(|t| !t.to_lowercase().contains("reference")), "no undo step");
}

#[test]
fn a_song_that_stood_still_still_stands_after_the_reference_and_one_moved_meanwhile_goes_on_from_there() {
    let mut rig = with_record("reference-still");
    rig.playhead_to(2.0);
    rig.click(ref_word(&rig).center(), NONE);
    assert!(rig.app.reference_heard());
    rig.wait(0.5);
    rig.click(ref_word(&rig).center(), NONE);
    rig.wait(0.5);
    assert!(!rig.app.reference_heard() && !rig.app.playing());
    assert!((rig.cursor() - 2.0).abs() < 1e-6);

    rig.key(Key::Space, NONE);
    rig.wait(1.0);
    rig.key(Key::B, SHIFT);
    rig.playhead_to(6.0);
    rig.key(Key::B, SHIFT);
    rig.wait(1.0);
    assert!(rig.app.playing() && (rig.cursor() - 7.0).abs() < 0.15, "{}", rig.cursor());
    rig.key(Key::Space, NONE);
    assert!((rig.cursor() - 6.0).abs() < 1e-6, "Space returns to where it was put");
}

#[test]
fn ref_without_a_recording_opens_the_window_and_one_dropped_there_is_no_track() {
    let mut rig = song("reference-empty");
    rig.click(ref_word(&rig).center(), NONE);
    assert!(!rig.app.reference_heard());
    let zone = layout(&rig).zone;
    assert!(layout(&rig).wave.is_none());
    rig.drop_file(&record("reference-empty"), zone.center());
    read(&mut rig);
    assert_eq!(rig.tracks().len(), 1, "not imported");
    let shown = layout(&rig);
    assert_eq!(shown.rows.len(), 1);
    // Its loudest half is where it begins.
    assert!(rig.shows("0:30 – 1:00"), "{:?}", rig.texts_in(zone));
    assert!(says(&rig, "LUFS"));
    assert!(rig.texts_cut_in_task("Reference").is_empty(), "{:?}", rig.texts_cut_in_task("Reference"));

    // Its two words hear one or the other; the song's loudness is not known yet.
    rig.click(shown.words[1].center(), NONE);
    assert!(rig.app.reference_heard() && says(&rig, "play the mix a moment"));
    rig.click(shown.words[0].center(), NONE);
    assert!(!rig.app.reference_heard());

    rig.click(shown.words[1].center(), NONE);
    rig.click(layout(&rig).rows[0].remove.center(), NONE);
    assert!(layout(&rig).rows.is_empty() && !rig.app.reference_heard(), "nothing is left to hear");
}

#[test]
fn a_right_click_on_ref_shows_the_window_and_hides_it() {
    let mut rig = song("reference-right");
    rig.right_click(ref_word(&rig).center(), NONE);
    assert!(rig.app.reference_layout().is_some());
    rig.right_click(ref_word(&rig).center(), NONE);
    assert!(rig.app.reference_layout().is_none());
    rig.open_mixer();
    let button = rig.mixer().monitor.buttons[4];
    assert!(rig.texts_in(button).iter().any(|t| t == "Ref"));
    rig.right_click(button.center(), NONE);
    assert!(rig.app.reference_layout().is_some());
}

#[test]
fn a_drag_over_the_waveform_chooses_the_passage_and_the_project_keeps_it() {
    let test = "reference-passage";
    let mut rig = song(test);
    rig.app.session_mut();
    rig.key(Key::B, SHIFT);
    let zone = layout(&rig).zone;
    rig.drop_file(&record(test), zone.center());
    read(&mut rig);
    let wave = layout(&rig).wave.unwrap();
    let x = |secs: f32| pos2(wave.left() + wave.width() * secs / 60.0, wave.center().y);
    rig.drag(x(12.0), x(24.0), NONE);
    assert!(rig.shows("0:12 – 0:24"), "{:?}", rig.texts_in(zone));
    // Escape takes a drag back, and a press that does not move is none.
    rig.press(x(40.0), NONE);
    rig.move_to(x(50.0), NONE);
    assert!(rig.shows("0:40 – 0:50"), "{:?}", rig.texts_in(zone));
    rig.key(Key::Escape, NONE);
    rig.release(x(50.0), NONE);
    rig.click(x(5.0), NONE);
    assert!(rig.shows("0:12 – 0:24"), "{:?}", rig.texts_in(zone));
    read(&mut rig);

    let folder = scratch(test).join("Kept");
    rig.app.run_menu_with("project.save", serde_json::json!({ "path": folder }));
    rig.wait(5.0);
    drop(rig);
    let mut rig = Rig::reopen(test, &folder);
    assert!(rig.app.reference_layout().is_some(), "the window is where it was");
    read(&mut rig);
    assert!(rig.shows("0:12 – 0:24"), "{:?}", rig.texts());
}

#[test]
fn a_recording_goes_back_to_the_mix_first() {
    let mut rig = with_record("reference-record");
    rig.arm(0, 1);
    rig.key(Key::B, SHIFT);
    assert!(rig.app.reference_heard());
    rig.key(Key::R, NONE);
    assert!(rig.app.recording() && !rig.app.reference_heard(), "{}", rig.app.message());
    rig.key(Key::B, SHIFT);
    assert!(!rig.app.reference_heard() && rig.app.recording(), "not while recording");
    assert!(rig.app.message().contains("not while recording"), "{}", rig.app.message());
}

#[test]
fn a_file_that_is_no_recording_does_not_stay_on_the_list_and_one_gone_is_said_to_be() {
    let test = "reference-gone";
    let mut rig = song(test);
    rig.key(Key::B, SHIFT);
    let zone = layout(&rig).zone;
    let text = scratch(test).with_extension("txt");
    std::fs::write(&text, "no sound").unwrap();
    rig.drop_file(&text, zone.center());
    read(&mut rig);
    assert!(layout(&rig).rows.is_empty(), "{}", rig.app.message());
    assert!(rig.app.message().contains("cannot be read"), "{}", rig.app.message());

    let file = record(test);
    rig.drop_file(&file, zone.center());
    read(&mut rig);
    std::fs::remove_file(&file).unwrap();
    // Asked for again with another passage.
    let wave = layout(&rig).wave.unwrap();
    rig.drag(wave.left_center() + vec2(20.0, 0.0), wave.left_center() + vec2(120.0, 0.0), NONE);
    read(&mut rig);
    assert!(rig.shows("not there") && rig.app.message().contains("not there"), "{}", rig.app.message());
    rig.key(Key::B, SHIFT);
    assert!(!rig.app.reference_heard());
}

#[test]
fn practising_goes_back_to_the_mix_and_the_reference_ends_the_practice() {
    let mut rig = with_record("reference-practice");
    rig.app.session_mut().view_mut().cursor = 1.0;
    rig.app.session_mut().view_mut().range = Some((2.0, 4.0));
    rig.key(Key::B, SHIFT);
    assert!(rig.app.reference_heard(), "{}", rig.app.message());
    rig.key(Key::L, SHIFT);
    assert!(rig.app.practising() && !rig.app.reference_heard(), "{}", rig.app.message());
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while rig.app.counting_in().is_none() {
        assert!(std::time::Instant::now() < until, "it never began: {}", rig.app.message());
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.wait(0.01);
    }
    rig.wait(0.5);
    rig.key(Key::B, SHIFT);
    assert!(!rig.app.practising() && rig.app.reference_heard(), "{}", rig.app.message());
    // The song is itself again, and stands where the practice began.
    rig.key(Key::B, SHIFT);
    rig.wait(0.2);
    assert!(!rig.app.practising() && !rig.app.reference_heard() && !rig.app.playing());
    assert_eq!(rig.cursor(), 1.0);
}
