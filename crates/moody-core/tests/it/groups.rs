//! Edit groups (D-7): tracks recorded together are edited as one, every edit made the same
//! on every track of the group to the sample, or not at all.

use moody_core::{Recorded, Session, add_recordings};
use moody_model::*;
use serde_json::{Value, json};

struct Kit {
    s: Session,
    drums: TrackId,
    kick: TrackId,
    snare: TrackId,
    oh: TrackId,
    bass: TrackId,
}

fn source(name: &str) -> Source {
    Source {
        id: SourceId::new(),
        path: format!("audio/{name}.wav"),
        hash: name.into(),
        rate: 48_000,
        channels: 1,
        frames: 960_000,
    }
}

/// Drums (a folder of Kick, Snare and OH) and Bass, each drum with an item from 1 to 9 s
/// of its own 20 s file, as a multitrack recording leaves them, and Bass with one from 2 s.
/// Not grouped yet.
fn kit() -> Kit {
    let mut s = Session::new(Project::new());
    let root = Parent::Composition(s.view().composition);
    let mut drums = Track::new("Drums");
    let (kick, snare, oh, bass) = (Track::new("Kick"), Track::new("Snare"), Track::new("OH"), Track::new("Bass"));
    let ids = (drums.id, kick.id, snare.id, oh.id, bass.id);
    let lanes = [kick.lanes[0].id, snare.lanes[0].id, oh.lanes[0].id, bass.lanes[0].id];
    drums.children = vec![kick, snare, oh];
    let sources = [source("kick"), source("snare"), source("oh"), source("bass")];
    s.edit("Set up", |t| {
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: root, index: 0 }, track: drums })?;
        t.apply(Op::InsertTrack { slot: TrackSlot { parent: root, index: 1 }, track: bass })?;
        for (n, (source, lane)) in sources.into_iter().zip(lanes).enumerate() {
            let start = if n == 3 { 2.0 } else { 1.0 };
            let item = Item::new(source.id, start, 8.0, 0.5);
            t.apply(Op::AddSource(source))?;
            t.apply(Op::InsertItem { lane, item })?;
        }
        Ok(())
    })
    .unwrap();
    let (drums, kick, snare, oh, bass) = ids;
    Kit { s, drums, kick, snare, oh, bass }
}

/// The kit with Drums grouped (`⌘G` on the folder).
fn grouped() -> Kit {
    let mut k = kit();
    k.s.view_mut().selection.tracks = [k.drums].into();
    k.s.run("group.toggle", Value::Null).unwrap();
    k
}

fn track(s: &Session, id: TrackId) -> &Track {
    s.project().track(id).unwrap()
}

fn items(s: &Session, id: TrackId) -> Vec<Item> {
    track(s, id).lanes[0].items.clone()
}

/// Selects the `n`th item of the main lane of `id`, and only it.
fn select(s: &mut Session, id: TrackId, n: usize) -> ItemId {
    let item = items(s, id)[n].id;
    let selection = &mut s.view_mut().selection;
    (selection.items, selection.comps) = ([item].into(), Default::default());
    item
}

fn groups(s: &Session) -> Vec<EditGroup> {
    s.project().compositions[0].props.groups.clone()
}

/// What two items lined up in a group must share, to the sample: place, length, what of
/// the source they play, fades, mute and direction.
type Shape = (f64, f64, Option<f64>, Fade, Fade, bool, bool, Timebase);

fn shape(i: &Item) -> Shape {
    (i.start, i.len, i.offset(), i.fade_in, i.fade_out, i.mute, i.reversed, i.timebase)
}

/// The tracks' items, lane by lane, and their comps, as they must be alike across a group:
/// lanes by place, comp ranges by the place of the lane they play.
fn layout(s: &Session, id: TrackId) -> (Vec<Vec<Shape>>, Vec<String>) {
    let t = track(s, id);
    // Items that start together are in the order of their ids, which differ from track to
    // track: in order of what they are, they compare.
    let lanes = t
        .lanes
        .iter()
        .map(|l| {
            let mut items: Vec<_> = l.items.iter().map(shape).collect();
            items.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
            items
        })
        .collect();
    let place = |lane: LaneId| t.lanes.iter().position(|l| l.id == lane).unwrap();
    let mut comp: Vec<String> =
        t.comp.iter().map(|c| format!("{:?} {:?} {} {:?} {:?}", c.start, c.end, place(c.lane), c.fade, c.end_fade)).collect();
    comp.extend(t.comps.iter().map(|c| format!("comp {:?} {:?} {:?} {:?}", c.start, c.end, c.fade_in, c.fade_out)));
    comp.extend(t.lanes.iter().map(|l| format!("mute {}", l.mute)));
    (lanes, comp)
}

