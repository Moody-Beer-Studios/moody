//! A built-in's values played by MIDI (design page `#midilearn`): which controller or note
//! plays which value, how far and how. A pedal board's are of its nodes' values (`n3.drive`)
//! and kept in its graph, any other built-in's of its own and kept on its slot. What comes in
//! is played by the window (`moody-ui`'s `mixer/ties.rs`).

use crate::Error;
use crate::actions::{ActionDef, GLOBAL, always, edit};
use crate::args::{Args, Param};
use crate::board;
use crate::mix::{chain_of, find_fx, set_chain};
use crate::session::Txn;
use moody_dsp::fx::{ParamDesc, builtin_at};
use moody_model::board::{Control, Steps, Tie};
use moody_model::{FxKind, FxSlot};

pub(crate) const ALSO: &[(&str, &str)] = &[
    ("fx.tie_midi", "midi learn, midi map, controller, knob, foot switch, pad"),
    ("fx.untie_midi", "midi unlearn, clear midi map"),
];

pub(crate) fn actions() -> Vec<ActionDef> {
    const FX: Param = Param::text("fx", "The built-in's id", None);
    const KEY: Param = Param::text("key", "The value: \"decay\"; of a pedal board a node's (\"n3.drive\", \"n3.on\")", None);
    const TIED: Param = Param::text("key", "A value played by MIDI", None);
    const STEPS: &str = "How a knob without ends sends its steps: \"around 64\", \"around 16\", \"around 0\" or \"sign bit\"; \
        empty for one that sends where it stands";
    const TIE: &[Param] = &[
        FX,
        KEY,
        Param::text("control", "What plays it: \"cc 11\" or \"note 60\"", None),
        Param::num("channel", "The MIDI channel, 1 to 16", Some(1.0)),
        Param::text("port", "The port it comes in on; empty is any", Some("")),
        Param::text("with", "The high end of a bar with two that moves with it (\"high_cut\"); empty is none", Some("")),
        Param::flag("held", "A note holds a switch on only while it is down", Some(false)),
        Param::flag("catch", "The value waits until the controller has passed it", Some(true)),
        Param::text("steps", STEPS, Some("")),
    ];
    const TURNS: &[Param] = &[FX, TIED, Param::text("steps", STEPS, None)];
    const RANGE: &[Param] = &[
        FX,
        TIED,
        Param::num("low", "Where a controller at 0 puts it, percent of its range", None),
        Param::num("high", "Where a controller at 127 puts it, percent of its range", None),
    ];
    const PLAY: &[Param] = &[
        FX,
        TIED,
        Param::flag("catch", "The value waits until the controller has passed it, instead of jumping to it", Some(true)),
        Param::flag("held", "A note holds a switch on only while it is down, instead of turning it over", Some(false)),
    ];
    vec![
        edit("fx.tie_midi", "Play an fx's value by MIDI", GLOBAL, TIE, always, |t, a| {
            let key = a.text("key").trim().to_string();
            let control = Control::parse(a.text("control"))
                .ok_or_else(|| Error::Refused(format!("not a controller or a note: \"{}\"", a.text("control"))))?;
            let channel = a.num("channel").round();
            if !(1.0..=16.0).contains(&channel) {
                return Err(Error::Refused("a MIDI channel is 1 to 16".into()));
            }
            let with = Some(a.text("with").trim().to_string()).filter(|w| !w.is_empty() && *w != key);
            let port = a.text("port").trim().to_string();
            let (held, catch, steps) = (a.flag("held"), a.flag("catch"), steps_of(a)?);
            with_ties(t, a, |slot, ties| {
                desc_of(slot, &key)?;
                with.as_deref().map(|w| desc_of(slot, w)).transpose()?;
                // One tie for a value; a control may play several.
                ties.retain(|t| !t.plays(&key) && !with.as_ref().is_some_and(|w| t.plays(w)));
                ties.push(Tie { key, with, port, channel: channel as u8, control, low: 0.0, high: 1.0, catch, held, steps });
                Ok(())
            })
        }),
        edit("fx.untie_midi", "Stop playing an fx's value by MIDI", GLOBAL, &[FX, TIED], always, |t, a| {
            let key = a.text("key").trim().to_string();
            with_ties(t, a, |_, ties| {
                let before = ties.len();
                ties.retain(|t| !t.plays(&key));
                match ties.len() < before {
                    true => Ok(()),
                    false => Err(not_tied(&key)),
                }
            })
        }),
        edit("fx.set_midi_range", "Set how far MIDI moves an fx's value", GLOBAL, RANGE, always, |t, a| {
            let (low, high) = ((a.num("low") / 100.0).clamp(0.0, 1.0), (a.num("high") / 100.0).clamp(0.0, 1.0));
            with_tie(t, a, |tie| (tie.low, tie.high) = (low, high))
        }),
        edit("fx.set_midi_play", "Set how MIDI plays an fx's value", GLOBAL, PLAY, always, |t, a| {
            let (catch, held) = (a.flag("catch"), a.flag("held"));
            with_tie(t, a, |tie| (tie.catch, tie.held) = (catch, held))
        }),
        edit("fx.set_midi_steps", "Set whether the knob of an fx's value turns without end", GLOBAL, TURNS, always, |t, a| {
            let steps = steps_of(a)?;
            with_tie(t, a, |tie| tie.steps = steps)
        }),
    ]
}

