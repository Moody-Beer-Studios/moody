//! Take lanes and comps: recording over items, swiping, comp boundaries and moving takes.

use super::*;

#[test]
fn a_recording_over_an_item_becomes_a_take_lane_that_t_shows() {
    let mut rig = Rig::new("takes-record");
    let before = rig.written();
    rig.record(0, 1.0, 3.0);
    // What was recorded over is the first take, played around the new one.
    let names: Vec<String> = rig.tracks()[0].lanes.iter().map(|l| l.name.clone()).collect();
    assert_eq!(names, ["Take 1", "Take 2", "Take 3"]);
    assert!(rig.tracks()[0].lanes[0].items.is_empty());
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
    let after = rig.written();
    assert!(before.iter().all(|item| after.contains(item)) && after.len() == 3, "the items recorded over are as they were");
    // Hidden, the track keeps its height: the item of the second track is where it was.
    rig.click(rig.at(2.0, 1, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items.iter().next(), Some(&rig.items(1)[0].id));

    rig.key(Key::T, NONE);
    let track = rig.tracks()[0].id;
    assert!(rig.app.session().view().takes_shown.contains(&track));
    // Shown, the first track has grown by a row for each lane and an empty one, and the
    // second moved down.
    rig.click(rig.on_lane(2.0, 4, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items.iter().next(), Some(&rig.items(1)[0].id));
    rig.key(Key::T, NONE);
    assert!(rig.app.session().view().takes_shown.is_empty());
    // The control in the header shows one track's takes.
    rig.click(rig.head(0).takes.unwrap().center(), NONE);
    assert!(rig.app.session().view().takes_shown.contains(&track));
}

#[test]
fn a_swipe_on_a_lane_row_comps_that_range_as_one_undo_step() {
    let mut rig = Rig::new("takes-swipe");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let items = rig.written();
    // Back to the main lane in the middle of the take, snapped to the eighth-note grid.
    rig.swipe(rig.on_lane(1.6, 0, 0.5), rig.on_lane(2.4, 0, 0.5));
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 1.5, 2), (2.5, 3.0, 2), (3.0, 4.0, 1)]);
    assert_eq!(rig.app.session().undo_title(), Some("Comp range to take"));
    assert_eq!(rig.written(), items, "a swipe changes no item");
    rig.key(Key::Z, CMD);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
    assert_eq!(rig.app.session().undo_title(), Some("Record"), "the swipe was a single step");
    // A swipe on the take reaches no further than its audio: it begins at 1 s.
    rig.swipe(rig.on_lane(0.5, 2, 0.5), rig.on_lane(1.5, 2, 0.5));
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
}

#[test]
fn a_swipe_across_empty_space_in_a_take_row_assigns_nothing_and_is_no_undo_step() {
    let mut rig = Rig::new("takes-swipe-empty");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    rig.swipe(rig.on_lane(1.6, 0, 0.5), rig.on_lane(2.4, 0, 0.5));
    let (comp, revision) = (rig.comp(0), rig.app.session().revision());
    rig.swipe(rig.on_lane(5.0, 1, 0.5), rig.on_lane(6.0, 1, 0.5));
    assert_eq!((rig.comp(0), rig.app.session().revision()), (comp, revision));
    assert_eq!(rig.app.session().undo_title(), Some("Comp range to take"));
}

#[test]
fn dragging_a_comp_boundary_moves_it_and_no_item() {
    let mut rig = Rig::new("takes-boundary");
    rig.record(0, 1.0, 3.0);
    let items = rig.written();
    // The handle is in the track's own row, whether the takes are shown or not.
    rig.drag(rig.at(3.0, 0, 0.5), rig.at(2.5, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.5, 2), (2.5, 4.0, 1)]);
    assert_eq!(rig.written(), items);
    assert_eq!(rig.app.session().undo_title(), Some("Move comp boundary"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
}

#[test]
fn a_comp_boundary_cannot_be_dragged_past_where_the_take_has_audio() {
    let mut rig = Rig::new("takes-boundary-limit");
    rig.record(0, 1.0, 3.0);
    let comp = [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)];
    // The take's item ends at 3 s, though its file goes on: the boundary stops there.
    rig.drag(rig.at(3.0, 0, 0.5), rig.at(3.8, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), comp);
    rig.drag(rig.at(1.0, 0, 0.5), rig.at(0.2, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), comp);
    rig.drag(rig.at(1.0, 0, 0.5), rig.at(1.5, 0, 0.5), NONE);
    rig.drag(rig.at(1.5, 0, 0.5), rig.at(0.2, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), comp, "back out to the edge of the item, no further");
}

#[test]
fn trimming_a_take_in_its_row_takes_the_boundary_handle_in_the_top_row_with_it() {
    let mut rig = Rig::new("takes-trim-boundary");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    rig.drag(rig.edge(3.0, true, 2), rig.edge(2.0, true, 2), NONE);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.0, 2), (3.0, 4.0, 1)]);
    // The handle is where the edge is now: it can be taken there, and not where it was.
    rig.drag(rig.at(2.0, 0, 0.5), rig.at(1.5, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 1.5, 2), (3.0, 4.0, 1)]);
    assert_eq!(rig.app.session().undo_title(), Some("Move comp boundary"));
    rig.key(Key::Z, CMD);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)], "the trim and the comp undo as one");
    // Pulling the left edge out behind the punch takes the start boundary along, into
    // time the first take has given back to the (empty) main lane.
    rig.swipe(rig.on_lane(0.1, 0, 0.5), rig.on_lane(0.9, 0, 0.5));
    assert_eq!(rig.comp(0), [(1.0, 3.0, 2), (3.0, 4.0, 1)]);
    rig.drag(rig.edge(1.0, false, 2), rig.edge(0.5, false, 2), NONE);
    assert_eq!(rig.comp(0), [(0.5, 3.0, 2), (3.0, 4.0, 1)]);
}

