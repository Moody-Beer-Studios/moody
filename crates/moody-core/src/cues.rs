//! Actions on the headphone mixes (`moody_model::Cue`): what each musician hears on outputs of
//! their own. A mix is the main mix but for the levels given to it here, so nothing in this
//! file changes a track. A mix is named by its id, or by its name as typed.

use crate::Error;
use crate::actions::{ActionDef, GLOBAL, always, edit};
use crate::args::{Args, Param};
use crate::mix::{output_arg, track_arg};
use crate::session::{Session, Txn};
use moody_model::{Cue, CueId, Op, Output, Parent, Project, Track, TrackId};

pub(crate) fn actions() -> Vec<ActionDef> {
    const MIX: Param = Param::text("mix", "A headphone mix's id or name", None);
    const TRACK: Param = Param::text("track", "A track's id", None);
    const DB: Param = Param::num("db", "Level in decibels", None);
    const ADD: &[Param] = &[
        Param::text("name", "Whose it is, such as \"Drummer\"; empty is \"Mix\" and a number", Some("")),
        Param::text("to", "Device outputs, counted from 1, as \"3-4\"; empty is the next free pair", Some("")),
    ];
    const ONE: &[Param] = &[MIX];
    const RENAME: &[Param] = &[MIX, Param::text("name", "What it is called", None)];
    const OUTPUT: &[Param] = &[MIX, Param::text("to", "Device outputs, counted from 1: a pair as \"3-4\", one as \"3\"", None)];
    const GAIN: &[Param] = &[MIX, DB];
    const OF_TRACK: &[Param] = &[MIX, TRACK];
    const LEVEL: &[Param] = &[MIX, TRACK, DB];
    const RESET: &[Param] = &[MIX, Param::text("track", "A track's id; empty is every track", Some(""))];
    vec![
        edit("cue.add", "Add a headphone mix", GLOBAL, ADD, always, add),
        edit("cue.rename", "Rename headphone mix", GLOBAL, RENAME, any, |t, a| {
            let name = a.text("name").trim().to_string();
            change(t, a, |cue| cue.name = name)
        }),
        edit("cue.duplicate", "Duplicate headphone mix", GLOBAL, ONE, any, duplicate),
        edit("cue.remove", "Remove headphone mix", GLOBAL, ONE, any, |t, a| {
            let id = cue_arg(t, a.text("mix"))?;
            set(t, |cues| cues.retain(|cue| cue.id != id))
        }),
        edit("cue.set_output", "Set the outputs of a headphone mix", GLOBAL, OUTPUT, any, |t, a| {
            let Some(output) = output_arg(a.text("to"))? else {
                return Err(Error::Refused("a headphone mix has outputs of its own, such as \"3-4\"".into()));
            };
            change(t, a, |cue| cue.output = output)
        }),
        edit("cue.set_gain", "Set the volume of a headphone mix", GLOBAL, GAIN, any, |t, a| {
            let db = a.num("db");
            change(t, a, |cue| cue.gain_db = db)
        }),
        edit("cue.toggle_mute", "Mute or unmute headphone mix", GLOBAL, ONE, any, |t, a| {
            change(t, a, |cue| cue.mute = !cue.mute)
        }),
        edit("cue.set_level", "Set a track's level in a headphone mix", GLOBAL, LEVEL, any, |t, a| {
            let (track, db) = (track_arg(t, a.text("track"))?, a.num("db"));
            change(t, a, |cue| cue.set_level(track, |level| (level.gain_db, level.off) = (Some(db), false)))
        }),
        edit("cue.toggle_track", "Leave a track out of a headphone mix or bring it back", GLOBAL, OF_TRACK, any, |t, a| {
            let track = track_arg(t, a.text("track"))?;
            // In a folder it is heard through the folder: only what was added of it can go.
            let inside = matches!(t.project().slot_of(track).map(|slot| slot.parent), Some(Parent::Track(_)));
            change(t, a, |cue| {
                cue.set_level(track, |level| match inside {
                    true => (level.gain_db, level.off) = (None, false),
                    false => level.off = !level.off,
                })
            })
        }),
        edit("cue.reset", "Set a headphone mix's levels as in the main mix", GLOBAL, RESET, any, |t, a| match a.text("track") {
            "" => change(t, a, |cue| cue.levels.clear()),
            text => {
                let track = track_arg(t, text)?;
                change(t, a, |cue| cue.set_level(track, |level| (level.gain_db, level.off) = (None, false)))
            }
        }),
    ]
}

