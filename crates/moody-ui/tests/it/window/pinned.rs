//! The master and the monitor on one line pinned under the tracks (`timeline/pinned.rs`):
//! the tracks scroll beneath it, and every press there is theirs.

use super::*;
use moody_ui::PinnedRow;

/// The pinned line while both are shown.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pinned {
    rect: egui::Rect,
    master: PinnedRow,
    monitor: PinnedRow,
}

fn pinned(rig: &Rig) -> Pinned {
    let pins = rig.app.layout().pinned.expect("the pinned line is there");
    Pinned { rect: pins.rect, master: pins.master.expect("the master's"), monitor: pins.monitor.expect("the monitor's") }
}

/// Whether the master and the monitor are shown.
fn shown(rig: &Rig) -> [bool; 2] {
    let pins = rig.app.layout().pinned;
    [pins.is_some_and(|p| p.master.is_some()), pins.is_some_and(|p| p.monitor.is_some())]
}

/// More tracks than the window has room for.
fn many(test: &str) -> Rig {
    let names: Vec<String> = (1..=30).map(|n| format!("t{n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut rig = Rig::with_tracks(test, &names);
    rig.select_no_tracks();
    rig
}

/// Scrolls the tracks down by `points` with the wheel, the pointer at `at`.
fn wheel_down(rig: &mut Rig, at: egui::Pos2, points: f32) {
    let wheel = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -points),
        modifiers: NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    };
    rig.frame(vec![Event::PointerMoved(at), wheel], NONE);
    rig.wait(0.1);
}

fn master_gain(rig: &Rig) -> f64 {
    rig.app.session().project().props.master.gain_db
}

#[test]
fn the_master_and_the_monitor_stay_on_one_line_while_the_tracks_scroll_beneath_it() {
    let mut rig = many("pinned-scroll");
    let (pins, layout) = (pinned(&rig), rig.app.layout());
    // The master, and beside it the monitor, at the timeline's end; the lanes end at their line.
    assert_eq!(rig.texts_in(pins.master.rect), ["Master"]);
    assert_eq!(rig.texts_in(pins.monitor.rect), ["Monitor", "M", "Dim", "Mono", "Swap", "Ref", "Phones"]);
    assert_eq!((pins.monitor.rect.top(), pins.monitor.rect.left()), (pins.master.rect.top(), layout.lanes.left()));
    assert_eq!(pins.rect.height(), 25.0, "as low as a row goes");
    assert_eq!(layout.lanes.bottom(), pins.rect.top());
    // In the tracks' columns, and as wide as the headers.
    let head = rig.head(0);
    assert_eq!((pins.master.level.left(), pins.master.level.right()), (head.level.left(), head.level.right()));
    assert_eq!(pins.master.name.left(), head.name.left());
    assert_eq!(pins.master.rect.right(), head.rect.right());
    // The wheel scrolls the tracks, on the lanes and on the pinned rows; the rows stay.
    wheel_down(&mut rig, layout.lanes.center(), 100.0);
    wheel_down(&mut rig, pins.master.name.center(), 30.0);
    assert_eq!(rig.app.layout().scroll_y, 130.0);
    assert_eq!(pinned(&rig), pins);
    wheel_down(&mut rig, layout.lanes.center(), 36.0);
    // A track whose header reaches under the line: it is cut off there, and a
    // press where its M would be is the master's, not its own.
    let under = (0..30).find(|row| rig.head(*row).buttons[0].center().y > pins.rect.top() + 4.0).expect("a row under them");
    let m = rig.head(under).buttons[0].center();
    assert!(pins.rect.contains(m), "{m:?} {pins:?}");
    rig.click(m, NONE);
    rig.click(rig.head(under).name.center(), NONE);
    assert!(!rig.tracks()[under].props.mute && rig.selected_track_ids().is_empty());
    assert!(!rig.texts_in(pins.rect).iter().any(|t| t.starts_with("pinned-scroll-t")), "{:?}", rig.texts_in(pins.rect));
    // What is pointed at there is the line's own.
    let tip = rig.tip_at(m);
    assert!(tip.iter().all(|t| t != "track.toggle_mute"), "no tip of a button under the rows: {tip:?}");
    // Scrolled to the end, the last track is clear of them.
    wheel_down(&mut rig, layout.lanes.center(), 5000.0);
    assert!(rig.head(29).rect.bottom() < pins.rect.top());
    // A press on a pinned row selects nothing among the tracks, and renames nothing.
    rig.click(rig.head(29).name.center(), NONE);
    let selected = rig.selected_track_ids();
    rig.double_click(pins.master.name.center());
    rig.click(pins.monitor.name.center(), NONE);
    rig.click(pins.monitor.rect.right_center() - vec2(20.0, 0.0), NONE);
    assert_eq!(rig.selected_track_ids(), selected);
    assert!(rig.app.renaming().is_none() && rig.tracks().len() == 30);
    // A dragged track let go on them goes to the end of the list, above them.
    let first = rig.tracks()[0].id;
    wheel_down(&mut rig, layout.lanes.center(), -5000.0);
    rig.drag(rig.head(0).name.center(), pins.monitor.name.center(), NONE);
    assert_eq!(rig.tracks().last().map(|t| t.id), Some(first));
}