#[test]
fn double_clicking_a_take_name_renames_it_and_its_buttons_mute_and_audition_it() {
    let mut rig = Rig::new("takes-rename");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let l = rig.app.layout();
    let name = pos2(rig.head(0).rect.left() + 50.0, rig.on_lane(0.0, 1, 0.5).y);
    rig.click(name, NONE);
    rig.click(name, NONE);
    assert_eq!(rig.app.renaming(), Some("Take 2"));
    rig.key(Key::Backspace, CMD);
    rig.text("Best");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.tracks()[0].lanes[1].name, "Best");
    assert_eq!(rig.app.session().undo_title(), Some("Rename take"));
    // Mute, then audition: the buttons at the right of the row's header.
    let y = rig.on_lane(0.0, 1, 0.5).y;
    rig.click(pos2(l.lanes.left() - 1.0 - 18.0 - 22.0, y), NONE);
    assert!(rig.tracks()[0].lanes[1].mute);
    rig.click(pos2(l.lanes.left() - 1.0 - 18.0, y), NONE);
    assert_eq!(rig.app.session().view().audition, Some(rig.tracks()[0].lanes[1].id));
}

#[test]
fn the_edges_of_items_in_take_rows_trim_them_in_both_directions_as_one_step() {
    let mut rig = Rig::new("takes-trim");
    rig.record_over_main(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let (main, take) = (rig.lane_item(0), rig.lane_item(1));
    let comp = rig.comp(0);
    // Left edge outwards, into the pre-roll behind it: the audio stays where it is.
    rig.drag(rig.edge(1.0, false, 1), rig.edge(0.5, false, 1), NONE);
    let trimmed = rig.lane_item(1);
    assert_eq!((trimmed.start, trimmed.len, trimmed.offset().unwrap()), (0.5, 2.5, 0.5));
    assert_eq!(rig.app.session().undo_title(), Some("Trim items"));
    assert_eq!(comp, [(1.0, 3.0, 1)]);
    assert_eq!(rig.comp(0), [(0.5, 3.0, 1)], "the comp follows the edge it was on");
    assert_eq!(rig.lane_item(0), main);
    // Right edge outwards, then in.
    rig.drag(rig.edge(3.0, true, 1), rig.edge(4.0, true, 1), NONE);
    assert_eq!(rig.lane_item(1).end(), 4.0);
    rig.drag(rig.edge(4.0, true, 1), rig.edge(2.0, true, 1), NONE);
    assert_eq!((rig.lane_item(1).start, rig.lane_item(1).end()), (0.5, 2.0));
    assert_eq!(rig.comp(0), [(0.5, 2.0, 1)]);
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
    assert_eq!(rig.app.session().undo_title(), Some("Move take item"));
}

#[test]
fn the_body_of_a_take_row_still_swipes_and_the_main_row_trims_at_its_edges_too() {
    let mut rig = Rig::new("takes-trim-main");
    rig.record_over_main(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let take = rig.lane_item(1);
    rig.swipe(rig.on_lane(1.6, 0, 0.5), rig.on_lane(2.4, 0, 0.5));
    assert_eq!(rig.comp(0), [(1.0, 1.5, 1), (2.5, 3.0, 1)]);
    assert_eq!(rig.lane_item(1), take);
    // The main row: its item runs from 0 to 4 s.
    rig.drag(rig.edge(4.0, true, 0), rig.edge(3.0, true, 0), NONE);
    assert_eq!(rig.lane_item(0).end(), 3.0);
    assert_eq!(rig.lane_item(1), take);
    assert_eq!(rig.app.session().undo_title(), Some("Trim items"));
}

#[test]
fn trimming_one_take_over_another_cuts_neither_and_a_comp_boundary_can_reach_the_revealed_audio() {
    let mut rig = Rig::new("takes-trim-over");
    rig.record(0, 1.0, 3.0);
    rig.record(0, 2.0, 3.5);
    rig.key(Key::T, NONE);
    let before = rig.written();
    // The newer take grows leftwards over the older ones: nothing is cut back.
    rig.drag(rig.edge(2.0, false, 3), rig.edge(0.5, false, 3), NONE);
    let after = rig.written();
    assert_eq!(after.iter().filter(|item| !before.contains(item)).count(), 1, "only the trimmed item changed");
    assert_eq!(rig.tracks()[0].lanes[2].items.len(), 1);
    assert_eq!(rig.lane_item(3).start, 0.5);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.0, 2), (2.0, 3.5, 3), (3.5, 4.0, 1)]);
    // The comp plays the new take only from 2 s: drag its boundary outwards to hear more.
    rig.drag(rig.at(2.0, 0, 0.5), rig.at(1.5, 0, 0.5), NONE);
    // A boundary between two takes moves between them; 1.5 s is before where the newer
    // take began in the comp, which is where the audio revealed by the trim is.
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 1.5, 2), (1.5, 3.5, 3), (3.5, 4.0, 1)]);
    let take = rig.tracks()[0].lanes[3].id;
    let pieces = rig.tracks()[0].pieces(None);
    assert!(pieces.iter().any(|p| p.lane == take && p.item.start < 1.51), "the revealed audio plays");
}

