//! The Render panel (N-1, N-2; DESIGN §13), in the lower zone with `⌘3`: the matrix of
//! sources (the master, then the track tree) over ranges (the song, the selection, each
//! section), every tick a file; how the files are made; their names as the pattern gives
//! them, before anything is written; presets; and the jobs, each with its progress, a way
//! to stop it and, once done, its files with a way to show each in the Finder.
//!
//! What is ticked and set here is view state: it is not the document, not undone, and a
//! preset is how it is kept. Rendering runs in the background (`RenderTask`) from a
//! snapshot of the project, so nothing here waits for it and edits made meanwhile do not
//! change it. Everything the panel starts is a command, so the palette, the menus and keys
//! reach it too.

use crate::app::App;
use crate::field::TextField;
use crate::mixer::{LOWER_H, Lower};
use crate::palette::Choice;
use crate::scroll::Spans;
use crate::theme::tint;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use moody_engine::render::{
    Channels, Depth, FileResult, Format, Job, Outcome, Place, Planned, Preset, RATES, RangeSpec, Scope, Settings, SourceSpec,
    file_names, global_presets_dir, output_dir, presets_in, project_presets_dir, today,
};
pub use moody_engine::render::{Range, Source};
use moody_model::TrackId;
use moody_plugins::RenderTask;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

const GRIP_H: f32 = 5.0;
const PAD: f32 = 8.0;
const GAP: f32 = 6.0;
const ROW_H: f32 = 22.0;
const HEAD_H: f32 = 26.0;
const NAME_W: f32 = 180.0;
const COLUMN_W: f32 = 84.0;
const TICK: f32 = 14.0;
const INDENT: f32 = 12.0;
const SETTINGS_W: f32 = 300.0;
const LABEL_W: f32 = 62.0;
const OUTPUT_W: f32 = 360.0;
const BUTTON_H: f32 = 18.0;
const LINE_H: f32 = 18.0;
const BAR_H: f32 = 6.0;
/// How long between two presses still makes a double click.
const DOUBLE_CLICK: f64 = 0.5;
/// How many finished jobs stay listed.
const KEEP_JOBS: usize = 4;

/// What a button of the settings sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    Format(Format),
    Bits(Depth),
    Rate(Option<u32>),
    Dither(Option<bool>),
    TailAuto,
    Through(bool),
    Channels(Channels),
}

/// A field typed into in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Pattern,
    Tail,
}

/// A job started from the panel or a command.
pub(crate) struct JobView {
    pub label: String,
    pub task: RenderTask,
    /// Files that could not even start (no selection, an empty song), with why.
    pub early: Vec<FileResult>,
    /// Said in the status line when it ended.
    told: bool,
}

impl JobView {
    /// How each file ended so far: those that could not start, then the job's.
    pub fn results(&self) -> Vec<FileResult> {
        self.early.iter().cloned().chain(self.task.results().iter().flatten().cloned()).collect()
    }

    pub fn files(&self) -> usize {
        self.early.len() + self.task.files().len()
    }
}

/// The panel's state: view state, kept for the session.
pub(crate) struct RenderPanel {
    pub ticks: BTreeSet<(Source, Range)>,
    pub settings: Settings,
    /// The preset last loaded or saved.
    pub preset: Option<String>,
    pub editing: Option<(Field, TextField)>,
    pub jobs: Vec<JobView>,
    /// Where the zone was drawn last frame.
    pub zone: Rect,
    window_h: f32,
    scroll: egui::Vec2,
    /// How far the list of jobs, and of the names to be written, are scrolled.
    jobs_scroll: f32,
    preview_scroll: f32,
    settings_scroll: f32,
    /// The zone's top edge being dragged: where the press was and the height then.
    grip: Option<(f32, f32)>,
    grip_click: Option<f64>,
    /// A button that opens the palette, pressed: it opens on the release, as the palette
    /// closes on a press outside it.
    asking: Option<(&'static str, Rect)>,
    /// The files asked to be shown in the Finder, latest last.
    pub revealed: Vec<PathBuf>,
}

impl Default for RenderPanel {
    fn default() -> Self {
        RenderPanel {
            ticks: [(Source::Master, Range::Song)].into(),
            settings: Settings::default(),
            preset: None,
            editing: None,
            jobs: Vec::new(),
            zone: Rect::NOTHING,
            window_h: 900.0,
            scroll: egui::Vec2::ZERO,
            jobs_scroll: 0.0,
            preview_scroll: 0.0,
            settings_scroll: 0.0,
            grip: None,
            grip_click: None,
            asking: None,
            revealed: Vec::new(),
        }
    }
}

/// Where the panel's parts are, for drawing, the pointer, and tests.
#[derive(Clone, Debug)]
pub struct RenderLayout {
    pub zone: Rect,
    pub grip: Rect,
    /// The matrix: its area, each column's head and each row's name, then the ticks.
    pub matrix: Rect,
    pub columns: Vec<(Range, Rect)>,
    pub rows: Vec<(Source, usize, Rect)>,
    pub cells: Vec<((Source, Range), Rect)>,
    /// The settings and how tall their rows are together: those that do not fit scroll.
    pub settings: Rect,
    pub settings_h: f32,
    pub buttons: Vec<(Control, Rect)>,
    pub fields: Vec<(Field, Rect)>,
    pub load: Rect,
    pub save: Rect,
    pub output: Rect,
    pub render: Rect,
    /// The names of the files that will be written: the folder's line on top, then a line
    /// per name in sight (by its place in `render_preview`) within `names_area`, where they
    /// scroll; `names_h` is how tall they are all together.
    pub preview: Rect,
    pub names: Vec<(usize, Rect)>,
    pub names_area: Rect,
    pub names_h: f32,
    /// Where the jobs are, where their lines scroll, and how tall those are together.
    pub jobs_area: Rect,
    pub jobs_list: Rect,
    pub jobs_h: f32,
    /// Each job, newest first: its head with the bar, and its cancel while it runs;
    /// nothing for a head scrolled out of sight.
    pub jobs: Vec<(Rect, Option<Rect>)>,
    /// The lines in sight of the jobs: the job (in the order they began), the file (None
    /// for its head) and where.
    pub job_lines: Vec<(usize, Option<usize>, Rect)>,
    /// The files written in sight, with the place to click to show each in the Finder.
    pub files: Vec<(PathBuf, Rect)>,
}

impl RenderLayout {
    fn empty(zone: Rect) -> Self {
        let none = Rect::NOTHING;
        RenderLayout {
            zone,
            grip: none,
            matrix: none,
            columns: Vec::new(),
            rows: Vec::new(),
            cells: Vec::new(),
            settings: none,
            settings_h: 0.0,
            buttons: Vec::new(),
            fields: Vec::new(),
            load: none,
            save: none,
            output: none,
            render: none,
            preview: none,
            names: Vec::new(),
            names_area: none,
            names_h: 0.0,
            jobs_area: none,
            jobs_list: none,
            jobs_h: 0.0,
            jobs: Vec::new(),
            job_lines: Vec::new(),
            files: Vec::new(),
        }
    }

    pub fn cell(&self, source: Source, range: Range) -> Option<Rect> {
        self.cells.iter().find(|(c, _)| *c == (source, range)).map(|(_, r)| *r)
    }

