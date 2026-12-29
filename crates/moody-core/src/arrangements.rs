//! Arrangements (O-3, O-8; DESIGN §15): named orders to play the project's sections in.
//! They are kept in the document, so making and changing one is an undo step; which one is
//! chosen to play is the view's (`View::arrangement`), as the playhead is. Applying one
//! rebuilds the timeline in its order with the range operations (`ripple.rs`).

use crate::Error;
use crate::actions::{ActionDef, GLOBAL, edit};
use crate::args::Param;
use crate::ripple::{RangeClip, after_removal, link_clip, splice, take};
use crate::session::{Session, TimeMove, Txn};
use moody_model::{Arrangement, ArrangementId, Entry, KeyChange, MAX_REPEATS, Op, Project, Section, SectionId};
use std::collections::BTreeSet;

/// Times closer than this are the same place.
const NEAR: f64 = 1e-6;

const WHICH: &str = "An arrangement: its name, its id or its place counted from 1; empty is the one the Arrangement window shows";

pub(crate) fn actions() -> Vec<ActionDef> {
    const NEW: &[Param] = &[Param::text("name", "Name; empty numbers it", Some(""))];
    const ONE: &[Param] = &[Param::text("arrangement", WHICH, Some(""))];
    const CHOOSE: &[Param] = &[Param::text(
        "arrangement",
        "An arrangement: its name, its id or its place counted from 1; empty is the timeline as it lies",
        Some(""),
    )];
    const RENAME: &[Param] = &[Param::text("arrangement", WHICH, Some("")), Param::text("name", "The new name", None)];
    const ADD: &[Param] = &[
        Param::text("arrangement", WHICH, Some("")),
        Param::text("section", "A section: its id or its name; empty is the one under the cursor", Some("")),
        Param::num("at", "The place it takes, counted from 1; 0 is after the last", Some(0.0)),
        Param::num("times", "How many times it plays before the next entry", Some(1.0)),
    ];
    const REPEATS: &[Param] = &[
        Param::text("arrangement", WHICH, Some("")),
        Param::num("entry", "An entry's place, counted from 1", None),
        Param::num("times", "How many times it plays before the next entry", None),
    ];
    const ENTRY: &[Param] =
        &[Param::text("arrangement", WHICH, Some("")), Param::num("entry", "An entry's place, counted from 1", None)];
    const MOVE: &[Param] = &[
        Param::text("arrangement", WHICH, Some("")),
        Param::num("entry", "An entry's place, counted from 1", None),
        Param::num("to", "The place it goes to, counted from 1", None),
    ];
    vec![
        edit("arrangement.new", "New arrangement of the sections as they lie", GLOBAL, NEW, has_regions, |t, a| {
            let project = t.project();
            let taken = |name: &str| project.props.arrangements.iter().any(|a| a.name.eq_ignore_ascii_case(name));
            let name = match a.text("name").trim() {
                "" => (1..).map(|n| format!("Arrangement {n}")).find(|name| !taken(name)).expect("a number is free"),
                name => name.to_string(),
            };
            let made = Arrangement::new(name, as_it_lies(project));
            let id = made.id;
            edit_arrangements(t, |list| list.push(made))?;
            t.view.arrangement = Some(id);
            t.view.arrangement_shown = None;
            Ok(())
        }),
        edit("arrangement.duplicate", "Duplicate arrangement", GLOBAL, ONE, has_arrangements, |t, a| {
            let from = arrangement_arg(t, a.text("arrangement"))?;
            let project = t.project();
            let taken = |name: &str| project.props.arrangements.iter().any(|a| a.name.eq_ignore_ascii_case(name));
            let name = (2..).map(|n| format!("{} {n}", from.name)).find(|name| !taken(name)).expect("a number is free");
            let made = Arrangement { entries: from.entries.clone(), ..Arrangement::new(name, Vec::new()) };
            let id = made.id;
            edit_arrangements(t, |list| {
                let after = list.iter().position(|a| a.id == from.id).map_or(list.len(), |n| n + 1);
                list.insert(after, made);
            })?;
            t.view.arrangement = Some(id);
            t.view.arrangement_shown = None;
            Ok(())
        }),
        edit("arrangement.rename", "Rename arrangement", GLOBAL, RENAME, has_arrangements, |t, a| {
            let id = arrangement_arg(t, a.text("arrangement"))?.id;
            let name = a.text("name").trim().to_string();
            edit_arrangements(t, |list| list.iter_mut().filter(|a| a.id == id).for_each(|a| a.name.clone_from(&name)))
        }),
        edit("arrangement.delete", "Delete arrangement", GLOBAL, ONE, has_arrangements, |t, a| {
            let id = arrangement_arg(t, a.text("arrangement"))?.id;
            edit_arrangements(t, |list| list.retain(|a| a.id != id))?;
            if t.view.arrangement == Some(id) {
                t.view.arrangement = None;
            }
            if t.view.arrangement_shown == Some(Some(id)) {
                t.view.arrangement_shown = None;
            }
            Ok(())
        }),
        edit(
            "arrangement.choose",
            "Play an arrangement, or the timeline as it lies",
            GLOBAL,
            CHOOSE,
            has_arrangements,
            |t, a| {
                t.view.arrangement = match a.text("arrangement").trim() {
                    "" => None,
                    text => Some(arrangement_arg(t, text)?.id),
                };
                // What is shown follows what plays again once they are the same.
                if t.view.arrangement_shown == Some(t.view.arrangement) {
                    t.view.arrangement_shown = None;
                }
                Ok(())
            },
        ),
        edit(
            "arrangement.show",
            "Show an arrangement in the Arrangement window, whatever plays",
            GLOBAL,
            CHOOSE,
            has_arrangements,
            |t, a| {
                let shown = match a.text("arrangement").trim() {
                    "" => None,
                    text => Some(arrangement_arg(t, text)?.id),
                };
                t.view.arrangement_shown = (shown != t.view.arrangement).then_some(shown);
                Ok(())
            },
        ),
        edit("arrangement.add_entry", "Add section to arrangement", GLOBAL, ADD, has_arrangements, |t, a| {
            let id = arrangement_arg(t, a.text("arrangement"))?.id;
            let section = Entry { section: section_arg(t, a.text("section"))?.id, times: times(a.num("times"))? };
            let at = place(a.num("at"), true)?;
            edit_arrangements(t, |list| {
                for a in list.iter_mut().filter(|a| a.id == id) {
                    let at = at.map_or(a.entries.len(), |n| n.min(a.entries.len()));
                    a.entries.insert(at, section);
                }
            })
        }),
        edit("arrangement.remove_entry", "Take entry out of arrangement", GLOBAL, ENTRY, has_arrangements, |t, a| {
            let from = arrangement_arg(t, a.text("arrangement"))?;
            let n = entry(&from, a.num("entry"))?;
            edit_arrangements(t, |list| {
                for a in list.iter_mut().filter(|a| a.id == from.id) {
                    a.entries.remove(n);
                }
            })
        }),
        edit("arrangement.set_repeats", "Set how many times an entry plays", GLOBAL, REPEATS, has_arrangements, |t, a| {
            let from = arrangement_arg(t, a.text("arrangement"))?;
            let (n, times) = (entry(&from, a.num("entry"))?, times(a.num("times"))?);
            edit_arrangements(t, |list| list.iter_mut().filter(|a| a.id == from.id).for_each(|a| a.entries[n].times = times))
        }),
        edit("arrangement.move_entry", "Move entry in arrangement", GLOBAL, MOVE, has_arrangements, |t, a| {
            let from = arrangement_arg(t, a.text("arrangement"))?;
            let (n, to) = (entry(&from, a.num("entry"))?, entry(&from, a.num("to"))?);
            edit_arrangements(t, |list| {
                for a in list.iter_mut().filter(|a| a.id == from.id) {
                    let moved = a.entries.remove(n);
                    a.entries.insert(to, moved);
                }
            })
        }),
        edit(
            "arrangement.make_variation",
            "Make an entry of the arrangement different",
            GLOBAL,
            ENTRY,
            has_arrangements,
            |t, a| {
                let which = arrangement_arg(t, a.text("arrangement"))?;
                let n = entry(&which, a.num("entry"))?;
                make_variation(t, &which, n)
            },
        ),
        edit(
            "arrangement.revert_variation",
            "Play the section again in place of its variation",
            GLOBAL,
            ENTRY,
            has_variations,
            |t, a| {
                let which = arrangement_arg(t, a.text("arrangement"))?;
                let n = entry(&which, a.num("entry"))?;
                revert_variation(t, &which, n)
            },
        ),
        edit("arrangement.apply", "Apply arrangement to the timeline", GLOBAL, ONE, has_arrangements, |t, a| {
            let which = arrangement_arg(t, a.text("arrangement"))?;
            apply(t, &which)
        }),
    ]
}

