//! What flows through the mix: a track's fx chain and sends, and the master. Signal flow
//! is the engine's business (ARCHITECTURE §7); this is only what the document stores and
//! the rule that routing never loops.

use crate::{Composition, Error, FxId, SendId, Track, TrackId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One processor in a chain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FxSlot {
    pub id: FxId,
    pub kind: FxKind,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bypass: bool,
}

/// What a slot runs. Externally tagged, so that plug-ins can be another kind later
/// (`Plugin { format, id, state }`) without touching the files that hold built-ins.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FxKind {
    /// One of Moody's own processors, by name, with its parameters by name. A parameter
    /// that is not stored has its default.
    Builtin {
        name: String,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        params: BTreeMap<String, f64>,
    },
}

impl FxKind {
    pub fn builtin(name: impl Into<String>) -> Self {
        FxKind::Builtin { name: name.into(), params: BTreeMap::new() }
    }

    /// The name shown for it.
    pub fn name(&self) -> &str {
        match self {
            FxKind::Builtin { name, .. } => name,
        }
    }
}

impl FxSlot {
    pub fn new(kind: FxKind) -> Self {
        Self { id: FxId::new(), kind, bypass: false }
    }
}

/// A copy of the track's signal to another track, on top of what goes to its parent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Send {
    pub id: SendId,
    pub to: TrackId,
    pub gain_db: f64,
    /// Taken before the fader, pan and mute of the sending track; otherwise after them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pre: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mute: bool,
}

impl Send {
    pub fn new(to: TrackId, gain_db: f64) -> Self {
        Self { id: SendId::new(), to, gain_db, pre: false, mute: false }
    }
}

/// Where every top-level track ends up: the sum, its fx, its fader, the output.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Master {
    #[serde(default)]
    pub gain_db: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fx: Vec<FxSlot>,
}

impl Master {
    /// Not written when it is this, so that documents without a master read and write
    /// unchanged.
    pub fn is_default(&self) -> bool {
        *self == Master::default()
    }
}

/// A level an edit may set: a number, or silence.
pub(crate) fn check_gain(db: f64, what: &str) -> Result<(), Error> {
    if db.is_finite() || db == f64::NEG_INFINITY { Ok(()) } else { Err(Error::Invalid(format!("the {what} is not a number"))) }
}

/// A chain names each slot once, and every stored parameter is a number.
pub(crate) fn check_chain(fx: &[FxSlot]) -> Result<(), Error> {
    for (n, slot) in fx.iter().enumerate() {
        if fx[..n].iter().any(|other| other.id == slot.id) {
            return Err(Error::Invalid(format!("fx {} is in the chain twice", slot.id)));
        }
        let FxKind::Builtin { name, params } = &slot.kind;
        if name.is_empty() {
            return Err(Error::Invalid("a built-in fx needs a name".into()));
        }
        if let Some((param, _)) = params.iter().find(|(_, v)| !v.is_finite()) {
            return Err(Error::Invalid(format!("the parameter {param} of fx {} is not a number", slot.id)));
        }
    }
    Ok(())
}

pub(crate) fn check_sends(track: TrackId, sends: &[Send]) -> Result<(), Error> {
    for (n, send) in sends.iter().enumerate() {
        if sends[..n].iter().any(|other| other.id == send.id) {
            return Err(Error::Invalid(format!("send {} is on the track twice", send.id)));
        }
        if send.to == track {
            return Err(Error::Invalid("a track cannot send to itself".into()));
        }
        check_gain(send.gain_db, "send level")?;
    }
    Ok(())
}

impl Composition {
    /// Where each track's signal goes: its parent (or nowhere, for the master) and the
    /// targets of its sends that are in this composition.
    pub fn routes(&self) -> BTreeMap<TrackId, Vec<TrackId>> {
        fn walk(tracks: &[Track], parent: Option<TrackId>, out: &mut BTreeMap<TrackId, Vec<TrackId>>) {
            for t in tracks {
                out.insert(t.id, parent.into_iter().chain(t.props.sends.iter().map(|s| s.to)).collect());
                walk(&t.children, Some(t.id), out);
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.tracks, None, &mut out);
        // A send to a track that is not here goes nowhere.
        let ids: Vec<TrackId> = out.keys().copied().collect();
        for to in out.values_mut() {
            to.retain(|id| ids.contains(id));
        }
        out
    }

    /// Whether the signal of `from` reaches `to`, through folders and sends.
    pub fn reaches(&self, from: TrackId, to: TrackId) -> bool {
        reaches(&self.routes(), from, to)
    }

    /// Whether `track`'s signal comes back to it.
    pub fn loops_through(&self, track: TrackId) -> bool {
        let routes = self.routes();
        routes.get(&track).is_some_and(|next| next.iter().any(|n| reaches(&routes, *n, track)))
    }
}

/// Whether `to` is `from` or lies downstream of it.
pub fn reaches(routes: &BTreeMap<TrackId, Vec<TrackId>>, from: TrackId, to: TrackId) -> bool {
    let mut seen = vec![from];
    let mut todo = vec![from];
    while let Some(at) = todo.pop() {
        if at == to {
            return true;
        }
        for next in routes.get(&at).into_iter().flatten() {
            if !seen.contains(next) {
                seen.push(*next);
                todo.push(*next);
            }
        }
    }
    false
}
