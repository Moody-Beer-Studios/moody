//! Linked copies (#422, `#linked`): items that hold the same music, so that a change to one
//! is a change to all. What is shared is `Item::same_music`; its place, length, fades, gain,
//! mute, name and colour are each copy's own.
//!
//! No action knows of links: every transaction ends in `fit`, which gives what one copy was
//! changed to to the others, in the same undo step. Copies are independent unless made by the
//! actions here and in `ripple.rs`; a piece of an item that is cut, and an item that moves,
//! stay linked.

use crate::Error;
use crate::actions::{ActionDef, GLOBAL, TIMELINE, edit};
use crate::session::{Session, Txn};
use crate::warp::{edges, stretch_of};
use moody_model::{Content, Item, ItemId, Link, LinkId, MARKER_GAP, MIN_ITEM_LEN, Op, Project, Warp, WarpMarker};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

/// A stretch that changes by less is none.
const NEAR: f64 = 1e-6;

/// The other names of these actions, for the palette.
pub(crate) const ALSO: &[(&str, &str)] = &[
    ("item.make_independent", "unlink, make unique, separate copy, break link, own notes, fill"),
    ("item.select_linked", "find copies, linked items, same part, ghost copies, where used"),
];

pub(crate) fn actions() -> Vec<ActionDef> {
    vec![
        edit("item.make_independent", "Make independent", TIMELINE, &[], has_linked, |t, _| {
            for p in t.selected_items().into_iter().filter(|p| p.item.link.is_some()) {
                t.apply(Op::SetItem(Item { link: None, ..p.item }))?;
            }
            Ok(())
        }),
        edit("item.select_linked", "Select linked items", GLOBAL, &[], has_linked, |t, _| {
            t.view.selection.items = with_copies(t.project(), &t.view.selection.items);
            Ok(())
        }),
    ]
}

/// The linked items by their link.
pub fn groups(project: &Project) -> BTreeMap<LinkId, Vec<ItemId>> {
    let mut out: BTreeMap<LinkId, Vec<ItemId>> = BTreeMap::new();
    for (item, link) in items(project).filter_map(|i| Some((i.id, i.link?.id))) {
        out.entry(link).or_default().push(item);
    }
    out
}

/// Those of `chosen` that are linked, with all they are linked with.
pub fn with_copies(project: &Project, chosen: &BTreeSet<ItemId>) -> BTreeSet<ItemId> {
    let groups = groups(project).into_values();
    groups.filter(|g| g.len() > 1 && g.iter().any(|id| chosen.contains(id))).flatten().collect()
}

fn has_linked(s: &Session) -> bool {
    !with_copies(s.project(), &s.view().selection.items).is_empty()
}

/// Whether an item of the selection can have a linked copy.
pub(crate) fn can_link(s: &Session) -> bool {
    s.view().selection.items.iter().any(|id| s.project().item(*id).is_some_and(|f| f.item.can_link()))
}

/// How many items hold what `item` does, itself among them: 1 when it is independent.
pub fn copies(project: &Project, item: ItemId) -> usize {
    let Some(link) = project.item(item).and_then(|f| f.item.link) else { return 1 };
    items(project).filter(|i| i.link.is_some_and(|l| l.id == link.id)).count()
}

fn items(project: &Project) -> impl Iterator<Item = &Item> {
    project.all_tracks().into_iter().flat_map(|t| t.lanes.iter().flat_map(|l| l.items.iter()))
}

/// The linked items as they are: what `fit` compares with.
pub(crate) fn linked(project: &Project) -> Vec<Item> {
    items(project).filter(|i| i.link.is_some()).cloned().collect()
}

/// The link of `item`, made when it has none yet.
pub(crate) fn linked_item(t: &mut Txn, item: Item) -> Result<Link, Error> {
    if let Some(link) = item.link {
        return Ok(link);
    }
    let link = Link { id: LinkId::new(), at: 0 };
    t.apply(Op::SetItem(Item { link: Some(link), ..item }))?;
    Ok(link)
}