fn assert_locked(k: &Kit, why: &str) {
    let kick = layout(&k.s, k.kick);
    for other in [k.snare, k.oh] {
        let theirs = layout(&k.s, other);
        if theirs == kick {
            continue;
        }
        let name = &track(&k.s, other).props.name;
        for (n, (a, b)) in kick.0.iter().zip(&theirs.0).enumerate() {
            let first = a.iter().zip(b).position(|(x, y)| x != y);
            assert!(
                a.len() == b.len() && first.is_none(),
                "{why}: “{name}” came apart from Kick on lane {n}: {:?} against {:?}",
                first.map(|f| &a[f]),
                first.map(|f| &b[f])
            );
        }
        assert_eq!(kick, theirs, "{why}: “{name}” came apart from Kick");
    }
}

#[test]
fn command_g_on_a_folder_groups_its_tracks_and_again_ungroups_them() {
    let mut k = kit();
    k.s.view_mut().selection.tracks = [k.drums].into();
    k.s.run("group.toggle", Value::Null).unwrap();
    let made = groups(&k.s);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].name, "Drums", "named after the folder");
    assert_eq!(made[0].tracks, vec![k.drums, k.kick, k.snare, k.oh]);
    assert_eq!(k.s.undo_title(), Some("Group or ungroup tracks for editing"));
    // Saved and read back with ids, so renaming a track keeps it in.
    k.s.view_mut().selection.tracks = [k.kick].into();
    k.s.run("track.rename", json!({ "name": "Kick In" })).unwrap();
    let read = Project::from_json(&k.s.project().to_json()).unwrap();
    assert_eq!(read.compositions[0].props.groups, groups(&k.s));

    k.s.view_mut().selection.tracks = [k.drums].into();
    k.s.run("group.toggle", Value::Null).unwrap();
    assert!(groups(&k.s).is_empty());
    k.s.undo();
    assert_eq!(groups(&k.s).len(), 1);
}

#[test]
fn selected_tracks_make_a_group_and_join_and_leave_one() {
    let mut k = kit();
    k.s.view_mut().selection.tracks = [k.kick, k.snare].into();
    k.s.run("group.toggle", Value::Null).unwrap();
    assert_eq!(groups(&k.s)[0].name, "Group 1");
    // One of the group and one more: the other joins it.
    k.s.view_mut().selection.tracks = [k.kick, k.oh].into();
    k.s.run("group.toggle", Value::Null).unwrap();
    assert_eq!(groups(&k.s)[0].tracks, vec![k.kick, k.snare, k.oh]);
    k.s.view_mut().selection.tracks = [k.oh].into();
    k.s.run("group.remove_tracks", Value::Null).unwrap();
    assert_eq!(groups(&k.s)[0].tracks, vec![k.kick, k.snare]);
    // A track alone is not a group.
    k.s.view_mut().selection.tracks = [k.bass].into();
    let refused = k.s.run("group.toggle", Value::Null).unwrap_err().to_string();
    assert!(refused.contains("two tracks or more"), "{refused}");
    // A track in two groups would not know which to follow.
    k.s.view_mut().selection.tracks = [k.oh, k.bass].into();
    k.s.run("group.toggle", Value::Null).unwrap();
    k.s.view_mut().selection.tracks = [k.kick, k.bass].into();
    let refused = k.s.run("group.toggle", Value::Null).unwrap_err().to_string();
    assert!(refused.contains("“Group 1” and “Group 2”"), "{refused}");
    k.s.run("group.rename", json!({ "group": "group 2", "name": "Low end" })).unwrap();
    assert_eq!(groups(&k.s)[1].name, "Low end");
}

#[test]
fn a_move_of_one_item_moves_its_counterparts_by_the_same_distance_in_one_step() {
    let mut k = grouped();
    select(&mut k.s, k.snare, 0);
    // The window shows the counterparts selected too.
    assert_eq!(k.s.group_selection().items.len(), 3);
    k.s.run("item.move_by", json!({ "seconds": 0.0123 })).unwrap();
    for id in [k.kick, k.snare, k.oh] {
        assert_eq!(items(&k.s, id)[0].start, 1.0123);
    }
    assert_eq!(items(&k.s, k.bass)[0].start, 2.0, "a track out of the group stays");
    assert_eq!(k.s.undo_title(), Some("Move items"));
    k.s.undo();
    for id in [k.kick, k.snare, k.oh] {
        assert_eq!(items(&k.s, id)[0].start, 1.0);
    }
    // The selection is the user's own: the counterparts are reached, not selected.
    assert_eq!(k.s.view().selection.items.len(), 1);
}

