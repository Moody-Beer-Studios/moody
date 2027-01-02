//! What is marked as gone wrong in a recording (GitHub issue 430, `#takemarks`): where an item
//! plays it, taking the marks off, and touching the places up (`#touchup`). The marks are the
//! source's (`Project::flaws`), so every item that plays the place shows it, and hears it touched
//! up. What is drawn there is made from the recording by the engine; here it is only said where.

use crate::Error;
use crate::actions::{ActionDef, TIMELINE, edit};
use crate::session::{Session, Txn};
use moody_model::{Flaw, FlawKind, Item, ItemId, Op, Project, SourceId, TOUCH_UP};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const ALSO: &[(&str, &str)] = &[
    ("item.clear_marks", "clipping, clipped, dropout, overload, peak, red tick, remove marks"),
    ("item.touch_up", "repair, fix, declip, clipping, dropout, restore, clean up, smart remove"),
    ("item.as_recorded", "undo touch up, original, before the touch up, compare"),
    ("range.touch_up", "repair, fix, tap, click, pop, remove a noise, heal, smart remove"),
];

/// A stretch of a source, in its frames: the flaws that lie in it.
pub type Spot = (SourceId, u64, u64);

pub(crate) fn actions() -> Vec<ActionDef> {
    vec![
        edit("item.clear_marks", "Clear the marks", TIMELINE, &[], Session::has_marks, |t, _| {
            let sources: BTreeSet<SourceId> = t.selected_items().iter().filter_map(|p| p.item.source()).collect();
            clear(t, sources)
        }),
        edit("item.touch_up", TOUCH, TIMELINE, &[], Session::can_touch_up, |t, _| {
            let spots = selected_spots(t);
            touch_up(t, &spots, true)
        }),
        edit("item.as_recorded", BACK, TIMELINE, &[], Session::is_touched_up, |t, _| {
            let spots = selected_spots(t);
            touch_up(t, &spots, false)
        }),
        edit(
            "range.touch_up",
            "Touch up the range",
            TIMELINE,
            &[],
            |s| !s.range_spots().is_empty(),
            |t, _| {
                for (source, from, to) in in_range(t.project(), t.view.range, &t.view.selection.items) {
                    let flaws = with_chosen(t.project().flaws.get(&source).map_or(&[][..], |f| f), from, to);
                    t.apply(Op::SetFlaws { source, flaws })?;
                }
                Ok(())
            },
        ),
    ]
}

const TOUCH: &str = "Touch up";
const BACK: &str = "As recorded";

fn selected_spots(t: &Txn) -> Vec<Spot> {
    t.selected_items().iter().flat_map(|p| spots(t.project(), &p.item)).collect()
}

fn spots(project: &Project, item: &Item) -> Vec<Spot> {
    let Some(source) = item.source() else { return Vec::new() };
    marks(project, item).iter().map(|m| (source, m.flaw.at, m.flaw.end())).collect()
}

/// Has the flaws in `spots` touched up, those that can be, or as they were recorded.
fn touch_up(t: &mut Txn, spots: &[Spot], on: bool) -> Result<(), Error> {
    let mut by_source: BTreeMap<SourceId, Vec<(u64, u64)>> = BTreeMap::new();
    spots.iter().for_each(|(source, from, to)| by_source.entry(*source).or_default().push((*from, *to)));
    for (source, spots) in by_source {
        let (Some(flaws), Some(rate)) = (t.project().flaws.get(&source), t.project().source(source).map(|s| s.rate)) else {
            continue;
        };
        let in_it = |f: &Flaw| spots.iter().any(|(from, to)| f.at >= *from && f.end() <= *to);
        let mut new = flaws.clone();
        // What was chosen by hand is a mark only while it is touched up.
        new.retain(|f| on || f.kind != FlawKind::Chosen || !in_it(f));
        for f in new.iter_mut().filter(|f| in_it(f) && f.can_touch_up(rate)) {
            // One that is keeps the version it was made with.
            f.touched = if on { f.touched.max(TOUCH_UP) } else { 0 };
        }
        if new != *flaws {
            t.apply(Op::SetFlaws { source, flaws: new })?;
        }
    }
    Ok(())
}

