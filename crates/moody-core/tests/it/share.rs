//! A song packed for someone else: everything it plays in one `.zip`, checked by opening it
//! away from the project, which is only read.

use crate::scratch;
use moody_core::share::{Needed, Pack, Printed, Progress, READ_ME, Stopped, free_place, read_me};
use moody_core::{Store, zip};
use moody_model::*;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

fn file(path: &Path, bytes: &[u8]) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
    path.to_path_buf()
}

/// A name that Windows refuses, where there can be one.
const HALL: &str = if cfg!(windows) { "Hall- big.wav" } else { "Hall: big.wav" };

/// "Night Bus" with a recording of its own, two of one name from outside it, a response the
/// reverb plays from outside, a source nothing plays and a recording the document forgot.
fn song(dir: &Path) -> (Store, Project) {
    let store = Store::create(&dir.join("mine").join("Night Bus")).unwrap();
    let mut project = Project::new();
    let guitar = Track::new("Guitar");
    let (track, lane) = (guitar.id, guitar.lanes[0].id);
    let slot = TrackSlot { parent: Parent::Root, index: 0 };
    Op::InsertTrack { slot, track: guitar }.apply(&mut project).unwrap();
    let files = [
        file(&store.audio_dir().join("Take 1.wav"), b"one"),
        file(&dir.join("Desktop").join("Take 1.wav"), b"two"),
        file(&dir.join("Downloads").join("take 1.wav"), b"three"),
        file(&store.audio_dir().join("Left out.wav"), b"spare"),
    ];
    for (n, path) in files.iter().enumerate() {
        let hash = moody_analysis::content_hash(path).unwrap();
        let source = Source { id: SourceId::new(), path: store.source_path(path), hash, rate: 48_000, channels: 1, frames: 1 };
        let item = Item::new(source.id, n as f64, 1.0, 0.0);
        Op::AddSource(source).apply(&mut project).unwrap();
        if n < 3 {
            Op::InsertItem { lane, item }.apply(&mut project).unwrap();
        }
    }
    file(&store.audio_dir().join("Forgotten.wav"), b"forgotten");
    let hall = file(&dir.join("Impulses").join(HALL), b"hall");
    let kind = FxKind::Builtin { name: "convolution".into(), version: 1, params: BTreeMap::new() };
    let reverb = FxSlot { file: Some(hall.to_string_lossy().into_owned()), ..FxSlot::new(kind) };
    let mut props = project.track(track).unwrap().props.clone();
    props.fx = vec![reverb];
    props.freeze = Some(Freeze::new(SourceId::new(), "key"));
    Op::SetTrack { id: track, props }.apply(&mut project).unwrap();
    store.save(&project).unwrap();
    fs::write(store.comments_file(), "").unwrap();
    file(&store.dir().join("presets").join("render").join("Mix.toml"), b"sources = ['master']\nranges = ['song']\n");
    (store, project)
}

