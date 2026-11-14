//! Comping MIDI in the window (C-7): the gestures on take rows and on the comp do on MIDI
//! takes what they do on audio takes.

use super::*;
use moody_core::{RecordedMidi, add_recordings_with_midi};
use moody_model::{Clip, MidiIn, Note, Op, PPQ, TempoMap, Track};

/// 120 bpm: a tick is this long.
const TICK: f64 = 0.5 / PPQ as f64;

/// Eight quarter notes from beat 0, a semitone apart, from `pitch`; the third is held for
/// three beats when `held`, across the comp's first boundary.
pub fn phrase(pitch: u8, held: bool) -> Clip {
    let len = |i: i64| if held && i == 1 { 3 * PPQ } else { PPQ };
    let notes = (0..8).filter(|i| !held || !(2..4).contains(i)).map(|i| Note::new(i * PPQ, len(i), pitch + i as u8, 100));
    Clip::new(notes.collect(), Vec::new())
}

/// Makes the track on `row` an instrument track with three MIDI takes from 0 to 4 s in
/// place of its audio item: the comp plays take 1 to 1 s (its second note held across
/// that boundary), take 2 to 2 s and take 3 from there. Its take rows are shown.
pub fn comp_midi(rig: &mut Rig, row: usize) {
    let track = rig.tracks()[row].clone();
    let s = rig.app.session_mut();
    s.edit("Keys", |t| {
        for item in track.items() {
            t.apply(Op::RemoveItem(item.id))?;
        }
        let mut props = track.props.clone();
        props.midi_in = Some(MidiIn::default());
        t.apply(Op::SetTrack { id: track.id, props })
    })
    .unwrap();
    for (n, pitch) in [48u8, 60, 72].into_iter().enumerate() {
        let clip = phrase(pitch, n == 0);
        let notes = clip.notes.iter().map(|n| (n.at as f64 * TICK, n.end() as f64 * TICK, *n)).collect();
        let take = RecordedMidi { track: track.id, notes, controls: Vec::new(), from: 0.0, until: 4.0 };
        add_recordings_with_midi(s, vec![], vec![take], false).unwrap();
    }
    let lane = |s: &moody_core::Session, n: usize| s.project().track(track.id).unwrap().lanes[n].id.to_string();
    for (n, start, end) in [(1, 0.0, 1.0), (2, 1.0, 2.0)] {
        s.run("comp.assign", serde_json::json!({ "lane": lane(s, n), "start": start, "end": end })).unwrap();
    }
    s.view_mut().takes_shown.insert(track.id);
    rig.frame(vec![], NONE);
}

/// A window whose first track has three MIDI takes comped (`comp_midi`), above an audio
/// track with an item from 0 to 4 s.
fn keys(test: &str) -> Rig {
    let mut rig = Rig::with_tracks(test, &["keys", "kick"]);
    comp_midi(&mut rig, 0);
    rig
}

/// What a track plays: (on, off, pitch), milliseconds.
fn played(track: &Track, tempo: &TempoMap) -> Vec<(i64, i64, u8)> {
    let ms = |t: f64| (t * 1e3).round() as i64;
    track.played_midi(None, tempo).notes.iter().map(|n| (ms(n.on), ms(n.off), n.note.pitch)).collect()
}

#[test]
fn a_swipe_on_a_midi_take_row_comps_that_range_as_one_undo_step() {
    let mut rig = keys("midi-takes-swipe");
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.0, 2), (2.0, 4.0, 3)]);
    let items = rig.written();
    rig.swipe(rig.on_lane(2.5, 1, 0.5), rig.on_lane(3.5, 1, 0.5));
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.0, 2), (2.0, 2.5, 3), (2.5, 3.5, 1), (3.5, 4.0, 3)]);
    assert_eq!(rig.app.session().undo_title(), Some("Comp range to take"));
    assert_eq!(rig.written(), items, "a swipe changes no item");
    let heard = played(rig.tracks()[0], &rig.tempo());
    assert!(heard.contains(&(2500, 3000, 53)) && heard.contains(&(3500, 4000, 79)), "{heard:?}");
    rig.key(Key::Z, CMD);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.0, 2), (2.0, 4.0, 3)]);
    // Back to the main lane, which has nothing: silence there.
    rig.swipe(rig.on_lane(0.0, 0, 0.5), rig.on_lane(1.0, 0, 0.5));
    assert_eq!(rig.comp(0)[0], (1.0, 2.0, 2));
}

