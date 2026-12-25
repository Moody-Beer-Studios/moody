//! The tools the assistant may call, here and through `moody mcp`: `describe` the song,
//! `analyse` an item or a stretch of a track, list the `actions` it can propose, and
//! `propose` one. They read the session and change nothing: a proposal is applied only when
//! somebody applies it.

use crate::describe;
use crate::wire::{Call, Tool};
use moody_core::{Kind, Lit, Param, Run, Session};
use moody_model::{ItemId, Proposal, Target, TrackId};
use serde_json::{Value, json};

/// The most actions `actions` lists with their arguments.
const LISTED: usize = 30;
/// The titles of a group's first actions that `actions` shows to say what the group is.
const EXAMPLES: usize = 2;

fn tool(name: &str, doc: &str, schema: Value) -> Tool {
    Tool { name: name.into(), doc: doc.into(), schema }
}

/// The tools of the assistant named in a comment, and of `moody mcp`.
pub fn tools() -> Vec<Tool> {
    let mut tools = reading("The actions Moody can apply, which a proposal names", "the conversation is on");
    tools.push(tool(
        "propose",
        "Proposes one change for the people in the conversation to audition and apply: an action by its id with its \
         arguments, run with the items named selected (by default the items the conversation is on). Nothing changes \
         until somebody applies it. Propose at most one, and say in your answer what it does.",
        json!({ "type": "object", "properties": {
            "action": { "type": "string", "description": "An action's id, from `actions`" },
            "args": { "type": "object", "description": "Its arguments, by name" },
            "items": { "type": "array", "items": { "type": "string" }, "description": "The ids of the items it acts on" },
            "says": { "type": "string", "description": "What it does, in a short line: \"Raise bar 2 by 4 dB\"" }
        }, "required": ["action", "says"] }),
    ));
    tools
}

/// The tools of the one spoken to in the window (`#agent`): `run` in place of `propose`.
pub fn agent_tools() -> Vec<Tool> {
    let mut tools = reading("What Moody can do, which `run` names", "\"this\" is");
    tools.push(tool(
        "run",
        "Does one thing at once: an action by its id with its arguments. An action on items or tracks works on those \
         named here, else on what is selected. Everything run for one sentence is one undo step. Where the list says the \
         person is asked first, it runs only when they say yes.",
        json!({ "type": "object", "properties": {
            "action": { "type": "string", "description": "An action's id, from `actions`" },
            "args": { "type": "object", "description": "Its arguments, by name" },
            "items": { "type": "array", "items": { "type": "string" }, "description": "The ids or names of the items it acts on" },
            "tracks": { "type": "array", "items": { "type": "string" }, "description": "The names or ids of the tracks it acts on" },
            "says": { "type": "string", "description": "What was done, in a short line: \"Bass to -8 dB\"" }
        }, "required": ["action", "says"] }),
    ));
    tools.push(tool(
        "job",
        "Starts a job: another agent works on a copy of the song while they play on, and what it made is heard before it is \
         kept. For work that needs judgement or many edits. Several run side by side: give them places that do not \
         overlap. It knows only what you tell it here.",
        json!({ "type": "object", "properties": {
            "name": { "type": "string", "description": "What it is, in a few words: \"Tighten the drums\"" },
            "task": { "type": "string", "description": "What to do, whole: on which tracks and bars, what to leave alone, \
                how many ideas are wanted" },
            "track": { "type": "string", "description": "The track it is mostly about, by its name or id" },
            "from_bar": { "type": "integer", "description": "The first bar it is about, counted from 1" },
            "to_bar": { "type": "integer", "description": "The last bar it is about" }
        }, "required": ["name", "task"] }),
    ));
    tools.push(tool(
        "tell_job",
        "Tells a job something more: a job at work takes it along, one that waits to be heard goes on from what it made. \
         For \"a bit softer\" about its result, and the like.",
        json!({ "type": "object", "properties": {
            "job": { "type": "integer", "description": "The job's number" },
            "text": { "type": "string", "description": "What to do about it" }
        }, "required": ["job", "text"] }),
    ));
    tools
}