#[test]
fn split_trim_fade_slip_mute_reverse_and_delete_reach_every_track_of_the_group() {
    let mut k = grouped();
    select(&mut k.s, k.oh, 0);
    k.s.run("item.split_at", json!({ "seconds": 4.0 })).unwrap();
    assert_locked(&k, "split");
    assert_eq!(items(&k.s, k.kick).len(), 2);
    assert_eq!(k.s.view().selection.items.len(), 3, "the later pieces are selected, as a split leaves them");
    select(&mut k.s, k.kick, 0);
    for (action, args) in [
        ("item.trim_by", json!({ "start": 0.25, "end": -0.5 })),
        ("item.set_fade_in", json!({ "seconds": 0.1, "shape": "linear" })),
        ("item.set_fade_out", json!({ "seconds": 0.2 })),
        ("item.slip_by", json!({ "seconds": 0.05 })),
        ("item.toggle_mute", Value::Null),
        ("item.toggle_reverse", Value::Null),
        ("item.duplicate", Value::Null),
    ] {
        k.s.run(action, args).unwrap();
        assert_locked(&k, action);
    }
    k.s.run("item.delete", Value::Null).unwrap();
    assert_locked(&k, "delete");
    assert_eq!(items(&k.s, k.bass).len(), 1);
}

#[test]
fn item_gain_stays_each_tracks_own() {
    let mut k = grouped();
    select(&mut k.s, k.kick, 0);
    k.s.run("item.set_gain", json!({ "db": -6.0 })).unwrap();
    assert_eq!(items(&k.s, k.kick)[0].gain_db, -6.0);
    assert_eq!(items(&k.s, k.snare)[0].gain_db, 0.0, "the mics keep their balance");
}

#[test]
fn a_suspended_group_lets_one_track_be_edited_alone() {
    let mut k = grouped();
    k.s.run("group.toggle_suspended", Value::Null).unwrap();
    assert!(k.s.view().groups_suspended);
    assert_eq!(k.s.undo_title(), Some("Group or ungroup tracks for editing"), "suspending is no undo step");
    select(&mut k.s, k.snare, 0);
    assert_eq!(k.s.group_selection().items.len(), 1);
    k.s.run("item.move_by", json!({ "seconds": 0.002 })).unwrap();
    assert_eq!(items(&k.s, k.snare)[0].start, 1.002);
    assert_eq!(items(&k.s, k.kick)[0].start, 1.0);
    // Back at work, Snare no longer lines up: an edit there is refused as a whole.
    k.s.run("group.toggle_suspended", Value::Null).unwrap();
    select(&mut k.s, k.kick, 0);
    let refused = k.s.run("item.move_by", json!({ "seconds": 1.0 })).unwrap_err().to_string();
    assert!(refused.contains("“Snare”") && refused.contains("⇧⌘G"), "{refused}");
    assert_eq!(items(&k.s, k.kick)[0].start, 1.0, "nothing was moved");
    assert_eq!(items(&k.s, k.oh)[0].start, 1.0);
}

#[test]
fn an_edit_one_track_cannot_follow_is_refused_on_all_of_them() {
    let mut k = grouped();
    // OH's file starts later, so its item cannot be trimmed out as far as Kick's.
    let mut oh = items(&k.s, k.oh)[0].clone();
    oh.content = Content::Audio { source: oh.source().unwrap(), offset: 0.1 };
    k.s.edit("Set up", |t| t.apply(Op::SetItem(oh))).unwrap();
    select(&mut k.s, k.kick, 0);
    let refused = k.s.run("item.trim_by", json!({ "start": -0.3 })).unwrap_err().to_string();
    assert!(refused.contains("“OH”"), "{refused}");
    assert_eq!(items(&k.s, k.kick)[0].start, 1.0);
    // As far as all can go, it goes.
    k.s.run("item.trim_by", json!({ "start": -0.1 })).unwrap();
    for id in [k.kick, k.snare, k.oh] {
        assert!((items(&k.s, id)[0].start - 0.9).abs() < 1e-12);
    }
}

