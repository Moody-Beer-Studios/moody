//! Comments in the window (O-1, step 3): pins on items and headers, and the conversation
//! that opens at a pin. None of it is an undo step.

use super::*;
use moody_model::{ConversationId, Target};
use moody_ui::{GlobalLane, PinOn};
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
    assert!(pins.len() == 1 && pins[0].on == PinOn::Header && head.rect.contains_rect(pins[0].rect));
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

/// The conversations of the project, in the order they were started.
fn all(rig: &Rig) -> Vec<moody_model::Conversation> {
    rig.app.session().comments().conversations().to_vec()
}

#[test]
fn a_comment_on_a_bar_brings_the_comments_lane_with_its_pole_pin_and_first_words() {
    let mut rig = Rig::new("comment-lane-bar");
    assert!(!rig.app.shown_lanes().has(GlobalLane::Comments), "hidden until a comment is on time");
    rig.stand_at(2.0);
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.selected(), 0, "nothing selected: the comment is on the bar at the playhead");
    rig.key(Key::C, ALT);
    assert!(rig.app.shown_lanes().has(GlobalLane::Comments), "it opens with the field");
    rig.text("Drums in a bar early");
    rig.key(Key::Enter, NONE);
    rig.key(Key::Escape, NONE);
    let c = &all(&rig)[0];
    assert!(matches!(c.on, Target::Bar { .. }));
    let lane = rig.app.layout().comments;
    let pins = rig.app.comment_pins();
    assert!(pins.len() == 1 && pins[0].on == PinOn::Lane && lane.contains_rect(pins[0].rect), "{pins:?} {lane:?}");
    assert!((pins[0].rect.left() - rig.in_comments(2.0).x).abs() < 2.0, "the pin is at its bar");
    let words = rig.texts_in(lane).join(" ");
    assert!(words.contains("Drums in a bar"), "{words}");
    // A click on its pin opens it, and leaves the playhead where it is.
    rig.click(rig.in_comments(4.0), NONE);
    let cursor = rig.cursor();
    rig.click(pins[0].rect.center(), NONE);
    assert_eq!(open(&rig).and_then(|l| l.conversation), Some(c.id));
    assert_eq!(rig.cursor(), cursor);
}

#[test]
fn a_double_click_in_the_comments_lane_opens_one_on_that_place_or_on_the_range_it_is_in() {
    let mut rig = Rig::new("comment-lane-double");
    rig.palette("Show or hide a global lane", &["comments"]);
    assert!(rig.app.shown_lanes().has(GlobalLane::Comments));
    let cursor = rig.cursor();
    rig.double_click(rig.in_comments(3.0));
    assert!(open(&rig).is_some_and(|l| l.conversation.is_none()), "a new one, before its first message");
    assert_eq!(rig.cursor(), cursor, "the playhead goes back to where the first click found it");
    rig.text("Here");
    rig.key(Key::Enter, NONE);
    rig.key(Key::Escape, NONE);
    let tempo = rig.app.session().project().props.tempo.clone();
    assert_eq!(all(&rig)[0].on, Target::Bar { at: moody_core::ticks_at(&tempo, 3.0) });

    rig.app.session_mut().run("range.set", json!({ "start": 4.0, "end": 6.0 })).unwrap();
    rig.double_click(rig.in_comments(5.0));
    rig.text("This stretch");
    rig.key(Key::Enter, NONE);
    rig.key(Key::Escape, NONE);
    let (start, end) = (moody_core::ticks_at(&tempo, 4.0), moody_core::ticks_at(&tempo, 6.0));
    assert_eq!(all(&rig)[1].on, Target::Stretch { start, end });
    assert_eq!(rig.app.comment_pins().iter().filter(|p| p.on == PinOn::Lane).count(), 2);
    assert!(rig.texts_in(rig.app.layout().comments).join(" ").contains("This stretch"));
}

#[test]
fn add_comment_from_the_comments_lanes_menu_is_on_the_place_clicked() {
    let mut rig = Rig::new("comment-lane-menu");
    rig.palette("Show or hide a global lane", &["comments"]);
    rig.right_click(rig.in_comments(5.0), NONE);
    assert!(rig.menu_ids().contains(&"comment.add"), "{:?}", rig.menu_ids());
    rig.choose("Add comment");
    rig.text("From the menu");
    rig.key(Key::Enter, NONE);
    let tempo = rig.app.session().project().props.tempo.clone();
    let at = match all(&rig)[0].on {
        Target::Bar { at } => moody_core::secs_at(&tempo, at),
        ref other => panic!("{other:?}"),
    };
    assert!((at - 5.0).abs() < 0.3, "{at}");
}

#[test]
fn a_comment_on_a_section_has_its_pin_at_the_sections_end() {
    let mut rig = Rig::new("comment-section");
    rig.app.session_mut().run("section.add", json!({ "at_bar": 2 })).unwrap();
    let id = rig.app.session().project().props.sections[0].id;
    rig.app.session_mut().run("comment.add", json!({ "text": "Too long", "on": "section", "id": id.to_string() })).unwrap();
    rig.key(Key::Escape, NONE);
    let pins = rig.app.comment_pins();
    let block = rig.section_rect(&rig.app.session().project().props.sections[0].name.clone());
    assert!(pins.len() == 1 && pins[0].on == PinOn::Section, "{pins:?}");
    assert!(block.expand(1.0).contains_rect(pins[0].rect) && pins[0].rect.center().x > block.center().x, "{pins:?} {block:?}");
    assert!(pins[0].rect.right() <= block.right() - 6.0, "the last points still resize the section");
    rig.click(pins[0].rect.center(), NONE);
    assert!(open(&rig).is_some_and(|l| l.conversation.is_some()));
    assert!(rig.app.session().view().selection.items.is_empty());
}

#[test]
fn next_comment_brings_a_hidden_comments_lane_back() {
    let mut rig = Rig::new("comment-lane-next");
    rig.app.session_mut().run("comment.add", json!({ "text": "Late", "on": "bar", "seconds": 6.0 })).unwrap();
    rig.key(Key::Escape, NONE);
    assert!(rig.app.shown_lanes().has(GlobalLane::Comments), "opened, its lane came");
    rig.palette("Show or hide a global lane", &["comments"]);
    assert!(!rig.app.shown_lanes().has(GlobalLane::Comments));
    rig.app.session_mut().run("cursor.set", json!({ "seconds": 0.0 })).unwrap();
    rig.palette("Next comment", &[]);
    assert!(rig.app.shown_lanes().has(GlobalLane::Comments));
    assert!(open(&rig).is_some_and(|l| l.conversation.is_some()));
}
