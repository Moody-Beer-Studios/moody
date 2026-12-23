//! The mixer and the Editor in windows of their own (the design page's `lower`).

use crate::rig::*;
use eframe::egui::{Key, Rect, pos2, vec2};

#[test]
fn the_mixer_in_a_window_of_its_own_is_the_same_panel_with_its_own_pointer_and_the_apps_keys() {
    let mut rig = Rig::with_tracks("panel-window", &["bass", "keys"]);
    rig.own_windows();
    rig.open_mixer();
    assert!(rig.windows().is_empty());

    // The button before the cross: the mixer leaves, and the zone shows the Editor.
    rig.click(rig.mixer().window.center(), NONE);
    assert_eq!(rig.windows(), ["Mixer"]);
    assert!(rig.app.mixer_shown() && rig.app.editor_shown());
    let zone = rig.app.lower_zone().expect("the zone stays open");
    assert!(rig.texts_in(zone).iter().any(|t| t.starts_with("Select an item to edit it")), "{:?}", rig.texts_in(zone));
    rig.look_at("status", rig.app.layout().status);

    // In its window it fills the window, has its line and no edge to drag.
    rig.enter("Mixer");
    let mixer = rig.mixer();
    assert_eq!(mixer.zone.size(), rig.window_size());
    assert!(!mixer.grip().is_positive());
    assert_eq!(rig.texts_in(mixer.line), ["Shown", "Path"]);
    assert_eq!(mixer.strips.len(), 3);
    rig.look("mixer-window");

    // A fader dragged there is one edit, and ⌘Z typed there undoes it.
    let strip = rig.strip(0);
    let before = rig.gain(0);
    rig.drag(rig.fader_cap(&strip, before), rig.fader_cap(&strip, -12.0), NONE);
    assert!((rig.gain(0) + 12.0).abs() < 0.6, "{}", rig.gain(0));
    rig.key(Key::Z, CMD);
    rig.frame(vec![], NONE);
    assert_eq!(rig.gain(0), before, "the key typed in the mixer's window is the app's");

    // A strip's menu opens in that window, and a line of it acts.
    rig.right_click(rig.strip(1).name.center(), NONE);
    assert!(rig.menu_ids().contains(&"view.show_path"), "{:?}", rig.menu_ids());
    rig.choose("Show its path in the mixer");
    assert!(rig.app.context_menu().is_none());
    assert_eq!(rig.texts_in(rig.mixer().line), ["Shown", "Path", "of panel-window-keys"]);
    // A menu open there is closed by a press in the main window.
    rig.right_click(rig.strip(1).name.center(), NONE);
    assert!(rig.app.context_menu().is_some());
    rig.leave();
    rig.click(rig.app.layout().status.center(), NONE);
    rig.frame(vec![], NONE);
    assert!(rig.app.context_menu().is_none(), "a press in another window closes the menu");

    // Its key hides and shows the window; the zone keeps the Editor.
    rig.key(Key::Num1, CMD);
    assert!(rig.windows().is_empty() && !rig.app.mixer_shown() && rig.app.editor_shown());
    rig.key(Key::Num1, CMD);
    assert_eq!(rig.windows(), ["Mixer"]);
    // The window's own close button hides the panel, and the key opens the window again.
    rig.close_second_window("Mixer");
    assert!(rig.windows().is_empty() && !rig.app.mixer_shown());
    rig.key(Key::Num1, CMD);
    assert_eq!(rig.windows(), ["Mixer"], "the window again, not the dock");
    assert!(rig.app.editor_shown());

    // The cross in its line hides it too; the status line's button shows it.
    rig.enter("Mixer");
    rig.click(rig.mixer().close.center(), NONE);
    rig.leave();
    assert!(rig.windows().is_empty());
    rig.click(rig.app.layout().status_mixer.unwrap().center(), NONE);
    assert_eq!(rig.windows(), ["Mixer"]);

    // Back into the main window: in place of the Editor, and the window is gone.
    rig.enter("Mixer");
    rig.click(rig.mixer().window.center(), NONE);
    rig.window = None;
    rig.frame(vec![], NONE);
    assert!(rig.windows().is_empty());
    assert!(rig.app.mixer_shown() && !rig.app.editor_shown());
    assert!(rig.mixer().grip().is_positive());
    assert_eq!(rig.app.lower_zone(), Some(rig.mixer().zone));
    assert_eq!(rig.undo_title(), Some("Import audio".into()), "none of it is an edit");
}

