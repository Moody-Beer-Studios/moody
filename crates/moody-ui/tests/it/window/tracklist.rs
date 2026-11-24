//! The track list in the left zone: the whole tree, hidden tracks included, an eye on each
//! row, the sets as chips (the design page's `hiding`).

use crate::rig::*;
use eframe::egui::Key;
use moody_model::TrackId;
use moody_ui::TrackListChip;
use serde_json::json;
use std::collections::BTreeSet;

/// The selected tracks, in no order.
fn selected(rig: &Rig) -> BTreeSet<TrackId> {
    rig.selected_track_ids().into_iter().collect()
}

fn layout(rig: &Rig) -> moody_ui::TrackListLayout {
    rig.app.track_list_layout().expect("the track list is shown")
}

/// The names of the tracks the timeline shows.
fn shown(rig: &Rig) -> Vec<String> {
    let session = rig.app.session();
    session.view().visible_tracks(session.project()).into_iter().map(|(t, _)| t.props.name.clone()).collect()
}

/// A folder "a" holding "b" and "c", then "d".
fn tree(test: &str) -> Rig {
    let mut rig = Rig::with_tracks(test, &["a", "b", "c", "d"]);
    let ids = rig.track_ids();
    rig.app.session_mut().view_mut().selection.tracks = [ids[1], ids[2]].into();
    rig.app.session_mut().run("track.move_into", json!({ "parent": ids[0].to_string() })).unwrap();
    rig.select_no_tracks();
    rig
}

#[test]
fn control_t_and_the_two_buttons_switch_the_left_zone_between_inspector_and_track_list() {
    let mut rig = tree("track-list-zone");
    let lanes = rig.app.layout().lanes;
    assert!(rig.app.track_list_layout().is_none(), "closed by default");

    rig.key(Key::T, CTRL);
    let list = layout(&rig);
    assert!(rig.app.inspector_layout().is_none());
    assert!(rig.head(0).rect.left() >= list.rect.right(), "the headers lie right of it");
    assert!(rig.app.layout().lanes.width() < lanes.width());
    // I shows the inspector in its place, ⌃T the list again, and ⌃T once more closes the zone.
    rig.key(Key::I, NONE);
    assert!(rig.app.inspector_layout().is_some() && rig.app.track_list_layout().is_none());
    rig.key(Key::T, CTRL);
    assert!(rig.app.inspector_layout().is_none() && rig.app.track_list_layout().is_some());
    rig.key(Key::T, CTRL);
    assert!(rig.app.track_list_layout().is_none() && rig.app.inspector_layout().is_none());
    assert_eq!(rig.app.layout().lanes.width(), lanes.width());

    // The buttons do the same.
    let buttons = |rig: &Rig| (rig.app.layout().inspector_button, rig.app.layout().track_list_button);
    rig.click(buttons(&rig).1.center(), NONE);
    assert!(rig.app.track_list_layout().is_some());
    rig.click(buttons(&rig).0.center(), NONE);
    assert!(rig.app.inspector_layout().is_some() && rig.app.track_list_layout().is_none());
    rig.click(buttons(&rig).1.center(), NONE);
    assert!(rig.app.track_list_layout().is_some() && rig.app.inspector_layout().is_none());
    rig.click(buttons(&rig).1.center(), NONE);
    assert!(rig.app.track_list_layout().is_none() && rig.app.inspector_layout().is_none());
}

#[test]
fn the_track_list_shows_the_whole_tree_and_its_eyes_hide_and_show_tracks() {
    let mut rig = tree("track-list-eyes");
    let ids = rig.track_ids();
    rig.on_track(3, "track.hide", json!({}));
    rig.click(rig.head(1).name.center(), NONE);
    rig.key(Key::T, CTRL);

    // Every track, the hidden one too, in the order of the tree, set in by depth.
    let list = layout(&rig);
    let rows: Vec<_> = list.rows.iter().map(|row| (row.track, row.depth, row.shown)).collect();
    assert_eq!(rows, [(ids[0], 0, true), (ids[1], 1, true), (ids[2], 1, true), (ids[3], 0, false)]);
    let title = rig.texts_in(list.title);
    assert_eq!(title, ["Tracks", "4 tracks · 1 hidden"]);
    let names = rig.texts_in(list.rows[3].rect);
    assert_eq!(names, ["track-list-eyes-d"], "the hidden track has its row");

    // The eye shows a hidden track and hides a shown one, whatever is selected, and the
    // selection stays; as ⌃H, it is no undo step.
    let undo = rig.undo_title();
    rig.click(list.rows[3].eye.center(), NONE);
    assert!(layout(&rig).rows[3].shown);
    assert_eq!(shown(&rig).len(), 4);
    rig.click(layout(&rig).rows[2].eye.center(), NONE);
    assert!(!layout(&rig).rows[2].shown);
    assert_eq!(rig.selected_track_ids(), [ids[1]]);
    assert_eq!(rig.undo_title(), undo);

    // The folder's eye takes what is in it along; the eye of a track inside brings the
    // folder back with that track alone.
    rig.click(layout(&rig).rows[0].eye.center(), NONE);
    assert_eq!(layout(&rig).rows.iter().filter(|row| row.shown).count(), 1, "only d");
    assert!(rig.selected_track_ids().is_empty(), "what is out of sight is not selected");
    rig.click(layout(&rig).rows[1].eye.center(), NONE);
    assert_eq!(shown(&rig), ["track-list-eyes-a", "track-list-eyes-b", "track-list-eyes-d"]);

    // ⌥ on an eye shows only that track, and the folders above it.
    rig.click(layout(&rig).rows[2].eye.center(), ALT);
    assert_eq!(shown(&rig), ["track-list-eyes-a", "track-list-eyes-c"]);
    // The mixer shows the same tracks.
    rig.open_mixer();
    assert_eq!(rig.mixer().strips.len(), 3, "a, c and the master");

    // All shows every track, and is lit then.
    let all = |rig: &Rig| layout(rig).chips.iter().find(|(chip, _, _)| *chip == TrackListChip::All).unwrap().2;
    rig.click(all(&rig).center(), NONE);
    assert_eq!(shown(&rig).len(), 4);
    assert_eq!(rig.texts_in(layout(&rig).title), ["Tracks", "4 tracks"]);
}

