//! Drives the real window code with a simulated pointer and keyboard. No window is
//! opened and no audio device is used; what is checked is that gestures turn into the
//! right actions and that the frame draws.

use eframe::egui::{self, Event, Key, Modifiers, pos2, vec2};
use moody_model::{FadeShape, Item, Parent, TrackId};
use moody_ui::{App, Options};
use std::time::Instant;

mod rig;
use rig::*;

#[test]
fn files_become_tracks_with_waveforms() {
    let rig = Rig::new("files");
    let names: Vec<&str> = rig.tracks().iter().map(|t| t.props.name.as_str()).collect();
    assert_eq!(names, ["files-one", "files-two"]);
    assert_eq!((rig.items(0)[0].start, rig.items(0)[0].len), (0.0, 4.0));
    assert!(rig.tracks().iter().all(|t| t.props.colour.is_some()));
    // Two items of 4 s at 60 points per second, two vertices per point.
    assert!(rig.vertices > 800, "only {} waveform vertices were drawn", rig.vertices);
    assert_eq!(rig.app.session().undo_title(), Some("Import audio"));
}

#[test]
fn a_body_drag_moves_the_item_as_one_undo_step() {
    let mut rig = Rig::new("move");
    let pps = rig.app.layout().pps;
    let (from, to) = (rig.at(2.0, 0, 0.6), rig.at(2.0, 0, 0.6) + vec2(90.0, 0.0));
    // ⌘ suspends snap, so the item moves exactly as far as the pointer.
    rig.drag(from, to, CMD);
    assert!((rig.items(0)[0].start - 90.0 / pps).abs() < 1e-9);
    assert_eq!(rig.selected(), 1);
    assert_eq!(rig.app.session().undo_title(), Some("Move items"));

    rig.key(Key::Z, CMD);
    assert_eq!(rig.items(0)[0].start, 0.0);
    assert_eq!(rig.app.session().undo_title(), Some("Import audio"), "the drag was a single step");
    rig.key(Key::Z, Modifiers { shift: true, ..CMD });
    assert!((rig.items(0)[0].start - 90.0 / pps).abs() < 1e-9);
}

#[test]
fn a_drag_snaps_to_the_grid_and_can_change_track() {
    let mut rig = Rig::new("snap");
    let from = rig.at(2.0, 0, 0.6);
    let to = rig.at(3.15, 1, 0.6);
    rig.drag(from, to, NONE);
    assert!(rig.items(0).is_empty());
    let moved: Vec<f64> = rig.items(1).iter().map(|i| i.start).collect();
    // 120 bpm at 60 points per second: the grid is an eighth note, 0.25 s, so a drag of
    // 1.15 s lands on 1.25 s.
    assert_eq!(moved, [0.0, 1.25]);
}

#[test]
fn escape_cancels_a_drag() {
    let mut rig = Rig::new("escape");
    let from = rig.at(2.0, 0, 0.6);
    rig.press(from, NONE);
    rig.move_to(from + vec2(200.0, 0.0), NONE);
    assert!(rig.items(0)[0].start > 1.0, "the drag is shown while it happens");
    rig.key(Key::Escape, NONE);
    rig.release(from + vec2(200.0, 0.0), NONE);
    assert_eq!(rig.items(0)[0].start, 0.0);
    assert_eq!(rig.app.session().undo_title(), Some("Import audio"));
}

#[test]
fn edges_trim_and_corners_fade() {
    let mut rig = Rig::new("zones");
    let pps = rig.app.layout().pps as f32;
    let y = 0.6;
    // Right edge, 1 s to the left.
    let edge = rig.at(4.0, 0, y) - vec2(3.0, 0.0);
    rig.drag(edge, edge - vec2(pps, 0.0), CMD);
    assert!((rig.items(0)[0].len - 3.0).abs() < 1e-6);
    // Left edge, half a second in: the audio stays where it is.
    let edge = rig.at(0.0, 0, y) + vec2(2.0, 0.0);
    rig.drag(edge, edge + vec2(pps * 0.5, 0.0), CMD);
    let item = rig.items(0)[0].clone();
    assert!((item.start - 0.5).abs() < 1e-6 && (item.offset().unwrap() - 0.5).abs() < 1e-6 && (item.len - 2.5).abs() < 1e-6);
    // Top-left corner: fade in.
    let corner = rig.at(0.5, 0, 0.0) + vec2(5.0, 6.0);
    rig.drag(corner, corner + vec2(pps * 0.25, 0.0), CMD);
    assert!((rig.items(0)[0].fade_in.len - 0.25).abs() < 1e-6);
    // Top centre: gain, a tenth of a decibel per point.
    let top = rig.at(1.75, 0, 0.0) + vec2(0.0, 6.0);
    rig.drag(top, top + vec2(0.0, 30.0), NONE);
    assert!((rig.items(0)[0].gain_db + 3.0).abs() < 1e-6);
    let titles = ["Set item gain", "Set fade in", "Trim items", "Trim items", "Import audio"];
    for title in titles {
        assert_eq!(rig.app.session().undo_title(), Some(title));
        rig.key(Key::Z, CMD);
    }
}

#[test]
fn clicks_select_and_place_the_playhead() {
    let mut rig = Rig::new("select");
    let (one, two) = (rig.at(2.0, 0, 0.6), rig.at(2.0, 1, 0.6));
    rig.click(one, NONE);
    assert_eq!(rig.selected(), 1);
    rig.click(two, SHIFT);
    assert_eq!(rig.selected(), 2);
    rig.click(two, SHIFT);
    assert_eq!(rig.selected(), 1);
    rig.key(Key::A, CMD);
    assert_eq!(rig.selected(), 2);
    // A plain click on one of several selected items selects just that one.
    rig.click(two, NONE);
    assert_eq!(rig.selected(), 1);

    // Empty lane: the playhead goes there, on the grid, and the selection is cleared.
    let empty = rig.at(6.04, 0, 0.5);
    rig.click(empty, NONE);
    assert_eq!((rig.selected(), rig.app.session().view().cursor), (0, 6.0));
    // The ruler places it too; with ⌘ exactly.
    let ruler = pos2(rig.at(3.3, 0, 0.0).x, rig.app.layout().ruler.center().y);
    rig.click(ruler, CMD);
    assert!((rig.app.session().view().cursor - 3.3).abs() < 1e-3);
    rig.key(Key::OpenBracket, NONE);
    assert_eq!(rig.app.session().view().cursor, 2.0);
    rig.key(Key::CloseBracket, SHIFT);
    assert_eq!(rig.app.session().view().cursor, 10.0);
    assert_eq!(rig.app.session().undo_title(), Some("Import audio"), "none of this is an edit");
}

#[test]
fn tools_split_erase_and_mute() {
    let mut rig = Rig::new("tools");
    rig.key(Key::Num3, NONE);
    let cut = rig.at(1.52, 0, 0.5);
    rig.click(cut, NONE);
    let starts: Vec<f64> = rig.items(0).iter().map(|i| i.start).collect();
    assert_eq!(starts, [0.0, 1.5]);
    rig.key(Key::Num6, NONE);
    let right = rig.at(3.0, 0, 0.5);
    rig.click(right, NONE);
    assert!(rig.items(0)[1].mute && !rig.items(0)[0].mute);
    rig.key(Key::Num5, NONE);
    rig.click(right, NONE);
    assert_eq!(rig.items(0).len(), 1);
    // Back on the Select tool, the keys work on the selection.
    rig.key(Key::Num1, NONE);
    let two = rig.at(1.0, 1, 0.6);
    rig.click(two, NONE);
    rig.key(Key::D, CMD);
    assert_eq!(rig.items(1).len(), 2);
    rig.key(Key::Backspace, NONE);
    assert_eq!(rig.items(1).len(), 1);
}

#[test]
fn a_long_track_name_is_drawn_in_full_at_the_default_height() {
    let mut rig = Rig::with_tracks("header-long", &["Kick"]);
    rig.click(rig.header(0, 0.5), NONE);
    rig.app.session_mut().run("track.rename", serde_json::json!({ "name": "Backing Vocals" })).unwrap();
    rig.frame(vec![], NONE);
    let head = rig.head(0);
    assert!(head.two_lines);
    let name = rig.output.shapes.iter().find_map(|c| match &c.shape {
        egui::Shape::Text(t) if t.galley.text() == "Backing Vocals" => Some(t.clone()),
        _ => None,
    });
    let name = name.expect("the name is drawn");
    assert!(!name.galley.elided, "the name is cut short");
    assert!(name.visual_bounding_rect().right() <= head.buttons.unwrap()[0].left());
    // Under it, the second line: the input, the freeze button and the channel format.
    let line = egui::Rect::from_min_max(head.input.unwrap().min, head.format.unwrap().max);
    assert_eq!(rig.texts_in(line), ["in 1", "F", "stereo"]);
    assert!(line.top() > name.visual_bounding_rect().bottom());
}

#[test]
fn a_squeezed_row_shows_only_its_first_line_and_its_second_cannot_be_clicked() {
    let mut rig = Rig::with_tracks("header-squeezed", &["Kick", "Bass"]);
    let (was, h) = (rig.head(0), rig.app.layout().track_h);
    rig.drag(rig.grip(0), rig.grip(0) - vec2(0.0, h - 40.0), NONE);
    let head = rig.head(0);
    assert_eq!(head.rect.height(), 39.0, "{head:?}");
    assert!(!head.two_lines && head.input.is_none() && head.freeze.is_none() && head.format.is_none());
    let header = rig.row_rect(0).with_max_x(rig.app.layout().lanes.left());
    assert_eq!(rig.texts_in(header), ["header-squeezed-Kick", "M", "S", "R"]);
    // Where the second line was is now the next row, or nothing of this one.
    rig.click(was.format.unwrap().center(), NONE);
    rig.click(was.input.unwrap().center(), NONE);
    assert!(rig.app.input_menu().is_empty());
    assert!(rig.tracks().iter().all(|t| t.props.format == moody_model::ChannelFormat::Stereo));
    assert!(rig.head(1).two_lines, "the other track keeps its height");
}

#[test]
fn header_buttons_and_track_keys() {
    let mut rig = Rig::new("headers");
    // Mute, solo and arm sit at the right of the header, in that order.
    let button = |rig: &Rig, n: usize, row: usize| {
        if n == 2 { rig.head(row).arm.unwrap() } else { rig.head(row).buttons.unwrap()[n] }.center()
    };
    rig.click(button(&rig, 0, 1), NONE);
    rig.click(button(&rig, 1, 0), NONE);
    rig.click(button(&rig, 2, 0), NONE);
    let state: Vec<(bool, bool, bool)> = rig.tracks().iter().map(|t| (t.props.mute, t.props.solo, t.props.armed)).collect();
    assert_eq!(state, [(false, true, true), (true, false, false)]);

    // ⌘T adds a track below the selected one.
    rig.click(rig.header(0, 0.5), NONE);
    rig.key(Key::T, CMD);
    let names: Vec<&str> = rig.tracks().iter().map(|t| t.props.name.as_str()).collect();
    assert_eq!(names, ["headers-one", "Track 3", "headers-two"]);
}

#[test]
fn zoom_keeps_the_time_under_the_pointer_still() {
    let mut rig = Rig::new("zoom");
    let p = rig.at(2.0, 0, 0.5);
    rig.move_to(p, NONE);
    let before = rig.app.layout();
    rig.frame(vec![Event::Zoom(2.0)], NONE);
    let after = rig.app.layout();
    assert_eq!(after.pps, before.pps * 2.0);
    let under = after.scroll_t + (p.x - after.lanes.left()) as f64 / after.pps;
    assert!((under - 2.0).abs() < 1e-6);
    // Zooming out stops while the timeline still fills most of the view.
    for _ in 0..40 {
        rig.frame(vec![Event::Zoom(0.5)], NONE);
    }
    let l = rig.app.layout();
    assert!(l.pps * 30.0 >= l.lanes.width() as f64 * 0.69, "zoomed out past the content");
    assert!(rig.vertices > 0);
}

#[test]
fn an_idea_saves_itself_and_opens_again_with_its_waveforms() {
    let home = scratch("idea-home");
    let mut rig = Rig::new("idea");
    assert!(rig.app.store().is_none(), "nothing is written before there is something to keep");
    rig.wait(0.5);
    assert!(rig.app.store().is_none() && rig.app.session().dirty());
    rig.wait(1.0);
    let store = rig.app.store().expect("a second after the last change the idea is saved").clone();
    assert_eq!(store.dir().parent(), Some(home.join("Ideas").as_path()));
    assert!(store.name().starts_with("Idea 20") && store.document().is_file() && !rig.app.session().dirty());

    // An edit is saved too, into the same folder; a drag only once it has ended.
    let from = rig.at(2.0, 0, 0.6);
    rig.press(from, CMD);
    rig.move_to(from + vec2(60.0, 0.0), CMD);
    rig.wait(2.0);
    assert!(rig.app.session().dirty(), "half a drag is not saved");
    rig.release(from + vec2(60.0, 0.0), CMD);
    rig.wait(1.5);
    assert!(!rig.app.session().dirty());
    assert_eq!(std::fs::read_dir(home.join("Ideas")).unwrap().count(), 1);
    let saved = rig.app.session().project().clone();
    assert_eq!(saved.all_tracks()[0].items().next().unwrap().start, 1.0);

    // Peaks were cached under the content hash; both files have the same content.
    let cached: Vec<_> = std::fs::read_dir(home.join("Cache/peaks")).unwrap().flatten().collect();
    assert_eq!(cached.len(), 1);
    assert_eq!(cached[0].file_name().to_string_lossy(), format!("{}.peaks", saved.sources[0].hash));
    assert_eq!(saved.sources[0].hash, saved.sources[1].hash);

    // A second window opens the folder: the same project, with its audio and waveforms.
    let reopened = Rig::open("idea", vec![store.dir().to_path_buf()]);
    assert_eq!(reopened.app.session().project(), &saved);
    assert_eq!(reopened.app.store(), Some(&store));
    assert!(reopened.vertices > 800, "only {} waveform vertices after reopening", reopened.vertices);
    assert!(!reopened.app.session().dirty() && reopened.app.session().undo_title().is_none());
}

#[test]
fn a_missing_file_is_reported_and_the_rest_still_opens() {
    let mut rig = Rig::new("missing");
    rig.app.save();
    let store = rig.app.store().unwrap().clone();
    std::fs::remove_file(wav("missing-two.wav")).unwrap();
    let options = Options {
        paths: vec![store.document()],
        started: Instant::now(),
        audio: false,
        simulated: None,
        ideas_dir: scratch("missing-ideas"),
        cache_dir: scratch("missing-cache"),
        machine_path: scratch("missing-cache").join("settings.json"),
        settings_path: scratch("missing-cache").join("settings.toml"),
        themes_dir: scratch("missing-cache").join("themes"),
        keymap_path: scratch("missing-cache").join("keymap.toml"),
        plugin_dirs: Vec::new(),
        finder: false,
    };
    let mut reopened = Rig::with_app("missing-reopened", App::new(options));
    for _ in 0..500 {
        reopened.frame(vec![], NONE);
        if reopened.app.loading() == 0 && reopened.app.session().project().all_tracks().len() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    reopened.frame(vec![], NONE);
    assert_eq!(reopened.app.session().project().all_tracks().len(), 2);
    assert!(reopened.app.message().contains("missing-two.wav"), "{}", reopened.app.message());
    assert!(reopened.vertices > 400, "the file that is there still shows its waveform");
}

#[test]
fn a_glide_during_playback_moves_the_playhead_and_playback_follows_at_the_end() {
    let mut rig = Rig::new("glide");
    rig.key(Key::Space, NONE);
    let held = |pressed| {
        vec![Event::Key { key: Key::CloseBracket, physical_key: Some(Key::CloseBracket), pressed, repeat: false, modifiers: CMD }]
    };
    rig.frame(held(true), CMD);
    let mut last = rig.app.session().view().cursor;
    for _ in 0..30 {
        rig.frame(vec![], CMD);
        let now = rig.app.session().view().cursor;
        assert!(now > last, "the playhead glides on every frame and is not pulled back to where playback is");
        last = now;
    }
    assert!(last > 1.0, "half a second of gliding covered only {last} s");
    // Letting go sends playback to the playhead, which stays where it was put.
    rig.frame(held(false), NONE);
    rig.frame(vec![], NONE);
    assert!((rig.app.session().view().cursor - last).abs() < 0.1);
    rig.key(Key::Space, NONE);
}

#[test]
fn r_always_has_a_track_to_record_on_and_the_header_picks_its_input() {
    // In an empty project `R` makes an armed track. These tests have no audio, so the
    // recording itself is refused, and said to be.
    let mut rig = Rig::open("record-empty", vec![]);
    rig.key(Key::R, NONE);
    let state: Vec<(&str, bool)> = rig.tracks().iter().map(|t| (t.props.name.as_str(), t.props.armed)).collect();
    assert_eq!(state, [("Audio 1", true)]);
    assert!(!rig.app.recording());
    assert!(rig.app.message().starts_with("cannot record"), "{}", rig.app.message());
    // With a track armed already, no other is added.
    rig.key(Key::R, NONE);
    assert_eq!(rig.tracks().len(), 1);

    // The input shown left of the four buttons opens a menu: each input, then the stereo pairs.
    // With no device to ask, there are two inputs.
    let label = rig.head(0).input.unwrap().center();
    let input = |rig: &Rig| rig.tracks()[0].props.input.map(|i| (i.first, i.count));
    assert_eq!(input(&rig), None);
    rig.click(label, NONE);
    let rows = rig.app.input_menu();
    assert_eq!(rows.len(), 3);
    rig.click(rows[1].center(), NONE);
    assert_eq!(input(&rig), Some((2, 1)));
    assert!(rig.app.input_menu().is_empty(), "choosing closes the menu");
    rig.click(label, NONE);
    rig.click(rig.app.input_menu()[2].center(), NONE);
    assert_eq!(input(&rig), Some((1, 2)));
    assert_eq!(rig.app.session().undo_title(), Some("Set the input tracks record from"));

    // A press elsewhere, or Escape, closes the menu and does nothing else.
    let cursor = rig.app.session().view().cursor;
    rig.click(label, NONE);
    rig.click(rig.at(3.0, 0, -0.2), NONE);
    assert!(rig.app.input_menu().is_empty());
    assert_eq!(rig.app.session().view().cursor, cursor);
    rig.click(label, NONE);
    rig.key(Key::Escape, NONE);
    assert!(rig.app.input_menu().is_empty());
    assert_eq!(input(&rig), Some((1, 2)));
    assert!(rig.tracks()[0].props.armed);
}

#[test]
fn measuring_latency_needs_audio_and_a_stopped_transport() {
    const SHIFT_CMD: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: true, command: true };
    let mut rig = Rig::new("latency");
    rig.key(Key::L, SHIFT_CMD);
    assert_eq!(rig.app.message(), "cannot measure latency: audio is off");
    rig.key(Key::Space, NONE);
    rig.key(Key::L, SHIFT_CMD);
    assert_eq!(rig.app.message(), "stop the transport before measuring latency");
}

#[test]
fn item_edges_and_the_playhead_win_over_the_grid() {
    let mut rig = Rig::new("magnet");
    // With ⌘ the grid is off: the first item now ends off the grid, at about 3.1 s.
    rig.drag(rig.at(3.97, 0, 0.5), rig.at(3.07, 0, 0.5), CMD);
    let edge = rig.items(0)[0].end();
    assert!((edge - 3.1).abs() < 0.01 && (edge / 0.25).fract() > 0.01, "{edge}");

    // The second item, dragged to start two points from that edge, lands on it.
    let grab = rig.at(1.0, 1, 0.6);
    rig.drag(grab, rig.at(1.0 + edge + 0.03, 1, 0.6), NONE);
    assert!((rig.items(1)[0].start - edge).abs() < 1e-9, "{}", rig.items(1)[0].start);
    // The end of an item is drawn to things too: here to the playhead, put off the grid.
    let ruler = rig.app.layout().ruler.center().y;
    rig.click(pos2(rig.at(9.33, 0, 0.0).x, ruler), CMD);
    let playhead = rig.app.session().view().cursor;
    assert!((playhead - 9.33).abs() < 0.01);
    let by = playhead - 0.04 - (edge + 4.0);
    rig.drag(rig.at(edge + 1.0, 1, 0.6), rig.at(edge + 1.0 + by, 1, 0.6), NONE);
    assert!((rig.items(1)[0].end() - playhead).abs() < 1e-9, "{}", rig.items(1)[0].end());
    // Out of reach of any of them it is the grid again, and ⌘ switches both off.
    let start = rig.items(1)[0].start;
    rig.drag(rig.at(start + 1.0, 1, 0.6), rig.at(start + 2.0, 1, 0.6), NONE);
    assert_eq!(rig.items(1)[0].start, 6.25);
    rig.drag(rig.at(7.0, 1, 0.6), rig.at(7.0 + playhead - 4.0 - 6.25 + 0.04, 1, 0.6), CMD);
    assert!((rig.items(1)[0].end() - playhead - 0.04).abs() < 0.01, "{}", rig.items(1)[0].end());

    // A click in the ruler is drawn to an item edge.
    rig.click(pos2(rig.at(edge - 0.04, 0, 0.0).x, ruler), NONE);
    assert!((rig.app.session().view().cursor - edge).abs() < 1e-9);
}

#[test]
fn g_and_the_glue_tool_undo_a_split() {
    let mut rig = Rig::new("glue");
    rig.key(Key::Num3, NONE);
    rig.click(rig.at(1.5, 0, 0.5), NONE);
    rig.click(rig.at(2.5, 0, 0.5), NONE);
    assert_eq!(rig.items(0).len(), 3);
    // The Glue tool joins the clicked piece with its neighbours.
    rig.key(Key::Num4, NONE);
    rig.click(rig.at(2.0, 0, 0.5), NONE);
    assert_eq!(rig.items(0).len(), 1);
    assert_eq!((rig.items(0)[0].start, rig.items(0)[0].len), (0.0, 4.0));

    // G does the same for the selection; with nothing to join it says so.
    rig.key(Key::Z, CMD);
    assert_eq!(rig.items(0).len(), 3);
    rig.key(Key::Num1, NONE);
    rig.key(Key::A, CMD);
    rig.key(Key::G, NONE);
    assert_eq!(rig.items(0).len(), 1);
    rig.key(Key::G, NONE);
    assert!(rig.app.message().contains("can be glued"), "{}", rig.app.message());
}

#[test]
fn the_keymap_file_rebinds_keys_and_is_read_again_when_it_changes() {
    let keymap = "[[bind]]\nkey = \"x\"\naction = \"item.split_at_cursor\"\n\n[[bind]]\nkey = \"s\"\naction = \"none\"\n\n\
                  [[bind]]\nkey = \"q\"\naction = \"item.explode\"\n";
    let test = "keymap";
    let mut rig = Rig::open_with_keymap(test, vec![wav("keymap-one.wav"), wav("keymap-two.wav")], Some(keymap));
    assert_eq!(rig.app.keymap_problems(), ["bind 3 (q): there is no action \"item.explode\""]);
    assert_eq!(rig.app.shortcut("item.split_at_cursor").as_deref(), Some("X"));
    rig.stand_at(2.0);
    rig.key(Key::S, NONE);
    assert_eq!(rig.items(0).len(), 1, "S was turned off");
    rig.key(Key::X, NONE);
    assert_eq!(rig.items(0).len(), 2);
    // The built-in keys that the file does not mention still work.
    rig.key(Key::Z, CMD);
    assert_eq!(rig.items(0).len(), 1);

    std::fs::write(Rig::keymap_path(test), "[[bind]]\nkey = \"shift+k\"\naction = \"track.add\"\nargs = { name = \"Keys\" }\n")
        .unwrap();
    rig.wait(1.0);
    assert_eq!(rig.app.keymap_problems(), [""; 0]);
    rig.key(Key::S, NONE);
    assert_eq!(rig.items(0).len(), 2, "S is back");
    rig.key(Key::K, SHIFT);
    assert_eq!(rig.tracks().last().unwrap().props.name, "Keys");
}

#[test]
fn tools_and_bars_keep_their_keys() {
    let mut rig = Rig::new("builtin-keys");
    rig.key(Key::Num3, NONE);
    assert_eq!(rig.app.tool(), 2);
    rig.key(Key::Num1, NONE);
    assert_eq!(rig.app.tool(), 0);
    rig.key(Key::CloseBracket, NONE);
    assert_eq!(rig.app.session().view().cursor, 2.0);
    // With ⇧ the key types a brace; it is still the bracket key.
    rig.frame(
        vec![Event::Key { key: Key::CloseCurlyBracket, physical_key: None, pressed: true, repeat: false, modifiers: SHIFT }],
        SHIFT,
    );
    assert_eq!(rig.app.session().view().cursor, 10.0);
    rig.key(Key::OpenBracket, NONE);
    assert_eq!(rig.app.session().view().cursor, 8.0);
    // ⌘] glides for as long as it is held, and stops when ⌘ is let go.
    rig.frame(
        vec![Event::Key {
            key: Key::CloseBracket,
            physical_key: Some(Key::CloseBracket),
            pressed: true,
            repeat: false,
            modifiers: CMD,
        }],
        CMD,
    );
    rig.frame(vec![], CMD);
    let glided = rig.app.session().view().cursor;
    assert!(glided > 8.0);
    rig.frame(vec![], NONE);
    rig.frame(vec![], NONE);
    let stopped = rig.app.session().view().cursor;
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.session().view().cursor, stopped);
}

#[test]
fn the_palette_finds_and_runs_actions_and_keeps_typing_to_itself() {
    let mut rig = Rig::new("palette");
    rig.stand_at(2.0);
    assert_eq!(rig.selected(), 1);
    rig.key(Key::K, CMD);
    let listed = rig.app.palette().expect("the palette is open");
    assert!(listed.contains(&"item.glue") && listed.contains(&"transport.toggle_play") && !listed.contains(&"cursor.glide"));
    // What is typed is searched for, not run: `s` does not split and `m` does not mute.
    rig.text("split ms");
    assert_eq!(rig.items(0).len(), 1);
    assert!(!rig.items(0)[0].mute);
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"item.split_at_cursor"));
    // Nor does a click reach the timeline under the palette: it only closes it.
    rig.click(pos2(1300.0, 600.0), NONE);
    assert_eq!(rig.app.palette(), None);
    assert!(rig.app.session().view().cursor < 2.1);
    assert_eq!(rig.selected(), 1);

    rig.key(Key::K, CMD);
    // "split" alone finds the Split tool first; a word more tells them apart.
    rig.text("split it");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.palette(), None);
    assert_eq!(rig.items(0).len(), 2);
    rig.key(Key::K, CMD);
    // What has nothing to work on comes after what has: with no track selected, muting
    // tracks ranks below muting the selected item.
    rig.text("mute");
    let listed = rig.app.palette().unwrap();
    let place = |id: &str| listed.iter().position(|listed| *listed == id).unwrap();
    assert!(place("item.toggle_mute") < place("track.toggle_mute"));
    // A click on a line runs it.
    let row = rig.app.palette_rows()[place("item.toggle_mute")];
    rig.click(row.center(), NONE);
    assert_eq!(rig.app.palette(), None);
    assert!(rig.items(0).iter().any(|item| item.mute));
    // What was run last leads the list the next time. Escape closes the palette and
    // nothing else: the selection stays.
    rig.key(Key::K, CMD);
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"item.toggle_mute"));
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.app.palette(), None);
    // The split item leaves only its later piece selected.
    assert_eq!(rig.selected(), 1);
}

#[test]
fn the_palette_asks_for_arguments() {
    let mut rig = Rig::new("palette-options");
    rig.key(Key::K, CMD);
    rig.text("add track");
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"track.add"));
    rig.key(Key::Tab, NONE);
    rig.text("Bass");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.tracks().last().unwrap().props.name, "Bass");
    assert_eq!(rig.app.session().undo_title(), Some("Add track"));

    // Actions are found under other names too: "new" is not in "Add track".
    rig.key(Key::K, CMD);
    rig.text("new");
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"track.add"));
    rig.key(Key::Backspace, CMD);
    rig.text("cut");
    let listed = rig.app.palette().unwrap();
    assert!(listed.contains(&"tool.split") && listed.contains(&"item.split_at"));
    rig.key(Key::Escape, NONE);

    // An action that cannot do without an argument asks for it on Enter, and says what
    // is wrong with what was typed.
    rig.key(Key::K, CMD);
    rig.text("set track gain");
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"track.set_gain"));
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.palette_rows().len(), 1);
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.palette_note(), "argument \"db\" is required");
    rig.text("loud");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.palette_note(), "db must be a number");
    for _ in 0..4 {
        rig.key(Key::Backspace, NONE);
    }
    rig.text("-6");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.palette(), None);
    assert_eq!(rig.tracks().last().unwrap().props.gain_db, -6.0);
}

#[test]
fn bar_steps_and_the_ruler_follow_a_new_tempo() {
    let mut rig = Rig::new("tempo");
    rig.key(Key::K, CMD);
    rig.text("set tempo");
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"tempo.set"));
    rig.key(Key::Enter, NONE);
    rig.key(Key::Enter, NONE);
    rig.text("60");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.palette(), None);
    assert_eq!(rig.app.session().undo_title(), Some("Set tempo"));
    // At 60 bpm in 4/4 a bar is 4 s.
    rig.key(Key::CloseBracket, NONE);
    assert_eq!(rig.app.session().view().cursor, 4.0);
    rig.key(Key::CloseBracket, NONE);
    assert_eq!(rig.app.session().view().cursor, 8.0);
    assert_eq!(rig.items(0)[0].start, 0.0);
    // Standing on the third bar, the tempo goes back to 120 from there: 2 s bars after
    // two of 4 s.
    rig.key(Key::K, CMD);
    rig.text("set tempo");
    rig.key(Key::Enter, NONE);
    rig.key(Key::Enter, NONE);
    rig.text("120");
    rig.key(Key::Enter, NONE);
    rig.key(Key::CloseBracket, NONE);
    assert_eq!(rig.app.session().view().cursor, 10.0);
    rig.key(Key::OpenBracket, NONE);
    rig.key(Key::OpenBracket, NONE);
    assert_eq!(rig.app.session().view().cursor, 4.0);
}

