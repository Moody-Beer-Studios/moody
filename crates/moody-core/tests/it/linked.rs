//! Linked copies (#422): one music in several items, each with a place, a length and fades of
//! its own; what a change to one does to the others, and what keeps, leaves or ends a link.

use crate::warp::{item, two};
use moody_core::{Session, Store};
use moody_model::*;
use serde_json::{Value, json};

/// 120 bpm: a bar of 4/4 is 2 s.
const BAR: f64 = 2.0;

struct Song {
    s: Session,
    lane: LaneId,
    first: ItemId,
}

/// One bar of quarters on C, D, E, F at the start of a track, selected.
fn song() -> Song {
    let mut s = Session::new(Project::new());
    s.run("track.add_instrument", json!({ "kind": "", "name": "Drums" })).unwrap();
    let track = *s.view().selection.tracks.iter().next().unwrap();
    let lane = s.project().track(track).unwrap().lanes[0].id;
    let notes = [60, 62, 64, 65].iter().enumerate().map(|(n, p)| Note::new(n as i64 * PPQ, PPQ / 2, *p, 100)).collect();
    let item = Item::new_midi(Clip::new(notes, Vec::new()), 0.0, BAR);
    let first = item.id;
    s.edit("Add", |t| t.apply(Op::InsertItem { lane, item })).unwrap();
    let mut song = Song { s, lane, first };
    song.select(&[first]);
    song
}

impl Song {
    fn select(&mut self, ids: &[ItemId]) {
        self.s.view_mut().selection.items = ids.iter().copied().collect();
    }

    fn run(&mut self, id: &str) {
        self.s.run(id, Value::Null).unwrap();
    }

    /// Duplicate linked, and the copy.
    fn linked(&mut self) -> ItemId {
        self.run("item.duplicate_linked");
        *self.s.view().selection.items.iter().next().unwrap()
    }

    fn items(&self) -> Vec<Item> {
        self.s.project().lane(self.lane).unwrap().1.items.clone()
    }

    fn get(&self, id: ItemId) -> Item {
        self.s.project().item(id).unwrap().item.clone()
    }

    /// When and which notes an item plays, in beats from its start.
    fn heard(&self, id: ItemId) -> Vec<(f64, u8)> {
        let i = self.get(id);
        let tempo = &self.s.project().props.tempo;
        let beat = |t: f64| ((tempo.beat_at(t) - tempo.beat_at(i.start)) * 1000.0).round() / 1000.0;
        i.midi().unwrap().heard(i.start, i.end(), tempo).iter().map(|(on, _, n)| (beat(*on), n.pitch)).collect()
    }

    fn add_note(&mut self, id: ItemId, beat: f64, pitch: u8) {
        self.s.run("note.add", json!({ "item": id.to_string(), "beat": beat, "beats": 0.25, "pitch": pitch })).unwrap();
    }

    fn copies(&self, id: ItemId) -> usize {
        moody_core::link::copies(self.s.project(), id)
    }
}

const FOUR: [(f64, u8); 4] = [(0.0, 60), (1.0, 62), (2.0, 64), (3.0, 65)];

#[test]
fn a_note_changed_in_one_copy_is_changed_in_all_as_one_step() {
    let mut song = song();
    let first = song.first;
    let second = song.linked();
    let third = song.linked();
    assert_eq!(song.items().iter().map(|i| i.start).collect::<Vec<_>>(), [0.0, BAR, 2.0 * BAR]);
    let steps = song.s.undo_len();
    song.add_note(second, 1.5, 70);
    assert_eq!(song.s.undo_len(), steps + 1);
    let now = [(0.0, 60), (1.0, 62), (1.5, 70), (2.0, 64), (3.0, 65)];
    for id in [first, second, third] {
        assert_eq!(song.heard(id), now);
    }
    song.run("edit.undo");
    for id in [first, second, third] {
        assert_eq!(song.heard(id), FOUR);
    }
    song.run("edit.redo");
    assert_eq!(song.heard(third), now);
}

#[test]
fn an_ordinary_copy_is_independent_also_of_a_linked_item() {
    let mut song = song();
    let second = song.linked();
    song.run("item.duplicate");
    let plain = *song.s.view().selection.items.iter().next().unwrap();
    assert_eq!((song.copies(second), song.copies(plain)), (2, 1));
    song.add_note(second, 0.5, 70);
    assert_eq!(song.heard(plain), FOUR);
    // Nor does a copied track follow the one it was copied from.
    song.run("track.duplicate");
    assert_eq!(song.copies(second), 2);
}

