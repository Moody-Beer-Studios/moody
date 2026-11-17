//! The settings window (A-13): the settings and the keys, over the files that hold them.

use super::*;
use moody_ui::SettingsRow;

/// The line of the open settings window for a setting or an action, which must be in sight.
fn row(rig: &Rig, id: &str) -> SettingsRow {
    let layout = rig.app.settings_layout().expect("the settings window is open");
    layout.rows.iter().find(|row| row.id == id).unwrap_or_else(|| panic!("{id} is not in sight: {:?}", layout.found)).clone()
}

fn found(rig: &Rig) -> Vec<&'static str> {
    rig.app.settings_layout().expect("the settings window is open").found.clone()
}

/// What the window draws inside its frame.
fn drawn(rig: &Rig) -> Vec<String> {
    rig.texts_in(rig.app.settings_layout().unwrap().frame)
}

/// What the line of a setting or an action draws, in the order of the alphabet: the order
/// they are drawn in is not what is checked.
fn line(rig: &Rig, id: &str) -> Vec<String> {
    let mut texts = rig.texts_in(row(rig, id).rect);
    texts.sort();
    texts
}

fn sorted(texts: &[&str]) -> Vec<String> {
    let mut texts: Vec<String> = texts.iter().map(|text| text.to_string()).collect();
    texts.sort();
    texts
}

/// A key pressed to be bound: it arrives with the letter it types.
fn press_to_bind(rig: &mut Rig, key: Key, letter: &str) {
    let event = |pressed| Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: NONE };
    rig.frame(vec![event(true), Event::Text(letter.into())], NONE);
    rig.frame(vec![event(false)], NONE);
}

fn file(test: &str, name: &str) -> String {
    std::fs::read_to_string(Rig::home(test).join(name)).unwrap()
}

#[test]
fn command_comma_opens_the_settings_window_on_every_setting_and_escape_closes_it() {
    let test = "settings-window-open";
    let mut rig = Rig::open_with_files(test, vec![wav("settings-window-open.wav")], None, Some("snap_distance = 12\n"));
    assert_eq!(rig.app.shortcut("settings.open").as_deref(), Some("⌘,"));
    rig.key(Key::Comma, CMD);
    let listed = found(&rig);
    assert!(listed.len() >= 12 && listed.iter().all(|key| rig.app.setting(key).is_some()), "{listed:?}");
    assert_eq!(listed[..2], ["theme", "snap_distance"]);
    // Its name, its key, its explanation, its value and what the default would be.
    let explanation = "How near in points an item edge or the playhead must be to pull a drag onto it";
    assert_eq!(
        line(&rig, "snap_distance"),
        sorted(&["Snap distance", "snap_distance", "default: 8", "Reset", "12", explanation])
    );
    assert!(row(&rig, "snap_distance").changed && !row(&rig, "theme").changed);
    assert!(["Theme", "theme", "dark"].iter().all(|text| line(&rig, "theme").contains(&text.to_string())));
    // The search has the focus: what is typed is searched for and runs nothing.
    assert_eq!(rig.app.settings_field(), Some(("", false)));
    rig.text("sm");
    assert_eq!(rig.app.settings_field(), Some(("sm", false)));
    assert!(!rig.items(0)[0].mute && rig.items(0).len() == 1);
    // Nor does a click reach the timeline under it.
    let cursor = rig.cursor();
    rig.click(rig.app.settings_layout().unwrap().frame.center(), NONE);
    assert!(rig.app.settings_layout().is_some() && rig.cursor() == cursor && rig.selected() == 0);
    rig.key(Key::Escape, NONE);
    assert!(rig.app.settings_layout().is_none());
    // The palette lists it, and a click beside it closes it as it does the palette.
    rig.key(Key::K, CMD);
    assert!(rig.app.palette().unwrap().contains(&"settings.open"));
    rig.text("settings window");
    rig.key(Key::Enter, NONE);
    assert!(rig.app.palette().is_none() && rig.app.settings_layout().is_some());
    rig.click(rig.empty_lanes(), NONE);
    assert!(rig.app.settings_layout().is_none() && rig.cursor() == cursor);
}

