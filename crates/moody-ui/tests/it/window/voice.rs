//! Voice commands: what a spoken word does, heard by a second microphone (simulated) while a
//! track records. The clips are moody-analysis' (`tests/files/voice`).

use super::*;
/// One armed track with an item from 0 to 3 s, stopped at 1 s, listening.
pub(crate) fn listening(test: &str) -> Rig {
    listening_with(test, "never")
}

/// As `listening`, with "Moody" first as `name` says; the simulated input is the only one
/// there is, and records too.
fn listening_with(test: &str, name: &str) -> Rig {
    let settings = format!("voice_name = \"{name}\"\n");
    let mut rig =
        Rig::open_on(test, vec![flat(&format!("{test}.wav"), 0.1)], None, Some(&settings), Some(moody_engine::Drive::Stepped));
    let id = rig.tracks()[0].id;
    rig.app.session_mut().set_armed(&[(id, true)]);
    rig.app.session_mut().view_mut().cursor = 1.0;
    rig.key(Key::V, CMD | SHIFT);
    rig.wait(0.1);
    rig.wait(0.1);
    assert!(rig.app.voice_hears(), "{}", rig.app.message());
    rig
}

/// A clip as the simulated microphone hears it.
pub(crate) fn sound_of(name: &str) -> Vec<f32> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../moody-analysis/tests/files/voice").join(format!("{name}.wav"));
    let bytes = std::fs::read(path).expect("the clip is there");
    let clip: Vec<f32> = bytes[44..].as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b) as f32 / 32_768.0).collect();
    // From the clip's 16 kHz to the device's 48.
    (0..(clip.len() - 1) * 3).map(|i| clip[i / 3] + (clip[i / 3 + 1] - clip[i / 3]) * (i % 3) as f32 / 3.0).collect()
}

/// Says a clip and gives it the time to be heard.
fn say(rig: &mut Rig, name: &str) {
    let sound = sound_of(name);
    rig.app.sim_say(&sound);
    let secs = sound.len() as f64 / 48_000.0 + 0.9;
    run(rig, secs);
}

fn run(rig: &mut Rig, secs: f64) {
    for _ in 0..(secs / 0.1).round() as usize {
        rig.wait(0.1);
    }
}

pub(crate) fn says(rig: &mut Rig, text: &str) -> bool {
    rig.texts().iter().any(|(_, t)| t == text)
}

#[test]
fn stop_keeps_the_take_without_the_word_and_goes_back_to_where_it_began() {
    let mut rig = listening("voice-stop");
    let lanes = rig.shape(0).len();
    say(&mut rig, "record");
    assert!(rig.app.recording(), "{}", rig.app.message());
    run(&mut rig, 4.0);
    let before = rig.cursor();
    say(&mut rig, "stop");
    settle(&mut rig);
    assert!(!rig.app.recording() && !rig.app.playing());
    assert_eq!(rig.shape(0).len(), lanes + 1, "{}", rig.app.message());
    let end = rig.shape(0)[1][0].1;
    assert!(end > before - 0.4 && end < before + 0.1, "the take ends where the word began, {before:.2}, not at {end:.2}");
    assert!((rig.cursor() - 1.0).abs() < 0.01, "back at the start: {}", rig.cursor());
    assert!(says(&mut rig, "Take 2 kept"), "{}", rig.app.message());
}

#[test]
fn pause_keeps_the_take_and_stays_where_it_was_said() {
    let mut rig = listening("voice-pause");
    rig.key(Key::R, NONE);
    run(&mut rig, 4.0);
    let before = rig.cursor();
    say(&mut rig, "pause");
    settle(&mut rig);
    assert!(!rig.app.recording());
    assert!((rig.cursor() - before).abs() < 0.4, "{} is not where it was said, {before}", rig.cursor());
}

#[test]
fn again_drops_the_try_and_take_it_back_brings_it_back() {
    let mut rig = listening("voice-again");
    let lanes = rig.shape(0).len();
    rig.key(Key::R, NONE);
    run(&mut rig, 4.0);
    say(&mut rig, "again");
    assert!(rig.app.recording(), "{}", rig.app.message());
    assert_eq!(rig.shape(0).len(), lanes, "nothing landed");
    assert!(rig.app.message().contains("Dropped. Try 2, from bar 1"), "{}", rig.app.message());
    say(&mut rig, "take-it-back");
    settle(&mut rig);
    assert!(!rig.app.recording());
    assert_eq!(rig.shape(0).len(), lanes + 1, "{}", rig.app.message());
}

#[test]
fn another_take_keeps_this_one_and_records_the_next_from_the_same_place() {
    let mut rig = listening("voice-another");
    let lanes = rig.shape(0).len();
    rig.key(Key::R, NONE);
    run(&mut rig, 4.0);
    say(&mut rig, "another-take");
    assert!(rig.app.recording(), "{}", rig.app.message());
    assert_eq!(rig.shape(0).len(), lanes + 1, "the first is kept");
    run(&mut rig, 4.0);
    say(&mut rig, "stop");
    settle(&mut rig);
    assert_eq!(rig.shape(0).len(), lanes + 2, "{}", rig.app.message());
    let (a, b) = (rig.shape(0)[1][0].0, rig.shape(0)[2][0].0);
    assert!((a - b).abs() < 0.05, "both from the same place: {a} and {b}");
}