/// The other names of these actions, for the palette.
pub(crate) const ALSO: &[(&str, &str)] = &[
    ("arrangement.new", "song structure, setlist, order of sections, playlist, alternative, version"),
    ("arrangement.duplicate", "copy arrangement, variation, song structure"),
    ("arrangement.rename", "name arrangement, song structure, setlist"),
    ("arrangement.delete", "remove arrangement, song structure, setlist"),
    ("arrangement.choose", "switch arrangement, select arrangement, song structure, setlist, play order, timeline"),
    ("arrangement.show", "look at arrangement, edit arrangement, tab, song structure, setlist"),
    ("arrangement.add_entry", "append section, repeat section, double chorus, song structure, setlist"),
    ("arrangement.remove_entry", "leave out section, skip section, drop section, song structure"),
    ("arrangement.set_repeats", "repeat section, repeat count, times, double chorus, play twice, song structure"),
    ("arrangement.move_entry", "reorder sections, rearrange, song structure, setlist"),
    ("arrangement.make_variation", "vary section, variation, last chorus different, fill, longer ending, alternative ending"),
    ("arrangement.revert_variation", "take variation away, original section, undo variation, same again"),
    ("arrangement.apply", "rebuild timeline, commit arrangement, flatten arrangement, rearrange song, make it so"),
];

