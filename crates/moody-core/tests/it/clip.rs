//! Copying items from one song into another (`clip`), through the file two Moodys share.

use crate::scratch;
use moody_core::clip::{Clipboard, ItemClip};
use moody_core::{Session, Store};
use moody_model::*;
use std::fs;
use std::path::{Path, PathBuf};

/// A song of `tracks` in a folder, at `bpm`.
struct Song {
    store: Store,
    s: Session,
    tracks: Vec<(TrackId, LaneId)>,
}

impl Song {
    fn new(dir: &Path, bpm: f64, tracks: &[&str]) -> Song {
        let store = Store::create(dir).unwrap();
        let mut project = Project::new();
        project.props.tempo = TempoMap::constant(bpm, 4, 4).unwrap();
        project.tracks = tracks.iter().map(|name| Track::new(*name)).collect();
        let tracks = project.tracks.iter().map(|t| (t.id, t.lanes[0].id)).collect();
        Song { store, s: Session::new(project), tracks }
    }

    /// An item of `len` seconds at `start` on `track`, playing a file of its own.
    fn audio(&mut self, track: usize, start: f64, len: f64, file: &str) -> ItemId {
        let to = self.store.audio_dir().join(file);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::write(&to, file).unwrap();
        let source = Source {
            id: SourceId::new(),
            path: self.store.source_path(&to),
            hash: format!("hash of {file}"),
            rate: 48_000,
            channels: 1,
            frames: 480_000,
        };
        let item = Item::new(source.id, start, len, 1.0);
        self.s.edit("Source", |t| t.apply(Op::AddSource(source))).unwrap();
        self.put(track, item)
    }

    fn put(&mut self, track: usize, item: Item) -> ItemId {
        let (id, lane) = (item.id, self.tracks[track].1);
        self.s.edit("Item", |t| t.apply(Op::InsertItem { lane, item })).unwrap();
        id
    }

    fn select(&mut self, track: usize) {
        self.s.view_mut().selection.tracks = [self.tracks[track].0].into();
    }

    fn copy(&self, items: &[ItemId]) -> ItemClip {
        ItemClip::of(self.s.project(), Some(&self.store), &items.iter().copied().collect()).unwrap()
    }

    fn paste(&mut self, clip: &ItemClip, at: f64) -> Vec<ItemId> {
        clip.paste(&mut self.s, Some(&self.store), at).unwrap()
    }

    fn item(&self, id: ItemId) -> &Item {
        self.s.project().item(id).unwrap().item
    }

    fn track_of(&self, id: ItemId) -> &str {
        &self.s.project().item(id).unwrap().track.props.name
    }

    fn file_of(&self, id: ItemId) -> PathBuf {
        let project = self.s.project();
        self.store.resolve(&project.source(self.item(id).source().unwrap()).unwrap().path)
    }
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} is not {b}");
}

fn notes(at: &[i64]) -> Clip {
    Clip::new(at.iter().map(|at| Note::new(*at, PPQ / 2, 40, 100)).collect(), Vec::new())
}

#[test]
fn a_riff_pasted_in_another_song_plays_on_when_the_first_song_is_gone() {
    let dir = scratch("clip_gone");
    let mut verse = Song::new(&dir.join("Verse"), 120.0, &["Drums", "Guitar"]);
    let mut chorus = Song::new(&dir.join("Chorus"), 120.0, &["Bass", "Guitar"]);
    let riff = verse.audio(1, 4.0, 2.0, "riff.wav");
    let clip = verse.copy(&[riff]);
    // The other Moody has only the file.
    clip.write(&dir.join("shared/clip.json")).unwrap();
    let read = ItemClip::read(&dir.join("shared/clip.json")).unwrap();
    assert_eq!(read, clip);

    let untouched = (verse.s.project().clone(), chorus.s.project().clone());
    chorus.select(1);
    let pasted = chorus.paste(&read, 10.0);
    fs::remove_dir_all(dir.join("Verse")).unwrap();
    assert_eq!((pasted.len(), chorus.track_of(pasted[0])), (1, "Guitar"));
    near(chorus.item(pasted[0]).start, 10.0);
    assert_eq!(chorus.item(pasted[0]).offset(), Some(1.0));
    let file = chorus.file_of(pasted[0]);
    assert_eq!(file, dir.join("Chorus/audio/riff.wav"));
    assert_eq!(fs::read_to_string(file).unwrap(), "riff.wav");
    assert_eq!(chorus.s.view().selection.items, [pasted[0]].into());

    // One step to undo, and only in the song it was pasted in.
    assert!(chorus.s.undo());
    assert_eq!(*chorus.s.project(), untouched.1);
    assert_eq!(*verse.s.project(), untouched.0);
}