#[test]
fn the_palette_binds_a_key_and_asks_before_taking_one() {
    let test = "palette-bind";
    let mut rig = Rig::new(test);
    rig.key(Key::K, CMD);
    rig.text("glue tool");
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"tool.glue"));
    rig.key(Key::B, CMD);
    // J is free: it is bound at once, and written to the file. The letter the key types
    // comes with the press and is not for the search.
    let press = Event::Key { key: Key::J, physical_key: Some(Key::J), pressed: true, repeat: false, modifiers: NONE };
    rig.frame(vec![press, Event::Text("j".into())], NONE);
    rig.frame(vec![Event::Key { key: Key::J, physical_key: Some(Key::J), pressed: false, repeat: false, modifiers: NONE }], NONE);
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"tool.glue"));
    assert_eq!(rig.app.palette_note(), "J is now Glue tool");
    let file = std::fs::read_to_string(Rig::keymap_path(test)).unwrap();
    assert!(file.ends_with("[[bind]]\nkey = \"j\"\naction = \"tool.glue\"\n"), "{file}");
    // S splits: it is only taken when it is pressed a second time.
    rig.key(Key::B, CMD);
    rig.key(Key::S, NONE);
    assert_eq!(rig.app.shortcut("item.split_at_cursor").as_deref(), Some("S"));
    rig.key(Key::S, NONE);
    assert_eq!(rig.app.palette_note(), "S is now Glue tool");
    assert_eq!(rig.app.shortcut("item.split_at_cursor"), None);
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.app.keymap_problems(), [""; 0]);

    rig.stand_at(2.0);
    rig.key(Key::S, NONE);
    assert_eq!((rig.app.tool(), rig.items(0).len()), (3, 1));
    rig.key(Key::Num1, NONE);
    rig.key(Key::J, NONE);
    assert_eq!(rig.app.tool(), 3);
}

#[test]
fn double_clicking_a_track_name_edits_it_in_place() {
    let mut rig = Rig::new("rename");
    rig.click(rig.name_of(1), NONE);
    assert_eq!(rig.app.renaming(), None, "one click only selects");
    rig.click(rig.name_of(1), NONE);
    assert_eq!(rig.app.renaming(), Some("rename-two"));

    // Typing goes to the name: M and ⌘⇧D would otherwise mute and duplicate.
    rig.key(Key::M, NONE);
    rig.key(Key::D, Modifiers { shift: true, ..CMD });
    assert_eq!(rig.tracks().len(), 2);
    rig.key(Key::Backspace, CMD);
    rig.text("Lead");
    rig.frame(vec![Event::Paste(" vox\n".into())], NONE);
    rig.key(Key::Backspace, NONE);
    assert_eq!(rig.app.renaming(), Some("Lead vo"));
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.renaming(), None);
    assert_eq!(rig.track_names(), ["rename-one", "Lead vo"]);
    assert_eq!(rig.app.session().undo_title(), Some("Rename tracks"));
    assert!(rig.tracks().iter().all(|t| !t.props.mute));

    rig.key(Key::Z, CMD);
    assert_eq!(rig.track_names(), ["rename-one", "rename-two"]);
}

#[test]
fn escape_cancels_a_rename_and_a_click_elsewhere_commits_it() {
    let mut rig = Rig::new("rename-end");
    rig.click(rig.name_of(0), NONE);
    rig.click(rig.name_of(0), NONE);
    rig.text("X");
    rig.key(Key::Escape, NONE);
    assert_eq!((rig.app.renaming(), rig.track_names()[0].as_str()), (None, "rename-end-one"));
    assert_eq!(rig.app.session().undo_title(), Some("Import audio"));

    rig.wait(1.0);
    rig.click(rig.name_of(0), NONE);
    rig.click(rig.name_of(0), NONE);
    rig.key(Key::Backspace, CMD);
    rig.text("Drums");
    rig.click(rig.at(6.0, 1, 0.6), NONE);
    assert_eq!(rig.app.renaming(), None);
    assert_eq!(rig.track_names()[0], "Drums");

    // An empty name is not a name: the old one stays.
    rig.wait(1.0);
    rig.click(rig.name_of(0), NONE);
    rig.click(rig.name_of(0), NONE);
    rig.key(Key::Backspace, CMD);
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.track_names()[0], "Drums");
    assert_eq!(rig.app.message(), "");
}

#[test]
fn two_clicks_on_different_tracks_do_not_edit() {
    let mut rig = Rig::new("rename-two-tracks");
    rig.click(rig.name_of(0), NONE);
    rig.click(rig.name_of(1), NONE);
    assert_eq!(rig.app.renaming(), None);
}

#[test]
fn shift_and_cmd_click_extend_and_toggle_the_track_selection() {
    let mut rig = Rig::new("track-select");
    rig.click(rig.name_of(0), NONE);
    assert_eq!(rig.selected_tracks(), 1);
    rig.click(rig.name_of(1), SHIFT);
    assert_eq!(rig.selected_tracks(), 2);
    rig.click(rig.name_of(0), CMD);
    assert_eq!(rig.selected_tracks(), 1, "⌘ takes one out");
    rig.click(rig.name_of(0), CMD);
    assert_eq!(rig.selected_tracks(), 2, "and puts it back");
    assert_eq!(rig.app.renaming(), None);

    // A header button works on every selected track.
    let mute = rig.head(0).buttons.unwrap()[0].center();
    rig.click(mute, NONE);
    assert!(rig.tracks().iter().all(|t| t.props.mute));
    rig.click(rig.name_of(1), NONE);
    assert_eq!(rig.selected_tracks(), 1);
}

#[test]
fn cmd_shift_d_duplicates_the_selected_tracks_without_their_items() {
    let mut rig = Rig::new("dup-empty");
    rig.click(rig.name_of(0), NONE);
    rig.key(Key::D, Modifiers { shift: true, ..CMD });
    assert_eq!(rig.track_names(), ["dup-empty-one", "dup-empty-one", "dup-empty-two"]);
    assert_eq!((rig.items(0).len(), rig.items(1).len(), rig.items(2).len()), (1, 0, 1));
    assert_eq!(rig.app.session().undo_title(), Some("Duplicate track without content"));
    assert_eq!(rig.app.session().view().selection.tracks, [rig.tracks()[1].id].into());
    assert_eq!(rig.app.shortcut("track.duplicate_empty").as_deref(), Some("⇧⌘D"));
    // ⌘D is still the items' duplicate.
    assert_eq!(rig.app.shortcut("item.duplicate").as_deref(), Some("⌘D"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.tracks().len(), 2);
}

#[test]
fn an_alt_drag_places_a_copy_and_leaves_the_item() {
    let mut rig = Rig::new("alt-drag");
    let original = rig.items(0)[0].clone();
    let (from, to) = (rig.at(2.0, 0, 0.6), rig.at(2.0, 0, 0.6) + vec2(120.0, 0.0));
    rig.press(from, ALT);
    rig.move_to(from + vec2(60.0, 0.0), ALT);
    rig.move_to(to, ALT);
    assert_eq!(rig.items(0).len(), 2, "the copy follows the pointer while the drag lasts");
    rig.release(to, ALT);

    let items = rig.items(0);
    assert_eq!(items.len(), 2);
    assert!(items.contains(&original), "the original stays where it was");
    let copy = items.iter().find(|i| i.id != original.id).unwrap();
    assert_eq!((copy.start, copy.len, copy.offset().unwrap(), copy.source()), (2.0, 4.0, 0.0, original.source()));
    assert_eq!(rig.app.session().view().selection.items, [copy.id].into());
    assert_eq!(rig.app.session().undo_title(), Some("Duplicate items"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.items(0), [original]);
    assert_eq!(rig.app.session().undo_title(), Some("Import audio"), "the drag was a single step");
}

#[test]
fn the_alt_key_is_read_when_the_drag_starts() {
    let mut rig = Rig::new("alt-late");
    // ⌥ pressed during a plain drag does not turn it into a copy.
    let (from, to) = (rig.at(2.0, 0, 0.6), rig.at(2.0, 0, 0.6) + vec2(120.0, 0.0));
    rig.press(from, NONE);
    rig.move_to(to, ALT);
    rig.release(to, ALT);
    assert_eq!(rig.items(0).len(), 1);
    assert_eq!(rig.app.session().undo_title(), Some("Move items"));

    // And one that began with ⌥ stays a copy when it is let go.
    let (from, to) = (rig.at(4.0, 0, 0.6), rig.at(4.0, 0, 0.6) + vec2(0.0, 80.0));
    rig.press(from, ALT);
    rig.move_to(to, NONE);
    rig.release(to, NONE);
    assert_eq!((rig.items(0).len(), rig.items(1).len()), (1, 2));
}

#[test]
fn edits_made_just_before_a_crash_come_back_and_are_saved() {
    let mut rig = Rig::new("crash");
    rig.wait(1.5);
    let store = rig.app.store().expect("the idea is saved").clone();
    let journal = store.dir().join(".moody").join("journal");
    assert_eq!(std::fs::read_to_string(&journal).unwrap().lines().count(), 1, "a saved document has an empty journal");

    let from = rig.at(2.0, 0, 0.6);
    rig.drag(from, from + vec2(60.0, 0.0), CMD);
    rig.wait(0.2);
    assert!(rig.app.session().dirty(), "not saved yet");
    let edited = rig.app.session().project().clone();
    assert_ne!(rig.items(0)[0].start, 0.0);
    assert_eq!(std::fs::read_to_string(&journal).unwrap().lines().count(), 2);
    // The app is dropped without `on_exit`, as a crash would.
    drop(rig);
    assert_ne!(moody_core::Store::open(store.dir()).unwrap().1, edited, "the document on disk is the old one");

    let reopened = Rig::open("crash", vec![store.dir().to_path_buf()]);
    assert_eq!(reopened.app.session().project(), &edited);
    assert_eq!(reopened.app.message(), "Recovered 1 change from before the crash");
    assert!(!reopened.app.session().dirty());
    assert_eq!(moody_core::Store::open(store.dir()).unwrap().1, edited);
    assert_eq!(std::fs::read_to_string(&journal).unwrap().lines().count(), 1);
}

#[test]
fn a_journal_that_cannot_be_written_is_reported_and_tried_again_at_the_next_save() {
    let mut rig = Rig::new("journal-error");
    rig.wait(1.5);
    let store = rig.app.store().unwrap().clone();
    let moody = store.dir().join(".moody");
    std::fs::remove_dir_all(&moody).unwrap();
    // A file where the folder was: the journal cannot be written, and neither started.
    std::fs::write(&moody, "").unwrap();
    let from = rig.at(2.0, 0, 0.6);
    rig.drag(from, from + vec2(60.0, 0.0), CMD);
    // The open file still takes the entry; it is the next journal that cannot be started.
    rig.wait(1.5);
    assert!(!rig.app.session().dirty(), "the app saves all the same");
    assert!(rig.app.message().starts_with("no crash journal"), "{}", rig.app.message());
    std::fs::remove_file(&moody).unwrap();
    let from = rig.at(2.0, 1, 0.6);
    rig.drag(from, from + vec2(60.0, 0.0), CMD);
    rig.wait(1.5);
    assert!(moody.join("journal").is_file(), "the next save started a journal again");
}

#[test]
fn zoom_and_scroll_are_kept_with_the_project_and_deleting_moody_loses_only_them() {
    let mut rig = Rig::new("view");
    rig.wait(1.5);
    let store = rig.app.store().unwrap().clone();
    // Zooming at the right end of the content moves the scroll as well.
    let p = rig.at(3.5, 0, 0.5);
    rig.move_to(p, NONE);
    rig.frame(vec![Event::Zoom(3.0)], NONE);
    let before = rig.app.layout();
    assert!(before.pps > 100.0 && before.scroll_t > 0.0);
    rig.wait(0.5);
    assert!(!store.view_file().exists(), "not written while it has only just changed");
    rig.wait(1.0);
    assert!(store.view_file().is_file());

    let reopened = Rig::open("view", vec![store.dir().to_path_buf()]);
    let after = reopened.app.layout();
    assert_eq!((after.pps, after.scroll_t, after.track_h), (before.pps, before.scroll_t, before.track_h));
    drop(reopened);

    // Garbage is ignored; without the folder the project is as it was.
    std::fs::write(store.view_file(), "{\"pps\": -4}").unwrap();
    let ignored = Rig::open("view", vec![store.dir().to_path_buf()]);
    assert_eq!(ignored.app.message(), "");
    drop(ignored);
    std::fs::remove_dir_all(store.dir().join(".moody")).unwrap();
    let bare = Rig::open("view", vec![store.dir().to_path_buf()]);
    assert_ne!(bare.app.layout().pps, before.pps);
    assert_eq!(bare.tracks().len(), 2);
}

#[test]
fn c_adds_a_click_track_and_then_mutes_it() {
    let mut rig = Rig::new("click");
    rig.key(Key::C, NONE);
    let names: Vec<&str> = rig.tracks().iter().map(|t| t.props.name.as_str()).collect();
    assert_eq!(names, ["Click", "click-one", "click-two"]);
    assert!(rig.tracks()[0].is_click() && !rig.tracks()[0].props.mute);
    assert!(rig.items(0)[0].source().is_none());
    // A few frames draw its ticks: nothing looks for a source it does not have.
    rig.wait(0.05);
    rig.key(Key::C, NONE);
    assert!(rig.tracks()[0].props.mute);
    assert_eq!(rig.tracks().len(), 3);
}

#[test]
fn a_click_track_header_has_no_record_arm_or_input_and_its_place_does_nothing() {
    let mut rig = Rig::new("click-header");
    rig.key(Key::C, NONE);
    let (click, other) = (rig.head(0), rig.head(1));
    assert!(rig.tracks()[0].is_click() && click.two_lines);
    assert!(click.arm.is_none() && click.input.is_none());
    let header = |rig: &Rig, row| rig.row_rect(row).with_max_x(rig.app.layout().lanes.left());
    assert_eq!(rig.texts_in(header(&rig, 0)), ["Click", "M", "S", "F", "stereo"]);
    assert_eq!(rig.texts_in(header(&rig, 1)), ["click-header-one", "M", "S", "R", "in 1", "F", "stereo"]);
    // What it keeps lines up with the other tracks.
    let xs = |r: Option<egui::Rect>| r.map(|r| (r.left(), r.right()));
    for n in 0..2 {
        assert_eq!(xs(click.buttons.map(|b| b[n])), xs(other.buttons.map(|b| b[n])));
    }
    assert_eq!((xs(click.freeze), xs(click.format)), (xs(other.freeze), xs(other.format)));

    // A press where R and the input would be arms nothing and opens no menu.
    let y = |r: egui::Rect| click.buttons.unwrap()[0].center().y + r.center().y - other.buttons.unwrap()[0].center().y;
    let (arm, input) = (other.arm.unwrap(), other.input.unwrap());
    rig.click(pos2(arm.center().x, y(arm)), NONE);
    rig.click(pos2(input.center().x, y(input)), NONE);
    assert!(rig.app.input_menu().is_empty());
    assert!(rig.tracks().iter().all(|t| !t.props.armed));

    // Its mixer strip has no R either, and a press in its place says nothing.
    rig.key(Key::Num1, CMD);
    let (strip, beside) = (rig.strip(0), rig.strip(1));
    let buttons = |s: &moody_ui::StripLayout| s.buttons.unwrap().iter().fold(egui::Rect::NOTHING, |a, b| a.union(*b));
    let has_arm = |rig: &Rig, s: &moody_ui::StripLayout| rig.texts_in(buttons(s)).iter().any(|t| t == "R");
    assert!(!has_arm(&rig, &strip) && has_arm(&rig, &beside), "{:?}", rig.texts_in(buttons(&strip)));
    let message = rig.app.message().to_string();
    rig.click(strip.buttons.unwrap()[3].center(), NONE);
    assert_eq!(rig.app.message(), message);
    assert!(rig.tracks().iter().all(|t| !t.props.armed));
}

#[test]
fn a_click_track_armed_in_its_file_does_not_record() {
    let mut rig = Rig::new("click-armed");
    rig.key(Key::C, NONE);
    // As a project saved before arming a click was refused would have it.
    let mut track = rig.tracks()[0].clone();
    track.props.armed = true;
    let op = moody_model::Op::SetTrack { id: track.id, props: track.props };
    rig.app.session_mut().edit("Arm the click", |t| t.apply(op)).unwrap();
    rig.frame(vec![], NONE);
    // `R` finds no track to record on, so it makes one, as in an empty project.
    rig.key(Key::R, NONE);
    let names: Vec<&str> = rig.tracks().iter().filter(|t| t.props.armed).map(|t| t.props.name.as_str()).collect();
    assert_eq!(names, ["Click", "Audio 4"]);
}

#[test]
fn the_settings_file_chooses_the_theme_and_is_read_again_when_it_changes() {
    let test = "settings-theme";
    let mut rig = Rig::open_with_files(test, vec![], None, Some("theme = \"light\"\n"));
    assert_eq!((rig.app.theme_name(), rig.app.theme_token("bg").as_deref()), ("light", Some("#e9e8e4")));
    assert_eq!(rig.app.settings_problems(), [""; 0]);

    rig.write_config(test, "settings.toml", "theme = \"dark\"\nsnap_distance = 20\n");
    assert_eq!((rig.app.theme_name(), rig.app.theme_token("bg").as_deref()), ("dark", Some("#13141a")));
    assert_eq!(rig.app.setting("snap_distance").as_deref(), Some("20"));
    // Gone again: the defaults return.
    std::fs::remove_file(Rig::home(test).join("settings.toml")).unwrap();
    rig.wait(1.0);
    assert_eq!(rig.app.setting("snap_distance").as_deref(), Some("8"));
}

#[test]
fn a_bad_setting_is_reported_and_its_default_used() {
    let test = "settings-bad";
    let mut rig = Rig::open_with_files(test, vec![], None, Some("snap_distance = 900\nvolume = 11\ntheme = \"sepia\"\n"));
    assert_eq!(rig.app.setting("snap_distance").as_deref(), Some("8"));
    assert_eq!(rig.app.settings_problems().len(), 2);
    assert!(rig.app.settings_problems()[0].contains("out of range"), "{:?}", rig.app.settings_problems());
    // A theme that does not exist is the dark one, and says so.
    assert_eq!((rig.app.theme_name(), rig.app.theme_problems().len()), ("dark", 1));
    rig.write_config(test, "settings.toml", "snap_distance = 9\n");
    assert_eq!((rig.app.settings_problems().len(), rig.app.theme_problems().len()), (0, 0));
}

#[test]
fn a_user_theme_overrides_a_token_and_follows_its_file() {
    let test = "settings-user-theme";
    let mut rig = Rig::open_with_files(test, vec![], None, Some("theme = \"mine\"\n"));
    assert_eq!(rig.app.theme_problems().len(), 1, "no file yet");
    rig.write_config(test, "themes/mine.toml", "accent = \"#00ff00\"\n");
    assert_eq!(rig.app.theme_problems(), [""; 0]);
    assert_eq!((rig.app.theme_name(), rig.app.theme_token("accent").as_deref()), ("mine", Some("#00ff00")));
    assert_eq!(rig.app.theme_token("bg").as_deref(), Some("#13141a"));
    rig.write_config(test, "themes/mine.toml", "base = \"light\"\naccent = \"#0000ff\"\nglow = \"#fff\"\n");
    assert_eq!(
        (rig.app.theme_token("accent").as_deref(), rig.app.theme_token("bg").as_deref()),
        (Some("#0000ff"), Some("#e9e8e4"))
    );
    assert_eq!(rig.app.theme_problems().len(), 1);
}

#[test]
fn a_setting_is_changed_from_the_palette_and_written_to_the_file() {
    let test = "settings-palette";
    let mut rig = Rig::open_with_files(test, vec![], None, Some("# my notes\nsnap_distance = 4 # tight\n"));
    rig.key(Key::K, CMD);
    rig.text("snap distance");
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"setting.snap_distance"));
    rig.key(Key::Enter, NONE);
    // The field holds the current value; the new one replaces it.
    assert_eq!(rig.app.palette_rows().len(), 1);
    rig.key(Key::Backspace, CMD);
    rig.text("99");
    rig.key(Key::Enter, NONE);
    assert!(rig.app.palette().is_some() && rig.app.palette_note().contains("out of range"), "{}", rig.app.palette_note());
    rig.key(Key::Backspace, CMD);
    rig.text("12");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.palette(), None);
    assert_eq!(rig.app.setting("snap_distance").as_deref(), Some("12"));
    let file = std::fs::read_to_string(Rig::home(test).join("settings.toml")).unwrap();
    assert_eq!(file, "# my notes\nsnap_distance = 12 # tight\n");

    // The theme is found by its explanation too, and the toggle writes it, with its
    // documentation, into a file that did not have it.
    rig.key(Key::K, CMD);
    rig.text("colours of the window");
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"setting.theme"));
    rig.key(Key::Escape, NONE);
    rig.key(Key::K, CMD);
    rig.text("light theme");
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"theme.toggle"));
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.theme_name(), "light");
    let file = std::fs::read_to_string(Rig::home(test).join("settings.toml")).unwrap();
    assert!(file.contains("snap_distance = 12 # tight\n") && file.ends_with("\ntheme = \"light\"\n"), "{file}");
    assert!(file.contains("# The colours of the window"), "{file}");
    rig.key(Key::K, CMD);
    rig.text("light theme");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.theme_name(), "dark");
}

#[test]
fn settings_change_what_they_are_wired_to() {
    let test = "settings-wired";
    let mut rig = Rig::open_with_files(test, vec![], None, Some("track_height = 100\n"));
    assert_eq!(rig.app.layout().track_h, 100.0);
    rig.write_config(test, "settings.toml", "track_height = 40\n");
    assert_eq!(rig.app.layout().track_h, 40.0);
}

#[test]
fn the_range_tool_draws_the_range_snapped_and_a_click_clears_it() {
    let mut rig = Rig::new("range-tool");
    rig.key(Key::Num2, NONE);
    assert_eq!(rig.app.tool(), 1);
    let title = rig.app.session().undo_title().map(str::to_string);
    // Across both tracks and over items, to the grid (an eighth, 0.25 s).
    rig.drag(rig.at(1.1, 0, 0.6), rig.at(2.6, 1, 0.6), NONE);
    assert!(near(range(&rig), Some((1.0, 2.5))), "{:?}", range(&rig));
    // Dragging backwards is the same range; the document and the selection are not touched.
    rig.drag(rig.at(3.1, 0, 0.6), rig.at(1.6, 0, 0.6), NONE);
    assert!(near(range(&rig), Some((1.5, 3.0))), "{:?}", range(&rig));
    assert_eq!((rig.app.session().undo_title().map(str::to_string), rig.selected()), (title, 0));
    // An edge is dragged out; the other one stays.
    rig.drag(rig.at(3.0, 0, 0.6), rig.at(3.5, 0, 0.6), NONE);
    assert!(near(range(&rig), Some((1.5, 3.5))), "{:?}", range(&rig));
    rig.drag(rig.at(1.5, 1, 0.6), rig.at(0.5, 1, 0.6), NONE);
    assert!(near(range(&rig), Some((0.5, 3.5))), "{:?}", range(&rig));
    // A click clears it, and ⌘ takes the range off the grid.
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    assert_eq!(range(&rig), None);
    rig.drag(rig.at(1.1, 0, 0.6), rig.at(2.6, 0, 0.6), CMD);
    assert!(near(range(&rig), Some((1.1, 2.6))), "{:?}", range(&rig));
}

#[test]
fn the_ruler_draws_the_range_with_any_tool_from_its_lower_half() {
    let mut rig = Rig::new("range-ruler");
    let top = rig.app.layout().ruler.bottom();
    let ruler = |rig: &Rig, secs: f64, y: f32| pos2(rig.at(secs, 0, 0.0).x, top + y);
    rig.drag(ruler(&rig, 1.0, -10.0), ruler(&rig, 3.0, -10.0), NONE);
    assert!(near(range(&rig), Some((1.0, 3.0))), "{:?}", range(&rig));
    assert_eq!(rig.app.tool(), 0);
    // The press still places the playhead, as it always did.
    assert!((rig.app.session().view().cursor - 1.0).abs() < 1e-3);
    // The upper half only places the playhead; a click on the lower half does not clear.
    rig.drag(ruler(&rig, 5.0, -24.0), ruler(&rig, 6.0, -24.0), NONE);
    assert!(near(range(&rig), Some((1.0, 3.0))));
    assert!((rig.app.session().view().cursor - 5.0).abs() < 1e-3);
    rig.click(ruler(&rig, 6.0, -10.0), NONE);
    assert!(near(range(&rig), Some((1.0, 3.0))));
    // With the Range tool the ruler draws anywhere, and a click clears.
    rig.key(Key::Num2, NONE);
    rig.drag(ruler(&rig, 2.0, -24.0), ruler(&rig, 4.0, -24.0), NONE);
    assert!(near(range(&rig), Some((2.0, 4.0))), "{:?}", range(&rig));
    rig.click(ruler(&rig, 6.0, -24.0), NONE);
    assert_eq!(range(&rig), None);
}

#[test]
fn escape_undoes_a_range_drag_then_deselects_then_clears_the_range() {
    let mut rig = Rig::new("range-escape");
    rig.key(Key::Num2, NONE);
    rig.drag(rig.at(1.0, 0, 0.6), rig.at(2.0, 0, 0.6), NONE);
    // Mid-drag, Escape puts the old range back.
    rig.press(rig.at(5.0, 0, 0.6), NONE);
    rig.move_to(rig.at(6.0, 0, 0.6), NONE);
    assert!(near(range(&rig), Some((5.0, 6.0))));
    rig.key(Key::Escape, NONE);
    assert!(near(range(&rig), Some((1.0, 2.0))));
    rig.release(rig.at(6.0, 0, 0.6), NONE);
    assert!(near(range(&rig), Some((1.0, 2.0))));
    // With something selected, the first Escape is the selection's.
    rig.key(Key::Num1, NONE);
    rig.click(rig.at(3.0, 0, 0.6), NONE);
    assert_eq!(rig.selected(), 1);
    rig.key(Key::Escape, NONE);
    assert!(rig.selected() == 0 && range(&rig).is_some());
    rig.key(Key::Escape, NONE);
    assert_eq!(range(&rig), None);
}

#[test]
fn l_loops_the_range_and_stops_when_there_is_none() {
    let mut rig = Rig::new("loop");
    rig.key(Key::L, NONE);
    assert!(!rig.app.looping());
    assert_eq!(rig.app.message(), "no range to loop");
    rig.key(Key::Num2, NONE);
    rig.drag(rig.at(1.0, 0, 0.6), rig.at(2.0, 0, 0.6), NONE);
    rig.key(Key::L, NONE);
    assert!(rig.app.looping());
    rig.key(Key::L, NONE);
    assert!(!rig.app.looping());
    rig.key(Key::L, NONE);
    assert!(rig.app.looping());
    // No range, no loop.
    rig.click(rig.at(3.0, 0, 0.6), NONE);
    rig.wait(0.05);
    assert!(!rig.app.looping());
}

#[test]
fn r_punches_in_at_the_playhead_or_the_range_with_the_pre_roll_before_it() {
    let test = "punch-plan";
    let mut rig = Rig::open_with_files(test, vec![wav("punch-plan.wav")], None, Some("pre_roll_bars = 1\n"));
    assert_eq!(rig.app.setting("post_roll").as_deref(), Some("0.5"));
    let plan = |rig: &Rig| {
        let p = rig.app.record_plan();
        (p.start, p.from, p.to)
    };
    let eq = |a: (f64, f64, Option<f64>), b: (f64, f64, Option<f64>)| {
        let to = match (a.2, b.2) {
            (Some(x), Some(y)) => (x - y).abs() < 1e-3,
            (x, y) => x == y,
        };
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3 && to
    };
    // 120 bpm in 4/4: a bar is 2 s. At the start there is nothing to run in from.
    assert!(eq(plan(&rig), (0.0, 0.0, None)));
    rig.stand_at(6.0);
    assert!(eq(plan(&rig), (4.0, 6.0, None)), "{:?}", plan(&rig));
    // With a range the take is the range, and the pre-roll comes before its start.
    rig.key(Key::Num2, NONE);
    rig.drag(rig.at(8.0, 0, 0.6), rig.at(12.0, 0, 0.6), NONE);
    assert!(eq(plan(&rig), (6.0, 8.0, Some(12.0))), "{:?}", plan(&rig));
    // Pre-roll off.
    rig.write_config(test, "settings.toml", "pre_roll_bars = 0\n");
    assert!(eq(plan(&rig), (8.0, 8.0, Some(12.0))), "{:?}", plan(&rig));
    // Recording needs audio, which these tests do not have; asking is refused, politely.
    rig.key(Key::R, NONE);
    assert!(!rig.app.recording() && !rig.app.pre_rolling());
    assert!(rig.app.message().starts_with("cannot record"), "{}", rig.app.message());
}

#[test]
fn double_clicking_empty_space_in_the_sections_lane_adds_a_section_and_alt_m_a_marker() {
    let mut rig = Rig::new("section-add");
    rig.click(rig.in_sections(5.0), NONE);
    assert!(rig.sections().is_empty(), "one click adds nothing");
    // The single click placed the playhead, as it does in these lanes.
    assert_eq!(rig.app.session().view().cursor, 5.0);
    rig.wait(1.0);
    rig.double_click(rig.in_sections(5.0));
    let sections = rig.sections();
    // The bar under the pointer, which starts at 4 s, for 8 bars of 2 s.
    assert_eq!((sections[0].name.as_str(), sections[0].start, sections[0].len), ("Section 1", 4.0, 16.0));
    assert!(sections[0].colour.is_some(), "it gets the next colour of the palette");
    assert_eq!(rig.app.session().undo_title(), Some("Add section"));
    assert_eq!(rig.app.session().view().cursor, 5.0, "the playhead stays where it was");

    rig.playhead_to(0.0);
    rig.key(Key::M, ALT);
    assert_eq!(rig.app.session().undo_title(), Some("Add marker"));
    assert_eq!(rig.sections().iter().map(|s| s.is_marker()).collect::<Vec<_>>(), [true, false]);
    assert!(rig.tracks().iter().all(|t| !t.props.mute), "M alone mutes; ⌥M is the marker");
    assert!(rig.vertices > 800, "the lanes did not stop the tracks being drawn");
}

#[test]
fn dragging_a_section_edge_resizes_it_and_dragging_its_body_moves_it_each_as_one_undo_step() {
    let mut rig = Rig::with_section("section-drag");
    let edge = rig.in_sections(4.0) + vec2(2.0, 0.0);
    rig.drag(edge, edge - vec2(121.0, 0.0), NONE);
    let section = rig.sections()[0].clone();
    // The start snaps to 2 s; the end stays where it was.
    assert_eq!((section.start, section.len), (2.0, 18.0));
    assert_eq!(rig.app.session().undo_title(), Some("Resize section"));
    rig.key(Key::Z, CMD);
    assert_eq!((rig.sections()[0].start, rig.sections()[0].len), (4.0, 16.0));
    assert_eq!(rig.app.session().undo_title(), Some("Add section"), "the drag was a single step");

    rig.wait(1.0);
    let end = rig.in_sections(20.0) - vec2(2.0, 0.0);
    rig.drag(end, end - vec2(240.0, 0.0), NONE);
    assert_eq!((rig.sections()[0].start, rig.sections()[0].len), (4.0, 12.0));

    rig.wait(1.0);
    let body = rig.in_sections(8.0);
    rig.drag(body, body + vec2(60.0, 0.0), NONE);
    assert_eq!((rig.sections()[0].start, rig.sections()[0].len), (5.0, 12.0));
    assert_eq!(rig.app.session().undo_title(), Some("Move section"));
    assert_eq!(rig.items(0)[0].start, 0.0, "moving a section moves no audio");

    // Escape takes a drag back.
    rig.wait(1.0);
    rig.press(rig.in_sections(8.0), NONE);
    rig.move_to(rig.in_sections(8.0) + vec2(90.0, 0.0), NONE);
    rig.move_to(rig.in_sections(8.0) + vec2(120.0, 0.0), NONE);
    rig.key(Key::Escape, NONE);
    rig.release(rig.in_sections(8.0) + vec2(120.0, 0.0), NONE);
    assert_eq!(rig.sections()[0].start, 5.0);
}

