//! The chip in a track's header and the list of its fx (the design page's `plugins`).

use crate::rig::*;
use eframe::egui::{Key, vec2};
use serde_json::json;

#[test]
fn the_headers_chip_counts_the_fx_and_its_list_bypasses_them_opens_their_windows_and_adds_one() {
    let mut rig = Rig::with_tracks("fx-list", &["vocal", "keys"]);
    let ids = rig.track_ids();
    let chip = |rig: &Rig, row: usize| rig.head(row).fx.expect("the header has no fx chip");
    assert_eq!(rig.texts_in(chip(&rig, 0)), ["fx+"]);
    rig.on_track(0, "fx.add", json!({ "kind": "compressor" }));
    rig.on_track(0, "fx.add", json!({ "kind": "eq" }));
    assert_eq!(rig.texts_in(chip(&rig, 0)), ["fx2"]);
    assert_eq!(rig.texts_in(chip(&rig, 1)), ["fx+"]);
    let fx = |rig: &Rig, n: usize| rig.tracks()[0].props.fx[n].clone();

    // The chip of a track that is not selected selects it and opens its list: empty, but for Add fx.
    rig.click(chip(&rig, 1).center(), NONE);
    assert_eq!(rig.selected_track_ids(), [ids[1]]);
    let list = rig.app.fx_list_layout().expect("the list is open");
    assert_eq!((list.track, list.rows.len()), (ids[1], 0));
    let mut texts = rig.texts_in(list.rect);
    texts.sort();
    assert_eq!(texts, ["+", "Add fx", "fx-list-keys · fx chain", "palette"]);
    assert!(list.rect.top() > chip(&rig, 1).bottom(), "it hangs under the chip");
    // The chip again closes it.
    rig.click(chip(&rig, 1).center(), NONE);
    assert!(rig.app.fx_list_layout().is_none());

    // The vocal's: a line for each fx.
    rig.click(chip(&rig, 0).center(), NONE);
    let list = rig.app.fx_list_layout().unwrap();
    assert_eq!(list.rows.iter().map(|row| row.fx).collect::<Vec<_>>(), [fx(&rig, 0).id, fx(&rig, 1).id]);
    // What is under the list is drawn too, and covered: only the list's own lines are asked for.
    let texts = rig.texts_in(list.rect);
    for line in ["fx-list-vocal · fx chain", "Compressor", "EQ", "built-in", "Add fx", "palette"] {
        assert!(texts.iter().any(|t| t == line), "{line}: {texts:?}");
    }
    rig.look_at("list", list.rect.union(rig.head(0).rect).expand(6.0));
    // The dot bypasses, as one edit, and the list stays.
    rig.click(list.rows[0].dot.center(), NONE);
    assert!(fx(&rig, 0).bypass && !fx(&rig, 1).bypass);
    assert!(rig.app.fx_list_layout().is_some());
    rig.key(Key::Z, CMD);
    assert!(!fx(&rig, 0).bypass);
    // The name opens the fx's window, and the list is gone.
    rig.click(list.rows[1].rect.center(), NONE);
    assert_eq!(rig.app.fx_windows(), [fx(&rig, 1).id]);
    assert!(rig.app.fx_list_layout().is_none());

    // Escape closes it; so does a press beside it, which goes on to what it lands on.
    rig.click(chip(&rig, 0).center(), NONE);
    rig.key(Key::Escape, NONE);
    assert!(rig.app.fx_list_layout().is_none());
    assert_eq!(rig.selected_track_ids(), [ids[0]], "Escape closed the list and nothing more");
    rig.click(chip(&rig, 0).center(), NONE);
    let beside = rig.head(1).name.left_center() + vec2(6.0, 0.0);
    assert!(!rig.app.fx_list_layout().unwrap().rect.contains(beside));
    rig.click(beside, NONE);
    assert!(rig.app.fx_list_layout().is_none());
    assert_eq!(rig.selected_track_ids(), [ids[1]]);

    // Add fx asks in the palette and adds to that track's chain, whatever is selected.
    rig.click(chip(&rig, 0).center(), CMD);
    assert!(rig.app.fx_list_layout().is_none(), "with ⌘ the chip only selects");
    rig.click(chip(&rig, 0).center(), NONE);
    let list = rig.app.fx_list_layout().unwrap();
    rig.click(list.add.center(), NONE);
    assert!(rig.app.fx_list_layout().is_none());
    rig.text("Reverb");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.tracks()[0].props.fx.len(), 3);
    assert_eq!(rig.texts_in(chip(&rig, 0)), ["fx3"]);
    assert_eq!(rig.tracks()[1].props.fx.len(), 0);
}

#[test]
fn the_cross_at_the_end_of_a_line_in_the_headers_list_removes_that_fx_and_the_list_stays() {
    let mut rig = Rig::with_tracks("fx-list-remove", &["vocal"]);
    rig.on_track(0, "fx.add", json!({ "kind": "compressor" }));
    rig.on_track(0, "fx.add", json!({ "kind": "eq" }));
    let chain = |rig: &Rig| rig.tracks()[0].props.fx.iter().map(|slot| slot.id).collect::<Vec<_>>();
    let before = chain(&rig);
    rig.click(rig.head(0).fx.unwrap().center(), NONE);
    let list = rig.app.fx_list_layout().unwrap();
    // The cross sits at the end of the line, after its tag.
    let row = &list.rows[0];
    assert!(row.rect.contains_rect(row.remove) && row.remove.center().x > row.rect.center().x);
    let tag = rig.texts_in(row.rect).into_iter().find(|t| t == "built-in");
    assert!(tag.is_some());
    rig.move_to(row.rect.center(), NONE);
    rig.look_at("cross", list.rect.expand(6.0));

    rig.click(row.remove.center(), NONE);
    assert_eq!(chain(&rig), [before[1]]);
    let list = rig.app.fx_list_layout().expect("the list stays open");
    assert_eq!(list.rows.len(), 1);
    assert_eq!(rig.texts_in(rig.head(0).fx.unwrap()), ["fx1"]);
    // One undo step brings it back.
    rig.key(Key::Z, CMD);
    assert_eq!(chain(&rig), before);
}
