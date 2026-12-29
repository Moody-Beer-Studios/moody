//! An fx's two settings, A and B, and its level matched to what goes into it (the design page's
//! `compare`). The setting heard is the slot's own and the other is kept beside it. A level is
//! matched by who can hear it: the window listens (`Match::Due`) and says what the level is to be
//! (`Session::level_matched`). It then stands in the document until a setting changes.

use crate::actions::{ActionDef, GLOBAL, Run, always, edit};
use crate::args::Param;
use crate::mix::{chain_of, find_fx, set_chain};
use crate::session::{Session, Txn};
use crate::{Error, replace};
use moody_dsp::fx::{builtin_at, only_measures, own_auto, own_level};
use moody_model::{FxId, FxKind, FxSlot, Match, Op, Project, Setting};

/// How far a level an fx has not of its own goes, up and down, dB.
pub const LEVEL_MOST: f64 = 24.0;
/// A step from one setting to the other.
const GO_A: &str = "Go to setting A";
const GO_B: &str = "Go to setting B";

pub(crate) const ALSO: &[(&str, &str)] = &[
    ("fx.other_setting", "a/b, ab, compare settings, second setting, setting b, alternate settings, snapshot"),
    ("fx.copy_setting", "a/b, copy a to b, copy b to a, same setting"),
    ("fx.forget_setting", "a/b, one setting, remove setting b"),
    ("fx.match_level", "auto gain, automatic make-up, makeup, loudness, gain match, level match, fair bypass"),
    ("fx.set_level", "output, gain, volume, trim"),
];

pub(crate) fn actions() -> Vec<ActionDef> {
    const FX: &[Param] = &[Param::text("fx", "An fx's id", None)];
    const LEVEL: &[Param] = &[
        Param::text("fx", "An fx's id", None),
        Param::num("db", "Its level in decibels: its own (Make-up, Output, Level), or the one after it", None),
    ];
    vec![
        ActionDef {
            id: "fx.other_setting",
            title: "Go to the other setting of an fx",
            also: "",
            contexts: GLOBAL,
            params: FX,
            enabled: always,
            run: Run::Direct(|s, a| s.go_between(a.text("fx"))),
        },
        edit("fx.copy_setting", "Copy the setting of an fx to its other", GLOBAL, FX, always, |t, a| {
            change(t, a.text("fx"), |slot| {
                slot.other = Some(Box::new(slot.setting()));
                Ok(())
            })
        }),
        edit("fx.forget_setting", "Forget the other setting of an fx", GLOBAL, FX, always, |t, a| {
            change(t, a.text("fx"), |slot| {
                (slot.other, slot.on_b) = (None, false);
                Ok(())
            })
        }),
        edit("fx.match_level", "Match the level of an fx to what goes into it", GLOBAL, FX, always, |t, a| {
            let (chain, at) = find_fx(t, a.text("fx"))?;
            if !can_match(t.installed, &chain_of(t, chain)[at]) {
                return Err(Error::Refused("it has nothing going in to be as loud as".into()));
            }
            change(t, a.text("fx"), |slot| {
                slot.matched = if slot.matched.is_off() { Match::Due } else { Match::Off };
                // It takes the place of the level worked out from the settings.
                if !slot.matched.is_off()
                    && let FxKind::Builtin { name, params, version, .. } = &mut slot.kind
                    && let Some(auto) = own_auto(name).and_then(|a| builtin_at(name, *version)?.param(a))
                    && *params.get(auto.name).unwrap_or(&auto.default) != 0.0
                {
                    params.insert(auto.name.into(), 0.0);
                }
                Ok(())
            })
        }),
        edit("fx.set_level", "Set the level of an fx", GLOBAL, LEVEL, always, |t, a| {
            let db = a.num("db");
            if !db.is_finite() {
                return Err(Error::Refused("a level is a number".into()));
            }
            change(t, a.text("fx"), |slot| {
                put_level(slot, db);
                Ok(())
            })
        }),
    ]
}

fn change(t: &mut Txn, fx: &str, f: impl FnOnce(&mut FxSlot) -> Result<(), Error>) -> Result<(), Error> {
    let (chain, at) = find_fx(t, fx)?;
    let mut fx = chain_of(t, chain);
    f(&mut fx[at])?;
    set_chain(t, chain, fx)
}

/// Whether the level of `slot` can be matched to what goes into it: not of an instrument, which
/// nothing goes into, nor of what only measures.
pub fn can_match(installed: &[crate::session::InstalledPlugin], slot: &FxSlot) -> bool {
    !replace::plays_notes(installed, slot) && !measures(slot)
}

/// Whether it only measures: then two settings of it sound the same.
pub fn measures(slot: &FxSlot) -> bool {
    matches!(&slot.kind, FxKind::Builtin { name, .. } if only_measures(name))
}

/// The level of `slot`, dB: its own value where it has one, or the one after it.
pub fn level(slot: &FxSlot) -> f64 {
    match &slot.kind {
        FxKind::Builtin { name, version, params } => match own_level(name) {
            Some(own) => params
                .get(own)
                .copied()
                .or_else(|| builtin_at(name, *version).and_then(|b| b.param(own)).map(|d| d.default))
                .unwrap_or(0.0),
            None => slot.level_db,
        },
        FxKind::Plugin { .. } => slot.level_db,
    }
}

/// Sets it, held to its range.
fn put_level(slot: &mut FxSlot, db: f64) {
    if let FxKind::Builtin { name, version, params } = &mut slot.kind
        && let Some(own) = own_level(name)
    {
        let range = builtin_at(name, *version).and_then(|b| b.param(own)).map_or((-LEVEL_MOST, LEVEL_MOST), |d| (d.min, d.max));
        params.insert(own.into(), db.clamp(range.0, range.1));
        return;
    }
    slot.level_db = db.clamp(-LEVEL_MOST, LEVEL_MOST);
}

