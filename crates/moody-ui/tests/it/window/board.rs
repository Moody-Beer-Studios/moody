//! A pedal board's window: its graph of nodes and cables, and the selected node's rows.

use super::*;
use moody_model::FxId;
use moody_model::board::{Board, Cable, IN, OUT};

/// A track with a pedal board holding an overdrive and a chorus in a row, its window open.
fn board_rig(test: &str) -> (Rig, FxId) {
    let mut rig = Rig::new(test);
    rig.on_track(0, "fx.add", serde_json::json!({ "kind": "board" }));
    let fx = rig.tracks()[0].props.fx[0].id;
    let add = |rig: &mut Rig, kind: &str, x: f64, into: &str| {
        let args = serde_json::json!({ "fx": fx.to_string(), "kind": kind, "x": x, "y": 120.0, "into": into });
        rig.app.session_mut().run("board.add_node", args).unwrap();
    };
    add(&mut rig, "overdrive", 80.0, "in>out");
    add(&mut rig, "chorus", 320.0, "2>out");
    rig.open_mixer();
    rig.click(rig.strip(0).fx[0].1.center(), NONE);
    rig.click(rig.mixer().params.unwrap().to_window.unwrap().center(), NONE);
    assert!(rig.app.fx_window(fx).is_some(), "its window is open");
    (rig, fx)
}

fn board_of(rig: &Rig) -> Board {
    rig.tracks()[0].props.fx[0].board().into_owned()
}

fn node(rig: &Rig, fx: FxId, id: u32) -> moody_ui::NodeBox {
    let window = rig.app.fx_window(fx).unwrap();
    window.params.board.unwrap().nodes.into_iter().find(|b| b.id == id).unwrap()
}

#[test]
fn a_pedal_board_s_window_shows_its_nodes_and_a_click_on_one_shows_its_rows() {
    let (mut rig, fx) = board_rig("board-window");
    let window = rig.app.fx_window(fx).unwrap();
    let canvas = window.params.board.as_ref().unwrap().canvas;
    let said = rig.texts_in(canvas);
    for name in ["In", "Out", "Overdrive", "Chorus"] {
        assert!(said.contains(&name.to_string()), "{name} in {said:?}");
    }
    // In's rows first: the board's own.
    assert_eq!(window.params.rows[0].0, "in_gain");
    rig.look_at("board", window.rect.expand(6.0));
    rig.click(node(&rig, fx, 2).rect.center(), NONE);
    let rows = rig.app.fx_window(fx).unwrap().params.rows;
    assert_eq!(rows[0].0, "n2.drive", "the overdrive's rows, under the board's keys");
    // A row of the node, dragged, sets the node's value as one undo step.
    let (_, row) = rows[0];
    let before = rig.app.session().project().clone();
    rig.drag(pos2(row.left() + 6.0, row.center().y), pos2(row.left() + 60.0, row.center().y), NONE);
    let after = moody_core::board::value(&rig.tracks()[0].props.fx[0], "n2.drive").unwrap().1;
    assert!(after > 50.0, "the drive went up: {after}");
    assert_eq!(rig.undo_title().as_deref(), Some("Set fx parameter"));
    let _ = before;
    rig.look_at("overdrive", rig.app.fx_window(fx).unwrap().rect.expand(6.0));
}

#[test]
fn a_drag_moves_a_node_on_the_grid_and_a_click_on_its_light_switches_it() {
    let (mut rig, fx) = board_rig("board-move");
    let at = node(&rig, fx, 3).rect.center();
    rig.drag(at, at + vec2(41.0, 37.0), NONE);
    let moved = board_of(&rig).node(3).map(|n| (n.x, n.y)).unwrap();
    assert_eq!(moved, (360.0, 160.0), "on the grid of 8");
    rig.key(Key::Z, CMD);
    assert_eq!(board_of(&rig).node(3).map(|n| (n.x, n.y)).unwrap(), (320.0, 120.0), "one undo step");
    // In and Out stay.
    let at = node(&rig, fx, IN).rect.center();
    rig.drag(at, at + vec2(60.0, 40.0), NONE);
    assert_eq!(node(&rig, fx, IN).rect.center(), at);

    let light = node(&rig, fx, 2).light.unwrap().center();
    rig.click(light, NONE);
    assert!(!board_of(&rig).node(2).unwrap().on, "the overdrive is off");
    rig.key(Key::Z, CMD);
    assert!(board_of(&rig).node(2).unwrap().on);
    // With ⌘ it is left on alone.
    let light = node(&rig, fx, 2).light.unwrap().center();
    rig.click(light, CMD);
    let board = board_of(&rig);
    assert!(board.node(2).unwrap().on && !board.node(3).unwrap().on, "the chorus went off");
}

