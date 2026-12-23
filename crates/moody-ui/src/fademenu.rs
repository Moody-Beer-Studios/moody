//! Choosing a fade's shape from a list (the design page, `fades`): the lines of a right
//! click on a fade and of *Fade in ›* and *Fade out ›* in an item's menu, those of a
//! crossfade, and the shape seen on the item while the pointer rests on its line.

use crate::app::App;
use crate::menu::MenuItem;
use crate::palette::Choice;
use moody_model::{Crossfade, Fade, FadeShape, Item, ItemId, OVERLAP_MIN};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(crate) const SET_IN: &str = "item.set_fade_in";
pub(crate) const SET_OUT: &str = "item.set_fade_out";
pub(crate) const SET_CROSS: &str = "crossfade.set_shape";
/// The submenus of an item's menu.
pub(crate) const IN: &str = "Fade in";
pub(crate) const OUT: &str = "Fade out";
const LENGTH: &str = "Length…";
const REMOVE: &str = "Remove fade";
const TICK: &str = crate::context::TICK;

/// The shapes a fade is offered, in the order a double click goes through them, and a crossfade's.
const SHAPES: [FadeShape; 4] = [FadeShape::Logarithmic, FadeShape::EqualPower, FadeShape::Linear, FadeShape::SCurve];
const CROSS_SHAPES: [FadeShape; 2] = [FadeShape::EqualPower, FadeShape::Linear];

/// Whether `id` sets the fade in (true) or the fade out.
pub(crate) fn side(id: &str) -> Option<bool> {
    match id {
        SET_IN => Some(true),
        SET_OUT => Some(false),
        _ => None,
    }
}

/// A shape as the window names it.
pub(crate) fn title(shape: FadeShape) -> &'static str {
    match shape {
        FadeShape::Logarithmic => "Logarithmic",
        FadeShape::EqualPower => "Equal power",
        FadeShape::Linear => "Linear",
        FadeShape::SCurve => "S-curve",
        FadeShape::ReaperLinear => "REAPER's linear",
        FadeShape::ReaperFastStart => "REAPER's fast start",
        FadeShape::ReaperSlowStart => "REAPER's slow start",
        FadeShape::ReaperSCurve => "REAPER's S-curve",
        FadeShape::ReaperSteep => "REAPER's steep S-curve",
        FadeShape::ReaperEqualPower => "REAPER's equal power",
    }
}

/// A fade's length in words: hundredths of a second, or milliseconds where those say little.
pub(crate) fn length(secs: f64) -> String {
    if secs < 0.1 { format!("{:.0} ms", secs * 1000.0) } else { format!("{secs:.2} s") }
}

/// What all of `values` are, where they are one.
fn one<T: PartialEq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|v| v == first).then_some(first)
}

/// The shape the line `title` of `id` gives a fade, if it is a line that does.
pub(crate) fn shape_of(id: &str, line: &str) -> Option<FadeShape> {
    if side(id).is_none() && id != SET_CROSS {
        return None;
    }
    let line = line.strip_prefix(TICK).unwrap_or(line);
    FadeShape::ALL.into_iter().find(|shape| title(*shape) == line)
}

/// What a line of these is run with; none where it still has to be asked.
pub(crate) fn args_of(id: &str, line: &str) -> Value {
    match shape_of(id, line) {
        Some(shape) => json!({ "shape": shape.name() }),
        None if line == REMOVE => json!({ "seconds": 0.0 }),
        None => Value::Null,
    }
}

/// The fades an open menu is about, each by its item and whether it is the fade in: their
/// curves show, in `shape` while the pointer rests on a line that would set it. Drawn only:
/// the project and what is heard stay as they are.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Peek {
    pub fades: Vec<(ItemId, bool)>,
    pub shape: Option<FadeShape>,
}

fn line(id: &'static str, title: impl Into<String>, key: Option<String>) -> MenuItem {
    MenuItem::Action { id, title: title.into(), shortcut: key, enabled: true }
}

fn shape_lines(id: &'static str, shapes: &[FadeShape], now: Option<FadeShape>) -> Vec<MenuItem> {
    let tick = |shape| if now == Some(shape) { TICK } else { "" };
    shapes.iter().map(|shape| line(id, format!("{}{}", tick(*shape), title(*shape)), None)).collect()
}

impl App {
    /// The selected items that can fade, with those their edit groups reach, and the fade
    /// of each at that end; one without a length too.
    fn selected_fades(&self, inward: bool) -> Vec<(ItemId, Fade)> {
        let project = self.session.project();
        let items = self.session.group_selection().items;
        let items = items.into_iter().filter_map(|id| Some(project.item(id)?.item)).filter(|i| !i.is_midi());
        items.map(|i| (i.id, if inward { i.fade_in } else { i.fade_out })).collect()
    }

    /// The selected fades that have a length.
    fn fades_there(&self, inward: bool) -> Vec<(ItemId, Fade)> {
        self.selected_fades(inward).into_iter().filter(|(_, fade)| fade.len > 0.0).collect()
    }