#[test]
fn items_in_take_rows_have_fade_and_gain_handles_and_the_body_still_swipes() {
    let mut rig = Rig::new("takes-handles");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let take = rig.lane_item(2);
    let pps = rig.app.layout().pps as f32;
    let title = rig.app.session().undo_title().map(str::to_string);
    // The fade-in handle, in the top left corner of the item.
    let corner = rig.on_lane(1.0, 2, 0.0) + vec2(3.0, 5.0);
    rig.drag(corner, corner + vec2(30.0, 0.0), NONE);
    assert!((rig.lane_item(2).fade_in.len - (30.0 / pps) as f64).abs() < 1e-3, "{:?}", rig.lane_item(2).fade_in);
    assert_eq!(rig.app.session().undo_title(), Some("Set fade in"));
    rig.key(Key::Z, CMD);
    assert_eq!((rig.lane_item(2), rig.app.session().undo_title().map(str::to_string)), (take.clone(), title.clone()));
    // The fade-out handle too.
    let corner = rig.on_lane(3.0, 2, 0.0) + vec2(-3.0, 5.0);
    rig.drag(corner, corner - vec2(30.0, 0.0), NONE);
    assert!(rig.lane_item(2).fade_out.len > 0.1);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.lane_item(2), take);
    // The gain handle: up is louder, a tenth of a decibel a point.
    let top = rig.on_lane(2.0, 2, 0.0) + vec2(0.0, 5.0);
    rig.drag(top, top - vec2(0.0, 30.0), NONE);
    assert!((rig.lane_item(2).gain_db - take.gain_db - 3.0).abs() < 1e-6, "{}", rig.lane_item(2).gain_db);
    assert_eq!(rig.app.session().undo_title(), Some("Set item gain"));
    rig.key(Key::Z, CMD);
    assert_eq!((rig.lane_item(2), rig.app.session().undo_title().map(str::to_string)), (take.clone(), title));
    // Elsewhere in the body, a swipe still comps.
    let comp = rig.comp(0);
    rig.swipe(rig.on_lane(1.6, 0, 0.6), rig.on_lane(2.4, 0, 0.6));
    assert_ne!(rig.comp(0), comp);
    assert_eq!(rig.lane_item(2), take);
}

#[test]
fn a_click_on_the_comp_selects_the_comp_and_none_of_its_takes() {
    let mut rig = Rig::new("comp-select");
    rig.record(0, 1.0, 3.0);
    let comp = rig.tracks()[0].comps[0].id;
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    assert_eq!(rig.comps(), [comp].into());
    assert_eq!(rig.selected(), 0, "no take");
    // A plain click on empty space deselects, as anywhere.
    rig.wait(1.0);
    rig.click(rig.at(8.0, 0, 0.6), NONE);
    assert!(rig.comps().is_empty());
    // ⇧ adds it to what is selected, and takes it out again.
    let other = rig.items(1)[0].id;
    rig.wait(1.0);
    rig.click(rig.at(2.0, 1, 0.6), NONE);
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), SHIFT);
    assert_eq!((rig.comps(), rig.app.session().view().selection.items.clone()), ([comp].into(), [other].into()));
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), SHIFT);
    assert!(rig.comps().is_empty());
    // A plain click on an ordinary item takes the comp out of the selection.
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    rig.wait(1.0);
    rig.click(rig.at(2.0, 1, 0.6), NONE);
    assert!(rig.comps().is_empty());
}

#[test]
fn a_click_on_a_take_in_its_lane_row_selects_just_that_take() {
    let mut rig = Rig::new("comp-take-select");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    rig.click(rig.at(2.0, 0, 0.3), NONE);
    assert_eq!(rig.comps().len(), 1);
    let take = rig.lane_item(2);
    rig.wait(1.0);
    rig.click(rig.on_lane(2.0, 2, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items, [take.id].into());
    assert!(rig.comps().is_empty(), "not the comp");
    assert_eq!(rig.lane_item(2), take, "a click moves nothing");
}

#[test]
fn a_take_dragged_to_the_main_row_leaves_its_comp_and_the_comp_goes_with_its_last_take() {
    let mut rig = Rig::new("comp-leave");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let comp = rig.tracks()[0].comps[0].id;
    let first = rig.lane_item(1);
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 0, 0.6) + vec2(5.0, 0.0), NONE);
    let t = rig.tracks()[0];
    assert_eq!((t.comps.len(), t.comps[0].id, t.comps[0].items.clone()), (1, comp, vec![first.id]));
    rig.wait(1.0);
    rig.drag(rig.on_lane(0.5, 1, 0.6), rig.on_lane(0.5, 0, 0.6) + vec2(5.0, 0.0), NONE);
    assert!(rig.tracks()[0].comps.is_empty());
    assert!(rig.tracks()[0].take_items().next().is_none());
}

