//! A section that plays differently once (#423): the arrangement's entry plays a variation,
//! a section of its own after the end of the song, made of linked copies.

use moody_core::{Error, Session};
use moody_model::*;
use serde_json::{Value, json};

/// 120 bpm in 4/4, a bar 2 s: Verse 0–8, Chorus 8–16, and at 100 bpm Outro from 16, two bars.
/// Keys has an item of notes a section; Gtr one over the edge of Verse and Chorus.
struct Song {
    s: Session,
    keys: TrackId,
    gtr: TrackId,
}

fn beat(pitch: u8) -> Clip {
    Clip::new((0..4).map(|n| Note::new(n * PPQ, PPQ / 2, pitch, 100)).collect(), Vec::new())
}

fn song() -> Song {
    let mut s = Session::new(Project::new());
    let source =
        Source { id: SourceId::new(), path: "a.wav".into(), hash: "a".into(), rate: 48_000, channels: 1, frames: 48_000 * 600 };
    let (mut keys, mut gtr) = (Track::new("Keys"), Track::new("Gtr"));
    let mut lane = AutoLane::mix(AutoTarget::Gain, "Gain");
    lane.points = vec![AutoPoint::new(9.0, 0.0), AutoPoint::new(12.0, -6.0)];
    gtr.automation.lanes.push(lane);
    for (start, len, pitch) in [(0.0, 8.0, 60), (8.0, 8.0, 64), (16.0, 4.8, 67)] {
        keys.lanes[0].items.push(Item::new_midi(beat(pitch), start, len));
    }
    gtr.lanes[0].items.push(Item::new(source.id, 6.0, 6.0, 100.0));
    let (k, g) = (keys.id, gtr.id);
    s.edit("Set up", |t| {
        t.apply(Op::AddSource(source.clone()))?;
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index: 0 }, track: keys })?;
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Root, index: 1 }, track: gtr })?;
        let mut props = t.project().props.clone();
        props.tempo.set_point(TempoPoint::new(32.0, 100.0, false)).unwrap();
        props.keys = vec![KeyChange { bar: 0, key: key("C major") }, KeyChange { bar: 8, key: key("D major") }];
        props.sections =
            vec![Section::new("Verse", 0.0, 8.0), Section::new("Chorus", 8.0, 8.0), Section::new("Outro", 16.0, 4.8)];
        let ids: Vec<SectionId> = props.sections.iter().map(|s| s.id).collect();
        let mut live = Arrangement::new("Live", vec![ids[0], ids[1], ids[2]]);
        live.entries[1].times = 2;
        props.arrangements.push(live);
        t.apply(Op::SetProject { props })
    })
    .unwrap();
    s.view_mut().arrangement = Some(s.project().props.arrangements[0].id);
    Song { s, keys: k, gtr: g }
}

fn key(text: &str) -> Key {
    let (root, scale) = text.split_once(' ').unwrap();
    Key::parse(root, Scale::parse(scale).unwrap()).unwrap()
}

impl Song {
    fn run(&mut self, id: &str, args: Value) {
        self.s.run(id, args).unwrap_or_else(|e| panic!("{id}: {e}"));
    }

    fn entries(&self) -> Vec<(String, u32, bool)> {
        let p = self.s.project();
        let of = |e: &Entry| p.props.sections.iter().find(|s| s.id == e.section).unwrap();
        p.props.arrangements[0].entries.iter().map(|e| (of(e).name.clone(), e.times, of(e).varies.is_some())).collect()
    }

    fn items(&self, track: TrackId) -> Vec<Item> {
        self.s.project().track(track).unwrap().lanes[0].items.clone()
    }

    fn variation(&self) -> Section {
        self.s.project().props.sections.iter().find(|s| s.varies.is_some()).expect("there is a variation").clone()
    }
}

fn plain(name: &str, times: u32) -> (String, u32, bool) {
    (name.into(), times, false)
}

