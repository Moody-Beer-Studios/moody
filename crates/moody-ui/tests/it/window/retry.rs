//! `⌘.`: a take that went wrong is dropped and recorded again, and can still come back.

use super::*;

/// One armed track with an item from 0 to 3 s, on the simulated device, stopped at 1 s.
fn armed(test: &str) -> Rig {
    let mut rig = Rig::simulated(test, vec![flat(&format!("{test}.wav"), 0.1)]);
    let id = rig.tracks()[0].id;
    rig.app.session_mut().set_armed(&[(id, true)]);
    rig.app.session_mut().view_mut().cursor = 1.0;
    rig.frame(vec![], NONE);
    rig
}

/// Lets the transport run for `secs`, in steps the window sees.
fn run(rig: &mut Rig, secs: f64) {
    for _ in 0..(secs / 0.25).round() as usize {
        rig.wait(0.25);
    }
}

/// Ends the recording: a second R leaves the post-roll out.
fn stop(rig: &mut Rig) {
    rig.key(Key::R, NONE);
    if rig.app.recording() {
        rig.key(Key::R, NONE);
    }
    assert!(!rig.app.recording(), "{}", rig.app.message());
    settle(rig);
}

/// Whether two shapes are the same but for the fit to an attack, which comes when it is
/// worked out and moves an edge by a few ms.
fn alike(a: &[Vec<(f64, f64, bool)>], b: &[Vec<(f64, f64, bool)>]) -> bool {
    let near =
        |(a, b): (&(f64, f64, bool), &(f64, f64, bool))| (a.0 - b.0).abs() < 0.05 && (a.1 - b.1).abs() < 0.05 && a.2 == b.2;
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.len() == b.len() && a.iter().zip(b).all(near))
}

/// The files recorded into the project.
fn files(rig: &Rig) -> usize {
    let dir = rig.app.store().expect("a project").audio_dir();
    std::fs::read_dir(dir).unwrap().count()
}

/// The status line, as one text.
fn status(rig: &mut Rig) -> String {
    rig.texts().into_iter().map(|(_, text)| text).find(|t| t.contains("drops it and starts again")).unwrap_or_default()
}

#[test]
fn while_recording_cmd_period_drops_the_try_and_records_again_from_the_same_place() {
    let mut rig = armed("retry-drop");
    let (lanes, steps) = (rig.shape(0), rig.app.session().undo_len());
    rig.key(Key::R, NONE);
    let started = rig.cursor();
    run(&mut rig, 3.0);
    assert!(status(&mut rig).starts_with("Recording "), "{}", status(&mut rig));
    rig.key(Key::Period, CMD);
    assert!(rig.app.recording(), "{}", rig.app.message());
    assert!((rig.cursor() - started).abs() < 0.1, "from the pre-roll again, not {}", rig.cursor());
    assert!(rig.app.pre_rolling());
    assert!(status(&mut rig).starts_with("Try 2 · recording "), "{}", status(&mut rig));
    assert_eq!((rig.shape(0), rig.app.session().undo_len()), (lanes.clone(), steps), "nothing landed");
    run(&mut rig, 3.0);
    rig.key(Key::Period, CMD);
    run(&mut rig, 3.0);
    assert!(status(&mut rig).starts_with("Try 3"), "{}", status(&mut rig));
    assert_eq!(files(&rig), 2, "the last dropped try and the one being recorded");
    stop(&mut rig);
    assert_eq!(rig.shape(0).len(), lanes.len() + 1, "one take: {}", rig.app.message());
    assert_eq!(rig.app.session().undo_titles()[rig.app.session().undo_len() - steps - 1], "Record");
    assert_eq!(files(&rig), 1, "the dropped tries are gone once a take is kept");
    // The next recording counts from the first try again.
    rig.key(Key::R, NONE);
    rig.frame(vec![], NONE);
    assert!(status(&mut rig).starts_with("Recording "), "{}", status(&mut rig));
}

#[test]
fn the_dropped_try_comes_back_while_the_next_one_runs_and_that_one_takes_its_place() {
    let mut rig = armed("retry-back");
    let lanes = rig.shape(0).len();
    rig.key(Key::R, NONE);
    run(&mut rig, 3.0);
    rig.key(Key::Period, CMD);
    // In the pre-roll, which has nothing to lose.
    run(&mut rig, 0.5);
    rig.app.run_menu("transport.bring_back");
    settle(&mut rig);
    assert!(!rig.app.recording() && !rig.app.playing());
    assert_eq!(rig.shape(0).len(), lanes + 1, "{}", rig.app.message());
    let (start, end, _) = rig.shape(0)[1][0];
    assert!((start - 1.0).abs() < 0.05 && (end - 3.0).abs() < 0.2, "the first try: {start} to {end}");
    assert_eq!(files(&rig), 1);
    rig.app.run_menu("transport.bring_back");
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.message(), "no try was dropped since the last take that was kept");
}

