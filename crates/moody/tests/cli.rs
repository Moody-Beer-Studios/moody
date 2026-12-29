//! What `moody` says about itself: help and version, which never open a window.

use std::process::{Command, Output};

fn moody(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_moody")).args(args).output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn help_and_h_list_every_command_and_open_no_window() {
    for flag in ["--help", "-h", "help"] {
        let o = moody(&[flag]);
        assert!(o.status.success(), "{flag}: {o:?}");
        let text = out(&o);
        assert!(text.starts_with("usage: moody"), "{flag}: {text}");
        for command in [
            "render PROJECT",
            "mcp PROJECT",
            "import-reaper SONG.rpp",
            "compare OLDER NEWER",
            "setlist SHOW",
            "--version",
            "MOODY_DEVICE",
        ] {
            assert!(text.contains(command), "{flag} lacks {command}: {text}");
        }
    }
}

#[test]
fn each_command_prints_its_own_help_either_way_round() {
    for (command, usage) in [
        ("render", "usage: moody render"),
        ("mcp", "usage: moody mcp"),
        ("import-reaper", "usage: moody import-reaper"),
        ("compare", "usage: moody compare"),
        ("setlist", "usage: moody setlist"),
    ] {
        for args in [vec![command, "--help"], vec![command, "-h"], vec!["help", command]] {
            let o = moody(&args);
            assert!(o.status.success(), "{args:?}: {o:?}");
            assert!(out(&o).starts_with(usage), "{args:?}: {}", out(&o));
        }
    }
}

#[test]
fn version_prints_the_version() {
    for flag in ["--version", "-V"] {
        let o = moody(&[flag]);
        assert!(o.status.success());
        assert_eq!(out(&o), format!("moody {}\n", env!("CARGO_PKG_VERSION")));
    }
}

#[test]
fn an_unknown_option_or_command_to_help_is_refused_with_the_help() {
    for args in [vec!["--nonsense"], vec!["help", "nonsense"]] {
        let o = moody(&args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.starts_with("moody: no option or command") && err.contains("usage: moody"), "{args:?}: {err}");
    }
}

#[test]
fn compare_says_what_a_version_changed_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = moody_model::Project::new();
    project.tracks.push(moody_model::Track::new("Bass"));
    let store = moody_core::Store::create(&dir.path().join("Song")).unwrap();
    store.save(&project).unwrap();
    let mut newer = project.clone();
    newer.tracks[0].props.gain_db = -2.0;
    let (next, _) = store.copy_to(&store.next_version(), &newer).unwrap();
    let (a, b) = (store.dir().display().to_string(), next.dir().display().to_string());
    let documents = || [&store, &next].map(|s| std::fs::read(s.document()).unwrap());
    let before = documents();
    let o = moody(&["compare", &a, &b]);
    assert!(o.status.success(), "{o:?}");
    assert_eq!(out(&o), "Mix\n  Bass: Fader down 2 dB: 0.0 → −2.0\n");
    assert_eq!(out(&moody(&["compare", &a, &a])), "Song and Song are the same.\n");
    assert_eq!(documents(), before);
    assert_eq!(moody(&["compare", &a]).status.code(), Some(2));
    assert_eq!(moody(&["compare", &a, "/nowhere"]).status.code(), Some(1));
}
