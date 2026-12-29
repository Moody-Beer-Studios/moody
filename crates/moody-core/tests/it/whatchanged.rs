//! What changed between two versions of a song (`#whatchanged`): made as a user makes them, by
//! editing a copy, and said in words.

use moody_core::whatchanged::{WhatChanged, what_changed};
use moody_core::{Session, Store, insert_time};
use moody_model::*;
use serde_json::json;

fn source(name: &str) -> Source {
    let (id, path) = (SourceId::new(), format!("audio/{name}.wav"));
    Source { id, path, hash: name.into(), rate: 48_000, channels: 1, frames: 48_000 * 60 }
}

fn named(source: &Source, start: f64, len: f64, offset: f64, name: &str) -> Item {
    Item { name: Some(name.into()), ..Item::new(source.id, start, len, offset) }
}

/// At 120, two seconds a bar: Intro 2 bars, Verse 8, Chorus 4. A guitar of two takes, the
/// second muted; a bass of a note each beat of the verse; a vocal in one take from the verse on.
fn song() -> Project {
    let mut p = Project::new();
    p.props.sections = vec![Section::new("Intro", 0.0, 4.0), Section::new("Verse", 4.0, 16.0), Section::new("Chorus", 20.0, 8.0)];
    let (one, two, voice) = (source("one"), source("two"), source("voice"));
    let (mut guitar, mut bass, mut vocal) = (Track::new("Guitar"), Track::new("Bass"), Track::new("Vocal"));
    guitar.lanes[0].items = vec![named(&one, 4.0, 16.0, 0.0, "Take 1")];
    let mut lane = Lane::new("Take 2");
    lane.items = vec![Item { mute: true, ..named(&two, 4.0, 16.0, 0.0, "Take 2") }];
    guitar.lanes.push(lane);
    let notes = (0..32).map(|n| Note::new(n * PPQ, PPQ / 2, 40, 100)).collect();
    bass.lanes[0].items = vec![Item::new_midi(Clip::new(notes, Vec::new()), 4.0, 16.0)];
    vocal.lanes[0].items = vec![named(&voice, 4.0, 24.0, 0.0, "Lead")];
    p.sources = vec![one, two, voice];
    p.tracks = vec![guitar, bass, vocal];
    p
}

/// The changes as "Part / Track: what (bars)".
fn said(w: &WhatChanged) -> Vec<String> {
    let mut under = String::new();
    let mut out = Vec::new();
    for line in w.text().lines().filter(|l| !l.is_empty()) {
        match line.strip_prefix("  ") {
            Some(what) => out.push(format!("{under} / {what}")),
            None => under = line.into(),
        }
    }
    out
}

fn between(then: &Project, now: &Project) -> Vec<String> {
    said(&what_changed(then, now))
}

fn edited(p: &Project, f: impl FnOnce(&mut Project)) -> Project {
    let mut p = p.clone();
    f(&mut p);
    p
}

#[test]
fn a_song_against_itself_has_no_changes() {
    let p = song();
    let w = what_changed(&p, &p.clone());
    assert_eq!(w.text(), "");
    assert!(w.same_song);
    assert_eq!(w.parts.len(), 3);
}

#[test]
fn bars_put_into_a_section_make_it_longer_and_what_moved_along_is_no_change() {
    let p = song();
    let mut s = Session::new(p.clone());
    // Two empty bars in the middle of the verse; what follows moves four seconds later.
    s.edit("Insert", |t| insert_time(t, 12.0, &TempoMap::default(), 8.0).map(|_| ())).unwrap();
    assert_eq!(between(&p, s.project()), ["Verse / 2 bars longer: 8 → 10"]);
    assert_eq!(between(s.project(), &p), ["Verse / 2 bars shorter: 10 → 8"]);
    // And what is changed after them is said where it is now.
    let louder = edited(s.project(), |p| {
        let Content::Midi(midi) = &mut p.tracks[1].lanes[0].items.last_mut().unwrap().content else { unreachable!() };
        midi.clip_mut().notes.last_mut().unwrap().pitch = 45;
    });
    assert_eq!(between(&p, &louder), ["Verse / 2 bars longer: 8 → 10", "Verse / Bass: 1 note changed (bar 12)"]);
}

