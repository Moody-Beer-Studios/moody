//! Layouts and the headers' sets (the design page's `model` and `headers`): a layout is a
//! name for what is open and where, chosen from the status line's chip; the headers show
//! one of three sets of pieces.

use crate::rig::*;
use eframe::egui::{Key, vec2};

impl Rig {
    /// The words of the status line's layout chip.
    fn chip(&self) -> Vec<String> {
        let chip = self.app.layout().status_piece("layout").expect("the status line has the layout chip");
        self.texts_in(chip)
    }

    /// Chooses the layout `name` from the chip's menu.
    fn choose_layout(&mut self, name: &str) {
        let chip = self.app.layout().status_piece("layout").unwrap();
        self.click(chip.center(), NONE);
        self.choose(name);
    }
}

#[test]
fn a_layout_puts_the_panels_where_it_says_says_changed_once_they_move_and_update_keeps_what_is_open() {
    let mut rig = Rig::with_tracks("layouts", &["bass", "keys"]);
    assert_eq!(rig.chip(), ["Layout"], "none chosen yet");

    // Edit: the Editor below and the Inspector at the left.
    rig.choose_layout("Edit");
    assert!(rig.app.editor_shown() && !rig.app.mixer_shown());
    assert!(rig.app.inspector_layout().is_some(), "the inspector is at the left");
    assert_eq!(rig.chip(), ["Edit"]);
    assert_eq!(rig.app.message(), "Layout: Edit");

    // Opening the mixer changes the window, not the layout.
    rig.open_mixer();
    assert_eq!(rig.chip(), ["Edit", "· changed"]);
    rig.look_at("chip", rig.app.layout().status_piece("layout").unwrap().expand(40.0));

    // Update keeps it; another layout and back again brings the mixer back.
    rig.click(rig.app.layout().status_piece("layout").unwrap().center(), NONE);
    assert_eq!(rig.menu_ids()[..3], ["view.layout", "view.layout", "view.layout"]);
    rig.look_at("menu", rig.app.context_menu_rect().unwrap().expand(12.0));
    rig.choose("Update “Edit”");
    assert_eq!(rig.chip(), ["Edit"]);
    assert_eq!(rig.app.message(), "Updated the layout “Edit”");
    let file = std::fs::read_to_string(rig.app.layouts_path()).expect("the layouts are written");
    assert!(file.contains("name = \"Edit\"\nheaders = \"record\"\nleft = \"inspector\"\nbelow = \"mixer\""), "{file}");

    rig.choose_layout("Mix");
    assert!(rig.app.mixer_shown() && rig.app.inspector_layout().is_none());
    assert_eq!(rig.app.header_set(), moody_ui::HeaderSet::Mix, "Mix has the mix headers");
    rig.choose_layout("Edit");
    assert!(rig.app.mixer_shown() && rig.app.inspector_layout().is_some());
    assert_eq!(rig.app.header_set(), moody_ui::HeaderSet::Record);
    assert_eq!(rig.chip(), ["Edit"]);
}

#[test]
fn save_layout_as_keeps_a_mixer_in_a_window_of_its_own_and_choosing_it_again_brings_the_window_back() {
    let mut rig = Rig::with_tracks("layouts-screens", &["bass"]);
    rig.own_windows();
    rig.choose_layout("Edit");
    rig.palette("Panel in a window of its own", &["mixer"]);
    assert_eq!(rig.windows(), ["Mixer"]);
    assert!(rig.app.editor_shown(), "the Editor stays below");
    rig.palette("Save layout as", &["Two screens"]);
    assert_eq!(rig.chip(), ["Two screens"]);

    rig.choose_layout("Record");
    assert!(rig.windows().is_empty(), "Record has the mixer below: {:?}", rig.windows());
    assert!(rig.app.mixer_shown() && !rig.app.editor_shown());
    rig.choose_layout("Two screens");
    assert_eq!(rig.windows(), ["Mixer"]);
    assert!(rig.app.editor_shown() && rig.app.lower_zone().is_some());

    // Deleted, it is gone from the menu and the window stays as it is.
    rig.click(rig.app.layout().status_piece("layout").unwrap().center(), NONE);
    rig.choose("Delete “Two screens”");
    assert_eq!(rig.chip(), ["Layout"]);
    assert_eq!(rig.windows(), ["Mixer"]);
    let file = std::fs::read_to_string(rig.app.layouts_path()).unwrap();
    assert!(!file.contains("Two screens") && file.contains("name = \"Mix\""), "{file}");
}

#[test]
fn the_headers_show_one_of_three_sets_chosen_from_a_headers_menu() {
    let mut rig = Rig::with_tracks("header-sets", &["bass", "keys"]);
    rig.record(0, 1.0, 3.0);
    let head = rig.head(1);
    assert!(head.input.is_some() && head.freeze.is_some() && head.pan.is_some() && head.format.is_some(), "{head:?}");

    // Mix: what the track sounds through, from the left; no input, freeze or format.
    rig.right_click(rig.head(1).name.center(), NONE);
    rig.choose("Headers show…");
    rig.text("mix");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.header_set(), moody_ui::HeaderSet::Mix);
    let head = rig.head(1);
    assert!(head.input.is_none() && head.freeze.is_none() && head.format.is_none(), "{head:?}");
    assert!(head.fx.unwrap().left() < head.pan.unwrap().left());
    assert!(head.fx.unwrap().left() - head.name.left() < 4.0, "the fx chip is first on the line");
    assert!(rig.head(0).takes.is_some(), "the takes control stays");
    rig.look_at("mix", rig.head(0).rect.union(rig.head(1).rect));

    // Compact: one line of M, S and R, the row as high as it was.
    let h = rig.head(1).rect.height();
    rig.palette("Headers show", &["compact"]);
    let head = rig.head(1);
    assert!(!head.two_lines && head.pan.is_none() && head.fx.is_none(), "{head:?}");
    assert!(head.buttons.is_some() && rig.head(0).takes.is_none());
    assert_eq!(head.rect.height(), h, "a set never changes a row's height");
    rig.look_at("compact", rig.head(0).rect.union(rig.head(1).rect));

    // It is a setting, kept as the others are.
    rig.right_click(rig.head(1).name.center(), NONE);
    rig.choose("Headers show…");
    rig.text("record");
    rig.key(Key::Enter, NONE);
    assert!(rig.head(1).input.is_some());
}

