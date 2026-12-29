//! The groove of a played part put on another (the design page's `#groove`): *Copy groove* in the
//! menus, and the window *Apply groove*, which shows and plays what it does until it is applied
//! or taken back.

use super::*;
use egui::vec2;
use moody_model::{Clip, Item, Note, Op};
use moody_ui::GrooveButton;
use std::path::PathBuf;

/// 120 bpm.
const BAR: f64 = 2.0;

/// Two bars of eighths on a shaker, every off-beat 40 ticks late and soft, the back beats hard.
fn played() -> Vec<Note> {
    let vel = |i: i64| if i % 4 == 2 { 118 } else { [96, 60][(i % 2) as usize] };
    (0..16).map(|i| Note::new(i * 480 + 40 * (i % 2), 100, 70, vel(i))).collect()
}

fn flat() -> Vec<Note> {
    (0..16).map(|i| Note::new(i * 480, 100, 42, 90)).collect()
}

/// Adds a track `name` with a MIDI item of `notes` over two bars from `at`; its row.
fn part(rig: &mut Rig, name: &str, at: f64, notes: Vec<Note>) -> usize {
    rig.app.session_mut().run("track.add_instrument", serde_json::json!({ "kind": "", "name": name })).unwrap();
    let row = rig.track_names().iter().position(|n| n == name).unwrap();
    let lane = rig.tracks()[row].lanes[0].id;
    let item = Item { name: Some(name.into()), ..Item::new_midi(Clip::new(notes, Vec::new()), at, 2.0 * BAR) };
    rig.app.session_mut().edit("Add", |t| t.apply(Op::InsertItem { lane, item })).unwrap();
    rig.frame(vec![], NONE);
    row
}

/// A shaker, a programmed part four bars on, and the shaker's groove copied from its menu.
fn song(test: &str) -> (Rig, usize, usize) {
    let mut rig = Rig::with_tracks(test, &["audio"]);
    let from = part(&mut rig, "Shaker", 0.0, played());
    let to = part(&mut rig, "Beat", 2.0 * BAR, flat());
    rig.right_click(rig.at(1.0, from, 0.6), NONE);
    rig.choose("Copy groove");
    rig.frame(vec![], NONE);
    assert!(rig.app.message().contains("Copied the groove of Shaker: 2 bars, eighths"), "{}", rig.app.message());
    (rig, from, to)
}

fn open(rig: &mut Rig, row: usize, secs: f64) {
    rig.right_click(rig.at(secs, row, 0.6), NONE);
    rig.choose("Apply groove…");
    rig.frame(vec![], NONE);
    assert!(rig.app.groove_shown(), "{}", rig.app.message());
    rig.frame(vec![], NONE);
}

fn push(rig: &mut Rig, button: GrooveButton) {
    let layout = rig.app.groove_layout().unwrap();
    let r = layout.buttons.iter().find(|(b, _)| *b == button).unwrap_or_else(|| panic!("no {button:?}")).1;
    rig.click(r.center(), NONE);
    rig.frame(vec![], NONE);
}

/// (tick, velocity) of the part's notes.
fn ticks(rig: &Rig, row: usize) -> Vec<(i64, u8)> {
    rig.items(row)[0].midi().unwrap().clip.notes.iter().map(|n| (n.at, n.vel)).collect()
}

fn look(rig: &mut Rig, name: &str) {
    let rect = rig.app.groove_layout().unwrap().rect;
    rig.look_at(name, rect.expand2(vec2(12.0, 30.0)));
}

fn says(rig: &Rig) -> Vec<String> {
    rig.texts_in(rig.app.groove_layout().unwrap().rect)
}