fn has_regions(s: &Session) -> bool {
    s.project().props.sections.iter().any(|s| !s.is_marker())
}

fn has_arrangements(s: &Session) -> bool {
    !s.project().props.arrangements.is_empty()
}

fn has_variations(s: &Session) -> bool {
    s.project().props.sections.iter().any(|s| s.varies.is_some())
}

/// The song as it lies, as entries: the regions that are not inside another, by start.
fn as_it_lies(project: &Project) -> Vec<SectionId> {
    let regions: Vec<&Section> = project.props.sections.iter().filter(|s| !s.is_marker() && s.varies.is_none()).collect();
    let inside = |a: &Section, b: &Section| {
        let within = a.start >= b.start - NEAR && a.end() <= b.end() + NEAR;
        let same = (a.start - b.start).abs() <= NEAR && (a.len - b.len).abs() <= NEAR;
        // Of two over the same stretch the later id is the inner one.
        within && (!same || a.id > b.id)
    };
    regions.iter().filter(|a| !regions.iter().any(|b| a.id != b.id && inside(a, b))).map(|s| s.id).collect()
}

/// The arrangement an argument names: by id, by name, or by its place counted from 1;
/// empty is the one the Arrangement window shows (what plays, unless another is shown).
fn arrangement_arg(t: &Txn, text: &str) -> Result<Arrangement, Error> {
    let text = text.trim();
    let list = &t.project().props.arrangements;
    if text.is_empty() {
        let shown = t.view.arrangement_shown.unwrap_or(t.view.arrangement);
        let chosen = list.iter().find(|a| Some(a.id) == shown);
        return chosen.cloned().ok_or_else(|| Error::Refused("no arrangement is chosen".into()));
    }
    let by_id = text.parse::<ArrangementId>().ok().and_then(|id| list.iter().find(|a| a.id == id));
    let by_name = || list.iter().find(|a| a.name.eq_ignore_ascii_case(text));
    let by_place = || text.parse::<usize>().ok().and_then(|n| n.checked_sub(1)).and_then(|n| list.get(n));
    let found = by_id.or_else(by_name).or_else(by_place);
    found.cloned().ok_or_else(|| Error::Refused(format!("there is no arrangement \"{text}\"")))
}

