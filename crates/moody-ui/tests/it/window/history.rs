//! The History window (the design page's `history`): every step of the undo history, the
//! state the project is in lit, the redo side after it, and a click to go to any of them.

use crate::rig::*;
use eframe::egui::Key;
use moody_ui::HistoryRow;
use serde_json::json;

/// Opens the window with ⌥⌘Z on a track panned four times: five steps with the track added.
fn panned(test: &str) -> Rig {
    let mut rig = Rig::with_tracks(test, &["Bass"]);
    let id = rig.track_ids()[0];
    let session = rig.app.session_mut();
    session.view_mut().selection.tracks.insert(id);
    for pan in [0.1, 0.2, 0.3, 0.4] {
        session.run("track.set_pan", json!({ "pan": pan })).unwrap();
    }
    rig.key(Key::Z, CMD | ALT);
    assert!(rig.app.history_shown());
    rig
}

fn pan(rig: &Rig) -> f64 {
    rig.tracks()[0].props.pan
}

fn row(rig: &Rig, row: HistoryRow) -> eframe::egui::Rect {
    rig.app.history_layout().and_then(|l| l.row(row)).unwrap_or_else(|| panic!("no row {row:?}"))
}

#[test]
fn the_window_lists_every_step_and_a_click_goes_back_or_forward_to_one() {
    let mut rig = panned("history-window");
    let (total, done) = rig.app.session().history_len();
    assert_eq!(done, total);
    let layout = rig.app.history_layout().expect("shown");
    assert!(rig.texts_in(row(&rig, HistoryRow::Start)).iter().any(|t| t.starts_with("Opened ")));
    let last = rig.texts_in(row(&rig, HistoryRow::Step(total)));
    assert!(last.iter().any(|t| t.contains("Bass")), "the line names the track it touched: {last:?}");
    assert!(rig.texts_in(layout.foot).iter().any(|t| t.starts_with(&format!("{total} steps · "))));
    rig.look("present-at-the-end");

    // Three up is three undos, each still a step of redo.
    rig.click(row(&rig, HistoryRow::Step(total - 3)).center(), NONE);
    assert_eq!(rig.app.session().history_len(), (total, total - 3));
    assert_eq!(pan(&rig), 0.1);
    assert!(rig.status().iter().any(|m| m.contains("3 steps undone")), "{:?}", rig.status());
    rig.look("back-three");
    // A dim line below is redone, and ⌘Z agrees with where it went.
    rig.click(row(&rig, HistoryRow::Step(total - 1)).center(), NONE);
    assert_eq!(pan(&rig), 0.3);
    rig.key(Key::Z, CMD);
    assert_eq!(pan(&rig), 0.2);
    // The first line is the project as it was opened.
    rig.click(row(&rig, HistoryRow::Start).center(), NONE);
    assert_eq!(rig.app.session().history_len().1, 0);
    assert!(rig.tracks().is_empty(), "the track came with the first step");
}

#[test]
fn a_new_step_made_back_in_time_drops_the_dim_lines() {
    let mut rig = panned("history-new-step");
    let (total, _) = rig.app.session().history_len();
    rig.click(row(&rig, HistoryRow::Step(total - 2)).center(), NONE);
    rig.app.session_mut().run("track.set_pan", json!({ "pan": -0.5 })).unwrap();
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.session().history_len(), (total - 1, total - 1));
    let layout = rig.app.history_layout().expect("shown");
    assert!(layout.row(HistoryRow::Step(total)).is_none());
}

#[test]
fn where_the_project_was_saved_is_a_line_that_goes_back_to_it() {
    let mut rig = panned("history-saved");
    let (total, _) = rig.app.session().history_len();
    rig.app.session_mut().mark_saved();
    rig.app.session_mut().run("track.set_pan", json!({ "pan": -0.5 })).unwrap();
    rig.frame(vec![], NONE);
    let saved = row(&rig, HistoryRow::Saved(total));
    assert!(rig.texts_in(saved).iter().any(|t| t.starts_with("Saved ")));
    assert!(saved.top() >= row(&rig, HistoryRow::Step(total)).bottom() - 0.5, "under the step it follows");
    rig.look("saved");
    rig.click(saved.center(), NONE);
    assert_eq!(rig.app.session().history_len(), (total + 1, total));
    assert_eq!(pan(&rig), 0.4);
}

#[test]
fn the_status_lines_undo_list_ends_with_the_whole_history_and_the_window_keeps_to_its_room() {
    let mut rig = panned("history-room");
    rig.key(Key::Z, CMD | ALT);
    assert!(!rig.app.history_shown(), "its key hides it again");
    rig.app.run_menu("view.toggle_history");
    rig.frame(vec![], NONE);
    assert!(rig.app.history_shown());
    rig.task_keeps_to_its_room("Undo history", "the history");
}