#[test]
fn a_cable_is_drawn_from_an_output_to_an_input_and_a_loop_is_refused() {
    let (mut rig, fx) = board_rig("board-wire");
    // The overdrive straight to Out as well: an output feeds many inputs.
    let from = node(&rig, fx, 2).outs[0];
    let to = node(&rig, fx, OUT).ins[0];
    rig.drag(from, to, NONE);
    assert!(board_of(&rig).cables.contains(&Cable::new(2, 0, OUT, 0)), "{:?}", board_of(&rig).cables);
    rig.look_at("wired", rig.app.fx_window(fx).unwrap().params.board.unwrap().canvas.expand(4.0));
    // The chorus back into the overdrive would go round.
    let cables = board_of(&rig).cables.clone();
    rig.drag(node(&rig, fx, 3).outs[0], node(&rig, fx, 2).ins[0], NONE);
    assert_eq!(board_of(&rig).cables, cables, "nothing changed");
    assert!(rig.app.message().contains("loop"), "{}", rig.app.message());
    // Pulled off Out's input and let go on nothing, the last cable plugged in there goes.
    let into_out = node(&rig, fx, OUT).ins[0];
    let canvas = rig.app.fx_window(fx).unwrap().params.board.unwrap().canvas;
    rig.drag(into_out, pos2(into_out.x - 80.0, canvas.top() + 20.0), NONE);
    assert!(!board_of(&rig).cables.contains(&Cable::new(2, 0, OUT, 0)));
    assert!(board_of(&rig).cables.contains(&Cable::new(3, 0, OUT, 0)), "the other stays");
    rig.key(Key::Z, CMD);
    assert!(board_of(&rig).cables.contains(&Cable::new(2, 0, OUT, 0)), "one undo step");
}

#[test]
fn split_under_the_board_puts_a_split_after_the_selected_node() {
    let (mut rig, fx) = board_rig("board-split");
    rig.click(node(&rig, fx, 2).rect.center(), NONE);
    let split = rig.app.fx_window(fx).unwrap().params.board.unwrap().split;
    rig.click(split.center(), NONE);
    let board = board_of(&rig);
    let id = board.nodes.iter().find(|n| n.kind.name() == "split").map(|n| n.id).expect("a split");
    assert!(
        board.cables.contains(&Cable::new(2, 0, id, 0)) && board.cables.contains(&Cable::new(id, 0, 3, 0)),
        "{:?}",
        board.cables
    );
}

#[test]
fn remove_under_the_board_takes_the_selected_node_away_and_keeps_its_way_whole() {
    let (mut rig, fx) = board_rig("board-remove");
    rig.click(node(&rig, fx, 2).rect.center(), NONE);
    let remove = rig.app.fx_window(fx).unwrap().params.board.unwrap().remove;
    rig.click(remove.center(), NONE);
    let board = board_of(&rig);
    assert!(board.node(2).is_none());
    assert!(board.cables.contains(&Cable::new(IN, 0, 3, 0)), "{:?}", board.cables);
    // In stays.
    rig.click(remove.center(), NONE);
    assert_eq!(board_of(&rig).nodes.len(), 1);
}

#[test]
fn the_boards_menu_shows_a_value_on_its_face() {
    let (mut rig, fx) = board_rig("board-expose");
    rig.right_click(rig.strip(0).fx[0].1.center(), NONE);
    assert!(rig.menu_ids().contains(&"board.toggle_exposed"), "{:?}", rig.menu_ids());
    rig.choose("Show a value on the pedal board's face, or take it off…");
    rig.text("drive");
    rig.key(Key::Enter, NONE);
    let exposed = board_of(&rig).exposed;
    assert_eq!(exposed.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(), ["n2.drive"], "{exposed:?}");
    let _ = fx;
}

#[test]
fn the_detail_column_shows_the_values_on_a_board_s_face_and_opens_its_window() {
    let mut rig = Rig::new("board-face");
    rig.on_track(0, "fx.add", serde_json::json!({ "kind": "board" }));
    let fx = rig.tracks()[0].props.fx[0].id;
    let run = |rig: &mut Rig, id: &str, args: serde_json::Value| rig.app.session_mut().run(id, args).unwrap();
    let f = fx.to_string();
    run(&mut rig, "board.add_node", serde_json::json!({ "fx": f, "kind": "overdrive", "x": 80.0, "y": 120.0, "into": "in>out" }));
    run(&mut rig, "board.toggle_exposed", serde_json::json!({ "fx": f, "key": "n2.drive" }));
    run(&mut rig, "board.toggle_exposed", serde_json::json!({ "fx": f, "key": "in_gain" }));
    run(&mut rig, "board.rename_exposed", serde_json::json!({ "fx": f, "key": "n2.drive", "name": "Crunch" }));
    rig.open_mixer();
    rig.click(rig.strip(0).fx[0].1.center(), NONE);
    let params = rig.mixer().params.unwrap();
    let rows: Vec<&str> = params.rows.iter().map(|(n, _)| *n).collect();
    assert_eq!(rows, ["n2.drive", "in_gain"]);
    let said = rig.texts_in(params.rect);
    assert!(said.contains(&"Crunch".to_string()) && said.contains(&"Open the board".to_string()), "{said:?}");
    rig.look_at("column", params.rect.expand(4.0));
    // Its row sets the node's value.
    let row = params.rows[0].1;
    rig.drag(pos2(row.left() + 6.0, row.center().y), pos2(row.left() + 50.0, row.center().y), NONE);
    assert!(moody_core::board::value(&rig.tracks()[0].props.fx[0], "n2.drive").unwrap().1 > 55.0);
    rig.click(rig.mixer().params.unwrap().open_board.unwrap().center(), NONE);
    assert_eq!(rig.app.fx_windows(), [fx]);
}

