//! The Editor on an audio item (16a): a double click opens it in the view last used on the
//! item's track; in the Waveform view the gain line is dragged, drawn and erased, a stretch
//! selected off it is raised, lowered and put back by the keys, the Mute tool mutes a
//! stretch and the Split tool cuts the item. Each change is one undo step.

use crate::rig::*;
use eframe::egui::{self, Key, Pos2, pos2, vec2};
use moody_model::*;
use serde_json::json;

/// A window with two tracks of a 4 s item each, the first opened in the Editor by a double
/// click. The item plays its source from 0, so a source second is a second on the timeline.
fn opened(test: &str) -> (Rig, ItemId) {
    let mut rig = Rig::new(test);
    let id = rig.items(0)[0].id;
    rig.double_click(rig.at(1.0, 0, 0.5));
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.editor_audio(), Some(id));
    (rig, id)
}

fn line(rig: &Rig) -> GainLine {
    rig.items(0)[0].gain_line.clone()
}

fn levels(rig: &Rig) -> Vec<(f64, f64)> {
    line(rig).points().iter().map(|p| ((p.t * 1e4).round() / 1e4, (p.v * 1e3).round() / 1e3)).collect()
}

fn wave(rig: &Rig) -> moody_ui::WaveLayout {
    rig.editor().audio.expect("the Editor shows an audio item")
}

/// The point at `secs` on the gain line's height for `db`.
fn on_line(rig: &Rig, secs: f64, db: f64) -> Pos2 {
    let e = rig.editor();
    pos2(e.x_of(secs), e.gain_y(db))
}

/// A point at `secs` near the waveform's foot, well off a flat gain line.
fn off_line(rig: &Rig, secs: f64) -> Pos2 {
    let e = rig.editor();
    pos2(e.x_of(secs), e.notes.bottom() - 30.0)
}

fn set_line(rig: &mut Rig, id: ItemId, points: &str) {
    rig.app.session_mut().run("item.set_gain_line", json!({ "item": id.to_string(), "points": points })).unwrap();
    rig.frame(vec![], NONE);
}

#[test]
fn a_double_click_opens_an_audio_item_in_waveform_then_in_the_view_last_used_on_its_track() {
    let (mut rig, first) = opened("audio-editor-open");
    assert_eq!(wave(&rig).view, moody_ui::AudioView::Waveform, "Waveform the first time");
    assert!(rig.texts_in(rig.editor().zone).iter().any(|t| t == "Pitch"));
    // Pitch is chosen on this track: it is still to come, and says so.
    rig.click(wave(&rig).pitch_button.center(), NONE);
    assert_eq!(wave(&rig).view, moody_ui::AudioView::Pitch);
    assert!(rig.texts().iter().any(|(_, t)| t.starts_with("The Pitch view is still to come")));
    // Closed, and opened again on that track's item: in Pitch. The other track's: in Waveform.
    rig.key(Key::Num2, CMD);
    assert!(!rig.app.editor_shown());
    rig.app.session_mut().view_mut().selection.items.clear();
    rig.wait(1.0);
    rig.double_click(rig.at(2.0, 0, 0.5));
    rig.frame(vec![], NONE);
    assert_eq!((rig.app.editor_audio(), wave(&rig).view), (Some(first), moody_ui::AudioView::Pitch));
    rig.wait(1.0);
    rig.double_click(rig.at(2.0, 1, 0.5));
    rig.frame(vec![], NONE);
    assert_eq!((rig.app.editor_audio(), wave(&rig).view), (Some(rig.items(1)[0].id), moody_ui::AudioView::Waveform));
    // ⌘2 shows the selected audio item too.
    rig.key(Key::Num2, CMD);
    rig.app.session_mut().view_mut().selection.items = [first].into();
    rig.key(Key::Num2, CMD);
    assert_eq!(rig.app.editor_audio(), Some(first));
}

