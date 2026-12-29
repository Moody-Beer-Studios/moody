//! Freezing tracks from the window (T-7). A freeze is a render of the track alone
//! (`moody_engine::freeze::job`) in the background, with the plug-ins' own offline
//! instances, as any render; meanwhile the track plays live and can still be edited.
//! When the file is written it is read in the background too, and only then does the
//! track become frozen, one undo step: from that frame it plays the file and its plug-ins
//! go. A track changed while it was frozen is not frozen, and the file goes.
//!
//! A folder is frozen with all inside it (`moody_engine::freeze`): one render writes its
//! file and one for each track inside whose sends leave it, and the folder is frozen when
//! all of them are read. The tracks inside then show a pale snowflake that names the
//! folder (`FreezeState::With`): they are unfrozen there.
//!
//! A frozen track whose file is lost or unreadable, or no longer fits it, plays live (its
//! plug-ins load again) and says so in its header and the status line: freezing it again
//! or unfreezing it settles it.

use crate::app::App;
use crate::loader::Loaded;
use crate::menu::MenuItem;
use eframe::egui;
use moody_engine::render::Outcome;
use moody_engine::{freeze, print};
use moody_model::{Freeze, Op, Print, Project, SourceId, TrackId, TrackProps};
use moody_plugins::RenderTask;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

/// A freeze under way: rendering, then reading the file it wrote.
pub(crate) struct Freezing {
    pub track: TrackId,
    /// What the track becomes: its files' names, and its key as it was when the freeze began.
    freeze: Freeze,
    /// The key of the print it makes in place of a freeze (`moody_engine::print::key`).
    print: Option<String>,
    /// While it renders; none once the file is being read.
    task: Option<RenderTask>,
}

/// The window's freezes, and what it knows of the frozen files.
#[derive(Default)]
pub(crate) struct Freezes {
    pub jobs: Vec<Freezing>,
    /// Frozen files being read, by their id.
    reading: HashSet<SourceId>,
    /// Frozen files that could not be read, with why.
    lost: HashMap<SourceId, String>,
    /// Frozen tracks that play live, with why; the engine has the project without their
    /// freeze.
    pub live: BTreeMap<TrackId, String>,
    /// Tracks that play their print, those that would (one may be lost), and those whose print
    /// is from before their last change.
    pub printed: Vec<TrackId>,
    printing: Option<Vec<TrackId>>,
    old: HashSet<TrackId>,
}

/// How a track's header shows its print.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintState {
    /// It plays, made from the track as it is, or as it was before a change.
    Plays,
    PlaysOld,
    /// It is there, and the track plays live.
    Waits,
}

/// How a track's header shows its freeze.
#[derive(Clone, Debug, PartialEq)]
pub enum FreezeState {
    Live,
    /// Being frozen, this far (0 to 1).
    Freezing(f32),
    Frozen,
    /// Frozen, but playing live, with why.
    Thawed(String),
    /// Inside a frozen folder of this name: in its files, and unfrozen there.
    With(String),
}

/// Prints tracks again, which have printed audio (`#sharing`).
pub(crate) const PRINT_AGAIN: &str = "track.print_again";

impl Freezing {
    /// Takes away the files it wrote.
    fn forget(&self, store: &moody_core::Store) {
        let dir = if self.print.is_some() { store.prints_dir() } else { store.freeze_dir() };
        self.freeze.files().for_each(|id| _ = std::fs::remove_file(freeze::path(&dir, id)));
    }
}