#[test]
fn a_copy_keeps_its_own_place_level_fades_and_name() {
    let mut song = song();
    let (first, second) = (song.first, song.linked());
    song.s.run("item.rename", json!({ "name": "Last" })).unwrap();
    song.s.run("item.set_gain", json!({ "db": 3.0 })).unwrap();
    song.run("item.toggle_mute");
    let (a, b) = (song.get(first), song.get(second));
    assert_eq!((a.name, a.gain_db, a.mute), (None, 0.0, false));
    assert_eq!((b.name.as_deref(), b.gain_db, b.mute), (Some("Last"), 3.0, true));
    assert_eq!(song.copies(first), 2);
}

#[test]
fn one_made_independent_changes_alone_and_undo_links_it_again() {
    let mut song = song();
    let (first, second) = (song.first, song.linked());
    let third = song.linked();
    song.run("item.make_independent");
    assert_eq!((song.copies(first), song.copies(third)), (2, 1));
    song.add_note(third, 3.5, 40);
    assert_eq!(song.heard(first), FOUR);
    song.run("edit.undo");
    song.run("edit.undo");
    song.add_note(third, 3.5, 40);
    assert_eq!(song.heard(second).len(), 5);
    // The last one of a link is no copy of anything.
    song.select(&[first, second]);
    song.run("item.make_independent");
    assert!(song.items().iter().all(|i| i.link.is_none()));
}

#[test]
fn a_trimmed_copy_goes_on_showing_its_own_part() {
    let mut song = song();
    let (first, second) = (song.first, song.linked());
    // The copy from its third beat on.
    song.s.run("item.trim_by", json!({ "start": 1.0 })).unwrap();
    assert_eq!(song.heard(second), [(0.0, 64), (1.0, 65)]);
    assert_eq!(song.heard(first), FOUR);
    // Moved by hand, by the note in the first at its beat 2.5: the copy's beat 0.5.
    song.add_note(first, 2.5, 70);
    assert_eq!(song.heard(second), [(0.0, 64), (0.5, 70), (1.0, 65)]);
    // And back: written in the copy.
    song.add_note(second, 1.5, 71);
    assert_eq!(song.heard(first), [(0.0, 60), (1.0, 62), (2.0, 64), (2.5, 70), (3.0, 65), (3.5, 71)]);
    // What it hides was changed too.
    song.add_note(first, 0.5, 72);
    song.select(&[second]);
    song.s.run("item.trim_by", json!({ "start": -1.0 })).unwrap();
    assert_eq!(song.heard(second), song.heard(first));
}

#[test]
fn both_pieces_of_a_split_stay_linked_and_glued_they_are_independent() {
    let mut song = song();
    let (first, second) = (song.first, song.linked());
    song.s.run("item.split_at", json!({ "seconds": BAR * 1.5, "exact": true })).unwrap();
    assert_eq!(song.copies(first), 3);
    song.add_note(first, 2.5, 70);
    let right = song.items()[2].id;
    assert_eq!(song.heard(second), [(0.0, 60), (1.0, 62)]);
    assert_eq!(song.heard(right), [(0.0, 64), (0.5, 70), (1.0, 65)]);
    song.select(&[second, right]);
    song.run("item.glue");
    assert_eq!(song.heard(second), song.heard(first));
    assert_eq!((song.copies(first), song.copies(second)), (1, 1));
}

#[test]
fn links_are_saved_and_a_link_alone_is_not() {
    let mut song = song();
    song.linked();
    song.s.run("item.trim_by", json!({ "start": 1.0 })).unwrap();
    let dir = crate::scratch("links_are_saved");
    let store = Store::create(&dir.join("Song.moody")).unwrap();
    store.save(song.s.project()).unwrap();
    let folder = store.dir().to_path_buf();
    drop(store);
    let mut again = Session::new(Store::open(&folder).unwrap().1);
    assert_eq!(again.project(), song.s.project());
    let (first, second) = (song.items()[0].id, song.items()[1].id);
    again.run("note.add", json!({ "item": first.to_string(), "beat": 2.5, "beats": 0.25, "pitch": 70 })).unwrap();
    assert_eq!(again.project().item(second).unwrap().item.midi().unwrap().clip.notes.len(), 5);
    again.view_mut().selection.items = [second].into();
    again.run("item.delete", Value::Null).unwrap();
    assert!(!serde_json::to_string(again.project()).unwrap().contains("\"link\""));
}

