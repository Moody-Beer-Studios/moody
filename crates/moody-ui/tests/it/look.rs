//! Pictures of the window in the states most worth seeing. Each test renders through
//! wgpu, so a frame that cannot be drawn, or text no font has, fails here; the pictures
//! land in `target/tmp/look/<test>/` for anyone who wants to see them. They are also
//! the examples of how to look at the window from a test: see `rig/look.rs`.

use crate::rig::*;
use eframe::egui::{Key, Modifiers, Rect, Shape, vec2};

#[test]
fn the_timeline_draws_its_tracks_and_items() {
    let mut rig = Rig::new("look-timeline");
    rig.look("window");
    rig.look_at("first-item", rig.item_rect(0, 0));
    let header = rig.texts_in(rig.row_rect(0));
    assert!(header.contains(&"look-timeline-one".to_string()), "{header:?}");
    let top: Vec<String> = rig.texts_in(rig.app.layout().ruler).into_iter().take(3).collect();
    assert_eq!(top, ["1", "2", "3"]);
}

#[test]
fn the_palette_draws_over_the_dimmed_window() {
    let mut rig = Rig::new("look-palette");
    rig.key(Key::K, CMD);
    rig.text("tempo");
    rig.look("window");
    assert!(rig.texts().iter().any(|(_, text)| text == "Set tempo"));
}

#[test]
fn take_lanes_draw_their_rows_and_the_comp() {
    let mut rig = Rig::new("look-takes");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, Modifiers::NONE);
    rig.look("window");
    let rows: Vec<String> = rig.texts().into_iter().map(|(_, text)| text).collect();
    // The first lane is the main lane, and its row says so.
    for name in ["Main", "Take 2", "Take 3"] {
        assert!(rows.iter().any(|text| text == name), "{name} is not drawn: {rows:?}");
    }
}

#[test]
fn a_pedal_track_draws_its_program_and_snapshot_as_named_blocks_under_the_sections() {
    let (mut rig, row, _, snapshot, expression) = crate::controllers::song("look-pedal");
    rig.stand_at(9.0);
    rig.look_at("pedal", crate::controllers::pedal_area(&rig, expression));
    assert_eq!(rig.texts_in(rig.auto_row(snapshot).rect), ["Clean", "Crunch", "Lead"]);
    // The header's menu: inputs, where the MIDI goes, the maps.
    rig.click(rig.head(row).input.unwrap().center(), NONE);
    let rows = rig.app.input_menu();
    rig.look_at("menu", Rect::from_min_max(rows[0].min - vec2(10.0, 10.0), rows[rows.len() - 1].max + vec2(10.0, 10.0)));
}

#[test]
fn the_light_theme_draws() {
    let paths = vec![wav("look-light-one.wav")];
    let mut rig = Rig::open_with_files("look-light", paths, None, Some("theme = \"light\"\n"));
    rig.look("window");
}

