//! Edit groups (D-7): every edit to an item of a grouped track is made the same, to the
//! sample, on the items lined up with it on the other tracks of the group, so the mics of a
//! drum kit keep their phase.
//!
//! How it is done, once for every action rather than in each one:
//!
//! - Every action is declared here (`LOCKS`) as free, or locked by how it finds what it
//!   works on: the selection (`Selection`: `Txn::selected_items` and its kin then also hand
//!   out the counterparts), the selected tracks (`Tracks`), or ids in its arguments (`Args`:
//!   the action runs once per track of the group, with the ids turned into those of the
//!   counterparts, all found before the first run). A unit test fails while an action of the
//!   registry is not declared, so a new one has to say.
//! - Afterwards `Snapshot::check` compares what the edit did on each track of the group:
//!   items that lined up still line up, with the same fades, mute, direction, timebase and
//!   the same change of offset; a piece made from one has its counterparts; comps that were
//!   the same are the same. Anything else refuses the whole edit, naming the track, so an
//!   edit is never made on some tracks of a group and not on others (a trim stopped by the
//!   end of one track's file, say).
//! - Snapping is the window's, done once on the item under the pointer; actions get a
//!   distance or a place and give all the same.
//!
//! A counterpart is an item on another track of the group, on the lane at the same place
//! (the main lane, take 1, …), that starts and ends within `NEAR` of it. A track with nothing
//! there takes no part. A track with something there that does not line up refuses the edit:
//! cutting it to fit would split what was not split (P2), and leaving it would break phase.

use crate::Error;
use crate::actions::{ActionDef, GLOBAL, edit, has_tracks};
use crate::args::{Args, Param};
use crate::session::{Selection, Session, Txn, View};
use moody_model::{
    Comp, CompId, CompSeg, Composition, CompositionId, EditGroup, Fade, Item, ItemId, Lane, LaneId, Op, Project, Timebase, Track,
    TrackId,
};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

/// Within this two edges are the same: far under a sample at any rate (5 µs at 192 kHz).
pub const NEAR: f64 = 1e-6;

/// What a refusal tells the user to do.
const SUSPEND: &str = "suspend edit groups (⇧⌘G) to edit one track alone";

/// How an action finds what it works on, for locking it to its edit group.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Lock {
    /// Not an edit of items, or one each item keeps to itself (its gain, name, colour).
    Free,
    /// Works on the selected items and comps; their counterparts are worked on too.
    Selection,
    /// Works on the selected tracks; the tracks of their groups are worked on too.
    Tracks,
    /// Names what it works on in these arguments (ids of items, comps, lanes, tracks).
    Args(&'static [&'static str]),
}

use Lock::{Args as Ids, Free, Selection as Sel, Tracks};

/// Every action and how it is locked. Free unless an item's place, length, content, fades
/// or take structure could come apart from its counterparts'. Gain, comp level, names and
/// transient sensitivity are each item's own: mics are balanced by their levels.
const LOCKS: &[(&str, Lock)] = &[
    ("item.split_at_cursor", Sel),
    ("item.split_at", Sel),
    ("item.split_at_transients", Sel),
    ("item.delete", Sel),
    ("item.move_by", Sel),
    ("item.duplicate", Sel),
    ("item.duplicate_to", Sel),
    ("item.glue", Sel),
    ("item.trim_start_to_cursor", Sel),
    ("item.trim_end_to_cursor", Sel),
    ("item.trim_by", Sel),
    ("item.slip_by", Sel),
    ("item.set_fade_in", Sel),
    ("item.set_fade_out", Sel),
    ("item.toggle_mute", Sel),
    ("item.toggle_reverse", Sel),
    ("item.toggle_varispeed", Sel),
    ("item.set_timebase", Sel),
    ("item.crossfade", Sel),
    ("crossfade.set_length", Sel),
    ("crossfade.set_shape", Sel),
    ("crossfade.set", Ids(&["earlier"])),
    ("comp.assign", Ids(&["lane"])),
    ("comp.move_boundary", Ids(&["track"])),
    ("comp.set_fade", Ids(&["track"])),
    ("comp.flatten", Tracks),
    ("comp.set_fade_in", Ids(&["comp"])),
    ("comp.set_fade_out", Ids(&["comp"])),
    ("comp.trim", Ids(&["comp"])),
    ("comp.move", Ids(&["comp"])),
    ("take.move_item", Ids(&["item", "lane", "track"])),
    ("take.copy_item", Ids(&["item", "lane", "track"])),
    ("take.move", Ids(&["lane"])),
    ("take.toggle_mute", Ids(&["lane"])),
    ("take.remove", Ids(&["lane"])),
    ("item.add_warp_marker", Ids(&["item"])),
    ("item.move_warp_marker", Ids(&["item"])),
    ("item.remove_warp_marker", Ids(&["item"])),
    ("item.clear_warp", Sel),
    ("item.set_stretch", Sel),
    ("item.stretch_to", Ids(&["item"])),
    ("item.quantize_transients", Sel),
    ("item.align_to_track", Sel),
];