/// Links the selected items, each with what will be copied from it.
pub(crate) fn link_selected(t: &mut Txn) -> Result<(), Error> {
    for p in t.selected_items().into_iter().filter(|p| p.item.can_link()) {
        linked_item(t, p.item)?;
    }
    Ok(())
}

/// Keeps linked items the same after an action, in the same step. Of several changed at once
/// the first in the song's order says what all become; one that came to the link, pasted,
/// takes what the others have. An item that holds something else now (a render of it, drums
/// that follow) leaves its link, and a link with one item left goes. `before` is the linked
/// items as the transaction began.
pub(crate) fn fit(t: &mut Txn, before: &[Item]) -> Result<(), Error> {
    let now = linked(t.project());
    if now.is_empty() {
        return Ok(());
    }
    let was: HashMap<ItemId, &Item> = before.iter().map(|i| (i.id, i)).collect();
    let mut links: BTreeMap<LinkId, Vec<Item>> = BTreeMap::new();
    for item in now {
        let left = was.get(&item.id).is_some_and(|w| w.source() != item.source() || w.is_midi() != item.is_midi());
        match item.link.filter(|_| item.can_link() && !left) {
            Some(link) => links.entry(link.id).or_default().push(item),
            None => t.apply(Op::SetItem(Item { link: None, ..item }))?,
        }
    }
    // How many items hold what was changed, for the status line.
    let mut reached = 0;
    for mut group in links.into_values() {
        group.sort_by(|a, b| a.start.total_cmp(&b.start));
        let old = |i: &Item| was.get(&i.id).copied().filter(|w| w.link.map(|l| l.id) == i.link.map(|l| l.id));
        let changed = group.iter().position(|i| old(i).is_some_and(|w| !w.same_music(i)));
        let n = changed.or_else(|| group.iter().position(|i| old(i).is_some())).unwrap_or(0);
        let lead = group[n].clone();
        let new = match changed {
            None => Given { warp: lead.warp.clone(), factor: 1.0, from: 0.0, to: 0.0, cleared: false },
            Some(_) => Given::of(old(&lead).expect("what changed was there"), &lead, &group)?,
        };
        if changed.is_some() && group.len() > 1 {
            reached += group.len();
        }
        let mut left = 0;
        for item in group {
            let next = match item.id == lead.id {
                true => Item { warp: new.warp.clone(), ..item.clone() },
                false => new.give(&lead, &item),
            };
            left += next.link.is_some() as usize;
            if next != item {
                t.apply(Op::SetItem(next))?;
            }
        }
        if left == 1 {
            let last = t.project().item(lead.id).expect("the lead stays").item.clone();
            let track = t.project().item(lead.id).expect("the lead stays").track.id;
            // What is frozen takes no change; alone, its link says nothing.
            let project = t.project();
            let frozen = project.track(track).is_some_and(|t| t.props.freeze.is_some()) || project.frozen_above(track).is_some();
            if !frozen {
                t.apply(Op::SetItem(Item { link: None, ..last }))?;
            }
        }
    }
    if reached > 0 {
        t.view.note = Some(match t.view.note.take() {
            Some(said) => format!("{said}, in {reached} linked items"),
            None => format!("Changed in {reached} linked items"),
        });
    }
    Ok(())
}

/// What a change to one copy makes of the others' time: the warp map all get, and how the
/// stretch each shows of it changes.
struct Given {
    warp: Warp,
    /// How much longer the same music is heard.
    factor: f64,
    /// The place of the frame a stretch is counted from, before and after.
    from: f64,
    to: f64,
    /// The map went and lengths stayed: each starts at what it played.
    cleared: bool,
}

