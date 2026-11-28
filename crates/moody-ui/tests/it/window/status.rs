//! The status line's clicks (the design page's `status`): the message's history, the undo
//! history and the plug-ins loading.

use crate::rig::*;
use eframe::egui::Key;
use serde_json::json;

fn titles(rig: &Rig) -> Vec<String> {
    let lines = rig.app.context_menu().expect("a menu is open");
    let title = |line: &moody_ui::MenuItem| match line {
        moody_ui::MenuItem::Action { title, .. } => Some(title.clone()),
        _ => None,
    };
    lines.iter().filter_map(title).collect()
}

#[test]
fn a_click_on_the_message_lists_the_last_messages_newest_first() {
    let mut rig = Rig::with_tracks("status-messages", &["vocal"]);
    // Loop with no range says so; so does a click on the loop button.
    rig.key(Key::L, NONE);
    let first = rig.app.message().to_string();
    assert!(!first.is_empty());
    rig.key(Key::N, NONE);
    let second = rig.app.message().to_string();
    assert!(!second.is_empty() && second != first, "{first} / {second}");
    let line = rig.app.layout().status;
    let at = eframe::egui::pos2(line.left() + 200.0, line.center().y);
    rig.click(at, NONE);
    assert_eq!(titles(&rig), [second.clone(), first]);
    assert!(rig.menu_ids().iter().all(|id| id.is_empty()), "lines that only say");
    // Choosing one runs nothing and closes the menu.
    rig.choose(&second);
    assert!(rig.app.context_menu().is_none());
}

#[test]
fn a_click_on_the_last_undo_step_lists_the_history_and_a_line_takes_back_to_it() {
    let mut rig = Rig::with_tracks("status-undo", &["vocal"]);
    let before = rig.app.session().undo_titles().len();
    rig.on_track(0, "track.rename", json!({ "name": "lead" }));
    rig.on_track(0, "track.toggle_mute", json!({}));
    rig.on_track(0, "track.set_colour", json!({ "colour": "#ff0000" }));
    let steps: Vec<String> = rig.app.session().undo_titles().iter().map(|t| format!("Undo {t}")).collect();
    assert_eq!(steps.len(), before + 3);
    let piece = rig.app.layout().status_piece("undo").expect("the last undo step is on the line");
    rig.click(piece.center(), NONE);
    assert_eq!(titles(&rig), steps, "the next first");
    // The second line takes back two steps: the colour and the mute; the name stays.
    rig.choose(&steps[1]);
    assert_eq!(rig.app.session().undo_titles().len(), before + 1);
    assert_eq!(rig.tracks()[0].props.name, "lead");
    assert!(!rig.tracks()[0].props.mute);
    // Redo brings them back one by one.
    rig.key(Key::Z, CMD | SHIFT);
    assert!(rig.tracks()[0].props.mute);
}