#[test]
fn the_master_s_level_block_sets_its_gain_as_one_undo_step_and_shows_its_meter() {
    let mut rig = Rig::simulated("pinned-master", vec![flat("pinned-master.wav", 0.5)]);
    let pins = pinned(&rig);
    let block = pins.master.level;
    assert_eq!(master_gain(&rig), 0.0);
    let from = block.center();
    rig.drag(from, from - vec2(12.0, 0.0), NONE);
    let quieter = master_gain(&rig);
    assert!(quieter < -1.0, "{quieter}");
    assert_eq!(rig.undo_title().as_deref(), Some("Set master gain"));
    assert!(rig.selected_track_ids().len() <= 1, "the master is not a track");
    rig.key(Key::Z, CMD);
    assert_eq!(master_gain(&rig), 0.0, "one undo step");
    // Escape takes the drag back; a click alone is no edit; two presses are 0 dB.
    let undo = rig.undo_title();
    rig.press(from, NONE);
    rig.move_to(from - vec2(20.0, 0.0), NONE);
    assert!(master_gain(&rig) < -1.0);
    assert!(rig.texts_in(pins.master.rect).iter().any(|t| t.ends_with(" dB")), "the value is written while it is held");
    rig.key(Key::Escape, NONE);
    rig.release(from - vec2(20.0, 0.0), NONE);
    assert_eq!((master_gain(&rig), rig.undo_title()), (0.0, undo.clone()));
    rig.wait(1.0);
    rig.click(from, NONE);
    assert_eq!(rig.undo_title(), undo);
    rig.app.session_mut().run("master.set_gain", serde_json::json!({ "db": -6.0 })).unwrap();
    rig.wait(1.0);
    rig.double_click(from);
    assert_eq!(master_gain(&rig), 0.0);
    // While the simulated device plays, the block shows the master's level.
    let quiet = rig.app.master_meter();
    assert!(quiet.db[0] <= -60.0, "{quiet:?}");
    rig.key(Key::Space, NONE);
    rig.wait(0.5);
    let meter = rig.app.master_meter();
    assert!(meter.db[0] > -30.0 && meter.db[1] > -30.0, "{meter:?}");
    rig.look_at("meter", pins.rect);
    rig.key(Key::Space, NONE);
    // A right click opens the Master menu, as on its strip.
    rig.right_click(pins.master.name.center(), NONE);
    assert!(rig.menu_ids().contains(&"fx.add"), "{:?}", rig.menu_ids());
}

