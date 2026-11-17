//! Lanes and takes: recording over items, choosing with the Draw tool's swipe and click,
//! and working the items in lane rows as any item.

use super::*;

/// The window after a recording from 1 to 3 s over the first track's item: the item is cut
/// there and muted under the recording, which is on a second lane, and the lanes show.
fn punched(test: &str) -> Rig {
    let mut rig = Rig::new(test);
    rig.record(0, 1.0, 3.0);
    assert_eq!(rig.shape(0), [vec![(0.0, 1.0, true), (1.0, 3.0, false), (3.0, 4.0, true)], vec![(1.0, 3.0, true)]]);
    rig.wait(1.0);
    rig
}

#[test]
fn a_recording_over_an_item_lands_on_a_second_lane_and_shows_the_lanes_which_t_hides() {
    let mut rig = Rig::new("takes-record");
    let l = rig.app.layout();
    assert_eq!(l.rows_height, 2.0 * l.track_h, "one lane, no lane rows");
    rig.record(0, 1.0, 3.0);
    let names: Vec<String> = rig.tracks()[0].lanes.iter().map(|l| l.name.clone()).collect();
    assert_eq!(names, ["Take 1", "Take 2"]);
    assert_eq!(rig.heard(0), [(0.0, 1.0, 0), (1.0, 3.0, 1), (3.0, 4.0, 0)]);
    let track = rig.tracks()[0].id;
    assert!(rig.app.session().view().takes_shown.contains(&track), "a second lane shows the lanes");
    // Shown, the first track has grown by a row for each lane and an empty one, and the
    // second moved down.
    let l = rig.app.layout();
    assert_eq!(l.rows_height, 2.0 * l.track_h + 3.0 * l.sub_h, "the two lanes and one empty row");
    rig.click(rig.on_lane(2.0, 3, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items.iter().next(), Some(&rig.items(1)[0].id));
    // Hidden, the track keeps its height: the item of the second track is where it was.
    rig.key(Key::T, NONE);
    assert!(rig.app.session().view().takes_shown.is_empty());
    assert_eq!(rig.app.layout().rows_height, 2.0 * rig.app.layout().track_h);
    rig.wait(1.0);
    rig.click(rig.at(2.0, 1, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items.iter().next(), Some(&rig.items(1)[0].id));
    // The control in the header shows one track's lanes.
    rig.click(rig.head(0).takes.unwrap().center(), NONE);
    assert!(rig.app.session().view().takes_shown.contains(&track));
    // A recording beside what is there adds no lane.
    rig.record(1, 5.0, 6.0);
    assert_eq!(rig.tracks()[1].lanes.len(), 1);
}

#[test]
fn a_swipe_with_the_draw_tool_makes_the_lane_play_over_the_stretch_as_one_undo_step() {
    let mut rig = punched("takes-swipe");
    let before = rig.shape(0);
    // The first lane again in the middle of the take, snapped to the eighth-note grid.
    rig.swipe(rig.on_lane(1.6, 0, 0.5), rig.on_lane(2.4, 0, 0.5));
    assert_eq!(rig.heard(0), [(0.0, 1.0, 0), (1.0, 1.5, 1), (1.5, 2.5, 0), (2.5, 3.0, 1), (3.0, 4.0, 0)]);
    assert_eq!(rig.shape(0)[1], [(1.0, 1.5, true), (1.5, 2.5, false), (2.5, 3.0, true)], "every lane is cut at its ends");
    assert_eq!(rig.app.session().undo_title(), Some("Play lane over a stretch"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.shape(0), before);
    assert_eq!(rig.app.session().undo_title(), Some("Record"), "the swipe was a single step");
    // A swipe on the take reaches no further than its audio: it begins at 1 s.
    rig.swipe(rig.on_lane(0.5, 1, 0.5), rig.on_lane(1.5, 1, 0.5));
    assert_eq!(rig.shape(0), before);
    // And one across empty space chooses nothing and is no undo step.
    let revision = rig.app.session().revision();
    rig.swipe(rig.on_lane(5.0, 1, 0.5), rig.on_lane(6.0, 1, 0.5));
    assert_eq!((rig.shape(0), rig.app.session().revision()), (before, revision));
}

#[test]
fn a_swipe_there_and_back_leaves_the_lanes_as_they_were() {
    let mut rig = punched("takes-swipe-back");
    let before = rig.shape(0);
    rig.swipe(rig.on_lane(1.6, 0, 0.5), rig.on_lane(2.4, 0, 0.5));
    rig.swipe(rig.on_lane(1.6, 1, 0.5), rig.on_lane(2.4, 1, 0.5));
    assert_eq!(rig.shape(0), before, "the cuts that say nothing healed");
}

#[test]
fn a_click_with_the_draw_tool_on_a_piece_makes_it_play_and_beside_one_places_the_playhead() {
    let mut rig = punched("takes-click");
    rig.key(Key::Num7, NONE);
    rig.click(rig.on_lane(2.0, 0, 0.5), NONE);
    assert_eq!(rig.heard(0), [(0.0, 1.0, 0), (1.0, 3.0, 0), (3.0, 4.0, 0)]);
    assert_eq!(rig.shape(0)[1], [(1.0, 3.0, false)], "what played there is muted");
    assert_eq!(rig.app.session().undo_title(), Some("Play this take"));
    // Again on the piece, which plays now: it is glued to the pieces beside it.
    rig.wait(1.0);
    rig.click(rig.on_lane(2.0, 0, 0.5), NONE);
    assert_eq!(rig.shape(0)[0], [(0.0, 4.0, true)]);
    rig.wait(1.0);
    rig.click(rig.on_lane(6.0, 1, 0.5), CMD);
    assert!((rig.cursor() - 6.0).abs() < 1e-3, "{}", rig.cursor());
    rig.key(Key::Num1, NONE);
}

#[test]
fn double_clicking_a_lane_name_renames_it_and_its_button_hears_it_alone() {
    let mut rig = punched("takes-rename");
    let name = rig.in_take_head(1, "Take 2");
    rig.click(name, NONE);
    rig.click(name, NONE);
    assert_eq!(rig.app.renaming(), Some("Take 2"));
    rig.key(Key::Backspace, CMD);
    rig.text("Best");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.tracks()[0].lanes[1].name, "Best");
    assert_eq!(rig.app.session().undo_title(), Some("Rename lane"));
    // The first lane is a lane like any other: it has a name of its own to edit.
    let first = rig.in_take_head(0, "Take 1");
    rig.wait(1.0);
    rig.click(first, NONE);
    rig.click(first, NONE);
    assert_eq!(rig.app.renaming(), Some("Take 1"));
    rig.key(Key::Escape, NONE);
    // The button at the right of the row's header hears the lane alone.
    rig.click(rig.in_take_head(1, "S"), NONE);
    assert_eq!(rig.app.session().view().audition, Some(rig.tracks()[0].lanes[1].id));
    rig.click(rig.in_take_head(1, "S"), NONE);
    assert_eq!(rig.app.session().view().audition, None);
    let texts = rig.texts_in(rig.take_head(1));
    assert!(!texts.contains(&"M".to_string()), "a lane has no mute of its own: {texts:?}");
}

#[test]
fn the_edges_of_items_in_lane_rows_trim_them_in_both_directions_as_one_step() {
    let mut rig = punched("takes-trim");
    let (first, take) = (rig.shape(0)[0].clone(), rig.lane_item(1));
    // Left edge outwards, into the pre-roll behind it: the audio stays where it is.
    rig.drag(rig.edge(1.0, false, 1), rig.edge(0.5, false, 1), NONE);
    let trimmed = rig.lane_item(1);
    assert_eq!((trimmed.start, trimmed.len, trimmed.offset().unwrap()), (0.5, 2.5, 0.5));
    assert_eq!(rig.app.session().undo_title(), Some("Trim items"));
    assert_eq!(rig.shape(0)[0], first, "a trim is the item's own: the other lane is as it was");
    // The two play together now from 0.5 to 1 s: a crossfade over the overlap.
    let heard = rig.tracks()[0].played(None);
    assert!((heard[0].item.fade_out.len - 0.5).abs() < 1e-9 && (heard[1].item.fade_in.len - 0.5).abs() < 1e-9);
    // Right edge outwards, then in.
    rig.drag(rig.edge(3.0, true, 1), rig.edge(4.0, true, 1), NONE);
    assert_eq!(rig.lane_item(1).end(), 4.0);
    rig.drag(rig.edge(4.0, true, 1), rig.edge(2.0, true, 1), NONE);
    assert_eq!((rig.lane_item(1).start, rig.lane_item(1).end()), (0.5, 2.0));
    // No further than the source reaches (10 s from the start of the file), nor before it.
    rig.drag(rig.edge(0.5, false, 1), rig.edge(0.0, false, 1), NONE);
    assert_eq!(rig.lane_item(1).start, 0.0);
    rig.drag(rig.edge(0.0, false, 1), rig.on_lane(0.0, 1, 0.5) + vec2(-1.0, 0.0), NONE);
    rig.drag(rig.edge(2.0, true, 1), rig.edge(20.0, true, 1), NONE);
    assert_eq!(rig.lane_item(1).end(), 10.0);
    // One undo step each; the first brings the item back as it was recorded.
    for _ in 0..5 {
        rig.key(Key::Z, CMD);
    }
    assert_eq!(rig.lane_item(1), take);
    assert_eq!(rig.app.session().undo_title(), Some("Record"));
    // A muted piece trims the same way, in its own row.
    rig.drag(rig.edge(3.0, true, 0), rig.edge(2.5, true, 0), NONE);
    assert_eq!(rig.shape(0)[0][1], (1.0, 2.5, false));
}

#[test]
fn items_in_lane_rows_have_fade_and_gain_handles() {
    let mut rig = punched("takes-handles");
    let take = rig.lane_item(1);
    let pps = rig.app.layout().pps as f32;
    let title = rig.app.session().undo_title().map(str::to_string);
    // The fade-in handle, in the top left corner of the item.
    let corner = rig.on_lane(1.0, 1, 0.0) + vec2(3.0, 5.0);
    rig.drag(corner, corner + vec2(30.0, 0.0), NONE);
    assert!((rig.lane_item(1).fade_in.len - (30.0 / pps) as f64).abs() < 1e-3, "{:?}", rig.lane_item(1).fade_in);
    assert_eq!(rig.app.session().undo_title(), Some("Set fade in"));
    rig.key(Key::Z, CMD);
    assert_eq!((rig.lane_item(1), rig.app.session().undo_title().map(str::to_string)), (take.clone(), title.clone()));
    // The fade-out handle too.
    let corner = rig.on_lane(3.0, 1, 0.0) + vec2(-3.0, 5.0);
    rig.drag(corner, corner - vec2(30.0, 0.0), NONE);
    assert!(rig.lane_item(1).fade_out.len > 0.1);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.lane_item(1), take);
    // The gain handle: up is louder, a tenth of a decibel a point. The level is the piece's.
    let top = rig.on_lane(2.0, 1, 0.0) + vec2(0.0, 5.0);
    rig.drag(top, top - vec2(0.0, 30.0), NONE);
    assert!((rig.lane_item(1).gain_db - take.gain_db - 3.0).abs() < 1e-6, "{}", rig.lane_item(1).gain_db);
    assert_eq!(rig.app.session().undo_title(), Some("Set item gain"));
    rig.key(Key::Z, CMD);
    assert_eq!((rig.lane_item(1), rig.app.session().undo_title().map(str::to_string)), (take, title));
}

#[test]
fn a_click_selects_the_take_in_its_lane_row_and_the_piece_that_plays_in_the_tracks_row() {
    let mut rig = punched("takes-select");
    let take = rig.lane_item(1);
    rig.click(rig.at(8.0, 0, 0.5), NONE);
    assert_eq!(rig.selected(), 0);
    rig.wait(1.0);
    rig.click(rig.on_lane(2.0, 1, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items, [take.id].into());
    assert_eq!(rig.lane_item(1), take, "a click moves nothing");
    // The muted piece under it, in its own row.
    let under = rig.tracks()[0].lanes[0].items[1].id;
    rig.wait(1.0);
    rig.click(rig.on_lane(2.0, 0, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items, [under].into());
    // The track's own row shows what plays: a click there takes the piece that plays.
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items, [take.id].into());
    let first = rig.tracks()[0].lanes[0].items[0].id;
    rig.wait(1.0);
    rig.click(rig.at(0.5, 0, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items, [first].into());
    // `M` mutes it: nothing comes up to fill the gap. Again, and it plays where it lies.
    rig.wait(1.0);
    rig.click(rig.on_lane(2.0, 0, 0.6), NONE);
    rig.key(Key::M, NONE);
    assert_eq!(rig.heard(0), [(0.0, 1.0, 0), (1.0, 3.0, 0), (3.0, 4.0, 0)], "the muted piece is unmuted and plays");
    assert!(rig.lane_item(1).mute, "and the take it lay under does not");
}

#[test]
fn cmd_click_toggles_a_take_in_the_selection_and_a_cmd_drag_moves_it_off_the_grid() {
    let mut rig = punched("cmd-click-take");
    let take = rig.lane_item(1).id;
    // A recording leaves its take selected.
    rig.click(rig.at(8.0, 0, 0.5), NONE);
    assert_eq!(rig.selected(), 0);
    rig.click(rig.on_lane(2.0, 1, 0.6), CMD);
    assert_eq!(rig.app.session().view().selection.items, [take].into());
    rig.wait(1.0);
    rig.click(rig.on_lane(2.0, 1, 0.6), CMD);
    assert!(rig.app.session().view().selection.items.is_empty());
    // A ⌘ drag of a take moves it, off the grid, and leaves it selected.
    let pps = rig.app.layout().pps;
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 1, 0.6), rig.on_lane(2.0, 1, 0.6) + vec2(30.0, 0.0), CMD);
    assert!((rig.lane_item(1).start - (1.0 + 30.0 / pps)).abs() < 1e-9);
    assert_eq!(rig.app.session().view().selection.items, [take].into());
}

#[test]
fn the_band_touches_what_plays_in_the_top_row_and_the_items_of_the_lane_rows_it_crosses() {
    let mut rig = punched("rubber-band-takes");
    let take = rig.lane_item(1).id;
    let pieces: Vec<ItemId> = rig.tracks()[0].lanes[0].items.iter().map(|i| i.id).collect();
    let (first, under, last) = (pieces[0], pieces[1], pieces[2]);
    // Across the top row only, from empty space back to 0.5 s: the pieces that play there.
    rig.drag(rig.at(8.0, 0, 0.2), rig.at(0.5, 0, 0.8), NONE);
    assert_eq!(rig.app.session().view().selection.items, [first, take, last].into());
    // Only the first lane's row, back to 1.5 s: the muted piece too, and not the take.
    rig.wait(1.0);
    rig.drag(rig.on_lane(8.0, 0, 0.2), rig.on_lane(1.5, 0, 0.8), NONE);
    assert_eq!(rig.app.session().view().selection.items, [under, last].into());
}

#[test]
fn a_drag_in_a_lane_row_moves_the_item_to_another_lane_and_a_lane_left_empty_goes() {
    let mut rig = punched("takes-move-item");
    let (take, start) = (rig.lane_item(1), rig.app.session().project().clone());
    // A muted piece dragged to the empty row gets a lane of its own; nothing is heard differently.
    let heard = rig.heard(0);
    rig.drag(rig.on_lane(2.0, 0, 0.6), rig.on_lane(2.0, 2, 0.6) + vec2(5.0, 0.0), NONE);
    assert_eq!(rig.shape(0), [vec![(0.0, 1.0, true), (3.0, 4.0, true)], vec![(1.0, 3.0, true)], vec![(1.0, 3.0, false)]]);
    assert_eq!(rig.heard(0).iter().map(|h| (h.0, h.1)).collect::<Vec<_>>(), heard.iter().map(|h| (h.0, h.1)).collect::<Vec<_>>());
    assert_eq!(rig.app.session().undo_title(), Some("Move item to lane"));
    // The take straight up to the first lane, a little sideways: it stays in time, and the
    // lane it left empty goes.
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 1, 0.6), rig.on_lane(2.0, 0, 0.6) + vec2(5.0, 0.0), NONE);
    assert_eq!(rig.shape(0), [vec![(0.0, 1.0, true), (1.0, 3.0, true), (3.0, 4.0, true)], vec![(1.0, 3.0, false)]]);
    assert_eq!(rig.app.session().view().selection.items, [take.id].into());
    rig.key(Key::Z, CMD);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &start, "one undo step each");
    // Onto the first lane and a second later, snapped: it plays where it lands, and what
    // played there is cut and muted.
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 1, 0.6), rig.on_lane(3.05, 0, 0.6), NONE);
    assert!(rig.tracks()[0].lanes[0].items.iter().any(|i| i.id == take.id && i.start == 2.0));
    assert_eq!(rig.heard(0), [(0.0, 1.0, 0), (2.0, 4.0, 0)]);
    assert_eq!(rig.tracks()[0].lanes.len(), 1);
}