    /// The lines of one fade: the shapes, ticked where every selected one has it, its
    /// length and taking it away. A shape of REAPER's is listed while a fade has it.
    pub(crate) fn fade_lines(&self, inward: bool) -> Vec<MenuItem> {
        if self.selected_fades(inward).is_empty() {
            return Vec::new();
        }
        let id = if inward { SET_IN } else { SET_OUT };
        let fades = self.fades_there(inward);
        let mut shapes = SHAPES.to_vec();
        for (_, fade) in &fades {
            if !shapes.contains(&fade.shape) {
                shapes.push(fade.shape);
            }
        }
        let mut lines = shape_lines(id, &shapes, one(fades.iter().map(|(_, f)| f.shape)));
        let said = match one(fades.iter().map(|(_, f)| length(f.len))) {
            Some(len) => len,
            None => if fades.is_empty() { "none" } else { "differs" }.to_string(),
        };
        lines.extend([MenuItem::Separator, line(id, LENGTH, Some(said))]);
        if !fades.is_empty() {
            lines.push(line(id, REMOVE, None));
        }
        lines
    }

    /// What a fade's own menu is headed with.
    pub(crate) fn fade_heading(&self, inward: bool) -> String {
        let side = if inward { IN } else { OUT };
        match one(self.fades_there(inward).iter().map(|(_, f)| length(f.len))) {
            Some(len) => format!("{side} · {len}"),
            None => side.to_string(),
        }
    }

    /// The crossfades whose two items are both selected, as `crossfade.set_shape` finds them.
    fn selected_crossfades(&self) -> Vec<Crossfade> {
        let chosen: BTreeSet<ItemId> = self.session.group_selection().items;
        let mut out: Vec<Crossfade> = Vec::new();
        for (track, _) in self.session.project().tracks_flat() {
            if !track.items().any(|i| chosen.contains(&i.id)) {
                continue;
            }
            let both = |a: &ItemId, b: &ItemId| chosen.contains(a) && chosen.contains(b);
            out.extend(track.lanes.iter().flat_map(|l| l.crossfades()).filter(|x| both(&x.earlier, &x.later)));
            for cut in track.cuts().into_iter().filter(|c| c.fade > OVERLAP_MIN && both(&c.left, &c.right)) {
                if !out.iter().any(|x| x.earlier == cut.left && x.later == cut.right) {
                    let (start, end) = (cut.at - cut.fade * 0.5, cut.at + cut.fade * 0.5);
                    out.push(Crossfade { earlier: cut.left, later: cut.right, start, end });
                }
            }
        }
        out
    }

    /// The shapes of the selected crossfades, the one they have ticked.
    pub(crate) fn crossfade_lines(&self) -> Vec<MenuItem> {
        let project = self.session.project();
        let shapes = self.selected_crossfades().into_iter().filter_map(|x| Some(project.item(x.earlier)?.item.fade_out.shape));
        shape_lines(SET_CROSS, &CROSS_SHAPES, one(shapes))
    }

    /// What the lit line of an open menu shows on the items: `list` is the fade whose lines
    /// are open, `lit` the line.
    pub(crate) fn fade_peek(&self, list: Option<bool>, lit: Option<&MenuItem>) -> Option<Peek> {
        let on = lit.and_then(|item| match item {
            MenuItem::Action { id, title, .. } => Some((*id, shape_of(id, title)?)),
            _ => None,
        });
        if let Some((SET_CROSS, shape)) = on {
            let fades = self.selected_crossfades().into_iter().flat_map(|x| [(x.earlier, false), (x.later, true)]).collect();
            return Some(Peek { fades, shape: Some(shape) });
        }
        let inward = on.and_then(|(id, _)| side(id)).or(list)?;
        let fades = self.fades_there(inward).into_iter().map(|(id, _)| (id, inward)).collect();
        Some(Peek { fades, shape: on.map(|(_, shape)| shape) })
    }

    /// Whether an open menu is about that fade of the item.
    pub(crate) fn fade_peeked(&self, id: ItemId, inward: bool) -> bool {
        self.peek().is_some_and(|peek| peek.fades.contains(&(id, inward)))
    }

    /// The fades of `item` as they are drawn: in the shape the pointer rests on in a menu.
    pub(crate) fn fades_seen(&self, item: &Item) -> [Fade; 2] {
        let shape = self.peek().and_then(|peek| peek.shape);
        [(item.fade_in, true), (item.fade_out, false)].map(|(fade, inward)| match shape {
            Some(shape) if self.fade_peeked(item.id, inward) => Fade { shape, ..fade },
            _ => fade,
        })
    }

    /// Whether a shape chosen for `entry` still needs a length, as no selected item has
    /// that fade yet.
    pub(crate) fn fade_wants_length(&self, id: &str, given: &Value) -> bool {
        side(id).is_some_and(|inward| {
            given.get("shape").is_some() && given.get("seconds").is_none() && self.fades_there(inward).is_empty()
        })
    }

    /// The shapes, where the palette asks for one.
    pub(crate) fn fade_choices(&self, id: &str, param: &str) -> Option<Vec<Choice>> {
        let shapes: Vec<FadeShape> = match (id, param) {
            (SET_IN | SET_OUT, "shape") => FadeShape::ALL.to_vec(),
            (SET_CROSS, "shape") => vec![FadeShape::EqualPower, FadeShape::Linear, FadeShape::Logarithmic],
            _ => return None,
        };
        Some(shapes.into_iter().map(|shape| Choice::new(title(shape), shape.name())).collect())
    }
}