#[test]
fn double_clicking_a_section_renames_it_in_place() {
    let mut rig = Rig::with_section("section-rename");
    rig.click(rig.in_sections(10.0), NONE);
    assert_eq!(rig.app.lane_text(), None, "one click only picks it");
    rig.click(rig.in_sections(10.0), NONE);
    assert_eq!(rig.app.lane_text(), Some("Section 1"));

    // Typing goes to the name: M would otherwise mute the items.
    rig.key(Key::Backspace, CMD);
    rig.text("Verse m");
    rig.key(Key::Backspace, NONE);
    assert_eq!(rig.app.lane_text(), Some("Verse "));
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.lane_text(), None);
    assert_eq!(rig.sections()[0].name, "Verse ".trim());
    assert_eq!(rig.app.session().undo_title(), Some("Rename section"));
    assert!(rig.tracks().iter().all(|t| !t.props.mute));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.sections()[0].name, "Section 1");

    rig.wait(1.0);
    rig.double_click(rig.in_sections(10.0));
    rig.text("X");
    rig.key(Key::Escape, NONE);
    assert_eq!((rig.app.lane_text(), rig.sections()[0].name.as_str()), (None, "Section 1"));
}

#[test]
fn backspace_removes_the_section_that_was_clicked_and_not_the_items() {
    let mut rig = Rig::with_section("section-remove");
    rig.click(rig.at(1.0, 0, 0.6), NONE);
    rig.click(rig.in_sections(10.0), NONE);
    rig.key(Key::Backspace, NONE);
    assert!(rig.sections().is_empty());
    assert_eq!(rig.app.session().undo_title(), Some("Remove section"));
    assert_eq!(rig.items(0).len(), 1, "the item that was selected is still there");

    rig.key(Key::Z, CMD);
    assert_eq!(rig.sections().len(), 1);
    // Clicking a track puts the section down, so Backspace is for the items again.
    rig.click(rig.in_sections(10.0), NONE);
    rig.click(rig.at(1.0, 0, 0.6), NONE);
    rig.key(Key::Backspace, NONE);
    assert_eq!(rig.sections().len(), 1);
    assert!(rig.items(0).is_empty());
}

#[test]
fn editing_a_tempo_in_its_lane_changes_the_map() {
    let mut rig = Rig::new("tempo-edit");
    rig.click(rig.in_tempo(10.0), NONE);
    assert_eq!(rig.app.lane_text(), None);
    rig.click(rig.in_tempo(10.0), NONE);
    assert_eq!(rig.app.lane_text(), Some("120"));
    rig.key(Key::Backspace, CMD);
    rig.text("90");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.tempo().points()[0].bpm, 90.0);
    assert_eq!(rig.app.session().undo_title(), Some("Set tempo"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.tempo().points()[0].bpm, 120.0);

    // The signature has a lane of its own.
    rig.wait(1.0);
    rig.double_click(rig.in_signatures(10.0));
    assert_eq!(rig.app.lane_text(), Some("4/4"));
    rig.key(Key::Backspace, CMD);
    rig.text("6/8");
    rig.key(Key::Enter, NONE);
    let signature = rig.tempo().signatures()[0];
    assert_eq!((signature.beats_per_bar, signature.beat_unit), (6, 8));
    assert_eq!(rig.app.session().undo_title(), Some("Set time signature"));

    // Nonsense is reported and changes nothing.
    rig.wait(1.0);
    rig.double_click(rig.in_tempo(10.0));
    rig.key(Key::Backspace, CMD);
    rig.text("fast");
    rig.key(Key::Enter, NONE);
    assert!(rig.app.message().contains("not a tempo"), "{}", rig.app.message());
    assert_eq!(rig.tempo().points()[0].bpm, 120.0);
}

#[test]
fn double_clicking_empty_tempo_space_adds_a_point_that_backspace_removes_but_never_the_first() {
    let mut rig = Rig::new("tempo-add");
    let bar_3 = rig.in_tempo(5.0 * 60.0);
    rig.double_click(bar_3);
    let points = rig.tempo().points().to_vec();
    assert_eq!(points.len(), 2);
    assert_eq!((points[1].beat, points[1].bpm), (8.0, 120.0), "at the bar under the pointer, with the tempo there");
    assert_eq!(rig.app.session().undo_title(), Some("Set tempo"));

    rig.key(Key::Backspace, NONE);
    assert_eq!(rig.tempo().points().len(), 1);
    assert_eq!(rig.items(0).len(), 1);

    rig.wait(1.0);
    rig.click(rig.in_tempo(10.0), NONE);
    rig.key(Key::Backspace, NONE);
    assert_eq!(rig.tempo().points().len(), 1, "the first point stays");
    assert!(!rig.app.message().is_empty());
}

#[test]
fn a_ramp_is_drawn_and_keeps_its_ramp_when_its_value_is_edited() {
    let test = "tempo-ramp";
    let keymap = "[[bind]]\nkey = \"f5\"\naction = \"tempo.set\"\nargs = { bpm = 60, at_bar = 3, ramp = false }\n\n\
                  [[bind]]\nkey = \"f6\"\naction = \"tempo.set\"\nargs = { bpm = 180, at_bar = 1, ramp = true }\n";
    let mut rig = Rig::open_with_keymap(test, vec![wav(&format!("{test}.wav"))], Some(keymap));
    rig.key(Key::F5, NONE);
    rig.key(Key::F6, NONE);
    assert!(rig.tempo().points()[0].ramp);
    rig.wait(0.1);
    rig.double_click(rig.in_tempo(10.0));
    rig.key(Key::Backspace, CMD);
    rig.text("150");
    rig.key(Key::Enter, NONE);
    assert_eq!((rig.tempo().points()[0].bpm, rig.tempo().points()[0].ramp), (150.0, true));
}

#[test]
fn alt_brackets_jump_between_sections_and_markers() {
    let mut rig = Rig::with_section("section-jump");
    rig.key(Key::M, ALT);
    assert_eq!(rig.app.session().view().cursor, 0.0);
    rig.key(Key::CloseBracket, ALT);
    assert_eq!(rig.app.session().view().cursor, 4.0);
    rig.key(Key::CloseBracket, ALT);
    assert_eq!(rig.app.session().view().cursor, 4.0, "there is none after the last");
    rig.key(Key::OpenBracket, ALT);
    assert_eq!(rig.app.session().view().cursor, 0.0, "the marker at the start");
}

#[test]
fn dragging_a_header_onto_the_middle_of_another_makes_it_a_child() {
    let mut rig = Rig::with_tracks("folder-drop", &["a", "b"]);
    let ids = rig.track_ids();
    // Nothing changes until the drop.
    rig.press(rig.header(0, 0.5), NONE);
    rig.move_to(rig.header(0, 0.9), NONE);
    rig.move_to(rig.header(1, 0.5), NONE);
    assert!(matches!(rig.parent_of(ids[0]), Parent::Composition(_)));
    rig.release(rig.header(1, 0.5), NONE);
    assert_eq!(rig.parent_of(ids[0]), Parent::Track(ids[1]));
    assert_eq!(rig.app.session().undo_title(), Some("Move tracks to a place"));
    assert_eq!(rig.selected_track_ids(), [ids[0]]);

    rig.key(Key::Z, CMD);
    assert!(matches!(rig.parent_of(ids[0]), Parent::Composition(_)));
    // Dropped back on itself, or let go after Escape, it stays where it was.
    rig.drag(rig.header(0, 0.5), rig.header(0, 0.4), NONE);
    assert!(matches!(rig.parent_of(ids[0]), Parent::Composition(_)));
    rig.press(rig.header(0, 0.5), NONE);
    rig.move_to(rig.header(1, 0.5), NONE);
    rig.key(Key::Escape, NONE);
    rig.release(rig.header(1, 0.5), NONE);
    assert!(matches!(rig.parent_of(ids[0]), Parent::Composition(_)));
}

#[test]
fn dragging_a_header_between_two_others_reorders_the_tracks() {
    let mut rig = Rig::with_tracks("folder-order", &["a", "b", "c"]);
    let ids = rig.track_ids();
    rig.drag(rig.header(0, 0.5), rig.header(1, 0.9), NONE);
    assert_eq!(rig.track_ids(), [ids[1], ids[0], ids[2]]);
    // To the very top: the upper edge of the first row. And to the very end: below them.
    rig.drag(rig.header(2, 0.5), rig.header(0, 0.1), NONE);
    assert_eq!(rig.track_ids(), [ids[2], ids[1], ids[0]]);
    rig.drag(rig.header(0, 0.5), rig.header(2, 0.95), NONE);
    assert_eq!(rig.track_ids(), [ids[1], ids[0], ids[2]]);
    rig.drag(rig.header(0, 0.5), rig.header(5, 0.5), NONE);
    assert_eq!(rig.track_ids(), [ids[0], ids[2], ids[1]]);
    assert!(rig.track_ids().iter().all(|id| matches!(rig.parent_of(*id), Parent::Composition(_))));
}

#[test]
fn a_click_on_a_header_without_moving_still_selects() {
    let mut rig = Rig::with_tracks("folder-click", &["a", "b"]);
    let ids = rig.track_ids();
    rig.click(rig.header(1, 0.5), NONE);
    assert_eq!(rig.selected_track_ids(), [ids[1]]);
    rig.click(rig.header(0, 0.5), SHIFT);
    assert_eq!(rig.selected_track_ids().len(), 2);
    // A small wobble is still a click.
    rig.drag(rig.header(0, 0.5), rig.header(0, 0.5) + vec2(0.0, 2.0), NONE);
    assert_eq!(rig.track_ids(), ids);
    assert_eq!(rig.selected_track_ids(), [ids[0]]);
}

#[test]
fn folding_a_folder_hides_its_children_and_the_rows_below_still_hit() {
    let mut rig = Rig::with_tracks("folder-fold", &["a", "b", "c"]);
    let ids = rig.track_ids();
    rig.drag(rig.header(2, 0.5), rig.header(0, 0.5), NONE);
    assert_eq!(rig.parent_of(ids[2]), Parent::Track(ids[0]));
    // Shown: a, c (in a), b.
    rig.click(rig.header(2, 0.5), NONE);
    assert_eq!(rig.selected_track_ids(), [ids[1]]);

    rig.click(rig.triangle(0), NONE);
    assert!(rig.app.session().view().folded.contains(&ids[0]));
    assert_eq!(rig.app.session().undo_title(), Some("Move tracks to a place"), "folding is not an undo step");
    // Shown: a, b. The second row is b now, in the headers and in the lanes.
    rig.click(rig.header(1, 0.5), NONE);
    assert_eq!(rig.selected_track_ids(), [ids[1]]);
    rig.click(rig.at(1.0, 1, 0.6), NONE);
    let item = *rig.app.session().view().selection.items.iter().next().unwrap();
    assert_eq!(rig.app.session().project().item(item).unwrap().track.id, ids[1]);

    // Open again: the child is back in the second row. The triangle did not select.
    rig.click(rig.triangle(0), NONE);
    assert!(rig.app.session().view().folded.is_empty());
    assert!(!rig.selected_track_ids().contains(&ids[0]));
    rig.click(rig.header(1, 0.5), NONE);
    assert_eq!(rig.selected_track_ids(), [ids[2]]);
}

#[test]
fn the_palettes_fields_have_a_caret_that_moves() {
    let mut rig = Rig::new("palette-caret");
    rig.key(Key::K, CMD);
    rig.text("set tmpo");
    assert_eq!(rig.app.palette_field(), Some(("set tmpo", 8)));
    for _ in 0..3 {
        rig.key(Key::ArrowLeft, NONE);
    }
    rig.text("e");
    assert_eq!(rig.app.palette_field(), Some(("set tempo", 6)));
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"tempo.set"));
    rig.key(Key::ArrowLeft, Modifiers { alt: true, ..NONE });
    assert_eq!(rig.app.palette_field().unwrap().1, 4);
    rig.key(Key::ArrowRight, CMD);
    assert_eq!(rig.app.palette_field().unwrap().1, 9);
    rig.key(Key::Home, NONE);
    rig.key(Key::Delete, NONE);
    rig.key(Key::Delete, Modifiers { alt: true, ..NONE });
    assert_eq!(rig.app.palette_field(), Some((" tempo", 0)));
    // Up and down still move through the list; they leave the caret alone.
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(rig.app.palette_field().unwrap().1, 0);

    // The fields of an action's arguments work the same way.
    rig.key(Key::Escape, NONE);
    rig.key(Key::K, CMD);
    rig.text("set tempo");
    rig.key(Key::Enter, NONE);
    rig.text("600");
    rig.key(Key::ArrowLeft, NONE);
    rig.text("1");
    assert_eq!(rig.app.palette_field(), Some(("6010", 3)));
    rig.key(Key::Backspace, CMD);
    rig.text("9");
    assert_eq!(rig.app.palette_field(), Some(("90", 1)));
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.palette(), None);
    assert_eq!(rig.app.session().undo_title(), Some("Set tempo"));
    // At 90 bpm in 4/4 a bar is 8/3 s.
    rig.key(Key::CloseBracket, NONE);
    assert!((rig.app.session().view().cursor - 8.0 / 3.0).abs() < 1e-6);
}

#[test]
fn a_track_name_is_edited_at_the_caret() {
    let mut rig = Rig::new("rename-caret");
    rig.click(rig.name_of(1), NONE);
    rig.click(rig.name_of(1), NONE);
    rig.key(Key::Backspace, CMD);
    rig.text("Ld");
    rig.key(Key::ArrowLeft, NONE);
    rig.text("ea");
    assert_eq!(rig.app.renaming(), Some("Lead"));
    rig.key(Key::ArrowLeft, Modifiers { alt: true, ..NONE });
    rig.text("The ");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.track_names()[1], "The Lead");
}

#[test]
fn a_recording_over_an_item_becomes_a_take_lane_that_t_shows() {
    let mut rig = Rig::new("takes-record");
    let before = rig.written();
    rig.record(0, 1.0, 3.0);
    // What was recorded over is the first take, played around the new one.
    let names: Vec<String> = rig.tracks()[0].lanes.iter().map(|l| l.name.clone()).collect();
    assert_eq!(names, ["Take 1", "Take 2", "Take 3"]);
    assert!(rig.tracks()[0].lanes[0].items.is_empty());
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
    let after = rig.written();
    assert!(before.iter().all(|item| after.contains(item)) && after.len() == 3, "the items recorded over are as they were");
    // Hidden, the track keeps its height: the item of the second track is where it was.
    rig.click(rig.at(2.0, 1, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items.iter().next(), Some(&rig.items(1)[0].id));

    rig.key(Key::T, NONE);
    let track = rig.tracks()[0].id;
    assert!(rig.app.session().view().takes_shown.contains(&track));
    // Shown, the first track has grown by a row for each lane and an empty one, and the
    // second moved down.
    rig.click(rig.on_lane(2.0, 4, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items.iter().next(), Some(&rig.items(1)[0].id));
    rig.key(Key::T, NONE);
    assert!(rig.app.session().view().takes_shown.is_empty());
    // The control in the header shows one track's takes.
    rig.click(rig.head(0).takes.unwrap().center(), NONE);
    assert!(rig.app.session().view().takes_shown.contains(&track));
}

#[test]
fn a_swipe_on_a_lane_row_comps_that_range_as_one_undo_step() {
    let mut rig = Rig::new("takes-swipe");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let items = rig.written();
    // Back to the main lane in the middle of the take, snapped to the eighth-note grid.
    rig.swipe(rig.on_lane(1.6, 0, 0.5), rig.on_lane(2.4, 0, 0.5));
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 1.5, 2), (2.5, 3.0, 2), (3.0, 4.0, 1)]);
    assert_eq!(rig.app.session().undo_title(), Some("Comp range to take"));
    assert_eq!(rig.written(), items, "a swipe changes no item");
    rig.key(Key::Z, CMD);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
    assert_eq!(rig.app.session().undo_title(), Some("Record"), "the swipe was a single step");
    // A swipe on the take reaches no further than its audio: it begins at 1 s.
    rig.swipe(rig.on_lane(0.5, 2, 0.5), rig.on_lane(1.5, 2, 0.5));
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
}

#[test]
fn a_swipe_across_empty_space_in_a_take_row_assigns_nothing_and_is_no_undo_step() {
    let mut rig = Rig::new("takes-swipe-empty");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    rig.swipe(rig.on_lane(1.6, 0, 0.5), rig.on_lane(2.4, 0, 0.5));
    let (comp, revision) = (rig.comp(0), rig.app.session().revision());
    rig.swipe(rig.on_lane(5.0, 1, 0.5), rig.on_lane(6.0, 1, 0.5));
    assert_eq!((rig.comp(0), rig.app.session().revision()), (comp, revision));
    assert_eq!(rig.app.session().undo_title(), Some("Comp range to take"));
}

#[test]
fn dragging_a_comp_boundary_moves_it_and_no_item() {
    let mut rig = Rig::new("takes-boundary");
    rig.record(0, 1.0, 3.0);
    let items = rig.written();
    // The handle is in the track's own row, whether the takes are shown or not.
    rig.drag(rig.at(3.0, 0, 0.5), rig.at(2.5, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.5, 2), (2.5, 4.0, 1)]);
    assert_eq!(rig.written(), items);
    assert_eq!(rig.app.session().undo_title(), Some("Move comp boundary"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
}

#[test]
fn a_comp_boundary_cannot_be_dragged_past_where_the_take_has_audio() {
    let mut rig = Rig::new("takes-boundary-limit");
    rig.record(0, 1.0, 3.0);
    let comp = [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)];
    // The take's item ends at 3 s, though its file goes on: the boundary stops there.
    rig.drag(rig.at(3.0, 0, 0.5), rig.at(3.8, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), comp);
    rig.drag(rig.at(1.0, 0, 0.5), rig.at(0.2, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), comp);
    rig.drag(rig.at(1.0, 0, 0.5), rig.at(1.5, 0, 0.5), NONE);
    rig.drag(rig.at(1.5, 0, 0.5), rig.at(0.2, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), comp, "back out to the edge of the item, no further");
}

#[test]
fn trimming_a_take_in_its_row_takes_the_boundary_handle_in_the_top_row_with_it() {
    let mut rig = Rig::new("takes-trim-boundary");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    rig.drag(rig.edge(3.0, true, 2), rig.edge(2.0, true, 2), NONE);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.0, 2), (3.0, 4.0, 1)]);
    // The handle is where the edge is now: it can be taken there, and not where it was.
    rig.drag(rig.at(2.0, 0, 0.5), rig.at(1.5, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 1.5, 2), (3.0, 4.0, 1)]);
    assert_eq!(rig.app.session().undo_title(), Some("Move comp boundary"));
    rig.key(Key::Z, CMD);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)], "the trim and the comp undo as one");
    // Pulling the left edge out behind the punch takes the start boundary along, into
    // time the first take has given back to the (empty) main lane.
    rig.swipe(rig.on_lane(0.1, 0, 0.5), rig.on_lane(0.9, 0, 0.5));
    assert_eq!(rig.comp(0), [(1.0, 3.0, 2), (3.0, 4.0, 1)]);
    rig.drag(rig.edge(1.0, false, 2), rig.edge(0.5, false, 2), NONE);
    assert_eq!(rig.comp(0), [(0.5, 3.0, 2), (3.0, 4.0, 1)]);
}

#[test]
fn double_clicking_a_take_name_renames_it_and_its_buttons_mute_and_audition_it() {
    let mut rig = Rig::new("takes-rename");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let l = rig.app.layout();
    let name = pos2(rig.head(0).rect.left() + 50.0, rig.on_lane(0.0, 1, 0.5).y);
    rig.click(name, NONE);
    rig.click(name, NONE);
    assert_eq!(rig.app.renaming(), Some("Take 2"));
    rig.key(Key::Backspace, CMD);
    rig.text("Best");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.tracks()[0].lanes[1].name, "Best");
    assert_eq!(rig.app.session().undo_title(), Some("Rename take"));
    // Mute, then audition: the buttons at the right of the row's header.
    let y = rig.on_lane(0.0, 1, 0.5).y;
    rig.click(pos2(l.lanes.left() - 1.0 - 18.0 - 22.0, y), NONE);
    assert!(rig.tracks()[0].lanes[1].mute);
    rig.click(pos2(l.lanes.left() - 1.0 - 18.0, y), NONE);
    assert_eq!(rig.app.session().view().audition, Some(rig.tracks()[0].lanes[1].id));
}

#[cfg(unix)]
#[test]
fn a_project_open_in_another_process_is_read_only() {
    let mut first = Rig::new("read-only");
    first.wait(1.5);
    let store = first.app.store().expect("saved after a second").clone();
    assert!(store.lock_file().is_file(), "an open project is locked");
    assert!(first.app.read_only().is_none());
    drop(first);
    assert!(!store.lock_file().exists(), "closing the window releases the lock");

    // Another Moody, a different process, has it open.
    let mut other = std::process::Command::new("sleep").arg("60").spawn().unwrap();
    let host = moody_core::host_name();
    let lock = format!("{{\"pid\":{},\"host\":\"{host}\",\"time\":1}}\n", other.id());
    std::fs::create_dir_all(store.lock_file().parent().unwrap()).unwrap();
    std::fs::write(store.lock_file(), &lock).unwrap();
    let on_disk = |name: &str| std::fs::read(store.dir().join(name)).ok();
    let document = std::fs::read(store.document()).unwrap();
    let journal = on_disk(".moody/journal");
    let _ = std::fs::remove_file(store.view_file());

    let mut rig = Rig::open("read-only", vec![store.dir().to_path_buf()]);
    assert!(rig.app.read_only().unwrap().starts_with(&format!("Read-only: open in another Moody (pid {}", other.id())));
    // Edits work in memory ...
    let from = rig.at(2.0, 0, 0.6);
    rig.press(from, CMD);
    rig.move_to(from + vec2(60.0, 0.0), CMD);
    rig.release(from + vec2(60.0, 0.0), CMD);
    assert!(rig.app.session().dirty());
    let moved = rig.app.session().project().all_tracks()[0].items().next().unwrap().start;
    assert_eq!(moved, 1.0);
    // ... but nothing reaches the folder, however long they wait.
    rig.wait(5.0);
    rig.key(Key::S, CMD);
    rig.wait(5.0);
    assert!(rig.app.session().dirty());
    assert_eq!(std::fs::read(store.document()).unwrap(), document);
    assert_eq!(on_disk(".moody/journal"), journal);
    assert!(!store.view_file().exists());
    assert_eq!(std::fs::read_to_string(store.lock_file()).unwrap(), lock, "the other's lock is left alone");
    // Recording is refused.
    rig.key(Key::R, NONE);
    assert!(rig.app.message().contains("read-only"), "{}", rig.app.message());
    assert_eq!(std::fs::read_dir(store.audio_dir()).map_or(0, |d| d.count()), 0);
    assert!(rig.app.read_only().is_some(), "the notice stays");
    drop(rig);
    assert_eq!(std::fs::read_to_string(store.lock_file()).unwrap(), lock);

    // Once that process is gone, the lock is stale and the project opens as usual.
    other.kill().unwrap();
    other.wait().unwrap();
    let rig = Rig::open("read-only", vec![store.dir().to_path_buf()]);
    assert!(rig.app.read_only().is_none());
    assert!(std::fs::read_to_string(store.lock_file()).unwrap().contains(&std::process::id().to_string()));
}

#[test]
fn dragging_the_edge_of_a_crossfade_trims_one_item_and_changes_its_length() {
    let (mut rig, a, b) = overlapped("crossfade-edge");
    let pps = rig.app.layout().pps as f32;
    let before = rig.app.session().project().clone();
    // The left edge is the start of the later item: the crossfade zone wins over the trim zone.
    rig.drag(rig.at(3.0, 0, 0.6), rig.at(3.0, 0, 0.6) + vec2(pps * 0.2, 0.0), CMD);
    let (first, second) = (item_of(&rig, a), item_of(&rig, b));
    assert!((second.start - 3.2).abs() < 1e-6 && (first.end() - 3.5).abs() < 1e-6);
    assert!((second.offset().unwrap() - 1.2).abs() < 1e-6, "the audio stays where it was");
    assert_eq!(rig.app.session().undo_title(), Some("Move crossfade"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &before, "one undo step");
    // The right edge is the end of the earlier item.
    let edge = rig.at(3.5, 0, 0.6) - vec2(1.0, 0.0);
    rig.drag(edge, edge - vec2(pps * 0.1, 0.0), CMD);
    assert!((item_of(&rig, a).end() - 3.4).abs() < 0.02 && (item_of(&rig, b).start - 3.0).abs() < 1e-6);
}

#[test]
fn dragging_the_body_of_a_crossfade_slides_it_and_moves_no_audio() {
    let (mut rig, a, b) = overlapped("crossfade-body");
    let pps = rig.app.layout().pps as f32;
    let (a0, b0) = (item_of(&rig, a), item_of(&rig, b));
    rig.drag(rig.at(3.25, 0, 0.6), rig.at(3.25, 0, 0.6) - vec2(pps * 0.1, 0.0), CMD);
    let (a1, b1) = (item_of(&rig, a), item_of(&rig, b));
    assert!((b1.start - 2.9).abs() < 1e-6 && (a1.end() - 3.4).abs() < 1e-6, "both edges moved by the same amount");
    // Where each item's source plays on the timeline has not changed.
    assert!((b1.start - b1.offset().unwrap() - (b0.start - b0.offset().unwrap())).abs() < 1e-6);
    assert!((a1.start - a1.offset().unwrap() - (a0.start - a0.offset().unwrap())).abs() < 1e-6);
    assert_eq!(rig.app.session().undo_title(), Some("Move crossfade"));
}

#[test]
fn double_clicking_a_crossfade_cycles_its_shape_for_both_sides() {
    let (mut rig, a, b) = overlapped("crossfade-shape");
    let at = rig.at(3.25, 0, 0.6);
    assert_eq!(item_of(&rig, a).fade_out.shape, FadeShape::EqualPower);
    rig.click(at, NONE);
    rig.click(at, NONE);
    assert_eq!((item_of(&rig, a).fade_out.shape, item_of(&rig, b).fade_in.shape), (FadeShape::Linear, FadeShape::Linear));
    assert_eq!(rig.app.session().undo_title(), Some("Set crossfade shape"));
    rig.wait(1.0);
    rig.click(at, NONE);
    rig.click(at, NONE);
    assert_eq!(item_of(&rig, a).fade_out.shape, FadeShape::EqualPower);
}

#[test]
fn moving_an_item_over_another_leaves_a_crossfade_of_the_setting() {
    let mut rig = Rig::new("crossfade-drop");
    let first = rig.items(0)[0].id;
    // Item two dragged up onto the first, with ⌘ so that nothing snaps.
    let from = rig.at(2.0, 1, 0.6);
    rig.drag(from, rig.at(4.0, 0, 0.6), CMD);
    let moved = rig.items(0).into_iter().find(|i| i.id != first).unwrap();
    let under = item_of(&rig, first);
    assert!((under.end() - (moved.start + 0.05)).abs() < 1e-6, "the item underneath is cut back to the 50 ms of the setting");
    assert_eq!(rig.app.session().undo_title(), Some("Move items"));
}

#[test]
fn the_edges_of_items_in_take_rows_trim_them_in_both_directions_as_one_step() {
    let mut rig = Rig::new("takes-trim");
    rig.record_over_main(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let (main, take) = (rig.lane_item(0), rig.lane_item(1));
    let comp = rig.comp(0);
    // Left edge outwards, into the pre-roll behind it: the audio stays where it is.
    rig.drag(rig.edge(1.0, false, 1), rig.edge(0.5, false, 1), NONE);
    let trimmed = rig.lane_item(1);
    assert_eq!((trimmed.start, trimmed.len, trimmed.offset().unwrap()), (0.5, 2.5, 0.5));
    assert_eq!(rig.app.session().undo_title(), Some("Trim items"));
    assert_eq!(comp, [(1.0, 3.0, 1)]);
    assert_eq!(rig.comp(0), [(0.5, 3.0, 1)], "the comp follows the edge it was on");
    assert_eq!(rig.lane_item(0), main);
    // Right edge outwards, then in.
    rig.drag(rig.edge(3.0, true, 1), rig.edge(4.0, true, 1), NONE);
    assert_eq!(rig.lane_item(1).end(), 4.0);
    rig.drag(rig.edge(4.0, true, 1), rig.edge(2.0, true, 1), NONE);
    assert_eq!((rig.lane_item(1).start, rig.lane_item(1).end()), (0.5, 2.0));
    assert_eq!(rig.comp(0), [(0.5, 2.0, 1)]);
    // No further than the source reaches (10 s from the start of the file), nor before it.
    rig.drag(rig.edge(0.5, false, 1), rig.edge(0.0, false, 1), NONE);
    assert_eq!(rig.lane_item(1).start, 0.0);
    rig.drag(rig.edge(0.0, false, 1), rig.on_lane(0.0, 1, 0.5) + vec2(-1.0, 0.0), NONE);
    rig.drag(rig.edge(2.0, true, 1), rig.edge(20.0, true, 1), NONE);
    assert_eq!(rig.lane_item(1).end(), 10.0);
    // One undo step each; the first brings the item back as it was recorded.
    for _ in 0..5 {
        rig.key(Key::Z, CMD);
    }
    assert_eq!(rig.lane_item(1), take);
    assert_eq!(rig.app.session().undo_title(), Some("Move take item"));
}

#[test]
fn the_body_of_a_take_row_still_swipes_and_the_main_row_trims_at_its_edges_too() {
    let mut rig = Rig::new("takes-trim-main");
    rig.record_over_main(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let take = rig.lane_item(1);
    rig.swipe(rig.on_lane(1.6, 0, 0.5), rig.on_lane(2.4, 0, 0.5));
    assert_eq!(rig.comp(0), [(1.0, 1.5, 1), (2.5, 3.0, 1)]);
    assert_eq!(rig.lane_item(1), take);
    // The main row: its item runs from 0 to 4 s.
    rig.drag(rig.edge(4.0, true, 0), rig.edge(3.0, true, 0), NONE);
    assert_eq!(rig.lane_item(0).end(), 3.0);
    assert_eq!(rig.lane_item(1), take);
    assert_eq!(rig.app.session().undo_title(), Some("Trim items"));
}

#[test]
fn trimming_one_take_over_another_cuts_neither_and_a_comp_boundary_can_reach_the_revealed_audio() {
    let mut rig = Rig::new("takes-trim-over");
    rig.record(0, 1.0, 3.0);
    rig.record(0, 2.0, 3.5);
    rig.key(Key::T, NONE);
    let before = rig.written();
    // The newer take grows leftwards over the older ones: nothing is cut back.
    rig.drag(rig.edge(2.0, false, 3), rig.edge(0.5, false, 3), NONE);
    let after = rig.written();
    assert_eq!(after.iter().filter(|item| !before.contains(item)).count(), 1, "only the trimmed item changed");
    assert_eq!(rig.tracks()[0].lanes[2].items.len(), 1);
    assert_eq!(rig.lane_item(3).start, 0.5);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.0, 2), (2.0, 3.5, 3), (3.5, 4.0, 1)]);
    // The comp plays the new take only from 2 s: drag its boundary outwards to hear more.
    rig.drag(rig.at(2.0, 0, 0.5), rig.at(1.5, 0, 0.5), NONE);
    // A boundary between two takes moves between them; 1.5 s is before where the newer
    // take began in the comp, which is where the audio revealed by the trim is.
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 1.5, 2), (1.5, 3.5, 3), (3.5, 4.0, 1)]);
    let take = rig.tracks()[0].lanes[3].id;
    let pieces = rig.tracks()[0].pieces(None);
    assert!(pieces.iter().any(|p| p.lane == take && p.item.start < 1.51), "the revealed audio plays");
}