#[test]
fn the_editor_goes_to_a_window_from_the_palette_and_where_the_windows_are_is_kept_with_the_view() {
    let test = "panel-window-kept";
    Rig::windows_from_the_start();
    let mut rig = Rig::with_tracks(test, &["bass", "keys"]);
    rig.open_mixer();
    rig.palette("Panel in a window of its own", &["Editor"]);
    assert_eq!(rig.windows(), ["Editor"]);
    assert!(rig.app.mixer_shown() && rig.app.editor_shown(), "the mixer keeps the zone");
    rig.enter("Editor");
    assert_eq!(rig.editor().zone.size(), rig.window_size());
    assert!(rig.texts().iter().any(|(_, t)| t.starts_with("Select an item to edit it")));
    rig.leave();
    // Both out: the zone is empty.
    rig.palette("Panel in a window of its own", &["Mixer"]);
    assert_eq!(rig.windows(), ["Editor", "Mixer"]);
    assert!(rig.app.lower_zone().is_none());
    rig.place_window("Mixer", pos2(-1200.0, 90.0), vec2(1000.0, 620.0));
    rig.enter("Mixer");
    assert_eq!(rig.mixer().zone.size(), vec2(1000.0, 620.0), "a tall window has long faders");
    rig.leave();
    rig.key(Key::Num2, CMD);
    assert_eq!(rig.windows(), ["Mixer"], "the Editor's window is hidden");
    rig.wait(2.0);
    rig.app.write();
    let document = rig.app.store().unwrap().document();
    drop(rig);

    let mut rig = Rig::reopen(test, &document);
    assert_eq!(rig.windows(), ["Mixer"]);
    assert_eq!(rig.window_size(), vec2(1440.0, 900.0));
    rig.enter("Mixer");
    assert_eq!(rig.window_size(), vec2(1000.0, 620.0));
    rig.leave();
    rig.key(Key::Num2, CMD);
    assert_eq!(rig.windows(), ["Mixer", "Editor"], "the Editor is still a window");
    rig.palette("Panel back into the main window", &["Editor"]);
    assert_eq!(rig.windows(), ["Mixer"]);
    assert!(rig.app.lower_zone().is_some() && rig.app.editor_shown());
}

#[test]
fn where_the_system_gives_no_second_window_a_panel_stays_in_the_main_one() {
    let mut rig = Rig::with_tracks("panel-window-none", &["bass"]);
    rig.open_mixer();
    rig.click(rig.mixer().window.center(), NONE);
    assert!(rig.app.message().starts_with("No second window here"), "{}", rig.app.message());
    assert_eq!(rig.app.lower_zone(), Some(rig.mixer().zone));
}

#[test]
fn where_the_main_window_draws_its_title_bar_a_panels_window_has_the_same_bar_with_its_title() {
    let mut rig = Rig::with_tracks("panel-window-bar", &["bass"]);
    rig.app.set_title_bar(true);
    rig.own_windows();
    rig.open_mixer();
    rig.click(rig.mixer().window.center(), NONE);
    rig.enter("Mixer");
    let size = rig.window_size();
    let mixer = rig.mixer();
    let top = mixer.zone.top();
    assert!(top >= 27.0, "the mixer is under the bar, at {top}");
    assert_eq!(mixer.zone.height(), size.y - top);
    let bar = Rect::from_min_max(pos2(0.0, 0.0), pos2(size.x, top));
    assert_eq!(rig.texts_in(bar), ["Mixer"]);
    rig.look_at("bar", bar.with_max_y(top + 40.0));
    // A press there moves the window, as the main one's bar does; the mixer still works.
    rig.press(bar.center(), NONE);
    rig.click(rig.strip(0).name.center(), NONE);
    rig.leave();

    // Without the bar, as off macOS, the mixer fills its window and its line ends with the
    // cross, the window button before it.
    rig.app.set_title_bar(false);
    rig.enter("Mixer");
    assert_eq!(rig.mixer().zone.top(), 0.0);
    rig.look_at("line-end-cross", rig.mixer().close.expand2(vec2(40.0, 6.0)));
    rig.leave();

    // With the bar the close light closes the window: the line has no cross, and the
    // window button takes its place at the end, putting the mixer back.
    rig.app.set_title_bar(true);
    rig.enter("Mixer");
    let end = rig.mixer().window;
    assert!(!rig.mixer().close.is_positive() && rig.mixer().line.right() - end.right() < 1.0);
    rig.look_at("line-end", end.expand2(vec2(40.0, 6.0)));
    rig.click(end.center(), NONE);
    rig.leave();
    assert!(rig.windows().is_empty(), "{:?}", rig.windows());
    assert!(rig.app.mixer_shown());
}

