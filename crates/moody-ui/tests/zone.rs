//! The lower zone keeps to its room (DESIGN §3): every panel lays out inside the zone at
//! its default height and at its least, scrolls what does not fit a whole line at a time,
//! and draws no text that an edge cuts. And the mixer's detail column (DESIGN §11): one
//! thing open in it at a time, beside the master, the strips giving up width to it.

mod rig;
use eframe::egui::{Key, vec2};
use moody_engine::SimSpec;
use rig::*;
use serde_json::json;

/// Fails when the zone, as it is now and at its least, draws text cut by an edge.
fn keeps_to_its_room(rig: &mut Rig, what: &str) {
    rig.frame(vec![], NONE);
    let cut = rig.texts_cut_in_lower_zone();
    assert!(cut.is_empty(), "{what}, at {} high: {cut:#?}", rig.app.lower_zone().unwrap().height());
    let tall = rig.app.lower_zone().unwrap().height();
    rig.shortest_lower_zone();
    let short = rig.app.lower_zone().unwrap().height();
    assert!(short < tall, "{what}: the zone did not get shorter");
    let cut = rig.texts_cut_in_lower_zone();
    assert!(cut.is_empty(), "{what}, at its least ({short} high): {cut:#?}");
    // A double click on the top edge gives the zone its height back.
    let zone = rig.app.lower_zone().unwrap();
    rig.double_click(zone.center_top() + vec2(0.0, 2.0));
    rig.frame(vec![], NONE);
    assert_eq!(rig.app.lower_zone().unwrap().height(), tall, "{what}");
}

/// Runs `action` with `args` on track `row` and lets a frame pass.
fn run(rig: &mut Rig, row: usize, action: &str, args: serde_json::Value) {
    let id = rig.track_ids()[row];
    rig.app.session_mut().view_mut().selection.tracks = [id].into();
    rig.app.session_mut().run(action, args).unwrap();
    rig.frame(vec![], NONE);
}

/// A project of six tracks, one with a long name, fx and sends on them, fx on the master
/// and the monitors, the test plug-ins installed and the simulated device running.
fn busy_project(test: &str) -> Rig {
    let mut rig = Rig::with_plugins(test, true, None);
    for name in ["Bass", "Drums", "A lead vocal with a name far too long for a strip", "Keys", "Room"] {
        run(&mut rig, 0, "track.add", json!({ "name": name }));
    }
    for kind in ["eq", "compressor", "clap:moody.test.many", "utility", "utility", "reverb"] {
        run(&mut rig, 0, "fx.add", json!({ "kind": kind }));
    }
    run(&mut rig, 1, "fx.add", json!({ "kind": "eq" }));
    let ids = rig.track_ids();
    for to in &ids[2..5] {
        run(&mut rig, 1, "send.add", json!({ "to": to.to_string() }));
    }
    rig.app.session_mut().run("fx.add", json!({ "kind": "limiter", "track": "master" })).unwrap();
    for kind in ["eq", "utility", "utility", "analyser"] {
        rig.app.run_menu_with("monitor.add_fx", json!({ "kind": kind }));
    }
    rig.wait(0.05);
    rig.loaded();
    rig
}