/// The tools of a job, which works on a copy of the song.
pub fn job_tools() -> Vec<Tool> {
    let mut tools = reading("What Moody can do, which `run` names", "the job is about");
    tools.push(tool(
        "run",
        "Does one thing on your copy of the song: an action by its id with its arguments. An action on items or tracks \
         works on those named here, else on those of the run before.",
        json!({ "type": "object", "properties": {
            "action": { "type": "string", "description": "An action's id, from `actions`" },
            "args": { "type": "object", "description": "Its arguments, by name" },
            "items": { "type": "array", "items": { "type": "string" }, "description": "The ids or names of the items it acts on" },
            "tracks": { "type": "array", "items": { "type": "string" }, "description": "The names or ids of the tracks it acts on" },
            "says": { "type": "string", "description": "What it does, in a short line" }
        }, "required": ["action", "says"] }),
    ));
    tools.push(tool(
        "version",
        "Puts what you made so far aside as one version to choose from, and gives you the song as it was for the next. Only \
         when several ideas are asked for: call it after each.",
        json!({ "type": "object", "properties": {
            "name": { "type": "string", "description": "This version in a few words: \"Toms, going down\"" }
        }, "required": ["name"] }),
    ));
    tools
}

/// The tools that only read: `listing` says what `actions` lists, `rest` what `analyse` takes
/// with nothing named.
fn reading(listing: &str, rest: &str) -> Vec<Tool> {
    vec![
        tool(
            "describe",
            "The song as a whole: its length, tempo, signature, key, sections and tracks.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool(
            "analyse",
            &format!(
                "An analysis as text: of an item (by its id or name), or of what plays on a track (by name) from one bar to \
                 another; with nothing named, of what {rest}. Loudness by bar, hits against the sixteenth grid, sung notes \
                 with their cents, MIDI notes."
            ),
            json!({ "type": "object", "properties": {
                "item": { "type": "string", "description": "An item's id or name" },
                "track": { "type": "string", "description": "A track's name" },
                "from_bar": { "type": "integer", "description": "The first bar, counted from 1" },
                "to_bar": { "type": "integer", "description": "The last bar, counted from 1" }
            } }),
        ),
        tool(
            "actions",
            &format!(
                "{listing}: each with its id, title and arguments. Give words to find (\"gain\", \"quantize\", \
                 \"tempo\"), or a group to list its actions; with neither, the groups."
            ),
            json!({ "type": "object", "properties": {
                "find": { "type": "string", "description": "Words in the actions' ids or titles" },
                "group": { "type": "string", "description": "A group, from `actions` with neither: \"item\", \"track\"" }
            } }),
        ),
    ]
}

/// What a call came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Ran {
    /// Words to send back.
    Said(String),
    /// It could not be done: why, sent back as a failure.
    Failed(String),
    /// A proposal, kept for the answer; the words go back.
    Proposed(Proposal, String),
}

impl Ran {
    /// What goes back to the model, and whether it failed.
    pub fn result(&self) -> (String, bool) {
        match self {
            Ran::Said(text) | Ran::Proposed(_, text) => (text.clone(), false),
            Ran::Failed(why) => (why.clone(), true),
        }
    }
}

/// What the assistant's line says while the call runs: "is analysing Gtr 1…".
pub fn doing(session: &Session, call: &Call) -> String {
    let text = |key: &str| call.input[key].as_str().unwrap_or_default().to_string();
    match call.name.as_str() {
        "describe" => "is reading the song…".into(),
        "analyse" if !text("item").is_empty() => {
            let name = find_item(session, &text("item"))
                .and_then(|id| session.project().item(id))
                .map(|found| found.item.name.clone().unwrap_or_else(|| found.track.props.name.clone()));
            format!("is analysing {}…", name.unwrap_or_else(|| text("item")))
        }
        "analyse" if !text("track").is_empty() => format!("is analysing {}…", text("track")),
        "analyse" => "is analysing…".into(),
        "actions" => "is looking for what it can do…".into(),
        "propose" => "is writing a proposal…".into(),
        "run" => match text("says") {
            says if says.is_empty() => "is at work…".into(),
            says => format!("{says}…"),
        },
        "job" | "tell_job" => "is handing out the work…".into(),
        "version" => "is making the next one…".into(),
        _ => "is thinking…".into(),
    }
}