    pub fn button(&self, control: Control) -> Option<Rect> {
        self.buttons.iter().find(|(c, _)| *c == control).map(|(_, r)| *r)
    }

    pub fn field(&self, field: Field) -> Option<Rect> {
        self.fields.iter().find(|(f, _)| *f == field).map(|(_, r)| *r)
    }

    pub fn row(&self, source: Source) -> Option<Rect> {
        self.rows.iter().find(|(s, ..)| *s == source).map(|(_, _, r)| *r)
    }

    pub fn column(&self, range: Range) -> Option<Rect> {
        self.columns.iter().find(|(r, _)| *r == range).map(|(_, r)| *r)
    }
}

/// The rows of the settings: a label and its buttons.
fn setting_rows(settings: &Settings) -> Vec<(&'static str, Vec<(Control, String)>)> {
    let format = Format::ALL.into_iter().map(|f| (Control::Format(f), f.title().to_string())).collect();
    let bits = Depth::ALL
        .into_iter()
        .filter(|d| settings.format.depths().contains(d))
        .map(|d| (Control::Bits(d), if d == Depth::Float32 { "32 float".into() } else { d.bits().to_string() }))
        .collect();
    let rate_text = |r: u32| if r.is_multiple_of(1000) { format!("{}k", r / 1000) } else { format!("{}k", r as f64 / 1000.0) };
    let rate = std::iter::once((Control::Rate(None), "Project".to_string()))
        .chain(RATES.into_iter().map(|r| (Control::Rate(Some(r)), rate_text(r))))
        .collect();
    let dither = [(None, "Auto"), (Some(true), "On"), (Some(false), "Off")]
        .into_iter()
        .map(|(d, t)| (Control::Dither(d), t.to_string()))
        .collect();
    let stems = vec![(Control::Through(false), "Before master".into()), (Control::Through(true), "Through master".into())];
    let channels =
        vec![(Control::Channels(Channels::Stereo), "Stereo".into()), (Control::Channels(Channels::Mono), "Mono".into())];
    vec![("Format", format), ("Bits", bits), ("Rate", rate), ("Dither", dither), ("Stems", stems), ("Channels", channels)]
}

/// Whether `control` is what the settings hold.
fn chosen(settings: &Settings, control: Control) -> bool {
    match control {
        Control::Format(f) => settings.format == f,
        Control::Bits(d) => settings.depth_for_format() == d,
        Control::Rate(r) => settings.rate == r,
        Control::Dither(d) => settings.dither == d,
        Control::TailAuto => settings.tail.is_none(),
        Control::Through(t) => settings.through_master == t,
        Control::Channels(c) => settings.channels == c,
    }
}

fn tail_text(tail: f64) -> String {
    let text = format!("{tail:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    format!("{text} s")
}

impl App {
    /// Where the Render panel is, while it is shown.
    pub fn render_layout(&self) -> Option<RenderLayout> {
        (self.lower == Some(Lower::Render) && self.render.zone.is_positive()).then(|| self.render_layout_in(self.render.zone))
    }

    /// Whether the lower zone shows the Render panel.
    pub fn render_shown(&self) -> bool {
        self.lower == Some(Lower::Render)
    }

    /// What is ticked in the matrix.
    pub fn render_ticks(&self) -> Vec<(Source, Range)> {
        self.render.ticks.iter().copied().collect()
    }

    /// How the panel makes its files now.
    pub fn render_settings(&self) -> &Settings {
        &self.render.settings
    }

    /// Whether a render is running.
    pub fn rendering(&self) -> bool {
        self.render.jobs.iter().any(|j| !j.task.is_done())
    }

    /// How each file of each job ended so far, oldest job first.
    pub fn render_results(&self) -> Vec<Vec<FileResult>> {
        self.render.jobs.iter().map(JobView::results).collect()
    }

    /// The files the panel asked the Finder to show.
    pub fn revealed(&self) -> &[PathBuf] {
        &self.render.revealed
    }

    /// What the scope of a render is now: the project as it is, its folder's name, the
    /// time selection and today.
    fn render_scope<'a>(&'a self, name: &'a str, date: &'a str) -> Scope<'a> {
        let rate = self.session.project().record_rate.or(self.engine.rate()).unwrap_or(48_000);
        let view = self.session.view();
        Scope { project: self.session.project(), composition: view.composition, selection: view.range, name, date, rate }
    }

    /// The project's name as `{project}` gives it: its folder's, or "Untitled" before it has one.
    fn project_name(&self) -> String {
        self.store().map_or_else(|| "Untitled".to_string(), |s| s.name())
    }

    /// The ticked cells in the matrix's order: sources down, ranges across.
    fn ticked(&self) -> Vec<(Source, Range)> {
        let scope = self.render_scope("", "");
        let ranges = scope.ranges();
        let mut out = Vec::new();
        for (source, _) in scope.sources() {
            for range in &ranges {
                if self.render.ticks.contains(&(source, *range)) {
                    out.push((source, *range));
                }
            }
        }
        out
    }

    /// The files the ticks would write now, as names, or why one cannot be: what the panel
    /// shows before anything is written.
    pub fn render_preview(&self) -> Vec<Result<String, String>> {
        let (name, date) = (self.project_name(), today());
        let scope = self.render_scope(&name, &date);
        let folder = self.render_folder();
        let cells = self.ticked();
        file_names(&scope, &self.render.settings, &cells, &folder)
            .into_iter()
            .zip(&cells)
            .map(|(planned, (source, range))| {
                planned.map(|p| p.name).map_err(|why| {
                    let what = format!(
                        "{} · {}",
                        scope.source_name(*source).unwrap_or_default(),
                        scope.range_name(*range).unwrap_or_default()
                    );
                    format!("{what}: {why}")
                })
            })
            .collect()
    }

    /// Where the files go: the settings' folder in the project's, or for an idea not
    /// saved yet, in the folder it will get.
    fn render_folder(&self) -> PathBuf {
        let dir = self.store().map_or_else(|| PathBuf::from("."), |s| s.dir().to_path_buf());
        output_dir(&self.render.settings, &dir)
    }

    /// The presets there are, built in, global and the project's, and what in their files
    /// could not be read.
    pub fn render_presets(&self) -> (Vec<Preset>, Vec<String>) {
        let global = global_presets_dir(&self.config_dir());
        let mut dirs = vec![(global.as_path(), Place::Global)];
        let project = self.store().map(|s| project_presets_dir(s.dir()));
        if let Some(project) = &project {
            dirs.push((project.as_path(), Place::Project));
        }
        presets_in(&dirs)
    }

    /// The palette's choices for an argument of a render command.
    pub(crate) fn render_choices(&self, id: &str, param: &str) -> Option<Vec<Choice>> {
        match (id, param) {
            ("render.preset" | "render.load_preset", "preset") => {
                let (presets, _) = self.render_presets();
                let place = |p: Place| match p {
                    Place::Builtin => "built in",
                    Place::Global => "every project",
                    Place::Project => "this project",
                };
                Some(
                    presets
                        .iter()
                        .map(|p| Choice { title: p.name.clone(), note: place(p.place).into(), value: p.name.clone() })
                        .collect(),
                )
            }
            _ => None,
        }
    }

