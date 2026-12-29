//! An effect's two settings and its matched level (the design page's `compare`): *A | B* in its
//! window's bar, `B`, and *Match* on the row of its level.

use crate::rig::*;
use eframe::egui::{Key, Rect, pos2, vec2};
use moody_core::twosettings::level;
use moody_model::{FxId, FxSlot, Match};
use serde_json::json;
use std::path::PathBuf;

const RATE: u32 = 48_000;

/// A steady tone 30 s long, at a pitch that is as loud weighted as not.
fn steady(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let at = |n: usize| (n as f64 / RATE as f64 * 997.0 * std::f64::consts::TAU).sin() as f32 * 0.25;
    let x: Vec<f32> = (0..30 * RATE as usize).flat_map(|n| [at(n); 2]).collect();
    moody_engine::save_wav(&path, RATE, &x).unwrap();
    path
}

fn open_window(rig: &mut Rig) -> FxId {
    let fx = slot(rig).id;
    rig.app.run_menu_with("fx.open_window", json!({ "fx": fx.to_string() }));
    rig.frame(vec![], NONE);
    rig.frame(vec![], NONE);
    fx
}

/// A steady song with `kind` on its track and its window open.
fn open(test: &str, kind: &str) -> (Rig, FxId) {
    let mut rig = Rig::simulated(test, vec![steady(&format!("{test}.wav"))]);
    rig.on_track(0, "fx.add", json!({ "kind": kind }));
    let fx = open_window(&mut rig);
    (rig, fx)
}

fn slot(rig: &Rig) -> FxSlot {
    rig.tracks()[0].props.fx[0].clone()
}

fn set(rig: &mut Rig, values: &str) {
    let fx = slot(rig).id.to_string();
    rig.app.session_mut().run("fx.set_params", json!({ "fx": fx, "values": values })).unwrap();
    rig.frame(vec![], NONE);
}

fn threshold(rig: &Rig) -> f64 {
    moody_core::ties::value(&slot(rig), "threshold").unwrap().1
}

/// A or B in the bar.
fn letter(rig: &Rig, fx: FxId, b: bool) -> eframe::egui::Pos2 {
    let r = rig.app.fx_window(fx).unwrap().settings.expect("A | B in its bar");
    pos2(r.center().x + if b { 9.0 } else { -9.0 }, r.center().y)
}

/// The switch that says `word`, in the window.
fn switch(rig: &Rig, fx: FxId, word: &str) -> eframe::egui::Pos2 {
    let window = rig.app.fx_window(fx).unwrap().rect;
    let texts = rig.texts();
    let found = texts.iter().find(|(r, text)| window.contains(r.center()) && text == word);
    found.unwrap_or_else(|| panic!("no {word} in {:?}", rig.texts_in(window))).0.center()
}

fn says(rig: &Rig, fx: FxId, word: &str) -> bool {
    rig.texts_in(rig.app.fx_window(fx).unwrap().rect).iter().any(|t| t == word)
}

/// Plays until the level is set.
fn matched(rig: &mut Rig) {
    for _ in 0..80 {
        rig.wait(0.05);
        if slot(rig).matched == Match::Set {
            return rig.frame(vec![], NONE);
        }
    }
    panic!("never matched: {:?}", slot(rig));
}

fn look(rig: &mut Rig, name: &str, fx: FxId) {
    rig.look_at(name, rig.app.fx_window(fx).unwrap().rect.expand(6.0));
}

#[test]
fn b_is_a_copy_of_a_to_change_and_a_click_or_the_key_goes_between_them() {
    let (mut rig, fx) = open("compare-two", "compressor");
    set(&mut rig, "threshold=-24");
    let window = rig.app.fx_window(fx).unwrap();
    assert!(window.rect.width() >= 248.0 && window.name.left() >= window.settings.unwrap().right());
    look(&mut rig, "one", fx);
    rig.key(Key::B, NONE);
    assert!(rig.app.message().contains("setting B"), "{}", rig.app.message());
    rig.click(letter(&rig, fx, false), NONE);
    assert!(slot(&rig).other.is_none(), "A is heard already");
    rig.click(letter(&rig, fx, true), NONE);
    assert!(slot(&rig).on_b && threshold(&rig) == -24.0, "{}", rig.app.message());
    set(&mut rig, "threshold=-40");
    look(&mut rig, "two", fx);
    rig.key(Key::B, NONE);
    assert!(!slot(&rig).on_b && threshold(&rig) == -24.0);
    rig.click(letter(&rig, fx, true), NONE);
    assert_eq!(threshold(&rig), -40.0);
    rig.click(letter(&rig, fx, true), NONE);
    assert_eq!(threshold(&rig), -40.0, "the one heard stays");
    // Its menu.
    rig.right_click(letter(&rig, fx, true), NONE);
    assert!(rig.shows("Copy B to A") && rig.shows("Forget A"), "{:?}", rig.texts());
    let at = rig.texts().into_iter().find(|(_, t)| t == "Forget A").unwrap().0.center();
    rig.click(at, NONE);
    assert!(slot(&rig).other.is_none() && !slot(&rig).on_b && threshold(&rig) == -40.0);
    rig.right_click(letter(&rig, fx, false), NONE);
    assert!(rig.shows("New setting B, a copy of this one"));
}

