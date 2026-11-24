//! The Properties window (the design page's `info`): what the selected item is made of.

use super::*;

#[test]
fn cmd_i_shows_what_the_selected_item_is_made_of_follows_the_selection_and_closes_again() {
    let mut rig = Rig::with_tracks("properties", &["bass", "keys"]);
    rig.click(rig.at(1.0, 0, 0.5), NONE);
    assert!(rig.app.properties_rect().is_none());
    rig.key(Key::I, CMD);
    let said = |rig: &Rig| rig.texts_in(rig.app.properties_rect().expect("the window is not shown"));
    let item = rig.items(0)[0].clone();
    let has = |rig: &Rig, text: &str| said(rig).iter().any(|t| t == text);
    assert!(has(&rig, "properties-bass") && has(&rig, "properties-bass.wav"), "{:?}", said(&rig));
    assert!(has(&rig, "1.1 · 0:00.000"), "its start, in bars and in time: {:?}", said(&rig));
    assert!(said(&rig).iter().any(|t| t.ends_with(&format!("· 0:{:06.3}", item.len))), "its length: {:?}", said(&rig));
    rig.look_at("one", rig.app.properties_rect().unwrap().expand(8.0));

    // It follows the selection, and says how many when there are several.
    rig.click(rig.at(1.0, 1, 0.5), NONE);
    assert!(has(&rig, "properties-keys.wav") && !has(&rig, "properties-bass.wav"), "{:?}", said(&rig));
    rig.click(rig.at(1.0, 0, 0.5), SHIFT);
    assert!(has(&rig, "2 items") && has(&rig, "2 files"), "{:?}", said(&rig));
    rig.key(Key::Escape, NONE);
    rig.click(rig.empty_lanes(), NONE);
    assert!(has(&rig, "No item is selected.") && !has(&rig, "Item"), "{:?}", said(&rig));
    assert_eq!(rig.undo_title(), Some("Import audio".into()), "looking is no edit");

    rig.key(Key::I, CMD);
    assert!(rig.app.properties_rect().is_none());
}

#[test]
fn properties_in_an_items_menu_shows_the_window_on_that_item_and_leaves_it_open() {
    let mut rig = Rig::with_tracks("properties-menu", &["bass", "keys"]);
    rig.right_click(rig.at(1.0, 1, 0.5), NONE);
    rig.choose("Properties…");
    rig.frame(vec![], NONE);
    let said = rig.texts_in(rig.app.properties_rect().expect("the window is not shown"));
    assert!(said.contains(&"properties-menu-keys.wav".to_string()), "{said:?}");
    rig.right_click(rig.at(1.0, 0, 0.5), NONE);
    rig.choose("Properties…");
    rig.frame(vec![], NONE);
    let said = rig.texts_in(rig.app.properties_rect().expect("the menu's line does not close it"));
    assert!(said.contains(&"properties-menu-bass.wav".to_string()), "{said:?}");
}
