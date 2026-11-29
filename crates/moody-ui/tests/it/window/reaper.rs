//! Bringing a REAPER user's keys over.

use super::*;
use serde_json::json;

/// What REAPER 7.86's script writes with its factory keys.
fn factory() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/reaper/factory-7.86.txt")
}

#[test]
fn reaper_s_keys_come_over_and_what_does_not_is_reported() {
    let test = "reaper-keys";
    let mut rig = Rig::open_with_files(test, vec![wav("reaper-keys-one.wav")], None, None);
    rig.app.run_menu_with("keymap.from_reaper", json!({ "path": factory().to_string_lossy() }));
    let message = rig.app.message().to_string();
    let report = std::fs::read_to_string(Rig::keymap_path(test).with_file_name("from-reaper.txt")).unwrap();
    // How many depends on the system: a Mac's Control is a key of its own only on a Mac.
    assert!(message.starts_with("From REAPER: ") && message.ends_with("(see from-reaper.txt)"), "{message}");
    assert_eq!(rig.app.keymap_problems(), [""; 0]);
    // REAPER's keys where Moody's differ: R repeats, ⌘R records, M adds a marker.
    let key = |id: &str| rig.app.shortcut(id);
    let cmd = if cfg!(target_os = "macos") { "⌘R" } else { "Ctrl+R" };
    assert_eq!(key("transport.toggle_record").as_deref(), Some(cmd));
    assert_eq!(key("transport.toggle_loop").as_deref(), Some("R"));
    assert_eq!(key("marker.add").as_deref(), Some("M"));
    // What is the same already is not written again, and what is left says why.
    assert!(
        report.contains("Ctrl+T: Track: Insert new track → track.add")
            || report.contains("⌘T: Track: Insert new track → track.add"),
        "{report}"
    );
    assert!(report.contains("Y: Take: Activate take under mouse — Moody has no action like it yet"), "{report}");
    let file = std::fs::read_to_string(Rig::keymap_path(test)).unwrap();
    assert!(!file.contains("\"edit.undo\""), "{file}");

    // R now repeats, where it was Moody's record key: with no range there is nothing to loop.
    rig.key(Key::R, NONE);
    assert_eq!(rig.app.message(), "no range to loop");
}