#[test]
fn a_single_click_in_the_sections_and_tempo_lanes_moves_the_playhead_and_a_double_click_does_not() {
    let mut rig = Rig::with_section("lane-click");
    rig.playhead_to(1.0);
    // On the section (4 s for 8 bars): it is picked as before, and the playhead goes there.
    rig.wait(1.0);
    rig.click(rig.in_sections(6.0), NONE);
    assert_eq!(rig.cursor(), 6.0);
    rig.key(Key::Backspace, NONE);
    assert_eq!(rig.sections().len(), 0, "the section under the click was still the one picked");
    let l = rig.app.layout();
    rig.click(rig.in_tempo(((3.1 - l.scroll_t) * l.pps) as f32), NONE);
    assert_eq!(rig.cursor(), 3.0, "snapped like a ruler click");

    // A double click edits or adds, and the playhead is where it was before the first click.
    rig.playhead_to(1.0);
    rig.wait(1.0);
    rig.double_click(rig.in_tempo(5.0 * 60.0));
    assert_eq!(rig.tempo().points().len(), 2);
    assert_eq!(rig.cursor(), 1.0);
    rig.wait(1.0);
    rig.double_click(rig.in_sections(9.0));
    assert_eq!(rig.sections().len(), 1);
    assert_eq!(rig.cursor(), 1.0);
}

#[test]
fn dragging_a_section_does_not_move_the_playhead() {
    let mut rig = Rig::with_section("lane-drag");
    rig.playhead_to(1.0);
    rig.wait(1.0);
    rig.drag(rig.in_sections(6.0), rig.in_sections(7.0), NONE);
    assert_eq!(rig.cursor(), 1.0);
    assert_ne!(rig.sections()[0].start, 4.0, "it moved");
}

#[test]
fn enter_stops_and_puts_the_playhead_back_where_playback_started() {
    let mut rig = Rig::new("stop-return");
    assert_eq!(rig.app.shortcut("transport.stop_and_return").as_deref().map(str::is_empty), Some(false));
    rig.playhead_to(1.0);
    rig.key(Key::Space, NONE);
    assert!(rig.app.playing());
    rig.playhead_to(3.0);
    rig.key(Key::Enter, NONE);
    assert!(!rig.app.playing());
    assert_eq!(rig.cursor(), 1.0);
    // Stopped, it does nothing: the playhead stays where it was put.
    rig.playhead_to(2.0);
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.cursor(), 2.0);
    // Starting again remembers the new place.
    rig.key(Key::Space, NONE);
    rig.key(Key::Space, NONE);
    rig.playhead_to(0.5);
    rig.key(Key::Space, NONE);
    rig.playhead_to(3.5);
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.cursor(), 0.5);
}

#[test]
fn enter_still_belongs_to_the_palette_and_to_text_being_edited() {
    let mut rig = Rig::new("stop-return-keys");
    rig.playhead_to(1.0);
    rig.key(Key::Space, NONE);
    rig.playhead_to(3.0);
    rig.key(Key::K, CMD);
    rig.text("zoom in");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.palette(), None, "Enter chose the entry");
    assert!(rig.app.playing());
    // A track name being typed ends with Enter and the transport runs on.
    rig.click(rig.name_of(1), NONE);
    rig.click(rig.name_of(1), NONE);
    rig.text("x");
    rig.key(Key::Enter, NONE);
    assert!(rig.app.renaming().is_none() && rig.app.playing());
    rig.key(Key::Enter, NONE);
    assert!(!rig.app.playing());
}

#[test]
fn the_ruler_marks_the_range_and_either_marker_drags_that_edge_with_any_tool() {
    let mut rig = Rig::new("range-markers");
    assert_eq!(rig.app.layout().range_markers, None);
    rig.app.session_mut().run("range.set", serde_json::json!({ "start": 1.0, "end": 3.0 })).unwrap();
    rig.frame(vec![], NONE);
    let (start, end) = rig.app.layout().range_markers.unwrap();
    let ruler = rig.app.layout().ruler;
    assert!(ruler.contains(start) && ruler.contains(end) && start.y > ruler.center().y);
    assert!((start.x - rig.at(1.0, 0, 0.0).x).abs() < 1.0 && (end.x - rig.at(3.0, 0, 0.0).x).abs() < 1.0);
    let cursor = rig.cursor();
    // The end marker out to 4 s, off the grid with ⌘, and the start marker in to 2 s.
    rig.drag(end, pos2(rig.at(4.1, 0, 0.0).x, end.y), CMD);
    assert!(near(range(&rig), Some((1.0, 4.1))), "{:?}", range(&rig));
    rig.drag(start, pos2(rig.at(2.0, 0, 0.0).x, start.y), NONE);
    assert!(near(range(&rig), Some((2.0, 4.1))), "{:?}", range(&rig));
    assert_eq!(rig.cursor(), cursor, "a marker does not move the playhead");
    // Any tool: with the Range tool too, and a click on a marker does not clear the range.
    rig.key(Key::Num2, NONE);
    let (start, _) = rig.app.layout().range_markers.unwrap();
    rig.click(start, NONE);
    assert!(near(range(&rig), Some((2.0, 4.1))));
}

#[test]
fn double_click_in_the_signature_lane_edits_or_adds_a_signature_and_one_in_the_tempo_lane_still_edits_tempo() {
    let mut rig = Rig::new("signature-edit");
    // Bars are 120 points wide: the fourth begins at 360.
    let in_bar_4 = rig.in_signatures(3.0 * 120.0 + 30.0);
    rig.click(in_bar_4, ALT);
    rig.click(in_bar_4, ALT);
    assert_eq!(rig.app.lane_text(), Some("4/4"), "prefilled with the signature in force");
    rig.key(Key::Backspace, CMD);
    rig.text("6 8");
    rig.key(Key::Enter, NONE);
    let signatures = rig.tempo().signatures().to_vec();
    assert_eq!(signatures.len(), 2);
    assert_eq!((signatures[1].bar, signatures[1].beats_per_bar, signatures[1].beat_unit), (3, 6, 8));
    assert_eq!(rig.app.session().undo_title(), Some("Set time signature"));
    // The same as is in force at a bar of its own adds nothing, and Escape cancels.
    rig.wait(1.0);
    let in_bar_6 = rig.in_signatures(5.0 * 120.0 + 60.0);
    rig.click(in_bar_6, ALT);
    rig.click(in_bar_6, ALT);
    assert_eq!(rig.app.lane_text(), Some("6/8"));
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.tempo().signatures().len(), 2);
    rig.wait(1.0);
    rig.click(in_bar_6, ALT);
    rig.click(in_bar_6, ALT);
    rig.text("1");
    rig.key(Key::Escape, NONE);
    assert_eq!((rig.app.lane_text(), rig.tempo().signatures().len()), (None, 2));
    // Nonsense is refused and the editor closes.
    rig.wait(1.0);
    rig.click(in_bar_6, ALT);
    rig.click(in_bar_6, ALT);
    rig.key(Key::Backspace, CMD);
    rig.text("0/4");
    rig.key(Key::Enter, NONE);
    assert_eq!((rig.app.lane_text(), rig.tempo().signatures().len()), (None, 2));
    assert!(rig.app.message().contains("whole numbers"), "{}", rig.app.message());
    // A plain double click still edits the tempo.
    rig.wait(1.0);
    rig.double_click(rig.in_tempo(10.0));
    assert_eq!(rig.app.lane_text(), Some("120"));
}

#[test]
fn items_in_take_rows_have_fade_and_gain_handles_and_the_body_still_swipes() {
    let mut rig = Rig::new("takes-handles");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let take = rig.lane_item(2);
    let pps = rig.app.layout().pps as f32;
    let title = rig.app.session().undo_title().map(str::to_string);
    // The fade-in handle, in the top left corner of the item.
    let corner = rig.on_lane(1.0, 2, 0.0) + vec2(3.0, 5.0);
    rig.drag(corner, corner + vec2(30.0, 0.0), NONE);
    assert!((rig.lane_item(2).fade_in.len - (30.0 / pps) as f64).abs() < 1e-3, "{:?}", rig.lane_item(2).fade_in);
    assert_eq!(rig.app.session().undo_title(), Some("Set fade in"));
    rig.key(Key::Z, CMD);
    assert_eq!((rig.lane_item(2), rig.app.session().undo_title().map(str::to_string)), (take.clone(), title.clone()));
    // The fade-out handle too.
    let corner = rig.on_lane(3.0, 2, 0.0) + vec2(-3.0, 5.0);
    rig.drag(corner, corner - vec2(30.0, 0.0), NONE);
    assert!(rig.lane_item(2).fade_out.len > 0.1);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.lane_item(2), take);
    // The gain handle: up is louder, a tenth of a decibel a point.
    let top = rig.on_lane(2.0, 2, 0.0) + vec2(0.0, 5.0);
    rig.drag(top, top - vec2(0.0, 30.0), NONE);
    assert!((rig.lane_item(2).gain_db - take.gain_db - 3.0).abs() < 1e-6, "{}", rig.lane_item(2).gain_db);
    assert_eq!(rig.app.session().undo_title(), Some("Set item gain"));
    rig.key(Key::Z, CMD);
    assert_eq!((rig.lane_item(2), rig.app.session().undo_title().map(str::to_string)), (take.clone(), title));
    // Elsewhere in the body, a swipe still comps.
    let comp = rig.comp(0);
    rig.swipe(rig.on_lane(1.6, 0, 0.6), rig.on_lane(2.4, 0, 0.6));
    assert_ne!(rig.comp(0), comp);
    assert_eq!(rig.lane_item(2), take);
}

#[test]
fn a_click_on_the_ranges_band_in_the_ruler_turns_it_off_and_on_again() {
    let mut rig = Rig::new("range-toggle");
    rig.app.session_mut().run("range.set", serde_json::json!({ "start": 2.0, "end": 5.0 })).unwrap();
    rig.frame(vec![], NONE);
    let (a, b) = rig.app.layout().range_markers.unwrap();
    let on_band = pos2((a.x + b.x) * 0.5, a.y);
    let cursor = rig.app.session().view().cursor;
    rig.click(on_band, NONE);
    let view = rig.app.session().view();
    assert_eq!((view.range, view.range_off, view.cursor), (None, Some((2.0, 5.0)), cursor), "off, and the playhead stays");
    rig.click(on_band, NONE);
    let view = rig.app.session().view();
    assert_eq!((view.range, view.range_off), (Some((2.0, 5.0)), None));
}

#[test]
fn a_drag_carries_a_signature_to_the_nearest_bar_that_has_none_and_alt_carries_a_copy() {
    let mut rig = Rig::new("signature-carry");
    let run = |rig: &mut Rig, bar: u32, upper: u32| {
        let args = serde_json::json!({ "beats_per_bar": upper, "beat_unit": 4, "at_bar": bar });
        rig.app.session_mut().run("tempo.set_signature", args).unwrap();
    };
    run(&mut rig, 3, 3);
    run(&mut rig, 6, 5);
    let bars = |rig: &Rig| rig.tempo().signatures().iter().map(|s| (s.bar + 1, s.beats_per_bar)).collect::<Vec<_>>();
    // The first signature, beside the first tempo, stays.
    rig.drag(rig.in_signatures(10.0), rig.in_signatures(250.0), NONE);
    assert_eq!(bars(&rig), [(1, 4), (3, 3), (6, 5)]);
    // Bars of 4/4 are 120 points wide: the third begins at 240. A little past the middle
    // of the fourth bar is nearest the fifth.
    rig.drag(rig.in_signatures(245.0), rig.in_signatures(245.0 + 190.0), NONE);
    assert_eq!(bars(&rig), [(1, 4), (5, 3), (6, 5)]);
    assert_eq!(rig.app.session().undo_title(), Some("Move time signature"));
    // A bar that has a signature is stepped over, to the side the pointer is nearer.
    let from = (rig.tempo().bar_start_secs(4) * rig.app.layout().pps) as f32;
    rig.drag(rig.in_signatures(from + 5.0), rig.in_signatures(from + 5.0 + 110.0), NONE);
    assert_eq!(bars(&rig), [(1, 4), (5, 3), (6, 5)]);
    rig.wait(1.0);
    rig.drag(rig.in_signatures(from + 5.0), rig.in_signatures(from + 5.0 + 210.0), NONE);
    assert_eq!(bars(&rig), [(1, 4), (6, 5), (7, 3)]);
    // Backspace removes the one that was carried last.
    rig.key(Key::Backspace, NONE);
    assert_eq!(bars(&rig), [(1, 4), (6, 5)]);
    // With ⌥ a copy goes and the signature stays, the first one too.
    rig.wait(1.0);
    rig.drag(rig.in_signatures(10.0), rig.in_signatures(10.0 + 240.0), ALT);
    assert_eq!(bars(&rig), [(1, 4), (3, 4), (6, 5)]);
    assert_eq!(rig.app.session().undo_title(), Some("Set time signature"));
    let from = (rig.tempo().bar_start_secs(5) * rig.app.layout().pps) as f32;
    rig.drag(rig.in_signatures(from + 5.0), rig.in_signatures(from + 5.0 - 240.0), ALT);
    assert_eq!(bars(&rig), [(1, 4), (3, 4), (4, 5), (6, 5)]);
}

#[test]
fn a_click_on_the_comp_selects_the_comp_and_none_of_its_takes() {
    let mut rig = Rig::new("comp-select");
    rig.record(0, 1.0, 3.0);
    let comp = rig.tracks()[0].comps[0].id;
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    assert_eq!(rig.comps(), [comp].into());
    assert_eq!(rig.selected(), 0, "no take");
    // A plain click on empty space deselects, as anywhere.
    rig.wait(1.0);
    rig.click(rig.at(8.0, 0, 0.6), NONE);
    assert!(rig.comps().is_empty());
    // ⇧ adds it to what is selected, and takes it out again.
    let other = rig.items(1)[0].id;
    rig.wait(1.0);
    rig.click(rig.at(2.0, 1, 0.6), NONE);
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), SHIFT);
    assert_eq!((rig.comps(), rig.app.session().view().selection.items.clone()), ([comp].into(), [other].into()));
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), SHIFT);
    assert!(rig.comps().is_empty());
    // A plain click on an ordinary item takes the comp out of the selection.
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    rig.wait(1.0);
    rig.click(rig.at(2.0, 1, 0.6), NONE);
    assert!(rig.comps().is_empty());
}

#[test]
fn a_click_on_a_take_in_its_lane_row_selects_just_that_take() {
    let mut rig = Rig::new("comp-take-select");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    rig.click(rig.at(2.0, 0, 0.3), NONE);
    assert_eq!(rig.comps().len(), 1);
    let take = rig.lane_item(2);
    rig.wait(1.0);
    rig.click(rig.on_lane(2.0, 2, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items, [take.id].into());
    assert!(rig.comps().is_empty(), "not the comp");
    assert_eq!(rig.lane_item(2), take, "a click moves nothing");
}

#[test]
fn a_take_dragged_to_the_main_row_leaves_its_comp_and_the_comp_goes_with_its_last_take() {
    let mut rig = Rig::new("comp-leave");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let comp = rig.tracks()[0].comps[0].id;
    let first = rig.lane_item(1);
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 0, 0.6) + vec2(5.0, 0.0), NONE);
    let t = rig.tracks()[0];
    assert_eq!((t.comps.len(), t.comps[0].id, t.comps[0].items.clone()), (1, comp, vec![first.id]));
    rig.wait(1.0);
    rig.drag(rig.on_lane(0.5, 1, 0.6), rig.on_lane(0.5, 0, 0.6) + vec2(5.0, 0.0), NONE);
    assert!(rig.tracks()[0].comps.is_empty());
    assert!(rig.tracks()[0].take_items().next().is_none());
}

#[test]
fn delete_with_a_comp_selected_removes_its_takes_in_one_undo_step() {
    let mut rig = Rig::new("comp-delete");
    rig.record(0, 1.0, 3.0);
    let before = rig.items(0);
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    rig.key(Key::Backspace, NONE);
    assert!(rig.items(0).is_empty() && rig.items(1).len() == 1);
    assert!(rig.tracks()[0].comps.is_empty() && rig.comps().is_empty());
    assert_eq!(rig.app.session().undo_title(), Some("Delete items"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.items(0), before);
    assert_eq!(rig.app.session().undo_title(), Some("Record"));
}

#[test]
fn dragging_a_comp_moves_the_items_of_every_lane_and_the_comp_together_as_one_undo_step() {
    let mut rig = Rig::new("comp-move");
    rig.record(0, 1.0, 3.0);
    let (before, comp) = (rig.items(0), rig.comp(0));
    rig.drag(rig.at(2.0, 0, 0.6), rig.at(3.0, 0, 0.6), NONE);
    let after = rig.items(0);
    let by = after[0].start - before[0].start;
    assert!((by - 1.0).abs() < 1e-9, "moved by {by}");
    for (a, b) in before.iter().zip(&after) {
        assert_eq!((b.id, b.start, b.len), (a.id, a.start + by, a.len));
    }
    assert_eq!(rig.comp(0), comp.iter().map(|(s, e, l)| (s + by, e + by, *l)).collect::<Vec<_>>());
    assert_eq!(rig.tracks()[1].items().next().unwrap().start, 0.0, "it stays on its track and leaves the other alone");
    assert_eq!(rig.app.session().undo_title(), Some("Move items"));
    rig.key(Key::Z, CMD);
    assert_eq!((rig.items(0), rig.comp(0)), (before, comp));
    assert_eq!(rig.app.session().undo_title(), Some("Record"));
}

#[test]
fn the_corners_and_top_of_a_comp_set_its_fades_and_level() {
    let mut rig = Rig::new("comp-shape");
    rig.record(0, 1.0, 3.0);
    let items = rig.written();
    let shape = |rig: &Rig| rig.tracks()[0].comps.first().cloned();
    let top = |rig: &Rig, secs: f64, dx: f32| rig.at(secs, 0, 0.0) + vec2(dx, 5.0);
    // The top middle: up 30 points is 3 dB.
    rig.drag(top(&rig, 2.0, 0.0), top(&rig, 2.0, 0.0) + vec2(0.0, -30.0), NONE);
    assert!((shape(&rig).unwrap().gain_db - 3.0).abs() < 1e-3);
    assert_eq!(rig.app.session().undo_title(), Some("Set comp level"));
    rig.wait(1.0);
    rig.drag(top(&rig, 0.0, 5.0), top(&rig, 0.5, 5.0), NONE);
    assert!((shape(&rig).unwrap().fade_in.len - 0.5).abs() < 1e-3);
    assert_eq!(rig.app.session().undo_title(), Some("Set comp fade in"));
    rig.wait(1.0);
    rig.drag(top(&rig, 4.0, -5.0), top(&rig, 3.0, -5.0), NONE);
    let s = shape(&rig).unwrap();
    assert!((s.fade_out.len - 1.0).abs() < 1e-3 && (s.start, s.end) == (0.0, 4.0));
    assert_eq!(rig.written(), items, "no item changed");
    // What plays carries it.
    let pieces = rig.tracks()[0].pieces(None);
    assert!(pieces.iter().all(|p| p.outer.is_some() && (p.item.gain_db - 3.0).abs() < 1e-3));
}

#[test]
fn a_comp_boundary_handle_wins_over_the_comp_it_sits_on() {
    let mut rig = Rig::new("comp-boundary");
    rig.record(0, 1.0, 3.0);
    let (items, selection) = (rig.written(), rig.app.session().view().selection.items.clone());
    rig.drag(rig.at(3.0, 0, 0.5), rig.at(2.5, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.5, 2), (2.5, 4.0, 1)]);
    assert_eq!(rig.written(), items);
    assert_eq!(rig.app.session().view().selection.items, selection, "the comp was not picked up");
    assert!(rig.comps().is_empty());
}

#[test]
fn an_item_on_the_main_lane_in_a_gap_of_the_comp_is_selected_and_moved_on_its_own() {
    let mut rig = Rig::new("comp-loose");
    rig.record(0, 1.0, 3.0);
    // The other track's item, dropped in the gap after the comp: it goes on the main lane.
    rig.drag(rig.at(2.0, 1, 0.6), rig.at(8.0, 0, 0.6), NONE);
    let loose = rig.tracks()[0].lanes[0].items[0].clone();
    assert_eq!(loose.start, 6.0);
    let takes: Vec<Item> = rig.tracks()[0].lanes[1..].iter().flat_map(|l| l.items.clone()).collect();
    rig.wait(1.0);
    rig.click(rig.at(8.0, 0, 0.6), NONE);
    assert_eq!(rig.app.session().view().selection.items, [loose.id].into(), "the item, not the comp");
    rig.wait(1.0);
    rig.drag(rig.at(8.0, 0, 0.6), rig.at(9.0, 0, 0.6), NONE);
    assert_eq!(rig.tracks()[0].lanes[0].items[0].start, 7.0);
    assert_eq!(rig.app.session().undo_title(), Some("Move items"));
    let now: Vec<Item> = rig.tracks()[0].lanes[1..].iter().flat_map(|l| l.items.clone()).collect();
    assert_eq!(now, takes, "the comp's items stay where they are");
    // Its edges trim it, and it can go to another track like any item.
    rig.wait(1.0);
    rig.drag(rig.at(11.0, 0, 0.6) + vec2(-2.0, 0.0), rig.at(10.0, 0, 0.6), NONE);
    assert_eq!(rig.tracks()[0].lanes[0].items[0].end(), 10.0);
    assert_eq!(rig.app.session().undo_title(), Some("Trim items"));
    rig.wait(1.0);
    rig.drag(rig.at(8.5, 0, 0.6), rig.at(8.5, 1, 0.6), NONE);
    assert!(rig.tracks()[0].lanes[0].items.is_empty() && rig.items(1).len() == 1);
}

#[test]
fn the_edges_of_a_comp_trim_its_takes_and_no_boundary_handle_sits_there() {
    let mut rig = Rig::new("comp-trim");
    rig.record(0, 1.0, 3.0);
    // The comp has a boundary at 4 s, the end of the comp: a press there trims the comp.
    let edge = rig.at(4.0, 0, 0.6) + vec2(-2.0, 0.0);
    rig.drag(edge, rig.at(3.0, 0, 0.6), NONE);
    let ends: Vec<f64> = rig.tracks()[0].lanes[1..].iter().map(|l| l.items[0].end()).collect();
    assert_eq!(ends, [3.0, 3.0], "the first take is cut back to 3 s, the second ended there");
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2)]);
    assert_eq!(rig.app.session().undo_title(), Some("Trim comp"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
    // The start edge, in to the grid at 0.5 s.
    rig.wait(1.0);
    rig.drag(rig.at(0.0, 0, 0.6) + vec2(2.0, 0.0), rig.at(0.6, 0, 0.6), NONE);
    assert_eq!(rig.tracks()[0].lanes[1].items[0].start, 0.5);
    assert_eq!(rig.comp(0), [(0.5, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
}

#[test]
fn a_drag_in_a_lane_row_moves_the_item_to_another_lane_and_the_comp_tool_swipes() {
    let mut rig = Rig::new("takes-move-item");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let (take, sound) = (rig.lane_item(2), rig.tracks()[0].pieces(None));
    // Straight up to the main row, a little sideways: it stays in time and is heard as it was.
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 0, 0.6) + vec2(5.0, 0.0), NONE);
    let t = rig.tracks()[0];
    assert_eq!((t.lanes[0].items[0].id, t.lanes[0].items[0].start), (take.id, take.start));
    assert_eq!(t.lanes.len(), 2, "the lane it left empty goes");
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (3.0, 4.0, 1)]);
    let heard = |pieces: Vec<moody_model::Piece>| pieces.into_iter().map(|p| p.item).collect::<Vec<_>>();
    assert_eq!(heard(t.pieces(None)), heard(sound));
    assert_eq!(rig.app.session().view().selection.items, [take.id].into());
    assert_eq!(rig.app.session().undo_title(), Some("Move take item"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.lane_item(2), take);
    // Onto the first take and a second later, snapped: the comp goes with it.
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(3.05, 1, 0.6), NONE);
    let first = &rig.tracks()[0].lanes[1].items;
    assert!(first.iter().any(|i| i.id == take.id && i.start == 2.0), "{first:?}");
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (2.0, 4.0, 1)]);
    rig.key(Key::Z, CMD);
    // Without ⌘ the body of a take still swipes, and moves nothing.
    let items = rig.written();
    rig.wait(1.0);
    rig.swipe(rig.on_lane(1.4, 1, 0.6), rig.on_lane(2.6, 1, 0.6));
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 1.5, 2), (1.5, 2.5, 1), (2.5, 3.0, 2), (3.0, 4.0, 1)]);
    assert_eq!(rig.written(), items);
}

#[test]
fn a_track_with_takes_shows_an_empty_row_below_them_and_one_without_does_not() {
    let mut rig = Rig::new("takes-drop-row");
    let l = rig.app.layout();
    assert_eq!(l.rows_height, 2.0 * l.track_h, "no takes, no lane rows");
    rig.record(0, 1.0, 3.0);
    // The main lane and two takes, shown below the track's own row.
    rig.key(Key::T, NONE);
    let l = rig.app.layout();
    assert_eq!(rig.tracks()[0].lanes.len(), 3);
    assert_eq!(l.rows_height, 2.0 * l.track_h + 4.0 * l.sub_h, "the three lanes and one empty row");
    // The row under the last lane is part of the track: the next track starts after it.
    let below = rig.on_lane(2.0, 3, 0.5);
    assert!(below.y < l.lanes.top() + l.track_h + 4.0 * l.sub_h);
    // Hidden, the takes take no room, the empty row neither.
    rig.key(Key::T, NONE);
    let l = rig.app.layout();
    assert_eq!(l.rows_height, 2.0 * l.track_h);
}

#[test]
fn dropping_a_take_on_the_empty_row_makes_a_new_lane_for_it_in_one_undo_step() {
    let mut rig = Rig::new("takes-drop-new-lane");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let (take, before) = (rig.lane_item(2), rig.app.session().project().clone());
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 3, 0.6), NONE);
    let t = rig.tracks()[0];
    assert_eq!(t.lanes.len(), 3, "one lane is added, and the one left empty goes");
    assert_ne!(t.lanes[2].id, before.all_tracks()[0].lanes[2].id);
    assert_eq!(t.lanes[2].items.iter().map(|i| (i.id, i.start)).collect::<Vec<_>>(), [(take.id, take.start)]);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)], "the comp goes with it");
    // The row under the new lane is empty again, ready for the next.
    assert_eq!(rig.app.layout().rows_height, 2.0 * rig.app.layout().track_h + 4.0 * rig.app.layout().sub_h);
    assert_eq!(rig.app.session().undo_title(), Some("Move take item"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &before);
}

#[test]
fn a_swipe_with_the_draw_tool_on_the_empty_row_changes_nothing() {
    let mut rig = Rig::new("takes-swipe-drop-row");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let before = rig.app.session().project().clone();
    rig.swipe(rig.on_lane(1.2, 3, 0.5), rig.on_lane(2.8, 3, 0.5));
    assert_eq!(rig.app.session().project(), &before);
    assert_eq!(rig.tracks()[0].lanes.len(), 3);
}

#[test]
fn the_split_and_glue_tools_cut_a_take_in_its_lane_row_and_join_it_again() {
    let mut rig = Rig::new("take-split-glue");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let lane = |rig: &Rig| rig.tracks()[0].lanes[2].items.len();
    rig.key(Key::Num3, NONE);
    rig.click(rig.on_lane(2.0, 2, 0.6), NONE);
    assert_eq!(lane(&rig), 2, "split in the lane row");
    rig.key(Key::Num4, NONE);
    rig.wait(1.0);
    rig.click(rig.on_lane(1.5, 2, 0.6), NONE);
    assert_eq!(lane(&rig), 1, "glued in the lane row");
    // On the comp in the top row the tools work on the comp, with all its takes.
    rig.key(Key::Num3, NONE);
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.5), NONE);
    assert_eq!((lane(&rig), rig.tracks()[0].comps.len()), (2, 2), "split in the top row");
    rig.key(Key::Num4, NONE);
    rig.wait(1.0);
    rig.click(rig.at(1.5, 0, 0.5), NONE);
    assert_eq!((lane(&rig), rig.tracks()[0].comps.len()), (1, 1), "glued in the top row");
    rig.key(Key::Num1, NONE);
}

#[test]
fn a_click_on_a_comp_where_the_main_lane_is_heard_through_it_still_selects_the_comp() {
    let mut rig = Rig::new("comp-over-main");
    rig.record_over_main(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    rig.swipe(rig.on_lane(1.5, 0, 0.6), rig.on_lane(2.5, 0, 0.6));
    assert_eq!(rig.comp(0), [(1.0, 1.5, 1), (2.5, 3.0, 1)], "the main lane is heard in between");
    let comp = rig.tracks()[0].comps[0].id;
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.5), NONE);
    let selection = &rig.app.session().view().selection;
    assert_eq!((selection.comps.clone(), selection.items.len()), ([comp].into(), 0));
}

#[test]
fn a_playhead_leaving_the_view_to_the_left_pages_back_to_the_right_edge() {
    let mut rig = Rig::new("page-back");
    // Content far to the right, so that the view may go there.
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    rig.app.session_mut().run("item.move_by", serde_json::json!({ "seconds": 100.0 })).unwrap();
    for _ in 0..30 {
        rig.key(Key::CloseBracket, NONE);
    }
    let (view, share) = (rig.app.layout().lanes.width() / rig.app.layout().pps as f32, |rig: &Rig| {
        let l = rig.app.layout();
        (rig.app.session().view().cursor - l.scroll_t) * l.pps / l.lanes.width() as f64
    });
    assert!(share(&rig) < 0.1, "going right the playhead comes in near the left edge, at {}", share(&rig));
    let scroll = rig.app.layout().scroll_t;
    assert!(scroll > view as f64);
    // Back a bar at a time: nothing moves until the playhead is off the left edge.
    loop {
        rig.key(Key::OpenBracket, NONE);
        if rig.app.session().view().cursor < scroll {
            break;
        }
        assert_eq!(rig.app.layout().scroll_t, scroll);
    }
    assert!((share(&rig) - 0.95).abs() < 0.01, "going left it comes in near the right edge, at {}", share(&rig));
    assert_eq!(rig.app.session().undo_title(), Some("Move items"), "paging is no edit");
    // Never before time zero: back at the start the view is at the start.
    for _ in 0..40 {
        rig.key(Key::OpenBracket, NONE);
    }
    assert_eq!((rig.app.session().view().cursor, rig.app.layout().scroll_t), (0.0, 0.0));
}

