//! An open project: the document, the view state that actions read (cursor, selection),
//! the undo history and the action registry. The only way to change the document is
//! through `run` or `edit`.

use crate::Error;
use crate::actions::{self, ActionDef, Run};
use crate::args::Args;
use moody_analysis::Analysis;
use moody_model::{
    Comp, CompId, Composition, CompositionId, FxId, Item, ItemId, LaneId, Op, Project, SetId, SourceId, Track, TrackId,
};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

mod batch;

/// State that belongs to the window, not the document. It is not saved with the project
/// and, apart from the selection, undo leaves it alone.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The composition being edited.
    pub composition: CompositionId,
    /// The edit cursor, seconds.
    pub cursor: f64,
    /// The time range, seconds, start before end: what loop and punch recording work on.
    /// Not undoable, like the cursor; the window keeps it with the view.
    pub range: Option<(f64, f64)>,
    /// A range that was turned off, kept so that it can be turned on again.
    pub range_off: Option<(f64, f64)>,
    /// Folders whose children are hidden in the track list. Not undoable; the window keeps
    /// it with the view.
    pub folded: BTreeSet<TrackId>,
    pub selection: Selection,
    /// The tracks whose take lanes are shown under them (C-1).
    pub takes_shown: BTreeSet<TrackId>,
    /// The lane that plays alone on its track in place of the comp, until switched off (C-6).
    pub audition: Option<LaneId>,
    /// Whether automation lanes are shown under the tracks that have them (`A`, X-7).
    pub automation_shown: bool,
    /// What the last action wants said besides what it did: a bar a range operation gave a
    /// signature of its own, say. The frontend takes it.
    pub note: Option<String>,
    /// Tracks hidden from the track list and the mixer (T-10): a hidden folder hides what
    /// is in it. They keep playing. Not undoable, as folding is not (`visibility.rs`).
    pub hidden: BTreeSet<TrackId>,
    /// The visibility set last recalled (T-8), which `set_status` compares with `hidden`.
    pub set: Option<SetId>,
    /// Whether items show their transients (D-8).
    pub transients_shown: bool,
    /// Edit groups let their tracks be edited one at a time (D-7). Not saved, so a project
    /// always opens with its groups at work.
    pub groups_suspended: bool,
}