#[test]
fn delete_with_a_comp_selected_removes_its_takes_in_one_undo_step() {
    let mut rig = Rig::new("comp-delete");
    rig.record(0, 1.0, 3.0);
    let before = rig.items(0);
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    rig.key(Key::Backspace, NONE);
    assert!(rig.items(0).is_empty() && rig.items(1).len() == 1);
    assert!(rig.tracks()[0].comps.is_empty() && rig.comps().is_empty());
    assert_eq!(rig.app.session().undo_title(), Some("Delete items"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.items(0), before);
    assert_eq!(rig.app.session().undo_title(), Some("Record"));
}

#[test]
fn dragging_a_comp_moves_the_items_of_every_lane_and_the_comp_together_as_one_undo_step() {
    let mut rig = Rig::new("comp-move");
    rig.record(0, 1.0, 3.0);
    let (before, comp) = (rig.items(0), rig.comp(0));
    rig.drag(rig.at(2.0, 0, 0.6), rig.at(3.0, 0, 0.6), NONE);
    let after = rig.items(0);
    let by = after[0].start - before[0].start;
    assert!((by - 1.0).abs() < 1e-9, "moved by {by}");
    for (a, b) in before.iter().zip(&after) {
        assert_eq!((b.id, b.start, b.len), (a.id, a.start + by, a.len));
    }
    assert_eq!(rig.comp(0), comp.iter().map(|(s, e, l)| (s + by, e + by, *l)).collect::<Vec<_>>());
    assert_eq!(rig.tracks()[1].items().next().unwrap().start, 0.0, "it stays on its track and leaves the other alone");
    assert_eq!(rig.app.session().undo_title(), Some("Move items"));
    rig.key(Key::Z, CMD);
    assert_eq!((rig.items(0), rig.comp(0)), (before, comp));
    assert_eq!(rig.app.session().undo_title(), Some("Record"));
}

#[test]
fn the_corners_and_top_of_a_comp_set_its_fades_and_level() {
    let mut rig = Rig::new("comp-shape");
    rig.record(0, 1.0, 3.0);
    let items = rig.written();
    let shape = |rig: &Rig| rig.tracks()[0].comps.first().cloned();
    let top = |rig: &Rig, secs: f64, dx: f32| rig.at(secs, 0, 0.0) + vec2(dx, 5.0);
    // The top middle: up 30 points is 3 dB.
    rig.drag(top(&rig, 2.0, 0.0), top(&rig, 2.0, 0.0) + vec2(0.0, -30.0), NONE);
    assert!((shape(&rig).unwrap().gain_db - 3.0).abs() < 1e-3);
    assert_eq!(rig.app.session().undo_title(), Some("Set comp level"));
    rig.wait(1.0);
    rig.drag(top(&rig, 0.0, 5.0), top(&rig, 0.5, 5.0), NONE);
    assert!((shape(&rig).unwrap().fade_in.len - 0.5).abs() < 1e-3);
    assert_eq!(rig.app.session().undo_title(), Some("Set comp fade in"));
    rig.wait(1.0);
    rig.drag(top(&rig, 4.0, -5.0), top(&rig, 3.0, -5.0), NONE);
    let s = shape(&rig).unwrap();
    assert!((s.fade_out.len - 1.0).abs() < 1e-3 && (s.start, s.end) == (0.0, 4.0));
    assert_eq!(rig.written(), items, "no item changed");
    // What plays carries it.
    let pieces = rig.tracks()[0].pieces(None);
    assert!(pieces.iter().all(|p| p.outer.is_some() && (p.item.gain_db - 3.0).abs() < 1e-3));
}

#[test]
fn a_comp_boundary_handle_wins_over_the_comp_it_sits_on() {
    let mut rig = Rig::new("comp-boundary");
    rig.record(0, 1.0, 3.0);
    let (items, selection) = (rig.written(), rig.app.session().view().selection.items.clone());
    rig.drag(rig.at(3.0, 0, 0.5), rig.at(2.5, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.5, 2), (2.5, 4.0, 1)]);
    assert_eq!(rig.written(), items);
    assert_eq!(rig.app.session().view().selection.items, selection, "the comp was not picked up");
    assert!(rig.comps().is_empty());
}