/// Every file under `dir` with what is in it.
fn all(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, from: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for path in fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if path.is_dir() {
                walk(&path, from, out);
            } else {
                let name = path.strip_prefix(from).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn a_shared_song_opens_whole_in_another_home_with_the_originals_gone_and_the_project_is_as_it_was() {
    let dir = scratch("share-whole");
    let (store, project) = song(&dir);
    let before = all(&dir);
    let pack = Pack::of(&store, &project, &HashSet::new(), false);
    assert_eq!((pack.recordings.files, pack.fx.files, pack.outside, pack.spare.files), (3, 1, 3, 2));
    assert!(pack.lost.is_empty());
    let zip = free_place(&dir.join("out"), &pack.name);
    let progress = Progress::default();
    assert_eq!(pack.make(&zip, "the list", &progress).unwrap(), []);
    assert_eq!(progress.fraction(), 1.0);
    assert!(all(&dir.join("out")).keys().eq(["Night Bus.zip"]), "nothing is left beside it");
    let mut now = all(&dir);
    now.remove("out/Night Bus.zip");
    assert_eq!(now, before, "the project and the files it uses are only read");
    assert_eq!(free_place(&dir.join("out"), &pack.name).file_name().unwrap(), "Night Bus 2.zip");

    // The other's computer: nothing of ours is there.
    let other = scratch("share-whole-other");
    fs::rename(&zip, other.join("song.zip")).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    zip::unpack(&other.join("song.zip"), &other, &mut |_| true).unwrap();
    let (theirs, opened) = Store::open(&other.join("Night Bus")).unwrap();
    assert_eq!(fs::read(theirs.dir().join(READ_ME)).unwrap(), b"the list");
    let played: Vec<(String, Vec<u8>)> =
        opened.sources.iter().map(|s| (s.path.clone(), fs::read(theirs.resolve(&s.path)).unwrap())).collect();
    let want = [("audio/Take 1.wav", "one"), ("audio/Take 1 2.wav", "two"), ("audio/take 1 3.wav", "three")];
    assert_eq!(played, want.map(|(p, b)| (p.to_string(), b.as_bytes().to_vec())), "what nothing plays stays out");
    let track = &opened.tracks[0];
    assert_eq!(track.props.fx[0].file.as_deref(), Some("files/Hall- big.wav"), "a name every system takes");
    assert_eq!(fs::read(theirs.dir().join("files/Hall- big.wav")).unwrap(), b"hall");
    assert!(track.props.freeze.is_none() && theirs.dir().join("presets/render/Mix.toml").is_file());
    assert!(theirs.comments_file().is_file());
    assert!(!opened.to_json().contains(&*dir.to_string_lossy()), "no path of ours is in it");
    // Its tracks, items and settings are the same ones.
    assert_eq!(track.id, project.tracks[0].id);
    assert_eq!(track.lanes, project.tracks[0].lanes);
    assert_eq!(opened.props, project.props);
}

#[test]
fn recordings_nothing_plays_go_along_when_asked() {
    let dir = scratch("share-spare");
    let (store, project) = song(&dir);
    let (without, with) = (Pack::of(&store, &project, &HashSet::new(), false), Pack::of(&store, &project, &HashSet::new(), true));
    assert_eq!(with.bytes(), without.bytes() + without.spare.bytes + (with.song - without.song));
    let zip = dir.join("all.zip");
    with.make(&zip, "", &Progress::default()).unwrap();
    zip::unpack(&zip, &dir.join("there"), &mut |_| true).unwrap();
    let there = all(&dir.join("there"));
    assert_eq!(there["Night Bus/audio/Left out.wav"], b"spare");
    assert_eq!(there["Night Bus/audio/Forgotten.wav"], b"forgotten");
    assert_eq!(Store::open(&dir.join("there").join("Night Bus")).unwrap().1.sources.len(), 4);
}

#[test]
fn what_is_missing_or_not_what_it_was_is_named_and_the_rest_goes() {
    let dir = scratch("share-lost");
    let (store, project) = song(&dir);
    fs::remove_file(dir.join("Desktop").join("Take 1.wav")).unwrap();
    fs::remove_file(dir.join("Impulses").join(HALL)).unwrap();
    // Written over since it was recorded.
    fs::write(dir.join("Downloads").join("take 1.wav"), b"other").unwrap();
    let pack = Pack::of(&store, &project, &HashSet::new(), false);
    let lost: Vec<(&str, &[String])> = pack.lost.iter().map(|l| (l.name.as_str(), &l.on[..])).collect();
    assert_eq!(lost, [("Take 1.wav", &["Guitar".to_string()][..]), (HALL, &["Guitar".to_string()][..])]);
    let lacks = pack.make(&dir.join("song.zip"), "", &Progress::default()).unwrap();
    let lacks: Vec<&str> = lacks.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(lacks, ["Take 1.wav", "take 1.wav", HALL], "by the names they have here");
    // Known not to be what was recorded, it is lost from the start.
    let offline = [project.sources[2].id].into();
    assert_eq!(Pack::of(&store, &project, &offline, false).lost.len(), 3);
}

#[test]
fn a_copy_that_is_cancelled_or_cannot_be_read_leaves_nothing() {
    let dir = scratch("share-stop");
    let (store, project) = song(&dir);
    let pack = Pack::of(&store, &project, &HashSet::new(), false);
    let out = dir.join("out");
    let progress = Progress::default();
    progress.cancel.store(true, Relaxed);
    assert!(matches!(pack.make(&out.join("song.zip"), "", &progress), Err(Stopped::Cancelled)));
    assert!(all(&out).is_empty());
    fs::remove_file(dir.join("Desktop").join("Take 1.wav")).unwrap();
    let Err(Stopped::Failed(why)) = pack.make(&out.join("song.zip"), "", &Progress::default()) else { panic!("it was made") };
    assert!(why.contains("Take 1.wav"), "{why}");
    assert!(all(&out).is_empty());
}

#[test]
fn a_damaged_archive_is_not_unpacked_as_whole() {
    let dir = scratch("share-damaged");
    let (store, project) = song(&dir);
    let zip = dir.join("song.zip");
    Pack::of(&store, &project, &HashSet::new(), false).make(&zip, "", &Progress::default()).unwrap();
    let mut bytes = fs::read(&zip).unwrap();
    let at = bytes.windows(4).position(|w| w == b"hall").unwrap();
    bytes[at] = b'b';
    fs::write(&zip, &bytes).unwrap();
    let why = zip::unpack(&zip, &dir.join("there"), &mut |_| true).unwrap_err().to_string();
    assert!(why.contains("Hall- big.wav is damaged"), "{why}");
    fs::write(&zip, &bytes[..bytes.len() / 2]).unwrap();
    assert!(zip::unpack(&zip, &dir.join("there"), &mut |_| true).is_err());
}

#[test]
fn the_list_for_the_other_names_the_plugins_their_versions_and_what_is_missing() {
    let needed =
        [Needed { name: "Helix Native".into(), version: "3.80 · VST3".into(), on: vec!["Guitar L".into(), "Guitar R".into()] }];
    let text = read_me("Night Bus", &needed, &[], false);
    assert!(text.contains("open Night Bus.moody in Moody"));
    assert!(text.contains("- Helix Native (3.80 · VST3), on Guitar L, Guitar R\n") && !text.contains("Missing"));
    assert!(read_me("Night Bus", &[], &[], false).contains("It needs no plug-ins but Moody's own"));
}

#[test]
fn printed_tracks_go_along_and_a_new_print_takes_the_place_of_the_one_before() {
    let dir = scratch("share-prints");
    let (store, mut project) = song(&dir);
    let track = project.tracks[0].id;
    let print = |id: SourceId, key: &str| Print { audio: Freeze::new(id, key), plays: Plays::Print };
    // What a print goes by differs in the copy, where the reverb's file has another name.
    let key = |project: &Project, track: &Track| format!("{}-{}", track.props.name, project.fx_files()[0].path);
    let (old, new) = (SourceId::new(), SourceId::new());
    let own = key(&project, &project.tracks[0]);
    project.tracks[0].props.print = Some(print(old, &own));
    let gone = Pack::of(&store, &project, &HashSet::new(), false);
    assert_eq!(gone.prints.files, 0, "one whose file is gone is no print");
    let there = file(&store.prints_dir().join(format!("{old}.wav")), b"old print");

    let open = |pack: &Pack, name: &str| {
        let zip = dir.join(format!("{name}.zip"));
        assert_eq!(pack.make(&zip, "", &Progress::default()).unwrap(), []);
        zip::unpack(&zip, &dir.join(name), &mut |_| true).unwrap();
        Store::open(&dir.join(name).join("Night Bus")).unwrap()
    };
    let kept = Pack::of(&store, &project, &HashSet::new(), false).with_prints(&project, &[], &key);
    assert_eq!((kept.prints.files, kept.prints.bytes), (1, 9));
    let (at, theirs) = open(&kept, "kept");
    let now = theirs.tracks[0].props.print.clone().unwrap();
    assert_eq!((now.audio.id, now.plays), (old, Plays::Print));
    assert_eq!(now.audio.key, key(&theirs, &theirs.tracks[0]), "up to date there as it was here");
    assert_ne!(now.audio.key, own);
    assert_eq!(fs::read(at.prints_dir().join(format!("{old}.wav"))).unwrap(), b"old print");

    let made = file(&dir.join("made").join("a.wav"), b"new");
    let made = [Printed { track, audio: Freeze::new(new, ""), files: vec![made] }];
    let printed = Pack::of(&store, &project, &HashSet::new(), false).with_prints(&project, &made, &key);
    assert_eq!((printed.prints.files, printed.prints.bytes), (1, 3));
    let (at, theirs) = open(&printed, "printed");
    let now = theirs.tracks[0].props.print.clone().unwrap();
    assert_eq!((now.audio.id, now.plays), (new, Plays::Auto));
    assert_eq!(fs::read_dir(at.prints_dir()).unwrap().count(), 1);
    assert!(there.is_file() && project.tracks[0].props.print.as_ref().unwrap().audio.id == old, "the project is as it was");
}
