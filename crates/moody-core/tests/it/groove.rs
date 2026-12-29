//! A groove read from a performance and put on another part (issue 433): from notes and from
//! hits, onto notes and onto audio, timing and accents each by their own strength, one undo
//! step, the performance left as it was.

use crate::quantize::{Song, hits};
use moody_core::groove::{Asked, Groove, Hit, Strength, apply};
use moody_model::*;
use serde_json::Value;

const FULL: Strength = Strength { timing: 1.0, accents: 1.0 };

/// 120 bpm: a beat is half a second, 10 ms are 19.2 ticks.
fn notes(song: &mut Song, track: usize, start_bar: u32, bars: u32, notes: Vec<Note>) -> ItemId {
    let item = Item::new_midi(Clip::new(notes, Vec::new()), start_bar as f64 * 2.0, bars as f64 * 2.0);
    let (id, lane) = (item.id, song.tracks[track].1);
    song.s.edit("Add", |t| t.apply(Op::InsertItem { lane, item })).unwrap();
    id
}

/// Flat notes `step` beats apart over `beats`, all on `pitch` at velocity 90.
fn flat(beats: f64, step: f64, pitch: u8) -> Vec<Note> {
    let n = (beats / step).round() as i64;
    (0..n).map(|i| Note::new((i as f64 * step * PPQ as f64).round() as i64, 100, pitch, 90)).collect()
}

/// (tick, velocity) of an item's notes.
fn ticks(song: &Song, id: ItemId) -> Vec<(i64, u8)> {
    song.get(id).midi().unwrap().clip.notes.iter().map(|n| (n.at, n.vel)).collect()
}

fn put(song: &mut Song, groove: &Groove, strength: Strength) -> Result<(), moody_core::Error> {
    song.s.edit("Apply groove", |t| apply(t, groove, strength))
}

/// Two bars of eighths: every off-beat 40 ticks late, the back beats hard, the off-beats soft,
/// and the second bar's last off-beat later still.
fn played() -> Vec<Note> {
    (0..16)
        .map(|i| {
            let late = if i == 15 { 80 } else { 40 * (i % 2) };
            Note::new(
                i * 480 + late,
                100,
                42,
                if i % 4 == 2 {
                    115
                } else if i % 2 == 0 {
                    95
                } else {
                    65
                },
            )
        })
        .collect()
}

#[test]
fn a_two_bar_loop_gives_its_timing_and_accents_to_a_flat_part_elsewhere() {
    let mut song = Song::new(2);
    let source = notes(&mut song, 0, 0, 2, played());
    let target = notes(&mut song, 1, 7, 4, flat(16.0, 0.5, 60));
    song.select(&[source]);
    let was = song.get(source);
    let groove = song.s.groove(Asked::default()).unwrap();
    assert_eq!((groove.step, groove.bars.len()), (0.5, 2));
    song.select(&[target]);
    put(&mut song, &groove, FULL).unwrap();
    let got = ticks(&song, target);
    let mean = played().iter().map(|n| n.vel as f64).sum::<f64>() / 16.0;
    for (i, (at, vel)) in got.iter().enumerate() {
        // The loop comes round twice in four bars.
        let from = played()[i % 16];
        assert_eq!(*at, from.at + (i as i64 / 16) * 16 * 480, "note {i}");
        assert!((*vel as f64 - (90.0 + from.vel as f64 - mean)).abs() <= 1.0, "note {i}: {vel}");
    }
    assert_eq!(song.get(source), was, "the performance is as it was");
    song.s.run("edit.undo", Value::Null).unwrap();
    assert_eq!(ticks(&song, target), flat(16.0, 0.5, 60).iter().map(|n| (n.at, n.vel)).collect::<Vec<_>>());
}

#[test]
fn timing_and_accents_each_go_by_their_own_strength() {
    let mut song = Song::new(2);
    let source = notes(&mut song, 0, 0, 2, played());
    let target = notes(&mut song, 1, 4, 2, flat(8.0, 0.5, 60));
    song.select(&[source]);
    let groove = song.s.groove(Asked::default()).unwrap();
    song.select(&[target]);
    put(&mut song, &groove, Strength { timing: 0.5, accents: 0.0 }).unwrap();
    let got = ticks(&song, target);
    assert!(got.iter().all(|(_, vel)| *vel == 90));
    assert_eq!((got[0].0, got[1].0, got[15].0), (0, 500, 15 * 480 + 40));
    song.s.run("edit.undo", Value::Null).unwrap();
    put(&mut song, &groove, Strength { timing: 0.0, accents: 1.0 }).unwrap();
    let got = ticks(&song, target);
    assert!(got.iter().enumerate().all(|(i, (at, _))| *at == i as i64 * 480));
    assert!(got[2].1 > got[0].1 && got[0].1 > got[1].1);
    // Put on again, nothing is left to change.
    assert!(put(&mut song, &groove, Strength { timing: 0.0, accents: 1.0 }).is_err());
}