#[test]
fn a_search_finds_settings_by_name_and_by_their_explanation() {
    let mut rig = Rig::open_with_files("settings-window-search", vec![], None, None);
    rig.key(Key::Comma, CMD);
    rig.text("roll");
    assert_eq!(found(&rig), ["pre_roll_bars", "post_roll"]);
    assert_eq!(rig.app.settings_layout().unwrap().rows.len(), 2);
    assert!(drawn(&rig).contains(&"2 found".to_string()), "{:?}", drawn(&rig));
    rig.key(Key::Backspace, CMD);
    rig.text("colours of the window");
    assert_eq!(found(&rig), ["theme"]);
    rig.key(Key::Backspace, CMD);
    rig.text("qqq");
    assert_eq!(found(&rig), [""; 0]);
    assert!(drawn(&rig).contains(&"Nothing matches".to_string()));
    // The same search, of the actions and their keys.
    rig.key(Key::Backspace, CMD);
    rig.key(Key::Tab, NONE);
    assert!(rig.app.settings_layout().unwrap().keys && found(&rig).len() > 100);
    rig.text("cmd+s");
    assert_eq!(found(&rig).first(), Some(&"project.save"));
}

#[test]
fn a_setting_is_changed_in_place_written_to_the_file_and_applied_at_once() {
    let test = "settings-window-change";
    let mut rig = Rig::open_with_files(test, vec![], None, Some("# my notes\nsnap_distance = 4 # tight\n"));
    rig.key(Key::Comma, CMD);
    rig.text("snap");
    assert_eq!(found(&rig).first(), Some(&"snap_distance"));
    // The field opens on the value, all of it selected: what is typed replaces it.
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.settings_field(), Some(("4", true)));
    rig.text("99");
    rig.key(Key::Enter, NONE);
    assert!(rig.app.settings_note().contains("out of range"), "{}", rig.app.settings_note());
    assert_eq!((rig.app.settings_field(), rig.app.setting("snap_distance").as_deref()), (Some(("99", false)), Some("4")));
    rig.key(Key::Backspace, CMD);
    rig.text("12");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.setting("snap_distance").as_deref(), Some("12"));
    assert_eq!(file(test, "settings.toml"), "# my notes\nsnap_distance = 12 # tight\n");
    assert_eq!((row(&rig, "snap_distance").value.as_str(), rig.app.settings_field()), ("12", Some(("snap", false))));

    // A setting of a few values is a click on the one wanted; Enter takes the next.
    rig.key(Key::Backspace, CMD);
    rig.text("input monitoring");
    let choices = row(&rig, "monitoring").choices;
    assert_eq!(choices.iter().map(|(_, choice)| *choice).collect::<Vec<_>>(), ["off", "tape", "always"]);
    rig.click(choices[1].0.center(), NONE);
    assert_eq!(rig.app.setting("monitoring").as_deref(), Some("tape"));
    assert!(file(test, "settings.toml").ends_with("\nmonitoring = \"tape\"\n"), "{}", file(test, "settings.toml"));
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.setting("monitoring").as_deref(), Some("always"));

    // A click on a field opens it; the window is in the new theme the moment it is kept.
    rig.key(Key::Backspace, CMD);
    rig.click(row(&rig, "theme").control.center(), NONE);
    assert_eq!(rig.app.settings_field(), Some(("dark", true)));
    rig.text("light");
    rig.key(Key::Enter, NONE);
    assert_eq!((rig.app.theme_name(), rig.app.theme_token("bg").as_deref()), ("light", Some("#e9e8e4")));
    // Escape leaves a field without keeping what was typed, and only then closes.
    rig.click(row(&rig, "autosave_delay").control.center(), NONE);
    rig.text("30");
    rig.key(Key::Escape, NONE);
    assert_eq!((rig.app.setting("autosave_delay").as_deref(), rig.app.settings_field()), (Some("1"), Some(("", false))));
    rig.key(Key::Escape, NONE);
    assert!(rig.app.settings_layout().is_none());
}

