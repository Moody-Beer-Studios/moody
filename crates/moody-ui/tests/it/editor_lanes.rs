//! The Editor's lane under the notes shows velocity or one of the item's controllers (the
//! design page's `editor`): its name is a menu, and an event is drawn, moved, deleted and
//! erased with the tools, one undo step each.

use crate::rig::*;
use eframe::egui::{Key, Pos2};
use moody_model::*;
use serde_json::json;

/// 120 bpm: a beat is half a second.
const BEAT: f64 = 0.5;
const WHEEL: ControlKind = ControlKind::Cc(1);

/// A window with an instrument track "Keys" holding a MIDI item of two bars from 0: two
/// notes and the mod wheel at 30 from the start, selected, with the Editor open on it.
fn keys(test: &str) -> (Rig, ItemId) {
    let mut rig = Rig::with_tracks(test, &["audio"]);
    rig.app.session_mut().run("track.add_instrument", json!({ "kind": "", "name": "Keys" })).unwrap();
    let lane = rig.tracks()[1].lanes[0].id;
    let wheel = Control { at: 0, ch: 0, kind: WHEEL, value: 30 };
    let clip = Clip::new(vec![Note::new(0, PPQ, 60, 100), Note::new(4 * PPQ, PPQ, 64, 90)], vec![wheel]);
    let item = Item::new_midi(clip, 0.0, 8.0 * BEAT);
    let id = item.id;
    rig.app.session_mut().edit("Add", |t| t.apply(Op::InsertItem { lane, item })).unwrap();
    rig.app.session_mut().view_mut().selection.items = [id].into();
    rig.frame(vec![], NONE);
    rig.key(Key::Num2, CMD);
    rig.frame(vec![], NONE);
    (rig, id)
}

/// (tick, value) of the item's events of `kind`.
fn events(rig: &Rig, id: ItemId, kind: ControlKind) -> Vec<(i64, u16)> {
    let placed = rig.app.session().project().item(id).unwrap();
    placed.item.midi().unwrap().clip.controls.iter().filter(|c| c.kind == kind).map(|c| (c.at, c.value)).collect()
}

/// The point in the lane at `secs` and the height of `value`.
fn in_lane(rig: &Rig, secs: f64, value: u16) -> Pos2 {
    let e = rig.editor();
    Pos2::new(e.x_of(secs), e.control_y(value, 127))
}

/// Shows the mod wheel in the lane, from the menu of its name.
fn show_wheel(rig: &mut Rig) {
    rig.click(rig.editor().velocity_label.center(), NONE);
    rig.choose("Mod wheel");
}

#[test]
fn the_lane_s_name_lists_the_item_s_controllers_and_shows_the_one_chosen() {
    let (mut rig, _) = keys("lanes-menu");
    assert!(rig.texts_in(rig.editor().velocity_label).iter().any(|t| t == "Velocity"));
    rig.click(rig.editor().velocity_label.center(), NONE);
    let menu = rig.texts_in(rig.app.context_menu_rect().unwrap());
    rig.look_at("menu", rig.app.context_menu_rect().unwrap().union(rig.editor().velocity_label).expand(8.0));
    for line in ["✓ Velocity", "Mod wheel", "CC 1 ● 1", "Pitch bend", "Pressure", "Other controller…"] {
        assert!(menu.iter().any(|t| t == line), "{line:?} in {menu:?}");
    }
    rig.choose("Mod wheel");
    let e = rig.editor();
    assert_eq!(e.control.kind, Some(WHEEL));
    assert_eq!(e.control.events.len(), 1, "the wheel's one event is a dot");
    assert!(e.bars.is_empty(), "no velocity bars while it shows a controller");
    let name = rig.texts_in(e.velocity_label);
    assert!(name.iter().any(|t| t == "Mod wheel") && name.iter().any(|t| t == "CC 1"), "{name:?}");
    // Any controller from the palette, by its name.
    rig.palette("Editor lane: velocity, a CC, the bend or the pressure", &["Brightness"]);
    assert_eq!(rig.editor().control.kind, Some(ControlKind::Cc(74)));
    assert!(rig.shows("No brightness in this item: the Draw tool or an ⌥-drag draws it"));
    rig.look_at("empty", rig.editor().velocity.union(rig.editor().velocity_label).expand(4.0));
    rig.click(rig.editor().velocity_label.center(), NONE);
    rig.choose("Velocity");
    assert_eq!(rig.editor().control.kind, None);
    assert!(!rig.editor().bars.is_empty());
}