#[test]
fn a_loop_played_several_times_is_averaged_and_a_length_can_be_asked() {
    let tempo = TempoMap::default();
    let round = |bar: usize, late: f64| (0..4).map(move |b| Hit { beat: (bar * 4 + b) as f64 + late, vel: 80.0 });
    let hits: Vec<Hit> =
        [0.01, 0.03, 0.02, 0.06, 0.03, 0.01, 0.02, 0.02].iter().enumerate().flat_map(|(n, l)| round(n, *l)).collect();
    let whole = Groove::of(&hits, &tempo, 0, 32.0, Asked::default()).unwrap();
    assert_eq!(whole.bars.len(), 4);
    assert!((whole.bars[0][0].unwrap().push - 0.02).abs() < 1e-9 && (whole.bars[3][0].unwrap().push - 0.04).abs() < 1e-9);
    let one = Groove::of(&hits, &tempo, 0, 32.0, Asked { bars: Some(1), step: None }).unwrap();
    assert_eq!(one.bars.len(), 1);
    assert!((one.bars[0][0].unwrap().push - 0.025).abs() < 1e-9);
}

#[test]
fn a_swung_loop_swings_straight_eighths_and_leaves_a_part_that_swings_already() {
    let tempo = TempoMap::default();
    let third = 2.0 / 3.0;
    let hits: Vec<Hit> = (0..8).flat_map(|b| [b as f64, b as f64 + third]).map(|beat| Hit { beat, vel: 90.0 }).collect();
    let groove = Groove::of(&hits, &tempo, 0, 8.0, Asked::default()).unwrap();
    assert_eq!(groove.step, 0.5);
    let straight: Vec<Hit> = (0..16).map(|i| Hit { beat: i as f64 * 0.5, vel: 90.0 }).collect();
    let to = |hits: &[Hit]| groove.moves(hits, &tempo, 0, 1.0).iter().map(|m| m.0).collect::<Vec<_>>();
    for got in [to(&straight), to(&hits)] {
        assert!(got.iter().zip(&hits).all(|(g, h)| (g - h.beat).abs() < 1e-9), "{got:?}");
    }
    // Sixteenths between the eighths keep their order, each between its neighbours.
    let fine: Vec<Hit> = (0..32).map(|i| Hit { beat: i as f64 * 0.25, vel: 90.0 }).collect();
    assert!(to(&fine).windows(2).all(|w| w[1] - w[0] > 0.1), "{:?}", to(&fine));
}

#[test]
fn a_flam_and_a_strummed_chord_stay_what_they_are() {
    let mut song = Song::new(2);
    let source = notes(&mut song, 0, 0, 2, played());
    // On the first off-beat: a grace note 40 ticks before the stroke, and a chord strummed over 30.
    let part = vec![
        Note::new(440, 20, 38, 40),
        Note::new(480, 100, 38, 110),
        Note::new(1440, 400, 60, 90),
        Note::new(1455, 400, 64, 90),
        Note::new(1470, 400, 67, 90),
    ];
    let target = notes(&mut song, 1, 4, 2, part);
    song.select(&[source]);
    let groove = song.s.groove(Asked::default()).unwrap();
    song.select(&[target]);
    put(&mut song, &groove, FULL).unwrap();
    let got = ticks(&song, target);
    assert_eq!(got.iter().map(|n| n.0).collect::<Vec<_>>(), vec![480, 520, 1480, 1495, 1510]);
    assert!(got[1].1 - got[0].1 >= 60, "the grace note is still soft: {got:?}");
}

#[test]
fn a_hat_stays_under_the_snare_when_both_take_the_accents() {
    let mut song = Song::new(2);
    let source = notes(&mut song, 0, 0, 2, played());
    let mut part: Vec<Note> = flat(8.0, 0.5, 42).into_iter().map(|n| Note { vel: 50, ..n }).collect();
    part.extend([1, 3, 5, 7].map(|b| Note::new(b * PPQ, 100, 38, 100)));
    let target = notes(&mut song, 1, 2, 2, part);
    song.select(&[source]);
    let groove = song.s.groove(Asked::default()).unwrap();
    song.select(&[target]);
    put(&mut song, &groove, FULL).unwrap();
    let item = song.get(target);
    let of =
        |pitch: u8| item.midi().unwrap().clip.notes.iter().filter(move |n| n.pitch == pitch).map(|n| n.vel).collect::<Vec<_>>();
    assert!(of(42).iter().max() < of(38).iter().min(), "{:?} {:?}", of(42), of(38));
    assert!(of(42).iter().max() > of(42).iter().min());
}