/// The first text drawn in `line` right of its cross, which stands at its start.
fn after_the_cross(rig: &Rig, line: Rect, close: Rect) -> f32 {
    assert!(close.is_positive() && close.left() - line.left() < 10.0, "{close:?} starts {line:?}");
    let texts = rig.texts().into_iter().filter(|(r, _)| line.contains(r.center()));
    let first = texts.map(|(r, _)| r.left()).fold(f32::INFINITY, f32::min);
    assert!(first >= close.right() + 2.0, "nothing lies under the cross: {first} and {close:?}");
    first
}

#[test]
fn where_the_close_light_is_on_the_left_so_is_the_cross_of_every_panel_inside_the_main_window() {
    let mut rig = Rig::new("cross-left");
    rig.app.set_title_bar(true);
    let head = |zone: Rect| zone.with_max_y(zone.top() + 40.0);

    // The mixer's line: the cross, Shown and Path, and the window button at the end.
    rig.open_mixer();
    let mixer = rig.mixer();
    after_the_cross(&rig, mixer.line, mixer.close);
    assert!(mixer.line.right() - mixer.window.right() < 1.0, "the window button stays at the end");
    rig.look_at("mixer", head(mixer.zone));

    // Its fx column, and the fx's window.
    rig.on_track(0, "fx.add", serde_json::json!({ "kind": "compressor" }));
    let comp = rig.tracks()[0].props.fx[0].id;
    rig.click(rig.strip(0).fx[0].1.center(), NONE);
    let params = rig.mixer().params.expect("the column is open");
    let top = params.rect.with_max_y(params.rect.top() + 28.0);
    after_the_cross(&rig, top, params.close.unwrap());
    rig.look_at("column", top.expand(4.0));
    rig.click(params.to_window.unwrap().center(), NONE);
    let window = rig.app.fx_window(comp).expect("its window is open");
    after_the_cross(&rig, window.bar, window.close);
    assert!(window.bypass.left() > window.close.right(), "the switch comes after the cross");
    rig.look_at("fx-window", window.bar.expand(6.0));
    rig.wait(0.6);
    rig.click(window.close.center(), NONE);
    assert!(rig.app.fx_windows().is_empty());
    rig.click(rig.strip(0).fx[0].1.center(), NONE);
    rig.click(rig.mixer().params.unwrap().close.unwrap().center(), NONE);
    assert!(rig.mixer().params.is_none());
    rig.click(rig.mixer().close.center(), NONE);
    assert!(!rig.app.mixer_shown());

    // The Editor's, with nothing in it and with an audio item.
    rig.app.run_menu("view.toggle_editor");
    rig.frame(vec![], NONE);
    let empty = rig.editor();
    after_the_cross(&rig, head(empty.zone), empty.close);
    rig.look_at("editor-empty", head(empty.zone));
    rig.click(rig.at(1.0, 0, 0.6), NONE);
    rig.frame(vec![], NONE);
    let wave = rig.editor();
    assert!(wave.audio.is_some());
    after_the_cross(&rig, head(wave.zone), wave.close);
    rig.look_at("editor-audio", head(wave.zone));
    rig.click(wave.close.center(), NONE);
    assert!(!rig.app.editor_shown());

    // A conversation's, with Resolve at the end of its line.
    rig.key(Key::C, ALT);
    rig.text("Too loud");
    rig.key(Key::Enter, NONE);
    let talk = rig.app.conversation_layout().expect("it stays open once sent");
    after_the_cross(&rig, talk.head, talk.close);
    assert!(talk.head.right() - talk.resolve.unwrap().right() < 12.0);
    rig.look_at("conversation", talk.rect);
    rig.click(talk.close.center(), NONE);
    assert!(rig.app.conversation_layout().is_none());

    // A task's window drawn inside the main one.
    rig.key(Key::Num3, CMD);
    let render = rig.task_window("Render");
    rig.look_at("task", head(render));
    rig.click(render.left_top() + vec2(13.0, 12.0), NONE);
    assert!(rig.app.task_windows().is_empty());
}