/// Runs a call against the session, about the conversation on `on`.
pub fn run(session: &Session, on: &Target, call: &Call) -> Ran {
    let input = &call.input;
    let text = |key: &str| input[key].as_str().unwrap_or_default().trim().to_string();
    match call.name.as_str() {
        "describe" => Ran::Said(describe::song(session)),
        "analyse" => analyse(session, on, &text("item"), &text("track"), bar(&input["from_bar"]), bar(&input["to_bar"])),
        "actions" => Ran::Said(listed(&proposals(session), &text("find"), &text("group"))),
        "propose" => propose(session, on, input),
        other => Ran::Failed(format!("there is no tool \"{other}\"")),
    }
}

fn bar(value: &Value) -> Option<u32> {
    value.as_u64().or_else(|| value.as_f64().map(|n| n as u64)).map(|n| n.max(1) as u32)
}

/// An item by its id, or by its name or its track's.
pub fn find_item(session: &Session, named: &str) -> Option<ItemId> {
    let project = session.project();
    if let Some(id) = named.parse::<ItemId>().ok().filter(|id| project.item(*id).is_some()) {
        return Some(id);
    }
    let named = named.to_lowercase();
    project.all_tracks().into_iter().find_map(|track| {
        track.lanes.iter().flat_map(|l| l.items.iter()).find_map(|item| {
            let name = item.name.clone().unwrap_or_default().to_lowercase();
            (name == named || (name.is_empty() && track.props.name.to_lowercase() == named)).then_some(item.id)
        })
    })
}

/// A track by its id, or by its name where one track has it: else why not.
pub fn find_track(session: &Session, named: &str) -> Result<TrackId, String> {
    let project = session.project();
    if let Some(id) = named.parse::<TrackId>().ok().filter(|id| project.track(*id).is_some()) {
        return Ok(id);
    }
    let named = named.trim();
    let found: Vec<TrackId> = project
        .all_tracks()
        .into_iter()
        .filter(|t| t.props.name.trim().to_lowercase() == named.to_lowercase())
        .map(|t| t.id)
        .collect();
    match found.as_slice() {
        [one] => Ok(*one),
        [] => Err(format!("there is no track \"{named}\"")),
        several => {
            let ids: Vec<String> = several.iter().map(TrackId::to_string).collect();
            Err(format!("{} tracks are called \"{named}\": name one by its id: {}", several.len(), ids.join(", ")))
        }
    }
}

fn analyse(session: &Session, on: &Target, item: &str, track: &str, from: Option<u32>, to: Option<u32>) -> Ran {
    let project = session.project();
    let tempo = &project.props.tempo;
    if !item.is_empty() {
        return match find_item(session, item).and_then(|id| project.item(id)) {
            Some(found) => Ran::Said(describe::item(session, found.track, found.item)),
            None => Ran::Failed(format!("there is no item \"{item}\"")),
        };
    }
    if !track.is_empty() {
        let Some(t) = project.all_tracks().into_iter().find(|t| t.props.name.eq_ignore_ascii_case(track)) else {
            return Ran::Failed(format!("there is no track \"{track}\""));
        };
        let start = from.map_or(0.0, |b| tempo.bar_start_secs(b - 1));
        let end = to.map_or(project.end(), |b| tempo.bar_start_secs(b));
        let mut out = format!("Track \"{}\":\n", t.props.name);
        for i in t.lanes.iter().flat_map(|l| l.items.iter()).filter(|i| !i.mute && i.end() > start && i.start < end) {
            out.push('\n');
            out.push_str(&describe::item(session, t, i));
        }
        return Ran::Said(out);
    }
    if let (Some(a), Some(b)) = (from, to) {
        return Ran::Said(describe::stretch(session, tempo.bar_start_secs(a - 1), tempo.bar_start_secs(b)));
    }
    Ran::Said(describe::on(session, on))
}