#[test]
fn only_the_selected_notes_take_the_groove_and_they_stay_selected() {
    let mut song = Song::new(2);
    let source = notes(&mut song, 0, 0, 2, played());
    let target = notes(&mut song, 1, 4, 2, flat(8.0, 0.5, 60));
    song.select(&[source]);
    let groove = song.s.groove(Asked::default()).unwrap();
    song.select(&[target]);
    song.s.view_mut().selection.notes = [(target, 1), (target, 2)].into();
    put(&mut song, &groove, Strength { timing: 1.0, accents: 0.0 }).unwrap();
    let got = ticks(&song, target);
    assert_eq!((got[1].0, got[3].0), (520, 3 * 480));
    assert_eq!(song.s.view().selection.notes, [(target, 1), (target, 2)].into());
}

#[test]
fn a_downbeat_played_early_is_not_lost_before_the_item() {
    let mut song = Song::new(2);
    let early: Vec<Note> = (0..8).map(|i| Note::new(i * PPQ + 60, 100, 36, 90)).collect();
    let source = notes(&mut song, 0, 1, 2, early.iter().map(|n| Note { at: n.at - 100, ..*n }).filter(|n| n.at >= 0).collect());
    let target = notes(&mut song, 1, 4, 2, flat(8.0, 1.0, 60));
    song.select(&[source]);
    let groove = song.s.groove(Asked::default()).unwrap();
    song.select(&[target]);
    put(&mut song, &groove, FULL).unwrap();
    let got = ticks(&song, target);
    assert_eq!((got.len(), got[0].0, got[1].0), (8, 0, PPQ - 40));
    let item = song.get(target);
    assert_eq!(item.midi().unwrap().heard(item.start, item.end(), &TempoMap::default()).len(), 8);
}

#[test]
fn a_recorded_loop_gives_notes_its_timing_and_its_loud_hits() {
    let mut song = Song::new(2);
    let at: Vec<f64> = (0..8).map(|i| 0.5 + i as f64 * 0.25 + if i % 2 == 1 { 0.02 } else { 0.0 }).collect();
    // The off-beats 12 dB under the beats.
    let (loud, soft): (Vec<_>, Vec<_>) = at.iter().enumerate().partition(|(i, _)| i % 2 == 0);
    let times = |v: Vec<(usize, &f64)>| v.into_iter().map(|(_, t)| *t).collect::<Vec<f64>>();
    let quiet = hits(4.0, &times(soft));
    let audio: Vec<f32> = hits(4.0, &times(loud)).iter().zip(quiet).map(|(a, b)| a + 0.25 * b).collect();
    let source = song.put(0, audio);
    let target = notes(&mut song, 1, 6, 2, flat(8.0, 0.5, 60));
    song.select(&[source]);
    assert_eq!(song.heard(source).len(), 8, "every hit is heard");
    let groove = song.s.groove(Asked::default()).unwrap();
    song.select(&[target]);
    put(&mut song, &groove, FULL).unwrap();
    let got = ticks(&song, target);
    for (i, (at, vel)) in got.iter().enumerate() {
        let late = if i % 2 == 1 { 38 } else { 0 };
        assert!((at - i as i64 * 480 - late).abs() <= 2, "note {i} at {at}");
        assert_eq!(*vel > 90, i % 2 == 0, "note {i}: {vel}");
    }
}

#[test]
fn a_groove_moves_the_hits_of_an_audio_item_and_refuses_accents_alone() {
    let mut song = Song::new(2);
    let source = notes(&mut song, 0, 0, 2, played());
    let at: Vec<f64> = (1..12).map(|i| i as f64 * 0.25).collect();
    let target = song.put(1, hits(3.5, &at));
    song.select(&[source]);
    let groove = song.s.groove(Asked::default()).unwrap();
    song.select(&[target]);
    assert!(put(&mut song, &groove, Strength { timing: 0.0, accents: 1.0 }).is_err());
    put(&mut song, &groove, FULL).unwrap();
    let late = 40.0 / PPQ as f64 * 0.5;
    for (i, got) in (1..12).zip(song.heard(target)) {
        let want = i as f64 * 0.25 + if i % 2 == 1 { late } else { 0.0 };
        assert!((got - want).abs() < 0.0006, "hit {i} at {got} for {want}");
    }
}

#[test]
fn nothing_selected_or_nothing_played_is_refused() {
    let mut song = Song::new(1);
    let empty = notes(&mut song, 0, 0, 2, Vec::new());
    assert!(song.s.groove(Asked::default()).is_err());
    song.select(&[empty]);
    assert!(song.s.groove(Asked::default()).is_err());
    let hit = [Hit { beat: 0.0, vel: 90.0 }];
    let groove = Groove::of(&hit, &TempoMap::default(), 0, 4.0, Asked::default()).unwrap();
    song.select(&[]);
    assert!(put(&mut song, &groove, FULL).is_err());
}
