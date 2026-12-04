//! One pointer (design page `#tools`, step 1): with the Select tool `⌥` is the pencil. It
//! cuts an item, draws an empty MIDI item and a tempo point, deletes an automation point,
//! chooses a take (`takes.rs`), and with `⇧` draws the range; `⌘⌥` is the Stretch tool's
//! press. The Editor's lines are in `editor.rs` and `audio_editor.rs`.

use super::*;
use serde_json::json;

#[test]
fn option_click_on_an_item_cuts_it_there_as_one_step_and_an_option_drag_still_copies() {
    let mut rig = Rig::new("pencil-cut");
    assert_eq!(rig.app.tool(), 0);
    rig.click(rig.at(2.0, 0, 0.5), ALT);
    let items = rig.items(0);
    assert_eq!(items.len(), 2, "{items:?}");
    assert!((items[0].end() - 2.0).abs() < 0.05 && (items[1].start - 2.0).abs() < 0.05, "{items:?}");
    assert_eq!(rig.selected_items(), [items[1].id].into(), "the later piece stays selected");
    assert_eq!(rig.undo_title().as_deref(), Some("Split items at time"));
    // A drag from the body still places a copy.
    rig.wait(1.0);
    rig.drag(rig.at(1.0, 1, 0.5), rig.at(6.0, 1, 0.5), ALT);
    assert_eq!(rig.items(1).len(), 2, "copied, not cut");
}

#[test]
fn option_on_empty_space_of_a_midi_track_draws_an_empty_item_and_elsewhere_does_as_without() {
    let mut rig = Rig::with_tracks("pencil-midi-item", &["audio"]);
    rig.app.session_mut().run("track.add_instrument", json!({ "kind": "", "name": "Keys" })).unwrap();
    rig.frame(vec![], NONE);
    rig.click(rig.at(6.0, 1, 0.5), ALT);
    assert_eq!(rig.items(1).len(), 1);
    assert_eq!(rig.undo_title().as_deref(), Some("Add an empty MIDI item"));
    rig.wait(1.0);
    rig.drag(rig.at(10.0, 1, 0.5), rig.at(14.0, 1, 0.5), ALT);
    let items = rig.items(1);
    assert_eq!(items.len(), 2);
    assert!((items[1].start - 10.0).abs() < 0.05 && (items[1].len - 4.0).abs() < 0.05, "{items:?}");
    // On the audio track ⌥ draws nothing: the click places the playhead.
    rig.wait(1.0);
    rig.click(rig.at(8.0, 0, 0.5), ALT);
    assert_eq!(rig.items(0).len(), 1);
    assert!((rig.cursor() - 8.0).abs() < 0.05, "{}", rig.cursor());
}

#[test]
fn option_click_on_an_automation_point_deletes_it() {
    let mut rig = Rig::new("pencil-auto");
    let gain = rig.automate(0, "gain");
    let args = json!({ "lane": gain.to_string(), "seconds": 2.0, "value": -6.0 });
    rig.app.session_mut().run("automation.add_point", args).unwrap();
    rig.frame(vec![], NONE);
    rig.click(rig.on_auto(gain, 2.0, moody_ui::fader_pos(-6.0)), ALT);
    assert!(rig.auto_points(gain).is_empty());
    assert_eq!(rig.undo_title().as_deref(), Some("Delete automation points"));
}

#[test]
fn shift_option_drag_in_the_lanes_draws_the_range_even_over_items() {
    let mut rig = Rig::new("pencil-range");
    let both = Modifiers { shift: true, alt: true, ..NONE };
    rig.drag(rig.at(1.0, 0, 0.5), rig.at(3.0, 1, 0.5), both);
    let range = range(&rig).expect("a range");
    assert!((range.0 - 1.0).abs() < 0.05 && (range.1 - 3.0).abs() < 0.05, "{range:?}");
    assert_eq!(rig.items(0)[0].start, 0.0, "the item under it did not move");
}

#[test]
fn command_option_click_on_an_audio_item_adds_a_warp_marker_and_again_on_it_removes_it() {
    let mut rig = Rig::new("pencil-warp");
    let both = Modifiers { alt: true, ..CMD };
    rig.click(rig.at(2.0, 0, 0.5), both);
    assert_eq!(moody_core::warp::markers(&rig.items(0)[0]).len(), 1, "{:?}", rig.items(0)[0].warp);
    assert_eq!(rig.items(0).len(), 1, "and it is not cut");
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.5), both);
    assert!(rig.items(0)[0].warp.is_empty());
}

#[test]
fn option_click_on_empty_tempo_space_adds_a_point_at_the_tempo_under_the_pointer() {
    let mut rig = Rig::new("pencil-tempo");
    rig.app.session_mut().run("tempo.set", json!({ "bpm": 60.0, "at_bar": 5 })).unwrap();
    rig.wait(0.1);
    let at = pos2(rig.in_tempo(4.0 * 60.0 + 20.0).x, rig.app.tempo_dot_y(90.0));
    rig.click(at, ALT);
    assert_eq!(rig.points(), [(1, 120.0, false), (3, 90.0, false), (5, 60.0, false)]);
    assert_eq!(rig.app.session().view().cursor, 0.0, "the playhead stays");
}

#[test]
fn with_option_held_a_badge_beside_the_pointer_says_what_a_press_would_do() {
    use moody_ui::Pencil;
    let mut rig = Rig::with_tracks("pencil-badge", &["audio"]);
    rig.app.session_mut().run("track.add_instrument", json!({ "kind": "", "name": "Keys" })).unwrap();
    rig.frame(vec![], NONE);
    let on_item = rig.at(2.0, 0, 0.5);
    rig.move_to(on_item, NONE);
    assert_eq!(rig.app.pencil(), None, "nothing without ⌥");
    rig.move_to(on_item, ALT);
    assert_eq!(rig.app.pencil(), Some(Pencil::Cut));
    rig.look_at("cut", egui::Rect::from_center_size(on_item + vec2(12.0, 12.0), vec2(80.0, 60.0)));
    rig.move_to(on_item, Modifiers { alt: true, ..CMD });
    assert_eq!(rig.app.pencil(), Some(Pencil::Stretch));
    rig.move_to(on_item, Modifiers { alt: true, shift: true, ..NONE });
    assert_eq!(rig.app.pencil(), Some(Pencil::Range));
    let empty_midi = rig.at(8.0, 1, 0.5);
    rig.move_to(empty_midi, ALT);
    assert_eq!(rig.app.pencil(), Some(Pencil::Draw));
    rig.look_at("draw", egui::Rect::from_center_size(empty_midi + vec2(12.0, 12.0), vec2(80.0, 60.0)));
    rig.move_to(rig.at(8.0, 0, 0.5), ALT);
    assert_eq!(rig.app.pencil(), None, "an audio track's empty row draws nothing");
}