/// What the range is of the recordings under it: of the selected items where any are, else of
/// those that sound. Only what is short enough to be touched up.
fn in_range(project: &Project, range: Option<(f64, f64)>, selected: &BTreeSet<ItemId>) -> Vec<Spot> {
    let Some((start, end)) = range else { return Vec::new() };
    let wanted = |i: &&Item| if selected.is_empty() { !i.mute } else { selected.contains(&i.id) };
    let spot = |item: &Item| {
        let (from, to) = (start.max(item.start), end.min(item.end()));
        let (id, offset) = (item.source()?, item.offset()?);
        let source = project.source(id).filter(|_| from < to)?;
        let (from, to) = match item.reversed {
            false => (from - item.start, to - item.start),
            true => (item.end() - to, item.end() - from),
        };
        let frame = |x: f64| ((item.warp.source(offset + x) * source.rate as f64).round().max(0.0) as u64).min(source.frames);
        let (at, end) = (frame(from), frame(to));
        (at < end && chosen(at, end).can_touch_up(source.rate)).then_some((id, at, end))
    };
    let tracks = project.tracks_flat();
    let mut spots: Vec<Spot> = tracks.iter().flat_map(|(t, _)| t.items()).filter(wanted).filter_map(spot).collect();
    spots.sort_unstable();
    spots.dedup();
    spots
}

fn chosen(from: u64, to: u64) -> Flaw {
    Flaw { at: from, len: to - from, channel: 0, kind: FlawKind::Chosen, touched: TOUCH_UP }
}

/// `flaws` with a stretch chosen by hand, in place of those chosen before that it touches: each is
/// made from what was recorded around it, so two would not join.
fn with_chosen(flaws: &[Flaw], from: u64, to: u64) -> Vec<Flaw> {
    let mut new = flaws.to_vec();
    new.retain(|f| f.kind != FlawKind::Chosen || f.end() < from || f.at > to);
    new.push(chosen(from, to));
    new.sort_by_key(|f| f.at);
    new
}

fn clear(t: &mut Txn, sources: impl IntoIterator<Item = SourceId>) -> Result<(), Error> {
    for source in sources {
        let Some(flaws) = t.project().flaws.get(&source) else { continue };
        // What is touched up stays so: taking marks off changes nothing that is heard.
        let kept: Vec<Flaw> = flaws.iter().filter(|f| f.touched > 0).copied().collect();
        if kept.len() < flaws.len() {
            t.apply(Op::SetFlaws { source, flaws: kept })?;
        }
    }
    Ok(())
}

impl Session {
    /// Whether a selected item shows a mark that can be cleared.
    pub fn has_marks(&self) -> bool {
        self.any_mark(|f, _| f.touched == 0)
    }

    /// Whether a selected item has a place to touch up.
    pub fn can_touch_up(&self) -> bool {
        self.any_mark(|f, rate| f.touched == 0 && f.can_touch_up(rate))
    }

    /// Whether a selected item has one that is touched up.
    pub fn is_touched_up(&self) -> bool {
        self.any_mark(|f, _| f.touched > 0)
    }

    fn any_mark(&self, which: impl Fn(&Flaw, u32) -> bool) -> bool {
        let project = self.project();
        let rate = |item: &Item| item.source().and_then(|id| project.source(id)).map_or(0, |s| s.rate);
        let marked = |item: &Item| marks(project, item).iter().any(|m| which(&m.flaw, rate(item)));
        self.view().selection.items.iter().filter_map(|id| project.item(*id)).any(|f| marked(f.item))
    }

    /// What *Touch up the range* would draw again.
    pub fn range_spots(&self) -> Vec<Spot> {
        in_range(self.project(), self.view().range, &self.view().selection.items)
    }

    /// Touches up these places, or has them as they were recorded, as one undo step.
    pub fn touch_up(&mut self, spots: &[Spot], on: bool) -> Result<(), Error> {
        self.edit(if on { TOUCH } else { BACK }, |t| touch_up(t, spots, on))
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
