//! The versions of a built-in and of an item's stretching (the design page's
//! `soundversions`). `test.two` is a built-in for tests that has two; every real one has one.

use crate::rig::*;
use eframe::egui::{Key, Modifiers, Rect};
use moody_dsp::fx::testing::TWO;
use moody_model::stretching::testing::two_versions;
use moody_model::{FxId, FxKind, FxSlot};
use serde_json::json;

const NONE: Modifiers = Modifiers::NONE;
const CMD: Modifiers = Modifiers::COMMAND;

/// A track whose fx are a `test.two` and an EQ, both windows open.
fn rig(test: &str) -> (Rig, FxId, FxId) {
    let mut rig = Rig::with_tracks(test, &["keys"]);
    rig.on_track(0, "fx.add", json!({ "kind": TWO }));
    rig.on_track(0, "fx.add", json!({ "kind": "eq" }));
    let (two, eq) = (rig.tracks()[0].props.fx[0].id, rig.tracks()[0].props.fx[1].id);
    (rig, two, eq)
}

fn open_window(rig: &mut Rig, n: usize) {
    rig.click(rig.head(0).fx.unwrap().center(), NONE);
    rig.click(rig.app.fx_list_layout().unwrap().rows[n].rect.center(), NONE);
    rig.wait(0.1);
}

fn slot(rig: &Rig) -> FxSlot {
    rig.tracks()[0].props.fx[0].clone()
}

fn version(rig: &Rig) -> u32 {
    slot(rig).kind.version().unwrap()
}

/// The version the list ticks.
fn ticked(rig: &Rig) -> Vec<u32> {
    let list = rig.app.version_list_layout().expect("the list is open");
    list.lines.iter().filter(|(_, r)| rig.texts_in(*r).iter().any(|t| t == "✓")).map(|(n, _)| *n).collect()
}

#[test]
fn a_window_shows_a_version_only_where_there_is_a_choice_and_its_list_ticks_the_one_that_plays() {
    let (mut rig, two, eq) = rig("versions-window");
    open_window(&mut rig, 1);
    assert!(rig.app.fx_window(eq).unwrap().version.is_none(), "an EQ has one version");
    rig.look_at("one", rig.app.fx_window(eq).unwrap().bar);
    rig.click(rig.app.fx_window(eq).unwrap().close.center(), NONE);
    open_window(&mut rig, 0);
    let window = rig.app.fx_window(two).unwrap();
    let button = window.version.expect("the button is there");
    assert!(button.left() >= window.name.right() && window.bar.contains_rect(button), "{button:?} in {window:?}");
    assert_eq!(rig.texts_in(button), ["v2"], "a new one is the newest, and nothing lies under it");
    assert!(rig.texts_in(window.name).iter().any(|t| t == "Two"), "the track's chip gives way to the name");
    let tip = rig.tip_at(button.center());
    assert!(tip.iter().any(|t| t == "Plays version 2, the newest"), "{tip:?}");
    rig.click(button.center(), NONE);
    let list = rig.app.version_list_layout().unwrap();
    assert!(list.rect.top() >= button.bottom());
    assert_eq!(list.lines.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [2, 1], "the newest first");
    let first = rig.texts_in(list.lines[0].1);
    for text in ["Version 2", "newest · Moody 0.2.0", "Twice as loud; Shape is new", "✓"] {
        assert!(first.iter().any(|t| t == text), "{text:?} in {first:?}");
    }
    assert_eq!(ticked(&rig), [2]);
    rig.look_at("newest", list.rect.union(window.rect).expand(8.0));
    // The button again closes it.
    rig.click(button.center(), NONE);
    assert!(rig.app.version_list_layout().is_none());
}