/// The other names of the group actions (see `ActionDef::also`).
pub(crate) const ALSO: &[(&str, &str)] = &[
    ("group.toggle", "edit group, link tracks, group tracks, ungroup, drums, multitrack, phase lock"),
    ("group.remove_tracks", "ungroup, unlink, leave group, edit group"),
    ("group.rename", "name edit group, label group"),
    ("group.toggle_suspended", "suspend group, resume group, edit alone, unlink for now, bypass group, groups off"),
];

/// The rows a move of the selection may go: none while it reaches into an edit group,
/// whose items move in time only, so they stay on their tracks beside each other.
pub(crate) fn in_time_only(t: &Txn, rows: i64) -> i64 {
    if t.reach.is_some() { 0 } else { rows }
}

pub(crate) fn lock_of(id: &str) -> Lock {
    LOCKS.iter().find(|(name, _)| *name == id).map_or(Free, |(_, lock)| *lock)
}

pub(crate) fn actions() -> Vec<ActionDef> {
    const RENAME: &[Param] =
        &[Param::text("group", "An edit group: its name or its id", None), Param::text("name", "The new name", None)];
    vec![
        edit("group.toggle", "Group or ungroup tracks for editing", GLOBAL, &[], has_tracks, toggle),
        edit("group.remove_tracks", "Take tracks out of their edit group", GLOBAL, &[], in_group, |t, _| {
            let selected: Vec<TrackId> = t.view.selection.tracks.iter().copied().collect();
            edit_groups(t, |groups| take_out(groups, &selected))
        }),
        edit("group.rename", "Rename an edit group", GLOBAL, RENAME, has_groups, rename),
        edit("group.toggle_suspended", "Suspend or resume edit groups", GLOBAL, &[], has_groups, |t, _| {
            t.view.groups_suspended = !t.view.groups_suspended;
            Ok(())
        }),
    ]
}

/// The free and locked actions that are not declared, for the test that keeps `LOCKS`
/// complete: every action that is not here is free, and must say so in `FREE`.
#[cfg(test)]
const FREE: &[&str] = &[
    // An empty item for the Draw tool, on the one track it is drawn on.
    "item.add_midi",
    "item.set_gain",
    "item.adjust_gain",
    "item.even_out_levels",
    "item.rename",
    "item.set_transient_sensitivity",
    "comp.set_gain",
    "take.rename",
    "take.audition",
];

fn has_groups(s: &Session) -> bool {
    s.project().composition(s.view().composition).is_some_and(|c| !c.props.groups.is_empty())
}

fn in_group(s: &Session) -> bool {
    let Some(c) = s.project().composition(s.view().composition) else { return false };
    s.view().selection.tracks.iter().any(|t| c.props.groups.iter().any(|g| g.tracks.contains(t)))
}

/// The tracks of `composition`'s groups as they are worked with: those that exist, in the
/// order of the track list, in groups of two or more. None while groups are suspended.
pub(crate) fn active(project: &Project, view: &View) -> Vec<Group> {
    let Some(composition) = project.composition(view.composition) else { return Vec::new() };
    if view.groups_suspended {
        return Vec::new();
    }
    of(composition)
}

/// A group as it is worked with: its tracks that exist, in the order of the track list.
#[derive(Clone, Debug)]
pub(crate) struct Group {
    pub(crate) tracks: Vec<TrackId>,
}

fn of(composition: &Composition) -> Vec<Group> {
    let order: Vec<TrackId> = composition.tracks_flat().into_iter().map(|(t, _)| t.id).collect();
    composition
        .props
        .groups
        .iter()
        .map(|g| Group { tracks: order.iter().copied().filter(|id| g.tracks.contains(id)).collect() })
        .filter(|g| g.tracks.len() >= 2)
        .collect()
}

fn group_of(groups: &[Group], track: TrackId) -> Option<&Group> {
    groups.iter().find(|g| g.tracks.contains(&track))
}

/// What is on another track of the group where something is.
enum Found<T> {
    /// It lines up.
    Same(T),
    /// Nothing is there: the track takes no part.
    Nothing,
    /// Something is there that does not line up.
    Mismatch,
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= NEAR
}

/// The item on `track`'s lane at `lane` (counted with the main lane as 0) lined up with
/// `item`.
fn counterpart<'a>(track: &'a Track, lane: usize, item: &Item) -> Found<&'a Item> {
    let Some(lane) = track.lanes.get(lane) else {
        return if track.items().any(|i| overlaps(i.start, i.end(), item.start, item.end())) && lane > 0 {
            Found::Mismatch
        } else {
            Found::Nothing
        };
    };
    if let Some(found) = likest(lane.items.iter().filter(|i| same(i.start, item.start) && same(i.len, item.len)), item) {
        return Found::Same(found);
    }
    match lane.items.iter().any(|i| overlaps(i.start, i.end(), item.start, item.end())) {
        true => Found::Mismatch,
        false => Found::Nothing,
    }
}