#[test]
fn a_draw_drag_writes_an_event_a_grid_step_and_leaves_the_notes() {
    let (mut rig, id) = keys("lanes-draw");
    show_wheel(&mut rig);
    rig.click(rig.editor().grid_choice.unwrap().center(), NONE);
    rig.choose("1/16");
    let notes = rig.notes_of(id);
    rig.key(Key::Num7, NONE);
    // Two beats from beat 4 at a sixteenth: eight steps, rising.
    let (from, to) = (in_lane(&rig, 4.0 * BEAT + 0.01, 20), in_lane(&rig, 6.0 * BEAT - 0.01, 100));
    rig.press(from, NONE);
    for i in 1..=10 {
        rig.move_to(from + (to - from) * (i as f32 / 10.0), NONE);
    }
    rig.look_at("drawing", rig.editor().velocity.union(rig.editor().velocity_label).expand(4.0));
    rig.release(to, NONE);
    let drawn = events(&rig, id, WHEEL);
    assert_eq!(drawn.len(), 9, "the one at the start and eight drawn: {drawn:?}");
    let ticks: Vec<i64> = drawn[1..].iter().map(|(t, _)| *t).collect();
    assert_eq!(ticks, (0..8).map(|i| 4 * PPQ + i * PPQ / 4).collect::<Vec<_>>());
    assert!(drawn[1..].windows(2).all(|w| w[0].1 <= w[1].1), "they rise with the stroke: {drawn:?}");
    assert_eq!(rig.notes_of(id), notes, "no note changed");
    assert_eq!(rig.undo_title().as_deref(), Some("Draw controller events"));
    rig.look_at("drawn", rig.editor().velocity.union(rig.editor().velocity_label).expand(4.0));
    rig.key(Key::Z, CMD);
    assert_eq!(events(&rig, id, WHEEL), [(0, 30)], "one undo step");
}

#[test]
fn select_moves_an_event_in_time_and_value_and_backspace_deletes_it() {
    let (mut rig, id) = keys("lanes-move");
    show_wheel(&mut rig);
    rig.app.session_mut().run("control.add", json!({ "kind": "cc1", "beat": 2.0, "value": 64 })).unwrap();
    rig.frame(vec![], NONE);
    rig.key(Key::Num1, NONE);
    let n = rig.editor().control.events.iter().find(|(_, _, v)| *v == 64).unwrap().0;
    let dot = rig.editor().event(n).unwrap();
    // A beat later and 20 higher.
    rig.press(dot, NONE);
    let to = in_lane(&rig, 3.0 * BEAT, 84);
    rig.move_to(dot + (to - dot) * 0.5, NONE);
    rig.move_to(to, NONE);
    assert!(rig.shows("Mod wheel 84 · 1.4.1"), "the label says the value and where: {:?}", rig.texts_in(rig.editor().velocity));
    rig.release(to, NONE);
    assert_eq!(events(&rig, id, WHEEL), [(0, 30), (3 * PPQ, 84)]);
    assert_eq!(rig.undo_title().as_deref(), Some("Move controller events"));
    assert!(rig.app.session().view().selection.notes.is_empty());
    rig.key(Key::Backspace, NONE);
    assert_eq!(events(&rig, id, WHEEL), [(0, 30)]);
    assert_eq!(rig.undo_title().as_deref(), Some("Delete controller events"));
    assert_eq!(rig.notes_of(id).len(), 2, "⌫ took the event, not a note");
}

#[test]
fn erase_takes_every_event_it_passes_as_one_step() {
    let (mut rig, id) = keys("lanes-erase");
    show_wheel(&mut rig);
    rig.app
        .session_mut()
        .run("control.draw", json!({ "kind": "cc1", "beats": "1,2,3,4,5", "values": "10,20,30,40,50" }))
        .unwrap();
    rig.frame(vec![], NONE);
    rig.key(Key::Num5, NONE);
    // A line from beat 1.5 to 4.5 that rises through the dots at beats 2, 3 and 4, in a few
    // quick moves that jump over them.
    let (from, to) = (in_lane(&rig, 1.5 * BEAT, 15), in_lane(&rig, 4.5 * BEAT, 45));
    rig.press(from, NONE);
    for i in 1..=4 {
        rig.move_to(from + (to - from) * (i as f32 / 4.0), NONE);
    }
    rig.release(to, NONE);
    assert_eq!(events(&rig, id, WHEEL), [(0, 30), (PPQ, 10), (5 * PPQ, 50)]);
    assert_eq!(rig.undo_title().as_deref(), Some("Delete controller events"));
}