#[test]
fn versions_are_compared_with_the_list_open_and_one_undo_gives_the_first_back() {
    let (mut rig, two, _) = rig("versions-compare");
    rig.on_track(0, "fx.set_params", json!({ "fx": two.to_string(), "values": "gain=-6 shape=80" }));
    let before = slot(&rig);
    let steps = rig.app.session().undo_len();
    open_window(&mut rig, 0);
    let rows = |rig: &Rig| rig.app.fx_window(two).unwrap().params.rows.iter().map(|(n, _)| *n).collect::<Vec<_>>();
    assert_eq!(rows(&rig), ["gain", "shape"]);
    rig.click(rig.app.fx_window(two).unwrap().version.unwrap().center(), NONE);
    // A click on the other plays it, and the list stays.
    rig.click(rig.app.version_list_layout().unwrap().lines[1].1.center(), NONE);
    assert_eq!((version(&rig), ticked(&rig)), (1, vec![1]));
    rig.quiet_frame();
    assert_eq!(rows(&rig), ["gain"], "a value the first has not is hidden");
    let window = rig.app.fx_window(two).unwrap();
    rig.look_at("older", rig.app.version_list_layout().unwrap().rect.union(window.rect).expand(8.0));
    // ↑ and ↓ go from one to the next, and stop at the ends; Space still plays.
    rig.key(Key::ArrowUp, NONE);
    assert_eq!((version(&rig), ticked(&rig)), (2, vec![2]));
    rig.key(Key::ArrowUp, NONE);
    assert_eq!(version(&rig), 2);
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(version(&rig), 1);
    rig.key(Key::Enter, NONE);
    assert!(rig.app.version_list_layout().is_none());
    let after = slot(&rig);
    let values = |slot: &FxSlot| match &slot.kind {
        FxKind::Builtin { params, .. } => params.clone(),
        _ => unreachable!(),
    };
    assert_eq!(values(&after), values(&before), "its values are kept");
    assert_eq!(rig.app.session().undo_len(), steps + 1, "one step for the visit");
    rig.key(Key::Z, CMD);
    assert_eq!(slot(&rig), before);
}

#[test]
fn escape_or_a_press_beside_the_list_closes_it_and_a_visit_that_changes_nothing_is_no_step() {
    let (mut rig, two, _) = rig("versions-close");
    open_window(&mut rig, 0);
    let steps = rig.app.session().undo_len();
    let button = |rig: &Rig| rig.app.fx_window(two).unwrap().version.unwrap().center();
    rig.click(button(&rig), NONE);
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::ArrowUp, NONE);
    rig.key(Key::Escape, NONE);
    assert!(rig.app.version_list_layout().is_none());
    assert_eq!(rig.app.fx_windows(), [two], "Escape closed the list only");
    assert_eq!(rig.app.session().undo_len(), steps);
    rig.click(button(&rig), NONE);
    rig.key(Key::ArrowDown, NONE);
    // The press goes on to what it lands on: here the window's bypass.
    rig.click(rig.app.fx_window(two).unwrap().bypass.center(), NONE);
    assert!(rig.app.version_list_layout().is_none());
    assert!(slot(&rig).bypass && version(&rig) == 1);
    assert_eq!(rig.app.session().undo_len(), steps + 2);
    // ⌘Z while the list is open takes back the visit so far.
    rig.click(button(&rig), NONE);
    rig.key(Key::ArrowUp, NONE);
    rig.key(Key::Z, CMD);
    assert_eq!((version(&rig), ticked(&rig)), (1, vec![1]));
}

#[test]
fn the_mixers_column_has_the_version_after_the_name_too() {
    let (mut rig, ..) = rig("versions-column");
    rig.open_mixer();
    rig.click(rig.strip(0).fx[0].1.center(), NONE);
    rig.wait(0.5);
    let params = rig.mixer().params.unwrap();
    let head = Rect::from_min_max(params.rect.min, params.list.right_top());
    let button = params.version.expect("the button is there");
    assert!(head.contains_rect(button) && button.right() < params.to_window.unwrap().left(), "{button:?} in {head:?}");
    assert_eq!(rig.texts_in(button), ["v2"]);
    assert_eq!(rig.texts_cut_in(head), Vec::<String>::new());
    rig.click(button.center(), NONE);
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(version(&rig), 1);
    let list = rig.app.version_list_layout().unwrap();
    rig.look_at("column", list.rect.union(params.rect).expand(8.0));
    // An EQ's column has none.
    rig.click(rig.strip(0).fx[1].1.center(), NONE);
    assert!(rig.app.version_list_layout().is_none(), "it went with its button");
}