/// Of items in the same place (a copy dropped onto its original), the one most like
/// `item`: heard the same, then playing the same stretch of its file.
fn likest<'a>(items: impl Iterator<Item = &'a Item>, item: &Item) -> Option<&'a Item> {
    let alike = |i: &Item| (same_heard(i, item), i.offset().zip(item.offset()).is_some_and(|(a, b)| same(a, b)));
    items.max_by_key(|i| alike(i))
}

fn overlaps(a0: f64, a1: f64, b0: f64, b1: f64) -> bool {
    a1.min(b1) - a0.max(b0) > NEAR
}

/// The comp on `track` lined up with `comp`.
fn counterpart_comp<'a>(track: &'a Track, comp: &Comp) -> Found<&'a Comp> {
    if let Some(found) = track.comps.iter().find(|c| same(c.start, comp.start) && same(c.end, comp.end)) {
        return Found::Same(found);
    }
    match track.items().any(|i| overlaps(i.start, i.end(), comp.start, comp.end)) {
        true => Found::Mismatch,
        false => Found::Nothing,
    }
}

fn place_of(track: &Track, lane: LaneId) -> usize {
    track.lanes.iter().position(|l| l.id == lane).unwrap_or(0)
}

fn name(project: &Project, track: TrackId) -> String {
    project.track(track).map_or_else(String::new, |t| t.props.name.clone())
}

fn mismatch(project: &Project, member: TrackId, of: TrackId) -> Error {
    Error::Refused(format!(
        "“{}” has an item here that does not line up with the one on “{}” (same edit group): {SUSPEND}",
        name(project, member),
        name(project, of)
    ))
}

/// What a selection reaches through the groups: the counterparts of its items and comps,
/// and for each counterpart item the selected one it stands beside.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    pub(crate) items: BTreeSet<ItemId>,
    pub(crate) comps: BTreeSet<CompId>,
    pub(crate) leader: HashMap<ItemId, ItemId>,
}

/// The counterparts of `selection` on the other tracks of its groups. With `strict`, a
/// track where something does not line up refuses; otherwise it is passed over.
fn reach(
    project: &Project,
    composition: CompositionId,
    groups: &[Group],
    selection: &Selection,
    strict: bool,
) -> Result<Reach, Error> {
    let mut reach = Reach::default();
    let Some(composition) = project.composition(composition) else { return Ok(reach) };
    let tracks = composition.tracks_flat();
    let track = |id: TrackId| tracks.iter().find(|(t, _)| t.id == id).map(|(t, _)| *t);
    for (own, _) in &tracks {
        let Some(group) = group_of(groups, own.id) else { continue };
        let others = group.tracks.iter().filter(|id| **id != own.id).filter_map(|id| track(*id));
        let items: Vec<(usize, &Item)> = own
            .lanes
            .iter()
            .enumerate()
            .flat_map(|(n, l)| l.items.iter().map(move |i| (n, i)))
            .filter(|(_, i)| selection.items.contains(&i.id))
            .collect();
        let comps: Vec<&Comp> = own.comps.iter().filter(|c| selection.comps.contains(&c.id)).collect();
        if items.is_empty() && comps.is_empty() {
            continue;
        }
        for other in others {
            for (lane, item) in &items {
                match counterpart(other, *lane, item) {
                    Found::Same(found) => {
                        if !selection.items.contains(&found.id) {
                            reach.items.insert(found.id);
                            reach.leader.entry(found.id).or_insert(item.id);
                        }
                    }
                    Found::Nothing => {}
                    Found::Mismatch if strict => return Err(mismatch(project, other.id, own.id)),
                    Found::Mismatch => {}
                }
            }
            for comp in &comps {
                match counterpart_comp(other, comp) {
                    Found::Same(found) => _ = reach.comps.insert(found.id),
                    Found::Nothing => {}
                    Found::Mismatch if strict => return Err(mismatch(project, other.id, own.id)),
                    Found::Mismatch => {}
                }
            }
        }
    }
    Ok(reach)
}

impl Session {
    /// The selection as the window shows it: with the counterparts of the selected items
    /// and comps on the other tracks of their edit groups, which a locked edit works on too.
    pub fn group_selection(&self) -> Selection {
        let mut selection = self.view().selection.clone();
        let groups = active(self.project(), self.view());
        if groups.is_empty() {
            return selection;
        }
        if let Ok(reach) = reach(self.project(), self.view().composition, &groups, &selection, false) {
            selection.items.extend(reach.items);
            selection.comps.extend(reach.comps);
        }
        selection
    }

    /// The edit group `track` is in, with the tracks of it that exist.
    pub fn group_of(&self, track: TrackId) -> Option<(&EditGroup, usize)> {
        let composition = self.project().composition(self.view().composition)?;
        let group = composition.props.groups.iter().find(|g| g.tracks.contains(&track))?;
        Some((group, composition.props.groups.iter().position(|g| g.id == group.id).unwrap_or(0)))
    }
}

