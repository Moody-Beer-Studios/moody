//! Talking to Moody aloud (the design page's `agent`, step 3): the voice commands' listener
//! hears "Moody" in a clip, and a stand-in for the Mac's speech recognition writes out what a
//! test says was said.

use super::agent::{answers, connected, layout as window, name, run, until as answered};
use super::agent_jobs::Turn::{Does, Says};
use super::agent_jobs::{crew, job, louder};
use super::voice::{listening, says, sound_of};
use crate::rig::*;
use eframe::egui::{Key, Modifiers};
use moody_ui::{Dictation, SpeechAble, SpeechWritten};
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const NONE: Modifiers = Modifiers::NONE;

/// What went to the stand-in, and what it writes next.
#[derive(Default)]
pub(crate) struct Desk {
    names: Vec<String>,
    begun: usize,
    /// Seconds of sound of the sentence it was given.
    given: f64,
    rate: f64,
    ended: bool,
    cancelled: usize,
    next: Option<SpeechWritten>,
}

struct Writer(Rc<RefCell<Desk>>);

impl Dictation for Writer {
    fn able(&self) -> SpeechAble {
        SpeechAble::Yes
    }
    fn ask(&mut self) {}
    fn begin(&mut self, rate: f64, names: &[String]) {
        let mut desk = self.0.borrow_mut();
        (desk.rate, desk.given, desk.ended) = (rate, 0.0, false);
        desk.names = names.to_vec();
        desk.begun += 1;
    }
    fn push(&mut self, sound: &[f32]) {
        let mut desk = self.0.borrow_mut();
        desk.given += sound.len() as f64 / desk.rate;
    }
    fn end(&mut self) {
        self.0.borrow_mut().ended = true;
    }
    fn cancel(&mut self) {
        self.0.borrow_mut().cancelled += 1;
    }
    fn written(&mut self) -> Option<SpeechWritten> {
        self.0.borrow_mut().next.take()
    }
}

/// A window that listens, with something that writes out speech.
fn hearing(test: &str) -> (Rig, Rc<RefCell<Desk>>) {
    let mut rig = listening(test);
    let desk = written_out(&mut rig);
    (rig, desk)
}

pub(crate) fn written_out(rig: &mut Rig) -> Rc<RefCell<Desk>> {
    let desk = Rc::new(RefCell::new(Desk::default()));
    rig.app.use_dictation(Box::new(Writer(desk.clone())));
    rig.wait(0.1);
    desk
}

fn wrote(text: &str, done: bool) -> Option<SpeechWritten> {
    Some(SpeechWritten { text: text.into(), done, error: None })
}

/// "Moody" said, and going straight on: no command.
fn call(rig: &mut Rig) {
    let mut sound = sound_of("moody-stop");
    sound.truncate(sound.len() / 2);
    let mut rest = sound_of("we-could-stop-here-for-today");
    rest.truncate(rest.len() / 2);
    sound.extend(rest);
    let secs = sound.len() as f64 / 48_000.0;
    rig.app.sim_say(&sound);
    pass(rig, secs);
}

fn pass(rig: &mut Rig, secs: f64) {
    for _ in 0..(secs / 0.1).ceil() as usize {
        rig.wait(0.1);
    }
}

/// Says "Moody, " and `text`, as it would be written out, to its end.
pub(crate) fn say(rig: &mut Rig, desk: &Rc<RefCell<Desk>>, text: &str) {
    let begun = desk.borrow().begun;
    call(rig);
    assert_eq!(desk.borrow().begun, begun + 1, "its name was heard");
    desk.borrow_mut().next = wrote(&format!("Moody {text}"), false);
    rig.wait(0.1);
    assert!(says(rig, &format!("Moody, {text}")), "it is shown as it is heard: {:?}", rig.texts());
    pass(rig, 1.5);
    assert!(desk.borrow().ended, "nothing new was written for a while: it is over");
    desk.borrow_mut().next = wrote(&format!("Moody, {text}."), true);
    rig.wait(0.1);
}