#[test]
fn a_click_on_a_row_s_mark_shows_its_value_on_the_board_s_face() {
    let (mut rig, fx) = board_rig("board-mark");
    rig.click(node(&rig, fx, 2).rect.center(), NONE);
    let board = rig.app.fx_window(fx).unwrap().params.board.unwrap();
    let (key, mark) = board.marks[0];
    assert_eq!(key, "n2.drive");
    rig.click(mark.center(), NONE);
    assert_eq!(board_of(&rig).exposed.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(), ["n2.drive"]);
    rig.look_at("marked", rig.app.fx_window(fx).unwrap().params.list.expand(4.0));
    rig.key(Key::Z, CMD);
    assert!(board_of(&rig).exposed.is_empty(), "one undo step");
}

#[test]
fn control_by_midi_ties_a_row_to_the_next_controller_and_a_light_to_a_note() {
    let mut rig = Rig::simulated("board-midi", vec![wav("board-midi.wav")]);
    rig.on_track(0, "fx.add", serde_json::json!({ "kind": "board" }));
    let fx = rig.tracks()[0].props.fx[0].id;
    let f = fx.to_string();
    for (kind, x, into) in [("overdrive", 80.0, "in>out"), ("chorus", 320.0, "2>out")] {
        let args = serde_json::json!({ "fx": f, "kind": kind, "x": x, "y": 120.0, "into": into });
        rig.app.session_mut().run("board.add_node", args).unwrap();
    }
    rig.open_mixer();
    rig.click(rig.strip(0).fx[0].1.center(), NONE);
    rig.click(rig.mixer().params.unwrap().open_board.unwrap().center(), NONE);
    rig.click(node(&rig, fx, 2).rect.center(), NONE);
    let row = rig.app.fx_window(fx).unwrap().params.rows[0].1;
    rig.right_click(row.center(), NONE);
    assert_eq!(rig.menu_ids()[0], "board.learn_midi", "{:?}", rig.menu_ids());
    rig.choose("Control by MIDI");
    let send = |rig: &mut Rig, bytes: [u8; 3]| {
        assert!(rig.app.simulate_midi(moody_engine::SIM_INPUT, 0.0, bytes), "the port is open");
        rig.wait(0.1);
        rig.wait(0.1);
    };
    send(&mut rig, [0xb0, 11, 64]);
    let ties = board_of(&rig).ties;
    assert_eq!(ties.len(), 1);
    assert_eq!((ties[0].key.as_str(), ties[0].control, ties[0].channel), ("n2.drive", moody_model::board::Control::Cc(11), 1));
    // The controller moves it, one undo step once it rests.
    send(&mut rig, [0xb0, 11, 127]);
    fn rig_fx(rig: &Rig) -> moody_model::FxSlot {
        rig.tracks()[0].props.fx[0].clone()
    }
    assert_eq!(moody_core::board::value(&rig_fx(&rig), "n2.drive").unwrap().1, 100.0);
    rig.wait(0.5);
    rig.frame(vec![], NONE);
    assert_eq!(rig.undo_title().as_deref(), Some("Set fx parameters"));
    assert!(rig.texts_in(row).iter().any(|t| t == "CC 11"), "the row says what plays it: {:?}", rig.texts_in(row));
    rig.look_at("tied", row.expand(6.0));
    // A note turns the chorus's light over.
    let light = node(&rig, fx, 3).light.unwrap().center();
    rig.right_click(light, NONE);
    rig.choose("Control by MIDI");
    send(&mut rig, [0x90, 60, 100]);
    send(&mut rig, [0x80, 60, 0]);
    assert!(board_of(&rig).node(3).unwrap().on, "tying it does not turn it over");
    send(&mut rig, [0x90, 60, 100]);
    assert!(!board_of(&rig).node(3).unwrap().on, "the note turns it off");
}