impl App {
    /// The freeze commands: `track.freeze`, `track.toggle_freeze` (the header's snowflake and its menu's line)
    /// and `freeze.cancel`, each on the track named or the selected tracks.
    pub(crate) fn freeze_command(&mut self, id: &str, args: &Value) {
        let named = args.get("track").and_then(Value::as_str).filter(|t| !t.is_empty()).and_then(|t| t.parse().ok());
        let tracks: Vec<TrackId> = match named {
            Some(track) => vec![track],
            None => {
                let selected = &self.session.view().selection.tracks;
                let project = self.session.project();
                let flat = project.tracks_flat();
                flat.iter().map(|(t, _)| t.id).filter(|t| selected.contains(t)).collect()
            }
        };
        if tracks.is_empty() {
            self.message = "select a track, or name one".into();
            return;
        }
        // A track inside a frozen folder is in its files: the folder is the one to unfreeze.
        let (inside, tracks): (Vec<TrackId>, Vec<TrackId>) = tracks.into_iter().partition(|t| self.frozen_with(*t).is_some());
        if let (Some(why), true) = (inside.first().and_then(|t| self.frozen_with(*t)), tracks.is_empty()) {
            self.message = why;
            return;
        }
        match id {
            "track.freeze" => tracks.into_iter().for_each(|t| self.start_freeze(t, false)),
            PRINT_AGAIN => tracks.into_iter().for_each(|t| self.start_freeze(t, true)),
            "freeze.cancel" => self.cancel_freezes(&tracks),
            _ => {
                // The button: a render in place or a freeze under way stops, frozen tracks
                // thaw, others freeze.
                if tracks.iter().any(|t| self.in_place_progress(*t).is_some()) {
                    self.in_place_command("inplace.cancel_tracks", &tracks);
                } else if tracks.iter().any(|t| self.freezing(*t).is_some()) {
                    self.cancel_freezes(&tracks);
                } else if tracks.iter().all(|t| self.is_frozen(*t) && !self.freezes.live.contains_key(t)) {
                    self.act("track.unfreeze", serde_json::json!({ "track": named.map_or(String::new(), |t| t.to_string()) }));
                } else {
                    let thawed = |app: &App, t: &TrackId| !app.is_frozen(*t) || app.freezes.live.contains_key(t);
                    let todo: Vec<TrackId> = tracks.into_iter().filter(|t| thawed(self, t)).collect();
                    todo.into_iter().for_each(|t| self.start_freeze(t, false));
                }
            }
        }
    }

    /// What a track inside a frozen folder says of itself, when `track` is one.
    pub(crate) fn frozen_with(&self, track: TrackId) -> Option<String> {
        let project = self.session.project();
        let folder = project.frozen_above(track)?;
        Some(freeze::with(&project.track(track)?.props.name, &folder.props.name))
    }

    /// The frozen folder `track` is inside, by its name.
    pub(crate) fn frozen_in(&self, track: TrackId) -> Option<String> {
        self.session.project().frozen_above(track).map(|folder| folder.props.name.clone())
    }

    fn is_frozen(&self, track: TrackId) -> bool {
        self.session.project().track(track).is_some_and(|t| t.props.freeze.is_some())
    }

    fn freezing(&self, track: TrackId) -> Option<&Freezing> {
        self.freezes.jobs.iter().find(|j| j.track == track)
    }

    pub(crate) fn printing(&self, track: TrackId) -> bool {
        self.freezing(track).is_some_and(|j| j.print.is_some())
    }

    /// How the freeze button of `track` shows it.
    pub fn freeze_state(&self, track: TrackId) -> FreezeState {
        if let Some(job) = self.freezing(track) {
            return FreezeState::Freezing(job.task.as_ref().map_or(1.0, |t| t.fraction() as f32));
        }
        if let Some(folder) = self.frozen_in(track) {
            return FreezeState::With(folder);
        }
        match (self.is_frozen(track), self.freezes.live.get(&track)) {
            (true, Some(why)) => FreezeState::Thawed(why.clone()),
            (true, None) => FreezeState::Frozen,
            (false, _) => FreezeState::Live,
        }
    }