    /// Runs a command of the Render panel.
    pub(crate) fn render_command(&mut self, id: &str, args: &Value) {
        match id {
            "render.panel" => self.toggle_lower(Lower::Render),
            "render.start" => {
                let cells = self.ticked();
                if cells.is_empty() {
                    self.message = "nothing is ticked to render".into();
                    return;
                }
                let label = self.render.preset.clone().unwrap_or_else(|| "Render".into());
                self.start_render(label, cells, self.render.settings.clone());
            }
            "render.master" => {
                self.start_render("Master".into(), vec![(Source::Master, Range::Song)], self.render.settings.clone());
            }
            "render.selected_stems" => {
                let selected = &self.session.view().selection.tracks;
                let scope = self.render_scope("", "");
                let cells: Vec<(Source, Range)> = scope
                    .sources()
                    .into_iter()
                    .filter(|(s, _)| matches!(s, Source::Track(id) if selected.contains(id)))
                    .map(|(s, _)| (s, Range::Song))
                    .collect();
                if cells.is_empty() {
                    self.message = "select the tracks to render stems of".into();
                    return;
                }
                self.start_render("Stems of selected tracks".into(), cells, self.render.settings.clone());
            }
            "render.preset" | "render.load_preset" => {
                let name = args["preset"].as_str().unwrap_or_default();
                let (presets, _) = self.render_presets();
                let Some(preset) = presets.into_iter().find(|p| p.name.eq_ignore_ascii_case(name.trim())) else {
                    self.message = format!("there is no render preset \"{name}\"");
                    return;
                };
                let cells = match preset.cells_in(&self.render_scope("", "")) {
                    Ok(cells) => cells,
                    Err(why) => {
                        self.message = format!("{}: {why}", preset.name);
                        return;
                    }
                };
                if id == "render.preset" {
                    self.start_render(preset.name.clone(), cells, preset.settings);
                } else {
                    self.render.ticks = cells.into_iter().collect();
                    self.render.settings = preset.settings;
                    self.render.preset = Some(preset.name.clone());
                    self.message = format!("render preset \"{}\" loaded", preset.name);
                }
            }
            "render.save_preset" => self.save_render_preset(args),
            "render.cancel" => {
                for job in &mut self.render.jobs {
                    job.task.cancel();
                }
            }
            "render.reveal" => {
                let Some(path) = args["path"].as_str().map(PathBuf::from) else { return };
                self.reveal(path);
            }
            _ => {}
        }
    }

    /// Saves what is ticked and set as a preset: by what the ticks are, so that it serves
    /// other projects (every top-level track is "all-stems", every section "sections").
    fn save_render_preset(&mut self, args: &Value) {
        let name = args["name"].as_str().unwrap_or_default().trim().to_string();
        let global = args["global"].as_bool().unwrap_or(false);
        let dir = match (global, self.ensure_store()) {
            (true, _) => global_presets_dir(&self.config_dir()),
            (false, Some(store)) => project_presets_dir(store.dir()),
            (false, None) => return,
        };
        let ticked = self.ticked();
        if ticked.is_empty() {
            self.message = "a preset keeps what is ticked: tick something first".into();
            return;
        }
        let scope = self.render_scope("", "");
        let composition = self.session.project().composition(scope.composition);
        let top: Vec<Source> = composition.map(|c| c.tracks.iter().map(|t| Source::Track(t.id)).collect()).unwrap_or_default();
        let sections: Vec<Range> = scope.ranges().into_iter().filter(|r| matches!(r, Range::Section(_))).collect();
        let source_spec = |s: Source| match s {
            Source::Master => SourceSpec::Master,
            Source::Track(_) => SourceSpec::Track(scope.source_name(s).unwrap_or_default()),
        };
        let range_spec = |r: Range| match r {
            Range::Song => RangeSpec::Song,
            Range::Selection => RangeSpec::Selection,
            Range::Section(_) => RangeSpec::Section(scope.range_name(r).unwrap_or_default()),
        };
        // A product of sources and ranges is written as one; anything else cell by cell.
        let sources: Vec<Source> = ticked.iter().map(|c| c.0).fold(Vec::new(), |mut v, s| {
            if !v.contains(&s) {
                v.push(s);
            }
            v
        });
        let ranges: Vec<Range> = ticked.iter().map(|c| c.1).fold(Vec::new(), |mut v, r| {
            if !v.contains(&r) {
                v.push(r);
            }
            v
        });
        let product = sources.len() * ranges.len() == ticked.len();
        let mut preset = Preset {
            name: name.clone(),
            place: if global { Place::Global } else { Place::Project },
            settings: self.render.settings.clone(),
            sources: Vec::new(),
            ranges: Vec::new(),
            cells: Vec::new(),
        };
        if product {
            let tracks: Vec<Source> = sources.iter().copied().filter(|s| *s != Source::Master).collect();
            if sources.contains(&Source::Master) {
                preset.sources.push(SourceSpec::Master);
            }
            if !top.is_empty() && tracks == top {
                preset.sources.push(SourceSpec::AllStems);
            } else {
                preset.sources.extend(tracks.into_iter().map(source_spec));
            }
            let named: Vec<Range> = ranges.iter().copied().filter(|r| !matches!(r, Range::Section(_))).collect();
            preset.ranges.extend(named.into_iter().map(range_spec));
            let chosen: Vec<Range> = ranges.iter().copied().filter(|r| matches!(r, Range::Section(_))).collect();
            if !sections.is_empty() && chosen == sections {
                preset.ranges.push(RangeSpec::Sections);
            } else {
                preset.ranges.extend(chosen.into_iter().map(range_spec));
            }
        } else {
            preset.cells = ticked.iter().map(|(s, r)| (source_spec(*s), range_spec(*r))).collect();
        }
        match preset.save(&dir) {
            Ok(path) => {
                self.render.preset = Some(name);
                self.message = format!("render preset saved: {}", path.display());
            }
            Err(why) => self.message = why,
        }
    }

    /// Starts a job of `cells` with `settings`, from the project as it is now. The panel
    /// opens to show it.
    pub(crate) fn start_render(&mut self, label: String, cells: Vec<(Source, Range)>, settings: Settings) {
        if self.loading() > 0 {
            self.message = "audio files are still loading: render when they are in".into();
            return;
        }
        let Some(store) = self.ensure_store() else { return };
        let (name, date) = (store.name(), today());
        let scope = self.render_scope(&name, &date);
        let folder = output_dir(&settings, store.dir());
        let rate = scope.rate_of(&settings);
        let mut files: Vec<Planned> = Vec::new();
        let mut early = Vec::new();
        for (planned, (source, range)) in file_names(&scope, &settings, &cells, &folder).into_iter().zip(&cells) {
            match planned {
                Ok(file) => files.push(file),
                Err(why) => {
                    let what = format!(
                        "{} · {}",
                        scope.source_name(*source).unwrap_or_default(),
                        scope.range_name(*range).unwrap_or_default()
                    );
                    early.push(FileResult { name: what, path: PathBuf::new(), outcome: Outcome::Failed(why) });
                }
            }
        }
        // A frozen track whose file is lost renders live, as it plays.
        let live: Vec<_> = self.freezes.live.keys().copied().collect();
        let job = Job {
            project: moody_engine::freeze::heard(self.session.project(), &live).into_owned(),
            composition: scope.composition,
            media: self.media.clone(),
            settings,
            rate,
            files,
        };
        let task = RenderTask::start(&self.plugins, job, false);
        self.render.jobs.push(JobView { label, task, early, told: false });
        // The oldest finished ones make room.
        while self.render.jobs.len() > KEEP_JOBS {
            match self.render.jobs.iter().position(|j| j.task.is_done()) {
                Some(n) => drop(self.render.jobs.remove(n)),
                None => break,
            }
        }
        if self.lower != Some(Lower::Render) {
            self.toggle_lower(Lower::Render);
        }
    }