#[test]
fn bars_put_into_a_song_without_sections_move_nothing_either() {
    let p = edited(&song(), |p| p.props.sections.clear());
    let mut s = Session::new(p.clone());
    s.edit("Insert", |t| insert_time(t, 12.0, &TempoMap::default(), 8.0).map(|_| ())).unwrap();
    assert_eq!(between(&p, s.project()), Vec::<String>::new());
}

#[test]
fn a_chorus_played_once_more_says_what_plays_in_its_new_bars() {
    let p = song();
    let now = edited(&p, |p| {
        p.props.sections[2].len = 16.0;
        let lead = p.tracks[2].lanes[0].items[0].split_at(20.0).1;
        p.tracks[2].lanes[0].items.push(Item { id: ItemId::new(), start: 28.0, ..lead });
    });
    assert_eq!(between(&p, &now), ["Chorus / 4 bars longer: 4 → 8", "Chorus / Vocal: “Lead” plays now (bars 15 – 18)"]);
}

#[test]
fn a_tempo_change_is_said_once_and_moves_nothing() {
    let p = song();
    let mut s = Session::new(p.clone());
    s.run("tempo.set", json!({ "bpm": 100.0, "at_bar": 1 })).unwrap();
    assert_eq!(between(&p, s.project()), ["The whole song / Tempo 120 → 100"]);
}

#[test]
fn a_tempo_of_one_section_is_said_there() {
    let p = song();
    let mut s = Session::new(p.clone());
    s.run("tempo.set", json!({ "bpm": 132.0, "at_bar": 11 })).unwrap();
    assert_eq!(between(&p, s.project()), ["Chorus / Tempo 120 → 132"]);
}

#[test]
fn a_long_take_that_another_tempo_carries_further_was_not_edited() {
    let mut p = song();
    // The voice ends with the verse; slower there, it ends sooner in bars, faster, later.
    p.tracks[2].lanes[0].items[0].len = 16.0;
    for bpm in [90.0, 160.0] {
        let mut s = Session::new(p.clone());
        s.run("tempo.set", json!({ "bpm": bpm, "at_bar": 5 })).unwrap();
        let said = between(&p, s.project());
        assert!(said.iter().all(|l| l.contains("empo")), "{bpm}: {said:#?}");
    }
}

#[test]
fn a_comp_of_two_takes_says_only_where_the_other_plays() {
    let p = song();
    let now = edited(&p, |p| {
        let one = p.tracks[0].lanes[0].items[0].clone();
        let (a, b) = one.split_at(12.0);
        p.tracks[0].lanes[0].items = vec![a, Item { mute: true, ..b }];
        let two = p.tracks[0].lanes[1].items[0].split_at(12.0);
        p.tracks[0].lanes[1].items = vec![two.0, Item { mute: false, ..two.1 }];
    });
    let said = between(&p, &now);
    assert!(said.iter().any(|l| l.contains("“Take 2” plays now (bars 7 – 10)")), "{said:#?}");
    assert!(said.iter().all(|l| l.starts_with("Verse / Guitar")), "{said:#?}");
}

#[test]
fn another_take_and_a_new_recording_are_told_apart() {
    let p = song();
    let now = edited(&p, |p| {
        p.tracks[0].lanes[0].items[0].mute = true;
        p.tracks[0].lanes[1].items[0].mute = false;
        let again = source("again");
        p.tracks[2].lanes[0].items[0] = named(&p.sources[2].clone(), 4.0, 16.0, 0.0, "Lead");
        p.tracks[2].lanes[0].items.push(named(&again, 20.0, 8.0, 0.0, "Lead 2"));
        p.sources.push(again);
    });
    assert_eq!(
        between(&p, &now),
        [
            "Verse / Guitar: Another take plays: “Take 2” where “Take 1” was (bars 3 – 10)",
            "Chorus / Vocal: Recorded again: “Lead 2” where “Lead” was (bars 11 – 14)",
        ]
    );
}

