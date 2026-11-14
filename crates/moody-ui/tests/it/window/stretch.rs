//! The Stretch tool (D-10): `8` takes it; an edge dragged stretches the whole item with
//! its ratio written beside the pointer, a click adds a warp marker, a drag on a marker
//! takes the audio under it along, a drag in the body adds one and drags it, `⌥`-click
//! removes one; each one undo step. The waveform is drawn through the map.

use super::*;
use eframe::egui::Shape;
use moody_core::warp::{markers, stretch_of};

fn stretch(test: &str) -> Rig {
    let mut rig = Rig::new(test);
    rig.key(Key::Num8, NONE);
    assert_eq!(rig.app.tool(), 7);
    rig
}

/// How tall the waveform is drawn in the screen column at `secs` on track `row`.
fn column(rig: &Rig, row: usize, secs: f64) -> f32 {
    let (top, bottom) = (rig.at(secs, row, 0.0), rig.at(secs, row, 1.0));
    let x = top.x.round();
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for clipped in &rig.output.shapes {
        let Shape::Mesh(mesh) = &clipped.shape else { continue };
        for v in mesh.vertices.iter().filter(|v| (v.pos.x - x).abs() < 0.5 && v.pos.y > top.y && v.pos.y < bottom.y) {
            (lo, hi) = (lo.min(v.pos.y), hi.max(v.pos.y));
        }
    }
    hi - lo
}

#[test]
fn an_edge_dragged_with_the_stretch_tool_stretches_the_whole_item_and_says_by_how_much() {
    let mut rig = stretch("stretch-edge");
    let before = column(&rig, 0, 2.0);
    let (from, to) = (rig.at(4.0, 0, 0.5) - vec2(2.0, 0.0), rig.at(5.0, 0, 0.5) - vec2(2.0, 0.0));
    rig.press(from, CMD);
    rig.move_to(from + (to - from) * 0.5, CMD);
    rig.move_to(to, CMD);
    // While it is dragged, the ratio beside the pointer.
    let near = egui::Rect::from_center_size(to, vec2(160.0, 80.0));
    assert!(rig.texts_in(near).iter().any(|t| t == "×1.25"), "{:?}", rig.texts_in(near));
    rig.release(to, CMD);
    let item = rig.items(0)[0].clone();
    assert!((item.len - 5.0).abs() < 1e-6, "{}", item.len);
    assert!((stretch_of(&item) - 1.25).abs() < 1e-6);
    assert_eq!(rig.undo_title().as_deref(), Some("Stretch item to"));
    // It says so after its name, and what was at 2 s is drawn at 2.5 s.
    assert!(rig.texts_in(rig.item_rect(0, 0)).iter().any(|t| t.ends_with("· ×1.25")), "{:?}", rig.texts_in(rig.item_rect(0, 0)));
    let after = column(&rig, 0, 2.5);
    assert!((after - before).abs() <= 1.0, "{before} at 2 s, {after} at 2.5 s once stretched");
    // The other track is as it was.
    assert_eq!(rig.items(1)[0].len, 4.0);
    rig.key(Key::Z, CMD);
    assert!(rig.items(0)[0].warp.is_empty() && rig.items(0)[0].len == 4.0);
}

#[test]
fn a_click_adds_a_marker_and_a_drag_on_it_takes_the_audio_along() {
    let mut rig = stretch("stretch-marker");
    rig.click(rig.at(2.0, 0, 0.5), NONE);
    assert_eq!(rig.undo_title().as_deref(), Some("Add warp marker"));
    let item = rig.items(0)[0].clone();
    let at = markers(&item);
    assert_eq!(at.len(), 1);
    assert!((at[0].0 - 2.0).abs() < 0.02, "{at:?}");
    let t = at[0].0;
    // Dragged half a second later: what played at the marker plays there; the ends stay.
    rig.drag(rig.at(t, 0, 0.5), rig.at(t + 0.5, 0, 0.5), CMD);
    assert_eq!(rig.undo_title().as_deref(), Some("Move warp marker"));
    let item = rig.items(0)[0].clone();
    assert!((item.source_at(t + 0.5).unwrap() - t).abs() < 0.02);
    assert!((item.source_at(0.0).unwrap()).abs() < 1e-9 && (item.source_at(4.0).unwrap() - 4.0).abs() < 1e-9);
    assert!(rig.texts_in(rig.item_rect(0, 0)).iter().any(|t| t.ends_with("· warped")));
    // ⌥-click on it removes it, and the item plays as recorded again.
    let m = markers(&item)[0].0;
    rig.click(rig.at(m, 0, 0.5), ALT);
    assert_eq!(rig.undo_title().as_deref(), Some("Remove warp marker"));
    assert!(rig.items(0)[0].warp.is_empty());
}

#[test]
fn a_drag_in_the_body_adds_a_marker_and_moves_it_as_one_step() {
    let mut rig = stretch("stretch-body");
    rig.drag(rig.at(3.0, 0, 0.5), rig.at(2.5, 0, 0.5), CMD);
    let item = rig.items(0)[0].clone();
    assert_eq!(markers(&item).len(), 1);
    assert!((item.source_at(2.5).unwrap() - 3.0).abs() < 0.02);
    assert_eq!(rig.undo_title().as_deref(), Some("Move warp marker"));
    rig.key(Key::Z, CMD);
    assert!(rig.items(0)[0].warp.is_empty());
}

#[test]
fn the_waveform_is_drawn_through_the_map() {
    let mut rig = stretch("stretch-wave");
    // The tone fades out: the column at 1 s is taller than at 3 s.
    let (early, late) = (column(&rig, 0, 1.0), column(&rig, 0, 3.0));
    assert!(early > late + 2.0, "{early} {late}");
    // What was at 3 s is dragged to 1.2 s: drawn there now, as tall as it was.
    rig.drag(rig.at(3.0, 0, 0.5), rig.at(1.2, 0, 0.5), CMD);
    let moved = column(&rig, 0, 1.2);
    assert!((moved - late).abs() <= 1.5, "{moved} where {late} was");
}

#[test]
fn stretch_and_clear_warp_are_in_the_item_menus() {
    let mut rig = stretch("stretch-menus");
    rig.click(rig.at(2.0, 0, 0.5), NONE);
    rig.right_click(rig.at(1.0, 0, 0.5), NONE);
    let ids = rig.menu_ids();
    assert!(ids.contains(&"item.set_stretch") && ids.contains(&"item.clear_warp"), "{ids:?}");
    rig.choose("Clear warp");
    assert!(rig.items(0)[0].warp.is_empty());
}
