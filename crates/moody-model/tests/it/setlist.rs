//! A show (#425): prepared songs laid one after another, and where in a song the stage is.

use moody_model::setlist::*;
use moody_model::*;

const RATE: u32 = 48_000;

/// Two bars counted in, then an intro of 2 bars and a verse of 4 in 4/4 and a riff of 3 in 7/8, at
/// `bpm`, with `tail` seconds after the music and a program at the start.
fn prepared(bpm: f64, tail: f64) -> Prepared {
    let bar = 4 * PPQ;
    let signatures =
        vec![Signature { bar: 0, beats_per_bar: 4, beat_unit: 4 }, Signature { bar: 8, beats_per_bar: 7, beat_unit: 8 }];
    let tempo = TempoMap::new(vec![TempoPoint::new(0.0, bpm, false)], signatures).unwrap();
    let part = |name: &str, from: i64, to: i64| Part { name: name.into(), from, to };
    let riff = 7 * PPQ / 2;
    let len = 8 * bar + 3 * riff;
    let secs = tempo.secs_at(len as f64 / PPQ as f64) + tail;
    let program = |at: i64, value| Control { at, ch: 2, kind: ControlKind::Program { bank: None }, value };
    let clip = Clip::new(vec![Note::new(2 * bar, PPQ, 60, 100)], vec![program(0, 5), program(4 * bar, 9)]);
    Prepared {
        format: SETLIST_FORMAT,
        key: String::new(),
        arrangement: String::new(),
        lead: 2 * bar,
        len,
        tempo,
        starts_in: None,
        parts: vec![part("Intro", 2 * bar, 4 * bar), part("Verse", 4 * bar, 8 * bar), part("Riff", 8 * bar, len)],
        audio: vec![PreparedAudio {
            name: "Music".into(),
            file: "Music.wav".into(),
            output: None,
            hash: String::new(),
            rate: RATE,
            channels: 2,
            frames: (secs * RATE as f64).round() as u64,
        }],
        midi: vec![PreparedMidi {
            name: "Pedal".into(),
            out: MidiOut { port: "Helix".into(), channel: 2 },
            midi: Midi::new(clip),
        }],
    }
}

fn set(songs: &[(&str, f64, Then)]) -> Vec<(SetSong, Prepared)> {
    let song =
        |(name, bpm, then): &(&str, f64, Then)| (SetSong { then: *then, ..SetSong::new(*name, *name) }, prepared(*bpm, 0.7));
    songs.iter().map(song).collect()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn the_stage_is_told_the_part_the_bars_left_in_it_and_the_beat() {
    let song = prepared(120.0, 0.7);
    // A bar of 4/4 is 2 s, one of 7/8 1.75.
    let at = |secs: f64| song.at(secs).map(|p| (p.part, p.bars_left, p.beat, p.beats));
    assert_eq!(at(0.0), Some((None, 2, 0, 4)), "the count-in");
    assert_eq!(at(3.6), Some((None, 1, 3, 4)));
    assert_eq!(at(4.0), Some((Some(0), 2, 0, 4)), "the downbeat is the intro's");
    assert_eq!(at(8.0), Some((Some(1), 4, 0, 4)));
    assert_eq!(at(9.99), Some((Some(1), 4, 3, 4)));
    assert_eq!(at(10.0), Some((Some(1), 3, 0, 4)));
    assert_eq!(at(15.9), Some((Some(1), 1, 3, 4)), "the last bar is 1, not 0");
    assert_eq!(at(16.0), Some((Some(2), 3, 0, 7)));
    assert_eq!(at(16.0 + 1.75 * 2.0 + 0.3), Some((Some(2), 1, 1, 7)));
    assert_eq!(at(16.0 + 1.75 * 3.0), None, "the music is over");
    assert!(near(song.secs(), 12.0 + 5.25));
}

#[test]
fn each_song_starts_on_a_bar_at_its_own_tempo_whatever_comes_between() {
    for then in [Then::Wait, Then::On, Then::After(10.0), Then::After(0.0), Then::After(3.21)] {
        let songs = set(&[("One", 127.0, then), ("Two", 92.0, Then::Wait), ("Three", 61.5, Then::Wait)]);
        let show = Show::lay(1, &songs).unwrap();
        let tempo = &show.project.props.tempo;
        for (n, placed) in show.songs.iter().enumerate() {
            let (_, within) = tempo.bar_at(tempo.beat_at(placed.start) + 1e-6);
            assert!(within < 1e-4, "{then:?}: song {n} starts {within} beats into a bar");
            assert!(
                near(tempo.bpm_at(tempo.beat_at(placed.music + 0.1)), songs[n].1.tempo.points()[0].bpm),
                "{then:?}: song {n}"
            );
            assert!(near(placed.music_end - placed.music, songs[n].1.secs()), "{then:?}: song {n}");
            assert_eq!(tempo.signature_at_bar(tempo.bar_at_secs(placed.start + 0.1) as u32).beats_per_bar, 4, "{then:?}");
        }
        let (one, two) = (show.songs[0], show.songs[1]);
        match then {
            Then::Wait => assert!(two.start >= one.end + 0.99, "past the tail"),
            Then::On => assert!(near(two.start, one.music_end) && near(two.music, two.start), "not counted in"),
            Then::After(secs) => assert!(near(two.start, one.music_end + secs), "{secs}: {} after {}", two.start, one.music_end),
        }
    }
}

#[test]
fn a_run_goes_to_the_song_that_waits_and_is_an_arrangement_of_its_own() {
    let songs = set(&[("One", 120.0, Then::On), ("Two", 90.0, Then::Wait), ("One", 120.0, Then::After(5.0))]);
    let show = Show::lay(1, &songs).unwrap();
    assert_eq!(show.run(0).map(|r| r.2), Some(1), "one goes straight on into two");
    assert_eq!(show.run(1).map(|r| r.2), Some(1));
    assert_eq!(show.run(2), Some((show.songs[2].start, show.songs[2].end, 2)), "nothing comes after the last");
    assert_eq!(show.run(3), None);
    let props = &show.project.props;
    let names: Vec<&str> = props.arrangements.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["1 One", "3 One"], "a song may be played twice");
    let legs = props.arrangements[0].legs(&props.sections);
    assert_eq!(legs.len(), 1, "without a jump: {legs:?}");
    assert!(near(legs[0].start, show.songs[0].start) && near(legs[0].end, show.songs[1].end));
    assert_eq!(show.song_at(show.songs[1].start + 0.1), Some(1));
}

