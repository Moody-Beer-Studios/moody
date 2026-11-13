//! The mixer (X-1): strips, faders, pan, the fx chain, sends and meters.

use super::*;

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
fn the_monitor_fx_list_scrolls_to_its_last_fx_however_many_are_not_in_sight() {
    let mut rig = Rig::new("mixer-monitor-fx-more");
    for _ in 0..16 {
        rig.app.run_menu_with("monitor.add_fx", serde_json::json!({ "kind": "utility" }));
    }
    rig.open_mixer();
    let monitor = rig.mixer().monitor;
    // Enough out of sight that a row height off by two points loses one at the end.
    assert!(monitor.fx_hidden >= 5, "{} shown, {} more", monitor.fx.len(), monitor.fx_hidden);
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -10_000.0),
        modifiers: NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    };
    rig.move_to(monitor.fx_area.center(), NONE);
    rig.frame(vec![wheel], NONE);
    rig.frame(vec![], NONE);
    let scrolled = rig.mixer().monitor;
    let last = rig.app.monitor_fx().last().unwrap().id;
    assert_eq!(scrolled.fx_first, monitor.fx_hidden);
    assert_eq!(scrolled.fx.last().map(|(id, _)| *id), Some(last), "the last is in sight");
    assert_eq!(rig.mixer().scroll_x, 0.0);
}
