use moody_core::{Session, Store, new_idea_dir};
use moody_model::*;
use std::fs;
use std::path::{Path, PathBuf};

/// An empty folder for one test, inside Cargo's temp folder.
fn scratch(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::canonicalize(dir).unwrap()
}

fn sample(store: &Store) -> Project {
    let mut project = Project::new();
    let root = Parent::Composition(project.compositions[0].id);
    let recording = store.audio_dir().join("Guitar 1.wav");
    let sources = [store.source_path(&recording), store.source_path(Path::new("/Volumes/Samples/kick.wav"))];
    let track = Track::new("Guitar");
    let lane = track.lanes[0].id;
    Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track }.apply(&mut project).unwrap();
    for (n, path) in sources.into_iter().enumerate() {
        let source = Source { id: SourceId::new(), path, hash: format!("h{n}"), rate: 48_000, channels: 1, frames: 96_000 };
        let item = Item::new(source.id, n as f64 * 2.0, 2.0, 0.0);
        Op::AddSource(source).apply(&mut project).unwrap();
        Op::InsertItem { lane, item }.apply(&mut project).unwrap();
    }
    project
}

#[test]
fn a_project_round_trips_through_its_folder() {
    let dir = scratch("round-trip").join("Night Bus");
    let store = Store::create(&dir).unwrap();
    assert!(store.audio_dir().is_dir());
    assert!(!Store::is_project(&dir), "a folder without a document is not a project yet");
    let project = sample(&store);
    store.save(&project).unwrap();
    assert_eq!(store.document(), dir.join("Night Bus.moody"));
    assert!(Store::is_project(&dir) && Store::is_project(&store.document()) && !Store::is_project(&store.audio_dir()));

    // Opened by folder or by document, it is the same project.
    for path in [dir.clone(), store.document()] {
        let (opened, read) = Store::open(&path).unwrap();
        assert_eq!((opened.dir(), opened.name().as_str()), (dir.as_path(), "Night Bus"));
        assert_eq!(read, project);
    }
    // Saving again changes nothing on disk, and leaves no scratch file behind.
    let before = fs::read(store.document()).unwrap();
    store.save(&project).unwrap();
    assert_eq!(fs::read(store.document()).unwrap(), before);
    let mut names: Vec<String> =
        fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    names.sort();
    assert_eq!(names, ["Night Bus.moody", "audio"]);
    assert!(Store::create(&dir).is_err(), "a project is never created over another");
}

#[test]
fn recordings_are_stored_relative_and_survive_moving_the_folder() {
    let root = scratch("move");
    let store = Store::create(&root.join("Song")).unwrap();
    let project = sample(&store);
    assert_eq!(project.sources[0].path, "audio/Guitar 1.wav");
    assert_eq!(project.sources[1].path, "/Volumes/Samples/kick.wav");
    store.save(&project).unwrap();

    fs::rename(root.join("Song"), root.join("Song (final)")).unwrap();
    let (moved, read) = Store::open(&root.join("Song (final)")).unwrap();
    assert_eq!(read, project, "the document is found although the folder has a new name");
    assert_eq!(moved.resolve(&read.sources[0].path), root.join("Song (final)/audio/Guitar 1.wav"));
    assert_eq!(moved.resolve(&read.sources[1].path), Path::new("/Volumes/Samples/kick.wav"));
}

#[test]
fn opening_reports_what_is_wrong() {
    let dir = scratch("broken");
    assert!(Store::open(&dir).unwrap_err().to_string().contains("holds no project"));
    fs::write(dir.join("broken.moody"), "{ not json").unwrap();
    assert!(Store::open(&dir).unwrap_err().to_string().contains("broken.moody"));
    assert!(Store::open(&dir.join("missing.moody")).is_err());
}

