//! `moody import-reaper` as a user runs it: the built binary on moody-reaper's fixtures,
//! read where they are, into a project in a temporary folder.

use moody_core::Store;
use moody_engine::{Audio, freeze};
use std::path::Path;
use std::process::Command;

#[test]
fn a_track_frozen_in_reaper_is_frozen_on_reapers_render_with_its_items_and_fx_kept() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../moody-reaper/tests/files/reaper");
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("song");
    let o = Command::new(env!("CARGO_BIN_EXE_moody"))
        .arg("import-reaper")
        .arg(fixtures.join("song.rpp"))
        .arg(&folder)
        .output()
        .unwrap();
    assert!(o.status.success(), "{o:?}");
    let report = String::from_utf8_lossy(&o.stdout);
    assert!(!report.contains("Frozen track is frozen"), "{report}");

    let (store, project) = Store::open(&folder.join("song.moody")).unwrap();
    let t = project.all_tracks().into_iter().find(|t| t.props.name == "Frozen track").unwrap();
    let f = t.props.freeze.as_ref().expect("frozen");
    // Keyed as Moody keys its own freezes: the track plays its file, not live.
    assert_eq!(f.key, freeze::key(&project, t));
    assert_eq!(t.props.fx.len(), 1);
    assert_eq!(t.items().map(|i| i.start).collect::<Vec<_>>(), [7.0]);

    // Reaper's render starts with the item; Moody's file starts with the song.
    let render = Audio::load_wav(&fixtures.join("Audio/frozen-track.wav")).unwrap();
    let file = Audio::load_wav(&freeze::path(&store.freeze_dir(), f.id)).unwrap();
    let at = 7 * render.rate as usize;
    assert_eq!(file.rate, render.rate);
    assert!(file.channels[0][..at].iter().all(|x| *x == 0.0));
    assert_eq!(file.channels[0][at..], render.channels[0][..]);
    assert_eq!(file.channels[1][at..], render.channels[1][..]);
}
