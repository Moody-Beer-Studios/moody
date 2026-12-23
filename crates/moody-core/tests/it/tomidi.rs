//! An audio item's notes as a MIDI item (`item.make_notes_midi`): the notes of a line as the
//! Pitch view has them, corrections and all, and those of chords as the network heard them, each
//! where it is heard; on a new track under the audio's, in one undo step.

use crate::warp::{Two, item, two};
use moody_analysis::{Keep, Pitch, Played};
use moody_core::tomidi::Asked;
use moody_core::{Analysis, Error};
use moody_dsp::pitch::Track as Pitched;
use moody_model::*;
use serde_json::{Value, json};
use std::f64::consts::TAU;
use std::sync::{Arc, OnceLock};

const RATE: u32 = 48_000;
const HOP: usize = 192;
/// Three notes of a line, seconds of the source, MIDI and level: the item plays the source from
/// 0.5 s at 1 s on the timeline, so each is heard half a second later.
const LINE: [(f64, f64, f64, f64); 3] = [(1.0, 1.8, 60.1, 0.5), (2.0, 2.8, 64.0, 0.05), (3.0, 3.8, 57.45, 0.5)];

fn hz(midi: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0)
}

/// The line, the last note with a vibrato, handed over as the window hands it.
fn line(k: &mut Two) {
    let source = item(&k.s, k.a).source().unwrap();
    let vibrato = |t: f64| if t > 2.9 { 0.4 * (TAU * 5.0 * t).sin() } else { 0.0 };
    let note = |t: f64| LINE.iter().find(|n| (n.0..n.1).contains(&t));
    let frames = 5 * RATE as usize / HOP;
    let at = |i: usize| (i * HOP) as f64 / RATE as f64;
    let pitch: Vec<f32> = (0..frames).map(|i| note(at(i)).map_or(0.0, |n| hz(n.2 + vibrato(at(i))) as f32)).collect();
    let sure = pitch.iter().map(|h| if *h > 0.0 { 1.0 } else { 0.0 }).collect();
    let pitch = Pitch { track: Pitched::new(RATE as f64, HOP, pitch, sure), level_db: vec![-12.0; frames] };
    let sound: Vec<f32> = (0..5 * RATE as usize)
        .map(|i| i as f64 / RATE as f64)
        .map(|t| note(t).map_or(0.0, |n| (n.3 * (TAU * hz(n.2) * t).sin()) as f32))
        .collect();
    k.s.set_analysis(source, Arc::new(Analysis::of(RATE, &[sound])));
    k.s.set_pitch(source, Arc::new(pitch));
}

/// An A major chord at 1 s of the source and nothing else.
fn chord(k: &mut Two) {
    static HEARD: OnceLock<(Arc<Analysis>, Arc<Played>)> = OnceLock::new();
    let (analysis, played) = HEARD.get_or_init(|| {
        let sound = |i: usize| {
            let u = i as f64 / RATE as f64 - 1.0;
            let string = |p: f64| (1..=10).map(|h| (TAU * hz(p) * h as f64 * u).sin() / h as f64).sum::<f64>();
            if u < 0.0 {
                0.0
            } else {
                ([45.0, 52.0, 57.0, 61.0].into_iter().map(string).sum::<f64>() * 0.1 * (-1.5 * u).exp()) as f32
            }
        };
        let x = [(0..3 * RATE as usize).map(sound).collect::<Vec<f32>>()];
        (Arc::new(Analysis::of(RATE, &x)), Arc::new(Played::of(RATE, &x, &mut |_| {})))
    });
    let source = item(&k.s, k.b).source().unwrap();
    k.s.set_analysis(source, analysis.clone());
    k.s.set_played(source, played.clone());
}

/// Selects the item of the `n`th track and runs the action.
fn make(k: &mut Two, n: usize, args: Value) -> Result<(), Error> {
    let track = k.s.project().tracks[n].id;
    k.s.view_mut().selection.items = [item(&k.s, track).id].into();
    k.s.run("item.make_notes_midi", args)
}

type Made = (Vec<(f64, f64, u8, u8)>, Vec<(f64, u16)>);