/// The region an argument names: by id or by name (the first of that name); empty is the
/// one under the cursor.
fn section_arg(t: &Txn, text: &str) -> Result<Section, Error> {
    let text = text.trim();
    let sections = &t.project().props.sections;
    let found = if text.is_empty() {
        moody_model::region_at(sections, t.view.cursor)
    } else {
        let by_id = text.parse::<SectionId>().ok().and_then(|id| sections.iter().find(|s| s.id == id));
        by_id.or_else(|| sections.iter().find(|s| !s.is_marker() && s.name.eq_ignore_ascii_case(text)))
    };
    match found {
        Some(s) if s.is_marker() => Err(Error::Refused("a marker has no time to play: an entry is a section".into())),
        Some(s) => Ok(s.clone()),
        None if text.is_empty() => Err(Error::Refused("there is no section under the cursor".into())),
        None => Err(Error::Refused(format!("there is no section \"{text}\""))),
    }
}

/// A place counted from 1 as an index; with `end`, 0 is "after the last" and gives none.
fn place(n: f64, end: bool) -> Result<Option<usize>, Error> {
    match n {
        n if n == 0.0 && end => Ok(None),
        n if n >= 1.0 && n.fract() == 0.0 && n <= 1e9 => Ok(Some(n as usize - 1)),
        _ => Err(Error::Refused("places are counted in whole numbers from 1".into())),
    }
}

/// How many times an entry plays, as an argument gives it.
fn times(n: f64) -> Result<u32, Error> {
    match n >= 1.0 && n.fract() == 0.0 && n <= MAX_REPEATS as f64 {
        true => Ok(n as u32),
        false => Err(Error::Refused(format!("an entry plays from 1 to {MAX_REPEATS} times"))),
    }
}

/// The index of the entry at place `n` of `a`, counted from 1.
fn entry(a: &Arrangement, n: f64) -> Result<usize, Error> {
    let index = place(n, false)?.expect("without `end` a place is an index");
    match index < a.entries.len() {
        true => Ok(index),
        false => Err(Error::Refused(format!("“{}” has {} entries", a.name, a.entries.len()))),
    }
}

fn edit_arrangements(t: &mut Txn, change: impl FnOnce(&mut Vec<Arrangement>)) -> Result<(), Error> {
    let project = t.project();
    let mut props = project.props.clone();
    change(&mut props.arrangements);
    if props != project.props {
        t.apply(Op::SetProject { props })?;
    }
    Ok(())
}

/// Gives entry `n` of `which` a variation of its section (#423): the section's time again
/// after the end of the song, a bar's gap before it, its items linked with those they are
/// copies of. An entry that plays more than once keeps its other times, and the last plays
/// the variation.
fn make_variation(t: &mut Txn, which: &Arrangement, n: usize) -> Result<(), Error> {
    let before = t.project().clone();
    let id = which.entries[n].section;
    let section = before.props.sections.iter().find(|s| s.id == id && !s.is_marker());
    let section = section.ok_or_else(|| Error::Refused("the section of that entry is gone".into()))?;
    if section.varies.is_some() {
        return Err(Error::Refused(format!(
            "that “{}” is a variation already: change it after the end of the song",
            section.name
        )));
    }
    let tempo = &before.props.tempo;
    let last = before.props.sections.iter().map(Section::end).fold(before.end(), f64::max);
    let at = tempo.bar_start_secs((tempo.bar_at_secs(last) - NEAR).ceil() as u32 + 1);

    // The section itself and no other: those inside it would be sections of the song twice.
    let mut clip = take(t, section.start, section.end());
    clip.sections = vec![Section { id: SectionId::new(), start: 0.0, ..section.clone() }];
    let made = clip.sections[0].id;
    let linked = link_clip(t, &mut clip)?;
    splice(t, at, 0.0, Some(&linked))?;

    let mut props = t.project().props.clone();
    props.sections.iter_mut().filter(|s| s.id == made).for_each(|s| s.varies = Some(section.id));
    // The key in force at its start, and the changes in it.
    let keys = &before.props.keys;
    let first = tempo.bar_at_secs(section.start + NEAR).floor() as u32;
    let in_force = moody_model::key_at_bar(keys, first).map(|k| (section.start, k.key));
    let within = keys.iter().map(|k| (tempo.bar_start_secs(k.bar), k.key));
    let within = within.filter(|(at, _)| *at > section.start + NEAR && *at < section.end() - NEAR);
    for (was, key) in in_force.into_iter().chain(within) {
        let bar = props.tempo.bar_at_secs(at + was - section.start).round() as u32;
        if moody_model::key_at_bar(&props.keys, bar).is_none_or(|k| k.key != key) {
            props.keys.retain(|k| k.bar != bar);
            props.keys.push(KeyChange { bar, key });
        }
    }
    for a in props.arrangements.iter_mut().filter(|a| a.id == which.id) {
        match a.entries[n].times {
            1 => a.entries[n].section = made,
            times => {
                a.entries[n].times = times - 1;
                a.entries.insert(n + 1, Entry::once(made));
            }
        }
    }
    t.apply(Op::SetProject { props })?;
    t.view.cursor = at;
    t.view.range = None;
    say_first(t, format!("“{}” has a variation after the end of the song: change it there", section.name));
    Ok(())
}