#[test]
fn the_mix_headers_have_volume_pan_sends_and_output_and_the_volume_is_dragged_as_one_undo_step() {
    let mut rig = Rig::with_tracks("mix-header-volume", &["bass", "keys"]);
    rig.palette("Headers show", &["mix"]);
    let head = rig.head(1);
    let [fx, volume, pan, sends, output] = [head.fx, head.volume, head.pan, head.sends, head.output].map(Option::unwrap);
    assert!(fx.right() <= volume.left() && volume.right() <= pan.left(), "{head:?}");
    assert!(pan.right() <= sends.left() && sends.right() <= output.left(), "{head:?}");
    assert!(output.right() <= head.rect.right(), "{head:?}");
    assert_eq!(rig.texts_in(volume), ["0.0"]);
    assert_eq!(rig.texts_in(output), ["→ Master"]);
    rig.look_at("mix", rig.head(0).rect.union(rig.head(1).rect));

    // Right is louder, as far as the drag goes; one step undoes it.
    rig.press(volume.center(), NONE);
    rig.move_to(volume.center() + vec2(6.0, 0.0), NONE);
    rig.move_to(volume.center() + vec2(12.0, 0.0), NONE);
    rig.look_at("held", rig.head(1).rect);
    rig.release(volume.center() + vec2(12.0, 0.0), NONE);
    let louder = rig.gain(1);
    assert!(louder > 0.0 && louder < 12.0, "{louder}");
    assert_eq!(rig.gain(0), 0.0);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.gain(1), 0.0, "the drag was one step");

    // ⇧ is finer; a double click puts it back at 0 dB, a single click does nothing.
    rig.drag(volume.center(), volume.center() + vec2(12.0, 0.0), SHIFT);
    let fine = rig.gain(1);
    assert!(fine > 0.0 && fine < louder, "{fine} against {louder}");
    rig.click(volume.center(), NONE);
    assert_eq!(rig.gain(1), fine);
    rig.double_click(volume.center());
    assert_eq!(rig.gain(1), 0.0);
}

#[test]
fn the_sends_chip_shows_the_tracks_path_and_the_output_asks_where_it_goes() {
    let mut rig = Rig::with_tracks("mix-header-sends", &["bass", "keys"]);
    let ids = rig.track_ids();
    rig.palette("Headers show", &["mix"]);
    // The path icon and a count: "+" while there are none.
    assert_eq!(rig.texts_in(rig.head(1).sends.unwrap()), ["+"]);
    rig.on_track(0, "send.add", serde_json::json!({ "to": ids[1].to_string() }));
    assert_eq!(rig.texts_in(rig.head(0).sends.unwrap()), ["1"]);
    rig.look_at("sends", rig.head(0).sends.unwrap().union(rig.head(1).sends.unwrap()).expand(6.0));
    rig.click(rig.head(1).sends.unwrap().center(), NONE);
    assert!(rig.app.mixer_shown(), "the mixer opens");
    let strips: Vec<_> = rig.mixer().strips.iter().map(|s| s.track).collect();
    assert_eq!(strips, [Some(ids[1]), None], "the path of keys: itself and the master");

    rig.click(rig.head(0).output.unwrap().center(), NONE);
    assert_eq!(rig.selected_track_ids(), [ids[0]]);
    let asks = rig.app.palette_rect().expect("the palette asks");
    assert!(rig.texts_in(asks).iter().any(|t| t.contains("Master")), "{:?}", rig.texts_in(asks));
}

#[test]
fn putting_back_the_built_in_layouts_brings_back_a_deleted_one_and_keeps_ones_own() {
    let mut rig = Rig::with_tracks("layouts-restore", &["bass"]);
    rig.choose_layout("Mix");
    rig.click(rig.app.layout().status_piece("layout").unwrap().center(), NONE);
    rig.choose("Delete “Mix”");
    rig.choose_layout("Edit");
    rig.open_mixer();
    rig.palette("Update the layout", &[]);
    rig.palette("Save layout as", &["Mine"]);

    rig.click(rig.app.layout().status_piece("layout").unwrap().center(), NONE);
    rig.look_at("menu", rig.app.context_menu_rect().unwrap().expand(12.0));
    rig.choose("Put back Record, Edit and Mix");
    assert_eq!(rig.app.message(), "Put back the layouts Record, Edit and Mix");
    let file = std::fs::read_to_string(rig.app.layouts_path()).unwrap();
    assert!(file.contains("name = \"Mix\"") && file.contains("name = \"Mine\""), "{file}");

    rig.choose_layout("Edit");
    assert!(!rig.app.mixer_shown(), "Edit is as it came again");
    rig.choose_layout("Mix");
    assert!(rig.app.mixer_shown());
}
