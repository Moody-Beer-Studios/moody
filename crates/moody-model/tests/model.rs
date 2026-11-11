use moody_model::*;

fn source(secs: u64) -> Source {
    Source {
        id: SourceId::new(),
        path: "audio/guitar.wav".into(),
        hash: "abc".into(),
        rate: 44_100,
        channels: 2,
        frames: secs * 44_100,
    }
}

/// A project with one source, a folder track holding one child, and two items on the child.
fn sample() -> (Project, Vec<Op>) {
    let mut p = Project::new();
    let root = Parent::Composition(p.compositions[0].id);
    let src = source(10);
    let folder = Track::new("Guitars");
    let mut child = Track::new("Left");
    child.props.colour = Some(Colour(0x33, 0x99, 0xff));
    child.props.input = Some(Input { first: 7, count: 1 });
    let lane = child.lanes[0].id;
    let mut second = Item::new(src.id, 5.0, 2.0, 3.0);
    second.name = Some("Chorus".into());
    let ops = vec![
        Op::SetRecordRate(Some(48_000)),
        Op::AddSource(src.clone()),
        Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track: folder.clone() },
        Op::InsertTrack { slot: TrackSlot { parent: Parent::Track(folder.id), index: 0 }, track: child },
        Op::InsertItem { lane, item: second },
        Op::InsertItem { lane, item: Item::new(src.id, 1.0, 2.0, 0.0) },
    ];
    let mut inverses = Vec::new();
    for op in ops {
        inverses.push(op.apply(&mut p).unwrap());
    }
    (p, inverses)
}

#[test]
fn json_round_trip_is_exact_and_stable() {
    let (p, _) = sample();
    let text = p.to_json();
    let back = Project::from_json(&text).unwrap();
    assert_eq!(back, p);
    assert_eq!(back.to_json(), text);
    assert!(text.contains("\"colour\": \"#3399ff\""));
    assert!(text.ends_with("}\n"));
}

#[test]
fn newer_formats_and_nonsense_are_refused() {
    let (p, _) = sample();
    let newer = p.to_json().replacen(&format!("\"format\": {FORMAT}"), &format!("\"format\": {}", FORMAT + 1), 1);
    assert!(matches!(Project::from_json(&newer), Err(Error::Format(why)) if why.contains("newer")));
    assert!(matches!(Project::from_json(&newer.replacen("\"format\"", "\"formats\"", 1)), Err(Error::Format(_))));
    assert!(matches!(Project::from_json("not json"), Err(Error::Format(_))));
}

/// A document as the first release wrote it: one tempo, no timebase on items.
const FORMAT_1: &str = r##"{
  "format": 1,
  "record_rate": null,
  "sources": [
    {
      "id": "019a7000-0000-7000-8000-000000000001",
      "path": "audio/take.wav",
      "hash": "h",
      "rate": 48000,
      "channels": 1,
      "frames": 480000
    }
  ],
  "compositions": [
    {
      "id": "019a7000-0000-7000-8000-000000000002",
      "name": "Main",
      "tempo": { "bpm": 96.0, "beats_per_bar": 6, "beat_unit": 8 },
      "tracks": [
        {
          "id": "019a7000-0000-7000-8000-000000000003",
          "name": "Guitar",
          "gain_db": 0.0,
          "pan": 0.0,
          "mute": false,
          "solo": false,
          "armed": false,
          "lanes": [
            {
              "id": "019a7000-0000-7000-8000-000000000004",
              "name": "Take 1",
              "items": [
                {
                  "id": "019a7000-0000-7000-8000-000000000005",
                  "source": "019a7000-0000-7000-8000-000000000001",
                  "start": 1.5,
                  "len": 2.0,
                  "offset": 0.0,
                  "gain_db": 0.0,
                  "fade_in": { "len": 0.0, "shape": "linear" },
                  "fade_out": { "len": 0.0, "shape": "equal_power" },
                  "mute": false
                }
              ]
            }
          ],
          "children": []
        }
      ]
    }
  ]
}
"##;

#[test]
fn a_format_1_document_is_migrated_to_a_tempo_map() {
    let (p, from) = Project::from_json_reporting(FORMAT_1).unwrap();
    assert_eq!(from, Some(1));
    assert_eq!(p.format, FORMAT);
    let tempo = &p.compositions[0].props.tempo;
    assert_eq!(tempo, &TempoMap::constant(96.0, 6, 8).unwrap());
    let item = p.compositions[0].tracks[0].items().next().unwrap();
    assert_eq!((item.start, item.timebase), (1.5, Timebase::Musical));

    // Written again it is the current format, and reads without migrating.
    let text = p.to_json();
    assert!(text.contains("\"timebase\": \"musical\""));
    assert_eq!(Project::from_json_reporting(&text).unwrap(), (p.clone(), None));
    assert_eq!(Project::from_json(FORMAT_1).unwrap(), p);
}

#[test]
fn inverses_restore_the_project_exactly() {
    let empty = Project::new();
    let (mut p, inverses) = sample();
    // The composition id is random, so compare against the same project emptied again.
    let full = p.clone();
    let mut redo = Vec::new();
    for op in inverses.into_iter().rev() {
        redo.push(op.apply(&mut p).unwrap());
    }
    assert_eq!(p.sources, empty.sources);
    assert!(p.compositions[0].tracks.is_empty());
    assert_eq!(p.record_rate, None);
    for op in redo.into_iter().rev() {
        op.apply(&mut p).unwrap();
    }
    assert_eq!(p, full);
}