#[test]
fn dragging_a_boundary_between_midi_takes_moves_it_and_cuts_the_held_note_there() {
    let mut rig = keys("midi-takes-boundary");
    let items = rig.written();
    let held = |rig: &Rig| played(rig.tracks()[0], &rig.tempo()).into_iter().find(|n| n.2 == 49).unwrap();
    assert_eq!(held(&rig), (500, 1000, 49), "held for three beats in its take, cut at the boundary");
    rig.drag(rig.at(1.0, 0, 0.5), rig.at(1.5, 0, 0.5), NONE);
    assert_eq!(rig.comp(0), [(0.0, 1.5, 1), (1.5, 2.0, 2), (2.0, 4.0, 3)]);
    assert_eq!(rig.app.session().undo_title(), Some("Move comp boundary"));
    assert_eq!(rig.written(), items, "no note moved");
    assert_eq!(held(&rig), (500, 1500, 49), "the note is heard as far as the boundary now");
    rig.key(Key::Z, CMD);
    assert_eq!(held(&rig), (500, 1000, 49));
}

#[test]
fn a_midi_takes_buttons_mute_and_audition_it_and_its_name_is_edited() {
    let mut rig = keys("midi-takes-buttons");
    for name in ["Main", "Take 2", "Take 3", "Take 4", "New take"] {
        assert!(rig.shows(name), "{name}");
    }
    rig.click(rig.in_take_head(2, "M"), NONE);
    assert!(rig.tracks()[0].lanes[2].mute);
    assert!(played(rig.tracks()[0], &rig.tempo()).iter().all(|n| n.0 < 1000 || n.0 >= 2000), "its range is silent");
    rig.click(rig.in_take_head(2, "M"), NONE);
    rig.click(rig.in_take_head(1, "A"), NONE);
    assert_eq!(rig.app.session().view().audition, Some(rig.tracks()[0].lanes[1].id));
    let name = rig.in_take_head(3, "Take 4");
    rig.click(name, NONE);
    rig.click(name, NONE);
    assert_eq!(rig.app.renaming(), Some("Take 4"));
    rig.key(Key::Backspace, CMD);
    rig.text("Solo");
    rig.key(Key::Enter, NONE);
    assert_eq!(rig.tracks()[0].lanes[3].name, "Solo");
}

#[test]
fn a_midi_take_dragged_to_the_empty_row_gets_a_lane_and_alt_copies_it() {
    let mut rig = keys("midi-takes-move");
    let (take, heard) = (rig.lane_item(2), played(rig.tracks()[0], &rig.tempo()));
    rig.drag(rig.on_lane(1.5, 2, 0.6), rig.on_lane(1.5, 4, 0.6), NONE);
    let t = rig.tracks()[0];
    assert_eq!(t.lanes.len(), 4, "one lane is added, and the one left empty goes");
    assert_eq!(t.lanes[3].items.iter().map(|i| i.id).collect::<Vec<_>>(), [take.id]);
    assert_eq!(rig.comp(0), [(0.0, 1.0, 1), (1.0, 2.0, 3), (2.0, 4.0, 2)], "the comp goes with it");
    assert_eq!(played(rig.tracks()[0], &rig.tempo()), heard, "and the same is heard");
    assert_eq!(rig.app.session().undo_title(), Some("Move take item"));
    // With ⌥ it is copied: the comp stays, and the copy has the take's notes.
    let (from, to) = (rig.on_lane(1.5, 3, 0.6), rig.on_lane(1.5, 4, 0.6));
    rig.press(from, ALT);
    rig.move_to(from + vec2(0.0, 10.0), ALT);
    rig.move_to(to, ALT);
    rig.release(to, ALT);
    let t = rig.tracks()[0];
    assert_eq!(t.lanes.len(), 5);
    assert_eq!(t.lanes[4].items[0].midi().unwrap().clip, take.midi().unwrap().clip);
    assert_eq!(rig.app.session().undo_title(), Some("Copy take item"));
    assert_eq!(played(rig.tracks()[0], &rig.tempo()), heard);
}