#[test]
fn dropping_a_take_on_the_empty_row_makes_a_new_lane_for_it_in_one_undo_step() {
    let mut rig = punched("takes-drop-new-lane");
    let (take, before) = (rig.lane_item(1), rig.app.session().project().clone());
    rig.drag(rig.on_lane(2.0, 1, 0.6), rig.on_lane(2.0, 2, 0.6), NONE);
    let t = rig.tracks()[0];
    assert_eq!(t.lanes.len(), 2, "one lane is added, and the one left empty goes");
    assert_ne!(t.lanes[1].id, before.all_tracks()[0].lanes[1].id);
    assert_eq!(t.lanes[1].items.iter().map(|i| (i.id, i.start)).collect::<Vec<_>>(), [(take.id, take.start)]);
    assert_eq!(rig.heard(0), [(0.0, 1.0, 0), (1.0, 3.0, 1), (3.0, 4.0, 0)], "heard as before");
    // The row under the new lane is empty again, ready for the next.
    assert_eq!(rig.app.layout().rows_height, 2.0 * rig.app.layout().track_h + 3.0 * rig.app.layout().sub_h);
    assert_eq!(rig.app.session().undo_title(), Some("Move item to lane"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &before);
    // A swipe with the Draw tool on the empty row changes nothing.
    rig.swipe(rig.on_lane(1.2, 2, 0.5), rig.on_lane(2.8, 2, 0.5));
    assert_eq!(rig.app.session().project(), &before);
}

#[test]
fn the_split_and_glue_tools_cut_a_take_in_its_lane_row_and_join_it_again() {
    let mut rig = punched("take-split-glue");
    let lane = |rig: &Rig| rig.tracks()[0].lanes[1].items.len();
    rig.key(Key::Num3, NONE);
    rig.click(rig.on_lane(2.0, 1, 0.6), NONE);
    assert_eq!(lane(&rig), 2, "split in the lane row");
    rig.key(Key::Num4, NONE);
    rig.wait(1.0);
    rig.click(rig.on_lane(1.5, 1, 0.6), NONE);
    assert_eq!(lane(&rig), 1, "glued in the lane row");
    // In the track's own row the tools work on the piece that plays there.
    rig.key(Key::Num3, NONE);
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.5), NONE);
    assert_eq!(lane(&rig), 2, "split in the top row");
    assert_eq!(rig.tracks()[0].lanes[0].items.len(), 3, "the muted piece under it is not cut");
    rig.key(Key::Num4, NONE);
    rig.wait(1.0);
    rig.click(rig.at(1.5, 0, 0.5), NONE);
    assert_eq!(lane(&rig), 1, "glued in the top row");
    rig.key(Key::Num1, NONE);
}