/// The notes of the MIDI item on the track under the `n`th, where they are heard: on, off,
/// pitch, velocity; and its bends.
fn made(k: &Two, n: usize) -> Made {
    let project = k.s.project();
    let item = &project.tracks[n + 1].lanes[0].items[0];
    let midi = item.midi().expect("a MIDI item");
    let tempo = &project.props.tempo;
    let notes = midi.heard(item.start, item.end(), tempo).into_iter().map(|(on, off, n)| (on, off, n.pitch, n.vel)).collect();
    (notes, midi.heard_controls(item.start, item.end(), tempo).into_iter().map(|(at, c)| (at, c.value)).collect())
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.03
}

#[test]
fn a_line_becomes_its_notes_where_they_are_heard_on_a_track_under_it_in_one_undo_step() {
    let mut k = two(false);
    let refused = make(&mut k, 0, json!({"plays": "one"})).unwrap_err().to_string();
    assert!(refused.contains("not found yet"), "{refused}");
    line(&mut k);
    let before = k.s.project().clone();
    make(&mut k, 0, json!({"plays": "one"})).unwrap();

    let (notes, bends) = made(&k, 0);
    assert_eq!(notes.iter().map(|n| n.2).collect::<Vec<_>>(), [60, 64, 57]);
    for (n, was) in notes.iter().zip(LINE) {
        assert!(near(n.0, was.0 + 0.5) && near(n.1, was.1 + 0.5), "{notes:?}");
    }
    // The loudest 120, one 20 dB softer well under it.
    assert!(notes[0].3 >= 115 && (45..65).contains(&notes[1].3), "{notes:?}");
    assert!(bends.is_empty());

    let project = k.s.project();
    let (track, audio) = (&project.tracks[1], item(&k.s, k.a));
    assert_eq!((track.props.name.as_str(), project.tracks[2].id), ("0 notes", k.b));
    let midi = &track.lanes[0].items[0];
    assert_eq!((midi.start, midi.len, midi.name.as_deref()), (audio.start, audio.len, Some("0 notes")));
    assert_eq!(project.tracks[0], before.tracks[0], "the audio stays as it was");
    assert_eq!(k.s.view().selection.items, [midi.id].into());
    k.s.run("edit.undo", Value::Null).unwrap();
    assert_eq!(*k.s.project(), before);
}

#[test]
fn what_was_corrected_transposed_or_made_even_comes_out_so() {
    let mut k = two(false);
    line(&mut k);
    let id = item(&k.s, k.a).id.to_string();
    k.s.run("pitch.shift_notes", json!({"item": id, "notes": "2.0", "by": 2.0})).unwrap();
    k.s.view_mut().selection.items = [item(&k.s, k.a).id].into();
    k.s.run("item.set_pitch", json!({"semitones": -12.0})).unwrap();
    make(&mut k, 0, json!({"plays": "one", "even": true, "colour": "#102030"})).unwrap();
    let (notes, _) = made(&k, 0);
    assert_eq!(notes.iter().map(|n| (n.2, n.3)).collect::<Vec<_>>(), [(50, 96), (52, 96), (45, 96)]);
    assert_eq!(k.s.project().tracks[1].props.colour, Some(Colour(0x10, 0x20, 0x30)));
}

#[test]
fn a_vibrato_comes_along_as_pitch_bend_about_its_row() {
    let mut k = two(false);
    line(&mut k);
    make(&mut k, 0, json!({"plays": "one", "bends": true})).unwrap();
    let (notes, bends) = made(&k, 0);
    // The first note is held 10 cents over its row, the second on it: one event each.
    let within = |n: usize| -> Vec<u16> {
        bends.iter().filter(|b| b.0 > notes[n].0 - 1e-3 && b.0 < notes[n].1 - 1e-3).map(|b| b.1).collect()
    };
    assert_eq!(within(0).len(), 1);
    assert!((within(0)[0] as f64 - (8192.0 + 0.05 * 8192.0)).abs() < 60.0, "{bends:?}");
    assert!(within(1).len() == 1 && within(1)[0].abs_diff(8192) < 60, "{bends:?}");
    // The third swings 40 cents either way about 45 cents over its row.
    let swing = within(2);
    let (lo, hi) = (*swing.iter().min().unwrap() as f64, *swing.iter().max().unwrap() as f64);
    let cents = |v: f64| (v - 8192.0) / 8192.0 * 200.0;
    assert!((cents(lo) - 5.0).abs() < 6.0 && (cents(hi) - 85.0).abs() < 6.0, "{} to {}", cents(lo), cents(hi));
}