fn steps_of(a: &Args) -> Result<Option<Steps>, Error> {
    match a.text("steps").trim() {
        "" => Ok(None),
        text => Steps::parse(text).map(Some).ok_or_else(|| Error::Refused(format!("not a way to send steps: \"{text}\""))),
    }
}

fn not_tied(key: &str) -> Error {
    Error::Refused(format!("{key} is not played by MIDI"))
}

/// Changes what MIDI plays of the fx named, wherever it is kept.
fn with_ties(t: &mut Txn, a: &Args, change: impl FnOnce(&FxSlot, &mut Vec<Tie>) -> Result<(), Error>) -> Result<(), Error> {
    let (chain, at) = find_fx(t, a.text("fx"))?;
    let mut fx = chain_of(t, chain);
    let slot = &mut fx[at];
    if matches!(slot.kind, FxKind::Plugin { .. }) {
        return Err(Error::Refused("a plug-in's values are played by MIDI in the plug-in".into()));
    }
    let mut ties = slot.ties().to_vec();
    change(slot, &mut ties)?;
    if board::is_board(slot) {
        let mut board = slot.board().into_owned();
        board.ties = ties;
        slot.board = Some(Box::new(board));
    } else {
        slot.ties = ties;
    }
    set_chain(t, chain, fx)
}

fn with_tie(t: &mut Txn, a: &Args, change: impl FnOnce(&mut Tie)) -> Result<(), Error> {
    let key = a.text("key").trim().to_string();
    with_ties(t, a, |_, ties| {
        change(ties.iter_mut().find(|t| t.plays(&key)).ok_or_else(|| not_tied(&key))?);
        Ok(())
    })
}

/// What `key` of a built-in's slot is, and what it is called.
pub fn desc_of(slot: &FxSlot, key: &str) -> Result<(&'static ParamDesc, String), Error> {
    if board::is_board(slot) {
        return board::desc_of(&slot.board(), key);
    }
    let FxKind::Builtin { name, version, .. } = &slot.kind else {
        return Err(Error::Refused("a plug-in's values are played by MIDI in the plug-in".into()));
    };
    let known = builtin_at(name, *version).ok_or_else(|| crate::versions::unknown(name, *version))?;
    let desc = known.param(key).ok_or_else(|| Error::Refused(format!("{} has no value \"{key}\"", known.title)))?;
    let title = match desc.group {
        "" => desc.title.to_string(),
        group => format!("{group} {}", desc.title),
    };
    Ok((desc, title))
}

/// What `key` of a built-in's slot is set to.
pub fn value(slot: &FxSlot, key: &str) -> Option<(&'static ParamDesc, f64)> {
    if board::is_board(slot) {
        return board::value(slot, key);
    }
    let (desc, _) = desc_of(slot, key).ok()?;
    let FxKind::Builtin { params, .. } = &slot.kind else { return None };
    Some((desc, params.get(key).copied().unwrap_or(desc.default)))
}