#[test]
fn time_is_pasted_and_duplicated_linked_and_moved_time_stays_linked() {
    let mut song = song();
    let first = song.first;
    song.s.run("range.set", json!({ "start": 0.0, "end": BAR })).unwrap();
    song.run("range.duplicate_linked");
    assert_eq!(song.copies(first), 2);
    song.run("range.duplicate");
    assert_eq!((song.items().len(), song.copies(first)), (3, 2));
    // Copied and pasted twice linked: four of one music, and the plain one.
    song.s.run("range.set", json!({ "start": 0.0, "end": BAR })).unwrap();
    song.run("range.copy");
    for bar in [3.0, 4.0] {
        song.s.run("cursor.set", json!({ "seconds": bar * BAR })).unwrap();
        song.run("range.paste_linked");
    }
    assert_eq!(song.copies(first), 4);
    // Half a bar cut out of one and put in elsewhere is still linked; put in again it is a copy.
    song.s.run("range.set", json!({ "start": 3.5 * BAR, "end": 4.0 * BAR })).unwrap();
    song.run("range.cut");
    assert_eq!(song.copies(first), 4);
    song.s.run("cursor.set", json!({ "seconds": 10.0 * BAR })).unwrap();
    song.run("range.paste");
    assert_eq!(song.copies(first), 5);
    let last = song.items().last().unwrap().id;
    assert_eq!(song.heard(last), [(0.0, 64), (1.0, 65)]);
    song.add_note(first, 2.5, 70);
    assert_eq!(song.heard(last), [(0.0, 64), (0.5, 70), (1.0, 65)]);
    song.run("range.paste");
    assert_eq!(song.copies(first), 5);
}

#[test]
fn time_cut_out_whole_is_linked_with_itself_when_pasted_linked_twice() {
    let mut song = song();
    song.s.run("range.set", json!({ "start": 0.0, "end": BAR })).unwrap();
    song.run("range.cut");
    song.run("range.paste_linked");
    song.s.run("cursor.set", json!({ "seconds": 4.0 * BAR })).unwrap();
    song.run("range.paste_linked");
    let items = song.items();
    assert_eq!((items.len(), song.copies(items[0].id)), (2, 2));
}

#[test]
fn a_copy_at_another_tempo_keeps_its_beats() {
    let mut song = song();
    let first = song.first;
    song.s.run("tempo.set", json!({ "bpm": 90.0, "at_bar": 5 })).unwrap();
    song.linked();
    song.s.run("item.trim_by", json!({ "start": 1.0 })).unwrap();
    song.s.run("item.move_by", json!({ "seconds": 4.0 * BAR })).unwrap();
    let second = *song.s.view().selection.items.iter().next().unwrap();
    song.add_note(first, 2.5, 70);
    song.add_note(second, 1.5, 71);
    let near = |a: &[(f64, u8)], b: &[(f64, u8)]| a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() < 0.002 && a.1 == b.1);
    assert!(near(&song.heard(second), &[(0.0, 64), (0.5, 70), (1.0, 65)]), "{:?}", song.heard(second));
    assert!(song.heard(first).contains(&(3.5, 71)));
}

#[test]
fn a_frozen_copy_refuses_the_change_and_says_its_track() {
    let mut song = song();
    let first = song.first;
    song.run("track.duplicate");
    let other = *song.s.view().selection.tracks.iter().next().unwrap();
    let copy = song.s.project().track(other).unwrap().lanes[0].items[0].id;
    song.s
        .edit("Link", |t| {
            let link = Some(Link { id: LinkId::new(), at: 0 });
            for id in [first, copy] {
                let item = t.project().item(id).unwrap().item.clone();
                t.apply(Op::SetItem(Item { link, ..item }))?;
            }
            let mut props = t.project().track(other).unwrap().props.clone();
            props.name = "Cold".into();
            props.freeze = Some(Freeze::new(SourceId::new(), "k"));
            t.apply(Op::SetTrack { id: other, props })
        })
        .unwrap();
    let args = json!({ "item": first.to_string(), "beat": 1.5, "beats": 0.25, "pitch": 70 });
    let refused = song.s.run("note.add", args).unwrap_err().to_string();
    assert!(refused.contains("“Cold” is frozen"), "{refused}");
    assert_eq!(song.heard(first), FOUR);
    // The other one may go: what is frozen is left as it is.
    song.select(&[first]);
    song.run("item.delete");
    assert_eq!(song.copies(copy), 1);
}