/// Entry `n` of `which` plays the section again that it has a variation of, and joins an
/// entry of it before it. A variation that nothing plays any more goes with its time.
fn revert_variation(t: &mut Txn, which: &Arrangement, n: usize) -> Result<(), Error> {
    let sections = t.project().props.sections.clone();
    let id = which.entries[n].section;
    let varied = sections.iter().find(|s| s.id == id).and_then(|s| Some((s.clone(), s.varies?)));
    let Some((variation, original)) = varied else {
        return Err(Error::Refused("that entry plays the section itself: it has no variation".into()));
    };
    edit_arrangements(t, |list| {
        for a in list.iter_mut().filter(|a| a.id == which.id) {
            a.entries[n].section = original;
            let times = a.entries[n].times;
            if let Some(before) = n.checked_sub(1).map(|n| &mut a.entries[n])
                && before.section == original
                && before.times + times <= MAX_REPEATS
            {
                before.times += times;
                a.entries.remove(n);
            }
        }
    })?;
    let played = t.project().props.arrangements.iter().any(|a| a.entries.iter().any(|e| e.section == id));
    if played {
        say_first(t, format!("plays “{}” again as the others do; another entry still plays the variation", variation.name));
        return Ok(());
    }
    let inside = t.view.cursor >= variation.start - NEAR && t.view.cursor < variation.end();
    // With the bar before it, when that is the gap it was given.
    let tempo = &t.project().props.tempo;
    let bar = (tempo.bar_at_secs(variation.start) - NEAR).ceil() as u32;
    let gap = tempo.bar_start_secs(bar.saturating_sub(1));
    let free = |from: f64, to: f64| to <= gap + NEAR || from >= variation.start - NEAR;
    let empty = t.project().all_tracks().iter().flat_map(|t| t.items()).all(|i| free(i.start, i.end()))
        && t.project().props.sections.iter().all(|s| free(s.start, s.end().max(s.start + NEAR)));
    let from = if empty { gap } else { variation.start };
    splice(t, from, variation.end() - from, None)?;
    after_removal(t, from, variation.end());
    if let Some(original) = sections.iter().find(|s| s.id == original).filter(|_| inside) {
        t.view.cursor = original.start;
    }
    // Its copy began and ended in points of the tempo: what they left says nothing new.
    let mut props = t.project().props.clone();
    let from = props.tempo.beat_at(from) - NEAR;
    settle_tempo(&mut props.tempo, from)?;
    props.keys = settled_keys(&props.keys, props.tempo.bar_at_secs(props.tempo.secs_at(from.max(0.0))).floor() as u32);
    if props != t.project().props {
        t.apply(Op::SetProject { props })?;
    }
    say_first(t, format!("plays “{}” again as the others do; the variation is gone", variation.name));
    Ok(())
}

/// `said` on the status line, before what the edit had to say.
fn say_first(t: &mut Txn, said: String) {
    t.view.note = Some(match t.view.note.take() {
        Some(note) => format!("{said}; {note}"),
        None => said,
    });
}

/// Takes the tempo points from `beat` on away that repeat the tempo before them.
fn settle_tempo(tempo: &mut moody_model::TempoMap, beat: f64) -> Result<(), Error> {
    let points = tempo.points().to_vec();
    for pair in points.windows(2) {
        if pair[1].beat >= beat && !pair[0].ramp && !pair[1].ramp && pair[0].bpm == pair[1].bpm {
            tempo.remove_point(pair[1].beat).map_err(|e| Error::Refused(e.to_string()))?;
        }
    }
    Ok(())
}

