//! Pictures of the window in the states most worth seeing. Each test renders through
//! wgpu, so a frame that cannot be drawn, or text no font has, fails here; the pictures
//! land in `target/tmp/look/<test>/` for anyone who wants to see them. They are also
//! the examples of how to look at the window from a test: see `rig/look.rs`.

mod rig;
use eframe::egui::{Key, Modifiers};
use rig::*;

#[test]
fn the_timeline_draws_its_tracks_and_items() {
    let mut rig = Rig::new("look-timeline");
    rig.look("window");
    rig.look_at("first-item", rig.item_rect(0, 0));
    let header = rig.texts_in(rig.row_rect(0));
    assert!(header.contains(&"look-timeline-one".to_string()), "{header:?}");
    let top: Vec<String> = rig.texts_in(rig.app.layout().ruler).into_iter().take(3).collect();
    assert_eq!(top, ["1", "2", "3"]);
}

#[test]
fn the_palette_draws_over_the_dimmed_window() {
    let mut rig = Rig::new("look-palette");
    rig.key(Key::K, CMD);
    rig.text("tempo");
    rig.look("window");
    assert!(rig.texts().iter().any(|(_, text)| text == "Set tempo"));
}

#[test]
fn take_lanes_draw_their_rows_and_the_comp() {
    let mut rig = Rig::new("look-takes");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, Modifiers::NONE);
    rig.look("window");
    let rows: Vec<String> = rig.texts().into_iter().map(|(_, text)| text).collect();
    // The first lane is the main lane, and its row says so.
    for name in ["Main", "Take 2", "Take 3"] {
        assert!(rows.iter().any(|text| text == name), "{name} is not drawn: {rows:?}");
    }
}

#[test]
fn the_light_theme_draws() {
    let paths = vec![wav("look-light-one.wav")];
    let mut rig = Rig::open_with_files("look-light", paths, None, Some("theme = \"light\"\n"));
    rig.look("window");
}