#[test]
fn a_groove_is_heard_while_its_window_is_open_and_apply_keeps_it_as_one_step() {
    let (mut rig, from, to) = song("groove-apply");
    let (shaker, before, undo) = (ticks(&rig, from), ticks(&rig, to), rig.app.session().undo_len());
    open(&mut rig, to, 5.0);
    assert_eq!(ticks(&rig, to)[1].0, 520, "it is on the part at once");
    assert!(ticks(&rig, to)[2].1 > 100 && ticks(&rig, to)[1].1 < 80);
    look(&mut rig, "open");
    rig.look("window");
    // The timing dragged halfway down: the notes follow in the same drag.
    let r = rig.app.groove_layout().unwrap().timing;
    let (a, b) = (r.center(), r.center() - vec2(r.width() / 2.0, 0.0));
    rig.press(a, NONE);
    rig.move_to(a + (b - a) * 0.5, NONE);
    rig.frame(vec![], NONE);
    assert_eq!(ticks(&rig, to)[1].0, 510);
    rig.move_to(b, NONE);
    rig.frame(vec![], NONE);
    assert_eq!(ticks(&rig, to)[1].0, 500);
    rig.release(b, NONE);
    rig.frame(vec![], NONE);
    assert!(says(&rig).contains(&"50%".to_string()), "{:?}", says(&rig));
    assert_eq!(rig.app.session().undo_len(), undo, "no step yet");
    push(&mut rig, GrooveButton::Apply);
    assert!(!rig.app.groove_shown());
    assert_eq!((rig.app.session().undo_len(), rig.undo_title().as_deref()), (undo + 1, Some("Apply groove")));
    assert_eq!((ticks(&rig, to)[1].0, ticks(&rig, from)), (500, shaker), "the shaker is as it was");
    rig.key(Key::Z, CMD);
    assert_eq!(ticks(&rig, to), before);
}

#[test]
fn cancel_escape_and_the_cross_leave_the_part_and_the_history_as_they_were() {
    let (mut rig, _, to) = song("groove-cancel");
    let (before, undo) = (ticks(&rig, to), rig.app.session().undo_len());
    let same = |rig: &Rig| {
        assert!(!rig.app.groove_shown());
        assert_eq!((ticks(rig, to), rig.app.session().undo_len()), (before.clone(), undo));
    };
    open(&mut rig, to, 5.0);
    push(&mut rig, GrooveButton::Cancel);
    same(&rig);
    open(&mut rig, to, 5.0);
    let rect = rig.app.groove_layout().unwrap().rect;
    // Escape during a drag puts the strength back; with nothing held it closes the window.
    let r = rig.app.groove_layout().unwrap().accents;
    rig.press(r.center(), NONE);
    rig.move_to(r.center() - vec2(100.0, 0.0), NONE);
    rig.key(Key::Escape, NONE);
    rig.release(r.center() - vec2(100.0, 0.0), NONE);
    rig.frame(vec![], NONE);
    assert_eq!(says(&rig).iter().filter(|t| *t == "100%").count(), 2, "{:?}", says(&rig));
    rig.key(Key::Escape, NONE);
    same(&rig);
    assert_eq!(rig.selected(), 1, "Escape closes the window first");
    open(&mut rig, to, 5.0);
    rig.click(egui::pos2(rect.right() - 15.0, rect.top() - 12.0), NONE);
    same(&rig);
}

#[test]
fn as_it_was_switches_back_and_apply_after_it_still_applies() {
    let (mut rig, _, to) = song("groove-was");
    let before = ticks(&rig, to);
    open(&mut rig, to, 5.0);
    let with = ticks(&rig, to);
    push(&mut rig, GrooveButton::Was);
    assert_eq!(ticks(&rig, to), before);
    assert!(says(&rig).contains(&"Beat, as it was".to_string()), "{:?}", says(&rig));
    look(&mut rig, "was");
    push(&mut rig, GrooveButton::Was);
    assert_eq!(ticks(&rig, to), with);
    push(&mut rig, GrooveButton::Was);
    push(&mut rig, GrooveButton::Apply);
    assert_eq!((ticks(&rig, to), rig.app.groove_shown()), (with, false));
    // On again: there is nothing left to do, and the window says so and stays.
    open(&mut rig, to, 5.0);
    assert!(says(&rig).iter().any(|t| t.contains("already")), "{:?}", says(&rig));
    push(&mut rig, GrooveButton::Apply);
    assert!(rig.app.groove_shown());
}