#[test]
fn the_split_tool_leaves_only_the_later_piece_selected() {
    let mut rig = Rig::new("split-selection");
    rig.key(Key::Num3, NONE);
    rig.click(rig.at(1.52, 0, 0.5), NONE);
    let pieces = rig.items(0);
    assert_eq!(pieces.len(), 2);
    assert_eq!(rig.app.session().view().selection.items, [pieces[1].id].into());
}

#[test]
fn cmd_click_toggles_an_item_in_the_selection_and_cmd_during_a_drag_still_means_no_snap() {
    let mut rig = Rig::new("cmd-click-item");
    let (one, two) = (rig.at(2.0, 0, 0.6), rig.at(2.0, 1, 0.6));
    rig.click(one, NONE);
    rig.click(two, CMD);
    assert_eq!(rig.selected(), 2, "⌘ adds");
    rig.click(two, CMD);
    assert_eq!(rig.selected(), 1, "and takes out");
    assert_eq!(rig.app.session().view().selection.items, [rig.items(0)[0].id].into());

    // A ⌘ press on an unselected item that turns into a drag drags, off the grid, and
    // takes the selection along with it.
    let pps = rig.app.layout().pps;
    rig.drag(two, two + vec2(90.0, 0.0), CMD);
    assert!((rig.items(1)[0].start - 90.0 / pps).abs() < 1e-9);
    assert!((rig.items(0)[0].start - 90.0 / pps).abs() < 1e-9);
    assert_eq!(rig.selected(), 2);
    // So does one on a selected item: it is not taken out of the selection.
    let moved = rig.at(2.0 + 90.0 / pps, 0, 0.6);
    rig.wait(1.0);
    rig.drag(moved, moved + vec2(30.0, 0.0), CMD);
    assert_eq!(rig.selected(), 2);
    assert!((rig.items(0)[0].start - 120.0 / pps).abs() < 1e-9);
}

#[test]
fn cmd_click_toggles_a_comp_and_a_take_in_the_selection() {
    let mut rig = Rig::new("cmd-click-comp");
    rig.record(0, 1.0, 3.0);
    let comp = rig.tracks()[0].comps[0].id;
    rig.click(rig.at(2.0, 0, 0.6), CMD);
    assert_eq!(rig.comps(), [comp].into(), "⌘ adds the comp");
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), CMD);
    assert!(rig.comps().is_empty(), "and takes it out");

    rig.key(Key::T, NONE);
    let take = rig.lane_item(2).id;
    // A recording leaves its take selected.
    rig.click(rig.at(8.0, 0, 0.5), NONE);
    assert_eq!(rig.selected(), 0);
    rig.click(rig.on_lane(2.0, 2, 0.6), CMD);
    assert_eq!(rig.app.session().view().selection.items, [take].into());
    rig.wait(1.0);
    rig.click(rig.on_lane(2.0, 2, 0.6), CMD);
    assert!(rig.app.session().view().selection.items.is_empty());
    // A ⌘ drag of a take moves it, off the grid, and leaves it selected.
    let pps = rig.app.layout().pps;
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 2, 0.6) + vec2(30.0, 0.0), CMD);
    assert!((rig.lane_item(2).start - (1.0 + 30.0 / pps)).abs() < 1e-9);
    assert_eq!(rig.app.session().view().selection.items, [take].into());
}

#[test]
fn a_drag_from_empty_space_selects_what_the_band_touches_and_shift_or_cmd_adds() {
    let mut rig = Rig::new("rubber-band");
    let (first, second) = (rig.items(0)[0].id, rig.items(1)[0].id);
    let undo = rig.app.session().undo_title().map(str::to_owned);
    rig.key(Key::A, CMD);
    // Over both tracks: both items, and the selection it replaces is gone.
    rig.click(rig.at(2.0, 1, 0.6), NONE);
    rig.wait(1.0);
    rig.drag(rig.at(8.0, 0, 0.2), rig.at(3.0, 1, 0.8), NONE);
    assert_eq!(rig.app.session().view().selection.items, [first, second].into());
    // Over one track only, in its own row.
    rig.wait(1.0);
    rig.drag(rig.at(8.0, 1, 0.3), rig.at(3.0, 1, 0.7), NONE);
    assert_eq!(rig.app.session().view().selection.items, [second].into());
    // ⇧ and ⌘ add to it.
    rig.wait(1.0);
    rig.drag(rig.at(8.0, 0, 0.3), rig.at(3.0, 0, 0.7), SHIFT);
    assert_eq!(rig.app.session().view().selection.items, [first, second].into());
    rig.click(rig.at(8.0, 0, 0.5), NONE);
    assert_eq!(rig.selected(), 0, "a click on empty space still clears");
    rig.drag(rig.at(8.0, 0, 0.3), rig.at(3.0, 0, 0.7), NONE);
    rig.wait(1.0);
    rig.drag(rig.at(8.0, 1, 0.3), rig.at(3.0, 1, 0.7), CMD);
    assert_eq!(rig.app.session().view().selection.items, [first, second].into());
    // A band that touches nothing selects nothing, and none of this is an edit or moves
    // the playhead.
    rig.wait(1.0);
    let cursor = rig.app.session().view().cursor;
    rig.drag(rig.at(9.0, 0, 0.3), rig.at(8.0, 1, 0.7), NONE);
    assert_eq!(rig.selected(), 0);
    assert_eq!(rig.app.session().view().cursor, cursor);
    assert_eq!(rig.app.session().undo_title().map(str::to_owned), undo);
}

#[test]
fn the_band_touches_comps_in_the_top_row_and_takes_in_the_lane_rows() {
    let mut rig = Rig::new("rubber-band-takes");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let comp = rig.tracks()[0].comps[0].id;
    let take = rig.lane_item(2).id;
    // From the top row down to the take's row.
    rig.drag(rig.at(8.0, 0, 0.3), rig.on_lane(2.5, 2, 0.5), NONE);
    assert_eq!(rig.comps(), [comp].into());
    assert!(rig.app.session().view().selection.items.contains(&take));
    // Only the take's row: the comp is not touched.
    rig.wait(1.0);
    rig.drag(rig.on_lane(8.0, 2, 0.3), rig.on_lane(2.5, 2, 0.7), NONE);
    assert!(rig.comps().is_empty());
    assert_eq!(rig.app.session().view().selection.items, [take].into());
}

#[test]
fn dragging_one_of_several_selected_headers_moves_them_all_as_one_step() {
    let mut rig = Rig::with_tracks("headers-move", &["a", "b", "c"]);
    let ids = rig.track_ids();
    rig.click(rig.header(0, 0.5), NONE);
    rig.click(rig.header(1, 0.5), SHIFT);
    assert_eq!(rig.selected_tracks(), 2);
    // Below the last: they keep their order.
    rig.wait(1.0);
    rig.drag(rig.header(0, 0.5), rig.header(2, 0.9), NONE);
    assert_eq!(rig.track_ids(), [ids[2], ids[0], ids[1]]);
    assert_eq!(rig.selected_track_ids().len(), 2, "both stay selected");
    assert_eq!(rig.app.session().undo_title(), Some("Move tracks to a place"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.track_ids(), ids);
    assert_ne!(rig.app.session().undo_title(), Some("Move tracks to a place"), "one step");

    // Onto the middle of the third, they become its children.
    rig.wait(1.0);
    rig.drag(rig.header(1, 0.5), rig.header(2, 0.5), NONE);
    let children: Vec<TrackId> = rig.app.session().project().track(ids[2]).unwrap().children.iter().map(|t| t.id).collect();
    assert_eq!(children, [ids[0], ids[1]]);
    rig.key(Key::Z, CMD);
    // Not onto one of themselves, nor to where they already are.
    assert_eq!(rig.selected_tracks(), 2);
    rig.wait(1.0);
    rig.drag(rig.header(0, 0.5), rig.header(1, 0.5), NONE);
    rig.wait(1.0);
    rig.drag(rig.header(0, 0.5), rig.header(1, 0.9), NONE);
    assert_eq!((rig.track_ids(), rig.app.renaming()), (ids, None));
    assert_ne!(rig.app.session().undo_title(), Some("Move tracks to a place"));
}

#[test]
fn a_marker_inside_a_section_is_drawn_over_it_and_can_be_picked_dragged_and_renamed() {
    let mut rig = Rig::with_section("marker-in-section");
    // A marker at 8 s, inside the section that runs from 4 s to 20 s.
    rig.playhead_to(8.0);
    rig.key(Key::M, ALT);
    let marker = rig.sections().into_iter().find(|s| s.is_marker()).unwrap();
    assert_eq!(marker.start, 8.0);
    rig.wait(1.0);
    // Its flag is the marker's, not the section's: a drag moves the marker.
    let flag = rig.in_sections(8.0) + vec2(6.0, -4.0);
    rig.drag(flag, flag + vec2(60.0, 0.0), NONE);
    let sections = rig.sections();
    assert_eq!(sections.iter().find(|s| !s.is_marker()).map(|s| s.start), Some(4.0), "the section stayed");
    assert_eq!(sections.iter().find(|s| s.is_marker()).map(|s| s.start), Some(9.0));
    assert_eq!(rig.app.session().undo_title(), Some("Move section"));
    // A double click on it renames it, not the section.
    rig.wait(1.0);
    let flag = rig.in_sections(9.0) + vec2(6.0, -4.0);
    rig.double_click(flag);
    assert_eq!(rig.app.lane_text(), Some(marker.name.as_str()));
    // Elsewhere in the section, the section is still what is hit.
    rig.key(Key::Escape, NONE);
    rig.wait(1.0);
    rig.drag(rig.in_sections(14.0), rig.in_sections(14.0) + vec2(60.0, 0.0), NONE);
    assert_eq!(rig.sections().iter().find(|s| !s.is_marker()).map(|s| s.start), Some(5.0));
}

#[test]
fn a_click_on_a_track_name_and_then_a_drag_from_it_moves_the_track_and_edits_no_name() {
    let mut rig = Rig::new("header-click-drag");
    let ids: Vec<_> = rig.tracks().iter().map(|t| t.id).collect();
    let (l, x) = (rig.app.layout(), rig.name_of(0).x);
    let name = |row: f32| pos2(x, l.lanes.top() + (row + 0.3) * l.track_h);
    rig.click(name(0.0), NONE);
    rig.drag(name(0.0), name(1.9), NONE);
    assert_eq!(rig.app.renaming(), None, "no name field opened");
    assert_eq!(rig.tracks().iter().map(|t| t.id).collect::<Vec<_>>(), [ids[1], ids[0]]);
}

#[test]
fn a_fade_is_made_logarithmic_by_the_corner_and_its_handle_then_sets_its_length() {
    let mut rig = Rig::new("fade-handle");
    let pps = rig.app.layout().pps as f32;
    // The corner makes the fade, in the shape new item fades have.
    let corner = rig.at(0.0, 0, 0.0) + vec2(5.0, 6.0);
    rig.drag(corner, corner + vec2(pps, 0.0), CMD);
    assert_eq!(rig.items(0)[0].fade_in, moody_model::Fade { len: 1.0, shape: FadeShape::Logarithmic, ..Default::default() });
    rig.wait(1.0);
    // The handle is where the fade ends, well away from the corner; a drag there changes it.
    let handle = rig.at(1.0, 0, 0.0) + vec2(0.0, 6.0);
    rig.drag(handle, handle + vec2(pps * 0.5, 0.0), CMD);
    let fade = rig.items(0)[0].fade_in;
    assert!((fade.len - 1.5).abs() < 1e-6 && fade.shape == FadeShape::Logarithmic, "{fade:?}");
    assert_eq!(rig.app.session().undo_title(), Some("Set fade in"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.items(0)[0].fade_in.len, 1.0, "one step for the drag");
    // The fade out has its handle at the other end, and it can be pulled in from there.
    rig.wait(1.0);
    let corner = rig.at(4.0, 0, 0.0) + vec2(-5.0, 6.0);
    rig.drag(corner, corner - vec2(pps, 0.0), CMD);
    assert!((rig.items(0)[0].fade_out.len - 1.0).abs() < 1e-6);
    rig.wait(1.0);
    let handle = rig.at(3.0, 0, 0.0) + vec2(0.0, 6.0);
    rig.drag(handle, handle - vec2(pps * 0.5, 0.0), CMD);
    assert!((rig.items(0)[0].fade_out.len - 1.5).abs() < 1e-6);
    // With the fade at zero length the corner is still the way in, and the frame draws.
    rig.wait(1.0);
    rig.drag(rig.at(1.0, 0, 0.0) + vec2(0.0, 6.0), rig.at(0.0, 0, 0.0) + vec2(0.0, 6.0), CMD);
    assert_eq!(rig.items(0)[0].fade_in.len, 0.0);
    rig.wait(1.0);
    let corner = rig.at(0.0, 0, 0.0) + vec2(5.0, 6.0);
    rig.drag(corner, corner + vec2(30.0, 0.0), CMD);
    assert!(rig.items(0)[0].fade_in.len > 0.0, "the corner works on a fade of no length");
}

#[test]
fn double_clicking_a_fade_handle_cycles_its_shape_as_one_undo_step() {
    let mut rig = Rig::new("fade-shape");
    let pps = rig.app.layout().pps as f32;
    let corner = rig.at(0.0, 0, 0.0) + vec2(5.0, 6.0);
    rig.drag(corner, corner + vec2(pps, 0.0), CMD);
    let handle = rig.at(1.0, 0, 0.0) + vec2(0.0, 6.0);
    let shape = |rig: &Rig| rig.items(0)[0].fade_in.shape;
    for want in [FadeShape::EqualPower, FadeShape::Linear, FadeShape::SCurve, FadeShape::Logarithmic] {
        rig.wait(1.0);
        rig.click(handle, NONE);
        rig.click(handle, NONE);
        assert_eq!(shape(&rig), want);
        assert_eq!(rig.app.session().undo_title(), Some("Set fade in"));
        assert_eq!(rig.items(0)[0].fade_in.len, 1.0, "the length stays");
    }
    // One click does nothing to the shape, and one step undoes one change.
    rig.wait(1.0);
    rig.click(handle, NONE);
    assert_eq!(shape(&rig), FadeShape::Logarithmic);
    rig.key(Key::Z, CMD);
    assert_eq!(shape(&rig), FadeShape::SCurve);
    // The corner does it too when the fade exists, and so does the fade out's handle.
    rig.wait(1.0);
    let at = rig.at(0.0, 0, 0.0) + vec2(5.0, 6.0);
    rig.click(at, NONE);
    rig.click(at, NONE);
    assert_eq!(shape(&rig), FadeShape::Logarithmic);
    rig.wait(1.0);
    let out = rig.at(4.0, 0, 0.0) + vec2(-5.0, 6.0);
    rig.drag(out, out - vec2(pps, 0.0), CMD);
    let out = rig.at(3.0, 0, 0.0) + vec2(0.0, 6.0);
    rig.wait(1.0);
    rig.click(out, NONE);
    rig.click(out, NONE);
    assert_eq!((rig.items(0)[0].fade_out.shape, shape(&rig)), (FadeShape::EqualPower, FadeShape::Logarithmic));
}

#[test]
fn dragging_a_fade_handle_up_or_down_bends_it_in_the_same_undo_step_as_its_length() {
    let mut rig = Rig::new("fade-bend");
    let pps = rig.app.layout().pps as f32;
    let corner = rig.at(0.0, 0, 0.0) + vec2(5.0, 6.0);
    rig.drag(corner, corner + vec2(pps, 0.0), CMD);
    assert_eq!(rig.items(0)[0].fade_in.bend, 0.0, "a drag along does not bend");
    rig.wait(1.0);
    let handle = rig.at(1.0, 0, 0.0) + vec2(0.0, 6.0);
    rig.drag(handle, handle + vec2(pps * 0.5, -40.0), CMD);
    let fade = rig.items(0)[0].fade_in;
    assert!((fade.len - 1.5).abs() < 1e-6 && (fade.bend - 0.425).abs() < 1e-6, "{fade:?}");
    assert_eq!(fade.shape, FadeShape::Logarithmic, "the shape stays");
    assert_eq!(rig.app.session().undo_title(), Some("Set fade in"));
    rig.key(Key::Z, CMD);
    let fade = rig.items(0)[0].fade_in;
    assert!((fade.len - 1.0).abs() < 1e-6 && fade.bend == 0.0, "one step for both: {fade:?}");
    // Down bends the other way, and a long way stops at the end of the range.
    rig.wait(1.0);
    rig.drag(handle, handle + vec2(0.0, 400.0), CMD);
    assert_eq!(rig.items(0)[0].fade_in.bend, -1.0);
    // A little wobble while the length is what is meant leaves the bend alone.
    rig.key(Key::Z, CMD);
    rig.wait(1.0);
    rig.drag(handle, handle + vec2(pps * 0.5, 5.0), CMD);
    let fade = rig.items(0)[0].fade_in;
    assert!((fade.len - 1.5).abs() < 1e-6 && fade.bend == 0.0, "{fade:?}");
    // Nor does a double-click lose the bend when it cycles the shape.
    rig.wait(1.0);
    let handle = rig.at(1.5, 0, 0.0) + vec2(0.0, 6.0);
    rig.drag(handle, handle + vec2(0.0, -24.0), CMD);
    let bent = rig.items(0)[0].fade_in.bend;
    assert!((bent - 0.225).abs() < 1e-6, "{bent}");
    rig.wait(1.0);
    rig.click(handle, NONE);
    rig.click(handle, NONE);
    let fade = rig.items(0)[0].fade_in;
    assert_eq!((fade.shape, fade.bend), (FadeShape::EqualPower, bent));
}

#[test]
fn a_comps_fade_handle_dragged_up_bends_the_fade_in_one_undo_step() {
    let mut rig = Rig::new("comp-fade-bend");
    rig.record(0, 1.0, 3.0);
    let pps = rig.app.layout().pps as f32;
    let comp = |rig: &Rig| rig.tracks()[0].comps[0].clone();
    let top = |rig: &Rig, secs: f64, dx: f32| rig.at(secs, 0, 0.0) + vec2(dx, 6.0);
    rig.drag(top(&rig, 0.0, 5.0), top(&rig, 0.5, 5.0), NONE);
    rig.wait(1.0);
    let handle = top(&rig, 0.0, comp(&rig).fade_in.len as f32 * pps);
    rig.drag(handle, handle + vec2(0.0, -40.0), CMD);
    let fade = comp(&rig).fade_in;
    assert!((fade.len - 0.5).abs() < 0.02 && (fade.bend - 0.425).abs() < 1e-6, "{fade:?}");
    assert_eq!(rig.app.session().undo_title(), Some("Set comp fade in"));
    rig.key(Key::Z, CMD);
    assert_eq!(comp(&rig).fade_in.bend, 0.0);
}

#[test]
fn a_comps_fade_has_a_handle_that_sets_it_and_a_double_click_that_cycles_its_shape() {
    let mut rig = Rig::new("comp-fade-handle");
    rig.record(0, 1.0, 3.0);
    let pps = rig.app.layout().pps as f32;
    let comp = |rig: &Rig| rig.tracks()[0].comps[0].clone();
    let top = |rig: &Rig, secs: f64, dx: f32| rig.at(secs, 0, 0.0) + vec2(dx, 6.0);
    rig.drag(top(&rig, 0.0, 5.0), top(&rig, 0.5, 5.0), NONE);
    assert!((comp(&rig).fade_in.len - 0.5).abs() < 1e-3);
    assert_eq!(comp(&rig).fade_in.shape, FadeShape::Logarithmic);
    rig.wait(1.0);
    // From the handle, where the fade ends.
    let handle = top(&rig, 0.0, comp(&rig).fade_in.len as f32 * pps);
    // (Not as far as 1 s, where the comp's boundary has a handle of its own.)
    rig.drag(handle, handle + vec2(pps * 0.2, 0.0), CMD);
    assert!((comp(&rig).fade_in.len - 0.7).abs() < 0.02, "{:?}", comp(&rig).fade_in);
    assert_eq!(rig.app.session().undo_title(), Some("Set comp fade in"));
    rig.wait(1.0);
    let handle = top(&rig, 0.0, comp(&rig).fade_in.len as f32 * pps);
    rig.click(handle, NONE);
    rig.click(handle, NONE);
    assert_eq!(comp(&rig).fade_in.shape, FadeShape::EqualPower, "{} {:?}", rig.app.message(), comp(&rig).fade_in);
    assert_eq!(rig.app.session().undo_title(), Some("Set comp fade in"));
    assert!((comp(&rig).fade_in.len - 0.7).abs() < 0.02, "the length stays");
}

#[test]
fn dragging_a_tempo_point_sideways_moves_it_to_a_bar_and_up_or_down_changes_its_tempo() {
    let mut rig = Rig::with_tempo_point("tempo-drag");
    let on_point = rig.in_tempo(4.0 * 60.0 + 10.0);
    // Two bars later (a bar is 2 s, 120 points), with the tempo untouched.
    rig.drag(on_point, on_point + vec2(250.0, 0.0), NONE);
    assert_eq!(rig.points(), [(1, 120.0, false), (5, 120.0, false)], "to the bar nearest the pointer");
    assert_eq!(rig.app.session().undo_title(), Some("Move tempo change"));
    // Up 20 points is 10 bpm more; the value shows as the point's label while it moves.
    rig.wait(1.0);
    let on_point = rig.in_tempo(8.0 * 60.0 + 10.0);
    rig.press(on_point, NONE);
    rig.move_to(on_point - vec2(0.0, 20.0), NONE);
    assert_eq!(rig.points()[1], (5, 130.0, false), "previewed while the button is down");
    rig.release(on_point - vec2(0.0, 20.0), NONE);
    assert_eq!(rig.points(), [(1, 120.0, false), (5, 130.0, false)]);
    assert_eq!(rig.app.session().undo_title(), Some("Move tempo change"));
    // Both at once, down 10 points and back a bar.
    rig.wait(1.0);
    let on_point = rig.in_tempo(8.0 * 60.0 + 10.0);
    rig.drag(on_point, on_point + vec2(-120.0, 10.0), NONE);
    assert_eq!(rig.points(), [(1, 120.0, false), (4, 125.0, false)]);
    // One undo step each.
    rig.key(Key::Z, CMD);
    assert_eq!(rig.points(), [(1, 120.0, false), (5, 130.0, false)]);
    rig.key(Key::Z, CMD);
    rig.key(Key::Z, CMD);
    assert_eq!(rig.points(), [(1, 120.0, false), (3, 120.0, false)]);
    // The drag was not a click: the playhead stayed where it was.
    assert_eq!(rig.app.session().view().cursor, 0.0);
}

#[test]
fn the_first_tempo_point_takes_a_new_tempo_from_a_drag_but_cannot_move_in_time() {
    let mut rig = Rig::with_tempo_point("tempo-first");
    let on_first = rig.in_tempo(10.0);
    rig.drag(on_first, on_first + vec2(100.0, -10.0), NONE);
    assert_eq!(rig.points(), [(1, 125.0, false), (3, 120.0, false)]);
    assert_eq!(rig.tempo().points()[0].beat, 0.0);
    // A point does not land on another one: it stays where it last was.
    rig.wait(1.0);
    rig.app.session_mut().run("tempo.set", serde_json::json!({ "bpm": 100.0, "at_bar": 5 })).unwrap();
    rig.wait(0.1);
    let before = rig.points();
    let on_point = rig.in_tempo(8.0 * 60.0 + 10.0);
    // Straight onto the bar of the other point (bars are shorter by the tempo of the first).
    let onto = rig.in_tempo((rig.tempo().bar_start_secs(2) * rig.app.layout().pps) as f32 + 10.0);
    rig.press(on_point, NONE);
    rig.move_to(onto, NONE);
    rig.release(onto, NONE);
    assert_eq!(rig.points(), before);
}

#[test]
fn alt_click_on_a_tempo_point_switches_it_between_step_and_ramp() {
    let mut rig = Rig::with_tempo_point("tempo-ramp-toggle");
    let on_point = rig.in_tempo(4.0 * 60.0 + 10.0);
    rig.click(on_point, ALT);
    assert_eq!(rig.points(), [(1, 120.0, false), (3, 120.0, true)]);
    assert_eq!(rig.app.session().undo_title(), Some("Set tempo"));
    assert_eq!(rig.app.session().view().cursor, 0.0, "it is not a click on the lane");
    rig.wait(1.0);
    rig.click(on_point, ALT);
    assert_eq!(rig.points(), [(1, 120.0, false), (3, 120.0, false)]);
    // A signature is not a tempo point: ⌥ still means what it did there.
    assert_eq!(rig.tempo().signatures().len(), 1);
    // Frames draw both kinds, steps and ramps.
    rig.click(on_point, ALT);
    rig.wait(0.1);
}

#[test]
fn the_draw_tool_adds_a_tempo_point_at_the_bar_and_the_tempo_under_the_pointer() {
    let mut rig = Rig::new("tempo-draw");
    // Points of 120 at the start and 60 at bar 5 give the lane a scale: 60 at the foot, 120 at the top.
    rig.app.session_mut().run("tempo.set", serde_json::json!({ "bpm": 60.0, "at_bar": 5 })).unwrap();
    rig.wait(0.1);
    let undo = rig.app.session().undo_title().map(str::to_string);
    assert_eq!(undo.as_deref(), Some("Set tempo"));
    rig.key(Key::Num7, NONE);
    // Half way up, in bar 3 (the click is nearer to its line than to bar 4's).
    let at = pos2(rig.in_tempo(4.0 * 60.0 + 20.0).x, rig.app.tempo_dot_y(90.0));
    rig.click(at, NONE);
    assert_eq!(rig.points(), [(1, 120.0, false), (3, 90.0, false), (5, 60.0, false)]);
    assert_eq!(rig.app.session().undo_title(), Some("Set tempo"));
    assert_eq!(rig.app.session().view().cursor, 0.0, "the playhead stays");
    rig.key(Key::Z, CMD);
    assert_eq!(rig.points(), [(1, 120.0, false), (5, 60.0, false)]);
    // Nearer the top, a faster tempo; at an existing point nothing is added.
    rig.wait(1.0);
    rig.click(pos2(rig.in_tempo(2.0 * 60.0 + 10.0).x, rig.app.tempo_dot_y(120.0)), NONE);
    assert_eq!(rig.points(), [(1, 120.0, false), (2, 120.0, false), (5, 60.0, false)]);
    rig.wait(1.0);
    rig.click(pos2(rig.in_tempo(2.0 * 60.0 + 10.0).x, rig.app.tempo_dot_y(120.0) + 2.0), NONE);
    assert_eq!(rig.points().len(), 3);
    rig.key(Key::Num1, NONE);
}

#[test]
fn an_item_held_still_over_another_stays_where_it_is() {
    let mut rig = Rig::new("drag-steady");
    let first = rig.items(0)[0].id;
    let from = rig.at(2.0, 1, 0.6);
    rig.press(from, NONE);
    let mut worst: f64 = 0.0;
    // Every place a few points apart over the end of the first item, held for some frames:
    // snapping to the edges the drag itself moves made the item flip between two places.
    for step in 0..60 {
        let to = rig.at(4.0, 0, 0.6) + vec2(step as f32 * 3.0, 0.0);
        rig.move_to(to, NONE);
        let start = |rig: &Rig| rig.items(0).into_iter().find(|i| i.id != first).map(|i| i.start);
        let held = start(&rig);
        for _ in 0..4 {
            rig.move_to(to, NONE);
            if let (Some(a), Some(b)) = (held, start(&rig)) {
                worst = worst.max((a - b).abs());
            }
        }
    }
    rig.release(rig.at(4.0, 0, 0.6), NONE);
    assert_eq!(worst, 0.0, "the item moved while the pointer stood still");
}

#[test]
fn a_renamed_track_opens_with_its_name_selected_so_typing_replaces_it() {
    let mut rig = Rig::new("rename-selected");
    rig.click(rig.name_of(1), NONE);
    rig.click(rig.name_of(1), NONE);
    assert_eq!(rig.app.renaming(), Some("rename-selected-two"));
    rig.text("Lead");
    assert_eq!(rig.app.renaming(), Some("Lead"));
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.track_names()[1], "Lead");
}

#[test]
fn an_arrow_key_keeps_the_name_that_was_selected() {
    let mut rig = Rig::new("rename-arrow");
    for (key, expected) in [(Key::ArrowRight, "rename-arrow-two!"), (Key::ArrowLeft, "!rename-arrow-two")] {
        rig.wait(1.0);
        rig.click(rig.name_of(1), NONE);
        rig.click(rig.name_of(1), NONE);
        rig.key(key, NONE);
        rig.text("!");
        assert_eq!(rig.app.renaming(), Some(expected));
        rig.key(Key::Escape, NONE);
    }
    // ⌘A selects it again after the caret has moved.
    rig.wait(1.0);
    rig.click(rig.name_of(0), NONE);
    rig.click(rig.name_of(0), NONE);
    rig.key(Key::ArrowLeft, NONE);
    rig.key(Key::A, CMD);
    rig.key(Key::Backspace, NONE);
    assert_eq!(rig.app.renaming(), Some(""));
}

#[test]
fn dragging_the_lower_edge_of_a_header_sets_that_tracks_height_and_moves_the_rows_below() {
    let mut rig = Rig::with_tracks("height-drag", &["a", "b", "c"]);
    let default = rig.app.layout().track_h;
    rig.drag(rig.grip(1), rig.grip(1) + vec2(0.0, 40.0), NONE);
    let l = rig.app.layout();
    assert_eq!(l.rows.iter().map(|r| r.1).collect::<Vec<_>>(), [default, default + 40.0, default]);
    assert_eq!(l.rows[2].0, 2.0 * default + 40.0, "the row below starts where the taller one ends");
    assert_eq!(l.rows_height, 3.0 * default + 40.0);
    // Not part of the document, and nothing was selected by it.
    assert_eq!(rig.app.session().undo_title(), Some("Import audio"));
    assert_eq!(rig.selected_tracks(), 0);

    // Lower, with the pointer far above, and the least is kept.
    rig.wait(1.0);
    rig.drag(rig.grip(1), rig.grip(1) - vec2(0.0, 500.0), NONE);
    assert_eq!(rig.app.layout().rows[1].1, 24.0);
}

#[test]
fn escape_during_a_height_drag_puts_the_height_back() {
    let mut rig = Rig::with_tracks("height-escape", &["a", "b"]);
    let default = rig.app.layout().track_h;
    let from = rig.grip(0);
    rig.press(from, NONE);
    rig.move_to(from + vec2(0.0, 30.0), NONE);
    assert_eq!(rig.app.layout().rows[0].1, default + 30.0);
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.app.layout().rows[0].1, default);
}

