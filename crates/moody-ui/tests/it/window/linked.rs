//! Linked copies (#422, `#linked`): making them by key and menu, seeing which items are
//! linked, and the Editor saying how far a change reaches.

use crate::rig::*;
use eframe::egui::{Key, Modifiers, Shape};
use moody_model::*;
use serde_json::json;

const BAR: f64 = 2.0;

fn duplicate_linked(rig: &mut Rig) {
    match cfg!(target_os = "macos") {
        true => rig.key(Key::D, Modifiers::CTRL),
        false => rig.key(Key::D, Modifiers { alt: true, shift: true, ..NONE }),
    }
    rig.frame(vec![], NONE);
}

/// A beat of a bar on an instrument track, duplicated twice as linked, the last selected;
/// a plain copy of it after them.
fn beat(test: &str) -> Rig {
    let mut rig = Rig::with_tracks(test, &["audio"]);
    rig.app.session_mut().run("track.add_instrument", json!({ "kind": "", "name": "Drums" })).unwrap();
    let lane = rig.tracks()[1].lanes[0].id;
    let notes = (0..4).map(|n| Note::new(n * PPQ, PPQ / 2, 60 + n as u8, 100)).collect();
    let item = Item { name: Some("Verse beat".into()), ..Item::new_midi(Clip::new(notes, Vec::new()), 0.0, BAR) };
    let id = item.id;
    rig.app.session_mut().edit("Add", |t| t.apply(Op::InsertItem { lane, item })).unwrap();
    rig.app.session_mut().view_mut().selection.items = [id].into();
    rig.key(Key::D, CMD);
    let plain = rig.items(1)[1].id;
    rig.app.session_mut().run("item.move_by", json!({ "seconds": 3.0 * BAR })).unwrap();
    rig.app.session_mut().view_mut().selection.items = [id].into();
    duplicate_linked(&mut rig);
    duplicate_linked(&mut rig);
    assert_eq!(rig.items(1).len(), 4);
    assert!(rig.items(1).iter().all(|i| i.link.is_some() == (i.id != plain)));
    rig
}

/// How many dashes are drawn in `rect`: each is a line of its own.
fn dashes(rig: &Rig, rect: eframe::egui::Rect) -> usize {
    let within = |p: &[eframe::egui::Pos2]| p.iter().all(|p| rect.expand(0.2).contains(*p));
    let lines = rig.output.shapes.iter().filter(|s| match &s.shape {
        Shape::LineSegment { points, stroke } => stroke.width == 1.5 && within(points),
        _ => false,
    });
    lines.count()
}

#[test]
fn linked_items_are_outlined_with_dashes_while_one_of_them_is_selected() {
    let mut rig = beat("linked-outline");
    rig.quiet_frame();
    let rects: Vec<_> = (0..4).map(|n| rig.item_rect(1, n).shrink(4.0)).collect();
    let near = rects[0].union(rects[3]).expand(6.0);
    rig.look_at("selected", near);
    let drawn: Vec<bool> = rects.iter().map(|r| dashes(&rig, *r) > 10).collect();
    assert_eq!(drawn, [true, true, false, false], "not the one selected, nor the plain copy");

    rig.app.session_mut().view_mut().selection.items.clear();
    rig.quiet_frame();
    rig.look_at("none-selected", near);
    assert_eq!(dashes(&rig, near), 0);
}

#[test]
fn an_item_s_menu_has_the_linked_lines_only_where_the_item_is_linked() {
    let mut rig = beat("linked-menu");
    let lines = ["item.duplicate_linked", "item.select_linked", "item.make_independent"];
    let has = |rig: &Rig| lines.map(|id| rig.menu_ids().contains(&id));
    rig.right_click(rig.at(4.5 * BAR, 1, 0.8), NONE);
    assert_eq!(has(&rig), [true, false, false], "the plain copy: {:?}", rig.menu_ids());
    rig.key(Key::Escape, NONE);

    rig.right_click(rig.at(0.5 * BAR, 1, 0.8), NONE);
    assert_eq!(has(&rig), [true, true, true]);
    rig.look_at("menu", rig.app.layout().lanes);
    rig.choose("Select the 3 linked items");
    assert_eq!(rig.selected(), 3);

    rig.click(rig.at(0.5 * BAR, 1, 0.8), NONE);
    rig.right_click(rig.at(0.5 * BAR, 1, 0.8), NONE);
    rig.choose("Make independent");
    let linked: Vec<bool> = rig.items(1).iter().map(|i| i.link.is_some()).collect();
    assert_eq!(linked, [false, true, true, false]);
    assert_eq!(rig.undo_title().as_deref(), Some("Make independent"));
}

#[test]
fn the_editor_says_how_many_items_a_change_reaches_and_the_status_line_that_it_did() {
    let mut rig = beat("linked-editor");
    rig.key(Key::Num2, CMD);
    rig.frame(vec![], NONE);
    let e = rig.editor();
    let (n, button) = e.linked.expect("a linked item is shown");
    assert_eq!(n, 3);
    assert_eq!(rig.texts_in(button.expand(1.0)), ["Changes 3 items ▾"]);
    assert!(e.piano.is_some_and(|r| r.left() > button.right()));
    rig.look_at(
        "line",
        eframe::egui::Rect::from_min_max(e.zone.min, eframe::egui::pos2(e.zone.right(), e.ruler.bottom() + 60.0)),
    );

    // A note deleted in one is gone in all, and said.
    let first = rig.on_note(0);
    rig.click(first, NONE);
    rig.key(Key::Delete, NONE);
    let notes: Vec<usize> = rig.items(1).iter().map(|i| i.midi().unwrap().clip.notes.len()).collect();
    assert_eq!(notes, [3, 3, 3, 4]);
    rig.frame(vec![], NONE);
    assert!(rig.status().contains(&"Changed in 3 linked items".to_string()), "{:?}", rig.status());

    // Its menu lets this one go, and the button with it.
    rig.click(button.center(), NONE);
    rig.look_at("menu", e.zone);
    rig.choose("Make independent");
    assert_eq!(rig.editor().linked, None);
    assert_eq!(rig.items(1).iter().filter(|i| i.link.is_some()).count(), 2);
}

#[test]
fn the_waveform_s_line_says_it_too_and_its_buttons_make_room() {
    let mut rig = Rig::new("linked-audio");
    rig.click(rig.at(0.2, 0, 0.8), NONE);
    rig.key(Key::Num2, CMD);
    rig.frame(vec![], NONE);
    let before = rig.editor().audio.unwrap().waveform_button;
    assert_eq!(rig.editor().linked, None);
    duplicate_linked(&mut rig);
    let e = rig.editor();
    let (n, button) = e.linked.expect("a linked item is shown");
    assert_eq!(n, 2);
    let now = e.audio.as_ref().unwrap().waveform_button;
    assert_eq!((button.left(), now.left()), (before.left(), button.right() + 10.0));
    rig.look_at(
        "line",
        eframe::egui::Rect::from_min_max(e.zone.min, eframe::egui::pos2(e.zone.right(), e.ruler.bottom() + 60.0)),
    );
}
