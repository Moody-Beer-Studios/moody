//! Several songs open (`#projects`): two windows that share a folder, as two Moodys do.

use super::*;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A second window beside `first`, with a song of `paths`: it comes to the front.
fn beside(test: &str, first: &mut Rig, paths: Vec<PathBuf>) -> Rig {
    first.behind();
    Rig::simulated(test, paths)
}

fn go(from: &mut Rig, to: &mut Rig) {
    from.behind();
    to.in_front();
}

/// Both windows run on for a moment, as they do side by side.
fn both(a: &mut Rig, b: &mut Rig) {
    for _ in 0..3 {
        a.wait(0.25);
        b.wait(0.25);
    }
}

/// What the window asked of the system in its last frames comes to the front.
fn asked_to_front(rig: &mut Rig) -> bool {
    (0..30).any(|_| {
        rig.frame(vec![], NONE);
        rig.commands().contains(&egui::ViewportCommand::Focus)
    })
}

#[test]
fn a_riff_copied_in_one_song_is_pasted_in_the_other_with_its_recording() {
    let mut verse = Rig::simulated("songs-copy", vec![flat("songs-copy-riff.wav", 0.3)]);
    let at = verse.at(1.0, 0, 0.6);
    verse.click(at, NONE);
    verse.key(Key::C, CMD);
    assert_eq!(verse.app.message(), "Copied “songs-copy-riff”");

    let mut chorus = beside("songs-copy", &mut verse, vec![wav("songs-copy-other.wav")]);
    chorus.click(chorus.name_of(0), NONE);
    chorus.playhead_to(5.0);
    chorus.key(Key::V, CMD);
    let name = chorus.track_names()[0].clone();
    assert_eq!(chorus.app.message(), format!("Pasted “songs-copy-riff” on {name}, its recording with it"));
    let items = chorus.items(0);
    assert_eq!(items.len(), 2);
    let pasted = items.iter().find(|i| (i.start - 5.0).abs() < 1e-6).expect("at the playhead");
    assert_eq!(chorus.selected_items(), [pasted.id].into());
    chorus.settle();
    let project = chorus.app.session().project();
    let source = project.source(pasted.source().unwrap()).unwrap();
    let store = chorus.app.store().unwrap();
    assert!(store.resolve(&source.path).starts_with(store.dir()) && store.resolve(&source.path).exists());
    let rect = chorus.item_rect(0, 1);
    chorus.look_at("pasted", rect.expand(20.0));

    // One step, and only here.
    chorus.key(Key::Z, CMD);
    assert_eq!(chorus.items(0).len(), 1);
    assert_eq!((verse.items(0).len(), verse.selected()), (1, 1));
}

#[test]
fn copy_is_of_time_where_a_range_is_drawn_and_paste_is_of_what_was_copied_last() {
    let mut rig = Rig::new("songs-range");
    let at = rig.at(1.0, 0, 0.6);
    rig.click(at, NONE);
    rig.key(Key::C, CMD);
    rig.playhead_to(6.0);
    rig.key(Key::V, CMD);
    assert_eq!(rig.items(0).len(), 2, "{} {:?}", rig.app.message(), rig.app.session().project().tracks);
    rig.app.session_mut().view_mut().range = Some((0.0, 2.0));
    rig.key(Key::C, CMD);
    let end = rig.items(0).iter().map(|i| i.end()).fold(0.0, f64::max);
    rig.playhead_to(2.0);
    rig.key(Key::V, CMD);
    let after = rig.items(0).iter().map(|i| i.end()).fold(0.0, f64::max);
    assert!((after - end - 2.0).abs() < 1e-6, "time was pasted: everything after is two seconds later");
}

#[test]
fn notes_copied_in_the_editor_of_one_song_paste_in_the_editor_of_the_other() {
    let note = moody_model::Note { at: 0, len: 480, pitch: 64, vel: 90, off_vel: 64, ch: 0, mute: false };
    let part = |rig: &mut Rig, notes: Vec<moody_model::Note>| {
        let item = Item::new_midi(moody_model::Clip::new(notes, vec![]), 0.0, 4.0);
        let id = item.id;
        let lane = rig.tracks()[0].lanes[0].id;
        let op = moody_model::Op::InsertItem { lane, item };
        rig.app.session_mut().edit("Part", |t| t.apply(op)).unwrap();
        rig.app.session_mut().view_mut().selection.items = [id].into();
        id
    };
    let mut verse = Rig::with_tracks("songs-notes", &["Keys"]);
    let id = part(&mut verse, vec![note]);
    verse.app.session_mut().view_mut().selection.notes = [(id, 0)].into();
    verse.app.run_menu("note.copy");
    let mut chorus = Rig::with_tracks("songs-notes", &["Bass"]);
    let id = part(&mut chorus, vec![]);
    chorus.wait(0.3);
    chorus.app.run_menu("note.paste");
    let pasted = item_of(&chorus, id).midi().unwrap().clip.notes.clone();
    assert_eq!(pasted, [note], "{}", chorus.app.message());
}

#[test]
fn the_sound_goes_to_the_window_you_go_to() {
    let mut verse = Rig::simulated("songs-sound", vec![wav("songs-sound-one.wav")]);
    assert!(verse.app.has_sound());
    let mut chorus = beside("songs-sound", &mut verse, vec![wav("songs-sound-two.wav")]);
    both(&mut verse, &mut chorus);
    assert!(!verse.app.has_sound() && chorus.app.has_sound());
    chorus.key(Key::Space, NONE);
    chorus.wait(0.5);
    assert!(chorus.cursor() > 0.3, "it plays: {}", chorus.cursor());
    chorus.key(Key::Space, NONE);
    go(&mut chorus, &mut verse);
    both(&mut chorus, &mut verse);
    assert!(verse.app.has_sound() && !chorus.app.has_sound());
    assert!(!verse.shows("output: "), "the devices opening is not news");
    // The window that has it closes.
    drop(verse);
    chorus.wait(0.5);
    assert!(chorus.app.has_sound(), "nobody else is there to have it");
}