#[test]
fn the_last_time_round_of_an_entry_becomes_a_variation_after_the_end_of_the_song() {
    let mut song = song();
    let before = song.s.project().clone();
    song.run("arrangement.make_variation", json!({ "entry": 2 }));
    assert_eq!(song.entries(), [plain("Verse", 1), plain("Chorus", 1), ("Chorus".into(), 1, true), plain("Outro", 1)]);

    // The song ends at 20.8 s, bar 10 (from 0); a bar's gap at 100 bpm.
    let v = song.variation();
    assert!((v.start - 23.2).abs() < 1e-6 && (v.len - 8.0).abs() < 1e-6, "{v:?}");
    let p = song.s.project();
    assert!((p.song_end() - 20.8).abs() < 1e-6 && (p.song_line().unwrap() - 20.8).abs() < 1e-6);
    assert!((song.s.view().cursor - v.start).abs() < 1e-6, "the playhead is on it");
    // At the chorus's own tempo and in its key.
    assert_eq!(p.props.tempo.bpm_at(p.props.tempo.beat_at(v.start + 1.0)), 120.0);
    let bar = p.props.tempo.bar_at_secs(v.start + 1e-6).floor() as u32;
    assert_eq!(key_at_bar(&p.props.keys, bar).unwrap().key, key("C major"));

    // Linked with what it is a copy of; the guitar's part begins in the middle of its item.
    let keys = song.items(song.keys);
    assert_eq!(keys.len(), 4);
    assert_eq!(keys[1].link.unwrap().id, keys[3].link.unwrap().id);
    let gtr = song.items(song.gtr);
    assert!((gtr[1].start - v.start).abs() < 1e-6 && (gtr[1].len - 4.0).abs() < 1e-6 && gtr[1].link.is_some());
    assert_eq!(p.track(song.gtr).unwrap().automation.lanes[0].value_at(v.start + 6.0), Some(-6.0));

    // One undo step, there and back.
    song.s.undo();
    assert_eq!(*song.s.project(), before);
    song.s.redo();
    assert_eq!(song.variation(), v);
}

#[test]
fn a_change_in_the_section_is_one_in_its_variation_until_an_item_there_is_independent() {
    let mut song = song();
    song.run("arrangement.make_variation", json!({ "entry": 2 }));
    let keys = song.items(song.keys);
    let notes = |song: &Song, n: usize| song.items(song.keys)[n].midi().unwrap().clip.notes.len();
    let delete = |song: &mut Song, item: ItemId| {
        song.s.view_mut().selection.items = [item].into();
        song.run("note.delete", json!({ "item": item.to_string(), "notes": "0" }));
    };
    delete(&mut song, keys[1].id);
    assert_eq!((notes(&song, 1), notes(&song, 3)), (3, 3));

    song.s.view_mut().selection.items = [keys[3].id].into();
    song.run("item.make_independent", Value::Null);
    delete(&mut song, keys[3].id);
    assert_eq!((notes(&song, 1), notes(&song, 3)), (3, 2));
}

#[test]
fn going_back_gives_the_arrangement_and_the_timeline_as_they_were() {
    let mut song = song();
    let before = song.s.project().clone();
    song.run("arrangement.make_variation", json!({ "entry": 2 }));
    song.run("arrangement.revert_variation", json!({ "entry": 3 }));
    let after = song.s.project();
    assert_eq!(after.props.sections, before.props.sections);
    assert_eq!(after.props.arrangements, before.props.arrangements);
    assert_eq!(after.props.keys, before.props.keys);
    assert_eq!(after.props.tempo.points(), before.props.tempo.points());
    assert_eq!(after.props.tempo.signatures(), before.props.tempo.signatures());
    assert_eq!(after.tracks, before.tracks, "no item, link or point of automation is left");
    assert_eq!(song.s.view().cursor, 8.0, "a playhead in it goes to the section");
}

