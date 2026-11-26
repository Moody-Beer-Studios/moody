//! Comments in the window (O-1, step 3): pins on items and headers, and the conversation
//! that opens at a pin. None of it is an undo step.

use super::*;
use moody_model::{ConversationId, Target};
use serde_json::json;

/// A new conversation on the item of the first track, sent: its id.
fn comment_on_first_item(rig: &mut Rig, text: &str) -> ConversationId {
    rig.click(rig.at(1.0, 0, 0.6), NONE);
    rig.key(Key::C, ALT);
    rig.text(text);
    rig.key(Key::Enter, NONE);
    rig.app.session().view().conversation.expect("it stays open once sent")
}

fn open(rig: &Rig) -> Option<moody_ui::ConversationLayout> {
    rig.app.conversation_layout()
}

#[test]
fn alt_c_with_one_item_selected_a_line_and_enter_leave_one_open_conversation_on_it_and_no_undo_step() {
    let mut rig = Rig::new("comment-alt-c");
    rig.click(rig.at(1.0, 0, 0.6), NONE);
    let item = rig.items(0)[0].id;
    let undo = rig.undo_title();
    rig.key(Key::C, ALT);
    let new = open(&rig).expect("the field opens at once");
    assert_eq!(new.conversation, None, "nothing exists until it is sent");
    assert!(rig.app.session().comments().conversations().is_empty());
    rig.text("Breath at the end");
    rig.key(Key::Enter, NONE);

    let all = rig.app.session().comments().conversations();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].on, Target::Items { items: vec![item] });
    assert!(all[0].is_open());
    assert_eq!(open(&rig).and_then(|l| l.conversation), Some(all[0].id), "it stays open, for an answer");
    assert_eq!(rig.undo_title(), undo, "a comment is not an undo step");
    assert_eq!(rig.app.message(), "Comment on comment-alt-c-one");
    // Its pin is in the item's lower right corner.
    let pins = rig.app.comment_pins();
    let body = rig.item_rect(0, 0);
    assert!(pins.len() == 1 && body.contains_rect(pins[0].rect) && pins[0].rect.center().x > body.center().x, "{pins:?}");
    let layout = open(&rig).unwrap();
    assert!(rig.texts_in(layout.rect).iter().any(|t| t == "Breath at the end"));
    // The field is empty again; what was sent is a line of the file.
    rig.text("And the click");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.session().comments().conversations()[0].messages.len(), 2);
}

#[test]
fn a_click_on_its_pin_with_the_split_tool_opens_it_and_splits_nothing() {
    let mut rig = Rig::new("comment-pin-split");
    let id = comment_on_first_item(&mut rig, "Too loud");
    let close = open(&rig).unwrap().close;
    rig.click(close.center(), NONE);
    assert!(open(&rig).is_none(), "the cross closes it");
    rig.key(Key::Num3, NONE);
    let items = rig.items(0).len();
    let pin = rig.app.comment_pins()[0].rect.center();
    rig.click(pin, NONE);
    assert_eq!(open(&rig).and_then(|l| l.conversation), Some(id));
    assert_eq!(rig.items(0).len(), items, "the Split tool split nothing");
    assert_eq!(rig.selected(), 1, "it selects nothing: the item selected before stays the selection");
}

#[test]
fn resolve_takes_the_pin_away_and_the_conversation_stays() {
    let mut rig = Rig::new("comment-resolve");
    let id = comment_on_first_item(&mut rig, "Fix the fade");
    let resolve = open(&rig).and_then(|l| l.resolve).expect("an existing one has Resolve");
    rig.click(resolve.center(), NONE);
    assert!(open(&rig).is_none(), "it closes");
    assert!(rig.app.comment_pins().is_empty(), "and its pin goes");
    let c = rig.app.session().comments().conversation(id).expect("it stays");
    assert!(!c.is_open());
}

#[test]
fn escape_before_the_first_message_leaves_nothing_and_a_press_beside_keeps_what_was_typed() {
    let mut rig = Rig::new("comment-escape");
    rig.click(rig.at(1.0, 0, 0.6), NONE);
    rig.key(Key::C, ALT);
    rig.text("Never mind");
    rig.key(Key::Escape, NONE);
    assert!(open(&rig).is_none());
    assert!(rig.app.session().comments().conversations().is_empty());
    assert_eq!(rig.selected(), 1, "Escape closed the field and left the selection");

    let id = comment_on_first_item(&mut rig, "First");
    rig.text("half a rep");
    // A press beside it closes it, and goes on to what it lands on: the playhead.
    let ruler = pos2(rig.at(0.2, 0, 0.0).x, rig.app.layout().ruler.center().y);
    assert!(!open(&rig).unwrap().rect.contains(ruler));
    rig.click(ruler, NONE);
    assert!(open(&rig).is_none());
    assert!((rig.app.session().view().cursor - 0.2).abs() < 0.05, "the press went on to the ruler");
    rig.click(rig.app.comment_pins()[0].rect.center(), NONE);
    assert_eq!(open(&rig).and_then(|l| l.conversation), Some(id));
    rig.text("ly");
    rig.key(Key::Enter, NONE);
    let texts: Vec<String> =
        rig.app.session().comments().conversation(id).unwrap().messages.iter().map(|m| m.text.clone()).collect();
    assert_eq!(texts, ["First", "half a reply"]);
}

#[test]
fn a_comment_on_a_track_has_its_pin_after_the_name_and_the_name_gives_way() {
    let mut rig = Rig::new("comment-track");
    let track = rig.track_ids()[1];
    let name = rig.head(1).name;
    rig.app.session_mut().run("comment.add", json!({ "text": "Retune", "on": "track", "id": track.to_string() })).unwrap();
    rig.key(Key::Escape, NONE);
    let head = rig.head(1);
    let room = head.comments.expect("the header has room for the pin");
    assert!(head.name.right() < name.right() && head.name.right() <= room.left());
    let pins = rig.app.comment_pins();
    assert!(pins.len() == 1 && pins[0].header && head.rect.contains_rect(pins[0].rect));
    rig.click(pins[0].rect.center(), NONE);
    assert!(open(&rig).is_some_and(|l| l.conversation.is_some()));
    assert!(!rig.selected_track_ids().contains(&track), "it selects no track");
}

#[test]
fn the_lines_go_into_the_project_folder_once_it_has_one() {
    let mut rig = Rig::new("comment-file");
    comment_on_first_item(&mut rig, "Keep this");
    rig.key(Key::Escape, NONE);
    rig.key(Key::S, CMD);
    let store = rig.app.store().expect("saved, it has a folder").clone();
    rig.frame(vec![], NONE);
    let read = store.read_comments().unwrap();
    assert_eq!(read.conversations().len(), 1);
    assert_eq!(read.conversations()[0].messages[0].text, "Keep this");
    assert!(read.name(read.conversations()[0].by).is_some_and(|n| !n.is_empty()), "the author has a name");
}

#[test]
fn the_name_in_the_settings_is_the_one_a_comment_carries() {
    let test = "comment-name";
    let files = vec![wav(&format!("{test}-one.wav"))];
    let mut rig = Rig::open_with_files(test, files, None, Some("comment_name = \"Ann\"\n"));
    let id = comment_on_first_item(&mut rig, "Mine");
    let comments = rig.app.session().comments();
    let by = comments.conversation(id).unwrap().messages[0].by;
    assert_eq!(comments.name(by), Some("Ann"));
    assert!(rig.texts_in(open(&rig).unwrap().messages).contains(&"Ann".to_string()));
}