#[test]
fn a_count_in_that_is_not_played_leaves_the_pedal_its_first_program() {
    for count_in in 0..=2 {
        let show = Show::lay(count_in, &set(&[("One", 120.0, Then::Wait)])).unwrap();
        let placed = show.songs[0];
        assert!(near(placed.start, 0.0) && near(placed.music, 2.0 * count_in as f64), "{placed:?}");
        let track = show.project.tracks.iter().find(|t| t.props.midi_out.is_some()).unwrap();
        let played = track.played_midi(None, &show.project.props.tempo);
        let sent: Vec<(f64, u16)> = played.controls.iter().map(|c| (c.at, c.control.value)).collect();
        assert_eq!(sent.len(), 2, "{sent:?}");
        assert!(sent[0] == (0.0, 5) && near(sent[1].0, placed.music + 4.0) && sent[1].1 == 9, "{sent:?}");
        assert!(near(played.notes[0].on, placed.music), "the note is on the first beat");
        let item = show.project.tracks[0].items().next().unwrap();
        assert!(matches!(item.content, Content::Audio { offset, .. } if near(offset, 4.0 - placed.music)), "{item:?}");
    }
}

#[test]
fn a_setlist_reads_as_it_was_written_and_a_later_one_is_refused() {
    let song = SetSong { then: Then::After(10.0), note: "Drop D".into(), ..SetSong::new("Night Bus", "Night Bus") };
    let mut set = Setlist { songs: vec![song], ..Default::default() };
    assert_eq!(Setlist::from_json(&set.to_json()).unwrap(), set);
    let later = set.to_json().replace("\"format\": 1", "\"format\": 2");
    assert!(Setlist::from_json(&later).unwrap_err().to_string().contains("format 2"));
    set.songs[0].then = Then::After(-1.0);
    assert!(Setlist::from_json(&set.to_json()).is_err());
}

#[test]
fn parts_are_the_outer_sections_with_what_lies_between_and_an_arrangement_s_as_it_plays() {
    let mut props = Project::new().props;
    let varied = Section { varies: Some(SectionId::new()), ..Section::new("Verse", 40.0, 4.0) };
    props.sections = vec![
        Section::new("Verse", 2.0, 8.0),
        Section::new("Fill", 8.0, 2.0),
        Section::new("Mark", 4.0, 0.0),
        Section::new("Chorus", 12.0, 8.0),
        varied,
    ];
    let of = |parts: Vec<Part>| parts.iter().map(|p| (p.name.clone(), p.from / (4 * PPQ), p.to / (4 * PPQ))).collect::<Vec<_>>();
    let named = |parts: &[(&str, i64, i64)]| parts.iter().map(|(n, a, b)| (n.to_string(), *a, *b)).collect::<Vec<_>>();
    let laid = named(&[("", 0, 1), ("Verse", 1, 5), ("", 5, 6), ("Chorus", 6, 10), ("", 10, 11)]);
    assert_eq!(of(parts_of(&props, None, 22.0)), laid);
    let mut live = Arrangement::new("Live", vec![props.sections[3].id, props.sections[0].id]);
    live.entries[0].times = 2;
    let id = live.id;
    props.arrangements = vec![live];
    let played = named(&[("Chorus", 0, 4), ("Chorus", 4, 8), ("Verse", 8, 12)]);
    assert_eq!(of(parts_of(&props, Some(id), 22.0)), played);
}