#[test]
fn the_height_goes_to_all_selected_tracks_when_the_header_is_one_of_them() {
    let mut rig = Rig::with_tracks("height-selected", &["a", "b", "c"]);
    let default = rig.app.layout().track_h;
    rig.click(rig.header(0, 0.5), NONE);
    rig.click(rig.header(1, 0.5), CMD);
    assert_eq!(rig.selected_tracks(), 2);
    rig.wait(1.0);
    rig.drag(rig.grip(1), rig.grip(1) + vec2(0.0, 30.0), NONE);
    let heights: Vec<f32> = rig.app.layout().rows.iter().map(|r| r.1).collect();
    assert_eq!(heights, [default + 30.0, default + 30.0, default]);
    assert_eq!(rig.selected_tracks(), 2, "the selection stays");

    // A header that is not selected sets only its own height.
    rig.wait(1.0);
    rig.drag(rig.grip(2), rig.grip(2) + vec2(0.0, 10.0), NONE);
    let heights: Vec<f32> = rig.app.layout().rows.iter().map(|r| r.1).collect();
    assert_eq!(heights, [default + 30.0, default + 30.0, default + 10.0]);

    // And a double-click on the edge of a selected one puts all of them back.
    rig.wait(1.0);
    rig.click(rig.grip(0), NONE);
    rig.click(rig.grip(0), NONE);
    let heights: Vec<f32> = rig.app.layout().rows.iter().map(|r| r.1).collect();
    assert_eq!(heights, [default, default, default + 10.0]);
}

#[test]
fn a_double_click_on_the_lower_edge_puts_the_default_height_back() {
    let mut rig = Rig::with_tracks("height-reset", &["a", "b"]);
    let default = rig.app.layout().track_h;
    rig.drag(rig.grip(0), rig.grip(0) + vec2(0.0, 50.0), NONE);
    assert_eq!(rig.app.layout().rows[0].1, default + 50.0);
    rig.wait(1.0);
    rig.click(rig.grip(0), NONE);
    assert_eq!(rig.app.layout().rows[0].1, default + 50.0, "one click leaves it");
    rig.click(rig.grip(0), NONE);
    assert_eq!(rig.app.layout().rows[0].1, default);
    assert_eq!(rig.app.layout().rows[1].0, default);
}

#[test]
fn zooming_the_tracks_scales_a_height_of_its_own_with_the_others() {
    let mut rig = Rig::with_tracks("height-zoom", &["a", "b"]);
    let default = rig.app.layout().track_h;
    rig.drag(rig.grip(0), rig.grip(0) + vec2(0.0, default), NONE);
    assert_eq!(rig.app.layout().rows[0].1, 2.0 * default);
    rig.key(Key::Minus, Modifiers { alt: true, ..CMD });
    rig.wait(1.0);
    let l = rig.app.layout();
    assert!(l.track_h < default, "{} was {default}", l.track_h);
    assert!((l.rows[0].1 / l.rows[1].1 - 2.0).abs() < 1e-3, "{:?}", l.rows);
}

#[test]
fn the_heights_of_tracks_come_back_when_the_project_is_reopened() {
    let mut rig = Rig::with_tracks("height-reopen", &["a", "b"]);
    let default = rig.app.layout().track_h;
    rig.drag(rig.grip(1), rig.grip(1) + vec2(0.0, 36.0), NONE);
    rig.app.save();
    rig.wait(0.5);
    rig.wait(1.5);
    let store = rig.app.store().unwrap().clone();
    assert!(std::fs::read_to_string(store.view_file()).unwrap().contains("track_scales"));
    let reopened = Rig::open("height-reopened", vec![store.dir().to_path_buf()]);
    let heights: Vec<f32> = reopened.app.layout().rows.iter().map(|r| r.1).collect();
    assert_eq!(heights, [default, default + 36.0]);
}

#[test]
fn items_of_a_taller_track_are_hit_where_they_are_drawn() {
    let mut rig = Rig::with_tracks("height-hit", &["a", "b"]);
    let default = rig.app.layout().track_h;
    rig.drag(rig.grip(0), rig.grip(0) + vec2(0.0, 100.0), NONE);
    // The lower part of the taller row is the item, not the row below.
    let low = rig.at(2.0, 0, 0.9);
    assert!(low.y - rig.app.layout().lanes.top() > default + 50.0);
    rig.drag(low, low + vec2(30.0, 0.0), CMD);
    assert!(rig.items(0)[0].start > 0.0 && rig.items(1)[0].start == 0.0);
    assert_eq!(rig.selected(), 1);
    // The second track's item is where its row is drawn, further down.
    rig.wait(1.0);
    let second = rig.at(2.0, 1, 0.5);
    assert!(second.y - rig.app.layout().lanes.top() > default + 100.0);
    rig.drag(second, second + vec2(30.0, 0.0), CMD);
    assert!(rig.items(1)[0].start > 0.0);
    // A drag down from the taller row lands in the next one, whatever their heights.
    rig.wait(1.0);
    rig.key(Key::Escape, NONE);
    rig.drag(rig.at(2.0, 0, 0.9), rig.at(2.0, 1, 0.5), CMD);
    assert_eq!((rig.items(0).len(), rig.items(1).len()), (0, 2), "{:?}", rig.app.layout().rows);
}

#[test]
fn the_edge_grip_leaves_the_other_header_gestures_alone() {
    let mut rig = Rig::with_tracks("height-gestures", &["a", "b", "c"]);
    rig.drag(rig.grip(0), rig.grip(0) + vec2(0.0, 30.0), NONE);
    // A click above the edge selects as ever; a drag from there still reorders.
    rig.wait(1.0);
    rig.click(rig.header(1, 0.5), NONE);
    assert_eq!(rig.selected_tracks(), 1);
    let before = rig.track_names();
    rig.drag(rig.header(1, 0.5), rig.header(2, 0.9), NONE);
    assert_ne!(rig.track_names(), before);
    // The heights belong to the tracks, not to the places: the taller one is still first.
    assert!(rig.app.layout().rows[0].1 > rig.app.layout().track_h);
}

#[test]
fn a_value_in_a_lane_opens_selected_so_typing_replaces_it_and_an_arrow_keeps_it() {
    let mut rig = Rig::with_section("lane-selected");
    rig.double_click(rig.in_sections(10.0));
    rig.text("Verse");
    assert_eq!(rig.app.lane_text(), Some("Verse"));
    rig.key(Key::Escape, NONE);
    rig.wait(1.0);
    rig.double_click(rig.in_sections(10.0));
    rig.key(Key::ArrowRight, NONE);
    rig.text("!");
    assert_eq!(rig.app.lane_text(), Some("Section 1!"));
}

#[test]
fn a_palette_field_opened_on_a_current_value_has_it_selected_and_the_search_does_not() {
    let mut rig = Rig::open_with_files("palette-selected", vec![], None, Some("track_height = 100\n"));
    rig.key(Key::K, CMD);
    rig.text("track height");
    rig.text("s");
    assert_eq!(rig.app.palette_field(), Some(("track heights", 13)), "the search is typed into, not replaced");
    rig.key(Key::Backspace, NONE);
    // The setting is the third of what the search finds.
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::ArrowDown, NONE);
    assert_eq!(rig.app.palette().unwrap().get(2), Some(&"setting.track_height"));
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.palette_field(), Some(("100", 3)));
    rig.text("50");
    assert_eq!(rig.app.palette_field(), Some(("50", 2)), "typing replaces the value it opened with");
    rig.key(Key::Escape, NONE);
    rig.key(Key::Enter, NONE);
    rig.key(Key::ArrowLeft, NONE);
    rig.text("2");
    assert_eq!(rig.app.palette_field(), Some(("2100", 1)), "an arrow key keeps it");
}

// ---- the menu bar's model (A-10) ------------------------------------------------------

#[test]
fn every_action_and_command_is_in_exactly_one_menu() {
    let mut rig = Rig::new("menus-all");
    let menus = rig.app.menus();
    assert!(menus.iter().all(|menu| menu.title != "More"), "something is in no menu: {:?}", menus.last());
    let in_menus: Vec<&str> = menus
        .iter()
        .flat_map(|menu| &menu.items)
        .filter_map(|item| match item {
            moody_ui::MenuItem::Action { id, .. } => Some(*id),
            moody_ui::MenuItem::Separator => None,
        })
        .collect();
    let mut once = in_menus.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), in_menus.len(), "an id is in two menus");
    // What the palette lists, but for the settings, and the palette itself.
    rig.key(Key::K, CMD);
    let mut listed: Vec<&str> = rig.app.palette().unwrap().into_iter().filter(|id| !id.starts_with("setting.")).collect();
    listed.push("palette.open");
    // What works on one fx or send is reached from it, in the mixer, and not from a menu.
    assert!(moody_ui::IN_PLACE.iter().all(|id| listed.contains(id) && !once.contains(id)));
    listed.retain(|id| !moody_ui::IN_PLACE.contains(id));
    listed.sort_unstable();
    assert_eq!(once, listed);
    assert!(
        rig.app.session().actions().iter().all(|action| once.contains(&action.id) || moody_ui::IN_PLACE.contains(&action.id))
    );
    // No menu is empty, and a separator is never first, last or doubled.
    for menu in &menus {
        assert!(!menu.items.is_empty() && menu.items.first() != Some(&moody_ui::MenuItem::Separator), "{}", menu.title);
        assert!(menu.items.last() != Some(&moody_ui::MenuItem::Separator), "{}", menu.title);
        assert!(!menu.items.windows(2).any(|w| w[0] == w[1] && w[0] == moody_ui::MenuItem::Separator), "{}", menu.title);
    }
}

#[test]
fn a_menu_line_says_its_key_whether_it_applies_and_whether_it_asks_for_arguments() {
    let rig = Rig::new("menus-lines");
    let find = |id: &str| {
        rig.app.menus().into_iter().flat_map(|m| m.items).find_map(|item| match item {
            moody_ui::MenuItem::Action { id: found, title, shortcut, enabled } if found == id => Some((title, shortcut, enabled)),
            _ => None,
        })
    };
    let (title, shortcut, enabled) = find("edit.undo").unwrap();
    assert_eq!((title.as_str(), shortcut, enabled), ("Undo", rig.app.shortcut("edit.undo"), true));
    assert!(shortcut_of_undo_is_a_key(&rig));
    // Nothing is selected: deleting items has nothing to work on.
    assert!(!find("item.delete").unwrap().2);
    assert!(!find("edit.redo").unwrap().2);
    // An action with an argument that has no default asks for it.
    assert_eq!(find("tempo.set").unwrap().0, "Set tempo…");
    assert_eq!(find("project.save").unwrap().0, "Save");
    assert_ne!(find("item.duplicate").unwrap().0, find("item.duplicate_to").unwrap().0);
}

fn shortcut_of_undo_is_a_key(rig: &Rig) -> bool {
    rig.app.shortcut("edit.undo").is_some_and(|key| !key.is_empty())
}

#[test]
fn choosing_a_menu_line_does_what_its_key_does() {
    let mut keyed = Rig::new("menus-run-key");
    let mut menued = Rig::new("menus-run-menu");
    for rig in [&mut keyed, &mut menued] {
        rig.click(rig.at(2.0, 0, 0.6), NONE);
        assert_eq!(rig.selected(), 1);
    }
    keyed.key(Key::Backspace, NONE);
    menued.app.run_menu("item.delete");
    menued.frame(vec![], NONE);
    assert_eq!((keyed.items(0).len(), keyed.items(1).len()), (menued.items(0).len(), menued.items(1).len()));
    assert_eq!(menued.items(0).len(), 0);
    assert_eq!(keyed.undo_title(), menued.undo_title());
    assert_eq!(menued.undo_title(), Some("Delete items".into()));
    // The line that needs arguments opens the palette on them, as the palette does.
    menued.app.run_menu("tempo.set");
    menued.frame(vec![], NONE);
    assert!(menued.app.palette().is_some());
    assert_eq!(menued.app.palette_rows().len(), 3, "the fields of Set tempo");
}

// ---- context menus (A-11) -------------------------------------------------------------

#[test]
fn a_right_click_on_an_unselected_item_selects_it_and_opens_the_item_menu() {
    let mut rig = Rig::new("context-item");
    assert!(rig.app.context_menu().is_none());
    rig.right_click(rig.at(2.0, 1, 0.6), NONE);
    assert_eq!(rig.selected_items(), [rig.items(1)[0].id].into());
    let ids = rig.menu_ids();
    assert!(ids.contains(&"item.delete") && ids.contains(&"item.split_at_cursor"), "{ids:?}");
    assert!(!ids.contains(&"track.rename"));
    // Titles on the left, keys on the right, and "…" where an argument is wanted.
    let menu = rig.app.context_menu_rect().unwrap();
    let texts = rig.texts_in(menu);
    assert!(texts.contains(&"Delete items".to_string()) && texts.contains(&"Set fade in…".to_string()), "{texts:?}");
    assert_eq!(rig.undo_title(), Some("Import audio".into()), "opening a menu is no edit");
}

#[test]
fn a_right_click_on_one_of_two_selected_items_keeps_both() {
    let mut rig = Rig::new("context-keep");
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    rig.wait(1.0);
    rig.click(rig.at(2.0, 1, 0.6), SHIFT);
    assert_eq!(rig.selected(), 2);
    rig.right_click(rig.at(2.0, 1, 0.6), NONE);
    assert_eq!(rig.selected(), 2);
    assert!(rig.app.context_menu().is_some());
}

#[test]
fn choosing_delete_in_the_item_menu_deletes_as_one_undo_step_and_closes_the_menu() {
    let mut rig = Rig::new("context-delete");
    rig.right_click(rig.at(2.0, 1, 0.6), NONE);
    rig.wait(1.0);
    rig.choose("Delete items");
    assert!(rig.app.context_menu().is_none());
    assert_eq!((rig.items(0).len(), rig.items(1).len()), (1, 0));
    assert_eq!(rig.undo_title(), Some("Delete items".into()));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.items(1).len(), 1);
    assert_eq!(rig.undo_title(), Some("Import audio".into()), "one step");
}

#[test]
fn escape_and_a_click_outside_close_the_menu_and_nothing_underneath_reacts() {
    let mut rig = Rig::new("context-close");
    rig.right_click(rig.at(2.0, 1, 0.6), NONE);
    let (revision, selected) = (rig.app.session().revision(), rig.selected_items());
    // Keys do not run their actions while it is open.
    rig.key(Key::Space, NONE);
    assert!(!rig.app.playing() && rig.app.context_menu().is_some());
    rig.key(Key::Escape, NONE);
    assert!(rig.app.context_menu().is_none());
    assert_eq!((rig.app.session().revision(), rig.selected_items()), (revision, selected.clone()));

    // A click outside closes it, and does not also select what is under it.
    rig.wait(1.0);
    rig.right_click(rig.at(2.0, 1, 0.6), NONE);
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    assert!(rig.app.context_menu().is_none());
    assert_eq!(rig.selected_items(), selected, "the click only closed the menu");
    // The next click is an ordinary one again.
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    assert_eq!(rig.selected_items(), [rig.items(0)[0].id].into());
}

#[test]
fn a_greyed_line_does_nothing_and_leaves_the_menu_open() {
    let mut rig = Rig::new("context-disabled");
    // Away from the empty space's playhead, nothing is selected: select-none has nothing
    // to do, and with no range the range cannot be cleared.
    rig.right_click(rig.at(8.0, 0, 0.6), NONE);
    let lines = rig.app.context_menu().unwrap();
    let off = lines.iter().find_map(|line| match line {
        moody_ui::MenuItem::Action { id: "range.clear", title, enabled: false, .. } => Some(title.clone()),
        _ => None,
    });
    let title = off.expect("Clear time range is greyed out without a range");
    let revision = rig.app.session().revision();
    rig.wait(1.0);
    rig.choose(&title);
    assert!(rig.app.context_menu().is_some(), "a greyed line keeps the menu open");
    assert_eq!(rig.app.session().revision(), revision);
    assert!(rig.app.message().is_empty());
}

#[test]
fn every_kind_of_thing_has_a_menu_of_its_own() {
    // A track header.
    let mut rig = Rig::new("context-kinds");
    rig.right_click(rig.header(1, 0.5), NONE);
    assert_eq!(rig.selected_track_ids(), [rig.track_ids()[1]]);
    let header = rig.menu_ids();
    assert!(header.contains(&"track.rename") && header.contains(&"track.delete") && !header.contains(&"item.delete"));
    rig.key(Key::Escape, NONE);

    // The ruler puts the playhead there, and leaves the range alone.
    rig.wait(1.0);
    let ruler = pos2(rig.at(3.0, 0, 0.0).x, rig.app.layout().ruler.center().y);
    rig.right_click(ruler, CMD);
    assert!((rig.cursor() - 3.0).abs() < 1e-3, "{}", rig.cursor());
    assert_eq!(range(&rig), None);
    let ids = rig.menu_ids();
    assert!(ids.contains(&"range.toggle") && ids.contains(&"marker.add") && !ids.contains(&"track.rename"));
    rig.key(Key::Escape, NONE);

    // The empty part of a lane: the playhead goes there and the selection ends.
    rig.wait(1.0);
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    rig.wait(1.0);
    rig.right_click(rig.at(6.0, 0, 0.6), CMD);
    assert!((rig.cursor() - 6.0).abs() < 1e-3, "{}", rig.cursor());
    assert_eq!(rig.selected(), 0);
    let ids = rig.menu_ids();
    assert!(ids.contains(&"select.all_items") && ids.contains(&"track.add") && !ids.contains(&"item.delete"));
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.undo_title(), Some("Import audio".into()));
}

#[test]
fn a_right_click_on_a_comp_selects_the_comp_and_opens_its_menu() {
    let mut rig = Rig::new("context-comp");
    rig.record(0, 1.0, 3.0);
    let comp = rig.tracks()[0].comps[0].id;
    rig.right_click(rig.at(2.0, 0, 0.6), NONE);
    assert_eq!((rig.comps(), rig.selected()), ([comp].into(), 0));
    let ids = rig.menu_ids();
    assert!(ids.contains(&"comp.flatten") && ids.contains(&"comp.set_gain"), "{ids:?}");
    // The comp is known to its lines: only the level is asked for.
    let titles = rig.texts_in(rig.app.context_menu_rect().unwrap());
    assert!(titles.contains(&"Set comp level…".to_string()));
    rig.key(Key::Escape, NONE);

    // A take lane's header and an item in a lane row have their own.
    rig.key(Key::T, NONE);
    rig.wait(1.0);
    rig.right_click(rig.on_lane(2.0, 1, 0.5) + vec2(0.0, 0.0), NONE);
    assert_eq!(rig.menu_ids()[..2], ["item.split_at_cursor", "item.toggle_mute"]);
    rig.key(Key::Escape, NONE);
    let l = rig.app.layout();
    let header = pos2(l.lanes.left() - 100.0, l.lanes.top() + l.track_h + 1.5 * l.sub_h);
    rig.wait(1.0);
    rig.right_click(header, NONE);
    let ids = rig.menu_ids();
    assert!(ids.contains(&"take.audition") && ids.contains(&"take.remove"), "{ids:?}");
    // Choosing "Remove take" runs at once: the lane is known.
    let before = rig.tracks()[0].lanes.len();
    rig.wait(1.0);
    rig.choose("Remove take");
    assert_eq!(rig.tracks()[0].lanes.len(), before - 1);
    assert!(rig.app.palette().is_none());
}

#[test]
fn a_right_click_on_a_section_picks_it_and_its_lines_know_which() {
    let mut rig = Rig::with_section("context-section");
    let id = rig.sections()[0].id;
    rig.right_click(rig.in_sections(5.0), NONE);
    let ids = rig.menu_ids();
    assert!(ids.contains(&"section.remove") && ids.contains(&"section.rename"), "{ids:?}");
    let texts = rig.texts_in(rig.app.context_menu_rect().unwrap());
    assert!(texts.contains(&"Remove section".to_string()) && texts.contains(&"Rename section…".to_string()), "{texts:?}");
    rig.wait(1.0);
    rig.choose("Remove section");
    assert!(rig.sections().iter().all(|s| s.id != id));
    // The empty Sections lane and the Tempo lane have theirs.
    rig.wait(1.0);
    rig.right_click(rig.in_sections(9.0), NONE);
    assert!(rig.menu_ids().contains(&"section.add"));
    rig.key(Key::Escape, NONE);
    rig.wait(1.0);
    rig.right_click(rig.in_tempo(300.0), NONE);
    assert!(rig.menu_ids().contains(&"tempo.set"));
}

#[test]
fn a_right_click_on_a_tempo_point_names_its_bar() {
    let mut rig = Rig::with_tempo_point("context-tempo");
    rig.right_click(rig.in_tempo(4.0 * 60.0 + 8.0), NONE);
    let ids = rig.menu_ids();
    assert!(ids.contains(&"tempo.remove_point"), "{ids:?}");
    rig.wait(1.0);
    rig.choose("Remove tempo change");
    assert_eq!(rig.points(), [(1, 120.0, false)]);
}

#[test]
fn a_ctrl_click_opens_the_menu_when_let_go_and_a_ctrl_drag_still_slips() {
    let mut rig = Rig::new("context-ctrl");
    let at = rig.at(2.0, 1, 0.6);
    let revision = rig.app.session().revision();
    rig.press(at, CTRL);
    assert!(rig.app.context_menu().is_none(), "not before the button is let go");
    rig.release(at, CTRL);
    assert!(rig.app.context_menu().is_some());
    assert_eq!(rig.selected_items(), [rig.items(1)[0].id].into());
    assert_eq!(rig.app.session().revision(), revision, "no edit, no preview");
    assert!(!rig.app.session().previewing());
    assert_eq!(rig.undo_title(), Some("Import audio".into()));
    rig.key(Key::Escape, NONE);

    // A ⌃-click on a header opens its menu and keeps the selection of headers.
    rig.wait(1.0);
    rig.click(rig.header(0, 0.5), SHIFT);
    rig.wait(1.0);
    rig.click(rig.header(1, 0.5), SHIFT);
    assert_eq!(rig.selected_tracks(), 2);
    rig.wait(1.0);
    rig.click(rig.header(1, 0.5), CTRL);
    assert_eq!(rig.selected_tracks(), 2);
    assert!(rig.menu_ids().contains(&"track.rename"));
    rig.key(Key::Escape, NONE);

    // Dragging with ⌃ slips the content, as before, and opens no menu. The item is cut
    // short first, so that there is audio to slip.
    let id = rig.items(1)[0].id;
    let session = rig.app.session_mut();
    session.view_mut().selection.items = [id].into();
    session.run("item.trim_by", serde_json::json!({ "end": -1.0 })).unwrap();
    rig.wait(1.0);
    let before = rig.items(1)[0].clone();
    rig.drag(at, at - vec2(60.0, 0.0), CTRL);
    assert!(rig.app.context_menu().is_none());
    let after = rig.items(1)[0].clone();
    assert_eq!((after.start, after.len), (before.start, before.len));
    assert!(after.offset() != before.offset(), "the content slipped");
    assert_eq!(rig.undo_title(), Some("Slip item contents".into()));
}

#[test]
fn a_menu_near_the_bottom_right_corner_stays_inside_the_window() {
    let mut rig = Rig::new("context-corner");
    // Empty space in the lanes, at the very corner of the window.
    let corner = rig.app.layout().lanes.max - vec2(4.0, 4.0);
    rig.right_click(corner, NONE);
    let menu = rig.app.context_menu_rect().expect("a menu opens in the corner");
    let window = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(1440.0, 900.0));
    assert!(window.contains_rect(menu), "{menu:?}");
    assert!(menu.right() <= corner.x + 0.5 && menu.bottom() <= corner.y + 0.5, "it hangs up and to the left");
    let texts = rig.texts_in(menu);
    assert!(!texts.is_empty());
    for (rect, text) in rig.texts().into_iter().filter(|(r, _)| menu.intersects(*r)) {
        assert!(menu.contains_rect(rect.shrink(0.5)), "{text:?} sticks out of the menu: {rect:?}");
    }
    // And near the top left it hangs down and to the right of the pointer.
    rig.key(Key::Escape, NONE);
    rig.wait(1.0);
    let at = rig.header(0, 0.5);
    rig.right_click(at, NONE);
    let menu = rig.app.context_menu_rect().unwrap();
    assert!(menu.left() >= at.x - 0.5 && menu.top() >= at.y - 0.5 && window.contains_rect(menu));
}

#[test]
fn the_arrow_keys_and_return_work_the_menu() {
    let mut rig = Rig::new("context-keys");
    rig.right_click(rig.at(2.0, 1, 0.6), NONE);
    // Up from nothing reaches the last line, Delete items; Down and Up move between lines.
    rig.key(Key::ArrowUp, NONE);
    rig.key(Key::ArrowUp, NONE);
    rig.key(Key::ArrowDown, NONE);
    assert!(rig.app.context_menu().is_some());
    rig.key(Key::Enter, NONE);
    assert!(rig.app.context_menu().is_none());
    assert_eq!(rig.items(1).len(), 0);
    assert_eq!(rig.undo_title(), Some("Delete items".into()));
}

/// A signature of 3/4 at bar 3 and a tempo of 60 at bar 5, so that both lanes have something.
/// At 60 points a second, bar 3 begins at 240 points and bar 5 at 420.
fn with_signature_and_tempo(test: &str) -> Rig {
    let mut rig = Rig::new(test);
    let signature = serde_json::json!({ "beats_per_bar": 3, "beat_unit": 4, "at_bar": 3 });
    rig.app.session_mut().run("tempo.set_signature", signature).unwrap();
    rig.app.session_mut().run("tempo.set", serde_json::json!({ "bpm": 60.0, "at_bar": 5 })).unwrap();
    rig.wait(1.0);
    rig
}

#[test]
fn the_three_global_lanes_sit_under_the_ruler_in_order_and_the_tracks_start_below_them() {
    let rig = Rig::new("lanes-order");
    let l = rig.app.layout();
    assert_eq!((l.ruler.bottom(), l.sections.bottom()), (l.sections.top(), l.signatures.top()));
    assert_eq!((l.signatures.bottom(), l.tempo.bottom()), (l.tempo.top(), l.lanes.top()));
    assert_eq!((l.sections.height(), l.signatures.height(), l.tempo.height()), (20.0, 20.0, 44.0));
    for name in ["Sections", "Signature", "Tempo"] {
        let found = rig.texts().into_iter().find(|(r, text)| text == name && r.right() < l.lanes.left());
        assert!(found.is_some(), "no {name:?} in the header column");
    }
}

#[test]
fn a_signature_is_picked_dragged_and_typed_in_its_own_lane_and_the_tempo_lane_at_the_same_time_does_not_touch_it() {
    let mut rig = with_signature_and_tempo("signature-lane");
    let bars = |rig: &Rig| rig.tempo().signatures().iter().map(|s| (s.bar + 1, s.beats_per_bar, s.beat_unit)).collect::<Vec<_>>();
    assert_eq!(bars(&rig), [(1, 4, 4), (3, 3, 4)]);
    // A click, a drag and a double click in the Tempo lane at bar 3 leave the signature alone.
    let revision = rig.app.session().revision();
    rig.click(rig.in_tempo_at(250.0, 0.9), NONE);
    rig.key(Key::Backspace, NONE);
    rig.wait(1.0);
    rig.drag(rig.in_tempo_at(250.0, 0.9), rig.in_tempo_at(400.0, 0.9), NONE);
    rig.wait(1.0);
    rig.double_click(rig.in_tempo_at(250.0, 0.9));
    assert_eq!(rig.app.lane_text(), None, "no signature is typed in the Tempo lane");
    assert_eq!((bars(&rig), rig.tempo().points().len()), (vec![(1, 4, 4), (3, 3, 4)], 3));
    rig.key(Key::Z, CMD);
    assert!(rig.app.session().revision() >= revision);
    // In its own lane a click picks it, and Backspace removes it.
    rig.wait(1.0);
    rig.click(rig.in_signatures(250.0), NONE);
    rig.key(Key::Backspace, NONE);
    assert_eq!(bars(&rig), [(1, 4, 4)]);
    rig.key(Key::Z, CMD);
    assert_eq!(bars(&rig), [(1, 4, 4), (3, 3, 4)]);
    // A drag carries it to another bar.
    rig.wait(1.0);
    rig.drag(rig.in_signatures(250.0), rig.in_signatures(250.0 + 240.0), NONE);
    assert_eq!(bars(&rig), [(1, 4, 4), (5, 3, 4)]);
    rig.key(Key::Z, CMD);
    // A double click types its value.
    rig.wait(1.0);
    rig.double_click(rig.in_signatures(250.0));
    assert_eq!(rig.app.lane_text(), Some("3/4"));
    rig.key(Key::Backspace, CMD);
    rig.text("6/8");
    rig.key(Key::Enter, NONE);
    assert_eq!(bars(&rig), [(1, 4, 4), (3, 6, 8)]);
    // And on nothing it adds one, at the bar under the pointer (bar 2, from 120 to 240).
    rig.wait(1.0);
    rig.double_click(rig.in_signatures(190.0));
    assert_eq!(rig.app.lane_text(), Some("4/4"));
    rig.key(Key::Backspace, CMD);
    rig.text("7/8");
    rig.key(Key::Enter, NONE);
    assert_eq!(bars(&rig), [(1, 4, 4), (2, 7, 8), (3, 6, 8)]);
}

#[test]
fn a_tempo_point_is_dragged_sideways_and_up_and_down_in_the_tempo_lane_and_half_a_bpm_a_point_at_any_height() {
    let mut rig = with_signature_and_tempo("tempo-lane-drag");
    assert_eq!(rig.points(), [(1, 120.0, false), (5, 60.0, false)]);
    // Sideways to bar 6 (without the point the bars are 90 points wide from bar 5 at 420), and 10 points up.
    let from = rig.in_tempo(420.0 + 4.0);
    rig.drag(from, from + vec2(120.0, -10.0), NONE);
    assert_eq!(rig.points(), [(1, 120.0, false), (6, 65.0, false)]);
    assert_eq!(rig.app.session().undo_title(), Some("Move tempo change"));
    rig.key(Key::Z, CMD);
    // A taller lane changes nothing about that.
    rig.wait(1.0);
    rig.drag(rig.tempo_grip(), rig.tempo_grip() + vec2(0.0, 100.0), NONE);
    rig.wait(1.0);
    let from = rig.in_tempo(420.0 + 4.0);
    rig.drag(from, from + vec2(0.0, 20.0), NONE);
    assert_eq!(rig.points(), [(1, 120.0, false), (5, 50.0, false)]);
}