#[test]
fn a_take_recorded_and_not_chosen_is_added_muted() {
    let p = song();
    let now = edited(&p, |p| {
        let three = source("three");
        p.tracks[0].lanes[1].items.push(Item { mute: true, ..named(&three, 20.0, 4.0, 0.0, "Take 3") });
        p.sources.push(three);
    });
    assert_eq!(between(&p, &now), ["Chorus / Guitar: “Take 3” added, muted (bars 11 – 12)"]);
}

#[test]
fn notes_are_counted_as_changed_added_and_taken_out() {
    let p = song();
    let now = edited(&p, |p| {
        let item = &mut p.tracks[1].lanes[0].items[0];
        let Content::Midi(midi) = &mut item.content else { unreachable!() };
        let clip = midi.clip_mut();
        clip.notes[4].vel = 60;
        clip.notes[5].at += 60;
        clip.notes[6].pitch = 43;
        clip.notes.remove(12);
        clip.notes.push(Note::new(7 * PPQ + PPQ / 2, 100, 52, 90));
        clip.notes.push(Note::new(8 * PPQ + PPQ / 2, 100, 52, 90));
        clip.sort();
    });
    assert_eq!(between(&p, &now), ["Verse / Bass: 3 notes changed, 2 added, 1 taken out (bars 4 – 6)"]);
}

#[test]
fn an_item_moved_turned_up_or_split_is_said_as_that() {
    let p = song();
    let vocal = |p: &mut Project, f: &dyn Fn(&mut Item)| f(&mut p.tracks[2].lanes[0].items[0]);
    let moved = edited(&p, |p| vocal(p, &|i| i.start += 0.5));
    let verse = between(&p, &moved);
    assert_eq!(verse[0], "Verse / Vocal: “Lead” moved 1 beat later (bars 3 – 10)", "{verse:#?}");
    // One item over two sections, turned up, is one change.
    let louder = edited(&p, |p| vocal(p, &|i| i.gain_db += 3.0));
    assert_eq!(between(&p, &louder), ["Verse / Vocal: “Lead” 3 dB louder (bars 3 – 14)"]);
    // A split that is heard as nothing is nothing.
    let split = edited(&p, |p| {
        let items = &mut p.tracks[2].lanes[0].items;
        let (a, b) = items[0].split_at(11.0);
        *items = vec![a, b];
    });
    assert_eq!(between(&p, &split), Vec::<String>::new());
    let trimmed = edited(&p, |p| p.tracks[0].lanes[0].items[0] = p.tracks[0].lanes[0].items[0].split_at(6.0).1);
    let words = between(&p, &trimmed);
    assert!(words.len() == 1 && words[0].contains("starts elsewhere"), "{words:#?}");
}

#[test]
fn a_section_taken_out_and_one_that_is_new_say_how_long_they_are() {
    let p = song();
    // The verse cut out of the song: the chorus and its music move up.
    let now = edited(&p, |p| {
        p.props.sections.remove(1);
        p.props.sections[1].start = 4.0;
        p.tracks[0].lanes.truncate(1);
        p.tracks[0].lanes[0].items.clear();
        p.tracks[1].lanes[0].items.clear();
        let lead = &mut p.tracks[2].lanes[0].items[0];
        *lead = lead.split_at(20.0).1;
        lead.start = 4.0;
    });
    assert_eq!(between(&p, &now), ["Verse / Taken out: 8 bars, with 3 items"]);
    assert_eq!(between(&now, &p), ["Verse / New: 8 bars, with 3 items"]);
    let w = what_changed(&p, &now);
    let names: Vec<&str> = w.parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Intro", "Verse", "Chorus"], "the one that is gone stands where it was");
}

#[test]
fn sections_drawn_over_music_that_was_there_change_no_music() {
    let p = song();
    let bare = edited(&p, |p| p.props.sections.clear());
    let words = between(&bare, &p);
    assert_eq!(words.len(), 3, "{words:#?}");
    assert!(words.iter().all(|w| w.ends_with("Marked as a section, over what was there")), "{words:#?}");
    let some = edited(&p, |p| p.props.sections.truncate(2));
    assert_eq!(between(&some, &p), ["Chorus / Marked as a section, over what was there"]);
}