#[test]
fn a_changed_setting_is_put_back_to_its_default() {
    let test = "settings-window-reset";
    let mut rig = Rig::open_with_files(test, vec![], None, Some("snap_distance = 12 # wide\nautosave_delay = 30\n"));
    rig.key(Key::Comma, CMD);
    let snap = row(&rig, "snap_distance");
    assert!(snap.changed && row(&rig, "theme").reset.is_none());
    rig.click(snap.reset.expect("a changed setting can be put back").center(), NONE);
    assert_eq!(rig.app.setting("snap_distance").as_deref(), Some("8"));
    let snap = row(&rig, "snap_distance");
    assert!(!snap.changed && snap.reset.is_none() && snap.value == "8");
    assert_eq!(file(test, "settings.toml"), "snap_distance = 8 # wide\nautosave_delay = 30\n");
    // From the keyboard: the highlighted line, with ⌘R.
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::R, CMD);
    assert_eq!(rig.app.setting("autosave_delay").as_deref(), Some("1"));
    assert_eq!(rig.app.settings_field(), Some(("", false)), "⌘R is not typed into the search");
}

#[test]
fn a_key_is_bound_in_the_settings_window_and_one_in_use_is_only_taken_when_pressed_again() {
    let test = "settings-window-bind";
    let mut rig = Rig::new(test);
    rig.key(Key::Comma, CMD);
    rig.click(rig.app.settings_layout().unwrap().tabs[1].center(), NONE);
    rig.text("glue tool");
    assert_eq!(found(&rig).first(), Some(&"tool.glue"));
    assert_eq!(row(&rig, "tool.glue").value, "4");
    rig.key(Key::Enter, NONE);
    assert!(drawn(&rig).contains(&"press a key".to_string()), "{:?}", drawn(&rig));
    // J is free: it is bound at once and written to the file; its letter is not searched for.
    press_to_bind(&mut rig, Key::J, "j");
    assert_eq!(rig.app.settings_note(), "J is now Glue tool");
    assert!(file(test, "keymap.toml").ends_with("[[bind]]\nkey = \"j\"\naction = \"tool.glue\"\n"));
    assert_eq!((rig.app.settings_field(), row(&rig, "tool.glue").value.as_str()), (Some(("glue tool", false)), "J"));
    assert!(row(&rig, "tool.glue").changed);
    // S splits: that is said, and S is only taken when it is pressed a second time.
    rig.click(row(&rig, "tool.glue").control.center(), NONE);
    press_to_bind(&mut rig, Key::S, "s");
    assert!(
        rig.app.settings_note().starts_with("S is Split items at cursor and, in the editor, Split notes. Press it again"),
        "{}",
        rig.app.settings_note()
    );
    assert!(drawn(&rig).iter().any(|text| text.starts_with("S is Split items at cursor and")), "{:?}", drawn(&rig));
    assert_eq!(rig.app.shortcut("item.split_at_cursor").as_deref(), Some("S"));
    press_to_bind(&mut rig, Key::S, "s");
    assert_eq!(rig.app.settings_note(), "S is now Glue tool");
    assert_eq!(rig.app.shortcut("item.split_at_cursor"), None);
    assert_eq!(rig.app.keymap_problems(), [""; 0]);
    // Escape ends the wait for a key without closing the window.
    rig.key(Key::Enter, NONE);
    rig.key(Key::Escape, NONE);
    assert!(rig.app.settings_layout().is_some());
    rig.key(Key::Escape, NONE);
    assert!(rig.app.settings_layout().is_none());

    rig.stand_at(2.0);
    rig.key(Key::S, NONE);
    assert_eq!((rig.app.tool(), rig.items(0).len()), (3, 1));
    rig.key(Key::Num1, NONE);
    rig.key(Key::J, NONE);
    assert_eq!(rig.app.tool(), 3);
}