#[test]
fn an_item_on_the_main_lane_in_a_gap_of_the_comp_is_selected_and_moved_on_its_own() {
    let mut rig = Rig::new("comp-loose");
    rig.record(0, 1.0, 3.0);
    // The other track's item, dropped in the gap after the comp: it goes on the main lane.
    rig.drag(rig.at(2.0, 1, 0.6), rig.at(8.0, 0, 0.6), NONE);
    let loose = rig.tracks()[0].lanes[0].items[0].clone();
    assert_eq!(loose.start, 6.0);
    let takes: Vec<Item> = rig.tracks()[0].lanes[1..].iter().flat_map(|l| l.items.clone()).collect();
    rig.wait(1.0);
    rig.click(rig.at(8.0, 0, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items, [loose.id].into(), "the item, not the comp");
    rig.wait(1.0);
    rig.drag(rig.at(8.0, 0, 0.6), rig.at(9.0, 0, 0.6), NONE);
    assert_eq!(rig.tracks()[0].lanes[0].items[0].start, 7.0);
    assert_eq!(rig.app.session().undo_title(), Some("Move items"));
    let now: Vec<Item> = rig.tracks()[0].lanes[1..].iter().flat_map(|l| l.items.clone()).collect();
    assert_eq!(now, takes, "the comp's items stay where they are");
    // Its edges trim it, and it can go to another track like any item.
    rig.wait(1.0);
    rig.drag(rig.at(11.0, 0, 0.6) + vec2(-2.0, 0.0), rig.at(10.0, 0, 0.6), NONE);
    assert_eq!(rig.tracks()[0].lanes[0].items[0].end(), 10.0);
    assert_eq!(rig.app.session().undo_title(), Some("Trim items"));
    rig.wait(1.0);
    rig.drag(rig.at(8.5, 0, 0.6), rig.at(8.5, 1, 0.6), NONE);
    assert!(rig.tracks()[0].lanes[0].items.is_empty() && rig.items(1).len() == 1);
}

#[test]
fn the_edges_of_a_comp_trim_its_takes_and_no_boundary_handle_sits_there() {
    let mut rig = Rig::new("comp-trim");
    rig.record(0, 1.0, 3.0);
    // The comp has a boundary at 4 s, the end of the comp: a press there trims the comp.
    let edge = rig.at(4.0, 0, 0.6) + vec2(-2.0, 0.0);
    rig.drag(edge, rig.at(3.0, 0, 0.6), NONE);
    let ends: Vec<f64> = rig.tracks()[0].lanes[1..].iter().map(|l| l.items[0].end()).collect();
    assert_eq!(ends, [3.0, 3.0], "the first take is cut back to 3 s, the second ended there");
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2)]);
    assert_eq!(rig.app.session().undo_title(), Some("Trim comp"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
    // The start edge, in to the grid at 0.5 s.
    rig.wait(1.0);
    rig.drag(rig.at(0.0, 0, 0.6) + vec2(2.0, 0.0), rig.at(0.6, 0, 0.6), NONE);
    assert_eq!(rig.tracks()[0].lanes[1].items[0].start, 0.5);
    assert_eq!(rig.comp(0), [(0.5, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
}

#[test]
fn a_drag_in_a_lane_row_moves_the_item_to_another_lane_and_the_comp_tool_swipes() {
    let mut rig = Rig::new("takes-move-item");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let (take, sound) = (rig.lane_item(2), rig.tracks()[0].pieces(None));
    // Straight up to the main row, a little sideways: it stays in time and is heard as it was.
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 0, 0.6) + vec2(5.0, 0.0), NONE);
    let t = rig.tracks()[0];
    assert_eq!((t.lanes[0].items[0].id, t.lanes[0].items[0].start), (take.id, take.start));
    assert_eq!(t.lanes.len(), 2, "the lane it left empty goes");
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (3.0, 4.0, 1)]);
    let heard = |pieces: Vec<moody_model::Piece>| pieces.into_iter().map(|p| p.item).collect::<Vec<_>>();
    assert_eq!(heard(t.pieces(None)), heard(sound));
    assert_eq!(rig.app.session().view().selection.items, [take.id].into());
    assert_eq!(rig.app.session().undo_title(), Some("Move take item"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.lane_item(2), take);
    // Onto the first take and a second later, snapped: the comp goes with it.
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(3.05, 1, 0.6), NONE);
    let first = &rig.tracks()[0].lanes[1].items;
    assert!(first.iter().any(|i| i.id == take.id && i.start == 2.0), "{first:?}");
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (2.0, 4.0, 1)]);
    rig.key(Key::Z, CMD);
    // Without ⌘ the body of a take still swipes, and moves nothing.
    let items = rig.written();
    rig.wait(1.0);
    rig.swipe(rig.on_lane(1.4, 1, 0.6), rig.on_lane(2.6, 1, 0.6));
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 1.5, 2), (1.5, 2.5, 1), (2.5, 3.0, 2), (3.0, 4.0, 1)]);
    assert_eq!(rig.written(), items);
}

#[test]
fn a_track_with_takes_shows_an_empty_row_below_them_and_one_without_does_not() {
    let mut rig = Rig::new("takes-drop-row");
    let l = rig.app.layout();
    assert_eq!(l.rows_height, 2.0 * l.track_h, "no takes, no lane rows");
    rig.record(0, 1.0, 3.0);
    // The main lane and two takes, shown below the track's own row.
    rig.key(Key::T, NONE);
    let l = rig.app.layout();
    assert_eq!(rig.tracks()[0].lanes.len(), 3);
    assert_eq!(l.rows_height, 2.0 * l.track_h + 4.0 * l.sub_h, "the three lanes and one empty row");
    // The row under the last lane is part of the track: the next track starts after it.
    let below = rig.on_lane(2.0, 3, 0.5);
    assert!(below.y < l.lanes.top() + l.track_h + 4.0 * l.sub_h);
    // Hidden, the takes take no room, the empty row neither.
    rig.key(Key::T, NONE);
    let l = rig.app.layout();
    assert_eq!(l.rows_height, 2.0 * l.track_h);
}