#[test]
fn the_top_of_a_midi_comp_sets_its_level_and_its_corners_set_no_fades() {
    let mut rig = keys("midi-comp-shape");
    let shape = |rig: &Rig| rig.tracks()[0].comps[0].clone();
    let top = |rig: &Rig, secs: f64, dx: f32| rig.at(secs, 0, 0.0) + vec2(dx, 5.0);
    rig.drag(top(&rig, 2.5, 0.0), top(&rig, 2.5, 0.0) + vec2(0.0, 30.0), NONE);
    assert!((shape(&rig).gain_db + 3.0).abs() < 1e-3, "{}", shape(&rig).gain_db);
    assert_eq!(rig.app.session().undo_title(), Some("Set comp level"));
    let quieter = rig.tracks()[0].played_midi(None, &rig.tempo()).notes.iter().all(|n| n.vel == 71);
    assert!(quieter, "3 dB down is heard as velocity");
    rig.wait(1.0);
    // Where an audio comp has its fade handle a MIDI comp has only its body: the drag
    // moves the comp, and no fade is set.
    let before = shape(&rig);
    rig.drag(top(&rig, 0.0, 5.0), top(&rig, 0.5, 5.0), NONE);
    let after = shape(&rig);
    assert_eq!((after.fade_in.len, after.fade_out.len), (0.0, 0.0));
    assert!((after.start - before.start - 0.5).abs() < 0.05, "moved as a body drag moves it: {}", after.start);
    assert_eq!(rig.app.session().undo_title(), Some("Move items"), "as a drag of an audio comp's body is");
}

#[test]
fn a_swipe_on_a_midi_take_comps_the_audio_track_of_its_edit_group_too() {
    let mut rig = Rig::with_tracks("midi-takes-group", &["trigger", "kick"]);
    let (trigger, kick) = (rig.tracks()[0].clone(), rig.tracks()[1].id);
    let s = rig.app.session_mut();
    s.edit("Trigger", |t| {
        for item in trigger.items().chain(t.project().track(kick).unwrap().items()).cloned().collect::<Vec<_>>() {
            t.apply(Op::RemoveItem(item.id))?;
        }
        let mut props = trigger.props.clone();
        props.midi_in = Some(MidiIn::default());
        t.apply(Op::SetTrack { id: trigger.id, props })
    })
    .unwrap();
    // Recorded together three times: a group, each track with three takes.
    for n in 0..3 {
        let clip = phrase(36 + n, false);
        let notes = clip.notes.iter().map(|n| (n.at as f64 * TICK, n.end() as f64 * TICK, *n)).collect();
        let midi = RecordedMidi { track: trigger.id, notes, controls: Vec::new(), from: 0.0, until: 4.0 };
        let source = moody_model::Source {
            id: moody_model::SourceId::new(),
            path: format!("kick{n}.wav"),
            hash: format!("kick{n}"),
            rate: 48_000,
            channels: 1,
            frames: 48_000 * 10,
        };
        let audio = moody_core::Recorded { track: kick, source, file_start: 0.0, from: 0.0, until: 4.0 };
        add_recordings_with_midi(s, vec![audio], vec![midi], true).unwrap();
    }
    s.view_mut().takes_shown.insert(trigger.id);
    rig.frame(vec![], NONE);
    assert_eq!(rig.comp(0), [(0.0, 4.0, 3)]);
    assert_eq!(rig.comp(1), rig.comp(0));
    rig.swipe(rig.on_lane(1.0, 1, 0.5), rig.on_lane(2.0, 1, 0.5));
    assert_eq!(rig.comp(0), [(0.0, 1.0, 3), (1.0, 2.0, 1), (2.0, 4.0, 3)]);
    assert_eq!(rig.comp(1), rig.comp(0), "the mic is comped to the same take over the same range");
    // A boundary dragged on the trigger's row moves the mic's.
    rig.drag(rig.at(2.0, 0, 0.5), rig.at(2.5, 0, 0.5), NONE);
    assert_eq!(rig.comp(0)[1], (1.0, 2.5, 1));
    assert_eq!(rig.comp(1), rig.comp(0));
    rig.key(Key::Z, CMD);
    rig.key(Key::Z, CMD);
    assert_eq!((rig.comp(0), rig.comp(1)), (vec![(0.0, 4.0, 3)], vec![(0.0, 4.0, 3)]), "a step each, for both tracks");
}
