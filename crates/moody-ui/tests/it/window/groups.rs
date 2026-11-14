//! Edit groups (D-7): what a gesture on one track of a group does to the others.

use super::*;

/// Kick, Snare and OH, each with an item from 0 to 4 s, grouped with `⌘G` on their
/// headers.
fn kit(test: &str) -> Rig {
    let mut rig = Rig::with_tracks(test, &["kick", "snare", "oh"]);
    rig.click(rig.header(0, 0.5), NONE);
    rig.click(rig.header(2, 0.5), SHIFT);
    rig.key(Key::G, CMD);
    rig
}

fn starts(rig: &Rig) -> Vec<f64> {
    (0..3).map(|row| rig.items(row)[0].start).collect()
}

fn group_ids(rig: &Rig) -> Vec<TrackId> {
    rig.app.session().project().compositions[0].props.groups.iter().flat_map(|g| g.tracks.clone()).collect()
}

#[test]
fn command_g_groups_the_selected_tracks_and_a_click_on_one_item_selects_those_beside_it() {
    let mut rig = kit("groups-click");
    assert_eq!(group_ids(&rig), rig.track_ids());
    assert_eq!(rig.app.session().undo_title(), Some("Group or ungroup tracks for editing"));
    rig.click(rig.at(2.0, 1, 0.6), NONE);
    assert_eq!(rig.selected_items().len(), 1, "the item clicked");
    assert_eq!(rig.app.session().group_selection().items.len(), 3, "and the two beside it, shown selected");
    // Again on the same tracks: they are no longer a group.
    rig.click(rig.header(0, 0.5), NONE);
    rig.click(rig.header(2, 0.5), SHIFT);
    rig.key(Key::G, CMD);
    assert!(group_ids(&rig).is_empty());
}

#[test]
fn dragging_one_item_of_a_group_moves_all_of_them_as_one_step() {
    let mut rig = kit("groups-drag");
    let pps = rig.app.layout().pps as f32;
    let from = rig.at(2.0, 1, 0.6);
    rig.drag(from, from + vec2(pps, 0.0), NONE);
    assert_eq!(starts(&rig), [1.0, 1.0, 1.0]);
    assert_eq!(rig.app.session().undo_title(), Some("Move items"));
    rig.key(Key::Z, CMD);
    assert_eq!(starts(&rig), [0.0, 0.0, 0.0]);
    // Dragged down a row, it stays on its tracks and moves in time only.
    let from = rig.at(2.0, 0, 0.6);
    rig.drag(from, rig.at(2.5, 1, 0.6), CMD);
    assert_eq!(starts(&rig), [0.5, 0.5, 0.5]);
    assert!(rig.shows("an edit group moves in time only, on its own tracks: suspend edit groups (⇧⌘G) to edit one track alone"));
}

#[test]
fn trimming_and_fading_one_item_of_a_group_does_the_same_to_all() {
    let mut rig = kit("groups-trim");
    let pps = rig.app.layout().pps as f32;
    let edge = rig.at(4.0, 2, 0.6) - vec2(3.0, 0.0);
    rig.drag(edge, edge - vec2(pps, 0.0), CMD);
    for row in 0..3 {
        assert!((rig.items(row)[0].len - 3.0).abs() < 1e-9);
    }
    let corner = rig.at(0.0, 0, 0.0) + vec2(5.0, 6.0);
    rig.drag(corner, corner + vec2(pps * 0.25, 0.0), CMD);
    for row in 0..3 {
        assert!((rig.items(row)[0].fade_in.len - 0.25).abs() < 1e-6);
    }
}

#[test]
fn the_split_tool_on_one_track_of_a_group_cuts_all_of_them_at_the_same_place() {
    let mut rig = kit("groups-split");
    rig.key(Key::Num3, NONE);
    rig.click(rig.at(1.5, 2, 0.6), NONE);
    for row in 0..3 {
        let pieces: Vec<(f64, f64)> = rig.items(row).iter().map(|i| (i.start, i.len)).collect();
        assert_eq!(pieces, [(0.0, 1.5), (1.5, 2.5)]);
    }
    assert_eq!(rig.app.session().undo_title(), Some("Split items at time"));
}

#[test]
fn a_swipe_on_one_tracks_take_comps_every_track_of_the_group() {
    let mut rig = kit("groups-swipe");
    // Recorded over again from 1 to 3 s on all three at once.
    let takes = rig.track_ids().into_iter().map(|track| moody_core::Recorded {
        track,
        source: moody_model::Source {
            id: moody_model::SourceId::new(),
            path: format!("take-{track}.wav"),
            hash: track.to_string(),
            rate: 48_000,
            channels: 1,
            frames: 48_000 * 10,
        },
        file_start: 0.0,
        from: 1.0,
        until: 3.0,
    });
    moody_core::add_recordings(rig.app.session_mut(), takes.collect()).unwrap();
    rig.frame(vec![], NONE);
    rig.key(Key::T, NONE);
    // Back to the first take in the middle of the recording, on Kick's lane row.
    rig.swipe(rig.on_lane(1.6, 1, 0.5), rig.on_lane(2.4, 1, 0.5));
    for row in 0..3 {
        assert_eq!(rig.comp(row), [(0.0, 1.0, 1), (1.0, 1.5, 2), (1.5, 2.5, 1), (2.5, 3.0, 2), (3.0, 4.0, 1)], "row {row}");
    }
    assert_eq!(rig.app.session().undo_title(), Some("Comp range to take"));
}

#[test]
fn suspended_a_group_lets_one_item_be_dragged_alone_and_says_so() {
    let mut rig = kit("groups-suspended");
    rig.key(Key::G, Modifiers { shift: true, ..CMD });
    assert!(rig.app.session().view().groups_suspended);
    assert!(rig.shows("edit groups suspended (⇧⌘G)"));
    let pps = rig.app.layout().pps as f32;
    let from = rig.at(2.0, 1, 0.6);
    rig.drag(from, from + vec2(pps, 0.0), NONE);
    assert_eq!(starts(&rig), [0.0, 1.0, 0.0]);
    rig.key(Key::G, Modifiers { shift: true, ..CMD });
    assert!(!rig.shows("edit groups suspended (⇧⌘G)"));
    // Back at work, a move of Kick is refused: Snare no longer lines up with it.
    let from = rig.at(2.0, 0, 0.6);
    rig.drag(from, from + vec2(pps, 0.0), NONE);
    assert_eq!(starts(&rig), [0.0, 1.0, 0.0]);
    assert!(rig.texts().iter().any(|(_, t)| {
        t.starts_with("“groups-suspended-snare” has an item here that does not line up with the one on “groups-suspended-kick”")
    }));
}