#[test]
fn dropping_a_take_on_the_empty_row_makes_a_new_lane_for_it_in_one_undo_step() {
    let mut rig = Rig::new("takes-drop-new-lane");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let (take, before) = (rig.lane_item(2), rig.app.session().project().clone());
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 3, 0.6), NONE);
    let t = rig.tracks()[0];
    assert_eq!(t.lanes.len(), 3, "one lane is added, and the one left empty goes");
    assert_ne!(t.lanes[2].id, before.all_tracks()[0].lanes[2].id);
    assert_eq!(t.lanes[2].items.iter().map(|i| (i.id, i.start)).collect::<Vec<_>>(), [(take.id, take.start)]);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)], "the comp goes with it");
    // The row under the new lane is empty again, ready for the next.
    assert_eq!(rig.app.layout().rows_height, 2.0 * rig.app.layout().track_h + 4.0 * rig.app.layout().sub_h);
    assert_eq!(rig.app.session().undo_title(), Some("Move take item"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &before);
}

#[test]
fn a_swipe_with_the_draw_tool_on_the_empty_row_changes_nothing() {
    let mut rig = Rig::new("takes-swipe-drop-row");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let before = rig.app.session().project().clone();
    rig.swipe(rig.on_lane(1.2, 3, 0.5), rig.on_lane(2.8, 3, 0.5));
    assert_eq!(rig.app.session().project(), &before);
    assert_eq!(rig.tracks()[0].lanes.len(), 3);
}

#[test]
fn the_split_and_glue_tools_cut_a_take_in_its_lane_row_and_join_it_again() {
    let mut rig = Rig::new("take-split-glue");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let lane = |rig: &Rig| rig.tracks()[0].lanes[2].items.len();
    rig.key(Key::Num3, NONE);
    rig.click(rig.on_lane(2.0, 2, 0.6), NONE);
    assert_eq!(lane(&rig), 2, "split in the lane row");
    rig.key(Key::Num4, NONE);
    rig.wait(1.0);
    rig.click(rig.on_lane(1.5, 2, 0.6), NONE);
    assert_eq!(lane(&rig), 1, "glued in the lane row");
    // On the comp in the top row the tools work on the comp, with all its takes.
    rig.key(Key::Num3, NONE);
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.5), NONE);
    assert_eq!((lane(&rig), rig.tracks()[0].comps.len()), (2, 2), "split in the top row");
    rig.key(Key::Num4, NONE);
    rig.wait(1.0);
    rig.click(rig.at(1.5, 0, 0.5), NONE);
    assert_eq!((lane(&rig), rig.tracks()[0].comps.len()), (1, 1), "glued in the top row");
    rig.key(Key::Num1, NONE);
}

#[test]
fn a_click_on_a_comp_where_the_main_lane_is_heard_through_it_still_selects_the_comp() {
    let mut rig = Rig::new("comp-over-main");
    rig.record_over_main(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    rig.swipe(rig.on_lane(1.5, 0, 0.6), rig.on_lane(2.5, 0, 0.6));
    assert_eq!(rig.comp(0), [(1.0, 1.5, 1), (2.5, 3.0, 1)], "the main lane is heard in between");
    let comp = rig.tracks()[0].comps[0].id;
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.5), NONE);
    let selection = &rig.app.session().view().selection;
    assert_eq!((selection.comps.clone(), selection.items.len()), ([comp].into(), 0));
}

#[test]
fn cmd_click_toggles_a_comp_and_a_take_in_the_selection() {
    let mut rig = Rig::new("cmd-click-comp");
    rig.record(0, 1.0, 3.0);
    let comp = rig.tracks()[0].comps[0].id;
    rig.click(rig.at(2.0, 0, 0.6), CMD);
    assert_eq!(rig.comps(), [comp].into(), "⌘ adds the comp");
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), CMD);
    assert!(rig.comps().is_empty(), "and takes it out");

    rig.key(Key::T, NONE);
    let take = rig.lane_item(2).id;
    // A recording leaves its take selected.
    rig.click(rig.at(8.0, 0, 0.5), NONE);
    assert_eq!(rig.selected(), 0);
    rig.click(rig.on_lane(2.0, 2, 0.6), CMD);
    assert_eq!(rig.app.session().view().selection.items, [take].into());
    rig.wait(1.0);
    rig.click(rig.on_lane(2.0, 2, 0.6), CMD);
    assert!(rig.app.session().view().selection.items.is_empty());
    // A ⌘ drag of a take moves it, off the grid, and leaves it selected.
    let pps = rig.app.layout().pps;
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 2, 0.6) + vec2(30.0, 0.0), CMD);
    assert!((rig.lane_item(2).start - (1.0 + 30.0 / pps)).abs() < 1e-9);
    assert_eq!(rig.app.session().view().selection.items, [take].into());
}

#[test]
fn the_band_touches_comps_in_the_top_row_and_takes_in_the_lane_rows() {
    let mut rig = Rig::new("rubber-band-takes");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let comp = rig.tracks()[0].comps[0].id;
    let take = rig.lane_item(2).id;
    // From the top row down to the take's row.
    rig.drag(rig.at(8.0, 0, 0.3), rig.on_lane(2.5, 2, 0.5), NONE);
    assert_eq!(rig.comps(), [comp].into());
    assert!(rig.app.session().view().selection.items.contains(&take));
    // Only the take's row: the comp is not touched.
    rig.wait(1.0);
    rig.drag(rig.on_lane(8.0, 2, 0.3), rig.on_lane(2.5, 2, 0.7), NONE);
    assert!(rig.comps().is_empty());
    assert_eq!(rig.app.session().view().selection.items, [take].into());
}