#[test]
fn a_frozen_track_of_the_group_refuses_the_edit_naming_it() {
    let mut k = grouped();
    let mut props = track(&k.s, k.snare).props.clone();
    props.freeze = Some(Freeze { id: SourceId::new(), key: "k".into() });
    k.s.edit("Freeze", |t| t.apply(Op::SetTrack { id: k.snare, props })).unwrap();
    select(&mut k.s, k.kick, 0);
    let refused = k.s.run("item.split_at", json!({ "seconds": 3.0 })).unwrap_err().to_string();
    assert!(refused.contains("“Snare” is frozen"), "{refused}");
    assert_eq!(items(&k.s, k.kick).len(), 1);
}

#[test]
fn a_group_moves_in_time_only_and_stays_on_its_tracks() {
    let mut k = grouped();
    select(&mut k.s, k.kick, 0);
    k.s.run("item.move_by", json!({ "seconds": 0.5, "tracks": 1 })).unwrap();
    for id in [k.kick, k.snare, k.oh] {
        assert_eq!(items(&k.s, id)[0].start, 1.5);
    }
    assert!(k.s.view().note.as_deref().is_some_and(|n| n.contains("in time only")));
}

#[test]
fn a_track_of_the_group_with_nothing_there_takes_no_part() {
    let mut k = grouped();
    let lane = track(&k.s, k.oh).lanes[0].id;
    let fill = Item::new(track(&k.s, k.oh).lanes[0].items[0].source().unwrap(), 12.0, 2.0, 11.5);
    k.s.edit("Fill", |t| t.apply(Op::InsertItem { lane, item: fill })).unwrap();
    select(&mut k.s, k.oh, 1);
    k.s.run("item.move_by", json!({ "seconds": 1.0 })).unwrap();
    assert_eq!(items(&k.s, k.oh)[1].start, 13.0);
    assert_eq!(items(&k.s, k.kick).len(), 1);
}

#[test]
fn a_split_at_transients_cuts_every_track_where_the_selected_one_has_its_hits() {
    let mut k = grouped();
    let kick = items(&k.s, k.kick)[0].source().unwrap();
    // Clear hits at these seconds of a file.
    let hits = |at: &[f64]| {
        let onsets = at.iter().map(|t| moody_analysis::Onset { frame: (t * 48_000.0) as u64, strength: 60.0 }).collect();
        let levels = moody_analysis::Levels { step: 480, energies: Vec::new() };
        std::sync::Arc::new(moody_analysis::Analysis { rate: 48_000, onsets, levels })
    };
    // Kick's file has hits at 2 and 3 s, the others at other places.
    k.s.set_analysis(kick, hits(&[2.0, 3.0]));
    for id in [k.snare, k.oh] {
        let source = items(&k.s, id)[0].source().unwrap();
        k.s.set_analysis(source, hits(&[1.7, 4.4]));
    }
    select(&mut k.s, k.kick, 0);
    k.s.run("item.split_at_transients", Value::Null).unwrap();
    assert_locked(&k, "split at transients");
    let starts: Vec<f64> = items(&k.s, k.snare).iter().map(|i| i.start).collect();
    assert_eq!(starts, [1.0, 2.5, 3.5], "Kick's hits, at 2 and 3 s of its file, where the item plays them");
}

/// Kick, Snare and OH recorded over again from 3 to 7 s, all at once: each has its item as
/// take 1, the recording as take 2, and one comp.
fn with_takes() -> Kit {
    let mut k = grouped();
    let recorded = [k.kick, k.snare, k.oh].map(|track| Recorded {
        track,
        source: source(&format!("take {track}")),
        file_start: 2.0,
        from: 3.0,
        until: 7.0,
    });
    add_recordings(&mut k.s, recorded.to_vec()).unwrap();
    assert_locked(&k, "recorded together");
    k
}

fn lane(s: &Session, id: TrackId, n: usize) -> LaneId {
    track(s, id).lanes[n].id
}