#[test]
fn from_nine_to_seventeen_sets_the_range_and_no_range_clears_it() {
    let mut rig = listening("voice-range");
    say(&mut rig, "from-nine-to-seventeen");
    // 120 a minute, in fours.
    let (start, end) = (16.0, 32.0);
    let range = rig.app.session().view().range.expect("a range");
    assert!((range.0 - start).abs() < 1e-6 && (range.1 - end).abs() < 1e-6, "{range:?}");
    assert!((rig.cursor() - start).abs() < 1e-6);
    say(&mut rig, "no-range");
    assert_eq!(rig.app.session().view().range, None);
}

#[test]
fn play_plays_the_take_just_made_and_go_back_goes_to_where_it_began() {
    let mut rig = listening("voice-play");
    rig.key(Key::R, NONE);
    run(&mut rig, 4.0);
    say(&mut rig, "pause");
    settle(&mut rig);
    assert!(rig.cursor() > 1.5);
    say(&mut rig, "play");
    assert!(rig.app.playing() && !rig.app.recording());
    assert!(rig.cursor() < 3.0, "from where the take began, not {}", rig.cursor());
    say(&mut rig, "stop");
    assert!(!rig.app.playing());
    rig.app.session_mut().view_mut().cursor = 9.0;
    say(&mut rig, "go-back");
    assert!((rig.cursor() - 1.0).abs() < 0.01, "{}", rig.cursor());
}

#[test]
fn while_recording_only_the_few_words_count() {
    let mut rig = listening("voice-few");
    rig.key(Key::R, NONE);
    run(&mut rig, 3.0);
    say(&mut rig, "from-nine-to-seventeen");
    say(&mut rig, "next-track");
    assert!(rig.app.recording());
    assert_eq!(rig.app.session().view().range, None);
    assert!(says(&mut rig, "Not while recording"));
    say(&mut rig, "we-could-stop-here-for-today");
    assert!(rig.app.recording(), "a sentence is no command");
}

#[test]
fn a_track_that_records_the_microphone_that_listens_needs_moody_first() {
    let mut rig = listening_with("voice-named", "singing");
    rig.key(Key::R, NONE);
    run(&mut rig, 3.0);
    say(&mut rig, "stop");
    assert!(rig.app.recording(), "a sung stop stops nothing");
    say(&mut rig, "moody-stop");
    assert!(!rig.app.recording(), "{}", rig.app.message());
}

#[test]
fn it_listens_only_while_a_track_is_armed_and_the_sign_turns_it_off() {
    let mut rig = listening("voice-armed");
    let id = rig.tracks()[0].id;
    rig.app.session_mut().set_armed(&[(id, false)]);
    rig.wait(0.1);
    assert!(!rig.app.voice_hears());
    rig.app.session_mut().set_armed(&[(id, true)]);
    rig.wait(0.1);
    assert!(rig.app.voice_hears());
    let sign = rig.app.layout().bar.voice;
    rig.click(sign.center(), NONE);
    rig.wait(0.1);
    assert!(!rig.app.voice_hears());
    say(&mut rig, "record");
    assert!(!rig.app.recording());
}

/// A result of Moody's (`agent_jobs.rs`) that waits to be heard.
#[test]
fn keep_it_keeps_a_result_that_waits_and_without_one_does_nothing() {
    use super::agent::{connected, name, run as call, say as ask, until};
    use super::agent_jobs::Turn::{Does, Says};
    let mut rig = listening("voice-keep");
    say(&mut rig, "keep-it");
    assert!(!says(&mut rig, "keep it"), "nothing waits");
    let track = name(&rig, 0);
    let job = serde_json::json!({ "name": "A level", "task": "do it", "track": track, "from_bar": 2, "to_bar": 3 });
    let louder = Does(vec![call("track.set_gain", serde_json::json!({ "db": -4.0 }), &[&track], "The level")]);
    let parts =
        vec![("balance it", vec![Does(vec![("job", job)]), Says("On it.")]), ("A level", vec![louder, Says("Down 4 dB.")])];
    connected(&mut rig, super::agent_jobs::crew(parts, Default::default()));
    ask(&mut rig, "balance it");
    until(&mut rig, "Down 4 dB.");
    let gain = |rig: &Rig| rig.app.session().project().tracks[0].props.gain_db;
    rig.wait(0.1);
    assert!(says(&mut rig, "next one"), "the strip shows the words that answer it");
    assert_eq!(gain(&rig), 0.0);
    say(&mut rig, "keep-it");
    assert_eq!(gain(&rig), -4.0, "{}", rig.app.message());
}

#[test]
fn all_words_opens_settings_with_every_word_and_the_microphone() {
    let mut rig = listening("voice-all");
    rig.frame(vec![], NONE);
    let (at, _) = rig.texts().into_iter().find(|(_, t)| t == "All words").expect("the strip has it");
    rig.click(at.center(), NONE);
    rig.frame(vec![], NONE);
    assert!(rig.app.settings_layout().is_some());
    rig.look("settings");
    for text in ["WHAT YOU CAN SAY", "again, redo", "Drops this try and records again from the same place", "The computer’s own"]
    {
        assert!(says(&mut rig, text), "{text} is not there: {:?}", rig.texts().into_iter().map(|(_, t)| t).collect::<Vec<_>>());
    }
}