#[test]
fn a_comps_fade_handle_dragged_up_bends_the_fade_in_one_undo_step() {
    let mut rig = Rig::new("comp-fade-bend");
    rig.record(0, 1.0, 3.0);
    let pps = rig.app.layout().pps as f32;
    let comp = |rig: &Rig| rig.tracks()[0].comps[0].clone();
    let top = |rig: &Rig, secs: f64, dx: f32| rig.at(secs, 0, 0.0) + vec2(dx, 6.0);
    rig.drag(top(&rig, 0.0, 5.0), top(&rig, 0.5, 5.0), NONE);
    rig.wait(1.0);
    let handle = top(&rig, 0.0, comp(&rig).fade_in.len as f32 * pps);
    rig.drag(handle, handle + vec2(0.0, -40.0), CMD);
    let fade = comp(&rig).fade_in;
    assert!((fade.len - 0.5).abs() < 0.02 && (fade.bend - 0.425).abs() < 1e-6, "{fade:?}");
    assert_eq!(rig.app.session().undo_title(), Some("Set comp fade in"));
    rig.key(Key::Z, CMD);
    assert_eq!(comp(&rig).fade_in.bend, 0.0);
}

#[test]
fn a_comps_fade_has_a_handle_that_sets_it_and_a_double_click_that_cycles_its_shape() {
    let mut rig = Rig::new("comp-fade-handle");
    rig.record(0, 1.0, 3.0);
    let pps = rig.app.layout().pps as f32;
    let comp = |rig: &Rig| rig.tracks()[0].comps[0].clone();
    let top = |rig: &Rig, secs: f64, dx: f32| rig.at(secs, 0, 0.0) + vec2(dx, 6.0);
    rig.drag(top(&rig, 0.0, 5.0), top(&rig, 0.5, 5.0), NONE);
    assert!((comp(&rig).fade_in.len - 0.5).abs() < 1e-3);
    assert_eq!(comp(&rig).fade_in.shape, FadeShape::Logarithmic);
    rig.wait(1.0);
    // From the handle, where the fade ends.
    let handle = top(&rig, 0.0, comp(&rig).fade_in.len as f32 * pps);
    // (Not as far as 1 s, where the comp's boundary has a handle of its own.)
    rig.drag(handle, handle + vec2(pps * 0.2, 0.0), CMD);
    assert!((comp(&rig).fade_in.len - 0.7).abs() < 0.02, "{:?}", comp(&rig).fade_in);
    assert_eq!(rig.app.session().undo_title(), Some("Set comp fade in"));
    rig.wait(1.0);
    let handle = top(&rig, 0.0, comp(&rig).fade_in.len as f32 * pps);
    rig.click(handle, NONE);
    rig.click(handle, NONE);
    assert_eq!(comp(&rig).fade_in.shape, FadeShape::EqualPower, "{} {:?}", rig.app.message(), comp(&rig).fade_in);
    assert_eq!(rig.app.session().undo_title(), Some("Set comp fade in"));
    assert!((comp(&rig).fade_in.len - 0.7).abs() < 0.02, "the length stays");
}

#[test]
fn an_alt_drag_of_a_take_copies_it_to_another_lane_or_a_new_one_and_leaves_the_comp() {
    let mut rig = Rig::new("take-copy");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let (take, first, comp, start) = (rig.lane_item(2), rig.lane_item(1), rig.comp(0), rig.app.session().project().clone());
    // Onto the first take, a second later: the copy follows the pointer while it lasts.
    let (from, to) = (rig.on_lane(2.0, 2, 0.6), rig.on_lane(3.05, 1, 0.6));
    rig.press(from, ALT);
    rig.move_to(from + vec2(30.0, 0.0), ALT);
    rig.move_to(to, ALT);
    assert_eq!(rig.tracks()[0].lanes[1].items.len(), 2, "the copy is there while the drag lasts");
    assert_eq!(rig.lane_item(2), take, "and the take is where it was");
    rig.release(to, ALT);
    let t = rig.tracks()[0];
    assert_eq!((t.lanes[1].items.len(), t.lanes[2].items.clone()), (2, vec![take.clone()]));
    let copy = t.lanes[1].items.iter().find(|i| i.id != first.id).unwrap();
    assert_eq!((copy.start, copy.len), (2.0, take.len));
    assert_eq!(rig.app.session().view().selection.items, [copy.id].into(), "the copy is selected");
    assert_eq!(rig.comp(0), comp, "the ranges are as they were");
    assert_eq!(rig.app.session().undo_title(), Some("Copy take item"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &start, "one undo step");

    // On the empty row under the last lane: a lane of its own, the original stays.
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 3, 0.6) + vec2(5.0, 0.0), ALT);
    let t = rig.tracks()[0];
    assert_eq!(t.lanes.len(), 4);
    assert_eq!(t.lanes[2].items, std::slice::from_ref(&take));
    assert_eq!((t.lanes[3].items.len(), t.lanes[3].items[0].start), (1, take.start));
    assert_eq!(rig.comp(0), comp);
    rig.key(Key::Z, CMD);

    // Without ⌥ the same drag moves it.
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 3, 0.6) + vec2(5.0, 0.0), NONE);
    assert_eq!(rig.app.session().undo_title(), Some("Move take item"));
}

