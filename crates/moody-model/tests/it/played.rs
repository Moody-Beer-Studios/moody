//! What a track plays of its MIDI (`Track::played_midi`, C-7): a cut between takes, the
//! range a start or an export takes of it, a lane heard alone, and a track that is being
//! recorded over.

use moody_model::*;

fn cc(at: i64, n: u8, value: u16) -> Control {
    Control { at, ch: 0, kind: ControlKind::Cc(n), value }
}

/// A track with two MIDI takes from 0 to 4 s at 120 bpm, each on its lane and cut at 1 s:
/// the first plays to there and the second from there.
fn track() -> Track {
    let mut track = Track::new("Keys");
    track.lanes.clear();
    let a = Clip::new(vec![Note::new(0, 3 * PPQ, 60, 100)], vec![cc(PPQ, 64, 127), cc(PPQ, 7, 90)]);
    let b = Clip::new(vec![Note::new(2 * PPQ, PPQ, 67, 100), Note::new(5 * PPQ, PPQ, 69, 100)], vec![cc(6 * PPQ, 7, 20)]);
    for (name, clip, first) in [("Take 1", a, true), ("Take 2", b, false)] {
        let mut lane = Lane::new(name.to_string());
        let (mut left, mut right) = Item::new_midi(clip, 0.0, 4.0).split_at(1.0);
        (left.mute, right.mute) = (!first, first);
        lane.items = vec![left, right];
        track.lanes.push(lane);
    }
    track
}

fn notes(played: &Played) -> Vec<(f64, f64, u8)> {
    played.notes.iter().map(|n| (n.on, n.off, n.note.pitch)).collect()
}

fn controls(played: &Played) -> Vec<(f64, u8, u16, bool)> {
    let number = |c: &Control| match c.kind {
        ControlKind::Cc(n) => n,
        _ => 255,
    };
    played.controls.iter().map(|c| (c.at, number(&c.control), c.control.value, c.chased)).collect()
}

#[test]
fn each_take_plays_where_it_is_chosen_cut_and_chased_at_the_cut() {
    let track = track();
    let played = track.played_midi(None, &TempoMap::default());
    assert_eq!(notes(&played), [(0.0, 1.0, 60), (1.0, 1.5, 67), (2.5, 3.0, 69)]);
    assert!(played.notes[0].cut && !played.notes[1].cut);
    // The pedal goes back to rest at the cut; the volume is left as the first take had it.
    assert_eq!(controls(&played), [(0.5, 7, 90, false), (0.5, 64, 127, false), (1.0, 64, 0, true), (3.0, 7, 20, false)]);
    let pieces: Vec<_> = played.pieces.iter().map(|p| (p.start, p.end, p.lane)).collect();
    assert_eq!(pieces, [(0.0, 1.0, track.lanes[0].id), (1.0, 4.0, track.lanes[1].id)]);
}

#[test]
fn a_range_of_what_plays_starts_with_the_controllers_as_they_stand_and_ends_its_notes() {
    let played = track().played_midi(None, &TempoMap::default());
    let range = played.range(0.75, 1.25);
    assert_eq!(notes(&range), [(1.0, 1.25, 67)], "a note begun before the range is not heard; one in it ends with it");
    assert!(range.notes[0].cut);
    assert_eq!(controls(&range), [(0.75, 7, 90, true), (0.75, 64, 127, true), (1.0, 64, 0, true)]);
    let (in_secs, events) = range.in_secs();
    assert_eq!((in_secs.len(), events.len()), (1, 3));
}

#[test]
fn a_lane_heard_alone_plays_all_its_pieces_and_a_track_recorded_over_is_silent_there() {
    let track = track();
    let tempo = TempoMap::default();
    let alone = track.played_midi(Some(track.lanes[0].id), &tempo);
    // Both pieces of the take, each as an item: the held note ends with the piece it starts in.
    assert_eq!(notes(&alone), [(0.0, 1.0, 60)]);
    assert_eq!(controls(&alone).len(), 2);
    // Recorded over from 0.75 s to 2.75 s: the held note ends there, nothing sounds in
    // between, and the controllers are where the takes have them when it is over.
    let silent = track.played_midi_silent(None, 0.75, Some(2.75), &tempo);
    assert_eq!(notes(&silent), [(0.0, 0.75, 60)]);
    assert_eq!(controls(&silent), [(0.5, 7, 90, false), (0.5, 64, 127, false), (2.75, 64, 0, true), (3.0, 7, 20, false)]);
    let to_the_end = track.played_midi_silent(None, 0.75, None, &tempo);
    assert_eq!((notes(&to_the_end).len(), controls(&to_the_end).len()), (1, 2));
    // A muted piece is not played, and nothing is picked up or chased for it.
    let mut muted = track.clone();
    muted.lanes[1].items[1].mute = true;
    let played = muted.played_midi(None, &tempo);
    assert_eq!((notes(&played), controls(&played).len()), (vec![(0.0, 1.0, 60)], 2));
}

#[test]
fn a_muted_note_is_played_by_no_piece_and_by_no_lane_heard_alone() {
    let mut track = track();
    for item in track.lanes.iter_mut().flat_map(|l| l.items.iter_mut()) {
        let Content::Midi(midi) = &mut item.content else { unreachable!() };
        midi.clip_mut().notes[0].mute = true;
    }
    let tempo = TempoMap::default();
    assert_eq!(notes(&track.played_midi(None, &tempo)), [(2.5, 3.0, 69)], "both takes' muted notes are left out");
    assert!(notes(&track.played_midi(Some(track.lanes[0].id), &tempo)).is_empty(), "and by a lane heard alone");
}
