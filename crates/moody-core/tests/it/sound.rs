//! Which window has the sound (`sound`): two songs open, each in a Moody of its own.

use crate::scratch;
use moody_core::sound::{Answer, Doing, Holder, Wants, Window};
use std::fs;
use std::process::{Command, Stdio};

fn holder(song: &str, doing: Doing) -> Holder {
    Holder { song: song.into(), doing }
}

#[test]
fn the_sound_goes_to_the_window_in_front_once_the_other_let_go() {
    let dir = scratch("sound_front");
    let (verse, chorus) = (Window::join(&dir, "Verse").unwrap(), Window::join(&dir, "Chorus").unwrap());
    assert_eq!(verse.wants(Wants::Front).unwrap(), Answer::Yes);
    assert_eq!(chorus.elsewhere().unwrap(), Some(holder("Verse", Doing::Idle)));

    assert_eq!(chorus.wants(Wants::Front).unwrap(), Answer::Soon(holder("Verse", Doing::Idle)));
    assert!(verse.asked().unwrap() && !chorus.has().unwrap(), "the device is still open there");
    assert!(!verse.doing(Doing::Playing).unwrap(), "it does not begin what it would have to stop");
    verse.let_go().unwrap();
    assert!(chorus.has().unwrap() && !verse.has().unwrap());
    assert_eq!(verse.elsewhere().unwrap(), Some(holder("Chorus", Doing::Idle)));
}

#[test]
fn a_song_that_plays_keeps_the_sound_until_the_other_plays() {
    let dir = scratch("sound_plays");
    let (verse, chorus) = (Window::join(&dir, "Verse").unwrap(), Window::join(&dir, "Chorus").unwrap());
    verse.wants(Wants::Play).unwrap();
    assert!(verse.doing(Doing::Playing).unwrap());
    let playing = holder("Verse", Doing::Playing);
    assert_eq!(chorus.wants(Wants::Front).unwrap(), Answer::No(playing.clone()));
    assert!(!verse.asked().unwrap());

    assert_eq!(chorus.wants(Wants::Play).unwrap(), Answer::Soon(playing));
    assert!(verse.asked().unwrap());
    assert!(verse.doing(Doing::Idle).unwrap(), "it stops");
    verse.let_go().unwrap();
    assert!(chorus.has().unwrap() && chorus.doing(Doing::Playing).unwrap());
    assert!(!verse.doing(Doing::Playing).unwrap(), "a window without the sound begins nothing");
}

#[test]
fn nothing_takes_the_sound_from_a_take() {
    let dir = scratch("sound_take");
    let (mut verse, chorus) = (Window::join(&dir, "Verse").unwrap(), Window::join(&dir, "Chorus").unwrap());
    verse.wants(Wants::Play).unwrap();
    verse.doing(Doing::Playing).unwrap();
    // Asked while it played, but the punch-in came first.
    chorus.wants(Wants::Play).unwrap();
    assert!(verse.doing(Doing::Recording).unwrap());
    assert!(!verse.asked().unwrap());
    verse.renamed("Verse, slower", None).unwrap();
    for why in [Wants::Front, Wants::Play, Wants::Record] {
        assert_eq!(chorus.wants(why).unwrap(), Answer::No(holder("Verse, slower", Doing::Recording)));
    }
    assert!(verse.has().unwrap() && !verse.asked().unwrap());
}

#[test]
fn a_window_that_closes_leaves_the_sound_to_the_other() {
    let dir = scratch("sound_closes");
    let (verse, chorus) = (Window::join(&dir, "Verse").unwrap(), Window::join(&dir, "Chorus").unwrap());
    verse.wants(Wants::Record).unwrap();
    verse.doing(Doing::Recording).unwrap();
    drop(verse);
    assert_eq!(chorus.elsewhere().unwrap(), None);
    assert_eq!(chorus.wants(Wants::Front).unwrap(), Answer::Yes);
    drop(chorus);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "only sound.json is left");
}