#[test]
fn the_built_ins_draw_their_pictures_while_the_simulated_device_plays() {
    let paths = vec![wav("look-builtins-one.wav"), wav("look-builtins-two.wav")];
    let mut rig = Rig::simulated("look-builtins", paths);
    for (row, kind) in [(0, "eq"), (0, "analyser"), (0, "loudness"), (1, "compressor"), (1, "limiter"), (1, "reverb")] {
        rig.on_track(row, "fx.add", serde_json::json!({ "kind": kind }));
    }
    let set = |rig: &mut Rig, row: usize, n: usize, values: &str| {
        let args = serde_json::json!({ "fx": rig.tracks()[row].props.fx[n].id.to_string(), "values": values });
        rig.app.session_mut().run("fx.set_params", args).unwrap();
    };
    set(&mut rig, 0, 0, "gain_2=6 freq_2=300 gain_4=-8 q_4=3 type_1=1 freq_1=60 gain_6=4");
    set(&mut rig, 1, 0, "threshold=-30");
    set(&mut rig, 1, 1, "ceiling=-30");
    rig.open_mixer();
    rig.key(Key::Space, Modifiers::NONE);
    rig.wait(0.5);
    rig.wait(0.5);

    // The EQ with a handle held: the curve over the spectrum, the band's rows in sight.
    rig.click(rig.strip(0).fx[0].1.center(), Modifiers::NONE);
    let handle = rig.app.eq_handle(1).unwrap();
    rig.press(handle, Modifiers::NONE);
    rig.move_to(handle + vec2(30.0, -10.0), Modifiers::NONE);
    let params = rig.mixer().params.unwrap();
    rig.look_at("eq", params.rect);
    let texts = rig.texts_in(params.rect);
    for want in ["EQ", "1", "6", "1k", "Band 2", "Frequency"] {
        assert!(texts.contains(&want.to_string()), "{want}: {texts:?}");
    }
    rig.release(handle + vec2(30.0, -10.0), Modifiers::NONE);
    rig.look_at("thumbnail", rig.strip(0).eq.expand(4.0));

    for (row, n, name, want) in [
        (0, 1, "analyser", "Peak hold"),
        (0, 2, "loudness", "LUFS"),
        (1, 0, "compressor", "Threshold"),
        (1, 1, "limiter", "Gain reduction"),
        (1, 2, "reverb", "Pre-delay"),
    ] {
        rig.click(rig.strip(row).fx[n].1.center(), Modifiers::NONE);
        rig.wait(0.1);
        let params = rig.mixer().params.unwrap();
        rig.look_at(name, params.rect);
        let texts = rig.texts_in(params.rect);
        assert!(texts.contains(&want.to_string()), "{name}: {texts:?}");
        assert!(!texts.iter().any(|t| t.starts_with("−0.0")), "{name} reads minus zero: {texts:?}");
    }
    rig.look("mixer");
}

#[test]
fn item_names_are_drawn_over_the_waveform_and_long_track_names_end_before_the_buttons() {
    let name = "look-names-a-rather-long-name-for-a-track";
    let mut rig = Rig::open("look-names", vec![wav(&format!("{name}.wav"))]);
    let lanes = rig.app.layout().lanes;
    rig.look_at("header", rig.row_rect(0).with_max_x(lanes.left()));
    rig.look_at("item-start", rig.item_rect(0, 0).with_max_x(rig.at(1.0, 0, 0.0).x));

    // The waveforms are one mesh; the item's name comes after it, so it is on top.
    let shapes = &rig.output.shapes;
    let mesh = shapes.iter().rposition(|c| matches!(&c.shape, Shape::Mesh(m) if !m.vertices.is_empty())).unwrap();
    let label = shapes
        .iter()
        .position(|c| matches!(&c.shape, Shape::Text(t) if t.galley.text() == name && t.pos.x >= lanes.left()))
        .expect("the item's name is drawn");
    assert!(label > mesh, "the waveform is drawn over the item's name");

    // In the header the name is cut short with "…" before the mute button.
    let header: Vec<(Rect, String)> = rig.texts().into_iter().filter(|(r, _)| r.left() < lanes.left()).collect();
    let find = |text: &str| header.iter().find(|(_, t)| t == text).map(|(r, _)| *r).unwrap();
    assert!(find(name).right() + 4.0 <= find("M").left(), "{header:?}");
}

#[test]
fn automation_lanes_draw_under_their_track_beside_take_lanes() {
    let mut rig = Rig::new("look-automation");
    rig.record(0, 1.0, 3.0);
    rig.key(Key::T, Modifiers::NONE);
    let gain = rig.automate(0, "gain");
    let pan = rig.automate(1, "pan");
    for (lane, points) in [(gain, [(0.5, 0.0), (1.5, -12.0), (2.5, -3.0)]), (pan, [(1.0, -1.0), (2.0, 0.0), (3.0, 1.0)])] {
        for (t, v) in points {
            let args = serde_json::json!({ "lane": lane.to_string(), "seconds": t, "value": v });
            rig.app.session_mut().run("automation.add_point", args).unwrap();
        }
    }
    rig.frame(vec![], Modifiers::NONE);
    rig.look("window");
    rig.look_at("pan", rig.auto_row(pan).head.union(rig.auto_row(pan).rect));
    assert_eq!(rig.texts_in(rig.auto_row(gain).head), ["Gain", "0.0 dB"]);
    assert_eq!(rig.texts_in(rig.auto_row(pan).head), ["Pan", "L100"]);
    // The second track has no takes: its mode control has room on line 2.
    assert_eq!(rig.texts_in(rig.head(1).automation.unwrap()), ["read"]);
    // The first has its takes control there too, and the mode takes the format's place.
    let head = rig.head(0);
    rig.look_at("line-2-with-takes", head.rect);
    assert_eq!(head.format, None);
    assert_eq!(rig.texts_in(head.automation.unwrap()), ["read"]);
    assert!(head.automation.unwrap().right() + 4.0 <= head.takes.unwrap().left(), "{head:?}");
}