#[test]
fn items_stay_sorted_by_start() {
    let (mut p, _) = sample();
    let before = p.clone();
    let child = &p.compositions[0].tracks[0].children[0];
    let starts: Vec<f64> = child.items().map(|i| i.start).collect();
    assert_eq!(starts, [1.0, 5.0]);
    let mut first = child.lanes[0].items[0].clone();
    first.start = 8.0;
    let undo = Op::SetItem(first).apply(&mut p).unwrap();
    let starts: Vec<f64> = p.compositions[0].tracks[0].children[0].items().map(|i| i.start).collect();
    assert_eq!(starts, [5.0, 8.0]);
    undo.apply(&mut p).unwrap();
    assert_eq!(p, before);
}

#[test]
fn removing_a_track_takes_its_children_and_comes_back_whole() {
    let (mut p, _) = sample();
    let before = p.clone();
    let folder = p.compositions[0].tracks[0].id;
    let item = p.compositions[0].tracks[0].children[0].lanes[0].items[0].id;
    let undo = Op::RemoveTrack(folder).apply(&mut p).unwrap();
    assert!(p.all_tracks().is_empty());
    assert!(p.item(item).is_none());
    undo.apply(&mut p).unwrap();
    assert_eq!(p, before);
}

#[test]
fn bad_edits_fail_and_change_nothing() {
    let (mut p, _) = sample();
    let before = p.clone();
    let lane = p.compositions[0].tracks[0].children[0].lanes[0].id;
    let src = p.sources[0].id;
    let existing = p.compositions[0].tracks[0].children[0].lanes[0].items[0].clone();

    let unknown_source = Item::new(SourceId::new(), 0.0, 1.0, 0.0);
    let mut negative = Item::new(src, -1.0, 1.0, 0.0);
    let mut fades = Item::new(src, 0.0, 1.0, 0.0);
    fades.fade_in.len = 0.8;
    fades.fade_out.len = 0.8;
    let bad = [
        Op::InsertItem { lane, item: unknown_source },
        Op::InsertItem { lane, item: negative.clone() },
        Op::InsertItem { lane, item: fades },
        Op::InsertItem { lane, item: existing },
        Op::InsertItem { lane: LaneId::new(), item: Item::new(src, 0.0, 1.0, 0.0) },
        Op::RemoveItem(ItemId::new()),
        Op::RemoveTrack(TrackId::new()),
        Op::RemoveSource(src),
        Op::SetRecordRate(Some(0)),
        Op::InsertTrack { slot: TrackSlot { parent: Parent::Track(TrackId::new()), index: 0 }, track: Track::new("x") },
        Op::InsertTrack {
            slot: TrackSlot { parent: Parent::Composition(p.compositions[0].id), index: 9 },
            track: Track::new("x"),
        },
    ];
    for op in bad {
        let shown = format!("{op:?}");
        assert!(op.apply(&mut p).is_err(), "{shown} should fail");
        assert_eq!(p, before, "{shown} changed the project");
    }
    negative.start = f64::NAN;
    assert!(Op::InsertItem { lane, item: negative }.apply(&mut p).is_err());
}

#[test]
fn split_keeps_the_audio_in_place() {
    let src = SourceId::new();
    let mut item = Item::new(src, 10.0, 4.0, 1.5);
    item.fade_in.len = 0.5;
    item.fade_out.len = 3.0;
    let (left, right) = item.split_at(11.0);
    assert_eq!((left.start, left.len, left.offset), (10.0, 1.0, 1.5));
    assert_eq!((right.start, right.len, right.offset), (11.0, 3.0, 2.5));
    assert_eq!(left.id, item.id);
    assert_ne!(right.id, item.id);
    // The cut edges have no fade, and the outer fades are kept as far as they fit.
    assert_eq!((left.fade_in.len, left.fade_out.len), (0.5, 0.0));
    assert_eq!((right.fade_in.len, right.fade_out.len), (0.0, 3.0));
    assert!(!item.can_split_at(10.0) && !item.can_split_at(14.0) && item.can_split_at(12.0));
}

#[test]
fn trim_stops_at_the_ends_of_the_source() {
    let item = Item::new(SourceId::new(), 10.0, 4.0, 1.5);
    // A 6 s source: 1.5 s available before the item, 0.5 s after.
    let out = item.trimmed(6.0, 0.0, 100.0);
    assert_eq!((out.start, out.offset, out.end()), (8.5, 0.0, 14.5));
    let inward = item.trimmed(6.0, 11.0, 12.0);
    assert_eq!((inward.start, inward.offset, inward.len), (11.0, 2.5, 1.0));
    // Edges cannot cross.
    let crossed = item.trimmed(6.0, 20.0, 14.0);
    assert!((crossed.len - MIN_ITEM_LEN).abs() < 1e-9 && crossed.end() == 14.0);
    // An item near the timeline start cannot be trimmed to before zero.
    let early = Item::new(SourceId::new(), 0.5, 1.0, 2.0).trimmed(6.0, -5.0, 1.5);
    assert_eq!((early.start, early.offset), (0.0, 1.5));
}