#[test]
fn the_master_s_fx_button_opens_the_list_of_its_chain() {
    let mut rig = Rig::with_tracks("pinned-fx", &["a"]);
    let pins = pinned(&rig);
    let fx = pins.master.fx.expect("the master's fx");
    rig.click(fx.center(), NONE);
    let list = rig.app.fx_list_layout().expect("the list is open");
    assert_eq!((list.track, list.rows.len(), list.chain), (None, 0, None));
    assert!(rig.texts_in(list.rect).iter().any(|t| t == "Master · fx"), "{:?}", rig.texts_in(list.rect));
    // The button again closes it.
    rig.click(fx.center(), NONE);
    assert!(rig.app.fx_list_layout().is_none());
    rig.app.session_mut().run("fx.add", serde_json::json!({ "track": "master", "kind": "eq" })).unwrap();
    rig.click(fx.center(), NONE);
    let list = rig.app.fx_list_layout().unwrap();
    assert_eq!(list.rows.len(), 1);
    // Its dot bypasses the fx, as on a track's list; Add fx finds one.
    rig.click(list.rows[0].dot.center(), NONE);
    assert!(rig.app.session().project().props.master.fx[0].bypass);
    rig.click(list.add.unwrap().center(), NONE);
    rig.text("reverb");
    rig.key(Key::Enter, NONE);
    let chain = &rig.app.session().project().props.master.fx;
    assert_eq!(chain.iter().map(|slot| slot.kind.key()).collect::<Vec<_>>(), ["eq", "reverb"]);
}

#[test]
fn the_monitor_s_row_switches_and_sets_the_level_of_this_machine_with_no_undo_step() {
    let mut rig = Rig::with_tracks("pinned-monitor", &["a"]);
    let pins = pinned(&rig);
    let undo = rig.undo_title();
    assert_eq!(rig.app.monitor_state(), (0.0, [false; 4]));
    // Mute, Dim, Mono and Swap: in the order the strip has them.
    let [dim, mono, swap] = pins.monitor.words.map(|r| r.expect("there is room for the words"));
    rig.click(pins.monitor.mute.unwrap().center(), NONE);
    assert_eq!(rig.app.monitor_state().1, [false, false, false, true]);
    rig.click(pins.monitor.mute.unwrap().center(), NONE);
    for (n, word) in [dim, mono, swap].into_iter().enumerate() {
        rig.click(word.center(), NONE);
        assert!(rig.app.monitor_state().1[n], "{n}");
        rig.click(word.center(), NONE);
    }
    assert_eq!(rig.app.monitor_state().1, [false; 4]);
    // The level: heard as it goes, taken back by Escape, 0 dB at a second press.
    let from = pins.monitor.level.center();
    rig.press(from, NONE);
    rig.move_to(from - vec2(15.0, 0.0), NONE);
    assert!(rig.app.monitor_state().0 < -1.0);
    rig.key(Key::Escape, NONE);
    rig.release(from - vec2(15.0, 0.0), NONE);
    assert_eq!(rig.app.monitor_state().0, 0.0);
    rig.wait(1.0);
    rig.drag(from, from - vec2(15.0, 0.0), NONE);
    assert!(rig.app.monitor_state().0 < -1.0);
    rig.wait(1.0);
    rig.double_click(from);
    assert_eq!(rig.app.monitor_state().0, 0.0);
    assert_eq!(rig.undo_title(), undo, "this machine's: never an undo step");
}

#[test]
fn a_hidden_track_leaves_the_pinned_rows_alone_and_they_follow_the_headers_width() {
    let mut rig = Rig::with_tracks("pinned-width", &["a", "b", "c"]);
    rig.select_no_tracks();
    let before = pinned(&rig);
    rig.on_track(1, "track.hide", serde_json::json!({}));
    assert!(pinned(&rig) == before);
    // The headers' edge is taken hold of beside the pinned rows, and they follow the width.
    let width = rig.app.header_width();
    let edge = pos2(rig.app.layout().lanes.left() - 2.0, before.monitor.rect.center().y);
    rig.wait(1.0);
    rig.drag(edge, edge + vec2(40.0, 0.0), NONE);
    assert_eq!(rig.app.header_width(), width + 40.0);
    assert_eq!(pinned(&rig).master.rect.right(), before.master.rect.right() + 40.0);
    assert_eq!(pinned(&rig).master.level.right(), rig.head(0).level.right());
}

#[test]
fn the_pinned_line_is_as_low_at_every_height_of_the_tracks() {
    for (test, h) in [("pinned-24", "24"), ("pinned-48", "48"), ("pinned-200", "200")] {
        let config = format!("track_height = {h}\n");
        let mut rig = Rig::open_with_files(test, vec![wav(&format!("{test}.wav"))], None, Some(&config));
        let pins = pinned(&rig);
        assert_eq!(pins.rect.height(), 25.0, "{h}");
        assert!(pins.master.fx.is_some() && pins.monitor.words.iter().all(Option::is_some) && pins.monitor.more.is_none());
        rig.look_at("line", pins.rect);
        // Its upper edge is not dragged: nothing there makes it higher.
        let edge = pins.master.name.center_top() - vec2(0.0, 1.0);
        rig.drag(edge, edge - vec2(0.0, 40.0), NONE);
        rig.frame(vec![], NONE);
        assert_eq!(pinned(&rig).rect, pins.rect);
    }
}

