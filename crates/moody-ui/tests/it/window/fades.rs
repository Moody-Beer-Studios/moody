//! Choosing a fade's shape from a list: a right click on a fade, the submenus of an item's
//! menu, a crossfade's shapes, and the shape seen before it is chosen (the design page, `fades`).

use super::*;
use eframe::egui::{Key, vec2};
use moody_model::{Fade, FadeShape};
use moody_ui::MenuItem;

/// Two tracks of one item, the first with a fade in and a fade out of a second each.
fn faded(test: &str) -> Rig {
    let mut rig = Rig::new(test);
    let id = rig.items(0)[0].id;
    let session = rig.app.session_mut();
    session.view_mut().selection.items = [id].into();
    session.run("item.set_fade_in", serde_json::json!({ "seconds": 1.0, "bend": 0.4 })).unwrap();
    session.run("item.set_fade_out", serde_json::json!({ "seconds": 1.0, "shape": "linear" })).unwrap();
    session.view_mut().selection.items.clear();
    rig.frame(vec![], NONE);
    rig
}

fn out_handle(rig: &Rig) -> eframe::egui::Pos2 {
    rig.at(3.0, 0, 0.0) + vec2(-1.0, 6.0)
}

/// The titles of `lines`, a tick kept, with the key at their end.
fn said(lines: Vec<MenuItem>) -> Vec<String> {
    let line = |line: MenuItem| match line {
        MenuItem::Action { title, shortcut, .. } => {
            Some([Some(title), shortcut].into_iter().flatten().collect::<Vec<_>>().join(" | "))
        }
        MenuItem::Heading(text) => Some(format!("# {text}")),
        MenuItem::Sub { title, .. } => Some(format!("›{title}")),
        MenuItem::Separator => None,
    };
    lines.into_iter().filter_map(line).collect()
}

#[test]
fn a_right_click_on_a_fade_lists_its_shapes_with_its_own_ticked_under_the_row() {
    let mut rig = faded("fade-list");
    let at = out_handle(&rig);
    rig.right_click(at, NONE);
    let lines = said(rig.app.context_menu().unwrap());
    let want = ["# Fade out · 1.00 s", "Logarithmic", "Equal power", "✓ Linear", "S-curve", "Length… | 1.00 s", "Remove fade"];
    assert_eq!(lines, want);
    let (menu, row) = (rig.app.context_menu_rect().unwrap(), rig.row_rect(0));
    assert!(menu.top() >= row.bottom(), "the item stays in sight: {menu:?} {row:?}");
    assert_eq!(rig.selected(), 1);
    rig.key(Key::Escape, NONE);
    // The corner is the fade's too; the rest of the item has the item's menu.
    rig.right_click(rig.at(0.0, 0, 0.0) + vec2(5.0, 6.0), NONE);
    assert_eq!(said(rig.app.context_menu().unwrap())[..2], ["# Fade in · 1.00 s", "✓ Logarithmic"]);
    rig.key(Key::Escape, NONE);
    rig.right_click(rig.at(2.0, 0, 0.6), NONE);
    let lines = said(rig.app.context_menu().unwrap());
    assert!(["›Gain", "›Fade in", "›Fade out"].iter().all(|l| lines.contains(&l.to_string())), "{lines:?}");
}

#[test]
fn a_shape_rested_on_changes_nothing_and_one_chosen_is_one_step_that_keeps_the_length_and_the_bend() {
    let mut rig = faded("fade-choose");
    let before = rig.app.session().project().clone();
    let undo = rig.undo_title();
    rig.right_click(rig.at(1.0, 0, 0.0) + vec2(0.0, 6.0), NONE);
    let plain = rig.look_at("plain", rig.row_rect(0));
    rig.move_to(rig.menu_row("S-curve"), NONE);
    rig.frame(vec![], NONE);
    let peeked = rig.look_at("peeked", rig.row_rect(0));
    rig.look_at("menu", rig.row_rect(0).union(rig.app.context_menu_rect().unwrap()));
    assert_eq!((rig.app.session().project(), rig.undo_title()), (&before, undo));
    let bytes = |path| std::fs::read(path).unwrap();
    assert_ne!(bytes(plain), bytes(peeked), "it is drawn on the item");
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.app.session().project(), &before);
    // The second item has no fade: it is left as it is.
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    rig.wait(1.0);
    rig.click(rig.at(2.0, 1, 0.6), SHIFT);
    rig.right_click(rig.at(1.0, 0, 0.0) + vec2(0.0, 6.0), NONE);
    assert_eq!(rig.selected(), 2);
    rig.choose("S-curve");
    assert_eq!(rig.items(0)[0].fade_in, Fade { len: 1.0, shape: FadeShape::SCurve, bend: 0.4 });
    assert_eq!(rig.items(1)[0].fade_in.len, 0.0);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &before, "one step");
}