/// Runs the action `def` as its lock says: on its own when no edit group is concerned,
/// else on the group, checked afterwards.
pub(crate) fn run(
    t: &mut Txn,
    def: &ActionDef,
    f: fn(&mut Txn, &Args) -> Result<(), Error>,
    raw: &Value,
    args: &Args,
) -> Result<(), Error> {
    let groups = active(t.project(), t.view);
    if groups.is_empty() {
        return f(t, args);
    }
    match lock_of(def.id) {
        Free => f(t, args),
        Sel => {
            let reach = reach(t.project(), t.view.composition, &groups, &t.view.selection, true)?;
            if reach.items.is_empty() && reach.comps.is_empty() {
                return f(t, args);
            }
            let before = Snapshot::of(t.project(), &groups);
            t.reach = Some(reach);
            let result = f(t, args);
            t.reach = None;
            result?;
            if raw.get("tracks").and_then(Value::as_f64).is_some_and(|rows| rows.round() != 0.0) {
                t.view.note = Some(format!("an edit group moves in time only, on its own tracks: {SUSPEND}"));
            }
            before.check(t.project())?;
            before.say_hidden(t);
            Ok(())
        }
        Tracks => {
            let own = t.view.selection.tracks.clone();
            let reached: Vec<TrackId> =
                own.iter().filter_map(|id| group_of(&groups, *id)).flat_map(|g| g.tracks.iter().copied()).collect();
            if reached.iter().all(|id| own.contains(id)) {
                return f(t, args);
            }
            let before = Snapshot::of(t.project(), &groups);
            t.view.selection.tracks.extend(reached);
            let result = f(t, args);
            t.view.selection.tracks = own;
            result?;
            before.check(t.project())?;
            before.say_hidden(t);
            Ok(())
        }
        Ids(names) => {
            let runs = mapped(t.project(), &groups, raw, names)?;
            if runs.len() <= 1 {
                return f(t, args);
            }
            let before = Snapshot::of(t.project(), &groups);
            // What MIDI has not got (a comp's fades) is passed over on the MIDI tracks of
            // a group, as a fade is on the MIDI items of a selection; refused when none
            // of the group's tracks has it.
            let mut passed: Option<Error> = None;
            for (n, raw) in runs.into_iter().enumerate() {
                let args = Args::parse(def.params, &raw).map_err(|why| Error::Args { action: def.id, why })?;
                match f(t, &args) {
                    Err(Error::Refused(why)) if why == crate::midi::NO_COMP_FADES => passed = Some(Error::Refused(why)),
                    // Refused on a counterpart (a warp marker on the notes of a trigger
                    // beside its mics): say which track, since it is not the one edited.
                    Err(Error::Refused(why)) if n > 0 => {
                        let track = home_of(t.project(), &raw, names).map_or_else(String::new, |id| name(t.project(), id));
                        return Err(Error::Refused(format!("“{track}”, in the same edit group: {why}; {SUSPEND}")));
                    }
                    other => other?,
                }
            }
            if let Some(refusal) = passed.filter(|_| before.unchanged(t.project())) {
                return Err(refusal);
            }
            before.check(t.project())?;
            before.say_hidden(t);
            Ok(())
        }
    }
}

/// The track of the first thing `raw` names in `names` (an item, a comp, a lane, a track).
fn home_of(project: &Project, raw: &Value, names: &[&str]) -> Option<TrackId> {
    names.iter().find_map(|name| {
        let id = raw.get(name).and_then(Value::as_str)?;
        let item = id.parse::<ItemId>().ok().and_then(|id| project.item(id)).map(|f| f.track.id);
        let comp = || id.parse::<CompId>().ok().and_then(|id| project.comp(id)).map(|(t, _)| t.id);
        let lane = || id.parse::<LaneId>().ok().and_then(|id| project.lane(id)).map(|(t, _)| t.id);
        let track = || id.parse::<TrackId>().ok().filter(|id| project.track(*id).is_some());
        item.or_else(comp).or_else(lane).or_else(track)
    })
}