#[test]
fn a_key_is_taken_away_and_put_back_from_the_settings_window() {
    let test = "settings-window-unbind";
    let kept = "# mine\n[[bind]]\nkey = \"k\"\naction = \"item.toggle_mute\"\n";
    let keymap = &format!("{kept}\n[[bind]]\nkey = \"x\" # handy\naction = \"item.glue\"\n");
    let mut rig = Rig::open_with_keymap(test, vec![], Some(keymap));
    rig.key(Key::Comma, CMD);
    rig.key(Key::Tab, NONE);
    rig.text("split items at cursor");
    let split = row(&rig, "item.split_at_cursor");
    assert!(split.value == "S" && !split.changed && split.reset.is_none());
    // A built-in key is turned off in the file.
    rig.click(split.remove.expect("an action with a key can lose it").center(), NONE);
    assert_eq!(rig.app.settings_note(), "S no longer runs Split items at cursor");
    assert_eq!(rig.app.shortcut("item.split_at_cursor"), None);
    assert_eq!(file(test, "keymap.toml"), format!("{keymap}\n[[bind]]\nkey = \"s\"\naction = \"none\"\n"));
    let split = row(&rig, "item.split_at_cursor");
    assert!(split.value.is_empty() && split.changed && split.remove.is_none());
    assert_eq!(
        line(&rig, "item.split_at_cursor"),
        sorted(&["Split items at cursor", "item.split_at_cursor", "default: S", "Reset", "no key"])
    );
    rig.click(split.reset.unwrap().center(), NONE);
    assert_eq!(rig.app.settings_note(), "Split items at cursor is S again");
    assert_eq!(
        (rig.app.shortcut("item.split_at_cursor").as_deref(), file(test, "keymap.toml").as_str()),
        (Some("S"), keymap.as_str())
    );

    // A key of the file goes with its line, and the built-in one is the action's again.
    rig.key(Key::Backspace, CMD);
    rig.text("glue items");
    assert_eq!((found(&rig).first(), row(&rig, "item.glue").value.as_str()), (Some(&"item.glue"), "X"));
    rig.key(Key::U, CMD);
    assert_eq!(rig.app.settings_note(), "X no longer runs Glue items; G still does");
    assert_eq!(file(test, "keymap.toml"), kept);
    assert_eq!((rig.app.settings_field(), rig.app.keymap_problems().len()), (Some(("glue items", false)), 0));
}

#[test]
fn a_change_made_in_the_files_shows_in_the_open_settings_window() {
    let test = "settings-window-files";
    let mut rig = Rig::open_with_files(test, vec![], None, None);
    rig.key(Key::Comma, CMD);
    assert!(!row(&rig, "snap_distance").changed && rig.app.settings_layout().unwrap().problems.is_empty());
    rig.write_config(test, "settings.toml", "snap_distance = 20\nglow = 1\n");
    let snap = row(&rig, "snap_distance");
    assert!(snap.changed && snap.value == "20" && snap.reset.is_some());
    // What is wrong with the file is said in the window.
    let problem = "settings.toml: \"glow\" is not a setting (the palette lists them all under Setting)";
    assert_eq!(rig.app.settings_layout().unwrap().problems, [problem]);
    assert!(drawn(&rig).contains(&problem.to_string()), "{:?}", drawn(&rig));

    rig.key(Key::Tab, NONE);
    rig.text("mute items");
    assert_eq!(row(&rig, "item.toggle_mute").value, "M");
    rig.write_config(test, "keymap.toml", "[[bind]]\nkey = \"shift+u\"\naction = \"item.toggle_mute\"\n\n[[bind]]\nkey = 3\n");
    let mute = row(&rig, "item.toggle_mute");
    assert!(mute.changed && mute.value == "⇧U", "{mute:?}");
    let problems = &rig.app.settings_layout().unwrap().problems;
    assert!(problems.len() == 2 && problems[0].starts_with("keymap.toml: bind 2"), "{problems:?}");
}

#[test]
fn a_list_longer_than_the_settings_window_scrolls_by_whole_lines_and_keeps_the_highlight_in_sight() {
    let mut rig = Rig::new("settings-window-scroll");
    rig.key(Key::Comma, CMD);
    rig.key(Key::Tab, NONE);
    let whole = |rig: &Rig| {
        let layout = rig.app.settings_layout().unwrap();
        assert!(layout.rows.len() < layout.found.len());
        assert!(layout.rows.iter().all(|row| layout.frame.contains_rect(row.rect)), "a line is cut");
        (layout.rows[0].index, layout.rows[layout.rows.len() - 1].index)
    };
    let (first, last) = whole(&rig);
    assert_eq!(first, 0);
    // The highlight walks out of sight: the list follows it.
    for _ in 0..=last {
        rig.key(Key::ArrowDown, NONE);
    }
    assert_eq!(whole(&rig), (1, last + 1));
    // The wheel moves it on, and what is scrolled away cannot be clicked.
    let frame = rig.app.settings_layout().unwrap().frame;
    let event = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -300.0),
        modifiers: NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    };
    rig.frame(vec![Event::PointerMoved(frame.center()), event], NONE);
    let (first, _) = whole(&rig);
    assert!(first > 5, "{first}");
    let scroll_y = rig.app.layout().scroll_y;
    assert_eq!(scroll_y, 0.0, "the timeline under the window does not scroll");
}