    /// Starts freezing `track` from the project as it is now, its plug-ins with the
    /// settings they have now. With `print` it is printed instead: the track stays as it is, and
    /// the file goes with the song.
    fn start_freeze(&mut self, track: TrackId, print: bool) {
        if self.freezing(track).is_some() {
            return;
        }
        if self.is_frozen(track) && !self.freezes.live.contains_key(&track) {
            self.message = format!("“{}” is frozen already", self.track_name(track));
            return;
        }
        if self.loading() > 0 {
            self.message = "audio files are still loading: freeze when they are in".into();
            return;
        }
        // Armed only by being selected, as the track to freeze is: that is not in the way.
        // Nor on the tracks inside a folder, which freeze with it.
        let project = self.session.project();
        let inside: Vec<TrackId> =
            project.track(track).map_or(Vec::new(), |t| freeze::within(t).iter().map(|(t, _)| t.id).collect());
        for id in std::iter::once(track).chain(inside).filter(|_| !print) {
            self.disarm_selected(id);
        }
        self.store_plugin_states();
        let mut heard = self.as_heard();
        if print {
            crate::sharing::disarm(&mut heard.tracks);
        }
        if let Some(why) = freeze::refusal(if print { &heard } else { self.session.project() }, track) {
            self.message = why;
            return;
        }
        let Some(store) = self.ensure_store() else { return };
        let project = self.session.project();
        let Some(t) = project.track(track) else { return };
        let planned = freeze::planned(project, t);
        // The rate it plays at, so that it plays back without a resampler.
        let rate = self.engine.rate().or(project.record_rate).unwrap_or(48_000);
        let dir = if print { store.prints_dir() } else { store.freeze_dir() };
        let print = print.then(|| print::key(project, t));
        match freeze::job_of(&heard, track, &planned, &dir, rate, &self.media) {
            Ok(job) => {
                let task = RenderTask::start(&self.plugins, job, true);
                self.freezes.jobs.push(Freezing { track, freeze: planned, print, task: Some(task) });
            }
            Err(why) => self.message = why,
        }
    }

    fn cancel_freezes(&mut self, tracks: &[TrackId]) {
        let store = self.store().cloned();
        for job in self.freezes.jobs.iter_mut().filter(|j| tracks.contains(&j.track)) {
            match &mut job.task {
                Some(task) => task.cancel(),
                // Written and being read: it is let go when it is in.
                None => {
                    if let Some(store) = &store {
                        job.forget(store);
                    }
                }
            }
        }
        self.freezes.jobs.retain(|j| !(j.task.is_none() && tracks.contains(&j.track)));
    }