#[test]
fn just_after_a_recording_cmd_period_takes_it_back_and_records_again_and_redo_still_has_it() {
    let mut rig = armed("retry-after");
    let lanes = rig.shape(0);
    rig.key(Key::R, NONE);
    run(&mut rig, 3.5);
    stop(&mut rig);
    let taken = rig.shape(0);
    assert_eq!(taken.len(), lanes.len() + 1);
    rig.app.session_mut().view_mut().cursor = 9.0;
    rig.key(Key::Period, CMD);
    assert!(rig.app.recording(), "{}", rig.app.message());
    assert_eq!(rig.shape(0), lanes);
    assert!(rig.cursor() < 1.0, "from where that take was started");
    run(&mut rig, 3.0);
    rig.app.run_menu("transport.bring_back");
    settle(&mut rig);
    assert!(alike(&rig.shape(0), &taken), "{:?}: {}", rig.shape(0), rig.app.message());
    // The try it interrupted can come back too.
    rig.app.run_menu("transport.bring_back");
    settle(&mut rig);
    assert_eq!(rig.shape(0).len(), taken.len() + 1, "{}", rig.app.message());
}

#[test]
fn cmd_period_after_another_step_changes_nothing_and_says_so() {
    let mut rig = armed("retry-other");
    rig.key(Key::Period, CMD);
    assert_eq!(rig.app.message(), "nothing was recorded since");
    rig.key(Key::R, NONE);
    run(&mut rig, 3.5);
    stop(&mut rig);
    rig.app.session_mut().run("track.add", serde_json::json!({})).unwrap();
    let before = rig.shape(0);
    rig.key(Key::Period, CMD);
    assert!(!rig.app.recording());
    assert_eq!(rig.app.message(), "nothing was recorded since");
    assert!(alike(&rig.shape(0), &before), "{:?}", rig.shape(0));
    assert_eq!(rig.tracks().len(), 2, "the step after it is not undone either");
}

#[test]
fn round_a_loop_the_passes_played_to_the_end_stay_and_the_one_dropped_can_come_back() {
    let mut rig = armed("retry-loop");
    rig.app.session_mut().view_mut().range = Some((4.0, 6.0));
    rig.frame(vec![], NONE);
    rig.key(Key::L, NONE);
    let lanes = rig.shape(0).len();
    rig.key(Key::R, NONE);
    // 4 s of pre-roll, two passes and half of a third.
    run(&mut rig, 9.0);
    rig.key(Key::Period, CMD);
    assert!(rig.app.recording(), "{}", rig.app.message());
    assert_eq!(rig.shape(0).len(), lanes + 1, "{:?}", rig.shape(0));
    assert!(rig.app.pre_rolling() && rig.cursor() < 4.0);
    let items = rig.shape(0).concat().len();
    rig.app.run_menu("transport.bring_back");
    settle(&mut rig);
    assert!(rig.shape(0).concat().len() > items, "{:?}", rig.shape(0));
    let short = rig.shape(0).concat().into_iter().find(|(_, end, _)| (end - 5.0).abs() < 0.3);
    assert!(short.is_some(), "the pass that was stopped: {:?}", rig.shape(0));
}

#[test]
fn a_punch_into_a_range_starts_again_before_the_range() {
    let mut rig = armed("retry-punch");
    rig.app.session_mut().view_mut().range = Some((6.0, 8.0));
    rig.frame(vec![], NONE);
    rig.key(Key::R, NONE);
    let started = rig.cursor();
    run(&mut rig, 5.0);
    rig.key(Key::Period, CMD);
    assert!((rig.cursor() - started).abs() < 0.1 && started > 1.5, "{started}, {}", rig.cursor());
    run(&mut rig, 6.5);
    stop(&mut rig);
    let landed =
        rig.shape(0).concat().into_iter().filter(|(start, end, _)| (start - 6.0).abs() < 0.05 && (end - 8.0).abs() < 0.05);
    assert_eq!(landed.count(), 1, "one take over the range: {:?}", rig.shape(0));
}