impl View {
    /// The tracks of `composition` that are shown, in display order with their depth: a
    /// folded folder hides everything inside it, and a hidden track is left out with
    /// everything inside it.
    pub fn visible_tracks<'a>(&self, composition: &'a Composition) -> Vec<(&'a Track, usize)> {
        fn walk<'a>(tracks: &'a [Track], depth: usize, view: &View, out: &mut Vec<(&'a Track, usize)>) {
            for t in tracks.iter().filter(|t| !view.hidden.contains(&t.id)) {
                out.push((t, depth));
                if !view.folded.contains(&t.id) {
                    walk(&t.children, depth + 1, view, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(&composition.tracks, 0, self, &mut out);
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub items: BTreeSet<ItemId>,
    /// Comps, selected as themselves: selecting one selects none of its takes.
    pub comps: BTreeSet<CompId>,
    pub tracks: BTreeSet<TrackId>,
    /// Notes by their item and their place among its notes (`midi.rs`): what the note
    /// actions work on when they are not named.
    pub notes: BTreeSet<(ItemId, usize)>,
}

/// A plug-in that a frontend's scan found and `fx.add` can put in a chain. The core does
/// not scan: what is installed is the frontend's to say.
#[derive(Clone, Debug, PartialEq)]
pub struct InstalledPlugin {
    pub format: moody_model::PluginFormat,
    pub id: String,
    pub name: String,
    pub vendor: String,
    /// It plays notes: `track.add_instrument` offers it, and `fx.add` gives the track a
    /// MIDI input with it.
    pub instrument: bool,
    /// It says it plays drums: its track's MIDI is edited in the drum grid from the start.
    pub drums: bool,
}

/// A parameter of a running plug-in as the frontend reads it, so that `automation.add`
/// can name a lane of it and give the lane its range. The core runs no plug-ins.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginParam {
    pub id: u32,
    pub name: String,
    pub min: f64,
    pub max: f64,
    pub stepped: bool,
}

/// One entry of the undo or redo stack.
struct Step {
    title: String,
    /// The edits that take the document to the other side of this step, in order.
    ops: Vec<Op>,
    /// The selection on the other side.
    selection: Selection,
}

/// One finished change to the document, as the edits that made it: replaying `ops` in
/// order on the document as it was before gives the document as it is after. This is
/// what the crash journal records (actions depend on view state; edits do not).
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub title: String,
    pub ops: Vec<Op>,
}

pub struct Session {
    project: Project,
    view: View,
    undo: Vec<Step>,
    redo: Vec<Step>,
    revision: u64,
    /// The revision that was last written to disk.
    saved: u64,
    actions: Vec<ActionDef>,
    preview: Option<Preview>,
    /// Finished changes that `take_changes` has not handed out yet.
    changes: Vec<Change>,
    /// While a drag is previewed, where `transact` leaves its change instead of `changes`.
    holding: bool,
    held: Option<Change>,
    /// The plug-ins the frontend found, which `fx.add` offers.
    installed: Vec<InstalledPlugin>,
    /// The parameters of running plug-ins, by slot, as the frontend last read them.
    plugin_params: HashMap<FxId, Vec<PluginParam>>,
    /// The device maps the frontend read (I-4), which name controller lanes.
    device_maps: Vec<moody_model::DeviceMap>,
    /// Changed outside the document's edits since the last save: a plug-in's settings.
    touched: bool,
    /// The stretch of time `range.copy` or `range.cut` took, for `range.paste`. Not saved,
    /// not undone.
    clipboard: Option<crate::ripple::RangeClip>,
    /// The notes `note.copy` or `note.cut` took, for `note.paste`, counted from the first
    /// one's start. There is one clipboard: a copy of time empties this, and the reverse.
    note_clip: Option<Vec<moody_model::Note>>,
    /// What the frontend has worked out about the sources so far (D-8, D-11).
    analysis: HashMap<SourceId, Arc<Analysis>>,
}

/// A drag in progress: the action it will end up as has been run with the values so far,
/// and is taken back and run again every time the pointer moves.
struct Preview {
    /// Whether the top of the undo stack is the step made by the preview.
    has_step: bool,
    /// The redo stack from before the drag, put back if the drag changes nothing.
    redo: Vec<Step>,
    /// What the step did, which only counts once the drag is committed.
    change: Option<Change>,
}

/// A change in progress. Edits applied through it are recorded so that the whole
/// transaction becomes one undo step, or is rolled back if it fails.
pub struct Txn<'a> {
    project: &'a mut Project,
    pub view: &'a mut View,
    /// The plug-ins that can be added.
    pub installed: &'a [InstalledPlugin],
    /// What the running plug-ins say of their parameters.
    pub plugin_params: &'a HashMap<FxId, Vec<PluginParam>>,
    /// The device maps there are (I-4).
    pub device_maps: &'a [moody_model::DeviceMap],
    /// The stretch of time copied, which the range operations read and write.
    pub clipboard: &'a mut Option<crate::ripple::RangeClip>,
    /// The notes copied, which the note actions read and write.
    pub note_clip: &'a mut Option<Vec<moody_model::Note>>,
    /// The sources analysed so far.
    pub analysis: &'a HashMap<SourceId, Arc<Analysis>>,
    inverses: Vec<Op>,
    /// The edits that were applied, in order.
    forwards: Vec<Op>,
    /// While an action locked to edit groups runs: the counterparts of the selection,
    /// which the selection's accessors hand out with it (`groups.rs`).
    pub(crate) reach: Option<crate::groups::Reach>,
}

impl Txn<'_> {
    pub fn project(&self) -> &Project {
        self.project
    }

    pub fn apply(&mut self, op: Op) -> Result<(), Error> {
        let forward = op.clone();
        self.inverses.push(op.apply(self.project)?);
        self.forwards.push(forward);
        Ok(())
    }

    /// Counts every MIDI item this transaction changed from its own start again, in the
    /// same step (`midi::rebase`): nothing is heard differently.
    fn fit_midi(&mut self) -> Result<(), Error> {
        for op in crate::midi::rebase(self.project, &self.forwards) {
            self.apply(op)?;
        }
        Ok(())
    }

    /// Keeps every comp to the audio of its takes: a segment never extends past the take it
    /// plays. Done here, once, for every action, so that no action has to remember and the
    /// fix is in the same undo step as the edit that called for it. Only tracks whose
    /// comp or take items this transaction changed are looked at, so a document that
    /// breaks the rule opens as it is and is put right when that track is next edited.
    /// `before` is the tracks with takes as they were when the transaction began.
    /// The comps (`Comp`) are kept to their rules the same way (`comp::settle`), and worked
    /// into the items when the track has no takes left.
    fn fit_comps(&mut self, before: &[Track]) -> Result<(), Error> {
        let mut ids: Vec<TrackId> = before.iter().map(|t| t.id).collect();
        let now: Vec<TrackId> = self.project.all_tracks().into_iter().filter(|t| t.has_takes()).map(|t| t.id).collect();
        ids.extend(now.into_iter().filter(|id| before.iter().all(|t| t.id != *id)));
        for id in ids {
            let was = before.iter().find(|t| t.id == id);
            let Some(now) = self.project.track(id) else { continue };
            let items = |t: &Track| t.lanes.iter().map(|l| (l.id, l.items.clone())).collect::<Vec<_>>();
            if was.is_some_and(|was| now.comp == was.comp && now.comps == was.comps && items(now) == items(was)) {
                continue;
            }
            // A take lane that lost its last item goes: nothing is left on it to choose.
            let had = |lane: LaneId| was.and_then(|w| w.lane(lane)).is_some_and(|l| !l.items.is_empty());
            let emptied: Vec<LaneId> = now.lanes[1..].iter().filter(|l| l.items.is_empty() && had(l.id)).map(|l| l.id).collect();
            if !emptied.is_empty() {
                let comp: Vec<_> = now.comp.iter().copied().filter(|seg| !emptied.contains(&seg.lane)).collect();
                if comp != now.comp {
                    self.apply(Op::SetComp { track: id, comp })?;
                }
                for lane in emptied {
                    self.apply(Op::RemoveLane(lane))?;
                    if self.view.audition == Some(lane) {
                        self.view.audition = None;
                    }
                }
            }
            let now = self.project.track(id).expect("the track was just found");
            if let Some(was) = was {
                let comp = moody_model::comp::fit(now, Some(was));
                if comp != now.comp {
                    self.apply(Op::SetComp { track: id, comp })?;
                }
            }
            let now = self.project.track(id).expect("the track was just found");
            if !now.has_takes() {
                // No hidden level: what the comps had goes into the items.
                let baked = was.map(|was| moody_model::comp::bake(now, was, &now.comps)).unwrap_or_default();
                if !now.comps.is_empty() {
                    self.apply(Op::SetComps { track: id, comps: Vec::new() })?;
                }
                for item in baked {
                    self.apply(Op::SetItem(item))?;
                }
                continue;
            }
            let comps = moody_model::comp::settle(now, was);
            if comps != now.comps {
                self.apply(Op::SetComps { track: id, comps })?;
            }
        }
        Ok(())
    }

    /// The composition being edited.
    pub fn composition(&self) -> &Composition {
        self.project.composition(self.view.composition).expect("the view always shows an existing composition")
    }

    /// The selected items with their track and lane, in track order, then by start. While
    /// an action locked to edit groups runs, their counterparts too.
    pub fn selected_items(&self) -> Vec<Placed> {
        self.items().into_iter().filter(|p| self.chosen(p.item.id)).collect()
    }

    fn chosen(&self, id: ItemId) -> bool {
        self.view.selection.items.contains(&id) || self.reach.as_ref().is_some_and(|r| r.items.contains(&id))
    }

    fn chosen_comp(&self, id: CompId) -> bool {
        self.view.selection.comps.contains(&id) || self.reach.as_ref().is_some_and(|r| r.comps.contains(&id))
    }

    /// The selected item a counterpart stands beside, while an action locked to edit
    /// groups runs: what a cut at its transients goes by.
    pub(crate) fn leader(&self, id: ItemId) -> ItemId {
        self.reach.as_ref().and_then(|r| r.leader.get(&id)).copied().unwrap_or(id)
    }

    /// The selected items and the takes of the selected comps, each once, in track order,
    /// then by start: what the actions that move, copy, cut or remove things work on.
    pub fn selected_with_comps(&self) -> Vec<Placed> {
        let tracks = self.composition().tracks_flat();
        let comps = tracks.iter().flat_map(|(t, _)| t.comps.iter()).filter(|c| self.chosen_comp(c.id));
        let members: Vec<ItemId> = comps.flat_map(|c| c.items.iter().copied()).collect();
        self.items().into_iter().filter(|p| self.chosen(p.item.id) || members.contains(&p.item.id)).collect()
    }

    /// The selected comps of the composition being edited, with their tracks, in order.
    pub fn selected_comps(&self) -> Vec<(TrackId, Comp)> {
        let tracks = self.composition().tracks_flat();
        let comps = tracks.iter().flat_map(|(t, _)| t.comps.iter().map(move |c| (t.id, c)));
        comps.filter(|(_, c)| self.chosen_comp(c.id)).map(|(t, c)| (t, c.clone())).collect()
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
            view: View {
                composition,
                cursor: 0.0,
                range: None,
                range_off: None,
                folded: BTreeSet::new(),
                selection: Selection::default(),
                takes_shown: BTreeSet::new(),
                audition: None,
                automation_shown: false,
                note: None,
                hidden: BTreeSet::new(),
                set: None,
                transients_shown: false,
                groups_suspended: false,
            },
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
            saved: 0,
            actions: actions::standard(),
            preview: None,
            changes: Vec::new(),
            holding: false,
            held: None,
            installed: Vec::new(),
            plugin_params: HashMap::new(),
            device_maps: Vec::new(),
            touched: false,
            clipboard: None,
            note_clip: None,
            analysis: HashMap::new(),
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Takes in what the frontend worked out about a source, in the background: its
    /// transients and levels. Not an edit: nothing is compiled again for it.
    pub fn set_analysis(&mut self, source: SourceId, analysis: Arc<Analysis>) {
        self.analysis.insert(source, analysis);
    }

    /// What is known about a source so far.
    pub fn analysis(&self, source: SourceId) -> Option<&Arc<Analysis>> {
        self.analysis.get(&source)
    }

    pub(crate) fn analyses(&self) -> &HashMap<SourceId, Arc<Analysis>> {
        &self.analysis
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    /// Direct access to the view state, for things that are not worth an action (a
    /// rubber-band selection in progress, say).
    pub fn view_mut(&mut self) -> &mut View {
        &mut self.view
    }

    /// Whether the document has changed since `mark_saved` (or since it was opened).
    pub fn dirty(&self) -> bool {
        self.revision != self.saved || self.touched
    }

    /// Records that the document as it is now is on disk.
    pub fn mark_saved(&mut self) {
        self.saved = self.revision;
        self.touched = false;
    }

    /// Says that the project has changed where the document does not show it yet: a
    /// plug-in's settings, which go into the document (`store_fx_state`) when it is saved.
    /// Nothing is compiled again for it.
    pub fn touch(&mut self) {
        self.touched = true;
    }

    /// Writes a plug-in's state into its slot, wherever the slot is. Not an undo step:
    /// undo never changes a plug-in's settings, and the state written here is what the
    /// running plug-in holds anyway. The crash journal gets it as a change of its own.
    /// Returns false when there is no such plug-in slot or it holds that state already.
    pub fn store_fx_state(&mut self, id: moody_model::FxId, state: Option<String>) -> bool {
        let set = |fx: &mut Vec<moody_model::FxSlot>| {
            let slot = fx.iter_mut().find(|s| s.id == id)?;
            let moody_model::FxKind::Plugin { state: stored, .. } = &mut slot.kind else { return None };
            (*stored != state).then(|| *stored = state.clone())
        };
        let mut op = None;
        for composition in &self.project.compositions {
            for (track, _) in composition.tracks_flat() {
                let mut props = track.props.clone();
                if set(&mut props.fx).is_some() {
                    op = Some(Op::SetTrack { id: track.id, props });
                }
            }
            let mut props = composition.props.clone();
            if set(&mut props.master.fx).is_some() {
                op = Some(Op::SetComposition { id: composition.id, props });
            }
        }
        let Some(op) = op else { return false };
        if op.clone().apply(&mut self.project).is_err() {
            return false;
        }
        self.changes.push(Change { title: "Plug-in settings".into(), ops: vec![op] });
        self.revision += 1;
        true
    }

    /// Tells `fx.add` which plug-ins there are to add.
    pub fn set_installed(&mut self, plugins: Vec<InstalledPlugin>) {
        self.installed = plugins;
    }

    pub fn installed(&self) -> &[InstalledPlugin] {
        &self.installed
    }

    /// The stretch of time last copied or cut, which `range.paste` puts in.
    pub fn clipboard(&self) -> Option<&crate::ripple::RangeClip> {
        self.clipboard.as_ref()
    }

    /// The notes last copied or cut, which `note.paste` puts in; none when time was copied
    /// since.
    pub fn note_clip(&self) -> Option<&[moody_model::Note]> {
        self.note_clip.as_deref()
    }

    /// Tells `automation.add` what the plug-in in slot `fx` says of its parameters.
    pub fn set_plugin_params(&mut self, fx: FxId, params: Vec<PluginParam>) {
        self.plugin_params.insert(fx, params);
    }

    /// Tells the actions which device maps there are (I-4): they name controller lanes
    /// and give a track its device's channel.
    pub fn set_device_maps(&mut self, maps: Vec<moody_model::DeviceMap>) {
        self.device_maps = maps;
    }

    pub fn device_maps(&self) -> &[moody_model::DeviceMap] {
        &self.device_maps
    }

    /// Goes up by one every time the document changes, undo and redo included.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Hands out the changes made to the document since the last call, oldest first. A
    /// drag in progress, a cancelled one and a failed transaction contribute nothing.
    pub fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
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
        self.commit_preview();
        self.run_now(id, args)
    }

    fn run_now(&mut self, id: &str, args: serde_json::Value) -> Result<(), Error> {
        let def = *self.action(id).ok_or_else(|| Error::UnknownAction(id.into()))?;
        let raw = args;
        let args = Args::parse(def.params, &raw).map_err(|why| Error::Args { action: def.id, why })?;
        if !(def.enabled)(self) {
            return Err(Error::Disabled(def.id));
        }
        match def.run {
            Run::Edit(f) => self.transact(def.title, |txn| crate::groups::run(txn, &def, f, &raw, &args)),
            Run::Direct(f) => f(self, &args),
        }
    }

    /// Runs an action as the current state of a drag. Each call first takes back what the
    /// previous call did, so `args` always describe the whole gesture, measured from where
    /// it began. The document really changes, so the drag can be seen and heard, and when
    /// `commit_preview` ends the gesture it is one undo step.
    pub fn preview(&mut self, id: &str, args: serde_json::Value) -> Result<(), Error> {
        if !matches!(self.action(id).map(|a| a.run), Some(Run::Edit(_))) {
            return Err(Error::Refused(format!("\"{id}\" cannot be previewed")));
        }
        self.revert_preview_step();
        let redo = match self.preview.take() {
            Some(preview) => preview.redo,
            None => std::mem::take(&mut self.redo),
        };
        let depth = self.undo.len();
        self.holding = true;
        let result = self.run_now(id, args);
        self.holding = false;
        let change = self.held.take();
        self.preview = Some(Preview { has_step: self.undo.len() > depth, redo, change });
        result
    }

    /// Ends a drag and keeps what it did. Harmless when no drag is in progress.
    pub fn commit_preview(&mut self) {
        if let Some(preview) = self.preview.take() {
            if preview.has_step {
                self.changes.extend(preview.change);
            } else {
                self.redo = preview.redo;
            }
        }
    }

    /// Ends a drag and puts everything back as it was before it began.
    pub fn cancel_preview(&mut self) {
        self.revert_preview_step();
        if let Some(preview) = self.preview.take() {
            self.redo = preview.redo;
        }
    }

    pub fn previewing(&self) -> bool {
        self.preview.is_some()
    }

    fn revert_preview_step(&mut self) {
        if self.preview.as_ref().is_some_and(|p| p.has_step) {
            let step = self.undo.pop().expect("the preview's step is on the undo stack");
            self.cross(step);
            let preview = self.preview.as_mut().expect("checked above");
            preview.has_step = false;
            preview.change = None;
        }
    }

    /// Runs `f` as one transaction. If it changes the document that becomes one undo step
    /// called `title`; if it fails, the document and the view are left as they were.
    pub fn edit<T>(&mut self, title: &str, f: impl FnOnce(&mut Txn) -> Result<T, Error>) -> Result<T, Error> {
        self.commit_preview();
        self.transact(title, f)
    }

    fn transact<T>(&mut self, title: &str, f: impl FnOnce(&mut Txn) -> Result<T, Error>) -> Result<T, Error> {
        let before = self.view.clone();
        let takes: Vec<Track> = self.project.all_tracks().into_iter().filter(|t| t.has_takes()).cloned().collect();
        let frozen = crate::frozen::Frozen::of(&self.project);
        let mut txn = Txn {
            project: &mut self.project,
            view: &mut self.view,
            installed: &self.installed,
            plugin_params: &self.plugin_params,
            device_maps: &self.device_maps,
            clipboard: &mut self.clipboard,
            note_clip: &mut self.note_clip,
            analysis: &self.analysis,
            inverses: Vec::new(),
            forwards: Vec::new(),
            reach: None,
        };
        let result = f(&mut txn).and_then(|value| txn.fit_comps(&takes).map(|()| value));
        let result = result.and_then(|value| txn.fit_midi().map(|()| value));
        let result = result.and_then(|value| frozen.as_ref().map_or(Ok(()), |f| f.check(&txn.forwards)).map(|()| value));
        let (mut inverses, forwards) = (txn.inverses, txn.forwards);
        inverses.reverse();
        match result {
            Ok(value) => {
                if !inverses.is_empty() {
                    let change = Change { title: title.into(), ops: forwards };
                    if self.holding {
                        self.held = Some(change);
                    } else {
                        self.changes.push(change);
                    }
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
        self.commit_preview();
        let Some(step) = self.undo.pop() else { return false };
        let change = Change { title: format!("Undo {}", step.title), ops: step.ops.clone() };
        let back = self.cross(step);
        self.changes.push(change);
        self.redo.push(back);
        true
    }

    pub fn redo(&mut self) -> bool {
        self.commit_preview();
        let Some(step) = self.redo.pop() else { return false };
        let change = Change { title: format!("Redo {}", step.title), ops: step.ops.clone() };
        let back = self.cross(step);
        self.changes.push(change);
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
        if !selection.notes.is_empty() {
            let count = |id: &ItemId| project.item(*id).and_then(|p| p.item.midi().map(|m| m.clip.notes.len())).unwrap_or(0);
            selection.notes.retain(|(id, n)| *n < count(id));
        }
        if !selection.comps.is_empty() {
            selection.comps.retain(|id| project.comp(*id).is_some());
        }
        // Nothing out of sight stays selected, so that no action works on what cannot be seen.
        crate::visibility::deselect_hidden(&self.project, &mut self.view);
        // An audition stops with its lane.
        if self.view.audition.is_some_and(|lane| project.lane(lane).is_none()) {
            self.view.audition = None;
        }
    }
}