#[test]
fn a_song_that_plays_keeps_the_sound_and_play_in_the_other_stops_it() {
    let mut verse = Rig::simulated("songs-play", vec![wav("songs-play-one.wav")]);
    verse.app.write();
    verse.key(Key::Space, NONE);
    let mut chorus = beside("songs-play", &mut verse, vec![wav("songs-play-two.wav")]);
    verse.wait(0.3);
    chorus.wait(0.3);
    assert!(verse.app.playing() && !chorus.app.has_sound());
    let name = verse.app.store().unwrap().name();
    let chip = chorus.app.layout().bar.sound.expect("the chip");
    let says = chorus.texts_in(chip).concat();
    assert!(says.ends_with("is playing") && says.starts_with(&name[..8]), "{says}");
    let bar = chorus.app.layout().bar.rect;
    chorus.look_at("playing-elsewhere", bar);

    assert!(chorus.status().iter().any(|text| text == "in another window"), "{:?}", chorus.status());

    // A press on it goes there.
    chorus.click(chip.center(), NONE);
    assert!(asked_to_front(&mut verse));
    assert!(verse.app.playing());

    // Play here: the other stops, then this one plays by itself.
    chorus.key(Key::Space, NONE);
    assert!(!chorus.app.playing(), "not before the other has let go");
    verse.wait(0.3);
    assert!(!verse.app.playing() && verse.app.message().starts_with("Stopped: "), "{}", verse.app.message());
    chorus.wait(0.3);
    assert!(chorus.app.playing() && chorus.app.has_sound());
    assert_eq!(chorus.app.layout().bar.sound, None);
}

#[test]
fn during_a_take_the_other_song_only_says_which_one_records() {
    let mut verse = Rig::simulated("songs-take", vec![wav("songs-take-one.wav")]);
    verse.arm(0, 1);
    verse.key(Key::R, NONE);
    verse.wait(0.5);
    assert!(verse.app.recording(), "{}", verse.app.message());
    let mut chorus = beside("songs-take", &mut verse, vec![wav("songs-take-two.wav")]);
    let refused = format!("“{}” is recording: stop it there first", verse.app.store().unwrap().name());
    for key in [Key::Space, Key::R] {
        chorus.key(key, NONE);
        both(&mut verse, &mut chorus);
        assert_eq!(chorus.app.message(), refused);
        assert!(verse.app.recording() && !chorus.app.playing() && !chorus.app.recording());
    }
    let bar = chorus.app.layout().bar.rect;
    chorus.look_at("recording-elsewhere", bar);
    // Once it is over, the window in front has the sound.
    go(&mut chorus, &mut verse);
    verse.key(Key::Space, NONE);
    go(&mut verse, &mut chorus);
    // The post-roll is of the clock on the wall.
    let begun = Instant::now();
    while verse.app.recording() {
        assert!(begun.elapsed().as_secs() < 20, "the take never ended");
        std::thread::sleep(std::time::Duration::from_millis(20));
        verse.wait(0.02);
    }
    both(&mut verse, &mut chorus);
    assert!(chorus.app.has_sound(), "{}", chorus.app.message());
    assert!(verse.items(0).len() > 1, "the take was kept");
}

#[test]
fn a_song_that_is_open_comes_to_the_front_and_others_open_in_a_window_of_their_own() {
    let mut chorus = Rig::simulated("songs-open", vec![wav("songs-open-two.wav")]);
    let mut verse = beside("songs-open", &mut chorus, vec![wav("songs-open-one.wav")]);
    verse.app.write();
    let place = verse.app.store().unwrap().dir().to_path_buf();
    chorus.app.write();
    go(&mut verse, &mut chorus);
    both(&mut verse, &mut chorus);
    let opened: Rc<RefCell<Vec<Option<PathBuf>>>> = Rc::default();
    let into = opened.clone();
    chorus.app.open_windows_with(Box::new(move |path: Option<&Path>| {
        into.borrow_mut().push(path.map(Path::to_path_buf));
        Ok(())
    }));
    chorus.key(Key::N, CMD | Modifiers::SHIFT);
    assert_eq!(*opened.borrow(), [None]);

    // In the recent songs it is said to be open, and either key goes to it.
    for keys in [NONE, CMD] {
        chorus.key(Key::O, CMD | Modifiers::SHIFT);
        assert!(chorus.shows("open in another window"));
        assert!(chorus.texts().iter().any(|(_, text)| text.starts_with("Enter opens it here · ")));
        assert!(!chorus.status().iter().any(|text| text == "no audio output"), "{:?}", chorus.status());
        chorus.look("recent");
        chorus.text(&place.file_name().unwrap().to_string_lossy());
        chorus.key(Key::Enter, keys);
        assert!(chorus.app.message().ends_with("is open already, in the window that came to the front"));
        assert!(asked_to_front(&mut verse));
    }
    assert_eq!(opened.borrow().len(), 1);
    // Closed there, ⌘Enter opens it beside this one.
    drop(verse);
    chorus.key(Key::O, CMD | Modifiers::SHIFT);
    chorus.text(&place.file_name().unwrap().to_string_lossy());
    chorus.key(Key::Enter, CMD);
    assert_eq!(opened.borrow().last().unwrap().as_deref(), Some(place.as_path()));
}
