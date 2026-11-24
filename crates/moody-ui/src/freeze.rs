//! Freezing tracks from the window (T-7). A freeze is a render of the track alone
//! (`moody_engine::freeze::job`) in the background, with the plug-ins' own offline
//! instances, as any render; meanwhile the track plays live and can still be edited.
//! When the file is written it is read in the background too, and only then does the
//! track become frozen, one undo step: from that frame it plays the file and its plug-ins
//! go. A track changed while it was frozen is not frozen, and the file goes.
//!
//! A frozen track whose file is lost or unreadable, or no longer fits it, plays live (its
//! plug-ins load again) and says so in its header and the status line: freezing it again
//! or unfreezing it settles it.

use crate::app::App;
use crate::loader::Loaded;
use eframe::egui;
use moody_engine::freeze;
use moody_engine::render::Outcome;
use moody_model::{Freeze, Op, Project, SourceId, TrackId, TrackProps};
use moody_plugins::RenderTask;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

/// A freeze under way: rendering, then reading the file it wrote.
pub(crate) struct Freezing {
    pub track: TrackId,
    id: SourceId,
    /// The track as it was when the freeze began.
    key: String,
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
}

/// How a track's freeze button shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum FreezeState {
    Live,
    /// Being frozen, this far (0 to 1).
    Freezing(f32),
    Frozen,
    /// Frozen, but playing live, with why.
    Thawed(String),
}

