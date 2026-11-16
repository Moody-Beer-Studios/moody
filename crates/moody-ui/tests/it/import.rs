//! "Import…" (I-7): audio and MIDI files brought in from the File menu or the palette, at
//! the playhead, as a drop brings them in. The tests name the files: there is no chooser.

use crate::midifile::midi_track;
use crate::rig::*;
use eframe::egui::Key;
use moody_engine::render::smf::{Part, Song};
use moody_model::{Clip, Note};
use serde_json::json;
use std::path::Path;

fn write_mid(path: &Path) -> Song {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let song = Song {
        tracks: vec![Part { name: "".into(), clip: Clip::new(vec![Note::new(0, 960, 60, 100)], vec![]) }],
        len: 1920,
        ..Song::default()
    };
    std::fs::write(path, song.to_bytes()).unwrap();
    song
}

fn import(rig: &mut Rig, paths: &[&Path]) {
    let paths: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    rig.app.run_menu_with("project.import", json!({ "paths": paths.join("\n") }));
    rig.frame(vec![], NONE);
}

fn select(rig: &mut Rig, row: usize) {
    let id = rig.tracks()[row].id;
    rig.app.session_mut().view_mut().selection.tracks = [id].into();
}

#[test]
fn import_puts_a_mid_on_the_selected_midi_track_at_the_playhead_and_on_a_new_track_when_the_selection_takes_audio() {
    let mut rig = Rig::new("import-midi");
    midi_track(&mut rig, "Keys", Clip::default(), true);
    let file = scratch("import-midi-file").join("Riff.mid");
    let song = write_mid(&file);
    rig.playhead_to(2.0);
    let at = rig.cursor();
    let keys = rig.tracks().iter().position(|t| t.props.name == "Keys").unwrap();
    let before = rig.tracks().len();

    select(&mut rig, keys);
    import(&mut rig, &[&file]);
    assert_eq!(rig.tracks().len(), before, "{:?}", rig.track_names());
    let items = rig.items(keys);
    assert_eq!(items.len(), 2);
    let imported = items.iter().find(|i| i.start > 1.0).expect("an item at the playhead");
    assert!((imported.start - at).abs() < 1e-9, "{}", imported.start);
    assert_eq!(imported.midi().unwrap().clip.notes, song.tracks[0].clip.notes);
    assert_eq!(rig.app.message(), "imported “Riff.mid”: 1 MIDI item");
    assert_eq!(rig.undo_title().as_deref(), Some("Import MIDI"));

    // An audio track selected: the MIDI goes on a track of its own, named after the file.
    select(&mut rig, 0);
    import(&mut rig, &[&file]);
    assert_eq!(rig.tracks().len(), before + 1, "{:?}", rig.track_names());
    assert_eq!(rig.items(0).len(), 1, "nothing on the audio track");
    let new = rig.tracks().into_iter().find(|t| t.props.name == "Riff").expect("a track for the file");
    assert!(new.takes_midi());
    assert!((new.lanes[0].items[0].start - at).abs() < 1e-9);
}

#[test]
fn import_puts_audio_at_the_playhead_on_the_selected_track_several_files_an_undo_step_each() {
    let mut rig = Rig::new("import-audio");
    let (a, b) = (wav("import-audio-a.wav"), wav("import-audio-b.wav"));
    rig.playhead_to(1.0);
    let at = rig.cursor();
    let before = rig.tracks().len();

    select(&mut rig, 1);
    import(&mut rig, &[&a, &b]);
    rig.loaded();
    assert_eq!(rig.tracks().len(), before);
    let items = rig.items(1);
    assert_eq!(items.len(), 3);
    assert_eq!(items.iter().filter(|i| (i.start - at).abs() < 1e-9).count(), 2, "{items:?}");
    assert_eq!(rig.undo_title().as_deref(), Some("Import audio"));
    // As a drop of several files: a step per file.
    rig.app.session_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(rig.items(1).len(), 2);
    rig.app.session_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(rig.items(1).len(), 1);

    // Nothing selected: a new track, as a drop off the lanes makes.
    rig.app.session_mut().view_mut().selection.tracks.clear();
    import(&mut rig, &[&a]);
    rig.loaded();
    assert_eq!(rig.tracks().len(), before + 1);
    assert!((rig.items(before)[0].start - at).abs() < 1e-9);
    // What cannot be read says so.
    import(&mut rig, &[&scratch("import-audio-none").join("Gone.wav")]);
    assert!(rig.app.message().contains("Gone.wav"), "{}", rig.app.message());
}

#[test]
fn import_is_in_the_file_menu_and_the_palette_and_without_files_opens_no_chooser_in_a_test() {
    let mut rig = Rig::new("import-menu");
    let file = rig.app.menus().into_iter().find(|m| m.title == "File").unwrap();
    let ids: Vec<&str> = file
        .items
        .iter()
        .filter_map(|item| match item {
            moody_ui::MenuItem::Action { id, .. } => Some(*id),
            moody_ui::MenuItem::Separator => None,
        })
        .collect();
    let at = ids.iter().position(|id| *id == "project.import").expect("Import… in the File menu");
    // After Save (and "Open a copy", which only a locked project offers), before the renders.
    assert_eq!((ids[at - 1], ids[at + 1]), ("project.save", "render.panel"), "{ids:?}");
    let title = file.items.iter().find_map(|item| match item {
        moody_ui::MenuItem::Action { id: "project.import", title, .. } => Some(title.clone()),
        _ => None,
    });
    assert_eq!(title.as_deref(), Some("Import…"));

    rig.key(Key::K, CMD);
    rig.text("import");
    assert!(rig.texts().iter().any(|(_, t)| t == "Import…"), "{:?}", rig.texts());
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.app.message(), "name the files to import, or drop them on the window");
    assert_eq!(rig.tracks().len(), 2);
}
