//! The Headphone mixes window (the design page's `cues`): a mix is the main mix until a level
//! in it is moved, which changes that mix alone; outputs that are not there are said; and
//! listening to a mix is over when it is removed.

use crate::rig::*;
use eframe::egui::{Key, Pos2, Rect, vec2};
use moody_engine::SimSpec;
use moody_model::{Cue, CueId, Output, TrackId};
use moody_ui::{CueCell, CueHead, CueLayout};
use serde_json::{Value, json};

fn devices() -> Vec<SimSpec> {
    vec![SimSpec::new("Helix", 8, 8), SimSpec::new("Speakers", 2, 2)]
}

/// Click, and the folder Guitars with DI in it, on a device of eight outputs, the window open.
fn rig(test: &str) -> Rig {
    let mut rig = Rig::with_devices(test, vec![flat(&format!("{test}-click.wav"), 0.5)], devices());
    rig.on_track(0, "track.rename", json!({ "name": "Click" }));
    for name in ["Guitars", "DI"] {
        rig.app.session_mut().run("track.add", json!({ "name": name })).unwrap();
    }
    let folder = rig.track_ids()[1];
    rig.on_track(2, "track.move_into", json!({ "parent": folder.to_string() }));
    rig.frame(vec![], NONE);
    rig
}

fn opened(test: &str) -> Rig {
    let mut rig = rig(test);
    let phones = rig.app.layout().pinned.and_then(|p| p.monitor).and_then(|m| m.phones).expect("Phones in the monitor's row");
    rig.click(phones.center(), NONE);
    rig
}

/// Opened, with a mix for the drummer.
fn drummer(test: &str) -> (Rig, CueId) {
    let mut rig = opened(test);
    rig.click(layout(&rig).add.center(), NONE);
    rig.text("Drummer");
    rig.key(Key::Enter, NONE);
    let id = cues(&rig)[0].id;
    (rig, id)
}

fn layout(rig: &Rig) -> CueLayout {
    rig.app.cue_layout().expect("the window is shown")
}

fn cues(rig: &Rig) -> &[Cue] {
    &rig.app.session().project().props.cues
}

fn head(rig: &Rig, cue: CueId) -> CueHead {
    layout(rig).head(cue).expect("a column").clone()
}

fn cell(rig: &Rig, cue: CueId, track: TrackId) -> CueCell {
    layout(rig).cell(cue, track).expect("a row").clone()
}

/// Where a level's groove is held, and dragged by.
fn groove(level: Rect) -> Pos2 {
    level.left_center() + vec2(40.0, 0.0)
}

fn own(rig: &Rig, n: usize, track: TrackId) -> Option<f64> {
    cues(rig)[n].level(track).and_then(|l| l.gain_db)
}

#[test]
fn a_mix_is_added_on_the_next_free_outputs_with_its_name_typed_in_place() {
    let mut rig = opened("cues-add");
    assert!(rig.texts_in(layout(&rig).foot).iter().any(|t| t.starts_with("Add a mix for each musician")));
    rig.click(layout(&rig).add.center(), NONE);
    rig.text("Drummer");
    rig.key(Key::Enter, NONE);
    assert_eq!((cues(&rig)[0].name.as_str(), cues(&rig)[0].output), ("Drummer", Output::pair(3)));
    rig.click(layout(&rig).add.center(), NONE);
    rig.text("Nobody");
    rig.key(Key::Escape, NONE);
    assert_eq!((cues(&rig)[1].name.as_str(), cues(&rig)[1].output), ("Mix 2", Output::pair(5)));
    // Named again by a double click, kept by a press beside it.
    let second = cues(&rig)[1].id;
    rig.double_click(head(&rig, second).name.center());
    rig.text("Singer");
    rig.click(layout(&rig).foot.center(), NONE);
    assert_eq!(cues(&rig)[1].name, "Singer");
    // The outputs' list says who is on each pair, and moves the mix.
    let at = head(&rig, second).output;
    rig.click(at.center(), NONE);
    assert!(rig.shows("the main mix") && rig.shows("SINGER PLAYS TO"));
    rig.choose("Outputs 7–8");
    assert_eq!(cues(&rig)[1].output, Output::pair(7));
    rig.task_keeps_to_its_room("Headphone mixes", "the headphone mixes");
}