/// Runs a job's call on its copy of the song. `fit` fills in what the window's settings say
/// of an action's arguments.
pub fn run_on(copy: &mut Session, on: &Target, call: &Call, fit: impl FnOnce(&str, Value) -> Value) -> Ran {
    if call.name != "run" {
        return match call.name.as_str() {
            "propose" => Ran::Failed("there is no tool \"propose\"".into()),
            _ => run(copy, on, call),
        };
    }
    let action = call.input["action"].as_str().unwrap_or_default().trim();
    let Some(def) = proposable(copy).find(|a| a.id == action).copied() else {
        return Ran::Failed(format!("\"{action}\" is not something a job can do: call actions to find one"));
    };
    let args = match &call.input["args"] {
        Value::Null => json!({}),
        args => args.clone(),
    };
    let named = |key: &str| call.input[key].as_array().into_iter().flatten().filter_map(Value::as_str);
    let mut items = std::collections::BTreeSet::new();
    for name in named("items") {
        match find_item(copy, name) {
            Some(id) => _ = items.insert(id),
            None => return Ran::Failed(format!("there is no item \"{name}\"")),
        }
    }
    let tracks = match named("tracks").map(|t| find_track(copy, t)).collect::<Result<_, _>>() {
        Ok(tracks) => tracks,
        Err(why) => return Ran::Failed(why),
    };
    if !items.is_empty() || !std::collections::BTreeSet::is_empty(&tracks) {
        copy.view_mut().selection = moody_core::Selection { items, tracks, ..Default::default() };
    }
    let before = copy.newest_step();
    if let Err(why) = copy.run(def.id, fit(def.id, args)) {
        return Ran::Failed(why.to_string());
    }
    if copy.newest_step() == before {
        return Ran::Said("Done, but it changed nothing.".into());
    }
    let left: Vec<String> = copy.view().selection.items.iter().map(ItemId::to_string).collect();
    Ran::Said(match left.is_empty() || left.len() > LEFT {
        true => "Done.".into(),
        false => format!("Done. Selected now, for the next run: the items {}.", left.join(", ")),
    })
}

/// How many selected items `run_on` names.
const LEFT: usize = 40;

/// The actions a proposal can name: those that change the song as one undo step, and not
/// the comments themselves.
fn proposable(session: &Session) -> impl Iterator<Item = &moody_core::ActionDef> {
    session.actions().iter().filter(|a| matches!(a.run, Run::Edit(_)) && !a.id.starts_with("comment."))
}

/// Something `actions` lists: an action of the session's, or a command of the window's.
#[derive(Clone, Copy, Debug)]
pub struct Ability {
    pub id: &'static str,
    pub title: &'static str,
    /// Other words to find it under.
    pub also: &'static str,
    pub params: &'static [Param],
    /// The person is asked before it runs: undo does not bring back what it does.
    pub asks: bool,
}

fn proposals(session: &Session) -> Vec<Ability> {
    proposable(session).map(|a| Ability { id: a.id, title: a.title, also: a.also, params: a.params, asks: false }).collect()
}

/// An action's group: what its id has before the dot.
fn group(id: &str) -> &str {
    id.split_once('.').map_or(id, |(group, _)| group)
}