/// The arguments of an action that names its targets in `names`, once for each track of
/// the group of what they name, the ids turned into those of each track's counterparts:
/// the track named first, then the others in order. Only the first when no group is
/// concerned.
fn mapped(project: &Project, groups: &[Group], raw: &Value, names: &[&str]) -> Result<Vec<Value>, Error> {
    let text = |name: &str| raw.get(name).and_then(Value::as_str).unwrap_or("");
    // What is named, and on which track.
    enum Named<'a> {
        Item(usize, &'a Item),
        Comp(&'a Comp),
        Lane(usize),
        Track,
    }
    let mut named: Vec<(&str, TrackId, Named)> = Vec::new();
    for name in names {
        let id = text(name);
        if let Ok(id) = id.parse::<ItemId>()
            && let Some(found) = project.item(id)
        {
            named.push((name, found.track.id, Named::Item(place_of(found.track, found.lane.id), found.item)));
        } else if let Ok(id) = id.parse::<CompId>()
            && let Some((track, comp)) = project.comp(id)
        {
            named.push((name, track.id, Named::Comp(comp)));
        } else if let Ok(id) = id.parse::<LaneId>()
            && let Some((track, lane)) = project.lane(id)
        {
            named.push((name, track.id, Named::Lane(place_of(track, lane.id))));
        } else if let Ok(id) = id.parse::<TrackId>()
            && project.track(id).is_some()
        {
            named.push((name, id, Named::Track));
        }
    }
    let Some(&(_, home, _)) = named.first() else { return Ok(vec![raw.clone()]) };
    let Some(group) = group_of(groups, home) else { return Ok(vec![raw.clone()]) };
    // A take that goes to another track leaves its group behind.
    if let Some((_, away, _)) = named.iter().find(|(_, track, _)| *track != home) {
        return Err(Error::Refused(format!(
            "a take of an edit group stays on its track: {SUSPEND} and move it to “{}”",
            name(project, *away)
        )));
    }
    let mut runs = vec![raw.clone()];
    'members: for member in group.tracks.iter().filter(|id| **id != home) {
        let track = project.track(*member).expect("a group's tracks exist");
        let mut args = raw.clone();
        for (name, _, what) in &named {
            let id = match what {
                Named::Item(lane, item) => match counterpart(track, *lane, item) {
                    Found::Same(found) => found.id.to_string(),
                    Found::Nothing => continue 'members,
                    Found::Mismatch => return Err(mismatch(project, *member, home)),
                },
                Named::Comp(comp) => match counterpart_comp(track, comp) {
                    Found::Same(found) => found.id.to_string(),
                    Found::Nothing => continue 'members,
                    Found::Mismatch => return Err(mismatch(project, *member, home)),
                },
                Named::Lane(lane) => match track.lanes.get(*lane) {
                    Some(found) => found.id.to_string(),
                    // A track with no takes takes no part in what is done to takes.
                    None if track.lanes.len() == 1 => continue 'members,
                    None => {
                        return Err(Error::Refused(format!(
                            "“{}” has other takes than “{}”, its edit group: {SUSPEND}",
                            track.props.name,
                            self::name(project, home)
                        )));
                    }
                },
                // A track named is named for its takes and comps (`comp.move_boundary`).
                Named::Track if track.lanes.len() == 1 => continue 'members,
                Named::Track => member.to_string(),
            };
            args[*name] = Value::String(id);
        }
        runs.push(args);
    }
    Ok(runs)
}

/// The tracks of the groups as they were before an edit, to check it by.
struct Snapshot {
    groups: Vec<Group>,
    tracks: HashMap<TrackId, Held>,
}

/// What of a track an edit group keeps lined up.
struct Held {
    name: String,
    lanes: Vec<Lane>,
    comp: Vec<CompSeg>,
    comps: Vec<Comp>,
}

impl Held {
    fn of(track: &Track) -> Held {
        Held { name: track.props.name.clone(), lanes: track.lanes.clone(), comp: track.comp.clone(), comps: track.comps.clone() }
    }
}

/// Items on the tracks of a group that line up: one per track at most.
type Tuple<'a> = Vec<(TrackId, usize, &'a Item)>;

fn tuples<'a>(group: &Group, tracks: &'a HashMap<TrackId, Held>) -> Vec<Tuple<'a>> {
    let mut out: Vec<Tuple> = Vec::new();
    for id in &group.tracks {
        let Some(held) = tracks.get(id) else { continue };
        for (n, lane) in held.lanes.iter().enumerate() {
            for item in &lane.items {
                let fits = |t: &Tuple| {
                    let (_, l, first) = t[0];
                    l == n && same(first.start, item.start) && same(first.len, item.len) && t.iter().all(|(o, _, _)| o != id)
                };
                // As `counterpart` picks among items in one place.
                let firsts = out.iter().filter(|t| fits(t)).map(|t| t[0].2);
                let pick = likest(firsts, item).map(|first| first.id);
                match out.iter_mut().find(|t| Some(t[0].2.id) == pick) {
                    Some(tuple) => tuple.push((*id, n, item)),
                    None => out.push(vec![(*id, n, item)]),
                }
            }
        }
    }
    out.retain(|t| t.len() >= 2);
    out
}

/// What an item's counterparts must share, besides its place: what is heard of it.
fn heard(item: &Item) -> (Fade, Fade, bool, bool, bool, Timebase) {
    (item.fade_in, item.fade_out, item.mute, item.reversed, item.varispeed, item.timebase)
}

/// A track's comps as they must match those of the rest of its group: by lane place.
/// A track's comp ranges (by lane place), its comps and its lanes' mutes.
type CompShape = (Vec<(f64, f64, usize, Fade, Fade)>, Vec<(f64, f64, Fade, Fade)>, Vec<bool>);

fn comp_shape(held: &Held) -> CompShape {
    let place = |lane: LaneId| held.lanes.iter().position(|l| l.id == lane).unwrap_or(usize::MAX);
    let segs = held.comp.iter().map(|s| (s.start, s.end, place(s.lane), s.fade, s.end_fade)).collect();
    let comps = held.comps.iter().map(|c| (c.start, c.end, c.fade_in, c.fade_out)).collect();
    (segs, comps, held.lanes.iter().map(|l| l.mute).collect())
}

