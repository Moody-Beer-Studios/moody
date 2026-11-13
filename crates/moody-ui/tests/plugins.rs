//! Plug-ins in the window: the palette offers the scanned ones, adding one puts it in the
//! selected track's chain, it is heard, and a save keeps its settings.

use eframe::egui::Key;
use moody_model::FxKind;
use moody_ui::{App, Options};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

mod rig;
use rig::*;

/// The test plug-in (`moody-test-clap`) as a bundle in `dir`, built by a cargo of its own
/// as `moody-plugins`' tests build it.
fn test_plugin(dir: &Path) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("test-clap");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let status = Command::new(cargo)
        .current_dir(&root)
        .args(["build", "--quiet", "-p", "moody-test-clap", "--target-dir"])
        .arg(&target)
        .status()
        .expect("cannot run cargo");
    assert!(status.success(), "the test plug-in did not build");
    let library =
        target.join("debug").join(format!("{}moody_test_clap{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX));
    let path = dir.join("moody-test.clap");
    if cfg!(target_os = "macos") {
        let macos = path.join("Contents").join("MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::copy(&library, macos.join("moody-test")).unwrap();
        let plist = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
             <key>CFBundleExecutable</key><string>moody-test</string>\
             <key>CFBundlePackageType</key><string>BNDL</string></dict></plist>\n";
        std::fs::write(path.join("Contents").join("Info.plist"), plist).unwrap();
    } else {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::copy(&library, &path).unwrap();
    }
    path
}

/// A window on the simulated device with the test plug-in installed and `wav` as a track.
/// The scan's cache is primed as a scan would leave it, so no helper process is needed.
fn window(test: &str) -> Rig {
    let home = scratch(&format!("{test}-home"));
    let bundle = test_plugin(&home.join("CLAP"));
    let found = moody_plugins::describe_bundle(&bundle).unwrap();
    moody_plugins::prime_cache(&home.join("Cache"), vec![(bundle, moody_plugins::Outcome::Plugins(found))]).unwrap();
    let options = Options {
        paths: vec![wav(&format!("{test}.wav"))],
        started: Instant::now(),
        audio: true,
        simulated: Some(moody_engine::Drive::Stepped),
        ideas_dir: home.join("Ideas"),
        cache_dir: home.join("Cache"),
        machine_path: home.join("settings.json"),
        settings_path: home.join("settings.toml"),
        themes_dir: home.join("themes"),
        keymap_path: home.join("keymap.toml"),
        plugin_dirs: vec![home.join("CLAP")],
    };
    let mut rig = Rig::with_app(test, App::new(options));
    let deadline = Instant::now() + std::time::Duration::from_secs(10);
    while rig.app.loading() > 0 || rig.tracks().is_empty() {
        assert!(Instant::now() < deadline, "the audio never finished loading");
        std::thread::sleep(std::time::Duration::from_millis(2));
        rig.frame(vec![], NONE);
    }
    rig.wait(0.1);
    rig
}

#[test]
fn the_palette_offers_scanned_plugins_and_adds_one_to_the_selected_track() {
    let mut rig = window("plugin-palette");
    rig.click(rig.header(0, 0.5), NONE);
    assert_eq!(rig.selected_tracks(), 1);
    rig.key(Key::K, CMD);
    rig.text("test gain");
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"effect:clap:moody.test.gain"));
    rig.wait(0.0);
    assert!(rig.shows("Add Test Gain (Moody)"), "{:?}", rig.texts());
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.palette(), None);
    let fx = rig.tracks()[0].props.fx.clone();
    assert_eq!(fx.len(), 1);
    assert!(matches!(&fx[0].kind, FxKind::Plugin { id, name, .. } if id == "moody.test.gain" && name == "Test Gain"));
    assert!(rig.app.message().is_empty(), "{}", rig.app.message());
    // Built-ins are offered the same way.
    rig.key(Key::K, CMD);
    rig.text("add utility");
    assert_eq!(rig.app.palette().unwrap().first(), Some(&"effect:utility"));
    rig.key(Key::Escape, NONE);
    // One undo step.
    rig.key(Key::Z, CMD);
    assert!(rig.tracks()[0].props.fx.is_empty());
}

#[test]
fn a_plugin_added_in_the_window_is_heard_and_saved_with_its_settings() {
    let mut rig = window("plugin-heard");
    rig.click(rig.header(0, 0.5), NONE);
    rig.key(Key::K, CMD);
    rig.text("test gain");
    rig.key(Key::Enter, NONE);
    rig.wait(0.05);
    let id = rig.tracks()[0].props.fx[0].id;
    assert!(rig.app.plugins().is_running(id), "the engine made it with the window's factory");
    let peak = |s: &[f32]| s.iter().fold(0f32, |m, x| m.max(x.abs()));
    let listen = |rig: &mut Rig| {
        rig.playhead_to(0.0);
        rig.key(Key::Space, NONE);
        let heard = rig.listen(0.5);
        rig.key(Key::Space, NONE);
        peak(&heard)
    };
    let before = listen(&mut rig);
    rig.app.save();
    assert!(!rig.app.session().dirty());
    rig.app.plugins_mut().set_param(id, 0, 0.5);
    rig.wait(0.05);
    assert!(rig.app.session().dirty(), "new settings are a change to save");
    let after = listen(&mut rig);
    assert!(before > 0.5 && (after / before - 0.5).abs() < 0.01, "{before} then {after}");
    rig.app.save();
    let store = rig.app.store().unwrap().clone();
    let text = std::fs::read_to_string(store.document()).unwrap();
    let (_, project) = moody_core::Store::open(store.dir()).unwrap();
    let kind = &project.compositions[0].tracks[0].props.fx[0].kind;
    let state = kind.plugin_state().unwrap().unwrap();
    // The test plug-in's state is a tag and its gain.
    assert_eq!(&state[4..], 0.5f64.to_le_bytes(), "{text}");
    assert!(!rig.app.session().dirty());
}