#[test]
fn a_swipe_on_one_tracks_take_comps_every_track_to_that_take() {
    let mut k = with_takes();
    k.s.run("comp.assign", json!({ "lane": lane(&k.s, k.snare, 1).to_string(), "start": 4.0, "end": 5.0 })).unwrap();
    assert_locked(&k, "swipe");
    let on_take_1 =
        |s: &Session, id| track(s, id).comp.iter().any(|c| c.lane == lane(s, id, 1) && c.start == 4.0 && c.end == 5.0);
    assert!(on_take_1(&k.s, k.kick) && on_take_1(&k.s, k.oh));
    assert_eq!(k.s.undo_title(), Some("Comp range to take"));
    k.s.undo();
    assert!(!on_take_1(&k.s, k.kick));

    let at = track(&k.s, k.kick).comp[0].end;
    k.s.run("comp.move_boundary", json!({ "track": k.oh.to_string(), "at": at, "to": at + 0.25 })).unwrap();
    assert_locked(&k, "boundary");
    let comp = track(&k.s, k.kick).comps[0].id;
    k.s.run("comp.trim", json!({ "comp": comp.to_string(), "edge": "end", "to": 6.0 })).unwrap();
    assert_locked(&k, "comp trim");
    k.s.run("comp.move", json!({ "comp": comp.to_string(), "seconds": 0.3 })).unwrap();
    assert_locked(&k, "comp move");
    k.s.run("take.toggle_mute", json!({ "lane": lane(&k.s, k.kick, 2).to_string() })).unwrap();
    assert_locked(&k, "take mute");
    let take = track(&k.s, k.snare).lanes[2].items[0].id;
    k.s.run("take.move_item", json!({ "item": take.to_string(), "lane": "new", "seconds": 0.1 })).unwrap();
    assert_locked(&k, "take to a new lane");
    assert_eq!(track(&k.s, k.oh).lanes.len(), track(&k.s, k.snare).lanes.len());
    // The comp level is each track's own, as item gain is.
    let comp = track(&k.s, k.kick).comps[0].id;
    k.s.run("comp.set_gain", json!({ "comp": comp.to_string(), "db": -3.0 })).unwrap();
    assert_eq!(track(&k.s, k.snare).comps[0].gain_db, 0.0);
}

#[test]
fn a_take_of_a_group_does_not_go_to_another_track() {
    let mut k = with_takes();
    let take = track(&k.s, k.kick).lanes[2].items[0].id;
    let to = lane(&k.s, k.bass, 0).to_string();
    let refused = k.s.run("take.move_item", json!({ "item": take.to_string(), "lane": to })).unwrap_err().to_string();
    assert!(refused.contains("stays on its track"), "{refused}");
}

#[test]
fn flattening_one_track_of_a_group_flattens_them_all() {
    let mut k = with_takes();
    k.s.view_mut().selection.tracks = [k.snare].into();
    k.s.run("comp.flatten", Value::Null).unwrap();
    assert_locked(&k, "flatten");
    assert_eq!(track(&k.s, k.kick).lanes.len(), 1);
    assert_eq!(k.s.view().selection.tracks.len(), 1, "the selected tracks stay as they were");
}

/// The same numbers on every run.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    /// Between `a` and `b`, in steps of a tenth of a millisecond, so that edges fall
    /// between samples as often as on them.
    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (self.next() % 1_000_000) as f64 / 1_000_000.0 * (b - a)
    }
}

/// One random edit of something on a random track of the group, through the actions as
/// the window runs them. Some are refused (nothing to glue, a trim past the file); that is
/// part of what is tried.
fn random_edit(s: &mut Session, tracks: &[TrackId], dice: &mut Dice) -> String {
    let track = s.project().track(tracks[dice.below(tracks.len())]).unwrap().clone();
    let all: Vec<(usize, Item)> =
        track.lanes.iter().enumerate().flat_map(|(n, l)| l.items.iter().map(move |i| (n, i.clone()))).collect();
    if all.is_empty() {
        return "nothing".into();
    }
    let (place, item) = all[dice.below(all.len())].clone();
    let selection = &mut s.view_mut().selection;
    (selection.items, selection.comps) = ([item.id].into(), Default::default());
    let inside = dice.between(item.start, item.end());
    let (action, args) = match dice.below(17) {
        0 | 1 => ("item.move_by", json!({ "seconds": dice.between(-0.7, 0.7) })),
        2 => ("item.trim_by", json!({ "start": dice.between(-0.3, 0.5) })),
        3 => ("item.trim_by", json!({ "end": dice.between(-0.5, 0.3) })),
        4 | 5 => ("item.split_at", json!({ "seconds": inside })),
        6 => ("item.slip_by", json!({ "seconds": dice.between(-0.2, 0.2) })),
        7 => ("item.set_fade_in", json!({ "seconds": dice.between(0.0, 0.4), "bend": dice.between(-1.0, 1.0) })),
        8 => ("item.set_fade_out", json!({ "seconds": dice.between(0.0, 0.4), "shape": "s_curve" })),
        9 if all.len() > 4 => ("item.delete", Value::Null),
        10 => ("item.duplicate", Value::Null),
        11 => ("item.glue", Value::Null),
        12 => ("item.toggle_mute", Value::Null),
        13 => ("item.set_gain", json!({ "db": dice.between(-12.0, 6.0) })),
        14 if track.lanes.len() > 1 => {
            let (a, b) = (dice.between(item.start, item.end()), dice.between(item.start, item.end()));
            let lane = track.lanes[if place == 0 { 1 } else { place }].id;
            ("comp.assign", json!({ "lane": lane.to_string(), "start": a.min(b), "end": a.max(b) + 0.01 }))
        }
        15 => ("item.toggle_reverse", Value::Null),
        16 if place > 0 => (
            "take.move_item",
            json!({ "item": item.id.to_string(), "lane": track.lanes[place].id.to_string(), "seconds": dice.between(-0.3, 0.3) }),
        ),
        _ => ("item.move_by", json!({ "seconds": dice.between(-0.1, 0.1) })),
    };
    match s.run(action, args) {
        Ok(()) => action.to_string(),
        Err(e) => format!("{action} (refused: {e})"),
    }
}

