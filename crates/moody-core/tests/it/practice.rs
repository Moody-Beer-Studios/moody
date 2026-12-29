//! Practising a section (#424): the song that is played in the document's place.

use moody_core::practice::{Practising, lay_out};
use moody_model::*;

/// 120 bpm in 4/4, a bar 2 s, and 90 bpm from bar 3 (4 s) on, a bar 2.667 s. Notes on every
/// beat, a click, audio from 1 s, and a curve on its gain.
struct Song {
    project: Project,
    keys: TrackId,
    gtr: TrackId,
}

const SLOW_BAR: f64 = 4.0 * 60.0 / 90.0;
/// Bars 2 to 4: one at 120, then two at 90.
const SECTION: (f64, f64) = (2.0, 4.0 + 2.0 * SLOW_BAR);

fn song() -> Song {
    let mut project = Project::new();
    project.props.tempo.set_point(TempoPoint::new(8.0, 90.0, false)).unwrap();
    let source = Source {
        id: SourceId::new(),
        path: "audio/riff.wav".into(),
        hash: "a".into(),
        rate: 48_000,
        channels: 1,
        frames: 48_000 * 60,
    };
    let notes = (0..32).map(|n| Note::new(n * PPQ, PPQ / 2, 60, 100)).collect();
    let (mut keys, mut gtr, mut click) = (Track::new("Keys"), Track::new("Gtr"), Track::new("Click"));
    keys.lanes[0].items.push(Item::new_midi(Clip::new(notes, Vec::new()), 0.0, 18.0));
    gtr.lanes[0].items.push(Item::new(source.id, 1.0, 10.0, 5.0));
    let mut lane = AutoLane::mix(AutoTarget::Gain, "Gain");
    lane.points = vec![AutoPoint::new(3.0, 0.0), AutoPoint::new(5.0, -6.0)];
    gtr.automation.lanes.push(lane);
    click.lanes[0].items.push(Item::click(ClickPattern::default(), 0.0, 18.0));
    click.props.mute = true;
    click.props.gain_db = -3.0;
    let ids = (keys.id, gtr.id);
    project.sources.push(source);
    project.tracks = vec![keys, gtr, click];
    Song { project, keys: ids.0, gtr: ids.1 }
}

fn how() -> Practising {
    Practising { from: SECTION.0, to: SECTION.1, count_in: 1, start: 0.5, target: 1.0, step: 0.2, every: 2 }
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a}, not {b}");
}

#[test]
fn the_speeds_go_from_the_start_by_the_step_and_end_on_the_target() {
    let speeds = |start, target, step| {
        let all = Practising { start, target, step, ..how() }.speeds();
        all.map(|v| v.iter().map(|s| (s * 100.0).round() as u32).collect::<Vec<_>>()).map_err(|e| e.to_string())
    };
    assert_eq!(speeds(0.5, 1.0, 0.2).unwrap(), [50, 70, 90, 100]);
    assert_eq!(speeds(0.7, 1.0, 0.1).unwrap(), [70, 80, 90, 100]);
    assert_eq!(speeds(1.0, 0.8, 0.1).unwrap(), [100, 90, 80]);
    assert_eq!(speeds(0.8, 0.8, 0.0).unwrap(), [80]);
    assert!(speeds(0.5, 1.0, 0.0).unwrap_err().contains("step"));
    assert!(speeds(0.5, 1.0, 0.001).unwrap_err().contains("too many"));
    assert!(speeds(0.1, 1.0, 0.1).unwrap_err().contains("25%"));
}

#[test]
fn every_speed_is_the_section_with_its_tempo_change_after_a_bar_counted_in() {
    let song = song();
    let practice = lay_out(&song.project, how()).unwrap();
    let tempo = &practice.project.props.tempo;
    let mut at = 0.0;
    for lap in &practice.laps {
        near(lap.counts, at);
        near(lap.from - lap.counts, 2.0 / lap.speed);
        near(lap.to - lap.from, (SECTION.1 - SECTION.0) / lap.speed);
        near(tempo.bpm_at(tempo.beat_at(lap.counts + 0.01)), 120.0 * lap.speed);
        near(tempo.bpm_at(tempo.beat_at(lap.from + 0.01)), 120.0 * lap.speed);
        near(tempo.bpm_at(tempo.beat_at(lap.to - 0.01)), 90.0 * lap.speed);
        // Every pass is four whole bars, a click on each beat, and a note on each of the
        // section's.
        near(tempo.beat_at(lap.to) - tempo.beat_at(lap.counts), 16.0);
        let clicks = |name: &str| -> Vec<f64> {
            let track = practice.project.tracks.iter().find(|t| t.props.name == name).unwrap();
            let of = |i: &Item| match &i.content {
                Content::Click(p) => p.clicks(tempo, i.start, i.end() - 1e-6).iter().map(|c| c.secs).collect(),
                _ => Vec::new(),
            };
            track.items().flat_map(of).filter(|s| *s > lap.counts - 1e-6 && *s < lap.to - 1e-6).collect()
        };
        assert_eq!((clicks("Count-in").len(), clicks("Click").len()), (4, 12), "at {}", lap.speed);
        let keys = practice.project.track(song.keys).unwrap();
        let notes: Vec<f64> = keys.played_midi(None, tempo).notes.iter().map(|n| n.on).collect();
        let notes: Vec<f64> = notes.into_iter().filter(|s| *s > lap.counts - 1e-3 && *s < lap.to - 1e-3).collect();
        assert_eq!(notes.len(), 12);
        notes.iter().zip(clicks("Click")).for_each(|(n, c)| assert!((n - c).abs() < 1e-3, "{n} against {c}"));
        at = lap.to;
    }
    assert_eq!(practice.laps.len(), 4);
}