/// Track A's item from 1 to 9 s, playing its file from 0.5 s, and a linked copy from 9 to
/// 17 s cut to `start`..`end` of itself, with that selected.
fn audio(start: f64, end: f64) -> (Session, TrackId, ItemId) {
    let two = two(false);
    let (mut s, track) = (two.s, two.a);
    s.view_mut().selection.items = [item(&s, track).id].into();
    s.run("item.duplicate_linked", Value::Null).unwrap();
    let copy = *s.view().selection.items.iter().next().unwrap();
    s.run("item.trim_by", json!({ "start": start, "end": end - 8.0 })).unwrap();
    (s, track, copy)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} is not {b}");
}

#[test]
fn reversing_transposing_and_the_gain_line_are_shared() {
    let (mut s, track, copy) = audio(0.0, 8.0);
    s.run("item.toggle_reverse", Value::Null).unwrap();
    s.run("item.set_pitch", json!({ "semitones": 3.0 })).unwrap();
    s.run("item.stretch_as_voice", Value::Null).unwrap();
    let first = item(&s, track);
    assert_eq!((first.reversed, first.transpose, first.stretch_mode), (true, 3.0, StretchMode::Voice));
    assert_eq!(moody_core::link::copies(s.project(), copy), 2);
}

#[test]
fn a_stretch_stretches_every_copy_by_as_much_from_its_own_start() {
    let (mut s, track, copy) = audio(2.0, 6.0);
    let get = |s: &Session| s.project().item(copy).unwrap().item.clone();
    let (was, first) = (get(&s), item(&s, track));
    s.view_mut().selection.items = [first.id].into();
    s.run("item.set_stretch", json!({ "ratio": 1.5 })).unwrap();
    let now = get(&s);
    near(item(&s, track).len, 12.0);
    near(now.start, was.start);
    near(now.len, was.len * 1.5);
    near(now.source_at(now.start).unwrap(), was.source_at(was.start).unwrap());
    near(now.source_at(now.end()).unwrap(), was.source_at(was.end()).unwrap());
    // And from the short one: what the long one shows beside it is stretched as much.
    s.view_mut().selection.items = [copy].into();
    s.run("item.set_stretch", json!({ "ratio": 1.0 })).unwrap();
    let back = item(&s, track);
    near(back.len, 8.0);
    near(back.source_at(back.start).unwrap(), 0.5);
    near(back.source_at(back.end()).unwrap(), 8.5);
    near(get(&s).len, 4.0);
}

#[test]
fn a_marker_moved_in_a_short_copy_leaves_the_rest_of_the_long_one() {
    let (mut s, track, copy) = audio(2.0, 6.0);
    let short = s.project().item(copy).unwrap().item.clone();
    let at = |t: f64| json!({ "item": copy.to_string(), "from": short.start + t, "to": short.start + t + 0.2 });
    s.run("item.move_warp_marker", at(1.0)).unwrap();
    let long = item(&s, track);
    // The long one plays 0.5 s at 1; the short one starts 2 s into it.
    near(long.len, 8.0);
    for t in [0.0, 1.0, 2.0, 6.0, 7.0, 8.0] {
        near(long.source_at(1.0 + t).unwrap(), 0.5 + t);
    }
    near(long.source_at(1.0 + 3.2).unwrap(), 3.5);
    let short = s.project().item(copy).unwrap().item.clone();
    near(short.source_at(short.start + 1.2).unwrap(), 3.5);
    s.run("item.clear_warp", Value::Null).unwrap();
    assert!(item(&s, track).warp.is_empty());
    near(item(&s, track).source_at(1.0 + 3.0).unwrap(), 3.5);
}

#[test]
fn select_linked_items_finds_every_copy() {
    let mut song = song();
    song.linked();
    song.linked();
    song.run("item.duplicate");
    song.select(&[song.first]);
    song.run("item.select_linked");
    assert_eq!(song.s.view().selection.items.len(), 3);
}

#[test]
fn applying_an_arrangement_keeps_the_first_time_linked() {
    let mut song = song();
    let first = song.first;
    let second = song.linked();
    song.s
        .edit("Sections", |t| {
            let mut props = t.project().props.clone();
            props.sections = vec![Section::new("A", 0.0, BAR), Section::new("B", BAR, BAR)];
            t.apply(Op::SetProject { props })
        })
        .unwrap();
    song.run("arrangement.new");
    song.s.run("arrangement.set_repeats", json!({ "entry": 1, "times": 2 })).unwrap();
    song.run("arrangement.apply");
    assert_eq!(song.items().len(), 3);
    assert_eq!((song.copies(first), song.copies(second)), (2, 2));
}