#[test]
fn a_take_dragged_to_another_tracks_lanes_or_main_row_moves_there() {
    let mut rig = two_with_takes("take-to-track");
    let (take, start) = (rig.lane_item(2), rig.app.session().project().clone());
    let theirs = rig.tracks()[1].lanes[1].items.len();
    // Onto a take lane of the second track.
    let to = in_lane_of(&rig, 2.0, 1, 1, 0.6) + vec2(5.0, 0.0);
    rig.drag(rig.on_lane(2.0, 2, 0.6), to, NONE);
    let t = rig.tracks();
    assert_eq!(t[0].lanes.len(), 2, "the lane it left empty goes");
    assert_eq!(t[1].lanes[1].items.len(), theirs + 1);
    assert!(t[1].lanes[1].items.iter().any(|i| i.id == take.id && i.start == take.start));
    assert!(
        t[0].comp.iter().all(|seg| t[0].lane(seg.lane).is_some()) && t[1].comp.iter().all(|seg| t[1].lane(seg.lane).is_some())
    );
    assert_eq!(rig.app.session().undo_title(), Some("Move take item"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &start);

    // Onto the empty row under the lanes of the second track: a lane of its own there.
    rig.wait(1.0);
    let rows = rig.tracks()[1].lanes.len();
    rig.drag(rig.on_lane(2.0, 2, 0.6), in_lane_of(&rig, 2.0, 1, rows, 0.5) + vec2(5.0, 0.0), NONE);
    assert_eq!(rig.tracks()[1].lanes.len(), rows + 1);
    assert_eq!(rig.tracks()[1].lanes[rows].items[0].id, take.id);
    rig.key(Key::Z, CMD);

    // Onto the second track's own row: an ordinary item of its main lane.
    rig.wait(1.0);
    let main = rig.tracks()[1].lanes[0].items.len();
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.at(2.0, 1, 0.5) + vec2(5.0, 0.0), NONE);
    let t = rig.tracks();
    assert_eq!(t[1].lanes[0].items.len(), main + 1);
    assert!(t[1].comp_with(take.id).is_none() && t[0].comp_with(take.id).is_none());
    assert_eq!(t[0].lanes.len(), 2);
}

#[test]
fn a_comp_dragged_down_to_another_track_goes_there_with_its_takes_in_one_undo_step() {
    let mut rig = Rig::new("comp-to-track");
    rig.record(0, 1.0, 3.0);
    let start = rig.app.session().project().clone();
    let comp = rig.tracks()[0].comps[0].clone();
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    assert_eq!(rig.comps(), [comp.id].into());
    rig.wait(1.0);
    rig.drag(rig.at(2.0, 0, 0.6), rig.at(2.0, 1, 0.6), CMD);
    let t = rig.tracks();
    assert!(!t[0].has_takes() && t[0].comps.is_empty(), "the track it left has no takes");
    assert_eq!((t[1].comps.len(), t[1].comps[0].id, t[1].comps[0].start), (1, comp.id, comp.start));
    assert_eq!(t[1].lanes.len(), 3, "its two takes, each on a lane of its own");
    assert_eq!(rig.comp(1), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
    assert_eq!(t[1].lanes[0].items.len(), 1, "what the track had is where it was");
    assert_eq!(rig.comps(), [comp.id].into(), "still selected");
    assert_eq!(rig.app.session().undo_title(), Some("Move items"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &start);
}

#[test]
fn the_fades_of_a_comp_show_over_its_take_rows_where_they_show_in_the_top_row() {
    let mut rig = Rig::new("comp-fades-in-rows");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let comp = rig.tracks()[0].comps[0].id.to_string();
    for (action, seconds) in [("comp.set_fade_in", 1.0), ("comp.set_fade_out", 0.5)] {
        rig.app.session_mut().run(action, serde_json::json!({ "comp": comp, "seconds": seconds })).unwrap();
    }
    // Curves are lines of points; the take rows are the two lanes under the main lane.
    let curves = |rig: &Rig| rig.output.shapes.iter().filter(|c| matches!(&c.shape, egui::Shape::Path(_))).count();
    rig.move_to(rig.at(2.0, 0, 0.5), NONE);
    let quiet = curves(&rig);
    rig.move_to(rig.at(0.3, 0, 0.5), NONE);
    assert_eq!(curves(&rig), quiet + 3, "the fade in over the comp, and over each of its two take rows");
    rig.move_to(rig.at(3.8, 0, 0.5), NONE);
    assert_eq!(curves(&rig), quiet + 3, "and the fade out");
    // Over a take row itself the comp's fade is not shown: only the top row asks for it.
    rig.move_to(rig.on_lane(0.3, 2, 0.5), NONE);
    assert_eq!(curves(&rig), quiet);
    // Hidden takes have no rows to show them in: only the top row's.
    rig.key(Key::T, NONE);
    rig.move_to(rig.at(2.0, 0, 0.5), NONE);
    let hidden = curves(&rig);
    rig.move_to(rig.at(0.3, 0, 0.5), NONE);
    assert_eq!(curves(&rig), hidden + 1);
}