/// Which of a track's comps are of MIDI takes only: they have no fades to compare
/// (`takes::midi_comp`).
fn midi_comps(held: &Held) -> Vec<bool> {
    let takes = || held.lanes.iter().skip(1).flat_map(|l| &l.items);
    let midi = |c: &Comp| {
        let mut own = takes().filter(|i| c.items.contains(&i.id)).peekable();
        own.peek().is_some() && own.all(Item::is_midi)
    };
    held.comps.iter().map(midi).collect()
}

fn same_shape(a: &Held, b: &Held) -> bool {
    let (sa, ca, ma) = comp_shape(a);
    let (sb, cb, mb) = comp_shape(b);
    let fades = |x: &Fade, y: &Fade| same(x.len, y.len) && x.shape == y.shape && same(x.bend, y.bend);
    sa.len() == sb.len()
        && ca.len() == cb.len()
        && ma == mb
        && sa
            .iter()
            .zip(&sb)
            .all(|(x, y)| same(x.0, y.0) && same(x.1, y.1) && x.2 == y.2 && fades(&x.3, &y.3) && fades(&x.4, &y.4))
        && ca.iter().zip(&cb).zip(midi_comps(a).iter().zip(midi_comps(b))).all(|((x, y), (mx, my))| {
            // A comp of MIDI takes has no fades: beside audio only its place is compared.
            same(x.0, y.0) && same(x.1, y.1) && (*mx || my || (fades(&x.2, &y.2) && fades(&x.3, &y.3)))
        })
}

impl Snapshot {
    /// Says how many hidden tracks the edit changed through their groups, as a time edit
    /// does: phase comes before sight, so they were edited, and the user should know.
    fn say_hidden(&self, t: &mut Txn) {
        let Some(composition) = t.project().composition(t.view.composition) else { return };
        let hidden = t.view.hidden_tracks(composition);
        let changed = hidden
            .iter()
            .filter(|track| self.tracks.get(&track.id).is_some_and(|was| was.lanes != track.lanes || was.comp != track.comp))
            .count();
        let said = match changed {
            0 => return,
            1 => "1 hidden track changed too".to_string(),
            n => format!("{n} hidden tracks changed too"),
        };
        t.view.note = Some(match t.view.note.take() {
            Some(note) if !note.is_empty() => format!("{note}; {said}"),
            _ => said,
        });
    }

    /// Whether nothing of the tracks it holds was changed.
    fn unchanged(&self, project: &Project) -> bool {
        self.tracks.iter().all(|(id, was)| {
            project.track(*id).is_some_and(|t| t.lanes == was.lanes && t.comp == was.comp && t.comps == was.comps)
        })
    }

    fn of(project: &Project, groups: &[Group]) -> Snapshot {
        let tracks =
            groups.iter().flat_map(|g| &g.tracks).filter_map(|id| project.track(*id)).map(|t| (t.id, Held::of(t))).collect();
        Snapshot { groups: groups.to_vec(), tracks }
    }

