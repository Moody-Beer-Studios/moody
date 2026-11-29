//! Moving about by keys, as REAPER's hands expect (the design page's `reaper-missing`): the
//! ends of the song, the grid and the screen's points, item edges, the range's ends and
//! its length, and tracks added to the selection.

use super::*;

#[test]
fn home_and_end_go_to_the_start_and_past_the_last_item() {
    let mut rig = Rig::new("moving-ends");
    rig.key(Key::End, NONE);
    assert_eq!(rig.cursor(), 4.0, "the end of the last item");
    rig.key(Key::Home, NONE);
    assert_eq!(rig.cursor(), 0.0);
}

#[test]
fn arrows_step_by_the_grid_alt_by_a_point_and_shift_draws_the_range() {
    let mut rig = Rig::new("moving-arrows");
    rig.key(Key::ArrowRight, NONE);
    let one = rig.cursor();
    assert!(one > 0.0);
    rig.key(Key::ArrowRight, NONE);
    let two = rig.cursor();
    assert!((two - 2.0 * one).abs() < 1e-6, "{one} then {two}: one grid line each");
    rig.key(Key::ArrowLeft, NONE);
    assert!((rig.cursor() - one).abs() < 1e-6);
    // A point is far less than a grid step.
    rig.key(Key::ArrowRight, ALT);
    let nudged = rig.cursor() - one;
    assert!(nudged > 0.0 && nudged < one / 4.0, "{nudged}");
    // From off the grid, the first step lands on the next line.
    rig.key(Key::ArrowRight, NONE);
    assert!((rig.cursor() - two).abs() < 1e-6);
    // ⇧ takes the range along from where the playhead stood, and back.
    rig.key(Key::ArrowRight, SHIFT);
    rig.key(Key::ArrowRight, SHIFT);
    let end = rig.cursor();
    assert_eq!(range(&rig), Some((two, end)));
    rig.key(Key::ArrowLeft, SHIFT);
    assert_eq!(range(&rig), Some((two, rig.cursor())));
    assert!(rig.cursor() < end);
}

#[test]
fn alt_comma_and_period_go_to_item_edges_and_the_range_is_set_and_shifted_by_keys() {
    let mut rig = Rig::new("moving-edges");
    // The second item is cut shorter, so the edges are not all one.
    let id = rig.items(1)[0].id;
    let session = rig.app.session_mut();
    session.view_mut().selection.items.clear();
    session.view_mut().selection.tracks.clear();
    session.view_mut().selection.items = [id].into();
    session.run("item.trim_by", serde_json::json!({ "end": -1.5 })).unwrap();
    rig.app.session_mut().view_mut().selection.items.clear();
    let period = Key::Period;
    rig.key(period, ALT);
    assert_eq!(rig.cursor(), 2.5, "the nearest edge of any item");
    rig.key(period, ALT);
    assert_eq!(rig.cursor(), 4.0);
    rig.key(Key::Comma, ALT);
    assert_eq!(rig.cursor(), 2.5);

    // ⌥I and ⌥O: the range's ends at the playhead.
    rig.key(Key::Home, NONE);
    rig.key(Key::I, ALT);
    let (start, bar_end) = range(&rig).expect("a range of a bar from here");
    assert_eq!(start, 0.0);
    assert!(bar_end > 0.0);
    rig.key(period, ALT);
    rig.key(Key::O, ALT);
    assert_eq!(range(&rig), Some((0.0, 2.5)));
    // ⇧. moves it on by its own length, ⇧, back; at the start it stays.
    rig.key(period, SHIFT);
    assert_eq!(range(&rig), Some((2.5, 5.0)));
    rig.key(Key::Comma, SHIFT);
    rig.key(Key::Comma, SHIFT);
    assert_eq!(range(&rig), Some((0.0, 2.5)));
}

#[test]
fn alt_shift_down_adds_the_next_track_to_the_selection() {
    let mut rig = Rig::new("moving-tracks");
    rig.click(rig.header(0, 0.5), NONE);
    assert_eq!(rig.selected_tracks(), 1);
    rig.key(Key::ArrowDown, Modifiers { shift: true, ..ALT });
    assert_eq!(rig.selected_tracks(), 2);
    rig.key(Key::ArrowDown, ALT);
    assert_eq!(rig.selected_tracks(), 1, "plain ⌥↓ still selects one");
}

#[test]
fn the_quote_key_brings_the_playhead_into_sight() {
    let mut rig = Rig::new("moving-reveal");
    rig.key(Key::End, NONE);
    let at = rig.app.layout().lanes;
    // Zoomed in far, the playhead at the end is out of sight until asked for.
    for _ in 0..12 {
        rig.key(Key::Equals, CMD);
    }
    rig.key(Key::Home, NONE);
    rig.app.session_mut().view_mut().cursor = 4.0;
    rig.wait(0.1);
    let x = rig.at(4.0, 0, 0.5).x;
    assert!(!(at.left()..at.right()).contains(&x), "out of sight first: {x}");
    rig.key(Key::Quote, NONE);
    let x = rig.at(4.0, 0, 0.5).x;
    assert!((at.left()..at.right()).contains(&x), "in sight: {x}");
}