#[test]
fn in_a_narrow_window_the_monitor_s_switches_give_way_to_a_button_that_opens_its_menu() {
    let mut rig = Rig::with_tracks("pinned-narrow", &["a"]);
    rig.size = vec2(960.0, 600.0);
    rig.frame(vec![], NONE);
    // Wide headers, and the inspector beside them.
    let edge = pos2(rig.app.layout().lanes.left() - 2.0, pinned(&rig).rect.center().y);
    rig.drag(edge, edge + vec2(200.0, 0.0), NONE);
    rig.key(Key::I, NONE);
    rig.frame(vec![], NONE);
    let pins = pinned(&rig);
    let (more, n) = pins.monitor.more.unwrap_or_else(|| panic!("no room for all: {:?}", pins.monitor));
    let there = pins.monitor.words.iter().filter(|r| r.is_some()).count();
    assert_eq!(there + n, 3);
    assert!(pins.monitor.words[2].is_none(), "Swap goes first");
    assert!(pins.monitor.phones.is_some_and(|r| r.right() <= pins.rect.right()));
    rig.look_at("narrow", pins.rect);
    rig.click(more.center(), NONE);
    assert!(rig.menu_ids().contains(&"monitor.toggle_swap"), "{:?}", rig.menu_ids());
    rig.choose("Swap left and right in the monitors");
    rig.frame(vec![], NONE);
    assert!(rig.app.monitor_state().1[2]);
    // On, it stays in sight and one that is off goes.
    if there > 0 {
        assert!(pinned(&rig).monitor.words[2].is_some(), "{:?}", pinned(&rig).monitor);
    }
}

#[test]
fn the_master_and_the_monitor_are_hidden_from_their_menus_and_shown_again_from_the_track_list() {
    let mut rig = Rig::with_tracks("pinned-hide", &["a", "b"]);
    let bottom = pinned(&rig).rect.bottom();
    rig.right_click(pinned(&rig).monitor.name.center(), NONE);
    assert_eq!(rig.menu_ids().last(), Some(&"track.toggle_hidden"));
    rig.look("monitor-menu");
    rig.choose("Hide monitor track");
    rig.frame(vec![], NONE);
    assert_eq!(shown(&rig), [true, false]);
    let layout = rig.app.layout();
    assert_eq!(layout.pinned.unwrap().rect.bottom(), bottom, "the master stays where it was");
    rig.look_at("master-alone", layout.pinned.unwrap().rect);
    // Muted out of sight, the status line says why nothing is heard.
    assert!(!rig.shows("monitor muted"));
    rig.palette("Mute the monitors or unmute them", &[]);
    assert!(rig.shows("monitor muted"), "{:?}", rig.texts());
    rig.right_click(layout.pinned.unwrap().master.unwrap().level.center(), NONE);
    rig.choose("Hide master track");
    rig.frame(vec![], NONE);
    let layout = rig.app.layout();
    assert!(layout.pinned.is_none() && layout.lanes.bottom() == bottom, "the lanes run to the end");
    rig.look("both-hidden");
    // Kept with the project's view, and shown by their eyes in the track list.
    rig.app.write();
    rig.wait(0.5);
    rig.wait(1.5);
    let dir = rig.app.store().unwrap().dir().to_path_buf();
    let reopened = Rig::open("pinned-hide-reopened", vec![dir]);
    assert_eq!(shown(&reopened), [false; 2]);
    rig.key(Key::T, CTRL);
    for (_, _, eye) in rig.app.track_list_layout().unwrap().ends {
        rig.click(eye.center(), NONE);
    }
    rig.frame(vec![], NONE);
    assert_eq!(shown(&rig), [true; 2]);
    assert!(!rig.shows("monitor muted"), "its M is in sight again");
}