/// `keys` without the changes from `bar` on that change nothing.
fn settled_keys(keys: &[KeyChange], bar: u32) -> Vec<KeyChange> {
    let mut out: Vec<KeyChange> = Vec::with_capacity(keys.len());
    for change in keys {
        if change.bar < bar || out.last().is_none_or(|last| last.key != change.key) {
            out.push(*change);
        }
    }
    out
}

/// Takes the entries of sections that are gone, or have become markers, out of the
/// arrangements: what every action leaves, in its own undo step (DESIGN §15).
pub(crate) fn forget_gone(t: &mut Txn) -> Result<(), Error> {
    // What a gone section had varied is a section like any other.
    let regions: BTreeSet<SectionId> = t.project().props.sections.iter().filter(|s| !s.is_marker()).map(|s| s.id).collect();
    let alone = |s: &Section| s.varies.is_some_and(|of| !regions.contains(&of) || s.is_marker());
    if t.project().props.sections.iter().any(alone) {
        let mut props = t.project().props.clone();
        props.sections.iter_mut().filter(|s| alone(s)).for_each(|s| s.varies = None);
        t.apply(Op::SetProject { props })?;
    }
    let props = &t.project().props;
    if props.arrangements.is_empty() {
        return Ok(());
    }
    if props.arrangements.iter().all(|a| a.entries.iter().all(|e| regions.contains(&e.section))) {
        return Ok(());
    }
    edit_arrangements(t, |list| list.iter_mut().for_each(|a| a.entries.retain(|e| regions.contains(&e.section))))
}