#[test]
fn a_level_moved_in_a_mix_is_that_mixs_own_in_one_step_and_a_double_click_gives_it_back() {
    let (mut rig, mix) = drummer("cues-level");
    let click = rig.track_ids()[0];
    let level = cell(&rig, mix, click).level;
    assert_eq!(rig.texts_in(level), ["0.0"], "as in the main mix");
    let steps = rig.app.session().undo_len();
    let tracks = rig.app.session().project().tracks.clone();
    rig.drag(groove(level), groove(level) - vec2(20.0, 0.0), NONE);
    assert_eq!(rig.app.session().undo_len(), steps + 1);
    let db = own(&rig, 0, click).expect("its own now");
    assert!(db < -1.0, "to the left is quieter: {db}");
    assert_eq!(rig.app.session().project().tracks, tracks, "the main mix is as it was");
    rig.key(Key::Z, CMD);
    assert_eq!(own(&rig, 0, click), None);
    rig.key(Key::Z, CMD | SHIFT);
    assert_eq!(own(&rig, 0, click), Some(db));
    // The main fader, moved here, leaves the mix's own level.
    let main = layout(&rig).row(click).unwrap().main;
    rig.drag(groove(main), groove(main) - vec2(10.0, 0.0), NONE);
    assert!(rig.gain(0) < 0.0);
    assert_eq!(own(&rig, 0, click), Some(db));
    rig.wait(1.0);
    rig.double_click(groove(level));
    assert_eq!(own(&rig, 0, click), None);
    let says = rig.texts_in(level);
    assert_eq!(says, rig.texts_in(main), "and follows the main fader again");
    // Escape takes a drag back, and a click is no edit.
    let steps = rig.app.session().undo_len();
    rig.press(groove(level), NONE);
    rig.move_to(groove(level) - vec2(30.0, 0.0), NONE);
    assert!(own(&rig, 0, click).is_some());
    rig.key(Key::Escape, NONE);
    rig.release(groove(level) - vec2(30.0, 0.0), NONE);
    assert_eq!((own(&rig, 0, click), rig.app.session().undo_len()), (None, steps));
    rig.wait(1.0);
    rig.click(groove(level), NONE);
    assert_eq!((own(&rig, 0, click), rig.app.session().undo_len()), (None, steps));
}

#[test]
fn a_track_in_a_folder_is_added_to_and_one_at_the_top_left_out() {
    let (mut rig, mix) = drummer("cues-folder");
    let [click, folder, di] = rig.track_ids()[..] else { panic!("three tracks") };
    assert!(layout(&rig).row(di).is_none(), "the folder is closed");
    let fold = layout(&rig).row(folder).and_then(|row| row.fold).expect("a triangle");
    rig.click(fold.center(), NONE);
    let inside = cell(&rig, mix, di);
    assert!(inside.dot.is_none());
    assert_eq!(rig.texts_in(inside.level), ["+"]);
    rig.drag(groove(inside.level), groove(inside.level) - vec2(10.0, 0.0), NONE);
    assert!(own(&rig, 0, di).is_some());
    assert!(rig.texts_in(inside.level)[0].starts_with("+ −"), "{:?}", rig.texts_in(inside.level));
    rig.click(cell(&rig, mix, di).dot.expect("something to take away").center(), NONE);
    assert_eq!(cues(&rig)[0].levels, []);
    rig.click(cell(&rig, mix, click).dot.unwrap().center(), NONE);
    assert!(cues(&rig)[0].level(click).is_some_and(|l| l.off));
    assert!(rig.status().iter().any(|t| t.contains("Click is out of Drummer’s mix")), "{:?}", rig.status());
    // The head's menu: a copy keeps the levels, and one line gives them all back.
    rig.right_click(head(&rig, mix).name.center(), NONE);
    rig.choose("Duplicate");
    assert_eq!((cues(&rig)[1].name.as_str(), &cues(&rig)[1].levels), ("Drummer 2", &cues(&rig)[0].levels));
    rig.right_click(head(&rig, mix).name.center(), NONE);
    rig.choose("Every level as in the main mix");
    assert!(cues(&rig)[0].levels.is_empty() && !cues(&rig)[1].levels.is_empty());
}

/// The peak of each output of what is heard now.
fn peaks(rig: &mut Rig, channels: usize) -> Vec<f32> {
    rig.wait(0.1);
    let heard = rig.app.hear_all_outputs(0.3);
    let late = &heard[heard.len() / 2..];
    (0..channels).map(|c| late.iter().skip(c).step_by(channels).fold(0.0f32, |m, x| m.max(x.abs()))).collect()
}