#[test]
fn an_alt_drag_of_a_take_copies_it_to_another_lane_or_a_new_one() {
    let mut rig = punched("take-copy");
    let (take, start) = (rig.lane_item(1), rig.app.session().project().clone());
    // On the empty row under the last lane: a lane of its own, the original stays where it
    // is, muted under its copy, which plays.
    rig.drag(rig.on_lane(2.0, 1, 0.6), rig.on_lane(2.0, 2, 0.6) + vec2(5.0, 0.0), ALT);
    let t = rig.tracks()[0];
    assert_eq!(t.lanes.len(), 3);
    assert_eq!(t.lanes[1].items, [Item { mute: true, ..take.clone() }]);
    let copy = t.lanes[2].items[0].clone();
    assert_eq!((copy.start, copy.len, copy.mute), (take.start, take.len, false));
    assert_eq!(rig.app.session().view().selection.items, [copy.id].into(), "the copy is selected");
    assert_eq!(rig.app.session().undo_title(), Some("Copy item to lane"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &start, "one undo step");
    // Without ⌥ the same drag moves it.
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 1, 0.6), rig.on_lane(2.0, 2, 0.6) + vec2(5.0, 0.0), NONE);
    assert_eq!(rig.app.session().undo_title(), Some("Move item to lane"));
}