#[test]
fn a_variation_that_another_arrangement_plays_stays_and_a_second_one_goes_by_itself() {
    let mut song = song();
    song.run("arrangement.make_variation", json!({ "entry": 2 }));
    song.run("arrangement.duplicate", json!({ "arrangement": "Live" }));
    song.run("arrangement.revert_variation", json!({ "arrangement": "Live", "entry": 3 }));
    let first = song.variation();
    assert_eq!(song.entries()[1], plain("Chorus", 2));

    // Of the verse too: after the first, which lies where it did once that is gone again.
    song.run("arrangement.make_variation", json!({ "arrangement": "Live", "entry": 1 }));
    assert_eq!(song.s.project().props.sections.iter().filter(|s| s.varies.is_some()).count(), 2);
    song.run("arrangement.revert_variation", json!({ "arrangement": "Live 2", "entry": 3 }));
    let left = song.variation();
    assert_eq!(left.name, "Verse");
    assert!((left.start - first.start).abs() < 1e-6, "{left:?}");
}

#[test]
fn a_longer_variation_makes_the_arrangement_longer_and_the_song_not() {
    let mut song = song();
    song.run("arrangement.make_variation", json!({ "entry": 2 }));
    let v = song.variation();
    let secs = |song: &Song| song.s.project().props.arrangements[0].secs(&song.s.project().props.sections);
    let was = secs(&song);
    song.s.view_mut().range = Some((v.start + 4.0, v.start + 8.0 - 2.0));
    song.run("range.insert_silence", Value::Null);
    assert!((secs(&song) - was - 2.0).abs() < 1e-6);
    assert!((song.s.project().song_end() - 20.8).abs() < 1e-6);
    let chorus = song.s.project().props.sections.iter().find(|s| s.name == "Chorus" && s.varies.is_none()).unwrap().len;
    assert_eq!(chorus, 8.0);
}

#[test]
fn applying_the_arrangement_puts_the_variation_in_its_place_as_a_section() {
    let mut song = song();
    song.run("arrangement.make_variation", json!({ "entry": 2 }));
    let keys = song.items(song.keys);
    song.s.view_mut().selection.items = [keys[3].id].into();
    song.run("item.delete", Value::Null);
    song.run("arrangement.apply", Value::Null);
    let p = song.s.project();
    let sections: Vec<(&str, f64, bool)> =
        p.props.sections.iter().map(|s| (s.name.as_str(), s.start.round(), s.varies.is_some())).collect();
    assert_eq!(sections, [("Verse", 0.0, false), ("Chorus", 8.0, false), ("Chorus", 16.0, false), ("Outro", 24.0, false)]);
    assert_eq!(p.song_line(), None);
    let starts: Vec<f64> = song.items(song.keys).iter().map(|i| i.start.round()).collect();
    assert_eq!(starts, [0.0, 8.0, 24.0], "the last chorus is without the keys");
}

#[test]
fn a_variation_is_left_as_a_section_when_what_it_varies_goes_or_it_is_moved_into_the_song() {
    let mut song = song();
    song.run("arrangement.make_variation", json!({ "entry": 2 }));
    let v = song.variation();
    song.run("section.move_to", json!({ "id": v.id.to_string(), "to": 0.0 }));
    assert!(song.s.project().props.sections.iter().all(|s| s.varies.is_none()));
    assert_eq!(song.entries()[2], plain("Chorus", 1), "the entry goes on playing it");
    song.s.undo();

    song.run("section.remove", json!({ "id": v.varies.unwrap().to_string() }));
    assert!(song.s.project().props.sections.iter().any(|s| s.id == v.id && s.varies.is_none()));
}

#[test]
fn what_cannot_be_varied_says_why_and_a_new_arrangement_has_no_variations() {
    let mut song = song();
    song.run("arrangement.make_variation", json!({ "entry": 2 }));
    let why = |song: &mut Song, id: &str, entry: u32| match song.s.run(id, json!({ "arrangement": "Live", "entry": entry })) {
        Err(Error::Refused(why)) => why,
        other => panic!("{other:?}"),
    };
    assert!(why(&mut song, "arrangement.make_variation", 3).contains("is a variation already"));
    assert!(why(&mut song, "arrangement.revert_variation", 1).contains("has no variation"));
    song.run("arrangement.new", json!({ "name": "All" }));
    let p = song.s.project();
    assert_eq!(p.props.arrangements[1].entries.len(), 3);
    song.run("cursor.to_end", Value::Null);
    assert!((song.s.view().cursor - 20.8).abs() < 1e-6);
}