#[test]
fn audio_keeps_its_pitch_and_its_curve_moves_with_it() {
    let song = song();
    let practice = lay_out(&song.project, how()).unwrap();
    let gtr = practice.project.track(song.gtr).unwrap();
    for (item, lap) in gtr.items().zip(&practice.laps) {
        near(item.start, lap.from);
        near(item.end(), lap.to);
        assert!(!item.varispeed && item.transpose == 0.0);
        // The section begins a second into the item, which begins 5 s into its file.
        let frame = |t| item.frame_at(t).unwrap();
        near(item.warp.source(frame(lap.from)), 6.0);
        near(item.warp.source(frame(lap.to)), 6.0 + SECTION.1 - SECTION.0);
        near(gtr.automation.lanes[0].value_before(lap.from + 1.0 / lap.speed).unwrap(), 0.0);
        near(gtr.automation.lanes[0].value_before(lap.from + 3.0 / lap.speed).unwrap(), -6.0);
    }
    assert_eq!(gtr.items().count(), practice.laps.len());

    // An item that plays as a tape an octave up stays an octave up.
    let mut tape = song.project.clone();
    let item = &mut tape.tracks[1].lanes[0].items[0];
    item.warp = Warp(vec![WarpMarker { at: 5.0, src: 5.0 }, WarpMarker { at: 15.0, src: 25.0 }]);
    item.varispeed = true;
    let practice = lay_out(&tape, how()).unwrap();
    let items: Vec<Item> = practice.project.track(song.gtr).unwrap().items().cloned().collect();
    assert!(!items[0].varispeed);
    near(items[0].transpose, 12.0);
    assert!(items[3].varispeed && items[3].transpose == 0.0, "at its own speed it is as it was");
}

#[test]
fn the_route_plays_each_speed_as_often_as_asked_and_says_where_in_the_song_it_is() {
    let practice = lay_out(&song().project, how()).unwrap();
    let route = practice.route();
    let first = practice.laps[0];
    assert_eq!(route[..2], [(first.counts, first.to); 2]);
    assert_eq!(route[2].0, practice.laps[1].counts);
    assert!(route.len() > 500 && route.last() == Some(&(practice.laps[3].counts, practice.laps[3].to)), "the last goes on");
    assert_eq!([0, 1, 2, 6, 9].map(|leg| practice.pass(leg)), [(0, 0), (0, 1), (1, 0), (3, 0), (3, 3)]);
    assert_eq!(practice.leg_of(3), 6);

    let counting = practice.place(0, 1.0);
    assert_eq!((counting.secs, counting.counting), (2.0, Some(3.0)));
    near(practice.place(0, first.from + 4.0).secs, 4.0);
    assert_eq!(practice.place(0, first.from + 4.0).counting, None);
}

#[test]
fn the_song_is_left_as_it_was_and_what_cannot_be_played_so_is_said() {
    let song = song();
    let refused = |project: &Project, how| lay_out(project, how).unwrap_err().to_string();
    assert!(refused(&song.project, Practising { to: 2.0, ..how() }).contains("select"));
    let mut slow = song.project.clone();
    slow.props.tempo.set_point(TempoPoint::new(8.0, 30.0, false)).unwrap();
    assert!(refused(&slow, how()).contains("at 50% the tempo would be 15"));
    let mut far = song.project.clone();
    far.tracks[1].lanes[0].items[0].warp = Warp(vec![WarpMarker { at: 5.0, src: 5.0 }, WarpMarker { at: 15.0, src: 9.0 }]);
    assert!(refused(&far, how()).contains("“riff.wav” is stretched too far already to play at 50%"));
}

#[test]
fn the_count_in_is_heard_with_the_click_muted_or_another_track_soloed_and_can_be_left_out() {
    let mut song = song();
    let counter = |p: &Project| p.tracks.last().unwrap().props.clone();
    let props = counter(&lay_out(&song.project, how()).unwrap().project);
    assert_eq!((props.name.as_str(), props.mute, props.solo, props.gain_db), ("Count-in", false, false, -3.0));
    song.project.tracks[1].props.solo = true;
    assert!(counter(&lay_out(&song.project, how()).unwrap().project).solo);

    let none = lay_out(&song.project, Practising { count_in: 0, ..how() }).unwrap();
    assert!(none.laps.iter().all(|l| l.counts == l.from));
    assert_eq!(none.project.tracks.last().unwrap().items().count(), 0);
}