    /// Refuses the edit when it was not made the same on every track of a group.
    fn check(&self, project: &Project) -> Result<(), Error> {
        let now: HashMap<TrackId, Held> =
            self.tracks.keys().filter_map(|id| project.track(*id)).map(|t| (t.id, Held::of(t))).collect();
        let refuse = |track: TrackId| {
            let name = self.tracks.get(&track).map_or("", |h| h.name.as_str());
            Err(Error::Refused(format!(
                "the edit cannot be made the same on “{name}” as on the rest of its edit group, so it was not made: {SUSPEND}"
            )))
        };
        for group in &self.groups {
            // Where each item of the group is now.
            let mut found: HashMap<ItemId, (TrackId, usize, &Item)> = HashMap::new();
            for id in &group.tracks {
                let Some(held) = now.get(id) else { continue };
                for (n, lane) in held.lanes.iter().enumerate() {
                    found.extend(lane.items.iter().map(|i| (i.id, (*id, n, i))));
                }
            }
            let tuples = tuples(group, &self.tracks);
            for tuple in &tuples {
                let after: Vec<Option<&(TrackId, usize, &Item)>> =
                    tuple.iter().map(|(track, _, item)| found.get(&item.id).filter(|f| f.0 == *track)).collect();
                if after.iter().all(Option::is_none) {
                    continue;
                }
                if let Some(n) = after.iter().position(Option::is_none) {
                    return refuse(tuple[n].0);
                }
                let after: Vec<_> = after.into_iter().flatten().collect();
                let (_, lane, first) = after[0];
                let (_, _, was) = tuple[0];
                let heard_alike = tuple.iter().all(|(_, _, i)| heard(i) == heard(was));
                let warped_alike = tuple.iter().all(|(_, _, i)| same_warp(i, was));
                for (k, (track, l, item)) in after.iter().enumerate() {
                    let before = tuple[k].2;
                    // A click item has no file to slip: what it plays never shifts.
                    let shift = |i: &Item, b: &Item| i.offset().zip(b.offset()).map_or(0.0, |(a, b)| a - b);
                    let moved_alike = same(shift(item, before), shift(first, was));
                    if l != lane
                        || !same(item.start, first.start)
                        || !same(item.len, first.len)
                        || !moved_alike
                        || (heard_alike && !same_heard(item, first))
                        || (warped_alike && !same_warp(item, first))
                    {
                        return refuse(*track);
                    }
                }
            }
            // A piece made from an item (a split, a copy) has the counterparts it had.
            let ids: BTreeSet<ItemId> =
                self.tracks.values().flat_map(|h| h.lanes.iter().flat_map(|l| l.items.iter().map(|i| i.id))).collect();
            let fresh: Vec<&(TrackId, usize, &Item)> = found.values().filter(|(_, _, i)| !ids.contains(&i.id)).collect();
            for (track, lane, item) in &fresh {
                let Some(from) = self.tracks.get(track).and_then(|h| made_from(h, item)) else { continue };
                let Some(tuple) = tuples.iter().find(|t| t.iter().any(|(_, _, i)| i.id == from)) else { continue };
                let heard_alike = tuple.iter().all(|(_, _, i)| heard(i) == heard(tuple[0].2));
                for (other, _, _) in tuple.iter().filter(|(o, _, _)| o != track) {
                    let lined = fresh.iter().any(|(o, l, i)| {
                        o == other
                            && l == lane
                            && same(i.start, item.start)
                            && same(i.len, item.len)
                            && (!heard_alike || same_heard(i, item))
                    });
                    // Notes do not crossfade, so a flattened MIDI comp is one item where
                    // the audio beside it is a piece for each take: it lines up by
                    // reaching over them.
                    let covered = !item.is_midi()
                        && fresh.iter().any(|(o, l, i)| {
                            o == other && l == lane && i.is_midi() && i.start <= item.start + NEAR && i.end() >= item.end() - NEAR
                        });
                    if !lined && !covered {
                        return refuse(*other);
                    }
                }
            }
            // Comps that were the same stay the same.
            for (n, a) in group.tracks.iter().enumerate() {
                for b in &group.tracks[n + 1..] {
                    let (Some(wa), Some(wb), Some(na), Some(nb)) =
                        (self.tracks.get(a), self.tracks.get(b), now.get(a), now.get(b))
                    else {
                        continue;
                    };
                    if wa.lanes.len() > 1 && same_shape(wa, wb) && !same_shape(na, nb) {
                        return refuse(*b);
                    }
                }
            }
        }
        Ok(())
    }
}

fn same_heard(a: &Item, b: &Item) -> bool {
    let fade = |x: &Fade, y: &Fade| same(x.len, y.len) && x.shape == y.shape && same(x.bend, y.bend);
    // A MIDI item has no fades, is never reversed and always musical: beside audio (a
    // trigger track grouped with its mics) only what both have is compared.
    if a.is_midi() != b.is_midi() {
        return a.mute == b.mute;
    }
    fade(&a.fade_in, &b.fade_in)
        && fade(&a.fade_out, &b.fade_out)
        && a.mute == b.mute
        && a.reversed == b.reversed
        && a.varispeed == b.varispeed
        && a.timebase == b.timebase
}

/// Whether two items play their sources through the same warp map (D-10), each in its own
/// frame: the same markers, moved by the difference of their offsets.
fn same_warp(a: &Item, b: &Item) -> bool {
    let (Some(oa), Some(ob)) = (a.offset(), b.offset()) else { return a.warp == b.warp };
    let (ma, mb) = (a.warp.shifted(-oa), b.warp.shifted(-ob));
    ma.markers().len() == mb.markers().len()
        && ma.markers().iter().zip(mb.markers()).all(|(x, y)| same(x.at, y.at) && same(x.src, y.src))
}

/// The item of `held` that `item`, new, was made from: one of the same source whose stretch
/// of it overlaps.
fn made_from(held: &Held, item: &Item) -> Option<ItemId> {
    let (source, offset) = (item.source()?, item.offset()?);
    let items = held.lanes.iter().flat_map(|l| &l.items);
    let from = items.filter(|i| i.source() == Some(source)).find(|i| {
        let o = i.offset().unwrap_or(0.0);
        overlaps(o, o + i.len, offset, offset + item.len)
    });
    from.map(|i| i.id)
}