#[test]
fn listening_plays_a_mix_on_the_monitors_until_it_is_let_go_or_removed() {
    let (mut rig, mix) = drummer("cues-listen");
    let click = rig.track_ids()[0];
    rig.app
        .session_mut()
        .run("cue.set_level", json!({ "mix": mix.to_string(), "track": click.to_string(), "db": -6.0 }))
        .unwrap();
    rig.stand_at(0.0);
    rig.key(Key::Space, NONE);
    let heard = peaks(&mut rig, 8);
    let near = |a: f32, b: f32| (a - b).abs() < 0.02;
    assert!(near(heard[0], 0.5) && near(heard[2], 0.25), "the main mix on 1–2, the drummer on 3–4: {heard:?}");
    rig.click(head(&rig, mix).listen.center(), NONE);
    assert_eq!(rig.app.heard_cue(), Some(mix));
    assert_eq!(rig.texts_in(head(&rig, mix).listen), ["Listening"]);
    let heard = peaks(&mut rig, 8);
    assert!(near(heard[0], 0.25) && near(heard[2], 0.25), "{heard:?}");
    rig.click(head(&rig, mix).listen.center(), NONE);
    assert_eq!(rig.app.heard_cue(), None);
    rig.app.run_menu_with("monitor.hear_cue", json!({ "mix": "Drummer" }));
    assert_eq!(rig.app.heard_cue(), Some(mix));
    rig.app.run_menu_with("cue.remove", json!({ "mix": "Drummer" }));
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.heard_cue(), None, "gone with the mix");
    assert!(near(peaks(&mut rig, 8)[0], 0.5));
}

#[test]
fn a_mix_whose_outputs_went_with_the_interface_says_so_and_stays_silent() {
    let (mut rig, mix) = drummer("cues-gone");
    rig.app.run_menu_with("audio.choose_output", json!({ "device": "Helix" }));
    rig.wait(0.1);
    assert!(!rig.shows("Outputs 3–4 · not there"));
    rig.app.simulate_removing("Helix");
    rig.wait(0.1);
    rig.wait(0.1);
    assert_eq!(rig.app.output_device_in_use(), Some(("Speakers".into(), 2)));
    assert!(rig.shows("Outputs 3–4 · not there"));
    let says = "Drummer’s mix is silent: outputs 3–4 are not on Speakers, which has 2";
    assert_eq!(rig.app.cues_not_there().as_deref(), Some(says));
    assert!(rig.status().iter().any(|t| t.contains("Drummer’s mix is silent")), "{:?}", rig.status());
    // One that is muted is silent by choice.
    rig.click(head(&rig, mix).mute.center(), NONE);
    assert_eq!(rig.app.cues_not_there(), None);
    rig.click(head(&rig, mix).mute.center(), NONE);
    rig.app.simulate_adding(SimSpec::new("Helix", 8, 8));
    rig.wait(0.1);
    rig.wait(0.1);
    assert_eq!(rig.app.cues_not_there(), None);
}

#[test]
fn more_mixes_than_the_window_shows_are_scrolled_to() {
    let (mut rig, _) = drummer("cues-scroll");
    for _ in 0..6 {
        rig.app.session_mut().run("cue.add", Value::Null).unwrap();
    }
    rig.frame(vec![], NONE);
    let before = layout(&rig);
    let last = cues(&rig)[6].id;
    assert!(before.head(last).unwrap().rect.left() > before.mixes.right());
    rig.app.run_menu("view.headphone_mixes");
    rig.app.run_menu("view.headphone_mixes");
    rig.frame(vec![], NONE);
    let at = before.body.center();
    rig.move_to(at, NONE);
    let wheel = eframe::egui::Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: vec2(-5000.0, 0.0),
        phase: eframe::egui::TouchPhase::Move,
        modifiers: NONE,
        source: eframe::egui::MouseWheelSource::Wheel,
    };
    rig.frame(vec![wheel], NONE);
    rig.frame(vec![], NONE);
    let after = layout(&rig);
    assert!(after.add.right() <= after.mixes.right() + 1.0, "{after:?}");
    // The main mix's column stays where it is, and takes its own presses.
    assert_eq!(after.rows[0].main, before.rows[0].main);
    let steps = rig.app.session().undo_len();
    rig.wait(1.0);
    rig.double_click(groove(after.rows[0].main));
    assert_eq!(rig.app.session().undo_len(), steps, "0 dB already");
}
