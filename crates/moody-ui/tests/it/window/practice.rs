//! `⇧L`: the range practised, counted in, slower at first and faster every few passes, while
//! the song stays as it is.

use super::*;

/// The bar that is practised: the second, at 120 bpm.
const BAR: (f64, f64) = (2.0, 4.0);

/// One track with an item over the first bars, on the simulated device, bar 2 selected and the
/// playhead at 1 s.
fn with_range(test: &str) -> Rig {
    let mut rig = Rig::simulated(test, vec![wav(&format!("{test}.wav"))]);
    rig.app.session_mut().view_mut().cursor = 1.0;
    rig.app.session_mut().view_mut().range = Some(BAR);
    rig.frame(vec![], NONE);
    rig
}

fn begin(rig: &mut Rig) {
    rig.key(Key::L, SHIFT);
    started(rig);
}

/// Waits for the audio to be stretched, which is done beside the window.
fn started(rig: &mut Rig) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while rig.app.counting_in().is_none() {
        assert!(std::time::Instant::now() < until, "it never began: {}", rig.app.message());
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.wait(0.01);
    }
}

/// Lets it run for `secs`, and says where the playhead was all along.
fn run(rig: &mut Rig, secs: f64) -> Vec<f64> {
    (0..(secs / 0.05).round() as usize)
        .map(|_| {
            rig.wait(0.05);
            rig.cursor()
        })
        .collect()
}

fn percent(rig: &Rig) -> i64 {
    (rig.app.practice_speed() * 100.0).round() as i64
}

fn bar(rig: &Rig) -> moody_ui::PracticeBar {
    rig.app.practice_bar().expect("the bar over the lanes").clone()
}

#[test]
fn shift_l_practises_the_range_counted_in_and_faster_every_two_passes() {
    let mut rig = with_range("practice-run");
    let (revision, undo) = (rig.app.session().revision(), rig.app.session().undo_len());
    begin(&mut rig);
    assert!(rig.app.practising() && rig.app.playing(), "{}", rig.app.message());
    assert_eq!(rig.app.message(), "Practising bar 2: the song itself stays as it is");
    assert_eq!((percent(&rig), rig.app.counting_in()), (60, Some(1)));
    assert!(rig.shows("COUNT-IN") && rig.shows("then 65%") && rig.shows("72 bpm"), "{:?}", rig.texts());
    // A bar at 60% lasts 3.33 s, the bar counted in as long.
    let counted = run(&mut rig, 3.0);
    assert!(counted.iter().all(|at| *at == BAR.0), "the playhead waits at the start while it counts in");
    assert_eq!(rig.app.counting_in(), Some(4));
    run(&mut rig, 1.0);
    let (from, after) = (rig.cursor(), run(&mut rig, 1.0));
    assert!((after.last().unwrap() - from - 0.6).abs() < 0.02, "at 60%: {from} to {:?}", after.last());
    // Two passes of 6.67 s, then 65%, and so on; nowhere does the playhead leave the bar.
    let all = run(&mut rig, 9.0);
    assert_eq!(percent(&rig), 65);
    assert!(all.iter().all(|at| (BAR.0..=BAR.1).contains(at)), "{all:?}");
    rig.key(Key::Space, NONE);
    assert!(!rig.app.practising() && !rig.app.playing());
    assert_eq!((rig.cursor(), rig.app.practice_speed()), (1.0, 1.0), "back where it was");
    assert_eq!(rig.app.message(), "Practice stopped at 65%");
    assert_eq!((rig.app.session().revision(), rig.app.session().undo_len()), (revision, undo), "nothing in the song changed");
    assert!(!rig.app.looping() && range(&rig) == Some(BAR));
    // The song plays as it was: from the playhead, at its own speed.
    rig.key(Key::Space, NONE);
    run(&mut rig, 1.0);
    assert!((rig.cursor() - 2.0).abs() < 0.05, "{}", rig.cursor());
}

#[test]
fn without_a_range_or_while_recording_nothing_is_practised() {
    let mut rig = with_range("practice-not");
    rig.app.session_mut().view_mut().range = None;
    rig.key(Key::L, SHIFT);
    assert_eq!((rig.app.practising(), rig.app.message()), (false, "Select what to practise first"));
    rig.app.session_mut().view_mut().range = Some(BAR);
    begin(&mut rig);
    rig.key(Key::R, NONE);
    assert!(!rig.app.recording() && rig.app.practising());
    assert_eq!(rig.app.message(), "Not while practising: stop that first");
    rig.key(Key::R, SHIFT);
    assert_eq!(rig.app.message(), "Not while practising: stop that first");
    rig.key(Key::L, SHIFT);
    let id = rig.tracks()[0].id;
    rig.app.session_mut().set_armed(&[(id, true)]);
    rig.key(Key::R, NONE);
    assert!(rig.app.recording(), "{}", rig.app.message());
    rig.key(Key::L, SHIFT);
    assert_eq!((rig.app.practising(), rig.app.message()), (false, "Not while recording"));
}