    /// Each frame: moves the freezes on (a plug-in phase only in a frame the playing
    /// plug-ins have none), and starts reading what they wrote.
    pub(crate) fn tick_freezes(&mut self, ctx: &egui::Context) {
        if self.freezes.jobs.is_empty() {
            return;
        }
        let may_load = self.plugins.loading().is_none();
        let mut ended = Vec::new();
        for (n, job) in self.freezes.jobs.iter_mut().enumerate() {
            let Some(task) = &mut job.task else { continue };
            task.tick(may_load);
            if task.is_done() {
                // Every file of it, the first that was not written saying how it ended.
                let results: Option<Vec<_>> = task.results().iter().cloned().collect();
                let outcome = results.map(|all| {
                    let failed = all.iter().find(|r| r.outcome != Outcome::Wrote).map(|r| r.outcome.clone());
                    (failed.unwrap_or(Outcome::Wrote), all.into_iter().map(|r| r.path).collect::<Vec<_>>())
                });
                ended.push((n, outcome));
            }
        }
        for (n, outcome) in ended.into_iter().rev() {
            let name = self.track_name(self.freezes.jobs[n].track);
            let (doing, done) =
                if self.freezes.jobs[n].print.is_some() { ("Printing", "printed") } else { ("Freezing", "frozen") };
            match outcome {
                Some((Outcome::Wrote, paths)) => {
                    let folder = self.store().map(|s| s.dir().to_path_buf());
                    let job = &mut self.freezes.jobs[n];
                    job.task = None;
                    for (id, path) in job.freeze.files().zip(paths) {
                        self.freezes.reading.insert(id);
                        self.loader.load(id, path, id.to_string(), folder.as_deref());
                    }
                }
                Some((Outcome::Failed(why), _)) => {
                    self.drop_freeze(n);
                    self.message = format!("“{name}” is not {done}: {why}");
                }
                Some((Outcome::Cancelled, _)) | None => {
                    self.drop_freeze(n);
                    self.message = format!("{doing} “{name}” cancelled");
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }

    /// Forgets job `n`, which did not end well, with the files it did write: of a folder's
    /// several, some may be whole.
    fn drop_freeze(&mut self, n: usize) {
        let job = self.freezes.jobs.remove(n);
        if let Some(store) = self.store() {
            job.forget(store);
        }
    }

    fn track_name(&self, track: TrackId) -> String {
        self.session.project().track(track).map(|t| t.props.name.clone()).unwrap_or_default()
    }

    /// A frozen file that has been read: in `media` from now on, and the track it was
    /// made for frozen when it has not changed meanwhile. False when `loaded` is not one.
    pub(crate) fn take_frozen(&mut self, loaded: Loaded) -> Result<(), Loaded> {
        if !self.freezes.reading.remove(&loaded.id) {
            return Err(loaded);
        }
        let id = loaded.id;
        // The freeze it is a file of, taken once the last of its files is in.
        let of = self.freezes.jobs.iter().position(|j| j.task.is_none() && j.freeze.files().any(|f| f == id));
        let failed = loaded.result.is_err();
        let last = of.is_some_and(|n| self.freezes.jobs[n].freeze.files().all(|f| f == id || !self.freezes.reading.contains(&f)));
        let job = of.filter(|_| last || failed).map(|n| self.freezes.jobs.remove(n));
        match loaded.result {
            Ok((mut audio, peaks)) => {
                freeze::trim(&mut audio);
                self.media.insert(id, audio);
                self.peaks.insert(id, peaks);
                self.freezes.lost.remove(&id);
                self.synced = None;
            }
            Err(why) => {
                if of.is_none() {
                    self.freezes.lost.insert(id, why);
                    self.synced = None;
                    return Ok(());
                }
            }
        }
        if let Some(job) = job {
            self.finish_freeze(job);
        }
        Ok(())
    }

    /// Freezes the track of `job`, whose file is in: one undo step.
    fn finish_freeze(&mut self, job: Freezing) {
        let name = self.track_name(job.track);
        let project = self.session.project();
        let now = project.track(job.track);
        let read = job.freeze.files().all(|id| self.media.get(id).is_some());
        let fits = read && now.is_some_and(|t| freeze::key(project, t) == job.freeze.key);
        let frozen = now.is_some_and(|t| t.props.freeze.is_some()) && !self.freezes.live.contains_key(&job.track);
        let frozen = frozen && job.print.is_none();
        if !fits || frozen {
            if let Some(store) = self.store() {
                job.forget(store);
            }
            if now.is_some() && !fits {
                let what = if job.print.is_some() { "printed" } else { "frozen" };
                self.message = format!("“{name}” changed while it was being {what}: it is not {what}");
            }
            return;
        }
        let was = now.expect("checked").props.clone();
        let (props, title) = match job.print {
            Some(key) => {
                let plays = was.print.as_ref().map(|p| p.plays).unwrap_or_default();
                let print = Print { audio: Freeze { key, ..job.freeze }, plays };
                (TrackProps { print: Some(print), ..was }, format!("Print “{name}”"))
            }
            None => (TrackProps { freeze: Some(job.freeze), ..was }, format!("Freeze “{name}”")),
        };
        if let Err(e) = self.session.edit(&title, |t| t.apply(Op::SetTrack { id: job.track, props })) {
            self.message = e.to_string();
        }
    }

    /// The project as the engine should play it: a frozen track whose file is lost or no
    /// longer fits plays live, and a printed one its print where it should (`moody_engine::print`).
    /// Starts reading the files that are not in yet, and says once which tracks play live and
    /// why, and which play their print.
    /// `other`: the song with a job's result on it, played in place of the document.
    pub(crate) fn heard_project(&mut self, other: Option<&Project>) -> Option<Project> {
        let project = other.unwrap_or(self.session.project());
        // Every file of every freeze: a folder with one of its files lost plays live whole.
        let frozen: Vec<(TrackId, SourceId)> = project
            .all_tracks()
            .iter()
            .filter_map(|t| Some((t.id, t.props.freeze.as_ref()?)))
            .flat_map(|(t, f)| f.files().map(move |id| (t, id)))
            .collect();
        let has_prints = project.all_tracks().iter().any(|t| t.props.print.is_some());
        if frozen.is_empty() && !has_prints {
            self.freezes.live.clear();
            self.freezes.printed.clear();
            self.freezes.printing = None;
            return None;
        }
        let mut live: BTreeMap<TrackId, String> = freeze::stale(project).into_iter().collect();
        for (track, id) in &frozen {
            if let Some(why) = self.freezes.lost.get(id) {
                live.entry(*track).or_insert_with(|| format!("its frozen audio cannot be read ({why})"));
            }
        }
        let ids: Vec<TrackId> = live.keys().copied().collect();
        let heard = freeze::heard(project, &ids).into_owned();
        let old = heard.all_tracks().into_iter().filter(|t| print::is_old(project, t)).map(|t| t.id).collect();
        let wanted = self.prints_wanted(&heard);
        let files =
            |t: &TrackId| heard.track(*t).and_then(|t| t.props.print.as_ref()).map(|p| p.audio.files().collect::<Vec<_>>());
        let lost = |t: &TrackId| files(t).unwrap_or_default().iter().find_map(|id| self.freezes.lost.get(id).cloned());
        let (gone, printed): (Vec<TrackId>, Vec<TrackId>) = wanted.iter().partition(|t| lost(t).is_some());
        let mut said: Vec<String> = Vec::new();
        for (track, why) in &live {
            if self.freezes.live.get(track) != Some(why) {
                let name = self.track_name(*track);
                said.push(format!("“{name}” is frozen, but {why}: it plays live until it is frozen again or unfrozen"));
            }
        }
        if self.freezes.printing.as_ref() != Some(&wanted) || self.freezes.printed != printed {
            for track in &gone {
                let why = lost(track).unwrap_or_default();
                said.push(format!("the printed audio of “{}” cannot be read ({why}): it plays live", self.track_name(*track)));
            }
            said.extend(self.prints_say(&heard, &printed));
        }
        if let Some(store) = self.store().cloned() {
            let frozen = frozen.into_iter().filter(|(t, _)| !live.contains_key(t)).map(|(_, id)| (id, store.freeze_dir()));
            let prints = printed.iter().filter_map(files).flatten().map(|id| (id, store.prints_dir()));
            for (id, dir) in frozen.chain(prints).collect::<Vec<_>>() {
                let wanted = self.media.get(id).is_none() && !self.freezes.lost.contains_key(&id);
                if wanted && self.freezes.reading.insert(id) {
                    self.loader.load(id, freeze::path(&dir, id), id.to_string(), Some(store.dir()));
                }
            }
        }
        if let Some(last) = said.pop() {
            self.message = last;
        }
        self.freezes.live = live;
        // One that can play live does so until its print is read; another is silent till then.
        let in_yet = |t: &TrackId| files(t).unwrap_or_default().iter().all(|id| self.media.get(*id).is_some());
        let ready: Vec<TrackId> = printed.iter().copied().filter(|t| in_yet(t) || !self.lacks_plugins(*t).is_empty()).collect();
        let heard = print::laid(heard, &ready);
        (self.freezes.printed, self.freezes.printing, self.freezes.old) = (printed, Some(wanted), old);
        Some(heard)
    }

    /// The tracks of `heard` that should play their print, with the plug-ins as they are here.
    fn prints_wanted(&self, heard: &Project) -> Vec<TrackId> {
        print::playing(heard, &|slot| self.plugins.why_not_rendered(slot).is_some())
    }

    /// Whether a plug-in came or went since the engine was given the project, so that other
    /// tracks should play their print. Free in a song without prints.
    pub(crate) fn prints_changed(&self) -> bool {
        let Some(printing) = &self.freezes.printing else { return false };
        let live: Vec<TrackId> = self.freezes.live.keys().copied().collect();
        self.prints_wanted(&freeze::heard(self.session.project(), &live)) != *printing
    }

    /// The document as it is heard: frozen tracks that play live, live, and printed ones that
    /// play their print frozen to it. What a render is made from.
    pub(crate) fn as_heard(&self) -> Project {
        let live: Vec<TrackId> = self.freezes.live.keys().copied().collect();
        print::laid(freeze::heard(self.session.project(), &live).into_owned(), &self.freezes.printed)
    }

    /// "3 tracks play printed audio: Surge XT and Helix Native cannot run here".
    fn prints_say(&self, heard: &Project, printed: &[TrackId]) -> Option<String> {
        let mut names: Vec<String> = Vec::new();
        let mut tracks = 0;
        for t in printed.iter().filter_map(|id| heard.track(*id)) {
            let within = freeze::within(t).into_iter().map(|(t, _)| t);
            let slots = std::iter::once(t).chain(within).flat_map(print::plugins);
            let missing: Vec<_> = slots.filter(|s| self.plugins.why_not_rendered(s).is_some()).collect();
            tracks += usize::from(!missing.is_empty());
            for slot in missing {
                if let moody_model::FxKind::Plugin { name, .. } = slot.kind
                    && !names.contains(&name)
                {
                    names.push(name);
                }
            }
        }
        let last = names.pop()?;
        let many = !names.is_empty();
        let names = if many { format!("{} and {last}", names.join(", ")) } else { last };
        let tracks = if tracks == 1 { "1 track plays".into() } else { format!("{tracks} tracks play") };
        Some(format!("{tracks} printed audio: {names} {} not here", if many { "are" } else { "is" }))
    }

    /// How the header of `track` shows its print, where it has one; not while it is frozen.
    pub fn print_state(&self, track: TrackId) -> Option<PrintState> {
        let t = self.session.project().track(track).filter(|t| t.props.print.is_some())?;
        if self.snowflake_of(t.id) || self.frozen_in(track).is_some() {
            return None;
        }
        Some(match (self.freezes.printed.contains(&track), self.freezes.old.contains(&track)) {
            (true, false) => PrintState::Plays,
            (true, true) => PrintState::PlaysOld,
            (false, _) => PrintState::Waits,
        })
    }

    /// The plug-ins of `track` that cannot run here, by name.
    fn lacks_plugins(&self, track: TrackId) -> Vec<String> {
        let slots = self.session.project().track(track).map(print::plugins).unwrap_or_default();
        let missing = slots.into_iter().filter(|s| self.plugins.why_not_rendered(s).is_some());
        missing.filter_map(|s| if let moody_model::FxKind::Plugin { name, .. } = s.kind { Some(name) } else { None }).collect()
    }

    /// What the sign of `track`'s print says under the pointer.
    pub(crate) fn print_tip(&self, track: TrackId, state: PrintState) -> String {
        let lacks = self.lacks_plugins(track);
        let without = if lacks.is_empty() { String::new() } else { format!(": {} is not here", lacks.join(", ")) };
        let says = match state {
            PrintState::Plays => format!("Plays its printed audio{without}"),
            PrintState::PlaysOld => "Plays printed audio from before your last change: it does not have it".into(),
            PrintState::Waits if lacks.is_empty() => "Plays live. Its printed audio is here too".into(),
            PrintState::Waits => format!("Plays live, without {}", lacks.join(", ")),
        };
        format!("{says}. Click to choose")
    }

    /// The lines of the menu under that sign.
    pub(crate) fn print_lines(&self, track: TrackId) -> Vec<(MenuItem, Value)> {
        let lacks = self.lacks_plugins(track);
        let plays = self.freezes.printed.contains(&track);
        let tick = |on: bool, s: String| if on { format!("{}{s}", crate::context::TICK) } else { s };
        let line = |id, title: String, enabled| MenuItem::Action { id, title, shortcut: None, enabled };
        let live = if lacks.is_empty() { "Live".to_string() } else { format!("Live, without {}", lacks.join(", ")) };
        let old = if self.freezes.old.contains(&track) { ", from before your change" } else { "" };
        // What it would do by itself is left to itself, so that it is right on another computer too.
        let (as_live, as_print) = if lacks.is_empty() { ("auto", "print") } else { ("live", "auto") };
        let given = |plays: &str| serde_json::json!({ "track": track.to_string(), "plays": plays });
        let of = || serde_json::json!({ "track": track.to_string() });
        vec![
            (line("track.set_print", tick(!plays, live), true), given(as_live)),
            (line("track.set_print", tick(plays, format!("Its printed audio{old}")), true), given(as_print)),
            (MenuItem::Separator, Value::Null),
            (line(PRINT_AGAIN, "Print it again".into(), lacks.is_empty()), of()),
            (line("track.remove_print", "Remove the printed audio".into(), true), of()),
        ]
    }

    /// The sign of a print before the track's name: a waveform, in the accent while it plays,
    /// in the record colour when it is an old one, faint while the track plays live.
    pub(crate) fn draw_print_sign(&self, painter: &egui::Painter, rect: egui::Rect, print: PrintState, state: crate::kit::State) {
        use crate::kit::{Look, State, button};
        let t = &self.theme;
        let lifted = matches!(state, State::Hover | State::Press);
        let (fill, ink) = match print {
            PrintState::Plays => (t.accent.gamma_multiply(0.16), t.accent),
            PrintState::PlaysOld => (t.armed.gamma_multiply(0.14), t.armed),
            PrintState::Waits => (t.button, t.faint),
        };
        let edge = if lifted { t.dim } else { egui::Color32::TRANSPARENT };
        button::printed(painter, rect, Look { fill, ink: if lifted { t.text } else { ink }, edge });
    }
}

impl App {
    /// Whether the header of `track` has the snowflake before its name: it is itself frozen
    /// (not one frozen with its folder), or a freeze or a render in place of it is under
    /// way, which fills the button.
    pub(crate) fn snowflake_of(&self, track: TrackId) -> bool {
        self.is_frozen(track) || self.freezing(track).is_some() || self.in_place_progress(track).is_some()
    }

    /// What the header's right-click menu says of freezing the selected tracks, and
    /// whether the line can be chosen: frozen with a folder and armed by hand it cannot.
    pub(crate) fn freeze_line(&self) -> (String, bool) {
        let project = self.session.project();
        let selected = &self.session.view().selection.tracks;
        let tracks: Vec<&moody_model::Track> =
            project.tracks_flat().into_iter().map(|(t, _)| t).filter(|t| selected.contains(&t.id)).collect();
        let many = if tracks.len() > 1 { "s" } else { "" };
        let own: Vec<&&moody_model::Track> = tracks.iter().filter(|t| self.frozen_in(t.id).is_none()).collect();
        if let (Some(folder), true) = (tracks.first().and_then(|t| self.frozen_in(t.id)), own.is_empty()) {
            return (format!("Frozen with {folder}"), false);
        }
        if own.iter().any(|t| self.freezing(t.id).is_some() || self.in_place_progress(t.id).is_some()) {
            return ("Stop freezing".into(), true);
        }
        if !own.is_empty() && own.iter().all(|t| self.is_frozen(t.id) && !self.freezes.live.contains_key(&t.id)) {
            return (format!("Unfreeze track{many}"), true);
        }
        // One armed only by being selected is disarmed by the freeze; one armed by its R is not.
        if own.iter().any(|t| t.props.armed && !self.armed_by_selection(t.id)) {
            return ("Disarm to freeze".into(), false);
        }
        (format!("Freeze track{many}"), true)
    }

    /// The snowflake before a frozen track's name: in the frost colour on a tint of it,
    /// filling while a freeze (or, in the accent, a render in place) is under way, and
    /// edged in the record colour when the track is frozen but plays live.
    pub(crate) fn draw_freeze_button(&self, painter: &egui::Painter, rect: egui::Rect, track: TrackId, state: crate::kit::State) {
        use crate::kit::{Look, State, button};
        let t = &self.theme;
        let lifted = matches!(state, State::Hover | State::Press);
        let frost = Look {
            fill: t.frozen.gamma_multiply(0.16),
            ink: if lifted { t.text } else { t.frozen },
            edge: if lifted { t.dim } else { egui::Color32::TRANSPARENT },
        };
        // How far a job has come, in `colour`: the button fills from the left.
        let filling = |done: f32, colour: egui::Color32| {
            button::snowflake(painter, rect, Look { fill: t.button, ink: t.text, edge: frost.edge });
            let mut part = rect;
            part.set_right(rect.left() + rect.width() * done.clamp(0.0, 1.0));
            let look = Look::new(colour.gamma_multiply(0.7), t.text);
            button::snowflake(&painter.with_clip_rect(part.intersect(painter.clip_rect())), rect, look);
        };
        // A render in place shows here too (D-12), in the accent colour.
        if let Some(done) = self.in_place_progress(track) {
            return filling(done, t.accent);
        }
        match self.freeze_state(track) {
            FreezeState::Freezing(done) => filling(done, t.frozen),
            FreezeState::Thawed(_) => {
                button::snowflake(painter, rect, frost);
                button::edge(painter, rect, button::HEAD_R, t.armed);
            }
            // One frozen with its folder has no snowflake: it is unfrozen there.
            FreezeState::Frozen | FreezeState::Live | FreezeState::With(_) => button::snowflake(painter, rect, frost),
        }
    }
}