#[test]
fn what_is_done_beside_the_window_is_done_to_the_part_as_it_was() {
    let (mut rig, from, to) = song("groove-beside");
    let (before, undo) = (ticks(&rig, to), rig.app.session().undo_len());
    open(&mut rig, to, 5.0);
    let with = ticks(&rig, to);
    // The shaker is moved, by a drag, while the groove is on the other part.
    rig.drag(rig.at(1.0, from, 0.6), rig.at(3.0, from, 0.6), NONE);
    rig.frame(vec![], NONE);
    assert!((rig.items(from)[0].start - BAR).abs() < 1e-6, "{}", rig.items(from)[0].start);
    assert_eq!((ticks(&rig, to), rig.app.session().undo_len()), (with, undo + 1), "it is on again");
    push(&mut rig, GrooveButton::Cancel);
    assert_eq!((ticks(&rig, to), rig.app.session().undo_len()), (before, undo + 1));
    // Its part deleted, the window has nothing to work on.
    open(&mut rig, to, 5.0);
    rig.key(Key::Backspace, NONE);
    rig.frame(vec![], NONE);
    assert!(rig.items(to).is_empty() && !rig.app.groove_shown());
}

#[test]
fn repeats_and_grid_read_the_copied_playing_again() {
    let (mut rig, _, to) = song("groove-bars");
    open(&mut rig, to, 5.0);
    let layout = rig.app.groove_layout().unwrap();
    let has = |b: GrooveButton| layout.buttons.iter().any(|(x, _)| *x == b);
    assert!(has(GrooveButton::Bars(1)) && has(GrooveButton::Bars(2)) && !has(GrooveButton::Bars(4)));
    assert!(!has(GrooveButton::Audio), "a part of notes has no recording to ask of");
    push(&mut rig, GrooveButton::Bars(1));
    push(&mut rig, GrooveButton::Grid(16));
    assert_eq!(ticks(&rig, to)[1].0, 520);
    look(&mut rig, "every-bar");
}

/// Hits every eighth of two bars, alike.
fn loop_of_hits(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.wav"));
    let mut x = vec![0.0f32; 4 * 48_000 * 2];
    for i in 1..16 {
        for k in 0..6_000 {
            let s = 0.3 * (k as f32 * 0.35).sin() * (-(k as f32) / 900.0).exp();
            let at = (i * 12_000 + k) * 2;
            (0..2).for_each(|c| x[at + c] += s);
        }
    }
    moody_engine::save_wav(&path, 48_000, &x).unwrap();
    path
}

#[test]
fn the_accents_go_on_a_recording_only_once_they_are_switched_on() {
    let mut rig = Rig::open("groove-audio", vec![loop_of_hits("groove-audio")]);
    let from = part(&mut rig, "Shaker", 0.0, played());
    rig.analysed();
    rig.right_click(rig.at(1.0, from, 0.6), NONE);
    rig.choose("Copy groove");
    open(&mut rig, 0, 1.0);
    let item = rig.items(0)[0].clone();
    assert!(!item.warp.is_empty() && item.gain_line.is_empty(), "the timing alone");
    assert!(says(&rig).contains(&"Accents on the recording too".to_string()), "{:?}", says(&rig));
    push(&mut rig, GrooveButton::Audio);
    assert!(!rig.items(0)[0].gain_line.is_empty());
    look(&mut rig, "audio");
    rig.look_at("audio-item", rig.item_rect(0, 0));
    push(&mut rig, GrooveButton::Apply);
    rig.key(Key::Z, CMD);
    let item = rig.items(0)[0].clone();
    assert!(item.warp.is_empty() && item.gain_line.is_empty(), "one step");
}

#[test]
fn it_says_what_is_missing_and_has_a_window_of_its_own() {
    let mut rig = Rig::with_tracks("groove-window", &["audio"]);
    let from = part(&mut rig, "Shaker", 0.0, played());
    let to = part(&mut rig, "Beat", 2.0 * BAR, flat());
    rig.right_click(rig.at(5.0, to, 0.6), NONE);
    rig.choose("Apply groove…");
    assert!(!rig.app.groove_shown() && rig.app.message().contains("copy the groove"), "{}", rig.app.message());
    rig.right_click(rig.at(1.0, from, 0.6), NONE);
    rig.choose("Copy groove");
    rig.own_windows();
    rig.right_click(rig.at(5.0, to, 0.6), NONE);
    rig.choose("Apply groove…");
    rig.frame(vec![], NONE);
    rig.enter("Apply groove");
    rig.look("own");
    push(&mut rig, GrooveButton::Apply);
    rig.frame(vec![], NONE);
    assert!(rig.windows().is_empty());
    rig.leave();
    assert_eq!(ticks(&rig, to)[1].0, 520);
}