#[test]
fn after_a_long_random_run_of_edits_every_track_of_the_group_is_still_the_same_to_the_sample() {
    for seed in [1, 2, 3] {
        let mut k = with_takes();
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15 ^ seed);
        let tracks = [k.kick, k.snare, k.oh];
        let mut done = 0;
        for step in 0..300 {
            let what = random_edit(&mut k.s, &tracks, &mut dice);
            done += usize::from(!what.contains("refused"));
            assert_locked(&k, &format!("seed {seed}, step {step}: {what}"));
            if step % 50 == 49 {
                // Undo and redo keep them together too.
                k.s.undo();
                assert_locked(&k, "undo");
                k.s.redo();
            }
        }
        assert!(done > 150, "most edits are made, not refused: {done} of 300");
    }
}

#[test]
fn a_crossfade_moved_or_set_on_one_track_is_moved_or_set_on_all() {
    let mut k = grouped();
    // A second item on each, from 8.6 s, over the end of the first: a crossfade on each.
    for id in [k.kick, k.snare, k.oh] {
        let (lane, source) = (track(&k.s, id).lanes[0].id, items(&k.s, id)[0].source().unwrap());
        let item = Item::new(source, 8.6, 3.0, 9.1);
        k.s.edit("Overlap", |t| t.apply(Op::InsertItem { lane, item })).unwrap();
    }
    let earlier = items(&k.s, k.snare)[0].id;
    k.s.run("crossfade.set", json!({ "earlier": earlier.to_string(), "start": 8.4, "end": 9.0 })).unwrap();
    assert_locked(&k, "crossfade moved");
    assert_eq!(items(&k.s, k.oh)[1].start, 8.4);
    let both: std::collections::BTreeSet<ItemId> = items(&k.s, k.kick).iter().map(|i| i.id).collect();
    k.s.view_mut().selection.items = both;
    k.s.run("crossfade.set_shape", json!({ "shape": "linear" })).unwrap();
    k.s.run("crossfade.set_length", json!({ "seconds": 0.3 })).unwrap();
    assert_locked(&k, "crossfade set");
    assert_eq!(items(&k.s, k.snare)[1].fade_in.shape, FadeShape::Linear);
}

#[test]
fn tracks_recorded_together_become_a_group_in_the_same_step_unless_one_is_grouped() {
    let mut k = kit();
    let take =
        |track: TrackId| Recorded { track, source: source(&format!("take {track}")), file_start: 0.0, from: 10.0, until: 12.0 };
    moody_core::add_recordings_grouped(&mut k.s, vec![take(k.kick), take(k.snare)], true).unwrap();
    assert_eq!(groups(&k.s).len(), 1);
    assert_eq!(groups(&k.s)[0].tracks, vec![k.kick, k.snare]);
    assert_eq!(k.s.undo_title(), Some("Record"));
    k.s.undo();
    assert!(groups(&k.s).is_empty(), "one step");
    k.s.redo();
    // Snare is grouped: recording it with OH leaves both as they are.
    moody_core::add_recordings_grouped(&mut k.s, vec![take(k.snare), take(k.oh)], true).unwrap();
    assert_eq!(groups(&k.s).len(), 1);
    // The setting off, or one track alone: no group.
    moody_core::add_recordings_grouped(&mut k.s, vec![take(k.oh), take(k.bass)], false).unwrap();
    moody_core::add_recordings_grouped(&mut k.s, vec![take(k.bass)], true).unwrap();
    assert_eq!(groups(&k.s).len(), 1);
}