impl Given {
    /// What `now`, a copy that was `was`, gives the others of `group`.
    fn of(was: &Item, now: &Item, group: &[Item]) -> Result<Given, Error> {
        if was.warp == now.warp {
            return Ok(Given { warp: now.warp.clone(), factor: 1.0, from: 0.0, to: 0.0, cleared: false });
        }
        // The stretch `now` shows, in the frame as it is and as it was.
        let (lo, hi) = edges(now);
        let (from, until) = (was.warp.position(now.warp.source(lo)), was.warp.position(now.warp.source(hi)));
        let ratio = stretch_of(now) / stretch_of(was);
        let factor = if (ratio - 1.0).abs() < NEAR { 1.0 } else { ratio };
        // Unwarped, an item keeps its length and shows more or less of its source; stretched
        // back to 1, it keeps what it shows.
        if now.warp.is_empty() && (now.len - was.len).abs() < NEAR {
            return Ok(Given { warp: Warp::default(), factor: 1.0, from: 0.0, to: 0.0, cleared: true });
        }
        // An edit pins the map at the item's edges and forgets what was outside them, where a
        // copy that shows more plays on: there the music goes on as it did, stretched as much.
        let others = || group.iter().filter(|i| i.id != now.id).map(edges);
        let first = others().map(|e| e.0).fold(f64::INFINITY, f64::min);
        let last = others().map(|e| e.1).fold(f64::NEG_INFINITY, f64::max);
        let (more_before, more_after) = (first < from - MARKER_GAP, last > until + MARKER_GAP);
        let mut warp = now.warp.clone();
        if !warp.is_empty() && (more_before || more_after) {
            let mut markers = Vec::new();
            let outside = |x: f64| was.warp.markers().iter().filter(move |m| (m.at - x).abs() > MARKER_GAP);
            if more_before {
                let at = |x: f64| lo - (from - x) * factor;
                markers.push(WarpMarker { at: at(first), src: was.warp.source(first) });
                let kept = outside(first).filter(|m| m.at > first && m.at < from - MARKER_GAP);
                markers.extend(kept.map(|m| WarpMarker { at: at(m.at), src: m.src }));
            }
            markers.extend(warp.pinned(lo, hi).0);
            if more_after {
                let at = |x: f64| hi + (x - until) * factor;
                let kept = outside(last).filter(|m| m.at < last && m.at > until + MARKER_GAP);
                markers.extend(kept.map(|m| WarpMarker { at: at(m.at), src: m.src }));
                markers.push(WarpMarker { at: at(last), src: was.warp.source(last) });
            }
            warp = Warp(markers);
            if !warp.is_valid() {
                return Err(Error::Refused("that would stretch a linked copy too far: a quarter to four times its speed".into()));
            }
        }
        Ok(Given { warp, factor, from, to: lo, cleared: false })
    }

    /// `item` with the music of `lead`, showing the stretch of it that it showed; without its
    /// link when it is of another source.
    fn give(&self, lead: &Item, item: &Item) -> Item {
        if lead.source() != item.source() || lead.is_midi() != item.is_midi() {
            return Item { link: None, ..item.clone() };
        }
        if item.same_music(lead) && self.warp == item.warp {
            return item.clone();
        }
        let mut out = item.clone();
        match &mut out.content {
            Content::Midi(midi) => {
                let at = |i: &Item| i.link.map_or(0, |l| l.at);
                let clip = &lead.midi().expect("both are MIDI").clip;
                midi.clip = match at(lead) - at(item) {
                    0 => clip.clone(),
                    by => Arc::new(clip.shifted(by)),
                };
            }
            Content::Audio { offset, .. } => {
                let (lo, hi) = edges(item);
                if self.cleared {
                    *offset = if item.reversed { item.warp.source(hi) - item.len } else { item.warp.source(lo) }.max(0.0);
                } else if self.factor != 1.0 {
                    *offset = self.to + (lo - self.from) * self.factor;
                    out.len = (item.len * self.factor).max(MIN_ITEM_LEN);
                }
                out.warp = self.warp.clone();
                out.gain_line = lead.gain_line.clone();
                out.pitch = lead.pitch.clone();
                out.reversed = lead.reversed;
                out.varispeed = lead.varispeed;
                out.transpose = lead.transpose;
                out.stretch_mode = lead.stretch_mode;
                out.stretch_version = lead.stretch_version;
                out.sensitivity = lead.sensitivity;
                out.fit_fades();
            }
            Content::Click(_) => {}
        }
        out
    }
}