pub(crate) const ALSO: &[(&str, &str)] = &[
    ("cue.add", "cue mix, monitor mix, in-ear, in ear, iem, musician, phones, foldback, new mix"),
    ("cue.rename", "cue mix, in-ear, phones, name, whose"),
    ("cue.duplicate", "cue mix, in-ear, phones, copy mix"),
    ("cue.remove", "cue mix, in-ear, phones, delete mix"),
    ("cue.set_output", "cue mix, in-ear, phones, route, hardware output, destination"),
    ("cue.set_gain", "cue mix, in-ear, phones, louder, quieter, level"),
    ("cue.toggle_mute", "cue mix, in-ear, phones, silence"),
    ("cue.set_level", "cue mix, in-ear, phones, more me, louder, quieter, volume"),
    ("cue.toggle_track", "cue mix, in-ear, phones, remove track, without"),
    ("cue.reset", "cue mix, in-ear, phones, follow main mix, start again"),
];

fn any(s: &Session) -> bool {
    !s.project().props.cues.is_empty()
}

fn cue_arg(t: &Txn, text: &str) -> Result<CueId, Error> {
    let (cues, text) = (&t.project().props.cues, text.trim());
    let named = |cue: &&Cue| cue.name.eq_ignore_ascii_case(text);
    let id = text.parse().ok().filter(|id| cues.iter().any(|cue| cue.id == *id));
    let id = id.or_else(|| cues.iter().find(named).map(|cue| cue.id));
    id.ok_or_else(|| Error::Refused(format!("there is no headphone mix \"{text}\"")))
}

fn set(t: &mut Txn, change: impl FnOnce(&mut Vec<Cue>)) -> Result<(), Error> {
    let mut props = t.project().props.clone();
    change(&mut props.cues);
    if props == t.project().props {
        return Ok(());
    }
    t.apply(Op::SetProject { props })
}

/// Changes the mix the action was given.
fn change(t: &mut Txn, a: &Args, change: impl FnOnce(&mut Cue)) -> Result<(), Error> {
    let id = cue_arg(t, a.text("mix"))?;
    set(t, |cues| {
        if let Some(cue) = cues.iter_mut().find(|cue| cue.id == id) {
            change(cue)
        }
    })
}

/// The first pair that nothing plays to: not the main mix, a track or another mix. The
/// device may not have it; the mix is then silent and says so.
pub fn free_outputs(project: &Project) -> Output {
    let main = project.props.master.output.unwrap_or(Output::MAIN);
    let tracks = project.all_tracks().into_iter().filter_map(|track| track.props.output);
    let used: Vec<Output> = std::iter::once(main).chain(tracks).chain(project.props.cues.iter().map(|cue| cue.output)).collect();
    let meets = |a: &Output, b: &Output| a.first < b.first + b.count && b.first < a.first + a.count;
    let mut pairs = (3..1024).step_by(2).map(Output::pair);
    pairs.find(|pair| !used.iter().any(|output| meets(output, pair))).unwrap_or(Output::pair(3))
}

fn add(t: &mut Txn, a: &Args) -> Result<(), Error> {
    let output = output_arg(a.text("to"))?.unwrap_or_else(|| free_outputs(t.project()));
    let name = match a.text("name").trim() {
        "" => {
            let cues = &t.project().props.cues;
            let free = |name: &String| !cues.iter().any(|cue| cue.name == *name);
            (cues.len() + 1..).map(|n| format!("Mix {n}")).find(free).unwrap_or_default()
        }
        name => name.to_string(),
    };
    set(t, |cues| cues.push(Cue::new(name, output)))
}

/// A copy after the mix, on outputs of its own: a second musician who wants nearly the same.
fn duplicate(t: &mut Txn, a: &Args) -> Result<(), Error> {
    let id = cue_arg(t, a.text("mix"))?;
    let output = free_outputs(t.project());
    set(t, |cues| {
        let Some(at) = cues.iter().position(|cue| cue.id == id) else { return };
        let name = (2..).map(|n| format!("{} {n}", cues[at].name)).find(|name| !cues.iter().any(|cue| cue.name == *name));
        let copy = Cue { id: CueId::new(), name: name.unwrap_or_default(), output, ..cues[at].clone() };
        cues.insert(at + 1, copy);
    })
}

/// Gives copies of tracks the levels their originals have in every mix. `copies` holds each
/// original's id with its copy's.
pub(crate) fn copy_levels(t: &mut Txn, copies: &[(TrackId, TrackId)]) -> Result<(), Error> {
    set(t, |cues| {
        for cue in cues {
            for (from, to) in copies {
                if let Some(level) = cue.level(*from).cloned() {
                    cue.set_level(*to, |copy| (copy.gain_db, copy.off) = (level.gain_db, level.off));
                }
            }
        }
    })
}

/// The ids of `from` and all inside it, each with that of its place in `to`, a copy of it.
pub(crate) fn paired(from: &Track, to: &Track, into: &mut Vec<(TrackId, TrackId)>) {
    into.push((from.id, to.id));
    from.children.iter().zip(&to.children).for_each(|(from, to)| paired(from, to, into));
}
