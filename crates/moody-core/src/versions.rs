//! Choosing the version of a built-in and of an item's stretching (the design page's
//! `soundversions`). A song keeps the versions it was made with; these actions are the only
//! thing that changes them. Everything set stays: a value the other version has not is kept,
//! unplayed, for when the first is chosen again, and so is its automation.

use crate::Error;
use crate::actions::{ActionDef, GLOBAL, TIMELINE, always, edit};
use crate::args::{Args, Param};
use crate::mix::{Chain, chain_of, find_fx, set_chain};
use crate::session::{Session, Txn};
use moody_dsp::fx::builtin_or_node_at;
use moody_model::{FxKind, FxSlot, Item, Op, stretching};

pub(crate) const ALSO: &[(&str, &str)] = &[
    ("fx.set_version", "older sound, newer sound, previous version, update effect, update instrument, sound version, upgrade"),
    ("item.set_stretch_version", "older stretching, newer stretching, stretch algorithm, sound version, upgrade"),
];

pub(crate) fn actions() -> Vec<ActionDef> {
    const FX: &[Param] = &[
        Param::text("fx", "An fx's id", None),
        Param::num("version", "The version it plays from now on, from 1", None),
        Param::num("node", "The id of a node, for one on a pedal board; 0 for the fx itself", Some(0.0)),
    ];
    const STRETCH: &[Param] = &[Param::num("version", "The version the selected items are stretched with, from 1", None)];
    vec![
        edit("fx.set_version", "Set the version of an fx", GLOBAL, FX, always, set_fx),
        edit("item.set_stretch_version", "Set the version of the stretching", TIMELINE, STRETCH, has_choice, set_stretch),
    ]
}

/// What is said of a built-in, or a version of one, that this Moody has not: a song from a newer
/// one.
pub fn unknown(name: &str, version: u32) -> Error {
    Error::Refused(match moody_dsp::fx::builtin_or_node(name) {
        Some(known) => format!("this Moody has no version {version} of {}", known.title),
        None => format!("this Moody has no built-in “{name}”"),
    })
}

/// Gives `slot`, or a pedal board's `node` where it is not 0, another version of what it is;
/// whether that changed anything.
pub fn set_version(slot: &mut FxSlot, node: u32, version: u32) -> Result<bool, Error> {
    if node == 0 {
        return change(&mut slot.kind, version);
    }
    if !crate::board::is_board(slot) {
        return Err(Error::Refused("that fx is not a pedal board".into()));
    }
    let mut board = slot.board().into_owned();
    let n = board.node_mut(node).ok_or_else(|| Error::Refused(format!("the board has no node {node}")))?;
    let changed = change(&mut n.kind, version)?;
    if changed {
        slot.board = Some(Box::new(board));
    }
    Ok(changed)
}

fn change(kind: &mut FxKind, to: u32) -> Result<bool, Error> {
    let FxKind::Builtin { name, version, .. } = kind else {
        return Err(Error::Refused("a plug-in's versions are its maker's: Moody's own fx have versions".into()));
    };
    if builtin_or_node_at(name, to).is_none() {
        return Err(unknown(name, to));
    }
    let changed = *version != to;
    *version = to;
    Ok(changed)
}

/// A version as an argument gives it: a whole number from 1.
fn wanted(a: &Args) -> Result<u32, Error> {
    let version = a.num("version");
    match version >= 1.0 && version.fract() == 0.0 {
        true => Ok(version as u32),
        false => Err(Error::Refused(format!("a version is a whole number from 1, not {version}"))),
    }
}

fn set_fx(t: &mut Txn, a: &Args) -> Result<(), Error> {
    let (chain, at) = find_fx(t, a.text("fx"))?;
    if let Chain::Track(id) = chain
        && t.project().track(id).is_some_and(|track| track.props.freeze.is_some())
    {
        return Err(Error::Refused("the track is frozen: unfreeze it to change its fx".into()));
    }
    let mut fx = chain_of(t, chain);
    if set_version(&mut fx[at], a.num("node") as u32, wanted(a)?)? {
        set_chain(t, chain, fx)?;
    }
    Ok(())
}

/// Whether an audio item is selected and the stretching has more than one version.
fn has_choice(s: &Session) -> bool {
    let audio = |id: &moody_model::ItemId| s.project().item(*id).is_some_and(|f| f.item.source().is_some());
    stretching::versions().len() > 1 && s.view().selection.items.iter().any(audio)
}

fn set_stretch(t: &mut Txn, a: &Args) -> Result<(), Error> {
    let version = wanted(a)?;
    if !stretching::versions().iter().any(|v| v.number == version) {
        return Err(Error::Refused(format!("this Moody has no version {version} of the stretching")));
    }
    let others = |i: &Item| i.source().is_some() && i.stretch_version != version;
    for item in t.selected_items().into_iter().map(|p| p.item).filter(others) {
        t.apply(Op::SetItem(Item { stretch_version: version, ..item }))?;
    }
    Ok(())
}