#[test]
fn every_panel_of_the_lower_zone_keeps_its_text_inside_the_zone_at_any_height() {
    let mut rig = busy_project("zone-panels");
    rig.open_mixer();
    keeps_to_its_room(&mut rig, "the mixer");
    // Each kind of panel in the detail column: a built-in with a picture, one with rows, a
    // plug-in's parameters, and a monitor fx.
    let chain: Vec<_> = rig.tracks()[0].props.fx.iter().map(|s| s.id).collect();
    for (what, fx) in [("an EQ", chain[0]), ("a compressor", chain[1]), ("a plug-in", chain[2])] {
        let row = rig.strip(0).fx.iter().find(|(id, _)| *id == fx).expect("the fx is in sight").1;
        rig.click(row.center(), NONE);
        rig.wait(0.05);
        assert_eq!(rig.app.open_fx(), Some(fx), "{what}");
        keeps_to_its_room(&mut rig, what);
    }
    let row = rig.mixer().monitor.fx[0].1;
    rig.click(row.center(), NONE);
    assert_eq!(rig.app.open_fx(), Some(rig.app.monitor_fx()[0].id));
    keeps_to_its_room(&mut rig, "a monitor fx");
    rig.key(Key::Escape, NONE);

    // Every track and the master ticked for the whole song: a file each.
    rig.app.run_menu("render.panel");
    rig.frame(vec![], NONE);
    let song = rig.app.render_layout().unwrap().column(moody_engine::render::Range::Song).unwrap();
    rig.click(song.center(), NONE);
    rig.app.run_menu("render.start");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while rig.app.rendering() {
        assert!(std::time::Instant::now() < deadline, "the render never ended");
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.frame(vec![], NONE);
    }
    assert!(rig.app.render_shown());
    keeps_to_its_room(&mut rig, "the Render panel with a render done");

    rig.app.run_menu("click.toggle");
    rig.app.run_menu("click.panel");
    assert!(rig.app.click_shown());
    keeps_to_its_room(&mut rig, "the Click panel");

    rig.app.run_menu("media.panel");
    assert!(rig.app.media_shown());
    keeps_to_its_room(&mut rig, "the Media panel");

    // Devices, enough of them that the lists scroll.
    let mut devices = vec![SimSpec::new("Speakers", 2, 2), SimSpec::new("Helix", 8, 8)];
    devices.extend((1..10).map(|n| SimSpec::new(&format!("Interface number {n} with a long name"), 2, 2)));
    let mut rig = Rig::with_devices("zone-audio", vec![wav("zone-audio.wav")], devices);
    rig.app.run_menu("audio.panel");
    keeps_to_its_room(&mut rig, "the Audio panel");
}

#[test]
fn whatever_opens_in_the_detail_column_stands_beside_the_master_and_no_strip_is_covered() {
    let mut rig = busy_project("zone-column");
    rig.open_mixer();
    let chain: Vec<_> = rig.tracks()[0].props.fx.iter().map(|s| s.id).collect();
    let monitor = rig.app.monitor_fx()[0].id;
    let master = rig.master().rect;
    let mut widths = Vec::new();
    for (n, fx) in [chain[0], chain[2], monitor].into_iter().enumerate() {
        let row = match n {
            2 => rig.mixer().monitor.fx[0].1,
            _ => rig.strip(0).fx.iter().find(|(id, _)| *id == fx).unwrap().1,
        };
        rig.click(row.center(), NONE);
        rig.wait(0.05);
        // One at a time: opening another replaces it.
        assert_eq!(rig.app.open_fx(), Some(fx));
        let mixer = rig.mixer();
        let column = mixer.params.as_ref().expect("the column is open").rect;
        assert_eq!(rig.master().rect, master, "the master stays where it was");
        assert!(column.right() < master.left() && column.right() > master.left() - 8.0, "{column:?}");
        for strip in mixer.strips.iter().filter(|s| s.track.is_some() && s.shown) {
            assert!(!strip.rect.intersects(column) && strip.rect.right() <= mixer.area.right(), "{:?}", strip.rect);
        }
        // The strip whose fx is open is in sight beside it.
        if n < 2 {
            assert!(rig.strip(0).shown);
        }
        widths.push(column.width());
    }
    assert!(widths[0] > widths[1], "the EQ's picture wants more room than a list: {widths:?}");
    rig.key(Key::Escape, NONE);
    assert!(rig.mixer().params.is_none());
}

#[test]
fn a_short_zone_folds_the_sends_drops_the_eq_thumbnail_and_shrinks_the_fx_lists_alike() {
    let mut rig = busy_project("zone-short");
    rig.open_mixer();
    let tall = rig.strip(1);
    rig.shortest_lower_zone();
    let strips = rig.mixer().strips;
    let short = rig.strip(1);
    assert!(short.sends.is_empty() && short.sends_summary.is_some(), "{short:?}");
    assert_eq!(rig.texts_in(short.sends_summary.unwrap()), ["3 sends"]);
    assert!(!short.eq.is_positive() && tall.fader.height() > short.fader.height());
    assert!(short.fader.height() >= 70.0 - 0.01, "{:?}", short.fader);
    // All strips alike, so that they line up.
    for strip in &strips {
        let dx = vec2(strip.rect.left() - strips[0].rect.left(), 0.0);
        assert_eq!((strip.fx_area, strip.fader.top()), (strips[0].fx_area.translate(dx), strips[0].fader.top()));
        assert!(strip.fx_area.height() >= 2.0 * 18.0 - 0.01);
    }
    // Its "+" still adds a send.
    rig.click(short.send_add.unwrap().center(), NONE);
    assert!(rig.app.palette().is_some(), "the palette asks where to");
    rig.key(Key::Escape, NONE);
}
