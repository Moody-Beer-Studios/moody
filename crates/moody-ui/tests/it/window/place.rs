//! Where the windows are, from one start to the next and on the screens there are
//! (`windowplace.rs`). That the system puts them there is for the running app to show.

use super::*;
use crate::rig::windows::MainWindow;
use eframe::egui::Rect;

fn kept(rig: &Rig) -> serde_json::Value {
    let home = rig.app.layouts_path().with_file_name("window.json");
    std::fs::read_to_string(home).map_or(serde_json::Value::Null, |text| serde_json::from_str(&text).unwrap())
}

fn at(x: f32, y: f32, w: f32, h: f32) -> MainWindow {
    MainWindow { rect: Rect::from_min_size(pos2(x, y), vec2(w, h)), maximised: false, full_screen: false }
}

#[test]
fn the_main_window_s_place_is_kept_once_it_stands_still_and_full_screen_keeps_its_own_size() {
    let mut rig = Rig::new("place-main");
    rig.app.follow_main_window();
    rig.app.set_screens(vec![Rect::from_min_size(pos2(0.0, 0.0), vec2(1512.0, 982.0))]);
    rig.main_window = Some(at(-900.0, 40.0, 1200.0, 800.0));
    rig.frame(vec![], NONE);
    assert!(kept(&rig).is_null(), "it may still be on its way");
    rig.wait(0.6);
    assert_eq!(kept(&rig)["pos"], serde_json::json!([-900.0, 40.0]));
    assert_eq!(kept(&rig)["size"], serde_json::json!([1200.0, 800.0]));
    assert_eq!(kept(&rig)["scale"], 2.0);

    // Going to full screen it has the size before it says so.
    rig.main_window = Some(at(0.0, 0.0, 1500.0, 970.0));
    rig.wait(0.1);
    rig.main_window = Some(MainWindow { full_screen: true, ..at(0.0, 0.0, 1512.0, 982.0) });
    rig.frame(vec![], NONE);
    rig.wait(0.6);
    assert_eq!(kept(&rig)["full_screen"], true);
    assert_eq!(
        (&kept(&rig)["pos"], &kept(&rig)["size"]),
        (&serde_json::json!([-900.0, 40.0]), &serde_json::json!([1200.0, 800.0]))
    );
}

#[test]
fn a_window_left_in_full_screen_asks_for_it_again_once_it_is_shown() {
    let mut rig = Rig::new("place-full");
    let file = rig.app.layouts_path().with_file_name("window.json");
    std::fs::write(file, r#"{ "pos": [10, 20], "size": [1200, 800], "scale": 2, "full_screen": true }"#).unwrap();
    rig.app.follow_main_window();
    rig.main_window = Some(at(10.0, 20.0, 1200.0, 800.0));
    let mut asked = Vec::new();
    for _ in 0..4 {
        rig.frame(vec![], NONE);
        let commands = rig.output.viewport_output.values().flat_map(|v| v.commands.iter());
        asked.push(commands.filter(|c| matches!(c, egui::ViewportCommand::Fullscreen(true))).count());
    }
    assert_eq!(asked, [0, 1, 0, 0]);
}

#[test]
fn a_panel_s_window_whose_screen_is_gone_opens_where_the_system_puts_it() {
    let mut rig = Rig::with_tracks("place-panel", &["bass"]);
    let laptop = Rect::from_min_size(pos2(0.0, 0.0), vec2(1512.0, 982.0));
    let second = Rect::from_min_size(pos2(-2560.0, 0.0), vec2(2560.0, 1440.0));
    rig.app.set_screens(vec![laptop, second]);
    rig.own_windows();
    rig.palette("Panel in a window of its own", &["Mixer"]);
    rig.place_window("Mixer", pos2(-2000.0, 90.0), vec2(1700.0, 620.0));
    let hide_and_show = |rig: &mut Rig| {
        rig.close_second_window("Mixer");
        assert!(rig.windows().is_empty());
        rig.open_mixer();
        assert_eq!(rig.windows(), ["Mixer"]);
    };
    hide_and_show(&mut rig);
    assert_eq!(rig.window_pos("Mixer"), Some(pos2(-2000.0, 90.0)));
    rig.app.set_screens(vec![laptop]);
    hide_and_show(&mut rig);
    assert_eq!(rig.window_pos("Mixer"), Some(pos2(60.0, 60.0)), "where the rig puts a window that does not say");
    rig.enter("Mixer");
    assert_eq!(rig.window_size(), vec2(1512.0, 620.0), "no wider than the screen");
}

#[test]
fn a_pedal_board_s_window_comes_back_where_it_was_after_a_restart() {
    let test = "place-board";
    let mut rig = Rig::with_tracks(test, &["bass"]);
    rig.own_windows();
    rig.on_track(0, "fx.add", serde_json::json!({ "kind": "board" }));
    rig.open_mixer();
    rig.click(rig.strip(0).fx[0].1.center(), NONE);
    rig.click(rig.mixer().params.unwrap().to_window.unwrap().center(), NONE);
    let title = rig.windows().into_iter().find(|w| w.starts_with("Pedal board")).unwrap();
    rig.place_window(&title, pos2(300.0, 200.0), vec2(900.0, 640.0));
    // The view is kept beside the project, once that is saved.
    rig.app.write();
    rig.frame(vec![], NONE);
    rig.wait(2.0);
    let document = rig.app.store().unwrap().document();
    drop(rig);
    Rig::windows_from_the_start();
    let mut rig = Rig::reopen(test, &document);
    assert_eq!(rig.windows(), std::slice::from_ref(&title));
    assert_eq!(rig.window_pos(&title), Some(pos2(300.0, 200.0)));
    rig.enter(&title);
    assert_eq!(rig.window_size(), vec2(900.0, 640.0));
}