#[test]
fn the_sets_are_chips_that_show_them_and_say_when_what_is_shown_has_changed() {
    let mut rig = tree("track-list-sets");
    rig.key(Key::T, CTRL);
    let chip = |rig: &Rig, which: TrackListChip| layout(rig).chips.into_iter().find(|(chip, _, _)| *chip == which);
    assert_eq!(layout(&rig).chips.iter().map(|(_, text, _)| text.as_str()).collect::<Vec<_>>(), ["All", "+"]);

    // + with nothing selected only says so; with d selected it saves a set of d and shows it.
    rig.click(chip(&rig, TrackListChip::Save).unwrap().2.center(), NONE);
    assert!(rig.app.session().project().props.sets.is_empty());
    rig.click(rig.head(3).name.center(), NONE);
    rig.click(chip(&rig, TrackListChip::Save).unwrap().2.center(), NONE);
    let set = rig.app.session().project().props.sets[0].id;
    assert_eq!(shown(&rig), ["track-list-sets-d"]);
    let (_, text, rect) = chip(&rig, TrackListChip::Set(set)).expect("a chip for the set");
    assert_eq!(text, "track-list-sets-d");
    assert_eq!(rig.texts_in(rect), ["track-list-sets-d"]);

    // Showing a track on top of it: the chip says the set has changed, as the foot does.
    rig.click(layout(&rig).rows[0].eye.center(), NONE);
    assert_eq!(chip(&rig, TrackListChip::Set(set)).unwrap().1, "track-list-sets-d · changed");
    // All, then the set's chip: the set again.
    rig.click(chip(&rig, TrackListChip::All).unwrap().2.center(), NONE);
    assert_eq!(shown(&rig).len(), 4);
    rig.click(chip(&rig, TrackListChip::Set(set)).unwrap().2.center(), NONE);
    assert_eq!(shown(&rig), ["track-list-sets-d"]);
    assert_eq!(chip(&rig, TrackListChip::Set(set)).unwrap().1, "track-list-sets-d");

    // A press on the title or the heading does nothing, and selects nothing; nor does one
    // on the row of a hidden track.
    let before = rig.selected_track_ids();
    rig.click(layout(&rig).title.center(), NONE);
    rig.click(layout(&rig).heading.center(), NONE);
    assert!(!layout(&rig).rows[0].shown);
    rig.click(layout(&rig).rows[0].rect.center(), NONE);
    assert_eq!(rig.selected_track_ids(), before);
}

#[test]
fn a_press_on_a_row_selects_its_track_as_a_press_on_its_header_does() {
    let mut rig = tree("track-list-select");
    let ids = rig.track_ids();
    rig.on_track(3, "track.hide", json!({}));
    rig.key(Key::T, CTRL);
    let row = |rig: &Rig, n: usize| layout(rig).rows[n].rect.center();

    rig.click(row(&rig, 1), NONE);
    assert_eq!(selected(&rig), BTreeSet::from([ids[1]]));
    rig.click(row(&rig, 0), NONE);
    assert_eq!(selected(&rig), BTreeSet::from([ids[0]]), "alone");
    // ⌘ toggles a track in the selection; ⇧ adds the rows from the anchor to this one.
    rig.click(row(&rig, 2), CMD);
    assert_eq!(selected(&rig), BTreeSet::from([ids[0], ids[2]]));
    rig.click(row(&rig, 0), CMD);
    assert_eq!(selected(&rig), BTreeSet::from([ids[2]]));
    rig.click(row(&rig, 0), SHIFT);
    assert_eq!(selected(&rig), BTreeSet::from([ids[0], ids[1], ids[2]]));
    // A header's anchor counts here too, and the anchor is the same.
    rig.click(rig.head(1).name.center(), NONE);
    rig.click(row(&rig, 2), SHIFT);
    assert_eq!(selected(&rig), BTreeSet::from([ids[1], ids[2]]));
    // The hidden track's row selects nothing: what is out of sight is never selected.
    rig.click(row(&rig, 3), NONE);
    assert_eq!(selected(&rig), BTreeSet::from([ids[1], ids[2]]));
    // The eye of a selected track's row still hides it, and the selection lets it go.
    rig.click(layout(&rig).rows[2].eye.center(), NONE);
    assert_eq!(selected(&rig), BTreeSet::from([ids[1]]));
}

#[test]
fn the_track_list_is_kept_with_the_view() {
    let mut rig = Rig::with_tracks("track-list-kept", &["a"]);
    rig.wait(1.5);
    let store = rig.app.store().expect("the project is kept").clone();
    rig.key(Key::T, CTRL);
    rig.wait(1.5);
    drop(rig);
    let reopened = Rig::open("track-list-kept", vec![store.dir().to_path_buf()]);
    assert!(reopened.app.track_list_layout().is_some());
}