#[test]
fn the_bar_goes_slower_and_faster_and_holds_the_speed() {
    let mut rig = with_range("practice-bar");
    begin(&mut rig);
    rig.click(bar(&rig).faster.center(), NONE);
    rig.wait(0.01);
    assert_eq!((percent(&rig), rig.app.counting_in()), (65, Some(1)));
    // Below where it starts, it is laid out anew.
    rig.click(bar(&rig).slower.center(), NONE);
    rig.click(bar(&rig).slower.center(), NONE);
    started(&mut rig);
    assert_eq!(percent(&rig), 55);
    rig.click(bar(&rig).hold.center(), NONE);
    assert_eq!(rig.app.message(), "Stays at 55%");
    // A pass of 55% with its count-in lasts 7.27 s: three go by.
    let all = run(&mut rig, 22.5);
    assert!(all.iter().all(|at| (BAR.0..=BAR.1).contains(at)));
    assert_eq!(percent(&rig), 55);
    assert!(rig.shows("pass 4"), "{:?}", rig.texts());
    rig.click(bar(&rig).hold.center(), NONE);
    assert_eq!(rig.app.message(), "Goes on getting faster");
    run(&mut rig, 15.0);
    assert_eq!(percent(&rig), 60);
    rig.click(bar(&rig).stop.center(), NONE);
    assert!(!rig.app.practising());
    assert_eq!(rig.cursor(), 1.0);
    rig.frame(vec![], NONE);
    assert!(rig.app.practice_bar().is_none());
}

#[test]
fn a_right_click_on_the_loop_opens_its_settings_which_are_the_apps() {
    let mut rig = with_range("practice-card");
    let looping = rig.app.layout().bar.looping.center();
    rig.right_click(looping, NONE);
    let card = rig.app.practice_card().expect("the card");
    let says = |rig: &Rig| rig.texts_in(card.rect);
    rig.frame(vec![], NONE);
    // Eight speeds of two passes on the way, a pass of 4 s at the song's own: 84 s.
    let all = says(&rig).join(" ");
    let sum = "At 100% after 16 passes, about 80 seconds.";
    assert!([sum, "bar 2", "72 bpm", "120 bpm"].iter().all(|text| all.contains(text)), "{all}");
    rig.click(card.counts[2].center(), NONE);
    rig.click(card.steps[0][1].center(), NONE);
    rig.click(card.steps[1][0].center(), NONE);
    rig.click(card.steps[2][0].center(), NONE);
    rig.click(card.steps[3][1].center(), NONE);
    let now = ["count_in", "start", "target", "step", "every"].map(|k| rig.app.setting(&format!("practice_{k}")).unwrap());
    assert_eq!(now, ["2", "65", "95", "4", "3"]);
    rig.click(card.go.center(), NONE);
    started(&mut rig);
    assert!(rig.app.practice_card().is_none(), "it makes room");
    assert_eq!(percent(&rig), 65);
    // Changed while it goes on, it goes on that way at the speed nearest.
    rig.right_click(looping, NONE);
    rig.click(card.steps[0][0].center(), NONE);
    rig.frame(vec![], NONE);
    started(&mut rig);
    assert_eq!(percent(&rig), 64, "60, 64, 68…");
    rig.key(Key::Escape, NONE);
    assert!(rig.app.practice_card().is_none() && rig.app.practising(), "Escape closes the card alone");
    // A press beside it closes it too.
    rig.right_click(looping, NONE);
    rig.click(rig.empty_lanes(), NONE);
    assert!(rig.app.practice_card().is_none());
}

#[test]
fn an_edit_while_practising_is_heard_and_a_jump_stays_in_the_range() {
    let mut rig = with_range("practice-edit");
    begin(&mut rig);
    let loud = |rig: &mut Rig| rig.listen(0.5).iter().fold(0.0f32, |a, s| a.max(s.abs()));
    // Past the count-in, into the bar.
    run(&mut rig, 4.0);
    assert!(loud(&mut rig) > 0.05);
    let before = rig.cursor();
    rig.on_track(0, "track.toggle_mute", serde_json::Value::Null);
    assert!(rig.tracks()[0].props.mute, "{}", rig.app.message());
    run(&mut rig, 0.2);
    assert!(rig.app.practising() && rig.cursor() > before, "it goes on where it was");
    assert!(loud(&mut rig) < 0.001);
    // To a place in the bar, in this pass; to one beside it, from the count-in.
    rig.playhead_to(3.5);
    rig.wait(0.05);
    assert!((rig.cursor() - 3.53).abs() < 0.03, "{}", rig.cursor());
    rig.click(rig.on_ruler(6.0, 0.15), CMD);
    rig.wait(0.05);
    assert_eq!((rig.cursor(), rig.app.counting_in()), (BAR.0, Some(1)));
    // Another range is practised from its count-in, at the speed it was at.
    rig.app.session_mut().view_mut().range = Some((0.0, 2.0));
    rig.frame(vec![], NONE);
    started(&mut rig);
    assert_eq!((rig.cursor(), percent(&rig)), (0.0, 60));
    rig.key(Key::L, SHIFT);
    assert_eq!(rig.cursor(), 1.0);
}
