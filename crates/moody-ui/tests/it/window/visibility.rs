//! Which tracks are shown (T-10, T-8): hiding from the header and showing again from
//! the track list, visibility sets by key, palette and menu, the mixer following, and keeping it all.

use super::*;

const ALT_CMD: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: true, command: true };

fn rows(rig: &Rig) -> usize {
    rig.app.layout().rows.len()
}

/// The set shown, whether it is changed, and how many tracks are hidden.
fn said(rig: &Rig) -> String {
    let (view, project) = (rig.app.session().view(), rig.app.session().project());
    let set = view.set_status(project).map(|(set, same)| format!("{}{} / ", set.name, if same { "" } else { " · changed" }));
    format!("{}{} hidden", set.unwrap_or_default(), view.hidden_tracks(project).len())
}

/// Selects the tracks on `rows` of the track list, as clicks on their headers do.
fn select_rows(rig: &mut Rig, rows: &[usize]) {
    for (n, row) in rows.iter().enumerate() {
        rig.click(rig.header(*row, 0.5), if n == 0 { NONE } else { CMD });
    }
}

#[test]
fn a_track_hidden_from_its_header_takes_no_room_and_its_eye_in_the_track_list_brings_it_back() {
    let mut rig = Rig::with_tracks("hide-header", &["a", "b", "c", "d"]);
    let ids = rig.track_ids();
    let before = rig.app.layout();
    rig.right_click(rig.header(1, 0.5), NONE);
    rig.choose("Hide tracks");
    assert_eq!(rows(&rig), 3);
    assert!(!rig.app.session().view().selection.tracks.contains(&ids[1]), "a hidden track is not selected");
    assert_eq!(said(&rig), "1 hidden");
    let after = rig.app.layout();
    assert_eq!((after.lanes, after.pinned), (before.lanes, before.pinned), "the lanes keep their room");

    rig.key(Key::T, CTRL);
    let eye = rig.app.track_list_layout().expect("the track list is shown").rows[1].eye;
    rig.click(eye.center(), NONE);
    assert_eq!(rows(&rig), 4);
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "⌃H and ⌃1…9 are the command key's where Ctrl is it: a known gap until M6")]
fn keys_hide_the_selected_tracks_and_show_them_all() {
    let mut rig = Rig::with_tracks("hide-keys", &["a", "b", "c"]);
    let ids = rig.track_ids();
    select_rows(&mut rig, &[0, 2]);
    let undo = rig.undo_title();
    rig.key(Key::H, CTRL);
    assert_eq!(rows(&rig), 1);
    assert_eq!(rig.app.layout().headers[0].track, ids[1]);
    assert_eq!(said(&rig), "2 hidden");
    assert_eq!(rig.undo_title(), undo, "hiding is no edit of the project");
    rig.key(Key::Num0, CTRL);
    assert_eq!(rows(&rig), 3);
}