#[test]
fn a_recording_the_song_has_already_is_not_copied_again() {
    let dir = scratch("clip_again");
    let mut verse = Song::new(&dir.join("Verse"), 120.0, &["Guitar"]);
    let mut chorus = Song::new(&dir.join("Chorus"), 120.0, &["Guitar"]);
    let riff = verse.audio(0, 0.0, 2.0, "riff.wav");
    let clip = verse.copy(&[riff]);
    chorus.select(0);
    let first = chorus.paste(&clip, 0.0)[0];
    let second = chorus.paste(&clip, 4.0)[0];
    assert_ne!(first, second);
    assert_eq!(chorus.s.project().sources.len(), 1);
    assert_eq!(fs::read_dir(chorus.store.audio_dir()).unwrap().count(), 1);

    // But one whose file is lost there is brought again.
    fs::remove_file(chorus.file_of(first)).unwrap();
    let third = chorus.paste(&clip, 8.0)[0];
    assert!(chorus.file_of(third).is_file());

    // In its own song, it plays the file it played.
    verse.select(0);
    let here = verse.paste(&clip, 4.0)[0];
    assert_eq!(verse.file_of(here), verse.file_of(riff));
    assert_eq!(fs::read_dir(verse.store.audio_dir()).unwrap().count(), 1);
}

#[test]
fn another_recording_of_the_same_name_is_kept_beside_the_one_there() {
    let dir = scratch("clip_names");
    let mut verse = Song::new(&dir.join("Verse"), 120.0, &["Guitar"]);
    let mut chorus = Song::new(&dir.join("Chorus"), 120.0, &["Guitar"]);
    let riff = verse.audio(0, 0.0, 2.0, "riff.wav");
    let own = chorus.audio(0, 20.0, 2.0, "riff.wav");
    let source = chorus.s.project().source(chorus.item(own).source().unwrap()).unwrap().clone();
    fs::write(chorus.file_of(own), "another").unwrap();
    // Told apart by their sound, not their name.
    let mut project = chorus.s.project().clone();
    project.sources = vec![Source { hash: "another".into(), ..source }];
    chorus.s = Session::new(project);
    chorus.select(0);
    let pasted = chorus.paste(&verse.copy(&[riff]), 0.0)[0];
    assert_eq!(chorus.file_of(pasted), dir.join("Chorus/audio/riff (2).wav"));
    assert_eq!(fs::read_to_string(chorus.file_of(own)).unwrap(), "another");
}

#[test]
fn a_recording_that_is_gone_refuses_the_whole_paste() {
    let dir = scratch("clip_missing");
    let mut verse = Song::new(&dir.join("Verse"), 120.0, &["Guitar", "Bass"]);
    let mut chorus = Song::new(&dir.join("Chorus"), 120.0, &["Guitar"]);
    let riff = verse.audio(0, 0.0, 2.0, "riff.wav");
    let low = verse.audio(1, 0.0, 2.0, "low.wav");
    let clip = verse.copy(&[riff, low]);
    fs::remove_file(verse.file_of(low)).unwrap();
    let before = chorus.s.project().clone();
    chorus.select(0);
    let why = clip.paste(&mut chorus.s, Some(&chorus.store), 0.0).unwrap_err().to_string();
    assert!(why.contains("low.wav is not there any more"), "{why}");
    assert_eq!(*chorus.s.project(), before);
    assert_eq!(fs::read_dir(chorus.store.audio_dir()).unwrap().count(), 0, "nor is the one that was there left behind");
    assert!(clip.paste(&mut chorus.s, None, 0.0).unwrap_err().to_string().contains("needs a folder"));
}