/// Everything set but the level, and whether that is matched.
fn but_level(slot: &FxSlot) -> Setting {
    let mut setting = Setting { level_db: 0.0, matched: Match::Off, ..slot.setting() };
    if let FxKind::Builtin { name, params, .. } = &mut setting.kind
        && let Some(own) = own_level(name)
    {
        params.remove(own);
    }
    setting
}

/// Keeps a matched level to its rules in every edit, so that no action has to remember: a
/// setting that changes has it listened to again, and a level set by hand is no longer matched.
pub(crate) fn fit(project: &Project, op: &mut Op) {
    let (was, now) = match op {
        Op::SetTrack { id, props } => match project.track(*id) {
            Some(track) => (&track.props.fx, &mut props.fx),
            None => return,
        },
        Op::SetProject { props } => (&project.props.master.fx, &mut props.master.fx),
        _ => return,
    };
    for slot in now.iter_mut().filter(|s| !s.matched.is_off()) {
        let Some(was) = was.iter().find(|w| w.id == slot.id && w.on_b == slot.on_b && !w.matched.is_off()) else { continue };
        if was == slot {
            continue;
        }
        let auto = match &slot.kind {
            FxKind::Builtin { name, params, .. } => own_auto(name).is_some_and(|a| params.get(a).is_some_and(|v| *v >= 0.5)),
            FxKind::Plugin { .. } => false,
        };
        if auto {
            slot.matched = Match::Off;
        } else if but_level(was) != but_level(slot) {
            slot.matched = Match::Due;
        } else if level(was) != level(slot) {
            slot.matched = Match::Off;
        }
    }
}

/// The fx `fx` of the project: its slot, and an edit that has it changed.
fn edit_of(project: &Project, fx: FxId, change: impl FnOnce(&mut FxSlot)) -> Option<Op> {
    let here = |slots: &[FxSlot]| slots.iter().position(|s| s.id == fx || s.plugins().iter().any(|(id, _)| *id == fx));
    for (track, _) in project.tracks_flat() {
        if let Some(at) = here(&track.props.fx) {
            let mut props = track.props.clone();
            change(&mut props.fx[at]);
            return (props != track.props).then_some(Op::SetTrack { id: track.id, props });
        }
    }
    let at = here(&project.props.master.fx)?;
    let mut props = project.props.clone();
    change(&mut props.master.fx[at]);
    (props != project.props).then_some(Op::SetProject { props })
}

impl Session {
    /// Hears the other setting of `fx`: the first time a copy of this one, to change. Going back
    /// again, with nothing done in between, leaves no step in the history.
    fn go_between(&mut self, fx: &str) -> Result<(), Error> {
        let id: FxId = fx.trim().parse().map_err(|_| Error::Refused(format!("not an fx id: \"{fx}\"")))?;
        self.commit_preview();
        let slot = self.slot(id).ok_or_else(|| Error::Refused(format!("there is no fx {id} here")))?;
        let (on_b, before) = (slot.on_b, slot.states());
        let back = slot.other.is_some() && self.went(id, !on_b);
        self.edit(if on_b { GO_A } else { GO_B }, |t| {
            change(t, fx, |slot| {
                slot.go_between();
                Ok(())
            })
        })?;
        self.states_went(id, before);
        if back {
            self.forget_steps(2);
        }
        Ok(())
    }

    /// Whether the last step went from setting B of `fx` (or A) to the one heard, both there.
    fn went(&self, fx: FxId, from_b: bool) -> bool {
        self.last_ops().is_some_and(|(title, ops)| {
            let there = |slots: &[FxSlot]| slots.iter().any(|s| s.id == fx && s.other.is_some() && s.on_b == from_b);
            (title == GO_A || title == GO_B)
                && ops.iter().any(|op| match op {
                    Op::SetTrack { props, .. } => there(&props.fx),
                    Op::SetProject { props } => there(&props.master.fx),
                    _ => false,
                })
        })
    }

    pub fn slot(&self, fx: FxId) -> Option<&FxSlot> {
        let project = self.project();
        let mut tracks = project.all_tracks().into_iter().flat_map(|t| t.props.fx.iter());
        tracks.find(|s| s.id == fx).or_else(|| project.props.master.fx.iter().find(|s| s.id == fx))
    }

    /// Whether the level of `fx` can be matched.
    pub fn can_match(&self, fx: FxId) -> bool {
        self.slot(fx).is_some_and(|slot| can_match(self.installed(), slot))
    }

    /// The level of `fx` is to be `db`, so that it comes out as loud as what goes in, as was
    /// heard. No step of its own: it belongs to the change that had it listen, and undoing that
    /// undoes it. Whether it changed the document.
    pub fn level_matched(&mut self, fx: FxId, db: f64) -> bool {
        if self.previewing() || self.slot(fx).is_none_or(|s| s.matched.is_off()) {
            return false;
        }
        let op = edit_of(self.project(), fx, |slot| {
            // To a tenth, as it is shown.
            put_level(slot, (db * 10.0).round() / 10.0);
            slot.matched = Match::Set;
        });
        op.is_some_and(|op| self.write_op("Match the level of an fx", op))
    }

    /// The plug-in `fx`, in a chain or on a pedal board, had its settings changed in its own
    /// window: a level matched is listened to again.
    pub(crate) fn plugin_changed(&mut self, fx: FxId) {
        let op = edit_of(self.project(), fx, |slot| {
            if slot.matched == Match::Set {
                slot.matched = Match::Due;
            }
        });
        if let Some(op) = op {
            self.write_op("Match the level of an fx", op);
        }
    }
}
