//! The inspector in the left zone: the selected track's chain (the design page's `plugins`
//! and `hiding`).

use crate::rig::*;
use eframe::egui::{self, Key, vec2};
use serde_json::json;

fn layout(rig: &Rig) -> moody_ui::InspectorLayout {
    rig.app.inspector_layout().expect("the inspector is open")
}

#[test]
fn the_inspector_shows_the_selected_tracks_chain_and_follows_the_selection() {
    let mut rig = Rig::with_tracks("inspector", &["vocal", "keys"]);
    let ids = rig.track_ids();
    rig.on_track(0, "fx.add", json!({ "kind": "compressor" }));
    rig.on_track(0, "fx.add", json!({ "kind": "eq" }));
    rig.select_no_tracks();
    rig.frame(vec![], NONE);
    assert!(rig.app.inspector_layout().is_none(), "closed by default");
    let lanes = rig.app.layout().lanes;

    // I opens it, beside the headers: the lanes give way, the headers keep their width.
    let header_w = rig.head(0).rect.width();
    rig.key(Key::I, NONE);
    let open = layout(&rig);
    assert_eq!(open.track, None);
    assert_eq!(rig.texts_in(open.rect), ["Select a track to see its instrument and fx here."]);
    assert!(rig.head(0).rect.left() >= open.rect.right(), "the headers lie right of it");
    assert_eq!(rig.head(0).rect.width(), header_w);
    assert!(rig.app.layout().lanes.width() < lanes.width());

    // A click on a header shows that track's chain.
    rig.click(rig.head(0).name.center(), NONE);
    let shown = layout(&rig);
    assert_eq!(shown.track, Some(ids[0]));
    let chain: Vec<_> = rig.tracks()[0].props.fx.iter().map(|slot| slot.id).collect();
    assert_eq!(shown.fx.iter().map(|row| row.fx).collect::<Vec<_>>(), chain);
    assert_eq!(shown.instrument, None, "a built-in is no instrument");
    let texts = rig.texts_in(shown.rect);
    for line in ["inspector-vocal", "audio", "FX", "Compressor", "EQ", "built-in", "Add fx", "palette"] {
        assert!(texts.iter().any(|t| t == line), "{line}: {texts:?}");
    }
    assert!(!texts.iter().any(|t| t == "INSTRUMENT"), "no instrument, no part for it: {texts:?}");

    // It follows the selection: the keys' chain is empty but for Add fx.
    rig.click(rig.head(1).name.center(), NONE);
    let keys = layout(&rig);
    assert_eq!((keys.track, keys.fx.len()), (Some(ids[1]), 0));
    assert!(rig.texts_in(keys.rect).iter().any(|t| t == "inspector-keys"));
    assert!(!rig.texts_in(keys.rect).iter().any(|t| t == "Compressor"));

    // Several selected: the first of them in the order of the tracks, as the design's mock does.
    rig.click(rig.head(0).name.center(), CMD);
    assert_eq!(rig.selected_tracks(), 2);
    assert_eq!(layout(&rig).track, Some(ids[0]));

    // I again closes it, and the lanes have their room back.
    rig.key(Key::I, NONE);
    assert!(rig.app.inspector_layout().is_none());
    assert_eq!(rig.app.layout().lanes.width(), lanes.width());
    // So does its button in the top bar, which opens it too.
    rig.click(rig.app.layout().inspector_button.center(), NONE);
    assert!(rig.app.inspector_layout().is_some());
    rig.click(rig.app.layout().inspector_button.center(), NONE);
    assert!(rig.app.inspector_layout().is_none());
}

#[test]
fn the_inspectors_dot_bypasses_its_name_opens_the_window_and_add_fx_adds_to_its_track() {
    let mut rig = Rig::with_tracks("inspector-lines", &["vocal", "keys"]);
    let ids = rig.track_ids();
    rig.on_track(0, "fx.add", json!({ "kind": "compressor" }));
    rig.on_track(0, "fx.add", json!({ "kind": "eq" }));
    rig.key(Key::I, NONE);
    let fx = |rig: &Rig, n: usize| rig.tracks()[0].props.fx[n].clone();

    // The dot bypasses, as one undo step, and the inspector stays as it was.
    let lines = layout(&rig);
    rig.click(lines.fx[0].dot.center(), NONE);
    assert!(fx(&rig, 0).bypass && !fx(&rig, 1).bypass);
    assert_eq!(layout(&rig), lines);
    rig.key(Key::Z, CMD);
    assert!(!fx(&rig, 0).bypass);
    rig.key(Key::Z, CMD | SHIFT);
    assert!(fx(&rig, 0).bypass);
    rig.key(Key::Z, CMD);

    // The name opens the fx's window; the inspector stays.
    rig.click(lines.fx[1].rect.center(), NONE);
    assert_eq!(rig.app.fx_windows(), [fx(&rig, 1).id]);
    assert_eq!(layout(&rig).track, Some(ids[0]));

    // Add fx asks in the palette and adds to the inspected track.
    rig.click(layout(&rig).add.unwrap().center(), NONE);
    rig.text("Reverb");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.tracks()[0].props.fx.len(), 3);
    assert_eq!(rig.tracks()[1].props.fx.len(), 0);
    assert_eq!(layout(&rig).fx.len(), 3);

    // A press on the title or a heading does nothing, and selects nothing.
    rig.click(layout(&rig).title.center(), NONE);
    rig.click(layout(&rig).headings[0].center(), NONE);
    assert_eq!(rig.selected_track_ids(), [ids[0]]);
}

