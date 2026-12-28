//! What a recording says of what went wrong with it (GitHub issue 430), on the simulated device:
//! 120 BPM in 4/4, a bar every two seconds.

use super::*;

/// Records on the first track from bar 3 for four seconds, `during` in the middle of them, and
/// returns what the status line says.
fn record(rig: &mut Rig, during: impl FnOnce(&mut Rig)) -> String {
    rig.app.session_mut().view_mut().cursor = 4.0;
    rig.frame(vec![], NONE);
    rig.key(Key::R, NONE);
    assert!(rig.app.recording(), "{}", rig.app.message());
    rig.wait(0.5);
    rig.wait(2.0);
    during(rig);
    rig.wait(0.5);
    rig.wait(1.0);
    rig.key(Key::R, NONE);
    rig.wait(0.02);
    assert!(!rig.app.recording());
    rig.app.message().to_string()
}

fn armed(name: &str) -> Rig {
    let drive = Some(moody_engine::Drive::Stepped);
    let settings = Some("pre_roll_bars = 0\npost_roll = 0\n");
    let mut rig = Rig::open_on(name, vec![flat(&format!("{name}.wav"), 0.1)], None, settings, drive);
    rig.arm(0, 1);
    rig.wait(0.5);
    rig
}

#[test]
fn a_clean_take_says_its_level_and_that_the_devices_reported_the_round_trip() {
    let mut rig = armed("trouble-none");
    let said = record(&mut rig, |_| {});
    assert!(said.starts_with("peak -6.") && said.ends_with(" dB · round trip 12.0 ms, as the devices report"), "{said}");
}

#[test]
fn a_take_that_clipped_says_how_often_and_where_first() {
    let mut rig = armed("trouble-clip");
    let said = record(&mut rig, |rig| {
        rig.app.simulate_input_level(4.0);
        rig.wait(0.5);
        rig.app.simulate_input_level(1.0);
    });
    assert!(said.starts_with("clipped at bar 4 · peak 0.0 dB"), "{said}");
}

#[test]
fn a_dropout_of_the_input_says_where_and_what_comes_after_it_keeps_its_place() {
    let mut rig = armed("trouble-input");
    let said = record(&mut rig, |rig| rig.app.simulate_input_xrun());
    assert!(said.starts_with("the input dropped out at bar 4 · peak"), "{said}");
    let take = rig.items(0).last().unwrap().clone();
    assert!((take.start - 4.0).abs() < 1e-6, "{take:?}");
}

#[test]
fn a_dropout_of_the_playback_is_told_apart_from_one_of_the_input() {
    let mut rig = armed("trouble-output");
    let said = record(&mut rig, |rig| rig.app.simulate_xrun());
    assert!(said.starts_with("playback dropped out at bar 4 · peak"), "{said}");
    // The next take has none of its own.
    let said = record(&mut rig, |_| {});
    assert!(said.starts_with("peak"), "{said}");
}

#[test]
fn an_input_that_goes_away_while_recording_still_says_where_the_take_clipped() {
    let mut rig = armed("trouble-gone");
    let mut gone = String::new();
    rig.app.session_mut().view_mut().cursor = 4.0;
    rig.frame(vec![], NONE);
    rig.app.simulate_input_level(4.0);
    rig.key(Key::R, NONE);
    rig.wait(0.3);
    rig.app.run_menu("sim.unplug_input");
    rig.wait(0.1);
    gone.push_str(rig.app.message());
    assert!(gone.starts_with("the audio input went away; the recording so far was kept · clipped at bar 3"), "{gone}");
}