#[test]
fn a_drag_on_the_gain_line_moves_it_a_tenth_of_a_db_a_point_as_one_step() {
    let (mut rig, id) = opened("audio-editor-gain-drag");
    // The flat line: a drag makes a point where it was pressed.
    let from = on_line(&rig, 2.0, 0.0);
    rig.press(from, NONE);
    rig.move_to(from - vec2(0.0, 20.0), NONE);
    rig.move_to(from - vec2(0.0, 35.0), NONE);
    assert!(rig.texts_in(rig.editor().zone).iter().any(|t| t == "+3.5 dB"), "{:?}", rig.texts_in(rig.editor().zone));
    rig.release(from - vec2(0.0, 35.0), NONE);
    assert_eq!(levels(&rig), [(2.0, 3.5)]);
    assert_eq!(rig.undo_title().as_deref(), Some("Set the gain line"));
    rig.key(Key::Z, CMD);
    assert!(line(&rig).is_empty(), "one undo step");

    // A point, then the line between two: both of its points move.
    set_line(&mut rig, id, "1:0, 3:-6");
    rig.drag(on_line(&rig, 3.0, -6.0), on_line(&rig, 3.0, -6.0) + vec2(0.0, 20.0), NONE);
    assert_eq!(levels(&rig), [(1.0, 0.0), (3.0, -8.0)]);
    let mid = on_line(&rig, 2.0, line(&rig).db_at(2.0));
    rig.drag(mid, mid + vec2(0.0, 10.0), NONE);
    assert_eq!(levels(&rig), [(1.0, -1.0), (3.0, -9.0)]);
    // ⇧ finer: 0.01 dB a point.
    rig.drag(on_line(&rig, 1.0, -1.0), on_line(&rig, 1.0, -1.0) - vec2(0.0, 50.0), SHIFT);
    assert_eq!(levels(&rig), [(1.0, -0.5), (3.0, -9.0)]);
}

#[test]
fn draw_adds_a_point_at_the_height_pressed_and_a_drag_draws_the_line() {
    let (mut rig, _) = opened("audio-editor-draw");
    rig.key(Key::Num7, NONE);
    rig.click(on_line(&rig, 1.0, -6.0), NONE);
    assert_eq!(levels(&rig), [(1.0, -6.0)]);
    // Drawn from 2 to 3 s, rising from −12 to 0 dB: the line passes through what was drawn.
    rig.drag(on_line(&rig, 2.0, -12.0), on_line(&rig, 3.0, 0.0), NONE);
    let l = line(&rig);
    assert!(l.points().len() > 10, "a point every few points across: {}", l.points().len());
    assert!((l.db_at(2.5) + 6.0).abs() < 0.5, "{}", l.db_at(2.5));
    assert!((l.db_at(1.0) + 6.0).abs() < 1e-3, "the point before it stays: {}", l.db_at(1.0));
    assert_eq!(rig.undo_title().as_deref(), Some("Set the gain line"));
    // The foot of the waveform is silence.
    let foot = pos2(rig.editor().x_of(3.5), rig.editor().notes.bottom() - 1.0);
    rig.click(foot, NONE);
    assert_eq!(line(&rig).db_at(3.5), FADER_FLOOR_DB);
}

#[test]
fn erase_takes_away_the_point_pressed_and_those_dragged_over() {
    let (mut rig, id) = opened("audio-editor-erase");
    set_line(&mut rig, id, "0.5:0, 1:-6, 1.5:0, 2:-6, 3:0");
    rig.key(Key::Num5, NONE);
    rig.click(on_line(&rig, 1.0, -6.0), NONE);
    assert_eq!(levels(&rig), [(0.5, 0.0), (1.5, 0.0), (2.0, -6.0), (3.0, 0.0)]);
    // A click beside the points takes nothing.
    rig.click(off_line(&rig, 2.5), NONE);
    assert_eq!(line(&rig).points().len(), 4);
    // Dragged along at 0 dB from 1.4 to 3.1 s: the points at 0 dB go, the one at −6 stays.
    rig.drag(on_line(&rig, 1.4, 0.0), on_line(&rig, 3.1, 0.0), NONE);
    assert_eq!(levels(&rig), [(0.5, 0.0), (2.0, -6.0)]);
}

