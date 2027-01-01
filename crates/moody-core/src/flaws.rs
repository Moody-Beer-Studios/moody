//! What is marked as gone wrong in a recording (GitHub issue 430, `#takemarks`): where an item
//! plays it, and taking the marks off. The marks are the source's (`Project::flaws`), so every
//! item that plays the place shows it.

use crate::Error;
use crate::actions::{ActionDef, TIMELINE, edit};
use crate::session::{Session, Txn};
use moody_model::{Flaw, Item, Op, Project, SourceId};
use std::collections::BTreeSet;

pub(crate) const ALSO: &[(&str, &str)] =
    &[("item.clear_marks", "clipping, clipped, dropout, overload, peak, red tick, remove marks")];

pub(crate) fn actions() -> Vec<ActionDef> {
    vec![edit("item.clear_marks", "Clear the marks", TIMELINE, &[], Session::has_marks, |t, _| {
        let sources: BTreeSet<SourceId> = t.selected_items().iter().filter_map(|p| p.item.source()).collect();
        clear(t, sources)
    })]
}

fn clear(t: &mut Txn, sources: impl IntoIterator<Item = SourceId>) -> Result<(), Error> {
    for source in sources {
        if t.project().flaws.contains_key(&source) {
            t.apply(Op::SetFlaws { source, flaws: Vec::new() })?;
        }
    }
    Ok(())
}

impl Session {
    /// Whether a selected item shows a mark.
    pub fn has_marks(&self) -> bool {
        let marked = |id| self.project().item(id).is_some_and(|f| !marks(self.project(), f.item).is_empty());
        self.view().selection.items.iter().any(|id| marked(*id))
    }

    /// Takes the marks off these sources, as one undo step.
    pub fn clear_marks(&mut self, sources: &BTreeSet<SourceId>) -> Result<(), Error> {
        self.edit("Clear the marks", |t| clear(t, sources.iter().copied()))
    }
}

/// A flaw where an item plays it, seconds on the timeline; cut at the item's edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub start: f64,
    pub end: f64,
    pub flaw: Flaw,
}

/// The marks in `item`, in the order of its source.
pub fn marks(project: &Project, item: &Item) -> Vec<Mark> {
    let found = || {
        let id = item.source()?;
        Some((project.flaws.get(&id)?, project.source(id)?.rate.max(1) as f64, item.offset()?))
    };
    let Some((flaws, rate, offset)) = found() else { return Vec::new() };
    let until = offset + item.len;
    let place = |flaw: &Flaw| {
        let (from, to) = (item.warp.position(flaw.at as f64 / rate), item.warp.position(flaw.end() as f64 / rate));
        // One that is over where the item begins is not in it; one without a length is where it is.
        if from >= until || to < offset || (to == offset && flaw.len > 0) {
            return None;
        }
        let (from, to) = (from.max(offset) - offset, to.min(until) - offset);
        let (start, end) = match item.reversed {
            false => (item.start + from, item.start + to),
            true => (item.end() - to, item.end() - from),
        };
        Some(Mark { start, end, flaw: *flaw })
    };
    flaws.iter().filter_map(place).collect()
}