#[test]
fn the_inspector_stays_beside_the_timeline_with_the_mixer_open_and_is_kept_with_the_view() {
    let mut rig = Rig::with_tracks("inspector-mixer", &["vocal"]);
    rig.wait(1.5);
    let store = rig.app.store().expect("the project is kept").clone();
    for _ in 0..20 {
        rig.on_track(0, "fx.add", json!({ "kind": "eq" }));
    }
    rig.key(Key::I, NONE);
    rig.open_mixer();
    let zone = layout(&rig);
    let window = rig.app.layout();
    let lower = rig.app.lower_zone().expect("the mixer is docked");
    assert!(zone.rect.bottom() <= lower.top() + 0.5, "it ends above the mixer: {:?} {lower:?}", zone.rect);
    assert!(lower.left() <= window.headers[0].rect.left() - zone.rect.width(), "the mixer keeps the window's width: {lower:?}");
    assert!(window.headers[0].rect.left() >= zone.rect.right());

    // Twenty fx are more than the zone has room for: the wheel scrolls them into sight.
    assert!(zone.height > zone.rect.height());
    let last = |rig: &Rig| *layout(rig).fx.last().map(|row| &row.rect).unwrap();
    assert!(last(&rig).bottom() > zone.rect.bottom());
    let at = zone.rect.center();
    rig.move_to(at, NONE);
    let event = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -2000.0),
        modifiers: NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    };
    rig.frame(vec![egui::Event::PointerMoved(at), event], NONE);
    assert!(layout(&rig).add.unwrap().bottom() <= zone.rect.bottom());
    assert!(last(&rig).top() >= zone.rect.top());

    // Kept with the view: the project opens with it open.
    rig.wait(1.5);
    drop(rig);
    let reopened = Rig::open("inspector-mixer", vec![store.dir().to_path_buf()]);
    assert!(reopened.app.inspector_layout().is_some());
}

#[test]
fn the_cross_at_the_end_of_an_inspectors_line_removes_that_fx_as_one_undo_step() {
    let mut rig = Rig::with_tracks("inspector-remove", &["vocal"]);
    rig.on_track(0, "fx.add", json!({ "kind": "compressor" }));
    rig.on_track(0, "fx.add", json!({ "kind": "eq" }));
    rig.key(Key::I, NONE);
    let chain = |rig: &Rig| rig.tracks()[0].props.fx.iter().map(|slot| slot.id).collect::<Vec<_>>();
    let before = chain(&rig);
    let lines = layout(&rig);
    rig.move_to(lines.fx[1].rect.center(), NONE);
    rig.look_at("cross", lines.fx[0].rect.union(lines.add.unwrap()).expand(8.0));

    rig.click(lines.fx[1].remove.center(), NONE);
    assert_eq!(chain(&rig), [before[0]]);
    assert_eq!(layout(&rig).fx.len(), 1);
    assert!(rig.app.fx_windows().is_empty(), "no window opened");
    rig.key(Key::Z, CMD);
    assert_eq!(chain(&rig), before);
}

#[test]
fn a_right_click_on_an_inspectors_line_opens_that_fxs_menu_and_the_inspector_stays() {
    let mut rig = Rig::with_tracks("inspector-menu", &["vocal"]);
    rig.on_track(0, "fx.add", json!({ "kind": "compressor" }));
    rig.key(Key::I, NONE);
    let lines = layout(&rig);
    rig.right_click(lines.fx[0].rect.center(), NONE);
    assert_eq!(rig.menu_ids(), ["fx.open_window", "fx.toggle_bypass", "fx.remove"]);
    rig.choose("Open its window");
    assert_eq!(rig.app.fx_windows(), [rig.tracks()[0].props.fx[0].id]);
    assert!(rig.app.inspector_layout().is_some());
    // The line Add fx has no menu.
    rig.right_click(lines.add.unwrap().center(), NONE);
    assert!(rig.app.context_menu().is_none());
}

#[test]
fn an_inspectors_line_is_dragged_up_the_chain_and_a_click_still_opens_its_window() {
    let mut rig = Rig::with_tracks("inspector-drag", &["vocal"]);
    for kind in ["compressor", "eq", "reverb"] {
        rig.on_track(0, "fx.add", json!({ "kind": kind }));
    }
    rig.key(Key::I, NONE);
    let chain = |rig: &Rig| rig.tracks()[0].props.fx.iter().map(|slot| slot.id).collect::<Vec<_>>();
    let [a, b, c] = chain(&rig)[..] else { panic!() };
    let lines = layout(&rig);
    rig.press(lines.fx[2].rect.center(), NONE);
    rig.move_to(lines.fx[0].rect.center() - vec2(0.0, 6.0), NONE);
    rig.look_at("held", lines.fx[0].rect.union(lines.add.unwrap()).expand(8.0));
    rig.release(lines.fx[0].rect.center() - vec2(0.0, 6.0), NONE);
    assert_eq!(chain(&rig), [c, a, b]);
    assert!(rig.app.fx_windows().is_empty());
    rig.click(layout(&rig).fx[0].rect.center(), NONE);
    assert_eq!(rig.app.fx_windows(), [c]);
}