#[test]
fn the_item_menu_sets_a_fade_and_a_shape_for_a_fade_that_is_not_there_asks_for_its_length() {
    let mut rig = faded("fade-sub");
    rig.right_click(rig.at(2.0, 0, 0.6), NONE);
    rig.click(rig.menu_row("Fade out"), NONE);
    assert_eq!(said(rig.app.context_submenu().unwrap())[2], "✓ Linear");
    rig.look_at("sub", rig.app.context_menu_rect().unwrap().union(rig.app.context_submenu_rect().unwrap()).expand(8.0));
    rig.click(rig.menu_row("Remove fade"), NONE);
    assert_eq!((rig.items(0)[0].fade_out.len, rig.items(0)[0].fade_in.len), (0.0, 1.0));
    rig.right_click(rig.at(2.0, 0, 0.6), NONE);
    rig.click(rig.menu_row("Fade out"), NONE);
    let want = ["Logarithmic", "Equal power", "Linear", "S-curve", "Length… | none"];
    assert_eq!(said(rig.app.context_submenu().unwrap()), want, "no shape is ticked");
    rig.click(rig.menu_row("Equal power"), NONE);
    assert_eq!(rig.items(0)[0].fade_out.len, 0.0);
    assert_eq!(rig.app.palette_field(), Some(("", 0)), "the length is asked for");
    rig.text("0.5");
    rig.key(Key::Enter, NONE);
    let fade = rig.items(0)[0].fade_out;
    assert_eq!((fade.len, fade.shape), (0.5, FadeShape::EqualPower));
}

#[test]
fn length_starts_from_what_it_is_and_the_shape_beside_it_goes_by_its_name() {
    let mut rig = faded("fade-length");
    rig.right_click(out_handle(&rig), NONE);
    rig.choose("Length…");
    assert_eq!(rig.app.palette_field(), Some(("1.0", 3)));
    rig.text("0.25");
    rig.key(Key::Tab, NONE);
    rig.text("equal p");
    rig.key(Key::Enter, NONE);
    let fade = rig.items(0)[0].fade_out;
    assert_eq!((fade.len, fade.shape), (0.25, FadeShape::EqualPower));
}

#[test]
fn a_fade_with_a_shape_of_reapers_lists_that_one_while_it_has_it() {
    let mut rig = faded("fade-reaper");
    let id = rig.items(0)[0].id;
    rig.app.session_mut().view_mut().selection.items = [id].into();
    rig.app.session_mut().run("item.set_fade_out", serde_json::json!({ "shape": "reaper_steep" })).unwrap();
    rig.right_click(out_handle(&rig), NONE);
    assert_eq!(said(rig.app.context_menu().unwrap())[5], "✓ REAPER's steep S-curve");
    rig.choose("Linear");
    rig.right_click(out_handle(&rig), NONE);
    assert_eq!(said(rig.app.context_menu().unwrap()).len(), 7);
}

#[test]
fn the_handle_says_the_length_and_the_shape_of_its_fade() {
    let mut rig = faded("fade-label");
    let says = |rig: &Rig, text: &str| rig.texts().iter().any(|(_, t)| t == text);
    assert!(!says(&rig, "1.00 s · Linear"));
    let at = out_handle(&rig);
    rig.move_to(at, NONE);
    rig.frame(vec![], NONE);
    assert!(says(&rig, "1.00 s · Linear"));
    rig.look_at("label", rig.row_rect(0));
    rig.click(at, NONE);
    rig.click(at, NONE);
    rig.frame(vec![], NONE);
    assert!(says(&rig, "1.00 s · S-curve"), "a double click says what it did");
}

#[test]
fn a_crossfade_s_menu_starts_with_its_shapes_and_sets_both_sides() {
    let (mut rig, a, b) = overlapped("fade-cross");
    rig.right_click(rig.at(3.25, 0, 0.6), NONE);
    assert_eq!(said(rig.app.context_menu().unwrap())[..3], ["# Crossfade", "✓ Equal power", "Linear"]);
    rig.move_to(rig.menu_row("Linear"), NONE);
    rig.frame(vec![], NONE);
    assert_eq!(item_of(&rig, a).fade_out.shape, FadeShape::EqualPower);
    rig.look_at("cross", rig.app.context_menu_rect().unwrap().union(rig.row_rect(0)));
    rig.choose("Linear");
    assert_eq!((item_of(&rig, a).fade_out.shape, item_of(&rig, b).fade_in.shape), (FadeShape::Linear, FadeShape::Linear));
    assert_eq!(rig.undo_title().as_deref(), Some("Set crossfade shape"));
}

#[test]
fn a_take_s_fade_lists_its_shapes_under_its_own_lane() {
    let mut rig = Rig::new("fade-take");
    rig.record(0, 1.0, 3.0);
    rig.wait(1.0);
    let corner = rig.edge(1.0, false, 0) + vec2(4.0, 0.0);
    let at = eframe::egui::pos2(corner.x, rig.on_lane(1.0, 0, 0.0).y + 5.0);
    rig.right_click(at, NONE);
    let lines = said(rig.app.context_menu().unwrap());
    assert!(lines[0].starts_with("# Fade in"), "{lines:?}");
    assert!(rig.app.context_menu_rect().unwrap().top() >= rig.on_lane(1.0, 0, 1.0).y, "under the take");
}