#[test]
fn dragging_the_lower_edge_of_the_tempo_header_makes_the_lane_taller_and_the_tracks_follow() {
    let mut rig = Rig::with_tracks("tempo-height", &["a", "b"]);
    let before = rig.app.layout();
    rig.drag(rig.tempo_grip(), rig.tempo_grip() + vec2(0.0, 60.0), NONE);
    let after = rig.app.layout();
    assert_eq!(after.tempo.height(), before.tempo.height() + 60.0);
    assert_eq!(after.lanes.top(), before.lanes.top() + 60.0, "the track lanes move down by the same amount");
    assert_eq!(
        (after.ruler.top(), after.sections.top(), after.signatures.top()),
        (before.ruler.top(), before.sections.top(), before.signatures.top())
    );
    assert_eq!(after.signatures.height(), 20.0);
    assert_eq!(rig.app.session().undo_title(), Some("Import audio"), "a view, not an undo step");
    // Items are hit where they are drawn.
    rig.wait(1.0);
    let at = rig.at(2.0, 1, 0.5);
    assert!(at.y > after.lanes.top());
    rig.drag(at, at + vec2(30.0, 0.0), CMD);
    assert!(rig.items(1)[0].start > 0.0 && rig.items(0)[0].start == 0.0);
    // The playhead and the grid run through the lanes: the ruler and the tracks are as far apart as the lanes are tall.
    assert_eq!(after.tempo.bottom(), after.lanes.top());

    // The most and the least.
    rig.wait(1.0);
    rig.drag(rig.tempo_grip(), rig.tempo_grip() + vec2(0.0, 600.0), NONE);
    assert_eq!(rig.app.layout().tempo.height(), 240.0);
    rig.wait(1.0);
    rig.drag(rig.tempo_grip(), rig.tempo_grip() - vec2(0.0, 600.0), NONE);
    assert_eq!(rig.app.layout().tempo.height(), 20.0);
}

#[test]
fn escape_in_a_tempo_height_drag_and_a_double_click_put_the_height_back_and_only_the_header_has_the_grip() {
    let mut rig = Rig::new("tempo-height-reset");
    let default = rig.app.layout().tempo.height();
    let from = rig.tempo_grip();
    rig.press(from, NONE);
    rig.move_to(from + vec2(0.0, 50.0), NONE);
    assert_eq!(rig.app.layout().tempo.height(), default + 50.0);
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.app.layout().tempo.height(), default);
    rig.release(from, NONE);
    assert_eq!(rig.app.layout().tempo.height(), default);

    rig.wait(1.0);
    rig.drag(from, from + vec2(0.0, 50.0), NONE);
    assert_eq!(rig.app.layout().tempo.height(), default + 50.0);
    rig.wait(1.0);
    rig.double_click(rig.tempo_grip());
    assert_eq!(rig.app.layout().tempo.height(), default);

    // Along the lane itself the foot belongs to the points: a drag there does not resize.
    rig.wait(1.0);
    let l = rig.app.layout();
    let foot = pos2(l.lanes.left() + 600.0, l.tempo.bottom() - 2.0);
    rig.drag(foot, foot + vec2(0.0, 50.0), NONE);
    assert_eq!(rig.app.layout().tempo.height(), default);
}

#[test]
fn the_height_of_the_tempo_lane_comes_back_when_the_project_is_reopened() {
    let mut rig = Rig::with_tracks("tempo-height-reopen", &["a"]);
    rig.drag(rig.tempo_grip(), rig.tempo_grip() + vec2(0.0, 36.0), NONE);
    let tall = rig.app.layout().tempo.height();
    rig.app.save();
    rig.wait(0.5);
    rig.wait(1.5);
    let store = rig.app.store().unwrap().clone();
    assert!(std::fs::read_to_string(store.view_file()).unwrap().contains("tempo_h"));
    let reopened = Rig::open("tempo-height-reopened", vec![store.dir().to_path_buf()]);
    assert_eq!(reopened.app.layout().tempo.height(), tall);
}

#[test]
fn a_right_click_on_the_empty_signature_lane_and_on_the_empty_tempo_lane_give_their_own_menus() {
    let mut rig = Rig::new("context-lanes");
    rig.right_click(rig.in_signatures(300.0), NONE);
    let ids = rig.menu_ids();
    assert!(ids.contains(&"tempo.set_signature") && !ids.contains(&"tempo.set"), "{ids:?}");
    rig.key(Key::Escape, NONE);
    rig.wait(1.0);
    rig.right_click(rig.in_tempo_at(300.0, 0.8), NONE);
    let ids = rig.menu_ids();
    assert!(ids.contains(&"tempo.set") && !ids.contains(&"tempo.set_signature"), "{ids:?}");
    rig.key(Key::Escape, NONE);
}

fn within(got: f32, want: f32, by: f32) -> bool {
    (got - want).abs() <= by
}

#[test]
fn a_playing_track_shows_its_output_level_and_a_muted_one_none() {
    let paths = vec![flat("meter-loud.wav", 0.25), flat("meter-muted.wav", 0.5)];
    let mut rig = Rig::simulated("meter-play", paths);
    rig.on_track(1, "track.toggle_mute", serde_json::json!({}));
    assert!(!rig.meter(0).lit(), "nothing is shown before anything plays");
    rig.key(Key::Space, NONE);
    rig.wait(0.5);
    rig.wait(0.5);
    let loud = rig.meter(0);
    assert!(!loud.input && loud.channels == 2, "{loud:?}");
    assert!(loud.db.iter().all(|db| within(*db, -12.0, 1.0)), "{loud:?}");
    assert!(within(loud.hold[0], -12.0, 1.0), "{loud:?}");
    assert!(!rig.meter(1).lit(), "{:?}", rig.meter(1));
    assert!(rig.app.meters_lit());

    rig.key(Key::Space, NONE);
    rig.wait(0.1);
    assert!(rig.meter(0).db[0] > -20.0, "the bar falls, it does not drop: {:?}", rig.meter(0));
    // Frames come a few at a time in a second, as in the window.
    for _ in 0..8 {
        rig.wait(0.25);
    }
    assert!(rig.meter(0).db[0] < -45.0, "{:?}", rig.meter(0));
    for _ in 0..8 {
        rig.wait(0.25);
    }
    assert!(!rig.meter(0).lit(), "{:?}", rig.meter(0));
    assert!(!rig.app.meters_lit(), "a quiet window has nothing to redraw for");
}

#[test]
fn an_armed_track_shows_the_level_of_its_input_channel() {
    let mut rig = Rig::simulated("meter-input", vec![flat("meter-input.wav", 0.1), flat("meter-input2.wav", 0.1)]);
    rig.arm(0, 1);
    rig.arm(1, 2);
    // Input is open while a track is armed; the plucks come every half second.
    for _ in 0..4 {
        rig.wait(0.25);
    }
    let (one, two) = (rig.meter(0), rig.meter(1));
    assert!(one.input && two.input && one.channels == 1, "{one:?} {two:?}");
    assert!(within(one.hold[0], -6.0, 1.0), "{one:?}");
    assert!(within(two.hold[0], -18.0, 1.0), "{two:?}");
}

#[test]
fn a_sample_at_full_scale_lights_the_clip_mark_for_two_seconds() {
    let mut rig = Rig::simulated("meter-clip", vec![flat("meter-clip.wav", 1.0)]);
    assert!(!rig.meter(0).clip);
    rig.key(Key::Space, NONE);
    rig.wait(0.5);
    assert!(rig.meter(0).clip, "{:?}", rig.meter(0));
    rig.key(Key::Space, NONE);
    rig.wait(1.0);
    assert!(rig.meter(0).clip, "still lit a second on");
    rig.wait(1.5);
    assert!(!rig.meter(0).clip, "gone after two seconds");
}

#[test]
fn the_waveform_of_a_recording_grows_and_gives_way_to_the_item() {
    let drive = Some(moody_engine::Drive::Stepped);
    let paths = vec![flat("meter-rec.wav", 0.1)];
    let mut rig = Rig::open_on("meter-record", paths, None, Some("pre_roll_bars = 0\npost_roll = 0\n"), drive);
    rig.arm(0, 1);
    let track = rig.tracks()[0].id;
    rig.app.session_mut().view_mut().cursor = 2.0;
    rig.frame(vec![], NONE);
    rig.key(Key::R, NONE);
    assert!(rig.app.recording());
    rig.wait(1.0);
    let first = rig.app.live_bins(track);
    assert!((900..=1100).contains(&first), "{first} bins after a second");
    rig.wait(1.0);
    let second = rig.app.live_bins(track);
    assert!(second > first + 900, "{first} then {second}");
    let (from, until) = rig.app.recording_span(track).expect("the recording area");
    assert!(from >= 2.0 - 1e-6 && until > from + 1.5, "{from} {until}");
    assert!(rig.app.live_start(track).is_some_and(|start| (start - 2.0).abs() < 0.05), "{:?}", rig.app.live_start(track));

    rig.key(Key::R, NONE);
    rig.wait(4.0);
    let deadline = Instant::now() + std::time::Duration::from_secs(10);
    while rig.app.loading() > 0 && Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.frame(vec![], NONE);
    }
    rig.frame(vec![], NONE);
    assert!(!rig.app.recording());
    assert!(rig.items(0).len() >= 2, "the recording is an item: {:?}", rig.items(0));
    assert_eq!(rig.app.live_bins(track), 0, "the live bins are gone");
}

#[test]
fn meters_leave_a_quiet_window_to_sleep() {
    let mut rig = Rig::simulated("meter-quiet", vec![flat("meter-quiet.wav", 0.25)]);
    for _ in 0..4 {
        rig.wait(0.25);
    }
    assert!(!rig.app.meters_lit());
    assert!(!rig.meter(0).lit());
}

// ---- a lost device (E-7) ---------------------------------------------------------------

const WAITING: &str = "no audio output — waiting for a device";
const NO_INPUT: &str = "no audio input — waiting for it";

/// Lets the loader finish what a recording left it.
fn settle(rig: &mut Rig) {
    let deadline = Instant::now() + std::time::Duration::from_secs(10);
    while rig.app.loading() > 0 && Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.frame(vec![], NONE);
    }
    rig.frame(vec![], NONE);
}

#[test]
fn unplugging_the_device_while_playing_pauses_where_the_audio_stopped_and_waits_for_it() {
    let mut rig = Rig::simulated("lost-play", vec![flat("lost-play.wav", 0.25)]);
    assert!(!rig.shows(WAITING));
    rig.key(Key::Space, NONE);
    rig.wait(0.5);
    rig.wait(0.5);
    rig.app.run_menu("sim.unplug");
    rig.wait(0.1);
    assert!(!rig.app.playing(), "the transport is paused");
    assert_eq!(rig.cursor(), 1.0, "the playhead stops where the audio did");
    assert!(rig.app.message().starts_with("the audio output went away; paused at"), "{}", rig.app.message());
    for _ in 0..8 {
        rig.wait(0.25);
    }
    assert!(rig.shows(WAITING), "{:?}", rig.texts());
    assert_eq!(rig.cursor(), 1.0);
    // The project stays open and editable.
    rig.on_track(0, "track.rename", serde_json::json!({ "name": "still here" }));
    assert_eq!(rig.track_names()[0], "still here");
    assert!(rig.meter(0).db[0] < -45.0, "the meters fall, as when stopped: {:?}", rig.meter(0));
    // Space does not start what cannot be heard.
    rig.key(Key::Space, NONE);
    assert!(!rig.app.playing());
    assert_eq!(rig.app.message(), WAITING);

    rig.app.run_menu("sim.plug");
    rig.wait(0.1);
    assert!(rig.app.message().starts_with("output: Simulated"), "{}", rig.app.message());
    rig.wait(0.5);
    assert!(!rig.shows(WAITING));
    assert!(!rig.app.playing(), "a device that is back does not start playing by itself");
    assert_eq!(rig.cursor(), 1.0);
    rig.key(Key::Space, NONE);
    assert!(rig.app.playing());
    rig.wait(0.5);
    assert!((rig.cursor() - 1.5).abs() < 0.06, "it plays on from there: {}", rig.cursor());
}

#[test]
fn unplugging_the_device_while_recording_keeps_the_take_where_it_was_played() {
    let drive = Some(moody_engine::Drive::Stepped);
    let paths = vec![flat("lost-rec.wav", 0.1)];
    let mut rig = Rig::open_on("lost-record", paths, None, Some("pre_roll_bars = 0\npost_roll = 0\n"), drive);
    rig.arm(0, 1);
    let track = rig.tracks()[0].id;
    rig.app.session_mut().view_mut().cursor = 5.0;
    rig.frame(vec![], NONE);
    rig.key(Key::R, NONE);
    rig.wait(0.5);
    rig.wait(0.5);
    assert!(rig.app.live_bins(track) > 900);
    rig.app.run_menu("sim.unplug");
    rig.wait(0.1);
    assert!(!rig.app.recording() && !rig.app.playing());
    assert!(rig.app.message().contains("the recording so far was kept"), "{}", rig.app.message());
    assert_eq!(rig.cursor(), 6.0);
    settle(&mut rig);
    let items = rig.items(0);
    assert_eq!(items.len(), 2, "{items:?}");
    let take = &items[1];
    assert!((take.start - 5.0).abs() < 1e-6, "{take:?}");
    // What came in, up to the input latency short of where the audio stopped.
    assert!(take.len > 0.98 && take.len <= 1.0, "{take:?}");
    assert_eq!(rig.app.live_bins(track), 0, "no live waveform is left behind");
    assert!(rig.tracks()[0].props.armed, "the track stays armed");
    assert!(rig.shows(WAITING) && rig.shows(NO_INPUT), "{:?}", rig.texts());

    rig.app.run_menu("sim.plug");
    rig.wait(0.1);
    rig.wait(0.1);
    assert!(!rig.shows(WAITING) && !rig.shows(NO_INPUT), "{:?}", rig.texts());
    assert!(!rig.app.playing() && !rig.app.recording());
}

#[test]
fn losing_the_input_while_recording_keeps_the_take_and_pauses_playback() {
    let drive = Some(moody_engine::Drive::Stepped);
    let paths = vec![flat("lost-input-rec.wav", 0.1)];
    let mut rig = Rig::open_on("lost-input-record", paths, None, Some("pre_roll_bars = 0\npost_roll = 0\n"), drive);
    rig.arm(0, 1);
    rig.app.session_mut().view_mut().cursor = 5.0;
    rig.frame(vec![], NONE);
    rig.key(Key::R, NONE);
    rig.wait(0.5);
    rig.app.run_menu("sim.unplug_input");
    rig.wait(0.1);
    assert!(!rig.app.recording() && !rig.app.playing(), "the performer has lost their input: everything stops");
    assert!(rig.app.message().starts_with("the audio input went away; the recording so far was kept"), "{}", rig.app.message());
    settle(&mut rig);
    assert_eq!(rig.items(0).len(), 2);
    assert!(rig.shows(NO_INPUT) && !rig.shows(WAITING));
}

#[test]
fn a_lost_input_leaves_armed_tracks_armed_and_is_opened_again_once_it_is_back() {
    let mut rig = Rig::simulated("lost-input", vec![flat("lost-input.wav", 0.1)]);
    rig.arm(0, 1);
    for _ in 0..4 {
        rig.wait(0.25);
    }
    assert!(within(rig.meter(0).hold[0], -6.0, 1.0), "{:?}", rig.meter(0));
    rig.app.run_menu("sim.unplug_input");
    rig.wait(0.1);
    assert_eq!(rig.app.message(), "the audio input went away");
    for _ in 0..12 {
        rig.wait(0.25);
    }
    assert!(rig.tracks()[0].props.armed);
    assert!(rig.shows(NO_INPUT) && !rig.shows(WAITING), "{:?}", rig.texts());
    assert!(rig.meter(0).db[0] <= -59.0, "the meter falls to nothing: {:?}", rig.meter(0));

    rig.app.run_menu("sim.plug");
    rig.wait(0.1);
    assert!(rig.app.message().starts_with("input: Simulated"), "{}", rig.app.message());
    for _ in 0..4 {
        rig.wait(0.25);
    }
    assert!(!rig.shows(NO_INPUT));
    assert!(within(rig.meter(0).hold[0], -6.0, 1.0), "{:?}", rig.meter(0));
}

#[test]
fn the_simulated_device_has_commands_to_unplug_it_only_when_it_is_simulated() {
    let mut rig = Rig::simulated("sim-commands", vec![flat("sim-commands.wav", 0.1)]);
    let menus = rig.app.menus();
    let transport = menus.iter().find(|m| m.title == "Transport").unwrap();
    let ids: Vec<&str> = transport
        .items
        .iter()
        .filter_map(|i| match i {
            moody_ui::MenuItem::Action { id, .. } => Some(*id),
            moody_ui::MenuItem::Separator => None,
        })
        .collect();
    assert!(ids.ends_with(&["sim.unplug", "sim.unplug_input", "sim.plug"]), "{ids:?}");
    assert!(menus.iter().all(|m| m.title != "More"));
    rig.key(Key::K, CMD);
    assert!(rig.app.palette().unwrap().contains(&"sim.unplug"));
    rig.key(Key::Escape, NONE);

    let plain = Rig::new("sim-commands-plain");
    let everything: Vec<String> = plain.app.menus().iter().flat_map(|m| &m.items).map(|i| format!("{i:?}")).collect();
    assert!(everything.iter().all(|i| !i.contains("sim.")));
}

// ---- input monitoring (R-8) -------------------------------------------------------------

/// The loudest sample of interleaved stereo, and whether any stretch of it is silent.
fn loudest(heard: &[f32]) -> f32 {
    heard.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

fn monitored(test: &str, settings: &str) -> Rig {
    let drive = Some(moody_engine::Drive::Stepped);
    let mut rig = Rig::open_on(test, vec![flat(&format!("{test}.wav"), 0.1)], None, Some(settings), drive);
    rig.arm(0, 1);
    rig.wait(0.1);
    rig
}

#[test]
fn monitoring_is_off_by_default() {
    let mut rig = monitored("monitor-off", "");
    assert_eq!(rig.app.setting("monitoring").as_deref(), Some("off"));
    assert_eq!(loudest(&rig.listen(1.0)), 0.0, "stopped, nothing is heard");
    rig.key(Key::Space, NONE);
    assert!(within(loudest(&rig.listen(1.0)), 0.1, 0.001), "only the item");
}

#[test]
fn always_monitoring_hears_an_armed_track_stopped_and_playing() {
    let mut rig = monitored("monitor-always", "monitoring = \"always\"\n");
    assert!(within(loudest(&rig.listen(1.0)), 0.5, 0.02));
    rig.key(Key::Space, NONE);
    assert!(loudest(&rig.listen(1.0)) > 0.55, "the input and the item");
    rig.on_track(0, "track.toggle_arm", serde_json::json!({}));
    rig.key(Key::Space, NONE);
    rig.wait(0.1);
    assert_eq!(loudest(&rig.listen(1.0)), 0.0, "a track that is not armed hears nothing");
}

#[test]
fn tape_monitoring_hears_the_input_stopped_and_punched_in_and_the_track_otherwise() {
    let mut rig = monitored("monitor-tape", "monitoring = \"tape\"\npre_roll_bars = 1\npost_roll = 0\n");
    assert!(within(loudest(&rig.listen(1.0)), 0.5, 0.02), "stopped, the input");
    rig.key(Key::Space, NONE);
    assert!(within(loudest(&rig.listen(1.0)), 0.1, 0.001), "playing, only the item");
    rig.key(Key::Space, NONE);

    // From 2 s, with a bar of pre-roll from 0 s.
    rig.app.session_mut().view_mut().cursor = 2.0;
    rig.frame(vec![], NONE);
    rig.key(Key::R, NONE);
    assert!(rig.app.pre_rolling());
    let pre = rig.listen(2.0);
    assert!(within(loudest(&pre), 0.1, 0.001), "the pre-roll hears the item, not the input");
    let punched = rig.listen(0.9);
    assert!(within(loudest(&punched), 0.5, 0.02), "punched in, the input");
    let silent = punched.iter().filter(|s| **s == 0.0).count();
    assert!(silent > 48_000 / 10, "the item under the recording is silent: {silent} silent samples");
    rig.key(Key::R, NONE);
    settle(&mut rig);
    assert!(!rig.app.recording());
    rig.wait(0.1);
    assert!(within(loudest(&rig.listen(1.0)), 0.5, 0.02), "stopped again, the input");
}

#[test]
fn the_monitoring_setting_takes_only_its_three_modes() {
    let rig = Rig::open_with_files("monitor-setting", vec![wav("monitor-setting.wav")], None, Some("monitoring = \"loud\"\n"));
    assert_eq!(rig.app.settings_problems(), ["monitoring: it must be one of off, tape, always; off is used"]);
}

/// Tracks a, b, c, d, e with c and d put inside b, and b folded: shown are a, b and e.
fn folded_middle(test: &str) -> (Rig, Vec<TrackId>) {
    let mut rig = Rig::with_tracks(test, &["a", "b", "c", "d", "e"]);
    let ids = rig.track_ids();
    rig.drag(rig.header(2, 0.5), rig.header(1, 0.5), NONE);
    rig.drag(rig.header(3, 0.5), rig.header(1, 0.5), NONE);
    assert_eq!(rig.parent_of(ids[2]), Parent::Track(ids[1]));
    assert_eq!(rig.parent_of(ids[3]), Parent::Track(ids[1]));
    rig.click(rig.triangle(1), NONE);
    assert!(rig.app.session().view().folded.contains(&ids[1]));
    rig.wait(1.0);
    assert_eq!(rig.app.layout().rows.len(), 3, "a, b and e are shown");
    (rig, ids)
}

fn items_of(rig: &Rig, id: TrackId) -> usize {
    rig.app.session().project().track(id).unwrap().items().count()
}

#[test]
fn an_item_dragged_across_a_folded_folder_lands_on_the_track_below_it() {
    let (mut rig, ids) = folded_middle("drag-over-fold");
    let (from, to) = (rig.at(2.0, 0, 0.6), rig.at(2.0, 2, 0.6));
    rig.drag(from, to, CMD);
    assert_eq!([0, 4].map(|n| items_of(&rig, ids[n])), [0, 2]);
    assert_eq!([1, 2, 3].map(|n| items_of(&rig, ids[n])), [1, 1, 1], "the folder and the hidden children are as they were");
    assert_eq!(rig.app.session().undo_title(), Some("Move items"));
}

#[test]
fn an_alt_drag_across_a_folded_folder_copies_to_the_track_below_it() {
    let (mut rig, ids) = folded_middle("alt-drag-over-fold");
    let (from, to) = (rig.at(2.0, 0, 0.6), rig.at(2.0, 2, 0.6));
    rig.drag(from, to, ALT);
    assert_eq!([0, 4].map(|n| items_of(&rig, ids[n])), [1, 2]);
    assert_eq!([1, 2, 3].map(|n| items_of(&rig, ids[n])), [1, 1, 1]);
}

#[test]
fn items_on_several_tracks_dragged_across_a_folded_folder_keep_their_distance() {
    let (mut rig, ids) = folded_middle("block-over-fold");
    // Select the items of a and of the folder, and drag the folder's one a row down.
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    rig.click(rig.at(2.0, 1, 0.6), SHIFT);
    assert_eq!(rig.selected(), 2);
    rig.wait(1.0);
    rig.drag(rig.at(2.0, 1, 0.6), rig.at(2.0, 2, 0.6), CMD);
    assert_eq!([0, 1, 4].map(|n| items_of(&rig, ids[n])), [0, 1, 2]);
    assert_eq!([2, 3].map(|n| items_of(&rig, ids[n])), [1, 1], "the hidden children are untouched");
}

#[test]
fn an_item_dropped_on_a_folded_folders_row_goes_on_the_folder_track_itself() {
    let (mut rig, ids) = folded_middle("drop-on-fold");
    let (from, to) = (rig.at(2.0, 0, 0.6), rig.at(2.0, 1, 0.6));
    rig.drag(from, to, CMD);
    assert_eq!([0, 1, 2, 3, 4].map(|n| items_of(&rig, ids[n])), [0, 2, 1, 1, 1]);
}

/// Whether the File menu lists "Open a copy".
fn in_file_menu(rig: &Rig) -> bool {
    let file = rig.app.menus().into_iter().find(|m| m.title == "File").unwrap();
    file.items.iter().any(|i| matches!(i, moody_ui::MenuItem::Action { id: "project.open_copy", .. }))
}

#[cfg(unix)]
#[test]
fn a_locked_project_offers_a_copy_that_opens_editable_and_leaves_the_original_alone() {
    let mut first = Rig::new("open-copy");
    first.wait(1.5);
    let store = first.app.store().expect("saved after a second").clone();
    assert!(!in_file_menu(&first), "not offered when nothing holds the project");
    drop(first);
    let mut other = std::process::Command::new("sleep").arg("60").spawn().unwrap();
    let lock = format!("{{\"pid\":{},\"host\":\"{}\",\"time\":1}}\n", other.id(), moody_core::host_name());
    std::fs::create_dir_all(store.lock_file().parent().unwrap()).unwrap();
    std::fs::write(store.lock_file(), &lock).unwrap();
    let document = std::fs::read(store.document()).unwrap();

    let mut rig = Rig::open("open-copy", vec![store.dir().to_path_buf()]);
    assert!(rig.app.read_only().unwrap().contains("Open a copy"), "the notice says what to do");
    assert!(in_file_menu(&rig), "it is in the File menu");
    rig.key(Key::K, CMD);
    assert!(rig.app.palette().unwrap().contains(&"project.open_copy"), "and in the palette");
    rig.key(Key::Escape, NONE);
    // A change made while read-only goes with the copy.
    let from = rig.at(2.0, 0, 0.6);
    rig.drag(from, from + vec2(60.0, 0.0), CMD);
    let moved = rig.items(0)[0].start;
    assert_eq!(moved, 1.0);
    let items: Vec<_> = rig.tracks().iter().flat_map(|t| t.items().map(|i| (i.start, i.len))).collect();

    rig.app.run_menu("project.open_copy");
    rig.frame(vec![], NONE);
    let copy = rig.app.store().unwrap().clone();
    assert_eq!(copy.dir(), store.dir().parent().unwrap().join(format!("{} copy", store.name())));
    assert!(rig.app.read_only().is_none(), "the copy is editable");
    assert!(rig.app.message().starts_with("Opened a copy"), "{}", rig.app.message());
    assert!(rig.app.message().contains("none copied"), "{}", rig.app.message());
    let now: Vec<_> = rig.tracks().iter().flat_map(|t| t.items().map(|i| (i.start, i.len))).collect();
    assert_eq!(now, items, "the same items, with the change");
    assert!(copy.lock_file().is_file(), "with a lock of its own");
    assert_eq!(std::fs::read_to_string(store.lock_file()).unwrap(), lock, "the other's lock is left alone");
    assert_eq!(std::fs::read(store.document()).unwrap(), document, "the original is as it was");
    assert!(!in_file_menu(&rig));

    // Edits are saved to the copy now.
    rig.wait(1.0);
    let from = rig.at(2.0, 0, 0.6);
    rig.drag(from, from + vec2(60.0, 0.0), CMD);
    rig.wait(5.0);
    let (_, saved) = moody_core::Store::open(copy.dir()).unwrap();
    assert_ne!(saved.all_tracks()[0].items().next().unwrap().start, moved, "the edit reached the copy");
    assert_eq!(std::fs::read(store.document()).unwrap(), document);
    other.kill().unwrap();
    other.wait().unwrap();
}

/// The point `secs` along lane row `lane` (0 is the main lane) of the track on `row`, `part` of
/// the way down, when that track's takes are shown.
fn in_lane_of(rig: &Rig, secs: f64, row: usize, lane: usize, part: f32) -> egui::Pos2 {
    let l = rig.app.layout();
    let (top, h) = l.rows[row];
    pos2(l.lanes.left() + ((secs - l.scroll_t) * l.pps) as f32, l.lanes.top() + top + h + (lane as f32 + part) * l.sub_h)
}

/// A window of two tracks, both with a take recorded over them from 1 to 3 s, and takes shown.
fn two_with_takes(test: &str) -> Rig {
    let mut rig = Rig::new(test);
    rig.record(0, 1.0, 3.0);
    rig.record(1, 1.0, 3.0);
    rig.key(Key::T, NONE);
    assert_eq!(rig.app.session().view().takes_shown.len(), 2);
    rig.wait(1.0);
    rig
}

#[test]
fn an_alt_drag_of_a_take_copies_it_to_another_lane_or_a_new_one_and_leaves_the_comp() {
    let mut rig = Rig::new("take-copy");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let (take, first, comp, start) = (rig.lane_item(2), rig.lane_item(1), rig.comp(0), rig.app.session().project().clone());
    // Onto the first take, a second later: the copy follows the pointer while it lasts.
    let (from, to) = (rig.on_lane(2.0, 2, 0.6), rig.on_lane(3.05, 1, 0.6));
    rig.press(from, ALT);
    rig.move_to(from + vec2(30.0, 0.0), ALT);
    rig.move_to(to, ALT);
    assert_eq!(rig.tracks()[0].lanes[1].items.len(), 2, "the copy is there while the drag lasts");
    assert_eq!(rig.lane_item(2), take, "and the take is where it was");
    rig.release(to, ALT);
    let t = rig.tracks()[0];
    assert_eq!((t.lanes[1].items.len(), t.lanes[2].items.clone()), (2, vec![take.clone()]));
    let copy = t.lanes[1].items.iter().find(|i| i.id != first.id).unwrap();
    assert_eq!((copy.start, copy.len), (2.0, take.len));
    assert_eq!(rig.app.session().view().selection.items, [copy.id].into(), "the copy is selected");
    assert_eq!(rig.comp(0), comp, "the ranges are as they were");
    assert_eq!(rig.app.session().undo_title(), Some("Copy take item"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &start, "one undo step");

    // On the empty row under the last lane: a lane of its own, the original stays.
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 3, 0.6) + vec2(5.0, 0.0), ALT);
    let t = rig.tracks()[0];
    assert_eq!(t.lanes.len(), 4);
    assert_eq!(t.lanes[2].items, std::slice::from_ref(&take));
    assert_eq!((t.lanes[3].items.len(), t.lanes[3].items[0].start), (1, take.start));
    assert_eq!(rig.comp(0), comp);
    rig.key(Key::Z, CMD);

    // Without ⌥ the same drag moves it.
    rig.wait(1.0);
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.on_lane(2.0, 3, 0.6) + vec2(5.0, 0.0), NONE);
    assert_eq!(rig.app.session().undo_title(), Some("Move take item"));
}