/// Makes or dissolves a group of the selected tracks, a folder standing for itself and
/// everything in it (DESIGN §8). All of them in one group: they leave it (the group goes
/// when fewer than two are left). Some in one group: the rest join it. None in a group:
/// they make a new one, named after the folder when one was selected alone.
fn toggle(t: &mut Txn, _: &Args) -> Result<(), Error> {
    let composition = t.composition();
    let selected = &t.view.selection.tracks;
    let mut tracks: Vec<TrackId> = Vec::new();
    for (track, _) in composition.tracks_flat() {
        if selected.contains(&track.id) {
            let mut inside = Vec::new();
            walk(track, &mut inside);
            tracks.extend(inside.into_iter().filter(|id| !tracks.contains(id)).collect::<Vec<_>>());
        }
    }
    let groups = &composition.props.groups;
    let of = |id: &TrackId| groups.iter().position(|g| g.tracks.contains(id));
    let touched: BTreeSet<usize> = tracks.iter().filter_map(of).collect();
    match touched.len() {
        0 => {
            if tracks.len() < 2 {
                return Err(Error::Refused("an edit group needs two tracks or more: select them, or a folder".into()));
            }
            let folder =
                (selected.len() == 1).then(|| composition.tracks_flat().into_iter().find(|(tr, _)| selected.contains(&tr.id)));
            let folder = folder.flatten().filter(|(tr, _)| !tr.children.is_empty()).map(|(tr, _)| tr.props.name.clone());
            let group = EditGroup::new(free_name(groups, folder), tracks);
            edit_groups(t, |groups| groups.push(group))
        }
        1 => {
            let n = *touched.first().expect("one");
            if tracks.iter().all(|id| of(id) == Some(n)) {
                edit_groups(t, |groups| take_out(groups, &tracks))
            } else {
                let joining: Vec<TrackId> = tracks.iter().copied().filter(|id| of(id).is_none()).collect();
                edit_groups(t, |groups| groups[n].tracks.extend(joining))
            }
        }
        _ => {
            let names: Vec<String> = touched.iter().map(|n| format!("“{}”", groups[*n].name)).collect();
            Err(Error::Refused(format!(
                "the selected tracks are in the edit groups {}: take them out of one first",
                names.join(" and ")
            )))
        }
    }
}

/// `wanted` when no group has it, else the first of "Group 1", "Group 2"… that is free.
fn free_name(groups: &[EditGroup], wanted: Option<String>) -> String {
    let taken = |name: &str| groups.iter().any(|g| g.name.eq_ignore_ascii_case(name));
    match wanted.filter(|n| !taken(n)) {
        Some(name) => name,
        None => (1..).map(|n| format!("Group {n}")).find(|n| !taken(n)).expect("a free name"),
    }
}

/// Makes the tracks of one recording an edit group (ROADMAP M4: tracks recorded together
/// are grouped), when there are two or more and none of them is in a group already: a
/// track that is keeps its group, and the others are left as they are, never regrouped
/// behind the user's back.
pub(crate) fn group_recorded(t: &mut Txn, tracks: Vec<TrackId>) -> Result<(), Error> {
    let groups = &t.composition().props.groups;
    if tracks.len() < 2 || tracks.iter().any(|id| groups.iter().any(|g| g.tracks.contains(id))) {
        return Ok(());
    }
    let group = EditGroup::new(free_name(groups, None), tracks);
    edit_groups(t, |groups| groups.push(group))
}

fn walk(track: &Track, out: &mut Vec<TrackId>) {
    out.push(track.id);
    for child in &track.children {
        walk(child, out);
    }
}

/// Takes `tracks` out of their groups; a group left with fewer than two goes.
fn take_out(groups: &mut Vec<EditGroup>, tracks: &[TrackId]) {
    for group in groups.iter_mut() {
        group.tracks.retain(|id| !tracks.contains(id));
    }
    groups.retain(|g| g.tracks.len() >= 2);
}

fn rename(t: &mut Txn, args: &Args) -> Result<(), Error> {
    let (which, name) = (args.text("group").trim().to_string(), args.text("name").trim().to_string());
    let groups = &t.composition().props.groups;
    let n = groups
        .iter()
        .position(|g| g.name.eq_ignore_ascii_case(&which) || g.id.to_string() == which)
        .ok_or_else(|| Error::Refused(format!("there is no edit group “{which}”")))?;
    edit_groups(t, |groups| groups[n].name = name)
}

fn edit_groups(t: &mut Txn, change: impl FnOnce(&mut Vec<EditGroup>)) -> Result<(), Error> {
    let composition = t.composition();
    let mut props = composition.props.clone();
    change(&mut props.groups);
    if props == composition.props {
        return Ok(());
    }
    let id = composition.id;
    t.apply(Op::SetComposition { id, props })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_says_whether_its_edits_are_locked_to_the_group() {
        let free_by_kind = |id: &str| {
            ["cursor.", "range.", "select.", "tempo.", "section.", "marker.", "track.", "click.", "automation.", "set.", "fx."]
                .iter()
                // Notes are an item's content, each item its own (a layered synth's parts differ).
                .chain(&["send.", "master.", "transients.", "takes.", "group.", "edit.", "transport.", "view.", "note.", "key."])
                .any(|prefix| id.starts_with(prefix))
        };
        let undeclared: Vec<&str> = crate::actions::standard()
            .iter()
            .map(|a| a.id)
            .filter(|id| !free_by_kind(id) && !FREE.contains(id) && !LOCKS.iter().any(|(name, _)| name == id))
            .collect();
        assert!(undeclared.is_empty(), "say how these are locked to an edit group (groups.rs, LOCKS or FREE): {undeclared:?}");
        assert!(LOCKS.iter().all(|(id, _)| crate::actions::standard().iter().any(|a| a.id == *id)));
    }
}