/// Rebuilds the timeline in the order of `which` (O-8): the time of every stretch it plays
/// is copied, the song is emptied, and the stretches are pasted in one after another. What
/// no entry names is left out. Entries that follow each other on the timeline are taken as
/// one stretch, so nothing is cut between them.
fn apply(t: &mut Txn, which: &Arrangement) -> Result<(), Error> {
    let before = t.project().clone();
    let played: Vec<Section> = which.played(&before.props.sections).into_iter().cloned().collect();
    let legs = which.legs(&before.props.sections);
    if legs.is_empty() {
        return Err(Error::Refused(format!("“{}” has no entries: there would be no song left", which.name)));
    }
    let clips: Vec<RangeClip> = legs.iter().map(|leg| take(t, leg.start, leg.end)).collect();

    // What cannot be kept whole, to say so: items across an edge that is cut, and curves
    // that slope across one.
    let edges: Vec<f64> = legs.iter().flat_map(|l| [l.start, l.end]).collect();
    let across = |a: f64, b: f64| edges.iter().any(|e| a < e - NEAR && b > e + NEAR);
    let split = before.all_tracks().iter().flat_map(|t| t.items()).filter(|i| across(i.start, i.end())).count();
    let lanes = before.all_tracks().into_iter().flat_map(|t| &t.automation.lanes).chain(&before.props.master.automation.lanes);
    let curves = lanes.filter(|l| l.points.windows(2).any(|p| p[0].v != p[1].v && across(p[0].t, p[1].t))).count();

    // Empty the song, to the end of a bar past everything in it.
    let tempo = &before.props.tempo;
    let last_point = |l: &moody_model::AutoLane| l.points.last().map_or(0.0, |p| p.t);
    let ends = [
        before.end(),
        before.props.sections.iter().map(Section::end).fold(0.0, f64::max),
        before.all_tracks().into_iter().flat_map(|t| &t.automation.lanes).map(last_point).fold(0.0, f64::max),
        before.props.master.automation.lanes.iter().map(last_point).fold(0.0, f64::max),
        tempo.points().last().map_or(0.0, |p| tempo.secs_at(p.beat)),
        tempo.signatures().last().map_or(0.0, |s| tempo.bar_start_secs(s.bar)),
        before.props.keys.last().map_or(0.0, |k| tempo.bar_start_secs(k.bar)),
    ];
    let end = ends.into_iter().fold(0.0, f64::max);
    let end = tempo.bar_start_secs(tempo.bar_at_secs(end).floor() as u32 + 1);
    // Comments on bars go with their music, said once: emptying the song and pasting it back
    // would put every one at the start.
    let carrying = std::mem::replace(&mut t.carrying, true);
    if !carrying {
        let regions = before.props.sections.iter().filter(|s| !s.is_marker()).cloned().collect();
        t.time.moves.push(TimeMove::Arrange { legs: legs.iter().map(|l| (l.start, l.end)).collect(), regions });
    }
    splice(t, 0.0, end, None)?;

    // The stretches, one after another. A section keeps its id where it first comes back.
    let mut at = 0.0;
    let mut entries: Vec<SectionId> = Vec::with_capacity(played.len());
    let mut keys: Vec<(f64, moody_model::Key)> = Vec::new();
    for (n, (leg, clip)) in legs.iter().zip(&clips).enumerate() {
        let there: BTreeSet<SectionId> = t.project().props.sections.iter().map(|s| s.id).collect();
        splice(t, at, 0.0, Some(clip))?;
        let until = legs.get(n + 1).map_or(played.len(), |next| next.entry);
        for was in &played[leg.entry..until] {
            let start = at + (was.start - leg.start);
            let now = t.project().props.sections.iter().find(|s| {
                let same = (s.start - start).abs() <= NEAR && (s.len - was.len).abs() <= NEAR && s.name == was.name;
                // Its own id where that was free, else one made for it.
                let id = if there.contains(&was.id) { !there.contains(&s.id) } else { s.id == was.id };
                same && id && !s.is_marker()
            });
            entries.extend(now.map(|s| s.id));
        }
        // The key in force where the stretch begins comes with it, and the changes in it.
        let bar_of = |secs: f64| tempo.bar_at_secs(secs + NEAR).floor() as u32;
        if let Some(key) = moody_model::key_at_bar(&before.props.keys, bar_of(leg.start)) {
            keys.push((at, key.key));
        }
        for change in &before.props.keys {
            let was = tempo.bar_start_secs(change.bar);
            if was > leg.start + NEAR && was < leg.end - NEAR {
                keys.push((at + (was - leg.start), change.key));
            }
        }
        at += clip.len;
    }
    t.carrying = carrying;

    // The arrangement is the timeline as it lies now; the keys go on the bars they came to.
    let project = t.project();
    let mut props = project.props.clone();
    let mut changes: Vec<KeyChange> = Vec::new();
    for (secs, key) in keys {
        let bar = props.tempo.bar_at_secs(secs).round() as u32;
        if changes.last().is_none_or(|last| last.key != key) && changes.iter().all(|c| c.bar != bar) {
            changes.push(KeyChange { bar, key });
        }
    }
    props.keys = changes;
    // Every paste ends in a point that takes the tempo up again: most say nothing new.
    settle_tempo(&mut props.tempo, 0.0)?;
    for a in props.arrangements.iter_mut().filter(|a| a.id == which.id) {
        a.entries = entries.iter().copied().map(Entry::once).collect();
    }
    if props != project.props {
        t.apply(Op::SetProject { props })?;
    }

    // The playhead stays on what it was over, where that first plays; else the start.
    let cursor = t.view.cursor;
    let mut starts = legs.iter().scan(0.0, |at, leg| {
        let start = *at;
        *at += leg.end - leg.start;
        Some((leg, start))
    });
    t.view.cursor =
        starts.find(|(leg, _)| cursor >= leg.start - NEAR && cursor < leg.end).map_or(0.0, |(l, s)| s + cursor - l.start);
    t.view.range = None;
    t.view.arrangement = None;
    t.view.arrangement_shown = None;

    let mut said: Vec<String> = t.view.note.take().map(|n| n.split("; ").map(String::from).collect()).unwrap_or_default();
    match split {
        0 => {}
        1 => said.push("1 item lay across the edge of a section and was split there".into()),
        n => said.push(format!("{n} items lay across the edge of a section and were split there")),
    }
    match curves {
        0 => {}
        1 => said.push("1 automation curve was cut at the edge of a section: it keeps its value there, not its shape".into()),
        n => said.push(format!(
            "{n} automation curves were cut at the edges of sections: they keep their values there, not their shapes"
        )),
    }
    if !said.is_empty() {
        t.view.note = Some(said.join("; "));
    }
    Ok(())
}