#[test]
fn a_take_dragged_to_another_tracks_lanes_or_main_row_moves_there() {
    let mut rig = two_with_takes("take-to-track");
    let (take, start) = (rig.lane_item(2), rig.app.session().project().clone());
    let theirs = rig.tracks()[1].lanes[1].items.len();
    // Onto a take lane of the second track.
    let to = in_lane_of(&rig, 2.0, 1, 1, 0.6) + vec2(5.0, 0.0);
    rig.drag(rig.on_lane(2.0, 2, 0.6), to, NONE);
    let t = rig.tracks();
    assert_eq!(t[0].lanes.len(), 2, "the lane it left empty goes");
    assert_eq!(t[1].lanes[1].items.len(), theirs + 1);
    assert!(t[1].lanes[1].items.iter().any(|i| i.id == take.id && i.start == take.start));
    assert!(
        t[0].comp.iter().all(|seg| t[0].lane(seg.lane).is_some()) && t[1].comp.iter().all(|seg| t[1].lane(seg.lane).is_some())
    );
    assert_eq!(rig.app.session().undo_title(), Some("Move take item"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &start);

    // Onto the empty row under the lanes of the second track: a lane of its own there.
    rig.wait(1.0);
    let rows = rig.tracks()[1].lanes.len();
    rig.drag(rig.on_lane(2.0, 2, 0.6), in_lane_of(&rig, 2.0, 1, rows, 0.5) + vec2(5.0, 0.0), NONE);
    assert_eq!(rig.tracks()[1].lanes.len(), rows + 1);
    assert_eq!(rig.tracks()[1].lanes[rows].items[0].id, take.id);
    rig.key(Key::Z, CMD);

    // Onto the second track's own row: an ordinary item of its main lane.
    rig.wait(1.0);
    let main = rig.tracks()[1].lanes[0].items.len();
    rig.drag(rig.on_lane(2.0, 2, 0.6), rig.at(2.0, 1, 0.5) + vec2(5.0, 0.0), NONE);
    let t = rig.tracks();
    assert_eq!(t[1].lanes[0].items.len(), main + 1);
    assert!(t[1].comp_with(take.id).is_none() && t[0].comp_with(take.id).is_none());
    assert_eq!(t[0].lanes.len(), 2);
}

#[test]
fn a_comp_dragged_down_to_another_track_goes_there_with_its_takes_in_one_undo_step() {
    let mut rig = Rig::new("comp-to-track");
    rig.record(0, 1.0, 3.0);
    let start = rig.app.session().project().clone();
    let comp = rig.tracks()[0].comps[0].clone();
    rig.click(rig.at(2.0, 0, 0.6), NONE);
    assert_eq!(rig.comps(), [comp.id].into());
    rig.wait(1.0);
    rig.drag(rig.at(2.0, 0, 0.6), rig.at(2.0, 1, 0.6), CMD);
    let t = rig.tracks();
    assert!(!t[0].has_takes() && t[0].comps.is_empty(), "the track it left has no takes");
    assert_eq!((t[1].comps.len(), t[1].comps[0].id, t[1].comps[0].start), (1, comp.id, comp.start));
    assert_eq!(t[1].lanes.len(), 3, "its two takes, each on a lane of its own");
    assert_eq!(rig.comp(1), [(0.0, 1.0, 1), (1.0, 3.0, 2), (3.0, 4.0, 1)]);
    assert_eq!(t[1].lanes[0].items.len(), 1, "what the track had is where it was");
    assert_eq!(rig.comps(), [comp.id].into(), "still selected");
    assert_eq!(rig.app.session().undo_title(), Some("Move items"));
    rig.key(Key::Z, CMD);
    assert_eq!(rig.app.session().project(), &start);
}

#[test]
fn the_fades_of_a_comp_show_over_its_take_rows_where_they_show_in_the_top_row() {
    let mut rig = Rig::new("comp-fades-in-rows");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, NONE);
    let comp = rig.tracks()[0].comps[0].id.to_string();
    for (action, seconds) in [("comp.set_fade_in", 1.0), ("comp.set_fade_out", 0.5)] {
        rig.app.session_mut().run(action, serde_json::json!({ "comp": comp, "seconds": seconds })).unwrap();
    }
    // Curves are lines of points; the take rows are the two lanes under the main lane.
    let curves = |rig: &Rig| rig.output.shapes.iter().filter(|c| matches!(&c.shape, egui::Shape::Path(_))).count();
    rig.move_to(rig.at(2.0, 0, 0.5), NONE);
    let quiet = curves(&rig);
    rig.move_to(rig.at(0.3, 0, 0.5), NONE);
    assert_eq!(curves(&rig), quiet + 3, "the fade in over the comp, and over each of its two take rows");
    rig.move_to(rig.at(3.8, 0, 0.5), NONE);
    assert_eq!(curves(&rig), quiet + 3, "and the fade out");
    // Over a take row itself the comp's fade is not shown: only the top row asks for it.
    rig.move_to(rig.on_lane(0.3, 2, 0.5), NONE);
    assert_eq!(curves(&rig), quiet);
    // Hidden takes have no rows to show them in: only the top row's.
    rig.key(Key::T, NONE);
    rig.move_to(rig.at(2.0, 0, 0.5), NONE);
    let hidden = curves(&rig);
    rig.move_to(rig.at(0.3, 0, 0.5), NONE);
    assert_eq!(curves(&rig), hidden + 1);
}

// ---- the mixer (X-1) -------------------------------------------------------------------

/// The fader of `strip` dragged `up` points, with `modifiers`.
fn drag_fader(rig: &mut Rig, strip: &moody_ui::StripLayout, db: f64, up: f32, modifiers: Modifiers) {
    let cap = rig.fader_cap(strip, db);
    rig.drag(cap, cap - vec2(0.0, up), modifiers);
}

/// How far a fader's cap travels from its foot to its top.
fn travel(strip: &moody_ui::StripLayout) -> f32 {
    strip.fader.height() - 16.0
}

#[test]
fn cmd_1_shows_the_mixer_under_the_timeline_which_gives_up_the_space() {
    let mut rig = Rig::new("mixer-toggle");
    let before = rig.app.layout().lanes;
    assert!(rig.app.mixer_layout().is_none());
    rig.open_mixer();
    let zone = rig.mixer().zone;
    let after = rig.app.layout().lanes;
    assert!(after.bottom() < before.bottom() - 200.0, "{before:?} {after:?}");
    assert!((zone.top() - after.bottom()).abs() < 2.0, "the zone is right under the lanes: {zone:?} {after:?}");
    assert_eq!(rig.mixer().strips.len(), 3, "two tracks and the master");
    assert!(rig.texts_in(zone).contains(&"Master".to_string()));
    rig.key(Key::Num1, CMD);
    assert!(!rig.app.mixer_shown() && rig.app.mixer_layout().is_none());
    assert_eq!(rig.app.layout().lanes, before);
    // It is in the View menu, with its key.
    let view = rig.app.menus().into_iter().find(|m| m.title == "View").unwrap();
    assert!(view.items.iter().any(|i| matches!(i, moody_ui::MenuItem::Action { id: "view.toggle_mixer", .. })));
    assert_eq!(rig.app.shortcut("view.toggle_mixer"), Some(if cfg!(target_os = "macos") { "⌘1" } else { "Ctrl+1" }.into()));
    assert_eq!(rig.undo_title(), Some("Import audio".into()), "showing it is no edit");
}

#[test]
fn dragging_the_top_edge_of_the_mixer_resizes_it_and_the_project_remembers_it() {
    let mut rig = Rig::new("mixer-height");
    rig.wait(1.5);
    let store = rig.app.store().unwrap().clone();
    rig.open_mixer();
    let zone = rig.mixer().zone;
    let grip = pos2(zone.center().x, zone.top() + 2.0);
    rig.drag(grip, grip - vec2(0.0, 80.0), NONE);
    let taller = rig.mixer().zone;
    assert!((taller.height() - zone.height() - 80.0).abs() < 1.0, "{zone:?} {taller:?}");
    // No further than leaves the timeline its room.
    let grip = pos2(zone.center().x, taller.top() + 2.0);
    rig.drag(grip, pos2(grip.x, 10.0), NONE);
    assert!(rig.mixer().zone.top() >= 300.0, "{:?}", rig.mixer().zone);
    rig.drag(pos2(grip.x, rig.mixer().zone.top() + 2.0), grip, NONE);
    assert!((rig.mixer().zone.height() - taller.height()).abs() < 1.0);
    rig.wait(1.5);

    let reopened = Rig::open("mixer-height", vec![store.dir().to_path_buf()]);
    assert!(reopened.app.mixer_shown());
    assert!((reopened.mixer().zone.height() - taller.height()).abs() < 1.0);
    drop(reopened);

    // A double click on the edge puts the default height back.
    let top = pos2(grip.x, rig.mixer().zone.top() + 2.0);
    rig.double_click(top);
    assert!((rig.mixer().zone.height() - zone.height()).abs() < 1.0);
}

#[test]
fn a_fader_drag_sets_the_gain_as_one_undo_step_and_a_double_click_resets_it() {
    let mut rig = Rig::new("mixer-fader");
    rig.open_mixer();
    let strip = rig.strip(1);
    drag_fader(&mut rig, &strip, 0.0, 30.0, NONE);
    let want = moody_ui::fader_db(moody_ui::fader_pos(0.0) + 30.0 / travel(&strip) as f64);
    assert!((rig.gain(1) - want).abs() < 0.01 && want > 1.0, "{} {want}", rig.gain(1));
    assert_eq!(rig.gain(0), 0.0);
    assert_eq!(rig.selected_track_ids(), [rig.track_ids()[1]], "the fader's track is selected");
    assert_eq!(rig.undo_title(), Some("Set track gain".into()));
    // The level under the fader says the same.
    let shown = format!("{:+.1} dB", rig.gain(1));
    assert!(rig.texts_in(strip.level).contains(&shown), "{:?}", rig.texts_in(strip.level));

    rig.key(Key::Z, CMD);
    assert_eq!(rig.gain(1), 0.0);
    assert_eq!(rig.undo_title(), Some("Import audio".into()), "the drag was one step");

    // ⇧ makes the same drag a tenth as far.
    drag_fader(&mut rig, &strip, 0.0, 30.0, SHIFT);
    let fine = moody_ui::fader_db(moody_ui::fader_pos(0.0) + 3.0 / travel(&strip) as f64);
    assert!((rig.gain(1) - fine).abs() < 0.01, "{} {fine}", rig.gain(1));

    // Down to the foot is silence, shown as −∞.
    let cap = rig.fader_cap(&strip, rig.gain(1));
    rig.drag(cap, pos2(cap.x, strip.fader.bottom() + 40.0), NONE);
    assert!(rig.gain(1) <= -149.0, "{}", rig.gain(1));
    assert!(rig.texts_in(strip.level).contains(&"−∞ dB".to_string()));

    rig.wait(1.0);
    rig.double_click(rig.fader_cap(&strip, rig.gain(1)));
    assert_eq!(rig.gain(1), 0.0);
    // A click alone is no edit.
    rig.wait(1.0);
    let title = rig.undo_title();
    rig.click(rig.fader_cap(&strip, 0.0), NONE);
    assert_eq!(rig.undo_title(), title);
}

#[test]
fn the_strip_follows_a_level_set_anywhere_else() {
    let mut rig = Rig::new("mixer-same");
    rig.open_mixer();
    rig.on_track(0, "track.set_gain", serde_json::json!({ "db": -6.0 }));
    rig.on_track(0, "track.set_pan", serde_json::json!({ "pan": 0.25 }));
    let strip = rig.strip(0);
    let texts = rig.texts_in(strip.rect);
    assert!(texts.contains(&"−6.0 dB".to_string()) && texts.contains(&"R25".to_string()), "{texts:?}");
    let cap = rig.fader_cap(&strip, -6.0);
    let y = cap.y;
    assert!(y > rig.fader_cap(&strip, 0.0).y, "the cap stands lower");
}

#[test]
fn a_level_typed_under_the_fader_is_set_and_escape_leaves_it() {
    let mut rig = Rig::new("mixer-type");
    rig.open_mixer();
    let strip = rig.strip(0);
    rig.click(strip.level.center(), NONE);
    assert_eq!(rig.app.level_typed(), Some("0.0"));
    rig.text("-12,5");
    assert_eq!(rig.app.level_typed(), Some("-12,5"), "typing replaces it");
    rig.key(Key::Enter, NONE);
    assert_eq!((rig.gain(0), rig.app.level_typed()), (-12.5, None));
    assert_eq!(rig.undo_title(), Some("Set track gain".into()));

    rig.click(strip.level.center(), NONE);
    rig.text("-inf");
    rig.key(Key::Enter, NONE);
    assert!(rig.gain(0) <= -149.0);

    rig.click(strip.level.center(), NONE);
    rig.text("3");
    rig.key(Key::Escape, NONE);
    assert!(rig.gain(0) <= -149.0, "Escape keeps what there was");
    // A key typed into the field runs nothing else: S would split.
    rig.click(strip.level.center(), NONE);
    rig.text("s");
    rig.key(Key::S, NONE);
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.items(0).len(), 1);
    // A click elsewhere sets what was typed.
    rig.click(strip.level.center(), NONE);
    rig.text("2");
    rig.click(rig.strip(1).name.center(), NONE);
    assert_eq!(rig.gain(0), 2.0);
}

#[test]
fn pan_is_dragged_and_a_double_click_centres_it() {
    let mut rig = Rig::new("mixer-pan");
    rig.open_mixer();
    let pan = rig.strip(0).pan.unwrap();
    let mid = pos2(pan.left() + (pan.width() - 28.0) * 0.5, pan.center().y);
    rig.drag(mid, mid - vec2(13.0, 0.0), NONE);
    let pan_of = |rig: &Rig| rig.tracks()[0].props.pan;
    assert!((pan_of(&rig) + 0.5).abs() < 0.01, "{}", pan_of(&rig));
    assert_eq!(rig.undo_title(), Some("Set track pan".into()));
    assert!(rig.texts_in(pan).contains(&"L50".to_string()));
    rig.wait(1.0);
    rig.double_click(mid);
    assert_eq!(pan_of(&rig), 0.0);
}

#[test]
fn polarity_mute_solo_and_arm_are_switched_from_the_strip() {
    let mut rig = Rig::new("mixer-buttons");
    rig.open_mixer();
    let buttons = rig.strip(1).buttons.unwrap();
    for button in buttons {
        rig.click(button.center(), NONE);
    }
    let props = &rig.tracks()[1].props;
    assert!(props.phase && props.mute && props.solo && props.armed);
    assert!(!rig.tracks()[0].props.mute);
    rig.click(buttons[0].center(), NONE);
    assert!(!rig.tracks()[1].props.phase);
    assert_eq!(rig.undo_title(), Some("Invert or restore track polarity".into()));
}

#[test]
fn the_plus_row_adds_utility_through_the_palette() {
    let mut rig = Rig::new("mixer-add-fx");
    rig.open_mixer();
    rig.click(rig.strip(1).fx_add.center(), NONE);
    let built_ins = ["EQ", "Compressor", "Limiter", "Reverb", "Utility", "Analyser", "Loudness"].map(String::from).to_vec();
    assert_eq!(rig.app.palette_choices(), Some(built_ins.clone()), "Moody's own, what a strip needs most first");
    rig.text("util");
    rig.key(Key::Enter, NONE);
    assert!(rig.app.palette().is_none());
    let fx = &rig.tracks()[1].props.fx;
    assert_eq!(fx.len(), 1);
    assert_eq!(fx[0].kind, moody_model::FxKind::builtin("utility"));
    assert!(rig.tracks()[0].props.fx.is_empty(), "only on the strip's own track");
    assert!(rig.texts_in(rig.strip(1).fx_area).contains(&"Utility".to_string()));
    // On the master too, and from the menu bar, where the kind is chosen as well.
    rig.click(rig.master().fx_add.center(), NONE);
    rig.text("util");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.session().project().compositions[0].props.master.fx.len(), 1);
    rig.app.run_menu("fx.add");
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.palette_choices(), Some(built_ins));
}

/// A rig whose first track has two utilities, with the mixer open.
fn two_utilities(test: &str) -> (Rig, moody_model::FxId, moody_model::FxId) {
    let mut rig = Rig::new(test);
    rig.on_track(0, "fx.add", serde_json::json!({ "kind": "utility" }));
    rig.on_track(0, "fx.add", serde_json::json!({ "kind": "utility" }));
    rig.open_mixer();
    let fx = &rig.tracks()[0].props.fx;
    let (a, b) = (fx[0].id, fx[1].id);
    (rig, a, b)
}

fn chain(rig: &Rig, row: usize) -> Vec<(moody_model::FxId, bool)> {
    rig.tracks()[row].props.fx.iter().map(|slot| (slot.id, slot.bypass)).collect()
}

#[test]
fn a_click_on_its_switch_bypasses_an_fx_and_a_drag_reorders_the_chain() {
    let (mut rig, a, b) = two_utilities("mixer-fx-order");
    let rows = rig.strip(0).fx;
    rig.click(moody_ui::bypass_switch(rows[0].1).center(), NONE);
    assert_eq!(chain(&rig, 0), [(a, true), (b, false)]);
    assert_eq!(rig.app.open_fx(), None, "the switch does not open the parameters");
    rig.click(moody_ui::bypass_switch(rows[0].1).center(), NONE);
    assert_eq!(chain(&rig, 0), [(a, false), (b, false)]);

    rig.drag(rows[0].1.center(), pos2(rows[1].1.center().x, rows[1].1.bottom() + 2.0), NONE);
    assert_eq!(chain(&rig, 0), [(b, false), (a, false)]);
    assert_eq!(rig.undo_title(), Some("Move fx".into()));
    rig.key(Key::Z, CMD);
    assert_eq!(chain(&rig, 0), [(a, false), (b, false)]);
    // Dragged onto another strip it goes into that chain.
    let other = rig.strip(1).fx_add;
    rig.drag(rows[0].1.center(), other.center() - vec2(0.0, 6.0), NONE);
    assert_eq!((chain(&rig, 0), chain(&rig, 1)), (vec![(b, false)], vec![(a, false)]));
}

#[test]
fn an_fx_is_removed_and_bypassed_from_its_context_menu() {
    let (mut rig, a, b) = two_utilities("mixer-fx-menu");
    let row = rig.strip(0).fx[1].1;
    rig.right_click(row.center(), NONE);
    assert_eq!(rig.menu_ids(), ["fx.toggle_bypass", "fx.remove"]);
    rig.choose("Bypass fx or turn it back on");
    assert_eq!(chain(&rig, 0), [(a, false), (b, true)]);
    rig.right_click(row.center(), NONE);
    rig.choose("Remove fx");
    assert_eq!(chain(&rig, 0), [(a, false)]);
    assert_eq!(rig.undo_title(), Some("Remove fx".into()));
    // A right click elsewhere on the strip is the track's menu, and on the master its own.
    rig.right_click(rig.strip(1).name.center(), NONE);
    assert!(rig.menu_ids().contains(&"track.toggle_phase") && rig.menu_ids().contains(&"send.add"));
    assert_eq!(rig.selected_track_ids(), [rig.track_ids()[1]]);
    rig.key(Key::Escape, NONE);
    rig.right_click(rig.master().fader.center(), NONE);
    assert_eq!(rig.menu_ids(), ["master.set_gain", "fx.add", "track.set_output"]);
}

fn param(rig: &Rig, name: &str) -> Option<f64> {
    let moody_model::FxKind::Builtin { params, .. } = &rig.tracks()[0].props.fx[0].kind else { panic!("not a built-in") };
    params.get(name).copied()
}

#[test]
fn a_parameter_drag_changes_the_stored_value_and_one_undo_restores_it() {
    let (mut rig, a, _) = two_utilities("mixer-params");
    let row = rig.strip(0).fx[0].1;
    rig.click(row.center(), NONE);
    assert_eq!(rig.app.open_fx(), Some(a));
    let params = rig.mixer().params.expect("the parameters are open");
    let names: Vec<&str> = params.rows.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["gain", "width", "mono", "phase_left", "phase_right"]);
    let texts = rig.texts_in(params.rect);
    for want in ["Utility", "Gain", "0.0 dB", "Width", "100 %", "Mono", "Off"] {
        assert!(texts.contains(&want.to_string()), "{want} is not shown: {texts:?}");
    }
    let gain = params.rows[0].1;
    rig.drag(gain.center(), gain.center() + vec2(30.0, 0.0), NONE);
    let want = 30.0 / gain.width() as f64 * 84.0;
    assert!((param(&rig, "gain").unwrap() - want).abs() < 0.01, "{:?} {want}", param(&rig, "gain"));
    assert_eq!(rig.undo_title(), Some("Set fx parameter".into()));
    rig.key(Key::Z, CMD);
    assert_eq!(param(&rig, "gain"), None, "back to the default it never stored");
    assert_eq!(rig.undo_title(), Some("Add fx".into()));

    // A double click is the default; a toggle is a button.
    rig.drag(gain.center(), gain.center() - vec2(40.0, 0.0), NONE);
    rig.wait(1.0);
    rig.double_click(gain.center());
    assert_eq!(param(&rig, "gain"), Some(0.0));
    rig.click(params.rows[2].1.center(), NONE);
    assert_eq!(param(&rig, "mono"), Some(1.0));
    assert!(rig.texts_in(rig.mixer().params.unwrap().rect).contains(&"On".to_string()));

    // A second click on the name closes them, as Escape does.
    rig.click(row.center(), NONE);
    assert_eq!(rig.app.open_fx(), None);
    rig.click(row.center(), NONE);
    rig.key(Key::Escape, NONE);
    assert_eq!(rig.app.open_fx(), None);
}

#[test]
fn a_send_is_added_from_the_plus_row_and_its_level_and_place_are_changed() {
    let mut rig = Rig::with_tracks("mixer-send", &["a", "b", "c"]);
    rig.open_mixer();
    let ids = rig.track_ids();
    rig.click(rig.strip(0).send_add.unwrap().center(), NONE);
    assert_eq!(rig.app.palette_choices(), Some(vec!["mixer-send-b".to_string(), "mixer-send-c".to_string()]));
    rig.text("c");
    rig.key(Key::Enter, NONE);
    let sends = rig.tracks()[0].props.sends.clone();
    assert_eq!((sends.len(), sends[0].to, sends[0].gain_db, sends[0].pre), (1, ids[2], 0.0, false));
    assert!(rig.texts_in(rig.strip(0).rect).contains(&"mixer-send-c".to_string()));

    let row = rig.strip(0).sends[0].1;
    rig.drag(row.center(), row.center() - vec2(20.0, 0.0), NONE);
    let level = rig.tracks()[0].props.sends[0].gain_db;
    let want = moody_ui::fader_db(moody_ui::fader_pos(0.0) - 20.0 / row.width() as f64);
    assert!((level - want).abs() < 0.01 && level < -3.0, "{level} {want}");
    assert_eq!(rig.undo_title(), Some("Set send level".into()));

    rig.right_click(row.center(), NONE);
    assert_eq!(rig.menu_ids(), ["send.toggle_pre", "send.toggle_mute", "send.remove"]);
    rig.choose("Take send before or after the fader");
    assert!(rig.tracks()[0].props.sends[0].pre);
    rig.right_click(row.center(), NONE);
    rig.choose("Mute or unmute send");
    assert!(rig.tracks()[0].props.sends[0].mute);
    // A track that sends to "c" is not offered "c"'s own sends back.
    rig.click(rig.strip(2).send_add.unwrap().center(), NONE);
    assert_eq!(rig.app.palette_choices(), Some(vec!["mixer-send-b".to_string()]));
    rig.key(Key::Escape, NONE);
    rig.right_click(row.center(), NONE);
    rig.choose("Remove send");
    assert!(rig.tracks()[0].props.sends.is_empty());
}

#[test]
fn the_master_fader_sets_the_master_gain() {
    let mut rig = Rig::new("mixer-master");
    rig.open_mixer();
    let master = rig.master();
    assert!(master.pan.is_none() && master.buttons.is_none() && master.send_add.is_none());
    drag_fader(&mut rig, &master, 0.0, -40.0, NONE);
    let gain = rig.app.session().project().compositions[0].props.master.gain_db;
    let want = moody_ui::fader_db(moody_ui::fader_pos(0.0) - 40.0 / travel(&master) as f64);
    assert!((gain - want).abs() < 0.01 && gain < -6.0, "{gain} {want}");
    assert_eq!(rig.undo_title(), Some("Set master gain".into()));
    assert!(rig.texts_in(master.level).contains(&format!("{:+.1} dB", gain).replace('-', "−")));
    assert!(rig.selected_track_ids().is_empty(), "the master is no track to select");
}

#[test]
fn meters_in_the_mixer_show_tracks_a_folder_and_the_master_on_the_simulated_device() {
    let paths = vec![flat("mixer-meter-bus.wav", 0.1), flat("mixer-meter-a.wav", 0.25)];
    let mut rig = Rig::simulated("mixer-meters", paths);
    let ids = rig.track_ids();
    rig.on_track(1, "track.move_into", serde_json::json!({ "parent": ids[0].to_string() }));
    rig.open_mixer();
    assert!(!rig.app.master_meter().lit());
    rig.key(Key::Space, NONE);
    rig.wait(0.5);
    rig.wait(0.5);
    // The folder is a bus: the sum of its own audio and its track's.
    let (bus, child, master) = (rig.meter(0), rig.meter(1), rig.app.master_meter());
    assert!(child.db[0] > -13.0 && child.db[0] < -11.0, "{child:?}");
    assert!(bus.db[0] > child.db[0] + 1.0, "{bus:?} {child:?}");
    assert!((master.db[0] - bus.db[0]).abs() < 0.5, "{master:?} {bus:?}");
    assert!(rig.app.meters_lit());
    rig.key(Key::Space, NONE);
    rig.wait(1.0);
    rig.wait(1.0);
    rig.wait(1.0);
    rig.wait(1.0);
    assert!(!rig.app.master_meter().lit() && !rig.app.meters_lit());
}

#[test]
fn strips_scroll_sideways_when_they_do_not_fit_and_the_master_stays() {
    let names: Vec<String> = (0..18).map(|n| format!("t{n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut rig = Rig::with_tracks("mixer-scroll", &names);
    rig.open_mixer();
    let layout = rig.mixer();
    assert!(layout.content_w > layout.area.width());
    let (first, last, master) = (rig.strip(0).rect, rig.strip(17).rect, rig.master().rect);
    assert!(last.left() > layout.area.right(), "the last strip is out of sight");
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -2000.0),
        modifiers: NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    };
    let over = first.center();
    rig.move_to(over, NONE);
    rig.frame(vec![wheel], NONE);
    rig.frame(vec![], NONE);
    let scrolled = rig.mixer();
    assert!((scrolled.scroll_x - (layout.content_w - layout.area.width())).abs() < 0.5, "as far as it goes and no further");
    let last_now = rig.strip(17).rect;
    assert!(last_now.right() <= scrolled.area.right() && last_now.left() < last.left());
    assert_eq!(rig.master().rect, master);
    assert!(rig.texts_in(scrolled.area).contains(&"mixer-scroll-t17".to_string()));
    // A strip scrolled under the master cannot be pressed through it.
    let hidden = rig.strip(0).rect;
    assert!(hidden.right() < scrolled.area.left());
}

#[test]
fn clicking_a_strip_name_selects_its_track_and_its_strip_is_marked() {
    let mut rig = Rig::with_tracks("mixer-select", &["a", "b", "c"]);
    rig.open_mixer();
    let ids = rig.track_ids();
    rig.click(rig.strip(1).name.center(), NONE);
    assert_eq!(rig.selected_track_ids(), [ids[1]]);
    rig.click(rig.strip(2).name.center(), CMD);
    assert_eq!(rig.selected_track_ids(), [ids[1], ids[2]]);
    // And a click on a header is seen in the mixer, which has no selection of its own.
    rig.click(rig.header(0, 0.5), NONE);
    assert_eq!(rig.selected_track_ids(), [ids[0]]);
    // A button of a selected strip works on all the selected tracks, as on a header.
    rig.click(rig.strip(2).name.center(), CMD);
    rig.click(rig.strip(0).buttons.unwrap()[1].center(), NONE);
    assert!(rig.tracks()[0].props.mute && rig.tracks()[2].props.mute && !rig.tracks()[1].props.mute);
}

#[test]
fn a_folders_tracks_sit_beside_it_in_its_group_also_when_it_is_folded() {
    let mut rig = Rig::with_tracks("mixer-group", &["a", "b", "c", "d"]);
    let ids = rig.track_ids();
    rig.app.session_mut().view_mut().selection.tracks = [ids[1], ids[2]].into();
    rig.app.session_mut().run("track.move_into", serde_json::json!({ "parent": ids[0].to_string() })).unwrap();
    rig.open_mixer();
    let groups = rig.mixer().groups;
    assert_eq!(groups.len(), 1);
    let (folder, rect) = groups[0];
    assert_eq!(folder, ids[0]);
    for row in 0..3 {
        assert!(rect.contains_rect(rig.strip(row).rect), "strip {row} is in the group");
    }
    assert!(!rect.intersects(rig.strip(3).rect));
    // Folded in the timeline, the folder's tracks still have their strips: the mix needs them.
    rig.on_track(0, "track.toggle_folded", serde_json::json!({}));
    assert_eq!(rig.app.layout().rows.len(), 2);
    assert_eq!(rig.mixer().strips.len(), 5);
}

#[test]
fn a_strip_with_more_fx_than_fit_says_how_many_more_and_its_list_scrolls() {
    let mut rig = Rig::new("mixer-fx-more");
    for _ in 0..10 {
        rig.on_track(0, "fx.add", serde_json::json!({ "kind": "utility" }));
    }
    rig.open_mixer();
    let strip = rig.strip(0);
    let shown = strip.fx.len();
    assert!(shown < 10 && strip.fx_hidden == 10 - shown, "{shown} {}", strip.fx_hidden);
    let more = format!("{} more", 10 - shown);
    assert!(rig.texts_in(strip.fx_add).contains(&more), "{:?}", rig.texts_in(strip.fx_add));
    // The wheel over the list scrolls it, and not the strips.
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -1000.0),
        modifiers: NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    };
    rig.move_to(strip.fx_area.center(), NONE);
    rig.frame(vec![wheel], NONE);
    rig.frame(vec![], NONE);
    let scrolled = rig.strip(0);
    let last = rig.tracks()[0].props.fx[9].id;
    assert_eq!(scrolled.fx_first, 10 - shown);
    assert_eq!(scrolled.fx.last().map(|(id, _)| *id), Some(last), "the last is in sight");
    assert_eq!(rig.mixer().scroll_x, 0.0);
    // A slot scrolled into sight is worked on as any other: its menu removes it.
    let row = scrolled.fx.last().unwrap().1;
    rig.right_click(row.center(), NONE);
    rig.choose("Remove fx");
    assert!(rig.tracks()[0].props.fx.iter().all(|s| s.id != last));
}

#[test]
fn the_wheel_scrolls_a_long_palette_list() {
    let mut rig = Rig::new("palette-wheel");
    rig.key(Key::K, CMD);
    assert_eq!(rig.app.palette_top(), Some(0));
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, -3.0),
        modifiers: NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    };
    let first = rig.app.palette_rows()[0];
    rig.move_to(first.center(), NONE);
    rig.frame(vec![wheel], NONE);
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.palette_top(), Some(3));
    let fourth = rig.app.palette().unwrap()[3];
    let rows = rig.app.palette_rows();
    assert!(rig.texts_in(rows[0]).contains(&fourth.to_string()), "{:?}", rig.texts_in(rows[0]));
}