pub(crate) fn until(rig: &mut Rig, text: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !says(rig, text) {
        assert!(Instant::now() < deadline, "{text:?} never came: {:?}", rig.texts());
        rig.frame(vec![], NONE);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn gain(rig: &Rig) -> f64 {
    rig.app.session().project().tracks[0].props.gain_db
}

#[test]
fn a_sentence_after_moody_is_done_and_its_answer_stands_at_the_foot_of_the_lanes() {
    let (mut rig, desk) = hearing("aloud-done");
    let track = name(&rig, 0);
    let rounds = vec![vec![run("track.set_gain", json!({ "db": -2.0 }), &[&track], "The track to -2 dB")]];
    connected(&mut rig, answers(vec![(rounds, "")]));
    say(&mut rig, &desk, "make this 2 dB softer");
    until(&mut rig, "The track to -2 dB.");
    assert!((gain(&rig) + 2.0).abs() < 1e-9);
    assert!(rig.app.agent_layout().is_none(), "its window stays closed");
    assert!(desk.borrow().names.contains(&track), "the song's names are told: {:?}", desk.borrow().names);
    assert!(desk.borrow().given > 1.0, "the sound from the name on: {}", desk.borrow().given);
    assert!(says(&mut rig, "Moody, make this 2 dB softer"));
    rig.key(Key::Escape, NONE);
    rig.wait(0.1);
    assert!(rig.app.spoken_layout().is_none() && says(&mut rig, "record"), "away with it: the words that count again");
    rig.key(Key::Num6, CMD);
    answered(&mut rig, "Make this 2 dB softer");
}

#[test]
fn what_does_not_begin_with_the_name_goes_nowhere_and_neither_does_a_command() {
    let (mut rig, desk) = hearing("aloud-not");
    let service = connected(&mut rig, answers(vec![]));
    let before = service.requests().len();
    call(&mut rig);
    desk.borrow_mut().next = wrote("movie night was fun", false);
    rig.wait(0.1);
    assert!(rig.app.spoken_layout().is_none(), "nothing is shown of it");
    pass(&mut rig, 1.5);
    desk.borrow_mut().next = wrote("movie night was fun", true);
    pass(&mut rig, 0.3);
    assert!(rig.app.spoken_layout().is_none());

    rig.key(Key::Space, NONE);
    assert!(rig.app.playing());
    let begun = desk.borrow().begun;
    let sound = sound_of("moody-stop");
    rig.app.sim_say(&sound);
    pass(&mut rig, sound.len() as f64 / 48_000.0 + 0.9);
    assert!(!rig.app.playing(), "a command is done as one");
    assert_eq!((desk.borrow().begun, desk.borrow().ended), (begun + 1, false), "and its writing let go of");
    rig.key(Key::Num6, CMD);
    rig.wait(0.1);
    assert!(rig.texts_in(window(&rig).messages).iter().all(|t| !t.contains("movie") && !t.contains("Stop")));
    assert_eq!(service.requests().len(), before, "nothing was sent");
}

#[test]
fn asked_during_a_take_it_is_answered_after_it() {
    let (mut rig, desk) = hearing("aloud-take");
    let service = connected(&mut rig, answers(vec![(vec![], "Yes. You ran ahead from bar 2.")]));
    let before = service.requests().len();
    rig.key(Key::R, NONE);
    pass(&mut rig, 2.5);
    assert!(rig.app.recording());
    say(&mut rig, &desk, "was I early at the end");
    pass(&mut rig, 0.5);
    assert!(rig.app.recording() && says(&mut rig, "Answered after this take"), "{:?}", rig.texts());
    assert!(says(&mut rig, "another take"), "the words that count stay under it");
    assert_eq!(service.requests().len(), before, "nothing is sent during a take");
    rig.look_at("held", rig.app.spoken_layout().unwrap().0.expand2(eframe::egui::vec2(20.0, 80.0)));
    rig.key(Key::R, NONE);
    until(&mut rig, "Yes.");
    assert!(says(&mut rig, "You ran ahead from bar 2."));
}

#[test]
fn a_result_is_heard_and_kept_from_there_by_a_press_as_by_its_words() {
    let (mut rig, desk) = hearing("aloud-result");
    let track = name(&rig, 0);
    let version = |name: &str| Does(vec![("version", json!({ "name": name }))]);
    let turns = vec![
        louder(&track, -1.0),
        version("A little"),
        louder(&track, -6.0),
        version("A lot"),
        Says("Two levels. The second leaves room for the voice."),
    ];
    let parts = vec![("Give me two levels", vec![Does(vec![job("Levels", &track)]), Says("On it.")]), ("Levels", turns)];
    connected(&mut rig, crew(parts, Default::default()));
    say(&mut rig, &desk, "give me two levels");
    until(&mut rig, "On it.");
    rig.key(Key::Escape, NONE);
    until(&mut rig, "Two levels.");
    assert!(says(&mut rig, "1 of 2: A little"), "{:?}", rig.texts());
    rig.look("result");
    let word = |rig: &Rig, n: usize| rig.app.spoken_layout().unwrap().1[n].center();
    rig.click(word(&rig, 1), NONE);
    rig.wait(0.1);
    assert!(rig.app.playing() && says(&mut rig, "2 of 2: A lot"), "{:?}", rig.texts());
    let sound = sound_of("keep-it");
    rig.app.sim_say(&sound);
    pass(&mut rig, sound.len() as f64 / 48_000.0 + 0.9);
    assert_eq!(gain(&rig), -6.0, "{}", rig.app.message());
    assert!(says(&mut rig, "Keep it"), "{:?}", rig.texts());
}

#[test]
fn what_undo_does_not_bring_back_waits_for_a_spoken_yes() {
    let (mut rig, desk) = hearing("aloud-asks");
    let wish = || vec![vec![run("media.collect", json!({}), &[], "Collect the files")]];
    connected(&mut rig, answers(vec![(wish(), "Shall I?"), (wish(), "Shall I now?")]));
    say(&mut rig, &desk, "collect the files");
    until(&mut rig, "Collect the files?");
    assert!(says(&mut rig, "Moody, yes"), "{:?}", rig.texts());
    say_only(&mut rig, &desk, "no");
    assert!(says(&mut rig, "Left: Collect the files."), "{:?}", rig.texts());
}

/// As `say`, where what is shown in the meantime is not looked at.
fn say_only(rig: &mut Rig, desk: &Rc<RefCell<Desk>>, text: &str) {
    pass(rig, 1.0);
    call(rig);
    desk.borrow_mut().next = wrote(&format!("Moody {text}"), true);
    rig.wait(0.1);
    rig.wait(0.1);
}