#[test]
fn the_foot_of_the_track_list_names_the_set_and_counts_what_is_hidden() {
    let names = ["a", "b", "c", "d", "e", "f"];
    let mut rig = Rig::with_tracks("look-hidden", &names);
    let ids: Vec<_> = rig.tracks().iter().map(|t| t.id).collect();
    for (n, title) in ["Drums", "Kick", "Snare", "Gtr L", "Gtr R", "Vox"].iter().enumerate() {
        rig.on_track(n, "track.rename", serde_json::json!({ "name": title }));
    }
    let run = |rig: &mut Rig, tracks: &[usize], action: &str| {
        rig.app.session_mut().view_mut().selection.tracks = tracks.iter().map(|n| ids[*n]).collect();
        let args =
            if action == "track.move_into" { serde_json::json!({ "parent": ids[0].to_string() }) } else { serde_json::json!({}) };
        rig.app.session_mut().run(action, args).unwrap();
    };
    run(&mut rig, &[1, 2], "track.move_into");
    run(&mut rig, &[5], "track.toggle_arm");
    run(&mut rig, &[0, 3], "set.save");
    run(&mut rig, &[2], "track.hide");
    rig.frame(vec![], Modifiers::NONE);
    let foot = rig.app.layout().foot.unwrap();
    let near = Rect::from_min_max(foot.left_top() - vec2(0.0, 30.0), foot.right_bottom() + vec2(60.0, 0.0));
    rig.look_at("foot", near);
    // The set's name above, so that a long one cannot push the count out of sight.
    assert_eq!(rig.texts_in(foot), ["Drums + Gtr L · changed", "3 hidden · 1 armed", "Show all"]);
}

/// A MIDI track with three takes and a comp across them, a note of the first held over
/// the first boundary, above an audio track comped the same way (C-7); once in each theme.
#[test]
fn a_midi_comp_draws_its_notes_as_they_play_beside_an_audio_comp() {
    for (test, settings) in [("look-midi-comp", None), ("look-midi-comp-light", Some("theme = \"light\"\n"))] {
        let paths = vec![wav(&format!("{test}-keys.wav")), wav(&format!("{test}-vocal.wav"))];
        let mut rig = Rig::open_with_files(test, paths, None, settings);
        crate::window::midi_takes::comp_midi(&mut rig, 0);
        // The audio track: its item on three take lanes, comped at the same places.
        let (track, item) = (rig.tracks()[1].id, rig.items(1)[0].id.to_string());
        let s = rig.app.session_mut();
        s.run("take.move_item", serde_json::json!({ "item": item, "lane": "new" })).unwrap();
        for _ in 0..2 {
            s.run("take.copy_item", serde_json::json!({ "item": item, "lane": "new" })).unwrap();
        }
        for (n, start, end) in [(2, 1.0, 2.0), (3, 2.0, 4.0)] {
            let lane = s.project().track(track).unwrap().lanes[n].id.to_string();
            s.run("comp.assign", serde_json::json!({ "lane": lane, "start": start, "end": end })).unwrap();
        }
        s.view_mut().takes_shown.insert(track);
        s.view_mut().selection = Default::default();
        rig.frame(vec![], Modifiers::NONE);
        let l = rig.app.layout();
        let both =
            Rect::from_min_max(rig.row_rect(0).min, eframe::egui::pos2(rig.at(4.4, 0, 0.0).x, l.lanes.top() + l.rows_height));
        rig.look_at("comps", both);
        let texts = rig.texts_in(both);
        for name in ["Main", "Take 2", "Take 3", "Take 4", "New take"] {
            assert_eq!(texts.iter().filter(|t| *t == name).count(), 2, "{name} on both tracks: {texts:?}");
        }
        // The MIDI comp's own row, closer: the held note ends on the boundary at 1 s.
        let comp = Rect::from_min_max(rig.at(0.0, 0, 0.0), rig.at(4.0, 0, 1.0)).expand(3.0);
        rig.look_at("midi-comp-row", comp);
    }
}
