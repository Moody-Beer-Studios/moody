//! "Import…" (I-7): audio and MIDI files brought in from the File menu or the palette, at
//! the playhead, as a drop brings them in. The tests name the files: there is no chooser.

use crate::midifile::midi_track;
use crate::rig::*;
use eframe::egui::Key;
use moody_engine::render::smf::{Part, Song};
use moody_model::{Clip, Note, PPQ, Signature, TempoMap, TempoPoint};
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
    // Answered beforehand: over what is there, where the project goes on (see `setlist`).
    rig.app.run_menu_with("project.import", json!({ "paths": paths.join("\n"), "tempo": "project" }));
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
    assert_eq!(items.len(), 2, "{:?}", rig.shape(keys));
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
    // Each lands as a recording does (R-5): over the item that was there, which is cut at
    // the playhead and muted from there, and the second over the first.
    assert!((at - 1.0).abs() < 1e-9, "{at}");
    let (cut, first, second) = (vec![(0.0, 1.0, true), (1.0, 4.0, false)], vec![(1.0, 5.0, false)], vec![(1.0, 5.0, true)]);
    assert_eq!(rig.shape(1), [cut.clone(), first, second]);
    assert_eq!(rig.undo_title().as_deref(), Some("Import audio"));
    // As a drop of several files: a step per file.
    rig.app.session_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(rig.shape(1), [cut, vec![(1.0, 5.0, true)]]);
    rig.app.session_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(rig.shape(1), [vec![(0.0, 4.0, true)]]);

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
fn a_file_that_overlaps_an_item_a_little_crossfades_with_it_and_one_beside_it_shares_its_lane() {
    let mut rig = Rig::new("import-edge");
    let file = wav("import-edge-a.wav");
    select(&mut rig, 1);
    let paths = file.to_string_lossy().into_owned();
    // 40 ms over the end of the item that is there: within `crossfade_max`, a crossfade.
    rig.app.run_menu_with("project.import", json!({ "paths": paths, "at": 3.96 }));
    rig.loaded();
    assert_eq!(rig.shape(1), [vec![(0.0, 4.0, true)], vec![(3.96, 7.96, true)]]);
    let cuts = rig.tracks()[1].cuts();
    assert!(cuts.len() == 1 && (cuts[0].fade - 0.04).abs() < 1e-9, "{cuts:?}");
    // After everything: nothing to land on, so it shares the first lane.
    rig.app.run_menu_with("project.import", json!({ "paths": paths, "at": 9.0 }));
    rig.loaded();
    assert_eq!(rig.shape(1), [vec![(0.0, 4.0, true), (9.0, 13.0, true)], vec![(3.96, 7.96, true)]]);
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

// ---- a MIDI file's own tempo and signatures --------------------------------------------

/// Two bars of 3/4 at 90 bpm, with a note on the second beat.
fn waltz(test: &str) -> std::path::PathBuf {
    let file = scratch(test).join("Waltz.mid");
    let song = Song {
        tempo: vec![(0, 90.0)],
        signatures: vec![(0, 3, 4)],
        tracks: vec![Part { name: "".into(), clip: Clip::new(vec![Note::new(PPQ, PPQ / 2, 67, 100)], vec![]) }],
        len: 6 * PPQ,
        ..Song::default()
    };
    std::fs::write(&file, song.to_bytes()).unwrap();
    file
}

/// The last track's item, and when its note is heard, in seconds.
fn imported(rig: &Rig) -> (moody_model::Item, f64) {
    let item = rig.tracks().last().unwrap().lanes[0].items[0].clone();
    let note = item.midi().unwrap().clip.notes[0].at;
    let tempo = rig.tempo();
    let secs = tempo.secs_at(tempo.beat_at(item.start) + note as f64 / PPQ as f64);
    (item, secs)
}

fn import_at(rig: &mut Rig, file: &Path, at: f64, tempo: Option<&str>) {
    let mut args = json!({ "paths": file.to_string_lossy(), "at": at, "track": "none" });
    if let Some(tempo) = tempo {
        args["tempo"] = json!(tempo);
    }
    rig.app.run_menu_with("project.import", args);
    rig.frame(vec![], NONE);
}

#[test]
fn a_mid_in_three_four_goes_in_on_its_own_tempo_or_the_projects_as_answered_and_one_undo_takes_both_back() {
    let mut rig = Rig::new("tempo-answer");
    let file = waltz("tempo-answer-file");
    let before = rig.tracks().len();

    // The file's: its map from bar 1, and its note on its second beat, 60/90 s in.
    import_at(&mut rig, &file, 0.0, Some("file"));
    let tempo = rig.tempo();
    assert_eq!(tempo.points(), [TempoPoint::new(0.0, 90.0, false)]);
    assert_eq!(tempo.signatures(), [Signature { bar: 0, beats_per_bar: 3, beat_unit: 4 }]);
    let (item, note) = imported(&rig);
    assert!((item.len - 4.0).abs() < 1e-9, "six beats at 90: {}", item.len);
    assert!((note - 60.0 / 90.0).abs() < 1e-9, "{note}");
    assert_eq!(
        rig.app.message(),
        "imported “Waltz.mid”: 1 MIDI item, its tempo and signatures overwriting the project's from bar 1"
    );
    assert_eq!(rig.undo_title().as_deref(), Some("Import MIDI"));
    rig.app.session_mut().run("edit.undo", json!({})).unwrap();
    rig.frame(vec![], NONE);
    assert_eq!(rig.tempo(), TempoMap::default());
    assert_eq!(rig.tracks().len(), before);

    // The project's: 120 bpm in 4/4 stays, and the note is on the project's second beat.
    import_at(&mut rig, &file, 0.0, Some("project"));
    assert_eq!(rig.tempo(), TempoMap::default());
    let (item, note) = imported(&rig);
    assert!((item.len - 3.0).abs() < 1e-9, "six beats at 120: {}", item.len);
    assert!((note - 0.5).abs() < 1e-9, "{note}");
    rig.app.session_mut().run("edit.undo", json!({})).unwrap();

    // At bar 2: the project's map up to it, the file's from it on.
    import_at(&mut rig, &file, 2.0, Some("file"));
    let tempo = rig.tempo();
    assert_eq!(tempo.points(), [TempoPoint::new(0.0, 120.0, false), TempoPoint::new(4.0, 90.0, false)]);
    assert_eq!(
        tempo.signatures(),
        [Signature { bar: 0, beats_per_bar: 4, beat_unit: 4 }, Signature { bar: 1, beats_per_bar: 3, beat_unit: 4 }]
    );
    let (item, note) = imported(&rig);
    assert!((item.start - 2.0).abs() < 1e-9 && (note - (2.0 + 60.0 / 90.0)).abs() < 1e-9, "{} {note}", item.start);
}

#[test]
fn the_files_tempo_overwrites_the_projects_changes_after_the_import_and_undo_brings_them_back() {
    let mut rig = Rig::new("tempo-overwrite");
    let file = waltz("tempo-overwrite-file");
    let session = rig.app.session_mut();
    session.run("tempo.set", json!({ "bpm": 140, "at_bar": 4 })).unwrap();
    session.run("tempo.set_signature", json!({ "beats_per_bar": 7, "beat_unit": 8, "at_bar": 5 })).unwrap();
    session.run("tempo.set", json!({ "bpm": 100, "at_bar": 1 })).unwrap();
    let before = rig.tempo();
    assert_eq!((before.points().len(), before.signatures().len()), (2, 2));

    // At bar 2: what the project had from there on is gone, what was before stays.
    let at = before.bar_start_secs(1);
    import_at(&mut rig, &file, at, Some("file"));
    let tempo = rig.tempo();
    assert_eq!(tempo.points(), [TempoPoint::new(0.0, 100.0, false), TempoPoint::new(4.0, 90.0, false)]);
    assert_eq!(
        tempo.signatures(),
        [Signature { bar: 0, beats_per_bar: 4, beat_unit: 4 }, Signature { bar: 1, beats_per_bar: 3, beat_unit: 4 }]
    );
    let (item, _) = imported(&rig);
    assert!((item.start - at).abs() < 1e-9);
    rig.app.session_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(rig.tempo(), before);

    // From the start, the whole map is the file's.
    import_at(&mut rig, &file, 0.0, Some("file"));
    assert_eq!(rig.tempo().points(), [TempoPoint::new(0.0, 90.0, false)]);
    assert_eq!(rig.tempo().signatures(), [Signature { bar: 0, beats_per_bar: 3, beat_unit: 4 }]);
    rig.app.session_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!(rig.tempo(), before);
}

#[test]
fn a_mid_with_a_tempo_of_its_own_is_asked_about_in_the_palette_and_one_without_is_not() {
    // An empty project: where it goes on after the place, more is asked (see `setlist`).
    let mut rig = Rig::open("tempo-question", vec![]);
    let file = waltz("tempo-question-file");
    let before = rig.tracks().len();

    import_at(&mut rig, &file, 0.0, None);
    assert!(rig.app.palette().is_some(), "the question is asked");
    assert_eq!(rig.tracks().len(), before, "nothing is imported before the answer");
    let texts: Vec<String> = rig.texts().into_iter().map(|(_, t)| t).collect();
    for shown in [
        "“Waltz.mid” has a tempo map of its own · Enter chooses · Esc imports nothing",
        "Keep the project's tempo and signatures",
        "120 bpm · 4/4",
        "Overwrite the project's with the file's tempo and signatures",
        "90 bpm · 3/4 from bar 1",
    ] {
        assert!(texts.iter().any(|t| t == shown), "{shown:?} not in {texts:?}");
    }
    // Escape: nothing.
    rig.key(Key::Escape, NONE);
    assert!(rig.app.palette().is_none());
    assert_eq!(rig.tracks().len(), before);

    // Asked again, and answered with the file's.
    import_at(&mut rig, &file, 0.0, None);
    rig.key(Key::ArrowDown, NONE);
    rig.key(Key::Enter, NONE);
    assert!(rig.app.palette().is_none());
    assert_eq!(rig.tracks().len(), before + 1);
    assert_eq!(rig.tempo().signatures()[0].beats_per_bar, 3);
    // Its map is the project's now: after it, nothing to ask.
    import_at(&mut rig, &file, 4.0, None);
    assert!(rig.app.palette().is_none());
    assert_eq!(rig.tracks().len(), before + 2);

    // A file with no tempo map of its own goes straight in.
    let plain = scratch("tempo-question-plain").join("Plain.mid");
    write_mid(&plain);
    import_at(&mut rig, &plain, 8.0, None);
    assert!(rig.app.palette().is_none());
    assert_eq!(rig.tracks().len(), before + 3);
}

/// A file as another program writes one: format 0, one chunk of the conductor's meta
/// events and a controller, at `ppq` ticks to the quarter. `meta` is tick, signature
/// (beats, unit) or tempo (bpm, as 0 beats).
fn format_0(path: &Path, ppq: u16, meta: &[(u64, u32, u32)], cc_at: u64) {
    use moody_engine::render::smf::{Event, Smf, meta as kind};
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut track = vec![(0, Event::Meta(kind::TRACK_NAME, b"Pedal".to_vec()))];
    for &(tick, a, b) in meta {
        let event = match a {
            0 => Event::Meta(kind::TEMPO, ((60_000_000.0 / b as f64).round() as u32).to_be_bytes()[1..].to_vec()),
            _ => Event::Meta(kind::TIME_SIGNATURE, vec![a as u8, b.trailing_zeros() as u8, 24, 8]),
        };
        track.push((tick, event));
    }
    track.push((0, Event::Channel(vec![0xc0, 14])));
    track.push((cc_at, Event::Channel(vec![0xb0, 69, 1])));
    track.sort_by_key(|e| e.0);
    std::fs::write(path, Smf { format: 0, ppq, tracks: vec![track] }.write()).unwrap();
}

#[test]
fn a_signature_inside_a_bar_of_the_file_makes_that_bar_short_as_the_program_that_wrote_it_meant() {
    let mut rig = Rig::open("tempo-short-bars", vec![]);
    let file = scratch("tempo-short-bars-file").join("Horizon.mid");
    // At 480 to the quarter: a beat of 8/8 before bars of 4/4, two of them, then a bar and
    // a half of 6/4 at 165 bpm, then 4/4 again: the half bar is short, the 4/4 starts a bar.
    let meta = [(0, 8, 8), (0, 0, 110), (480, 4, 4), (4320, 6, 4), (4320, 0, 165), (8160, 4, 4)];
    format_0(&file, 480, &meta, 8160);

    import_at(&mut rig, &file, 0.0, None);
    let texts: Vec<String> = rig.texts().into_iter().map(|(_, t)| t).collect();
    assert!(texts.iter().any(|t| t == "110 bpm · 2/8 · 5 changes after from bar 1"), "asked: {texts:?}");
    rig.key(Key::Escape, NONE);

    import_at(&mut rig, &file, 0.0, Some("file"));
    let tempo = rig.tempo();
    assert_eq!(tempo.points(), [TempoPoint::new(0.0, 110.0, false), TempoPoint::new(9.0, 165.0, false)]);
    let sig = |bar, beats_per_bar, beat_unit| Signature { bar, beats_per_bar, beat_unit };
    assert_eq!(tempo.signatures(), [sig(0, 2, 8), sig(1, 4, 4), sig(3, 6, 4), sig(4, 2, 4), sig(5, 4, 4)]);
    assert_eq!(
        rig.app.message(),
        "imported “Horizon.mid”: 1 MIDI item, its tempo and signatures overwriting the project's from bar 1"
    );
    // The controller where the file's 4/4 starts is on the line of that bar.
    let item = rig.tracks().last().unwrap().lanes[0].items[0].clone();
    let at = item.midi().unwrap().clip.controls.last().unwrap().at;
    assert_eq!(at as f64 / PPQ as f64, tempo.beat_of_bar(5));
}

#[test]
fn a_short_bar_no_signature_writes_leaves_the_files_tempo_out_and_says_which() {
    let mut rig = Rig::open("tempo-short-odd", vec![]);
    let file = scratch("tempo-short-odd-file").join("Odd.mid");
    // Two bars of 4/4 and 450 ticks of 960: 15 128th notes, finer than a signature goes.
    format_0(&file, 960, &[(0, 4, 4), (0, 0, 74), (8130, 9, 8)], 8130);

    import_at(&mut rig, &file, 0.0, None);
    assert!(rig.app.palette().is_none(), "nothing to ask");
    assert_eq!(rig.tempo(), TempoMap::default());
    assert_eq!(
        rig.app.message(),
        "imported “Odd.mid”: 1 MIDI item; its tempo and signatures are left out: \
         bar 3 of the file is 0.469 beats long, which no signature writes"
    );
}

#[test]
fn a_projects_tempo_map_exported_to_a_mid_and_imported_with_its_tempo_is_the_same_map() {
    let mut rig = Rig::open("tempo-round-trip", vec![]);
    midi_track(&mut rig, "Pedal", crate::midifile::pedal_clip(), true);
    let sig = |bar, beats_per_bar, beat_unit| Signature { bar, beats_per_bar, beat_unit };
    // Steps only: a ramp goes into a file as steps.
    let map = TempoMap::new(
        vec![TempoPoint::new(0.0, 96.0, false), TempoPoint::new(8.0, 140.0, false), TempoPoint::new(13.5, 72.5, false)],
        vec![sig(0, 4, 4), sig(2, 7, 8), sig(4, 2, 4), sig(5, 4, 4)],
    )
    .unwrap();
    let set = map.clone();
    rig.app
        .session_mut()
        .edit("Tempo", |t| {
            moody_core::retime(t, |old| {
                *old = set;
                Ok(())
            })
        })
        .unwrap();
    let project = rig.app.session().project();
    let tracks: Vec<_> = project.tracks.iter().filter(|t| t.takes_midi()).collect();
    let song = moody_engine::render::song(project, &tracks, "Round", 0.0, map.bar_start_secs(7));
    let file = scratch("tempo-round-trip-file").join("Round.mid");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, song.to_bytes()).unwrap();

    let mut back = Rig::open("tempo-round-trip-back", vec![]);
    import_at(&mut back, &file, 0.0, Some("file"));
    assert_eq!(back.tempo(), map);
}