impl App {
    /// The freeze commands: `track.freeze`, `track.toggle_freeze` (the header's button)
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
        match id {
            "track.freeze" => tracks.into_iter().for_each(|t| self.start_freeze(t)),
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
                    todo.into_iter().for_each(|t| self.start_freeze(t));
                }
            }
        }
    }

    fn is_frozen(&self, track: TrackId) -> bool {
        self.session.project().track(track).is_some_and(|t| t.props.freeze.is_some())
    }

    fn freezing(&self, track: TrackId) -> Option<&Freezing> {
        self.freezes.jobs.iter().find(|j| j.track == track)
    }

    /// How the freeze button of `track` shows it.
    pub fn freeze_state(&self, track: TrackId) -> FreezeState {
        if let Some(job) = self.freezing(track) {
            return FreezeState::Freezing(job.task.as_ref().map_or(1.0, |t| t.fraction() as f32));
        }
        match (self.is_frozen(track), self.freezes.live.get(&track)) {
            (true, Some(why)) => FreezeState::Thawed(why.clone()),
            (true, None) => FreezeState::Frozen,
            (false, _) => FreezeState::Live,
        }
    }

    /// Starts freezing `track` from the project as it is now, its plug-ins with the
    /// settings they have now.
    fn start_freeze(&mut self, track: TrackId) {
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
        self.disarm_selected(track);
        if let Some(why) = freeze::refusal(self.session.project(), track) {
            self.message = why;
            return;
        }
        let Some(store) = self.ensure_store() else { return };
        self.store_plugin_states();
        let project = self.session.project();
        let Some(t) = project.track(track) else { return };
        let key = freeze::key(project, t);
        let id = SourceId::new();
        // The rate it plays at, so that it plays back without a resampler.
        let rate = self.engine.rate().or(project.record_rate).unwrap_or(48_000);
        match freeze::job(project, track, id, &store.freeze_dir(), rate, &self.media) {
            Ok(job) => {
                let task = RenderTask::start(&self.plugins, job, true);
                self.freezes.jobs.push(Freezing { track, id, key, task: Some(task) });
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
                        let _ = std::fs::remove_file(freeze::path(&store.freeze_dir(), job.id));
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
                let outcome = task.results().first().cloned().flatten().map(|r| (r.outcome, r.path));
                ended.push((n, outcome));
            }
        }
        for (n, outcome) in ended.into_iter().rev() {
            let name = self.track_name(self.freezes.jobs[n].track);
            match outcome {
                Some((Outcome::Wrote, path)) => {
                    let job = &mut self.freezes.jobs[n];
                    job.task = None;
                    self.freezes.reading.insert(job.id);
                    self.loader.load(job.id, path, job.id.to_string());
                }
                Some((Outcome::Failed(why), _)) => {
                    self.freezes.jobs.remove(n);
                    self.message = format!("“{name}” is not frozen: {why}");
                }
                Some((Outcome::Cancelled, _)) | None => {
                    self.freezes.jobs.remove(n);
                    self.message = format!("Freezing “{name}” cancelled");
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(50));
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
        let job = self.freezes.jobs.iter().position(|j| j.id == id && j.task.is_none()).map(|n| self.freezes.jobs.remove(n));
        match loaded.result {
            Ok((mut audio, peaks)) => {
                freeze::trim(&mut audio);
                self.media.insert(id, audio);
                self.peaks.insert(id, peaks);
                self.freezes.lost.remove(&id);
                self.synced = None;
            }
            Err(why) => {
                if job.is_none() {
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
        let fits = self.media.get(job.id).is_some() && now.is_some_and(|t| freeze::key(project, t) == job.key);
        let frozen = now.is_some_and(|t| t.props.freeze.is_some()) && !self.freezes.live.contains_key(&job.track);
        if !fits || frozen {
            if let Some(store) = self.store() {
                let _ = std::fs::remove_file(freeze::path(&store.freeze_dir(), job.id));
            }
            if now.is_some() && !fits {
                self.message = format!("“{name}” changed while it was being frozen: it is not frozen");
            }
            return;
        }
        let props = TrackProps { freeze: Some(Freeze { id: job.id, key: job.key }), ..now.expect("checked").props.clone() };
        let title = format!("Freeze “{name}”");
        if let Err(e) = self.session.edit(&title, |t| t.apply(Op::SetTrack { id: job.track, props })) {
            self.message = e.to_string();
        }
    }

    /// The project as the engine should play it: a frozen track whose file is lost or no
    /// longer fits plays live. Starts reading the frozen files that are not in yet, and
    /// says once which tracks play live and why.
    pub(crate) fn heard_project(&mut self) -> Option<Project> {
        let project = self.session.project();
        let frozen: Vec<(TrackId, SourceId)> =
            project.all_tracks().iter().filter_map(|t| Some((t.id, t.props.freeze.as_ref()?.id))).collect();
        if frozen.is_empty() {
            self.freezes.live.clear();
            return None;
        }
        let mut live: BTreeMap<TrackId, String> = freeze::stale(project).into_iter().collect();
        for (track, id) in &frozen {
            if let Some(why) = self.freezes.lost.get(id) {
                live.entry(*track).or_insert_with(|| format!("its frozen audio cannot be read ({why})"));
            }
        }
        if let Some(dir) = self.store().map(|s| s.freeze_dir()) {
            for (track, id) in &frozen {
                let wanted = self.media.get(*id).is_none() && !self.freezes.lost.contains_key(id);
                if wanted && !live.contains_key(track) && self.freezes.reading.insert(*id) {
                    self.loader.load(*id, freeze::path(&dir, *id), id.to_string());
                }
            }
        }
        for (track, why) in &live {
            if self.freezes.live.get(track) != Some(why) {
                let name = self.track_name(*track);
                self.message = format!("“{name}” is frozen, but {why}: it plays live until it is frozen again or unfrozen");
            }
        }
        let ids: Vec<TrackId> = live.keys().copied().collect();
        self.freezes.live = live;
        Some(freeze::heard(self.session.project(), &ids).into_owned())
    }
}

impl App {
    /// The freeze button of a track's header: "F" as the other buttons are lettered, lit in
    /// the frost colour when frozen, filling with it while it freezes, and edged in the
    /// record colour when it is frozen but plays live.
    pub(crate) fn draw_freeze_button(
        &self,
        painter: &egui::Painter,
        button: egui::Rect,
        track: TrackId,
        quiet: egui::Color32,
        state: crate::widgets::State,
    ) {
        let t = &self.theme;
        let font = egui::FontId::proportional(10.0);
        // A render in place shows here too (D-12), in the accent colour.
        if let Some(done) = self.in_place_progress(track) {
            painter.rect_filled(button, 3.0, quiet);
            let mut part = button;
            part.set_right(button.left() + button.width() * done.clamp(0.0, 1.0));
            painter.with_clip_rect(part).rect_filled(button, 3.0, t.accent.gamma_multiply(0.7));
            painter.text(button.center(), egui::Align2::CENTER_CENTER, "F", font, t.text);
            return;
        }
        let (fill, ink) = match self.freeze_state(track) {
            // As the header's other lettered buttons: quiet, lifted by the pointer, and
            // filled with its own colour when it is on.
            FreezeState::Live => {
                let look = t.letter_button(state, None);
                (look.fill, look.ink)
            }
            FreezeState::Frozen => {
                let look = t.letter_button(state, Some(t.frozen));
                (look.fill, look.ink)
            }
            FreezeState::Freezing(done) => {
                painter.rect_filled(button, 3.0, quiet);
                let mut part = button;
                part.set_right(button.left() + button.width() * done.clamp(0.0, 1.0));
                painter.with_clip_rect(part).rect_filled(button, 3.0, t.frozen.gamma_multiply(0.7));
                (egui::Color32::TRANSPARENT, t.text)
            }
            FreezeState::Thawed(_) => {
                painter.rect_filled(button, 3.0, quiet);
                painter.rect_stroke(button, 3.0, egui::Stroke::new(1.0, t.armed), egui::StrokeKind::Inside);
                (egui::Color32::TRANSPARENT, t.frozen)
            }
        };
        if fill != egui::Color32::TRANSPARENT {
            painter.rect_filled(button, 4.0, fill);
        }
        painter.text(button.center(), egui::Align2::CENTER_CENTER, "F", font, ink);
    }
}