/// `project` as the first format wrote it: one tempo, no timebase on items, and the
/// source and offset of an item beside its times.
fn format_1(project: &Project) -> String {
    let mut doc: serde_json::Value = serde_json::from_str(&project.to_json()).unwrap();
    doc["format"] = 1.into();
    for composition in doc["compositions"].as_array_mut().unwrap() {
        composition["tempo"] = serde_json::json!({ "bpm": 120.0, "beats_per_bar": 4, "beat_unit": 4 });
        let tracks = composition["tracks"].as_array_mut().unwrap();
        for lane in tracks.iter_mut().flat_map(|t| t["lanes"].as_array_mut().unwrap()) {
            for item in lane["items"].as_array_mut().unwrap() {
                let fields = item.as_object_mut().unwrap();
                fields.remove("timebase");
                let content = fields.remove("content").unwrap();
                fields.insert("source".into(), content["audio"]["source"].clone());
                fields.insert("offset".into(), content["audio"]["offset"].clone());
            }
        }
    }
    serde_json::to_string_pretty(&doc).unwrap()
}

#[test]
fn an_older_document_is_backed_up_once_and_migrated_by_the_next_save() {
    let dir = scratch("migrate").join("Night Bus");
    let store = Store::create(&dir).unwrap();
    let project = sample(&store);
    let old = format_1(&project);
    assert!(old.contains("\"format\": 1") && !old.contains("timebase"));
    fs::write(store.document(), &old).unwrap();
    let backup = dir.join("Night Bus.v1.moody.bak");

    let (_, read) = Store::open(&dir).unwrap();
    assert_eq!(read, project);
    assert_eq!(fs::read_to_string(&backup).unwrap(), old);
    assert_eq!(fs::read_to_string(store.document()).unwrap(), old, "opening alone does not rewrite the document");
    assert!(!Store::is_project(&backup), "the backup is not taken for a second document");
    assert!(Store::open(&dir).is_ok());

    // A backup that is already there is never overwritten.
    fs::write(&backup, "the first original").unwrap();
    Store::open(&store.document()).unwrap();
    assert_eq!(fs::read_to_string(&backup).unwrap(), "the first original");

    store.save(&read).unwrap();
    fs::remove_file(&backup).unwrap();
    let (_, again) = Store::open(&dir).unwrap();
    assert_eq!(again, project);
    assert!(!backup.exists(), "a current document needs no backup");
}

#[test]
fn idea_folders_are_dated_and_never_collide() {
    let ideas = scratch("ideas");
    let first = new_idea_dir(&ideas);
    let name = first.file_name().unwrap().to_string_lossy().to_string();
    assert!(name.starts_with("Idea 20") && name.len() == "Idea 2026-11-11 14.32.05".len(), "{name}");
    fs::create_dir_all(&first).unwrap();
    let second = new_idea_dir(&ideas);
    assert_ne!(first, second);
    assert!(!second.exists(), "nothing is created until there is something to save");
}

#[test]
fn a_session_knows_whether_it_has_unsaved_changes() {
    let mut session = Session::new(Project::new());
    assert!(!session.dirty());
    session.run("track.add", serde_json::Value::Null).unwrap();
    assert!(session.dirty());
    session.mark_saved();
    assert!(!session.dirty());
    session.run("cursor.set", serde_json::json!({ "seconds": 3.0 })).unwrap();
    assert!(!session.dirty(), "moving the cursor is not a change to the document");
    session.run("edit.undo", serde_json::Value::Null).unwrap();
    assert!(session.dirty(), "undoing past the saved state is a change too");
}

#[test]
fn recordings_get_a_fresh_file_named_after_the_track() {
    let dir = std::env::temp_dir().join(format!("moody-store-rec-{}", std::process::id())).join("Song");
    let _ = std::fs::remove_dir_all(&dir);
    let store = moody_core::Store::create(&dir).unwrap();
    let first = store.recording_path("Gtr L/R").unwrap();
    assert_eq!(first.parent().unwrap(), store.audio_dir());
    let name = first.file_name().unwrap().to_string_lossy().to_string();
    assert!(name.starts_with("Gtr L-R 20") && name.ends_with(".wav"), "{name}");
    std::fs::write(&first, b"").unwrap();
    assert_ne!(store.recording_path("Gtr L/R").unwrap(), first);
    assert_eq!(store.source_path(&first), format!("audio/{name}"));
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}