#[test]
fn a_take_dragged_to_another_tracks_lanes_or_own_row_moves_there_and_plays() {
    let mut rig = two_with_takes("take-to-track");
    let (take, start) = (rig.lane_item(1), rig.app.session().project().clone());
    let theirs = rig.tracks()[1].lanes[1].items.len();
    // Onto the second lane of the second track.
    let to = in_lane_of(&rig, 2.0, 1, 1, 0.6) + vec2(5.0, 0.0);
    rig.drag(rig.on_lane(2.0, 1, 0.6), to, NONE);
    let t = rig.tracks();
    assert_eq!(t[0].lanes.len(), 1, "the lane it left empty goes");
    assert_eq!(t[1].lanes[1].items.len(), theirs + 1);
    assert!(t[1].lanes[1].items.iter().any(|i| i.id == take.id && i.start == take.start && !i.mute));
    assert_eq!(rig.app.session().undo_title(), Some("Move item to lane"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &start);

    // Onto the empty row under the lanes of the second track: a lane of its own there.
    rig.wait(1.0);
    let rows = rig.tracks()[1].lanes.len();
    rig.drag(rig.on_lane(2.0, 1, 0.6), in_lane_of(&rig, 2.0, 1, rows, 0.5) + vec2(5.0, 0.0), NONE);
    assert_eq!(rig.tracks()[1].lanes.len(), rows + 1);
    assert_eq!(rig.tracks()[1].lanes[rows].items[0].id, take.id);
    rig.key(Key::Z, CMD);

    // Onto the second track's own row: its first lane.
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 1, 0.6), rig.at(2.0, 1, 0.5) + vec2(5.0, 0.0), NONE);
    let t = rig.tracks();
    assert!(t[1].lanes[0].items.iter().any(|i| i.id == take.id));
    assert_eq!(t[0].lanes.len(), 1);
}