/// With nothing asked, the groups only, so that an assistant outside does not pay for 250
/// titles before it knows what it looks for.
pub fn listed(abilities: &[Ability], find: &str, group_named: &str) -> String {
    let words: Vec<String> = find.split_whitespace().map(str::to_lowercase).collect();
    let group_named = group_named.trim_end_matches('.').to_lowercase();
    if words.is_empty() && group_named.is_empty() {
        let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
        for a in abilities {
            match groups.iter_mut().find(|(g, _)| *g == group(a.id)) {
                Some((_, titles)) => titles.push(a.title),
                None => groups.push((group(a.id), vec![a.title])),
            }
        }
        let count: usize = groups.iter().map(|(_, titles)| titles.len()).sum();
        let mut out = format!(
            "{count} actions in {} groups. Give a group to list its actions, or words to find actions with their \
             arguments:\n",
            groups.len()
        );
        for (g, titles) in &groups {
            let more = if titles.len() > EXAMPLES { ", …" } else { "" };
            out.push_str(&format!("- {g} ({}): {}{more}\n", titles.len(), titles[..titles.len().min(EXAMPLES)].join(", ")));
        }
        return out;
    }
    let found: Vec<_> = abilities
        .iter()
        .filter(|a| group_named.is_empty() || group(a.id) == group_named)
        .filter(|a| {
            let hay = format!("{} {} {}", a.id, a.title, a.also).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect();
    if found.is_empty() {
        return match words.is_empty() {
            true => format!("There is no group \"{group_named}\". Ask with neither words nor a group for the groups."),
            false => format!("No action matches \"{find}\". Try fewer or other words, or a group."),
        };
    }
    if found.len() > LISTED {
        let mut out = format!("{} actions (ask with words to see their arguments):\n", found.len());
        for a in found {
            out.push_str(&format!("- {} \"{}\"\n", a.id, a.title));
        }
        return out;
    }
    let mut out = String::new();
    for a in found {
        out.push_str(&format!("- {} \"{}\"{}", a.id, a.title, if a.asks { " (the person is asked first)" } else { "" }));
        if a.params.is_empty() {
            out.push_str(", no arguments; it acts on the selected items or what is under the cursor\n");
            continue;
        }
        out.push_str(", arguments:\n");
        for p in a.params {
            let kind = match p.kind {
                Kind::Number => "number",
                Kind::Text => "text",
                Kind::Bool => "true or false",
            };
            let default = match p.default {
                Some(Lit::Num(n)) => format!(", default {n}"),
                Some(Lit::Text(t)) => format!(", default \"{t}\""),
                Some(Lit::Bool(b)) => format!(", default {b}"),
                None => ", required".into(),
            };
            out.push_str(&format!("    {} ({kind}{default}): {}\n", p.name, p.doc));
        }
    }
    out
}

fn propose(session: &Session, on: &Target, input: &Value) -> Ran {
    let action = input["action"].as_str().unwrap_or_default().trim();
    let Some(def) = proposable(session).find(|a| a.id == action) else {
        return Ran::Failed(format!("\"{action}\" is not an action a proposal can name: call actions to find one"));
    };
    let args = match &input["args"] {
        Value::Null => json!({}),
        args => args.clone(),
    };
    if let Err(why) = moody_core::Args::parse(def.params, &args) {
        return Ran::Failed(format!("{}: {why}", def.id));
    }
    let named: Vec<String> = input["items"]
        .as_array()
        .map(|ids| ids.iter().filter_map(|v| v.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let items = match named.is_empty() {
        true => match on {
            Target::Items { items } => items.clone(),
            _ => Vec::new(),
        },
        false => {
            let mut items = Vec::new();
            for name in &named {
                match find_item(session, name) {
                    Some(id) => items.push(id),
                    None => return Ran::Failed(format!("there is no item \"{name}\"")),
                }
            }
            items
        }
    };
    let says = input["says"].as_str().unwrap_or(def.title).trim().to_string();
    let proposal = Proposal { action: def.id.to_string(), args, items, says: says.clone() };
    Ran::Proposed(
        proposal,
        format!(
            "Proposed: {says}. It is shown under your answer with Audition and Apply. Now answer in words: what it \
             does, and what was asked that it leaves out, to do next."
        ),
    )
}