#[test]
fn at_another_tempo_items_start_on_their_beats_and_a_recording_keeps_its_speed() {
    let dir = scratch("clip_tempo");
    let mut verse = Song::new(&dir.join("Verse"), 120.0, &["Guitar", "Keys"]);
    let mut chorus = Song::new(&dir.join("Chorus"), 60.0, &["Guitar", "Keys"]);
    // At 120 a beat is half a second: beats 4 and 8.
    let one = verse.audio(0, 2.0, 1.5, "one.wav");
    let two = verse.audio(0, 4.0, 1.5, "two.wav");
    let free = Item { timebase: Timebase::Absolute, ..Item::new(verse.item(two).source().unwrap(), 6.0, 0.5, 0.0) };
    let free = verse.put(0, free);
    // Beat 6 to 10, its notes counted from beat 5.
    let midi = Midi { offset: 0.5, ..Midi::new(notes(&[PPQ, 2 * PPQ])) };
    let part = Item {
        fade_in: Fade { len: 0.5, ..Fade::default() },
        content: Content::Midi(midi),
        ..Item::new_midi(notes(&[]), 3.0, 2.0)
    };
    let part = verse.put(1, part);

    chorus.select(0);
    let ids = chorus.paste(&verse.copy(&[one, two, free, part]), 100.0);
    let all: Vec<&Item> = ids.iter().map(|id| chorus.item(*id)).collect();
    let on = |track: &str, n: usize| {
        *ids.iter().zip(&all).filter(|(id, _)| chorus.track_of(**id) == track).map(|(_, i)| i).collect::<Vec<_>>()[n]
    };
    near(on("Guitar", 0).start, 100.0);
    near(on("Guitar", 1).start, 104.0);
    near(on("Guitar", 1).len, 1.5);
    // One that sits in time keeps its seconds.
    near(on("Guitar", 2).start, 104.0);
    let part = on("Keys", 0);
    near(part.start, 102.0);
    near(part.len, 4.0);
    near(part.fade_in.len, 1.0);
    let tempo = &chorus.s.project().props.tempo;
    let midi = part.midi().unwrap();
    let heard: Vec<f64> = midi.clip.notes.iter().map(|n| midi.secs_of(part.start, n.at as f64, tempo)).collect();
    near(heard[0], 102.0);
    near(heard[1], 103.0);
}

#[test]
fn items_go_to_the_tracks_from_the_selected_one_down_and_new_tracks_hold_the_rest() {
    let dir = scratch("clip_rows");
    let mut verse = Song::new(&dir.join("Verse"), 120.0, &["Guitar", "Empty", "Bass", "Keys"]);
    let mut chorus = Song::new(&dir.join("Chorus"), 120.0, &["Voice", "Click", "Amp"]);
    chorus.put(1, Item::click(ClickPattern::default(), 0.0, 60.0));
    let guitar = verse.audio(0, 0.0, 2.0, "guitar.wav");
    let bass = verse.audio(2, 0.0, 2.0, "bass.wav");
    let keys = verse.put(3, Item::new_midi(notes(&[0]), 1.0, 1.0));
    let clip = verse.copy(&[keys, bass, guitar]);
    chorus.select(0);
    let ids = chorus.paste(&clip, 0.0);
    let on: Vec<&str> = ids.iter().map(|id| chorus.track_of(*id)).collect();
    assert_eq!(on, ["Voice", "Amp", "Keys"], "the click's track is passed over");
    let last = chorus.s.project().tracks.last().unwrap();
    assert!(last.props.name == "Keys" && last.takes_midi());

    // With no track selected they get tracks of their own.
    chorus.s.view_mut().selection.tracks.clear();
    let ids = chorus.paste(&clip, 0.0);
    let on: Vec<&str> = ids.iter().map(|id| chorus.track_of(*id)).collect();
    assert_eq!(on, ["Guitar", "Bass", "Keys"]);
    assert_eq!(chorus.s.project().tracks.len(), 7);
}

