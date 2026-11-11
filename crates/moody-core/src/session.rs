//! An open project: the document, the view state that actions read (cursor, selection),
//! the undo history and the action registry. The only way to change the document is
//! through `run` or `edit`.

use crate::Error;
use crate::actions::{self, ActionDef, Run};
use crate::args::Args;
use moody_model::{Composition, CompositionId, Item, ItemId, LaneId, Op, Project, TrackId};
use std::collections::BTreeSet;

/// State that belongs to the window, not the document. It is not saved with the project
/// and, apart from the selection, undo leaves it alone.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The composition being edited.
    pub composition: CompositionId,
    /// The edit cursor, seconds.
    pub cursor: f64,
    pub selection: Selection,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub items: BTreeSet<ItemId>,
    pub tracks: BTreeSet<TrackId>,
}

/// One entry of the undo or redo stack.
struct Step {
    title: String,
    /// The edits that take the document to the other side of this step, in order.
    ops: Vec<Op>,
    /// The selection on the other side.
    selection: Selection,
}

pub struct Session {
    project: Project,
    view: View,
    undo: Vec<Step>,
    redo: Vec<Step>,
    revision: u64,
    actions: Vec<ActionDef>,
}

/// A change in progress. Edits applied through it are recorded so that the whole
/// transaction becomes one undo step, or is rolled back if it fails.
pub struct Txn<'a> {
    project: &'a mut Project,
    pub view: &'a mut View,
    inverses: Vec<Op>,
}

impl Txn<'_> {
    pub fn project(&self) -> &Project {
        self.project
    }

    pub fn apply(&mut self, op: Op) -> Result<(), Error> {
        self.inverses.push(op.apply(self.project)?);
        Ok(())
    }

    /// The composition being edited.
    pub fn composition(&self) -> &Composition {
        self.project.composition(self.view.composition).expect("the view always shows an existing composition")
    }

    /// The selected items with their track and lane, in track order, then by start.
    pub fn selected_items(&self) -> Vec<Placed> {
        self.items().into_iter().filter(|p| self.view.selection.items.contains(&p.item.id)).collect()
    }

    /// Every item of the composition being edited, in track order, then by start.
    pub fn items(&self) -> Vec<Placed> {
        let tracks = self.composition().tracks_flat();
        let lanes = tracks.iter().flat_map(|(t, _)| t.lanes.iter().map(move |l| (t.id, l)));
        lanes.flat_map(|(track, l)| l.items.iter().map(move |i| Placed { track, lane: l.id, item: i.clone() })).collect()
    }
}

/// A copy of an item with where it was found.
#[derive(Clone, Debug)]
pub struct Placed {
    pub track: TrackId,
    pub lane: LaneId,
    pub item: Item,
}

impl Session {
    pub fn new(project: Project) -> Self {
        let composition = project.compositions.first().expect("a project has at least one composition").id;
        Self {
            project,
            view: View { composition, cursor: 0.0, selection: Selection::default() },
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
            actions: actions::standard(),
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    /// Direct access to the view state, for things that are not worth an action (a
    /// rubber-band selection in progress, say).
    pub fn view_mut(&mut self) -> &mut View {
        &mut self.view
    }

    /// Goes up by one every time the document changes, undo and redo included.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn actions(&self) -> &[ActionDef] {
        &self.actions
    }

    pub fn action(&self, id: &str) -> Option<&ActionDef> {
        self.actions.iter().find(|a| a.id == id)
    }

    /// Whether the action exists and would do something right now.
    pub fn enabled(&self, id: &str) -> bool {
        self.action(id).is_some_and(|a| (a.enabled)(self))
    }

    /// Runs an action by id. `args` is a JSON object or null.
    pub fn run(&mut self, id: &str, args: serde_json::Value) -> Result<(), Error> {
        let def = *self.action(id).ok_or_else(|| Error::UnknownAction(id.into()))?;
        let args = Args::parse(def.params, &args).map_err(|why| Error::Args { action: def.id, why })?;
        if !(def.enabled)(self) {
            return Err(Error::Disabled(def.id));
        }
        match def.run {
            Run::Edit(f) => self.edit(def.title, |txn| f(txn, &args)),
            Run::Direct(f) => f(self, &args),
        }
    }

    /// Runs `f` as one transaction. If it changes the document that becomes one undo step
    /// called `title`; if it fails, the document and the view are left as they were.
    pub fn edit<T>(&mut self, title: &str, f: impl FnOnce(&mut Txn) -> Result<T, Error>) -> Result<T, Error> {
        let before = self.view.clone();
        let mut txn = Txn { project: &mut self.project, view: &mut self.view, inverses: Vec::new() };
        let result = f(&mut txn);
        let mut inverses = txn.inverses;
        inverses.reverse();
        match result {
            Ok(value) => {
                if !inverses.is_empty() {
                    self.undo.push(Step { title: title.into(), ops: inverses, selection: before.selection });
                    self.redo.clear();
                    self.revision += 1;
                }
                self.prune_selection();
                Ok(value)
            }
            Err(e) => {
                for op in inverses {
                    op.apply(&mut self.project).expect("an inverse always applies to the state it was recorded on");
                }
                self.view = before;
                Err(e)
            }
        }
    }

    /// The title of the step `undo` would take back.
    pub fn undo_title(&self) -> Option<&str> {
        self.undo.last().map(|s| s.title.as_str())
    }

    pub fn redo_title(&self) -> Option<&str> {
        self.redo.last().map(|s| s.title.as_str())
    }

    /// Takes back the last step. Returns false when there is none.
    pub fn undo(&mut self) -> bool {
        let Some(step) = self.undo.pop() else { return false };
        let back = self.cross(step);
        self.redo.push(back);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(step) = self.redo.pop() else { return false };
        let back = self.cross(step);
        self.undo.push(back);
        true
    }

    /// Applies a step and returns the step that goes back again.
    fn cross(&mut self, step: Step) -> Step {
        let mut ops = Vec::with_capacity(step.ops.len());
        for op in step.ops {
            ops.push(op.apply(&mut self.project).expect("history always applies to the state it was recorded on"));
        }
        ops.reverse();
        let selection = std::mem::replace(&mut self.view.selection, step.selection);
        self.prune_selection();
        self.revision += 1;
        Step { title: step.title, ops, selection }
    }

    /// Drops selected ids that no longer exist.
    fn prune_selection(&mut self) {
        let project = &self.project;
        let selection = &mut self.view.selection;
        if !selection.items.is_empty() {
            let alive: BTreeSet<ItemId> = project.all_tracks().into_iter().flat_map(|t| t.items()).map(|i| i.id).collect();
            selection.items.retain(|id| alive.contains(id));
        }
        selection.tracks.retain(|id| project.track(*id).is_some());
    }
}
