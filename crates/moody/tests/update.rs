//! An update as Restart now does it, by the real binary: installed under a `~/.local` of its own,
//! handed a release's tarball, and replaced. (macOS: `packaging/macos/package.sh`, on the signed app.)
#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// Waits until `done`, at most half a minute.
fn until(what: &str, done: impl Fn() -> bool) {
    let since = Instant::now();
    while !done() {
        assert!(since.elapsed() < Duration::from_secs(30), "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A `~/.local` with the real binary in it, and the tarball of a version that is a script.
fn installed(root: &Path) {
    let local = root.join(".local");
    fs::create_dir_all(local.join("bin")).unwrap();
    fs::create_dir_all(local.join("share/applications")).unwrap();
    fs::write(local.join("share/applications/moody.desktop"), "").unwrap();
    fs::copy(env!("CARGO_BIN_EXE_moody"), local.join("bin/moody")).unwrap();
    let new = root.join("pack/moody-new/bin");
    fs::create_dir_all(&new).unwrap();
    fs::write(new.join("moody"), "#!/bin/sh\necho started >\"$HOME/started\"\n").unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(new.join("moody"), mode).unwrap();
    let mut tar = Command::new("tar");
    tar.arg("-czf").arg(root.join("update.tar.gz")).arg("-C").arg(root.join("pack")).arg("moody-new");
    assert!(tar.status().unwrap().success());
}

fn moody(root: &Path) -> Command {
    let mut command = Command::new(root.join(".local/bin/moody"));
    command.env("HOME", root).env("XDG_CACHE_HOME", root.join("cache"));
    command
}

#[test]
fn moody_hands_an_update_over_and_is_replaced_once_it_has_quit() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    installed(root);
    let file = root.join("update.tar.gz");
    let out = moody(root).arg("--try-update").arg(&file).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    until("the helper never finished", || !file.exists());
    assert!(fs::read(root.join(".local/bin/moody")).unwrap().starts_with(b"#!/bin/sh"));
}

#[test]
fn the_helper_starts_the_new_version_when_asked() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    installed(root);
    let helper = root.join("helper");
    fs::copy(root.join(".local/bin/moody"), &helper).unwrap();
    let status = Command::new(&helper)
        .env("HOME", root)
        .env("XDG_CACHE_HOME", root.join("cache"))
        .arg("--apply-update")
        .arg(root.join("update.tar.gz"))
        .arg("--into")
        .arg(root.join(".local/bin/moody"))
        .arg("--restart")
        .status()
        .unwrap();
    assert!(status.success());
    until("the new version never started", || root.join("started").exists());
}

#[test]
fn an_update_that_cannot_be_unpacked_leaves_the_old_version_and_says_why_later() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    installed(root);
    let file = root.join("update.tar.gz");
    fs::write(&file, "not a tarball").unwrap();
    assert!(moody(root).arg("--try-update").arg(&file).status().unwrap().success(), "the helper itself runs");
    until("the helper never finished", || !file.exists());
    assert_eq!(
        fs::metadata(root.join(".local/bin/moody")).unwrap().len(),
        fs::metadata(env!("CARGO_BIN_EXE_moody")).unwrap().len()
    );
    let state = fs::read_to_string(root.join("cache/moody/update/state.json")).unwrap();
    assert!(state.contains("tar failed"), "{state}");
}