#[test]
fn a_stretch_selected_off_the_line_is_raised_and_lowered_by_the_keys_and_put_back_by_backspace() {
    let (mut rig, _) = opened("audio-editor-stretch");
    // After a press in the Editor, without a stretch, ⌫ does not delete the item: it says
    // what to do.
    rig.click(off_line(&rig, 3.0), NONE);
    rig.key(Key::Backspace, NONE);
    assert_eq!(rig.items(0).len(), 1);
    assert!(rig.app.message().starts_with("select a stretch of the waveform first"), "{}", rig.app.message());
    rig.drag(off_line(&rig, 1.0), off_line(&rig, 2.0), NONE);
    let (a, b) = wave(&rig).stretch.expect("a stretch is selected");
    assert!((a - 1.0).abs() < 0.01 && (b - 2.0).abs() < 0.01, "{a} {b}");
    rig.key(Key::ArrowUp, ALT);
    assert_eq!(line(&rig).points().len(), 4, "four points");
    assert_eq!(line(&rig).db_at(1.5), 1.0);
    assert_eq!(line(&rig).db_at(0.5), 0.0, "around it, as it was");
    rig.key(Key::ArrowDown, ALT | SHIFT);
    assert_eq!(line(&rig).db_at(1.5), 0.9);
    rig.key(Key::Backspace, NONE);
    assert!(line(&rig).is_empty(), "back to 0 dB, nothing left: {:?}", line(&rig));
    assert_eq!(rig.items(0).len(), 1);
    // A click lets go of the stretch and places the playhead.
    rig.click(off_line(&rig, 3.0), NONE);
    assert_eq!(wave(&rig).stretch, None);
    assert!((rig.cursor() - 3.0).abs() < 0.3, "{}", rig.cursor());
}

#[test]
fn the_mute_tool_mutes_a_stretch_with_5_ms_ramps_and_split_cuts_the_item() {
    let (mut rig, _) = opened("audio-editor-mute");
    rig.key(Key::Num6, NONE);
    rig.drag(off_line(&rig, 1.0), off_line(&rig, 1.5), NONE);
    let l = line(&rig);
    assert_eq!(l.db_at(1.25), FADER_FLOOR_DB);
    assert_eq!(l.db_at(0.9), 0.0);
    let ramp = l.points()[1].t - l.points()[0].t;
    assert!((ramp - 0.005).abs() < 1e-9, "{ramp}");
    assert_eq!(rig.undo_title().as_deref(), Some("Mute a stretch with the gain line"));
    rig.key(Key::Num3, NONE);
    let pps = rig.editor().pps;
    rig.click(off_line(&rig, 3.0), NONE);
    let items = rig.items(0);
    assert_eq!(items.len(), 2, "split");
    assert_eq!(rig.app.editor_audio(), Some(items[1].id), "on the part pressed in");
    assert_eq!(rig.editor().pps, pps, "the view stays");
}

#[test]
fn command_wheel_zooms_in_to_the_samples_and_command_option_wheel_the_waveform_s_height() {
    let (mut rig, _) = opened("audio-editor-zoom");
    let at = rig.editor().notes.center();
    for _ in 0..40 {
        wheel(&mut rig, at, vec2(0.0, -200.0), CMD);
    }
    let e = rig.editor();
    assert_eq!(e.pps, 48_000.0 * 16.0, "16 points a sample at most");
    let before = wave(&rig).zoom;
    wheel(&mut rig, at, vec2(0.0, -100.0), CMD | ALT);
    assert!(wave(&rig).zoom > before, "taller");
}

fn wheel(rig: &mut Rig, at: Pos2, delta: egui::Vec2, modifiers: egui::Modifiers) {
    rig.move_to(at, modifiers);
    let event = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta,
        modifiers,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    };
    rig.frame(vec![egui::Event::PointerMoved(at), event], modifiers);
}