    /// Each frame: moves the jobs on, a plug-in phase only in a frame the playing plug-ins
    /// have none, and says when one is done.
    pub(crate) fn tick_renders(&mut self, ctx: &egui::Context) {
        if self.render.jobs.is_empty() {
            return;
        }
        let may_load = self.plugins.loading().is_none();
        let mut active = false;
        for job in &mut self.render.jobs {
            if job.task.is_done() {
                continue;
            }
            job.task.tick(may_load);
            active |= !job.task.is_done();
        }
        for job in self.render.jobs.iter_mut().filter(|j| j.task.is_done() && !j.told) {
            job.told = true;
            let results = job.results();
            let wrote = results.iter().filter(|r| r.outcome == Outcome::Wrote).count();
            let s = |n: usize| if n == 1 { "" } else { "s" };
            self.message = match results.len() - wrote {
                0 => format!("{}: rendered {wrote} file{}", job.label, s(wrote)),
                not => format!("{}: rendered {wrote} file{}, {not} not", job.label, s(wrote)),
            };
            if let Some(missing) = job.task.missing().first() {
                self.message = format!("{} · {missing}", self.message);
            }
        }
        if active {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    /// Shows a rendered file in the Finder; in tests it is only noted.
    fn reveal(&mut self, path: PathBuf) {
        if self.finder {
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("open").arg("-R").arg(&path).spawn();
        }
        self.render.revealed.push(path);
    }

    /// While a field of the panel is typed into, all typing goes to it.
    pub(crate) fn render_input(&mut self, events: &[egui::Event]) {
        for event in events {
            let Some((_, text)) = &mut self.render.editing else { return };
            match event {
                egui::Event::Text(t) | egui::Event::Paste(t) => text.insert(t),
                egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => match physical_key.unwrap_or(*key) {
                    egui::Key::Enter => self.finish_render_edit(true),
                    egui::Key::Escape => self.finish_render_edit(false),
                    key => {
                        text.key(key, *modifiers);
                    }
                },
                _ => {}
            }
        }
    }

    /// Ends the typing in a field: what was typed is taken when `keep` and it reads.
    pub(crate) fn finish_render_edit(&mut self, keep: bool) {
        let Some((field, text)) = self.render.editing.take() else { return };
        if !keep {
            return;
        }
        let typed = text.text().trim();
        match field {
            Field::Pattern if typed.is_empty() => self.message = "a name pattern cannot be empty".into(),
            Field::Pattern => self.render.settings.pattern = typed.to_string(),
            Field::Tail => {
                let number = typed.trim_end_matches('s').trim().replace(',', ".");
                match number.parse::<f64>() {
                    Ok(t) if t.is_finite() && (0.0..=600.0).contains(&t) => self.render.settings.tail = Some(t),
                    _ if typed.eq_ignore_ascii_case("auto") || typed.is_empty() => self.render.settings.tail = None,
                    _ => self.message = format!("not a tail: \"{typed}\" (seconds, or auto)"),
                }
            }
        }
    }

    /// Escape: ends a drag of the zone's edge as it began. Whether it did.
    pub(crate) fn render_escape(&mut self) -> bool {
        match self.render.grip.take() {
            Some((_, base)) => {
                self.lower_h = base;
                true
            }
            None => false,
        }
    }

    fn render_layout_in(&self, zone: Rect) -> RenderLayout {
        let mut out = RenderLayout::empty(zone);
        out.grip = Rect::from_min_max(zone.min, pos2(zone.right(), zone.top() + GRIP_H));
        let inner = Rect::from_min_max(zone.min + vec2(PAD, GRIP_H + PAD - 2.0), zone.max - vec2(PAD, PAD));
        let output = Rect::from_min_max(pos2(inner.right() - OUTPUT_W, inner.top()), inner.max);
        let settings =
            Rect::from_min_max(pos2(output.left() - GAP - SETTINGS_W, inner.top()), pos2(output.left() - GAP, inner.bottom()));
        let matrix = Rect::from_min_max(inner.min, pos2(settings.left() - GAP, inner.bottom()));
        (out.matrix, out.settings, out.output) = (matrix, settings, output);

        // The matrix: column heads along the top, row names down the left.
        let scope = self.render_scope("", "");
        let body_top = matrix.top() + HEAD_H;
        // Whole rows and columns only: one an edge would cut is left out.
        let (sx, sy) = (self.render.scroll.x, self.render.scroll.y);
        let ranges = scope.ranges();
        let across = Spans::stacked(std::iter::repeat_n(COLUMN_W, ranges.len()), 0.0, 0.0);
        for (range, at) in ranges.into_iter().zip(across.place(matrix.width() - NAME_W, sx)) {
            let Some(at) = at else { continue };
            let x = matrix.left() + NAME_W + at;
            out.columns.push((range, Rect::from_min_size(pos2(x, matrix.top()), vec2(COLUMN_W, HEAD_H))));
        }
        let sources = scope.sources();
        let down = Spans::stacked(std::iter::repeat_n(ROW_H, sources.len()), 0.0, 0.0);
        for ((source, depth), at) in sources.into_iter().zip(down.place(matrix.height() - HEAD_H, sy)) {
            let Some(at) = at else { continue };
            let y = body_top + at;
            out.rows.push((source, depth, Rect::from_min_size(pos2(matrix.left(), y), vec2(NAME_W, ROW_H))));
            for (range, head) in &out.columns {
                let centre = pos2(head.center().x, y + ROW_H * 0.5);
                out.cells.push(((source, *range), Rect::from_center_size(centre, vec2(TICK, TICK))));
            }
        }

        // The settings: a row each, the buttons sharing its width; they scroll when the
        // zone is too short for them all.
        let list = settings.shrink2(vec2(0.0, 4.0));
        let rows = setting_rows(&self.render.settings);
        let lines = Spans::stacked(std::iter::repeat_n(BUTTON_H, rows.len() + 3), 0.0, 6.0);
        let places = lines.place(list.height(), self.render.settings_scroll);
        let row = |n: usize| {
            places[n].map(|at| {
                let y = list.top() + at;
                Rect::from_min_max(pos2(settings.left() + LABEL_W, y), pos2(settings.right() - 6.0, y + BUTTON_H))
            })
        };
        for (n, (_, buttons)) in rows.iter().enumerate() {
            let Some(r) = row(n) else { continue };
            let w = (r.width() - 3.0 * (buttons.len() as f32 - 1.0)) / buttons.len() as f32;
            for (n, (control, _)) in buttons.iter().enumerate() {
                let x = r.left() + n as f32 * (w + 3.0);
                out.buttons.push((*control, Rect::from_min_size(pos2(x, r.top()), vec2(w, BUTTON_H))));
            }
        }
        if let Some(r) = row(rows.len()) {
            let auto = Rect::from_min_size(r.min, vec2(64.0, BUTTON_H));
            out.buttons.push((Control::TailAuto, auto));
            out.fields.push((Field::Tail, Rect::from_min_max(pos2(auto.right() + 3.0, r.top()), r.max)));
        }
        if let Some(r) = row(rows.len() + 1) {
            out.fields.push((Field::Pattern, r));
        }
        if let Some(r) = row(rows.len() + 2) {
            let half = (r.width() - 3.0) / 2.0;
            out.load = Rect::from_min_size(r.min, vec2(half, BUTTON_H));
            out.save = Rect::from_min_size(pos2(r.left() + half + 3.0, r.top()), vec2(half, BUTTON_H));
        }
        out.settings_h = lines.total;

        // The output: the button, the names to be written, then the jobs; each list scrolls,
        // a whole line at a time.
        let o = output.shrink2(vec2(8.0, 6.0));
        out.render = Rect::from_min_size(o.min, vec2(o.width(), 24.0));
        let jobs = self.render.jobs.len();
        let preview_bottom = if jobs == 0 { o.bottom() } else { (out.render.bottom() + 6.0 + o.height() * 0.4).min(o.bottom()) };
        out.preview = Rect::from_min_max(pos2(o.left(), out.render.bottom() + 6.0), pos2(o.right(), preview_bottom));
        // Under the line that names the folder.
        let names = Rect::from_min_max(pos2(o.left(), out.preview.top() + LINE_H - 2.0), out.preview.max);
        let count = self.render_preview().len().max(1);
        let spans = Spans::stacked(std::iter::repeat_n(LINE_H, count), 0.0, 0.0);
        for (n, at) in spans.place(names.height(), self.render.preview_scroll).into_iter().enumerate() {
            if let Some(at) = at {
                out.names.push((n, Rect::from_min_size(pos2(names.left(), names.top() + at), vec2(names.width(), LINE_H))));
            }
        }
        out.names_area = names;
        out.names_h = spans.total;
        out.jobs_area = Rect::from_min_max(pos2(output.left(), out.preview.bottom() + 4.0), output.max);
        let list = Rect::from_min_max(pos2(o.left(), out.preview.bottom() + 8.0), pos2(o.right(), output.bottom() - 4.0));
        // A line for each job's head and each of its files, newest job first.
        let mut lines: Vec<(usize, Option<usize>, f32)> = Vec::new();
        for (n, job) in self.render.jobs.iter().enumerate().rev() {
            lines.push((n, None, LINE_H + BAR_H + 6.0));
            let results = job.results().len();
            for r in 0..results {
                lines.push((n, Some(r), if r + 1 == results { LINE_H + 6.0 } else { LINE_H }));
            }
        }
        let spans = Spans::stacked(lines.iter().map(|l| l.2), 0.0, 0.0);
        out.jobs = vec![(Rect::NOTHING, None); jobs];
        for ((job, result, h), at) in lines.iter().zip(spans.place(list.height(), self.render.jobs_scroll)) {
            let Some(at) = at else { continue };
            let line = Rect::from_min_size(pos2(o.left(), list.top() + at), vec2(o.width(), *h));
            match result {
                None => {
                    let head = Rect::from_min_size(line.min, vec2(o.width(), LINE_H + BAR_H + 4.0));
                    let running = !self.render.jobs[*job].task.is_done();
                    let cancel = running
                        .then(|| Rect::from_center_size(pos2(o.right() - 7.0, head.top() + LINE_H * 0.5), vec2(14.0, 14.0)));
                    out.jobs[jobs - 1 - job] = (head, cancel);
                }
                Some(r) => {
                    let results = self.render.jobs[*job].results();
                    let result = &results[*r];
                    if result.outcome == Outcome::Wrote {
                        let reveal = Rect::from_min_size(pos2(o.right() - 48.0, line.top()), vec2(48.0, LINE_H));
                        out.files.push((result.path.clone(), reveal));
                    }
                }
            }
            out.job_lines.push((*job, *result, line));
        }
        out.jobs_list = list;
        out.jobs_h = spans.total;
        out
    }

    /// The lower zone, when it shows the Render panel: takes the pointer, then draws.
    pub(crate) fn render_panel(&mut self, ui: &mut egui::Ui) {
        // The names shown are the ones that will be written, and they come from the
        // project's folder: an idea gets its folder now, as it would at its first save.
        if self.store().is_none() {
            self.ensure_store();
        }
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::hover());
        self.render.zone = resp.rect;
        self.render.window_h = ui.ctx().content_rect().height();
        self.render_pointer(ui, resp.rect);
        let layout = self.render_layout_in(resp.rect);
        self.draw_render(&painter, &layout);
    }

    fn render_pointer(&mut self, ui: &mut egui::Ui, zone: Rect) {
        let (hover, pressed, down, released, now, events) = ui.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.time,
                i.events.clone(),
            )
        });
        let blocked = self.palette.is_some() || self.context.is_some() || self.input_menu.is_some();
        let pressed = pressed && !blocked;
        let over = hover.filter(|p| zone.contains(*p) && !blocked);
        let layout = self.render_layout_in(zone);
        if pressed && let Some((field, _)) = &self.render.editing {
            let inside = hover.is_some_and(|p| layout.field(*field).is_some_and(|r| r.contains(p)));
            if !inside {
                self.finish_render_edit(true);
            }
        }
        if let Some(p) = over.filter(|_| pressed) {
            self.render_press(p, &layout, now);
        }
        if let (true, Some(p), Some((at, base))) = (down, hover, self.render.grip) {
            let most = (self.render.window_h - 300.0).max(crate::mixer::MIN_LOWER_H);
            self.lower_h = (base + at - p.y).clamp(crate::mixer::MIN_LOWER_H, most);
        }
        if released {
            self.render.grip = None;
            if let Some((id, rect)) = self.render.asking.take()
                && hover.is_some_and(|p| rect.contains(p))
            {
                self.run_menu(id);
            }
        }
        // The wheel scrolls the list under it: the matrix down and across, the settings,
        // the names to be written, the jobs.
        if let Some(p) = over {
            let d = crate::scroll::wheel(&events);
            if layout.matrix.contains(p) {
                self.render.scroll -= d;
            } else if layout.settings.contains(p) {
                self.render.settings_scroll -= d.y;
            } else if layout.names_area.contains(p) {
                self.render.preview_scroll -= d.y;
            } else if layout.jobs_area.contains(p) {
                self.render.jobs_scroll -= d.y;
            }
        }
        let most = |total: f32, room: f32| (total - room).max(0.0);
        self.render.jobs_scroll = self.render.jobs_scroll.clamp(0.0, most(layout.jobs_h, layout.jobs_list.height()));
        self.render.preview_scroll = self.render.preview_scroll.clamp(0.0, most(layout.names_h, layout.names_area.height()));
        let settings = most(layout.settings_h, layout.settings.height() - 8.0);
        self.render.settings_scroll = self.render.settings_scroll.clamp(0.0, settings);
        let (rows, columns) = self.matrix_size();
        let matrix = layout.matrix;
        let most = vec2(most(columns, matrix.width() - NAME_W), most(rows, matrix.height() - HEAD_H));
        self.render.scroll = self.render.scroll.clamp(egui::Vec2::ZERO, most);
        let icon = if self.render.grip.is_some() || over.is_some_and(|p| layout.grip.contains(p)) {
            Some(CursorIcon::ResizeVertical)
        } else if over.is_some_and(|p| layout.fields.iter().any(|(_, r)| r.contains(p))) {
            Some(CursorIcon::Text)
        } else if over.is_some_and(|p| {
            layout.files.iter().any(|(_, r)| r.contains(p)) || layout.jobs.iter().any(|(_, c)| c.is_some_and(|c| c.contains(p)))
        }) {
            Some(CursorIcon::PointingHand)
        } else {
            None
        };
        if let Some(icon) = icon {
            ui.ctx().set_cursor_icon(icon);
        }
    }

    /// How tall all the matrix's rows are together, and how wide its columns.
    fn matrix_size(&self) -> (f32, f32) {
        let scope = self.render_scope("", "");
        (scope.sources().len() as f32 * ROW_H, scope.ranges().len() as f32 * COLUMN_W)
    }

    fn render_press(&mut self, p: Pos2, layout: &RenderLayout, now: f64) {
        if layout.grip.contains(p) {
            match self.render.grip_click.take() {
                Some(at) if now - at < DOUBLE_CLICK => self.lower_h = LOWER_H,
                _ => {
                    self.render.grip_click = Some(now);
                    self.render.grip = Some((p.y, self.lower_height(self.render.window_h)));
                }
            }
            return;
        }
        let in_matrix = layout.matrix.contains(p);
        if in_matrix && p.y > layout.matrix.top() + HEAD_H {
            // A tick, or a row's name: the whole row.
            if let Some((cell, _)) = layout.cells.iter().find(|(_, r)| r.expand(4.0).contains(p)) {
                if !self.render.ticks.remove(cell) {
                    self.render.ticks.insert(*cell);
                }
                return;
            }
            // A whole row or column: those scrolled out of sight too.
            if let Some((source, ..)) = layout.rows.iter().find(|(_, _, r)| r.contains(p)) {
                let ranges = self.render_scope("", "").ranges();
                let cells: Vec<(Source, Range)> = ranges.into_iter().map(|range| (*source, range)).collect();
                self.toggle_all(&cells);
            }
            return;
        }
        if in_matrix && let Some((range, _)) = layout.columns.iter().find(|(_, r)| r.contains(p)) {
            let sources = self.render_scope("", "").sources();
            let cells: Vec<(Source, Range)> = sources.into_iter().map(|(source, _)| (source, *range)).collect();
            self.toggle_all(&cells);
            return;
        }
        if let Some((control, _)) = layout.buttons.iter().find(|(_, r)| r.contains(p)) {
            let s = &mut self.render.settings;
            match *control {
                Control::Format(f) => {
                    s.format = f;
                    s.depth = s.depth_for_format();
                }
                Control::Bits(d) => s.depth = d,
                Control::Rate(r) => s.rate = r,
                Control::Dither(d) => s.dither = d,
                Control::TailAuto => s.tail = None,
                Control::Through(t) => s.through_master = t,
                Control::Channels(c) => s.channels = c,
            }
            return;
        }
        if let Some((field, _)) = layout.fields.iter().find(|(_, r)| r.contains(p)) {
            if self.render.editing.as_ref().is_some_and(|(f, _)| f == field) {
                return;
            }
            let text = match field {
                Field::Pattern => self.render.settings.pattern.clone(),
                Field::Tail => self.render.settings.tail.map_or_else(String::new, |t| tail_text(t).trim_end_matches(" s").into()),
            };
            self.render.editing = Some((*field, TextField::selected(text)));
            return;
        }
        if layout.load.contains(p) {
            self.render.asking = Some(("render.load_preset", layout.load));
        } else if layout.save.contains(p) {
            self.render.asking = Some(("render.save_preset", layout.save));
        } else if layout.render.contains(p) {
            self.run_command("render.start", Value::Null);
        } else if !layout.jobs_area.contains(p) {
        } else if let Some((path, _)) = layout.files.iter().find(|(_, r)| r.contains(p)) {
            self.run_command("render.reveal", json!({ "path": path.to_string_lossy() }));
        } else if let Some(n) = layout.jobs.iter().position(|(_, c)| c.is_some_and(|c| c.contains(p))) {
            // Newest first on screen.
            let index = self.render.jobs.len() - 1 - n;
            self.render.jobs[index].task.cancel();
        }
    }

    /// Ticks all of `cells`, or when they all are, none.
    fn toggle_all(&mut self, cells: &[(Source, Range)]) {
        if cells.iter().all(|c| self.render.ticks.contains(c)) {
            cells.iter().for_each(|c| {
                self.render.ticks.remove(c);
            });
        } else {
            self.render.ticks.extend(cells.iter().copied());
        }
    }

    fn draw_render(&self, painter: &Painter, layout: &RenderLayout) {
        let t = &self.theme;
        let zone = layout.zone;
        painter.rect_filled(zone, 0.0, t.bg);
        let lit = self.render.grip.is_some();
        painter.line_segment(
            [pos2(zone.left(), zone.top() + 0.5), pos2(zone.right(), zone.top() + 0.5)],
            Stroke::new(1.0, if lit { t.accent } else { t.line }),
        );
        for panel in [layout.matrix, layout.settings, layout.output] {
            painter.rect_filled(panel, 4.0, t.strip);
        }
        self.draw_matrix(painter, layout);
        self.draw_settings(painter, layout);
        self.draw_output(painter, layout);
    }

    fn draw_matrix(&self, painter: &Painter, layout: &RenderLayout) {
        let t = &self.theme;
        let m = layout.matrix;
        let small = FontId::proportional(10.0);
        let body = FontId::proportional(11.0);
        let scope = self.render_scope("", "");
        let project = self.session.project();
        let flat = project.composition(scope.composition).map(|c| c.tracks_flat()).unwrap_or_default();
        let colour_of = |id: TrackId| {
            let n = flat.iter().position(|(tr, _)| tr.id == id).unwrap_or(0);
            flat.get(n).and_then(|(tr, _)| tr.props.colour).map_or(t.tracks[n % t.tracks.len()], |c| [c.0, c.1, c.2])
        };
        let heads =
            painter.with_clip_rect(Rect::from_min_max(pos2(m.left() + NAME_W, m.top()), pos2(m.right(), m.top() + HEAD_H)));
        let names =
            painter.with_clip_rect(Rect::from_min_max(pos2(m.left(), m.top() + HEAD_H), pos2(m.left() + NAME_W, m.bottom())));
        let cells = painter.with_clip_rect(Rect::from_min_max(pos2(m.left() + NAME_W, m.top() + HEAD_H), m.max));
        let corner = Rect::from_min_size(m.min, vec2(NAME_W, HEAD_H));
        painter.text(pos2(corner.left() + 8.0, corner.center().y), Align2::LEFT_CENTER, "Source", small.clone(), t.faint);
        painter.line_segment(
            [pos2(m.left() + 4.0, m.top() + HEAD_H), pos2(m.right() - 4.0, m.top() + HEAD_H)],
            Stroke::new(1.0, t.line),
        );
        for (range, head) in &layout.columns {
            let title = scope.range_name(*range).unwrap_or_default();
            let usable = scope.span(*range).is_ok();
            if let Range::Section(id) = range {
                // A section's colour as a band under its name, as in the Sections lane.
                let sections = project.composition(scope.composition).map(|c| &c.props.sections[..]).unwrap_or_default();
                if let Some(n) = sections.iter().position(|s| s.id == *id) {
                    let [r, g, b] = self.section_colour(n, &sections[n]);
                    let band = Rect::from_min_max(
                        pos2(head.left() + 6.0, head.bottom() - 4.0),
                        pos2(head.right() - 6.0, head.bottom() - 2.0),
                    );
                    heads.rect_filled(band, 1.0, Color32::from_rgb(r, g, b));
                }
            }
            let ink = if usable { t.text } else { t.faint };
            let room = head.shrink2(vec2(4.0, 0.0));
            let mut job = egui::text::LayoutJob::simple_singleline(title, small.clone(), ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width(room.width());
            let galley = painter.layout_job(job);
            heads.galley(
                pos2(room.center().x - galley.size().x * 0.5, head.center().y - galley.size().y * 0.5 - 1.0),
                galley,
                ink,
            );
        }
        // A top-level folder's rows, its own and those under it, are tinted in its colour,
        // as its group is in the mixer.
        let mut group: Option<[u8; 3]> = None;
        let body_area = painter.with_clip_rect(Rect::from_min_max(pos2(m.left(), m.top() + HEAD_H), m.max));
        for (source, depth, row) in &layout.rows {
            let Source::Track(id) = source else { continue };
            if *depth == 0 {
                let folder = flat.iter().any(|(tr, _)| tr.id == *id && !tr.children.is_empty());
                group = folder.then(|| colour_of(*id));
            }
            if let Some(colour) = group {
                let band = Rect::from_min_max(pos2(m.left() + 3.0, row.top()), pos2(m.right() - 3.0, row.bottom()));
                body_area.rect_filled(band, 0.0, tint(colour, 0.10, t.strip));
            }
        }
        for (source, depth, row) in &layout.rows {
            let selected = matches!(source, Source::Track(id) if self.session.view().selection.tracks.contains(id));
            if selected {
                names.rect_filled(row.shrink2(vec2(2.0, 1.0)), 3.0, t.line);
            }
            let x = row.left() + 8.0 + *depth as f32 * INDENT;
            let (title, ink) = match source {
                Source::Master => ("Master".to_string(), t.text),
                Source::Track(id) => {
                    let colour = colour_of(*id);
                    let mark = Rect::from_min_size(pos2(x, row.center().y - 5.0), vec2(3.0, 10.0));
                    names.rect_filled(mark, 1.0, Color32::from_rgb(colour[0], colour[1], colour[2]));
                    (scope.source_name(*source).unwrap_or_default(), t.text)
                }
            };
            let text_x = if matches!(source, Source::Master) { x } else { x + 8.0 };
            let mut job = egui::text::LayoutJob::simple_singleline(title, body.clone(), ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width((row.right() - text_x - 6.0).max(0.0));
            let galley = painter.layout_job(job);
            names.galley(pos2(text_x, row.center().y - galley.size().y * 0.5), galley, ink);
            if matches!(source, Source::Master) {
                let y = row.bottom() - 0.5;
                cells.line_segment([pos2(m.left() + NAME_W, y), pos2(m.right() - 4.0, y)], Stroke::new(1.0, t.line));
                names.line_segment([pos2(m.left() + 4.0, y), pos2(m.left() + NAME_W, y)], Stroke::new(1.0, t.line));
            }
        }
        // How far the matrix is scrolled, when it does not fit: thin bars, as the mixer has.
        let (tall, wide) = self.matrix_size();
        let (room_w, room_h) = (m.width() - NAME_W, m.height() - HEAD_H);
        let across = Rect::from_min_max(pos2(m.left() + NAME_W, m.bottom() - 4.0), pos2(m.right() - 6.0, m.bottom() - 2.0));
        crate::scroll::draw_bar(painter, t, across, room_w, wide, self.render.scroll.x);
        let down = Rect::from_min_max(pos2(m.right() - 4.0, m.top() + HEAD_H), pos2(m.right() - 2.0, m.bottom() - 6.0));
        crate::scroll::draw_bar(painter, t, down, room_h, tall, self.render.scroll.y);
        for ((source, range), cell) in &layout.cells {
            let usable = scope.span(*range).is_ok();
            let on = self.render.ticks.contains(&(*source, *range));
            match (on, usable) {
                (true, true) => {
                    cells.rect_filled(*cell, 3.0, t.accent);
                    let c = cell.center();
                    let tick = vec![c + vec2(-3.5, 0.0), c + vec2(-1.0, 2.5), c + vec2(3.5, -2.5)];
                    cells.add(egui::Shape::line(tick, Stroke::new(1.6, t.bg)));
                }
                (true, false) => {
                    cells.rect_stroke(*cell, 3.0, Stroke::new(1.0, t.armed), StrokeKind::Inside);
                }
                (false, _) => {
                    cells.rect_stroke(*cell, 3.0, Stroke::new(1.0, if usable { t.dim } else { t.line }), StrokeKind::Inside);
                }
            }
        }
    }

    fn draw_settings(&self, painter: &Painter, layout: &RenderLayout) {
        let t = &self.theme;
        let painter = &painter.with_clip_rect(layout.settings);
        let small = FontId::proportional(10.0);
        let s = &self.render.settings;
        let label = |y: f32, text: &str| {
            painter.text(pos2(layout.settings.left() + 8.0, y), Align2::LEFT_CENTER, text, small.clone(), t.dim);
        };
        let button = |r: Rect, text: &str, on: bool| {
            painter.rect_filled(r, 3.0, if on { t.accent } else { t.line });
            let mut job =
                egui::text::LayoutJob::simple_singleline(text.to_string(), small.clone(), if on { t.bg } else { t.dim });
            job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 4.0);
            let galley = painter.layout_job(job);
            painter.galley(r.center() - galley.size() * 0.5, galley, if on { t.bg } else { t.dim });
        };
        for (title, buttons) in &setting_rows(s) {
            if let Some(first) = buttons.first().and_then(|(c, _)| layout.button(*c)) {
                label(first.center().y, title);
            }
            for (control, text) in buttons {
                if let Some(r) = layout.button(*control) {
                    button(r, text, chosen(s, *control));
                }
            }
        }
        if let Some(auto) = layout.button(Control::TailAuto) {
            label(auto.center().y, "Tail");
            button(auto, "Auto", s.tail.is_none());
        }
        let field = |f: Field, shown: String, ghost: bool| {
            let Some(r) = layout.field(f) else { return };
            let editing = self.render.editing.as_ref().filter(|(e, _)| *e == f);
            painter.rect_filled(r, 3.0, t.bg);
            painter.rect_stroke(r, 3.0, Stroke::new(1.0, if editing.is_some() { t.accent } else { t.line }), StrokeKind::Inside);
            let clip = painter.with_clip_rect(r.shrink(1.0));
            let font = FontId::proportional(11.0);
            match editing {
                Some((_, text)) => text.paint(&clip, pos2(r.left() + 5.0, r.center().y), font, t.text, t.accent, t.selection()),
                None => {
                    clip.text(
                        pos2(r.left() + 5.0, r.center().y),
                        Align2::LEFT_CENTER,
                        shown,
                        font,
                        if ghost { t.faint } else { t.text },
                    );
                }
            }
        };
        let tail = match s.tail {
            Some(tail) => (tail_text(tail), false),
            None => ("from the fx".to_string(), true),
        };
        field(Field::Tail, tail.0, tail.1);
        if let Some(r) = layout.field(Field::Pattern) {
            label(r.center().y, "Name");
        }
        field(Field::Pattern, s.pattern.clone(), false);
        if layout.load.is_positive() {
            label(layout.load.center().y, "Preset");
            let preset = self.render.preset.clone().unwrap_or_else(|| "Load…".into());
            button(layout.load, &preset, false);
            button(layout.save, "Save as…", false);
        }
        let track = Rect::from_min_max(
            pos2(layout.settings.right() - 4.0, layout.settings.top() + 4.0),
            pos2(layout.settings.right() - 2.0, layout.settings.bottom() - 4.0),
        );
        crate::scroll::draw_bar(
            painter,
            t,
            track,
            layout.settings.height() - 8.0,
            layout.settings_h,
            self.render.settings_scroll,
        );
    }

    fn draw_output(&self, painter: &Painter, layout: &RenderLayout) {
        let t = &self.theme;
        let painter = &painter.with_clip_rect(layout.output);
        let small = FontId::proportional(10.0);
        let body = FontId::proportional(11.0);
        let preview = self.render_preview();
        let ready = preview.iter().filter(|p| p.is_ok()).count();
        let s = if ready == 1 { "" } else { "s" };
        let r = layout.render;
        let can = ready > 0;
        painter.rect_filled(r, 4.0, if can { t.accent } else { t.line });
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            format!("Render {ready} file{s}"),
            body.clone(),
            if can { t.bg } else { t.faint },
        );

        // The names, as they will be written, or why a tick cannot be.
        let p = layout.preview;
        let folder = self.render_folder();
        let shown_folder = folder.file_name().map_or_else(String::new, |f| f.to_string_lossy().into_owned());
        let into = crate::scroll::fitted(painter, format!("Into {shown_folder}"), small.clone(), t.faint, p.width());
        painter.galley(pos2(p.left(), p.top() + 6.0 - into.size().y * 0.5), into, t.faint);
        for (n, r) in &layout.names {
            let (text, ink, font) = match preview.get(*n) {
                Some(Ok(name)) => (name.clone(), t.text, &body),
                Some(Err(why)) => (why.clone(), t.armed, &small),
                None => ("Tick a source under a range".to_string(), t.faint, &small),
            };
            let galley = crate::scroll::fitted(painter, text, font.clone(), ink, r.width() - 6.0);
            painter.galley(pos2(r.left(), r.top() + 2.0 + (LINE_H - 4.0 - galley.size().y) * 0.5), galley, ink);
        }
        let a = layout.names_area;
        let track = Rect::from_min_max(pos2(a.right() + 3.0, a.top()), pos2(a.right() + 5.0, a.bottom()));
        crate::scroll::draw_bar(painter, t, track, a.height(), layout.names_h, self.render.preview_scroll);

        // The jobs, newest first: a bar each, and their files.
        let l = layout.jobs_list;
        let track = Rect::from_min_max(pos2(l.right() + 3.0, l.top()), pos2(l.right() + 5.0, l.bottom()));
        crate::scroll::draw_bar(painter, t, track, l.height(), layout.jobs_h, self.render.jobs_scroll);
        let mut files = layout.files.iter();
        for (job_n, result_n, line) in &layout.job_lines {
            let job = &self.render.jobs[*job_n];
            let done = job.task.is_done();
            let results = job.results();
            let Some(r) = result_n else {
                let (head, cancel) = layout.jobs[self.render.jobs.len() - 1 - job_n];
                let state = match job.task.preparing() {
                    Some((n, of)) => format!("loading plug-ins {n} of {of}"),
                    None if !done => {
                        format!("{} of {}", (job.task.file().unwrap_or(0) + job.early.len() + 1).min(job.files()), job.files())
                    }
                    None => {
                        let wrote = results.iter().filter(|r| r.outcome == Outcome::Wrote).count();
                        match results.iter().filter(|r| r.outcome == Outcome::Cancelled).count() {
                            0 if wrote == results.len() => "done".into(),
                            0 => format!("{wrote} of {} written", results.len()),
                            _ => "cancelled".into(),
                        }
                    }
                };
                let title_room = head.width() - if cancel.is_some() { 22.0 } else { 0.0 };
                let mut job_line = egui::text::LayoutJob::default();
                job_line.append(&job.label, 0.0, egui::TextFormat::simple(body.clone(), t.text));
                job_line.append(&format!("  {state}"), 0.0, egui::TextFormat::simple(small.clone(), t.dim));
                job_line.wrap = egui::text::TextWrapping::truncate_at_width(title_room);
                let galley = painter.layout_job(job_line);
                painter.galley(pos2(head.left(), head.top() + LINE_H * 0.5 - galley.size().y * 0.5), galley, t.text);
                let bar = Rect::from_min_size(pos2(head.left(), head.top() + LINE_H + 1.0), vec2(head.width(), BAR_H));
                painter.rect_filled(bar, 2.0, t.groove);
                // Full when every file was written; a job that stopped short leaves it empty.
                let whole = results.iter().all(|r| r.outcome == Outcome::Wrote);
                let fraction = match done {
                    true if whole => 1.0,
                    true => 0.0,
                    false => job.task.fraction() as f32,
                };
                let fill = Rect::from_min_size(bar.min, vec2(bar.width() * fraction, bar.height()));
                painter.rect_filled(fill, 2.0, t.meter);
                if let Some(c) = cancel {
                    let c = c.shrink(3.5);
                    let stroke = Stroke::new(1.4, t.dim);
                    painter.line_segment([c.left_top(), c.right_bottom()], stroke);
                    painter.line_segment([c.right_top(), c.left_bottom()], stroke);
                }
                continue;
            };
            let Some(result) = results.get(*r) else { continue };
            let centre = line.top() + LINE_H * 0.5;
            match &result.outcome {
                Outcome::Wrote => {
                    let reveal = files.next().map(|(_, r)| *r);
                    let right = reveal.map_or(line.right(), |r| r.left() - 4.0);
                    let galley =
                        crate::scroll::fitted(painter, result.name.clone(), body.clone(), t.text, right - line.left() - 12.0);
                    painter.circle_filled(pos2(line.left() + 3.0, centre), 2.5, t.meter);
                    painter.galley(pos2(line.left() + 12.0, centre - galley.size().y * 0.5), galley, t.text);
                    if let Some(r) = reveal {
                        painter.text(pos2(r.right(), centre), Align2::RIGHT_CENTER, "Reveal", small.clone(), t.accent);
                    }
                }
                outcome => {
                    // A failure in the record colour; a cancel was asked for, so it is calm.
                    let (why, ink) = match outcome {
                        Outcome::Failed(why) => (why.clone(), t.armed),
                        _ => ("cancelled".into(), t.faint),
                    };
                    let mut job = egui::text::LayoutJob::default();
                    job.append(&result.name, 0.0, egui::TextFormat::simple(body.clone(), t.dim));
                    job.append(&format!("  {why}"), 0.0, egui::TextFormat::simple(small.clone(), ink));
                    job.wrap = egui::text::TextWrapping::truncate_at_width(line.width() - 12.0);
                    let galley = painter.layout_job(job);
                    painter.circle_stroke(pos2(line.left() + 3.0, centre), 2.5, Stroke::new(1.0, ink));
                    painter.galley(pos2(line.left() + 12.0, centre - galley.size().y * 0.5), galley, t.text);
                }
            }
        }
    }
}