#[test]
fn a_section_made_anew_goes_by_its_name_and_one_renamed_by_its_id() {
    let p = song();
    let now = edited(&p, |p| {
        p.props.sections[1] = Section::new("verse ", 4.0, 16.0);
        p.props.sections[2].name = "Refrain".into();
    });
    assert_eq!(
        between(&p, &now),
        ["verse / Renamed, was “Verse”", "Refrain / Renamed, was “Chorus”"]
            .map(String::from)
            .map(|s| s.replace("verse /", "verse  /"))
    );
}

#[test]
fn the_mix_is_said_in_levels_and_names() {
    let mut p = song();
    let reverb = Track::new("Reverb");
    p.tracks[2].props.sends.push(Send::new(reverb.id, -12.0));
    p.tracks[2].props.fx = vec![FxSlot::new(FxKind::builtin("delay")), FxSlot::new(FxKind::builtin("compressor"))];
    p.tracks.push(reverb);
    let now = edited(&p, |p| {
        p.tracks[0].props.gain_db = -2.0;
        p.tracks[0].props.pan = -0.4;
        p.tracks[1].props.fx.push(FxSlot::new(FxKind::builtin("saturator")));
        let vocal = &mut p.tracks[2].props;
        vocal.sends[0].gain_db = -9.0;
        vocal.fx[0].bypass = true;
        vocal.fx.remove(1);
        p.props.master.gain_db = 1.0;
    });
    assert_eq!(
        between(&p, &now),
        [
            "Mix / Master: Fader up 1 dB: 0.0 → +1.0",
            "Mix / Guitar: Fader down 2 dB: 0.0 → −2.0",
            "Mix / Guitar: Pan C → L40",
            "Mix / Bass: Saturator added",
            "Mix / Vocal: Delay bypassed",
            "Mix / Vocal: Compressor taken out",
            "Mix / Vocal: Send to Reverb −12.0 → −9.0 dB",
        ]
    );
}

#[test]
fn a_track_added_taken_out_or_renamed_is_said_once() {
    let p = song();
    let now = edited(&p, |p| {
        p.tracks.remove(1);
        p.tracks[0].props.name = "Guitar left".into();
        p.tracks.push(Track::new("Keys"));
    });
    assert_eq!(
        between(&p, &now),
        [
            "The whole song / Guitar left: Renamed, was “Guitar”",
            "The whole song / Bass: Track taken out, with 1 item",
            "The whole song / Keys: Track added",
        ]
    );
}

#[test]
fn a_place_is_found_at_the_same_beat_of_the_same_section() {
    let p = song();
    let mut s = Session::new(p.clone());
    s.edit("Insert", |t| insert_time(t, 12.0, &TempoMap::default(), 8.0).map(|_| ())).unwrap();
    s.run("tempo.set", json!({ "bpm": 60.0, "at_bar": 1 })).unwrap();
    let w = what_changed(&p, s.project());
    let near = |a: Option<f64>, b: f64| assert!(a.is_some_and(|a| (a - b).abs() < 1e-6), "{a:?} is not {b}");
    // The chorus starts at 20 s then; now after 2 + 10 bars of 4 s.
    near(w.to_now(21.0), 50.0);
    near(w.to_then(50.0), 21.0);
    // After the two new bars in the verse, the same music; in them, nowhere in the older one.
    near(w.to_now(13.0), 8.0 + 6.0 * 4.0 + 2.0);
    assert_eq!(w.to_then(8.0 + 5.0 * 4.0), None);
    assert_eq!(w.to_now(500.0), None);
}

#[test]
fn two_songs_with_nothing_in_common_are_not_versions_of_one() {
    assert!(!what_changed(&song(), &song()).same_song, "alike in name only");
}

#[test]
fn a_version_is_read_without_writing_beside_it() {
    let dir = crate::scratch("whatchanged_read");
    let store = Store::create(&dir.join("Song")).unwrap();
    store.save(&song()).unwrap();
    let old = std::fs::read_to_string(store.document()).unwrap().replacen("\"format\": 8", "\"format\": 7", 1);
    std::fs::write(store.document(), old).unwrap();
    let files = || std::fs::read_dir(store.dir()).unwrap().count();
    let before = files();
    let (_, p) = Store::read(store.dir()).unwrap();
    assert_eq!((p.tracks.len(), files()), (3, before));
}