#[test]
fn notes_go_with_a_stretched_a_reversed_and_a_trimmed_item() {
    let mut k = two(false);
    line(&mut k);
    let was = item(&k.s, k.a);
    let id = was.id.to_string();
    let asked = Asked::default();
    // Twice as long, tape speed: each note twice as late and as long, an octave down.
    k.s.run("item.stretch_to", json!({"item": id, "start": 1.0, "end": 17.0})).unwrap();
    k.s.view_mut().selection.items = [was.id].into();
    k.s.run("item.toggle_varispeed", Value::Null).unwrap();
    let heard = k.s.notes_heard(&item(&k.s, k.a), asked).unwrap().notes;
    assert!(near(heard[0].0, 2.0) && near(heard[0].1, 3.6), "{heard:?}");
    assert_eq!(heard.iter().map(|n| n.2.pitch).collect::<Vec<_>>(), [48, 52, 45]);
    // Backwards: the last note first.
    let back = Item { reversed: true, ..was.clone() };
    let heard = k.s.notes_heard(&back, asked).unwrap().notes;
    assert!(heard.iter().any(|n| n.2.pitch == 57 && near(n.0, 9.0 - 3.3) && near(n.1, 9.0 - 2.5)), "{heard:?}");
    // Cut in the first note: it starts at the item's start, and the third is not in it.
    let cut = Item::new(was.source().unwrap(), 10.0, 1.5, 1.4);
    let heard = k.s.notes_heard(&cut, asked).unwrap().notes;
    assert_eq!(heard.iter().map(|n| n.2.pitch).collect::<Vec<_>>(), [60, 64]);
    assert!(heard[0].0 == 10.0 && near(heard[0].1, 10.4), "{heard:?}");
}

#[test]
fn a_chord_becomes_its_notes_together_and_is_known_for_one() {
    let mut k = two(false);
    chord(&mut k);
    let it = item(&k.s, k.b);
    assert_eq!(k.s.several_at_once(&[&it]), Some(true));
    assert_eq!(k.s.several_at_once(&[&it, &item(&k.s, k.a)]), None, "the other is not listened to yet");
    make(&mut k, 1, Value::Null).unwrap();
    let (notes, _) = made(&k, 1);
    for pitch in [45, 52, 57] {
        assert!(notes.iter().any(|n| n.2 == pitch && (n.0 - 1.5).abs() < 0.06 && n.3 > 100), "{pitch} in {notes:?}");
    }
    let of = |keep| k.s.notes_heard(&it, Asked { several: true, keep, ..Asked::default() }).unwrap();
    let (fewer, more) = (of(Keep::Fewer), of(Keep::More));
    assert!(fewer.notes.len() + fewer.left_out.len() >= more.notes.len() && more.left_out.is_empty(), "{fewer:?} {more:?}");
}

#[test]
fn items_of_one_track_go_on_one_track_and_what_has_no_notes_is_refused() {
    let mut k = two(false);
    line(&mut k);
    let first = item(&k.s, k.a);
    k.s.view_mut().selection.items = [first.id].into();
    k.s.run("item.split_at", json!({"seconds": 2.4})).unwrap();
    let ids: Vec<String> = k.s.project().tracks[0].lanes[0].items.iter().map(|i| i.id.to_string()).collect();
    assert_eq!(ids.len(), 2);
    k.s.run("item.make_notes_midi", json!({"items": ids.join(","), "plays": "one"})).unwrap();
    let track = &k.s.project().tracks[1];
    assert_eq!((track.props.name.as_str(), track.lanes.len(), track.lanes[0].items.len()), ("A notes", 1, 2));
    // Where nothing is sung.
    let silent = Item::new(first.source().unwrap(), 30.0, 0.5, 4.2);
    let lane = k.s.project().tracks[0].lanes[0].id;
    let id = silent.id;
    k.s.edit("Add", |t| t.apply(Op::InsertItem { lane, item: silent })).unwrap();
    let before = k.s.project().clone();
    let why = k.s.run("item.make_notes_midi", json!({"items": id.to_string(), "plays": "one"})).unwrap_err().to_string();
    assert!(why.contains("no notes"), "{why}");
    assert_eq!(*k.s.project(), before);
}