#[test]
fn takes_come_along_muted_and_a_linked_copy_is_on_its_own() {
    let dir = scratch("clip_takes");
    let mut verse = Song::new(&dir.join("Verse"), 120.0, &["Guitar"]);
    let mut chorus = Song::new(&dir.join("Chorus"), 120.0, &["Guitar"]);
    let chosen = verse.audio(0, 0.0, 2.0, "two.wav");
    let source = verse.item(chosen).source().unwrap();
    let link = Some(Link { id: LinkId::new(), at: 0 });
    let muted = Item { mute: true, link, ..Item::new(source, 0.0, 2.0, 4.0) };
    let muted = verse.put(0, muted);
    chorus.select(0);
    chorus.paste(&verse.copy(&[chosen, muted]), 3.0);
    let track = &chorus.s.project().tracks[0];
    let lanes: Vec<Vec<bool>> = track.lanes.iter().map(|l| l.items.iter().map(|i| i.mute).collect()).collect();
    assert_eq!(lanes, [vec![false], vec![true]], "the muted take lies under the one that plays");
    assert!(track.items().all(|i| i.link.is_none()));
}

#[test]
fn a_click_alone_and_an_empty_selection_are_nothing_to_copy() {
    let dir = scratch("clip_nothing");
    let mut verse = Song::new(&dir.join("Verse"), 120.0, &["Click"]);
    let click = verse.put(0, Item::click(ClickPattern::default(), 0.0, 60.0));
    assert_eq!(ItemClip::of(verse.s.project(), None, &[click].into()), None);
    assert_eq!(ItemClip::of(verse.s.project(), None, &[].into()), None);
    fs::write(dir.join("half.json"), "{\"tracks\": [{\"na").unwrap();
    assert_eq!(ItemClip::read(&dir.join("half.json")), None);
    assert_eq!(ItemClip::read(&dir.join("none.json")), None);
}

#[test]
fn notes_and_controllers_go_through_the_file_too_and_take_the_place_of_what_was_copied_before() {
    let dir = scratch("clip_notes");
    let path = dir.join("clip.json");
    let mut song = Song::new(&dir.join("Verse"), 120.0, &["Keys"]);
    let notes = vec![Note { at: 0, len: 480, pitch: 60, vel: 90, off_vel: 64, ch: 2, mute: true }];
    Clipboard::Notes(notes.clone()).write(&path).unwrap();
    song.s.take_clip(&Clipboard::read(&path).unwrap());
    assert_eq!((song.s.note_clip(), song.s.control_clip()), (Some(&notes[..]), None));
    let bend = vec![Control { at: 10, ch: 0, kind: ControlKind::PitchBend, value: 9000 }];
    Clipboard::Controls(bend.clone()).write(&path).unwrap();
    song.s.take_clip(&Clipboard::read(&path).unwrap());
    assert_eq!((song.s.note_clip(), song.s.control_clip()), (None, Some(&bend[..])));
    let item = song.audio(0, 0.0, 2.0, "two.wav");
    song.copy(&[item]).write(&path).unwrap();
    let Some(items @ Clipboard::Items(_)) = Clipboard::read(&path) else { panic!("items were copied") };
    song.s.take_clip(&items);
    assert_eq!((song.s.note_clip(), song.s.control_clip()), (None, None));
}

#[test]
fn with_no_track_selected_items_copied_in_the_same_song_stay_on_their_own_track() {
    let dir = scratch("clip_same_song");
    let mut verse = Song::new(&dir.join("Verse"), 120.0, &["Guitar", "Bass"]);
    let riff = verse.audio(1, 0.0, 2.0, "two.wav");
    let clip = verse.copy(&[riff]);
    verse.s.view_mut().selection.tracks.clear();
    let ids = verse.paste(&clip, 6.0);
    assert_eq!(verse.track_of(ids[0]), "Bass");
    assert_eq!(verse.s.project().tracks.len(), 2);
}