#[test]
fn match_listens_while_it_plays_and_sets_the_make_up_until_a_setting_changes() {
    let (mut rig, fx) = open("compare-match", "compressor");
    set(&mut rig, "threshold=-36 ratio=8");
    rig.click(switch(&rig, fx, "Match"), NONE);
    assert_eq!(slot(&rig).matched, Match::Due);
    rig.frame(vec![], NONE);
    assert!(says(&rig, fx, "play to match"), "{:?}", rig.texts());
    look(&mut rig, "waits", fx);
    // Pressed again it is off; and on again once the compressor has settled on the tone.
    rig.click(switch(&rig, fx, "Match"), NONE);
    assert_eq!(slot(&rig).matched, Match::Off);
    rig.key(Key::Space, NONE);
    rig.wait(0.5);
    rig.click(switch(&rig, fx, "Match"), NONE);
    rig.wait(0.1);
    assert!(says(&rig, fx, "listening…"));
    matched(&mut rig);
    rig.wait(0.3);
    let first = level(&slot(&rig));
    look(&mut rig, "matched", fx);
    // As loud with it as without.
    let rms = |x: &[f32]| 10.0 * (x.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / x.len() as f64).log10();
    let with = rms(&rig.listen(0.5));
    rig.click(rig.app.fx_window(fx).unwrap().bypass.center(), NONE);
    rig.wait(0.3);
    let without = rms(&rig.listen(0.5));
    assert!((with - without).abs() < 0.3 && first > 3.0, "{with} with {first} dB, {without} without");
    rig.click(rig.app.fx_window(fx).unwrap().bypass.center(), NONE);
    // It stands while the song plays on, and follows a change of a setting.
    for _ in 0..60 {
        rig.wait(0.05);
    }
    assert_eq!(level(&slot(&rig)), first);
    set(&mut rig, "threshold=-20");
    assert_eq!(slot(&rig).matched, Match::Due);
    matched(&mut rig);
    assert!(level(&slot(&rig)) < first - 1.0, "{} after {first}", level(&slot(&rig)));
    // Dragged by hand it is not matched any more.
    let row = rig.app.fx_window(fx).unwrap().params.rows.iter().find(|(n, _)| *n == "makeup").unwrap().1;
    let at = pos2(row.left() + 20.0, row.bottom() - 6.0);
    rig.drag(at, at + vec2(30.0, 0.0), NONE);
    assert_eq!(slot(&rig).matched, Match::Off);
}

#[test]
fn an_effect_with_a_dry_part_is_matched_by_listening_again() {
    let (mut rig, fx) = open("compare-dry", "compressor");
    set(&mut rig, "threshold=-24 ratio=4 mix=60");
    rig.click(switch(&rig, fx, "Match"), NONE);
    rig.key(Key::Space, NONE);
    for _ in 0..160 {
        rig.wait(0.05);
    }
    let rms = |x: &[f32]| 10.0 * (x.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / x.len() as f64).log10();
    let with = rms(&rig.listen(0.5));
    rig.click(rig.app.fx_window(fx).unwrap().bypass.center(), NONE);
    rig.wait(0.3);
    let without = rms(&rig.listen(0.5));
    assert!((with - without).abs() < 0.6, "{with} with {} dB, {without} without", level(&slot(&rig)));
}