#[test]
fn a_state_that_cannot_be_read_says_nobody_has_the_sound() {
    let dir = scratch("sound_unreadable");
    let verse = Window::join(&dir, "Verse").unwrap();
    for text in [
        &b"{\"has\": {\"win"[..],
        b"\xff\xfe\x00",
        b"{\"has\":{\"window\":\"../../gone\",\"song\":\"x\"},\"doing\":\"recording\"}",
    ] {
        fs::write(dir.join("sound.json"), text).unwrap();
        assert_eq!(verse.elsewhere().unwrap(), None);
    }
    assert_eq!(verse.wants(Wants::Play).unwrap(), Answer::Yes);
}

/// Another Moody for the test below: takes the sound, records, and dies without a goodbye.
#[test]
fn a_moody_that_dies_in_a_take() {
    let Some(dir) = std::env::var_os("MOODY_TEST_SOUND_DIR") else { return };
    let window = Window::join(dir.as_ref(), "Verse").unwrap();
    assert_eq!(window.wants(Wants::Record).unwrap(), Answer::Yes);
    assert!(window.doing(Doing::Recording).unwrap());
    fs::write(std::path::Path::new(&dir).join("recording"), "").unwrap();
    // Until the test kills it, or is itself gone.
    std::thread::sleep(std::time::Duration::from_secs(60));
}

#[test]
fn the_sound_of_a_moody_that_crashed_is_free_at_once() {
    let dir = scratch("sound_crash");
    let mut other = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "sound::a_moody_that_dies_in_a_take"])
        .env("MOODY_TEST_SOUND_DIR", &dir)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let begun = std::time::Instant::now();
    while !dir.join("recording").exists() {
        assert!(begun.elapsed().as_secs() < 30, "the other Moody never began");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let chorus = Window::join(&dir, "Chorus").unwrap();
    assert_eq!(chorus.wants(Wants::Play).unwrap(), Answer::No(holder("Verse", Doing::Recording)));
    other.kill().unwrap();
    other.wait().unwrap();
    assert_eq!(chorus.wants(Wants::Play).unwrap(), Answer::Yes);
}

#[test]
fn a_look_says_which_songs_are_open_and_one_is_asked_to_the_front_once() {
    let dir = scratch("sound_look");
    let (mut verse, chorus) = (Window::join(&dir, "").unwrap(), Window::join(&dir, "Chorus").unwrap());
    let place = dir.join("Songs").join("Verse");
    verse.renamed("Verse", Some(&place)).unwrap();
    verse.wants(Wants::Play).unwrap();
    verse.doing(Doing::Playing).unwrap();
    let seen = chorus.look().unwrap();
    assert_eq!(seen.elsewhere, Some(holder("Verse", Doing::Playing)));
    let [other] = &seen.others[..] else { panic!("{seen:?}") };
    assert_eq!((other.song.as_str(), other.folder.as_deref()), ("Verse", Some(place.as_path())));
    assert_eq!(other.process(), Some(std::process::id()));
    assert_eq!(chorus.holder().unwrap().as_ref(), Some(&other.id));
    chorus.bring(&other.id).unwrap();
    assert!(verse.look().unwrap().front);
    let after = verse.look().unwrap();
    assert!(!after.front && after.has && after.asked.is_none());
    chorus.wants(Wants::Play).unwrap();
    assert_eq!(verse.look().unwrap().asked.as_deref(), Some("Chorus"));
    drop(verse);
    assert!(chorus.look().unwrap().others.is_empty());
    // The file is lost: the windows still there are in it again.
    fs::remove_file(dir.join("sound.json")).unwrap();
    let bridge = Window::join(&dir, "Bridge").unwrap();
    chorus.look().unwrap();
    assert_eq!(bridge.look().unwrap().others.len(), 1);
}

#[test]
fn an_idle_window_that_does_not_answer_is_not_waited_for_but_one_that_plays_is() {
    let dir = scratch("sound_held_up");
    let (verse, chorus) = (Window::join(&dir, "Verse").unwrap(), Window::join(&dir, "Chorus").unwrap());
    verse.wants(Wants::Play).unwrap();
    assert!(!chorus.take().unwrap(), "it never asked");
    verse.doing(Doing::Playing).unwrap();
    chorus.wants(Wants::Play).unwrap();
    assert!(!chorus.take().unwrap());
    verse.doing(Doing::Idle).unwrap();
    assert!(chorus.take().unwrap() && !verse.has().unwrap());
}