#[test]
fn a_pedal_boards_node_has_its_version_by_its_name_and_the_list_opens_in_the_boards_window() {
    for own in [false, true] {
        let mut rig = Rig::with_tracks(if own { "versions-board-own" } else { "versions-board" }, &["keys"]);
        if own {
            rig.own_windows();
        }
        rig.on_track(0, "fx.add", json!({ "kind": "board" }));
        let fx = slot(&rig).id;
        let button = |rig: &Rig| rig.app.fx_window(fx).unwrap().params.version;
        let add = json!({ "fx": fx.to_string(), "kind": TWO, "x": 200.0, "y": 100.0, "into": "in>out" });
        rig.app.session_mut().run("board.add_node", add).unwrap();
        rig.open_mixer();
        rig.click(rig.strip(0).fx[0].1.center(), NONE);
        rig.click(rig.mixer().params.unwrap().to_window.unwrap().center(), NONE);
        if own {
            let title = rig.windows().into_iter().find(|w| w.starts_with("Pedal board")).unwrap();
            rig.enter(&title);
        }
        assert!(button(&rig).is_none(), "In has no version");
        let node = slot(&rig).board().nodes[0].id;
        let nodes = rig.app.fx_window(fx).unwrap().params.board.unwrap().nodes;
        rig.click(nodes.iter().find(|b| b.id == node).unwrap().rect.center(), NONE);
        rig.quiet_frame();
        let button = button(&rig).expect("the node has one");
        assert_eq!(rig.texts_in(button), ["v2"]);
        rig.click(button.center(), NONE);
        let list = rig.app.version_list_layout().expect("the list is open");
        assert!(list.rect.top() >= button.bottom() || list.rect.bottom() <= button.top());
        rig.click(list.lines[1].1.center(), NONE);
        let now = |rig: &Rig| slot(rig).board().nodes[0].kind.version();
        assert_eq!(now(&rig), Some(1));
        let window = rig.app.fx_window(fx).unwrap().rect;
        rig.look_at("node", window.union(list.rect).expand(4.0));
        if own {
            assert!(window.contains_rect(list.rect), "{:?} in {window:?}", list.rect);
            // Keys typed in the board's window are answered by the main one.
            rig.key(Key::ArrowUp, NONE);
            rig.leave();
            rig.quiet_frame();
            assert_eq!(now(&rig), Some(2));
        }
    }
}

#[test]
fn an_items_menu_has_the_stretchings_versions_only_where_there_is_more_than_one() {
    let mut rig = Rig::new("versions-stretch");
    rig.loaded();
    let on = rig.at(0.3, 0, 0.7);
    rig.right_click(on, NONE);
    assert!(!rig.menu_ids().contains(&"item.set_stretch_version"));
    rig.key(Key::Escape, NONE);
    two_versions(true);
    rig.right_click(on, NONE);
    rig.click(rig.menu_row("Stretch"), NONE);
    rig.quiet_frame();
    rig.look("menu");
    rig.click(rig.menu_row("Stretching version 2"), NONE);
    assert_eq!(rig.items(0)[0].stretch_version, 2);
    rig.right_click(on, NONE);
    rig.click(rig.menu_row("Stretch"), NONE);
    rig.quiet_frame();
    rig.click(rig.menu_row("Stretching version 1"), NONE);
    assert_eq!(rig.items(0)[0].stretch_version, 1);
    two_versions(false);
}