#[test]
fn an_effect_without_a_level_has_one_at_the_bottom_of_its_window() {
    let (mut rig, fx) = open("compare-level", "delay");
    let foot = |rig: &Rig| rig.app.fx_window(fx).unwrap().params.foot.expect("a Level row");
    let window = rig.app.fx_window(fx).unwrap();
    assert!(window.rect.contains_rect(foot(&rig).row) && foot(&rig).row.top() >= window.params.list.bottom() - 4.5);
    look(&mut rig, "delay", fx);
    let row: Rect = foot(&rig).row;
    let at = pos2(row.left() + 20.0, row.bottom() - 6.0);
    rig.drag(at, at + vec2(row.width() * 0.25, 0.0), NONE);
    assert!((slot(&rig).level_db - 12.0).abs() < 0.5, "{}", slot(&rig).level_db);
    assert_eq!(rig.app.session().undo_title(), Some("Set the level of an fx"));
    // Typed, and a double click puts it back.
    rig.click(moody_ui::value_rect(row).center(), NONE);
    rig.text("-3");
    rig.key(Key::Enter, NONE);
    assert_eq!(slot(&rig).level_db, -3.0, "{}", rig.app.message());
    rig.wait(1.0);
    rig.click(at, NONE);
    rig.click(at, NONE);
    assert_eq!(slot(&rig).level_db, 0.0);
    rig.click(foot(&rig).switch.center(), NONE);
    rig.key(Key::Space, NONE);
    matched(&mut rig);
    look(&mut rig, "delay-matched", fx);
}

#[test]
fn a_saturator_that_works_its_level_out_keeps_doing_so_until_match_takes_over() {
    let (mut rig, fx) = open("compare-auto", "saturator");
    assert!(says(&rig, fx, "Auto") && !says(&rig, fx, "Match"));
    rig.click(switch(&rig, fx, "Auto"), NONE);
    rig.frame(vec![], NONE);
    assert_eq!(slot(&rig).matched, Match::Due);
    assert_eq!(moody_core::ties::value(&slot(&rig), "auto_gain").unwrap().1, 0.0);
    rig.click(switch(&rig, fx, "Match"), NONE);
    assert_eq!(slot(&rig).matched, Match::Off);
}

#[test]
fn what_only_measures_has_neither_and_an_instrument_no_match() {
    let (rig, fx) = open("compare-meter", "loudness");
    let window = rig.app.fx_window(fx).unwrap();
    assert!(window.settings.is_none() && window.params.foot.is_none());
    let (rig, fx) = open("compare-piano", "piano");
    let window = rig.app.fx_window(fx).unwrap();
    assert!(window.settings.is_some() && window.params.foot.is_none());
    let (mut rig, fx) = open("compare-eq", "eq");
    look(&mut rig, "eq", fx);
    let window = rig.app.fx_window(fx).unwrap();
    assert!(window.params.foot.is_some_and(|f| window.rect.contains_rect(f.row)));
}

#[test]
fn a_plug_in_goes_between_two_settings_and_has_a_level_in_the_column() {
    let mut rig = Rig::with_plugins("compare-plugin", true, None);
    rig.on_track(0, "fx.add", json!({ "kind": "clap:moody.test.gain" }));
    rig.wait(0.05);
    rig.loaded();
    let fx = slot(&rig).id;
    let other = |rig: &mut Rig| {
        rig.app.run_menu_with("fx.other_setting", json!({ "fx": fx.to_string() }));
        rig.wait(0.05);
        rig.wait(0.05);
    };
    let gain = |rig: &Rig| rig.app.plugins().param_value(fx, 0).unwrap();
    let was = gain(&rig);
    other(&mut rig);
    rig.app.plugins_mut().set_param(fx, 0, 0.25);
    rig.wait(0.05);
    rig.wait(1.0);
    other(&mut rig);
    assert_eq!((slot(&rig).on_b, gain(&rig)), (false, was), "A as it was never changed");
    other(&mut rig);
    assert_eq!((slot(&rig).on_b, gain(&rig)), (true, 0.25));
    rig.key(Key::Z, CMD);
    rig.wait(0.05);
    assert_eq!((slot(&rig).on_b, gain(&rig)), (true, was), "going to and fro left no steps");
    // The detail column.
    rig.open_mixer();
    let strip = rig.strip(0);
    rig.click(strip.fx[0].1.center(), NONE);
    rig.wait(0.1);
    let params = rig.mixer().params.expect("its parameters");
    let foot = params.foot.expect("a Level row");
    rig.look_at("column", params.rect);
    rig.click(foot.switch.center(), NONE);
    assert_eq!(slot(&rig).matched, Match::Due);
}

#[test]
fn a_window_s_bar_has_room_beside_the_name_to_take_it_by() {
    for kind in moody_dsp::fx::BUILTINS.iter().map(|b| b.name) {
        let mut rig = Rig::with_tracks("compare-bar", &["compare-bar"]);
        rig.on_track(0, "fx.add", json!({ "kind": kind }));
        let fx = open_window(&mut rig);
        let window = rig.app.fx_window(fx).unwrap();
        if window.settings.is_none() {
            continue;
        }
        let room = window.midi.map_or(window.close.left(), |m| m.left()) - window.version.unwrap_or(window.name).right();
        assert!(room >= 16.0, "{kind}: {room}");
    }
}