#[test]
fn a_hidden_track_that_is_armed_or_soloed_is_said_in_the_status_line() {
    let mut rig = Rig::with_tracks("hide-armed", &["a", "b", "c"]);
    rig.toggle_arm(1);
    assert!(!rig.shows("1 hidden track armed"), "its R is in sight");
    rig.on_track(1, "track.hide", serde_json::json!({}));
    assert!(rig.shows("1 hidden track armed"), "{:?}", rig.texts());
    assert!(rig.tracks()[1].props.armed, "it stays armed, and records");
    for row in [1, 2] {
        rig.on_track(row, "track.toggle_solo", serde_json::json!({}));
    }
    rig.on_track(2, "track.hide", serde_json::json!({}));
    assert!(rig.shows("2 hidden tracks soloed"), "{:?}", rig.texts());
    rig.app.session_mut().run("track.show_all", serde_json::json!({})).unwrap();
    rig.frame(vec![], NONE);
    assert!(!rig.texts().iter().any(|(_, t)| t.contains("hidden track")), "{:?}", rig.texts());
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "⌃H and ⌃1…9 are the command key's where Ctrl is it: a known gap until M6")]
fn sets_are_saved_from_the_selection_and_recalled_by_their_keys() {
    let mut rig = Rig::with_tracks("sets-keys", &["a", "b", "c", "d"]);
    let names = rig.track_names();
    select_rows(&mut rig, &[0, 1]);
    rig.key(Key::V, ALT_CMD);
    let first = format!("{} + {}", names[0], names[1]);
    assert_eq!(rows(&rig), 2);
    assert_eq!(said(&rig), format!("{first} / 2 hidden"));

    rig.key(Key::Num0, CTRL);
    select_rows(&mut rig, &[2]);
    rig.key(Key::V, ALT_CMD);
    assert_eq!(rows(&rig), 1);
    rig.key(Key::Num1, CTRL);
    assert_eq!(rows(&rig), 2);
    rig.key(Key::Num2, CTRL);
    assert_eq!(rows(&rig), 1);
    assert_eq!(rig.app.layout().headers[0].track, rig.track_ids()[2]);
    // ⌃3 names no set: nothing changes, and it says so.
    rig.key(Key::Num3, CTRL);
    assert_eq!(rows(&rig), 1);
    assert!(rig.app.message().contains("no visibility set \"3\""), "{}", rig.app.message());

    // Hiding on top of a set says it is changed.
    rig.key(Key::Num1, CTRL);
    select_rows(&mut rig, &[1]);
    rig.key(Key::H, CTRL);
    assert_eq!(said(&rig), format!("{first} · changed / 3 hidden"));
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "⌃H and ⌃1…9 are the command key's where Ctrl is it: a known gap until M6")]
fn sets_are_listed_in_the_palette_and_the_view_menu_by_name_with_their_keys() {
    let mut rig = Rig::with_tracks("sets-palette", &["a", "b", "c"]);
    select_rows(&mut rig, &[0]);
    rig.palette("Save a visibility set", &[]);
    rig.key(Key::Num0, CTRL);
    select_rows(&mut rig, &[1, 2]);
    rig.key(Key::V, ALT_CMD);
    assert_eq!(rows(&rig), 2);
    // Renamed in the palette: the set by its place, Tab, the name.
    for (place, name) in [("1", "Rhythm"), ("2", "Vocals")] {
        rig.palette("Rename a visibility set", &[]);
        rig.text(place);
        rig.key(Key::Tab, NONE);
        rig.text(name);
        rig.key(Key::Enter, NONE);
    }
    assert_eq!(said(&rig), "Vocals / 1 hidden");

    rig.palette("set rhythm", &[]);
    assert_eq!(rows(&rig), 1, "the line that shows Rhythm ran");
    assert_eq!(said(&rig), "Rhythm / 2 hidden");

    let view = rig.app.menus().into_iter().find(|m| m.title == "View").unwrap();
    let lines: Vec<(String, Option<String>)> = view
        .lines()
        .into_iter()
        .filter_map(|i| match i {
            moody_ui::MenuItem::Action { title, shortcut, .. } if title.starts_with("Show set") => {
                Some((title.clone(), shortcut.clone()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(lines, [("Show set “Rhythm”".into(), Some("⌃1".into())), ("Show set “Vocals”".into(), Some("⌃2".into()))]);

    // The actions that name a set offer them to choose from.
    rig.palette("Delete a visibility set", &["voc"]);
    let sets = &rig.app.session().project().props.sets;
    assert_eq!(sets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Rhythm"]);
}

#[test]
fn a_hidden_track_is_shown_again_by_name_from_the_palette() {
    let mut rig = Rig::with_tracks("show-one", &["a", "b", "c"]);
    let names = rig.track_names();
    rig.on_track(0, "track.hide", serde_json::json!({}));
    rig.on_track(2, "track.hide", serde_json::json!({}));
    assert_eq!(rows(&rig), 1);
    rig.palette("Show a hidden track", &[&names[2]]);
    assert_eq!(rows(&rig), 2);
    assert_eq!(said(&rig), "1 hidden");
}

#[test]
fn the_mixer_follows_what_is_hidden_and_a_folders_group_holds_what_is_left_of_it() {
    let mut rig = Rig::with_tracks("hide-mixer", &["a", "b", "c", "d"]);
    let ids = rig.track_ids();
    rig.app.session_mut().view_mut().selection.tracks = [ids[1], ids[2]].into();
    rig.app.session_mut().run("track.move_into", serde_json::json!({ "parent": ids[0].to_string() })).unwrap();
    rig.open_mixer();
    assert_eq!(rig.mixer().strips.len(), 5);
    rig.on_track(1, "track.hide", serde_json::json!({}));
    let mixer = rig.mixer();
    assert_eq!(mixer.strips.len(), 4, "a, c, d and the master");
    assert!(mixer.strip(Some(ids[1])).is_none());
    let (folder, group) = mixer.groups[0];
    assert_eq!(folder, ids[0]);
    assert!(group.contains_rect(rig.strip(0).rect) && group.contains_rect(rig.strip(2).rect));
    assert!(!group.intersects(rig.strip(3).rect));
    // A hidden folder takes its tracks with it, in the mixer as in the track list.
    rig.on_track(0, "track.hide", serde_json::json!({}));
    assert_eq!(rig.mixer().strips.len(), 2);
    assert!(rig.mixer().groups.is_empty());
    assert_eq!(rows(&rig), 1);
}

#[test]
fn a_hidden_track_inside_a_folder_and_folding_keep_out_of_each_others_way() {
    let mut rig = Rig::with_tracks("hide-folder", &["a", "b", "c", "d"]);
    let ids = rig.track_ids();
    rig.app.session_mut().view_mut().selection.tracks = [ids[1], ids[2]].into();
    rig.app.session_mut().run("track.move_into", serde_json::json!({ "parent": ids[0].to_string() })).unwrap();
    rig.on_track(2, "track.hide", serde_json::json!({}));
    assert_eq!(rows(&rig), 3, "a, b and d");
    rig.click(rig.triangle(0), NONE);
    assert_eq!(rows(&rig), 2, "folded");
    assert_eq!(said(&rig), "1 hidden", "folding hides nothing more");
    rig.click(rig.triangle(0), NONE);
    assert_eq!(rows(&rig), 3, "unfolded, c stays hidden");
}

#[test]
fn items_on_hidden_tracks_are_neither_selected_nor_dragged_onto() {
    let mut rig = Rig::with_tracks("hide-items", &["a", "b", "c"]);
    let ids = rig.track_ids();
    rig.key(Key::A, CMD);
    assert_eq!(rig.selected(), 3);
    rig.on_track(1, "track.hide", serde_json::json!({}));
    assert_eq!(rig.selected(), 2, "the hidden track's item is no longer selected");
    rig.key(Key::A, CMD);
    assert_eq!(rig.selected(), 2, "select all leaves the hidden track's item out");
    // A drag from a to the next row shown lands on c: the hidden b is not a row.
    rig.click(rig.at(1.0, 0, 0.6), NONE);
    rig.drag(rig.at(1.0, 0, 0.6), rig.at(1.0, 1, 0.6), NONE);
    assert_eq!(super::items_of(&rig, ids[2]), 2);
    assert_eq!(super::items_of(&rig, ids[1]), 1);
}

#[test]
#[cfg_attr(not(target_os = "macos"), ignore = "⌃H and ⌃1…9 are the command key's where Ctrl is it: a known gap until M6")]
fn what_is_hidden_and_the_set_shown_are_kept_with_the_project() {
    let test = "hide-kept";
    let mut rig = Rig::with_tracks(test, &["a", "b", "c"]);
    let ids = rig.track_ids();
    select_rows(&mut rig, &[0, 1]);
    rig.key(Key::V, ALT_CMD);
    rig.app.session_mut().run("set.rename", serde_json::json!({ "set": "1", "name": "Pair" })).unwrap();
    select_rows(&mut rig, &[1]);
    rig.key(Key::H, CTRL);
    rig.app.write();
    // The view is written once it has been still for a second.
    rig.wait(0.5);
    rig.wait(1.5);
    let store = rig.app.store().expect("the idea is saved").clone();
    assert!(!rig.app.session().dirty());

    let reopened = Rig::open(&format!("{test}-again"), vec![store.dir().to_path_buf()]);
    let view = reopened.app.session().view();
    assert_eq!(view.hidden, [ids[1], ids[2]].into());
    assert_eq!(reopened.app.session().project().props.sets[0].name, "Pair");
    assert_eq!(said(&reopened), "Pair · changed / 2 hidden");
}
