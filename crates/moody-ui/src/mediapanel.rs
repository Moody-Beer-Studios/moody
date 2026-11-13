//! The Media panel (S-7, S-8), in the lower zone: one list of the audio files the project
//! uses, each marked as offline (with why), outside the project, or in it. A file or a
//! folder dropped on it, chosen with "Relink…" or named to `media.relink`, is looked
//! through for the missing ones (`relink.rs`); "Collect" copies the files from outside
//! into `audio/`. Both run in the background with a bar and a cancel, and what they find
//! changes the document in one undo step, which points the project back where it was:
//! the files on disk stay.
//!
//! A source is offline when its file cannot be read, or reads as another length, rate or
//! channel count than the project recorded: its items are then drawn hatched and named
//! so, not as the silence they play.

use crate::app::App;
use crate::loader::Loaded;
use crate::mixer::{LOWER_H, Lower, MIN_LOWER_H};
use crate::relink::{self, How, Outcome, Task, ToCollect};
use crate::scroll::Spans;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Stroke, pos2, vec2};
use moody_model::{Content, Op, Source, SourceId};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

const GRIP_H: f32 = 5.0;
const PAD: f32 = 8.0;
const TOP_H: f32 = 24.0;
const ROW_H: f32 = 20.0;
const BUTTON_H: f32 = 18.0;
const JOB_H: f32 = 30.0;
/// The foot of the list, saying how to relink, while files are offline.
const HINT_H: f32 = 22.0;
const DOUBLE_CLICK: f64 = 0.5;

/// Where a source's file stands.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// It cannot be read, or is not the file the project recorded: why.
    Offline(String),
    /// Read from outside the project's folder: what Collect copies in.
    Outside,
    Inside,
}

/// A line of the list.
#[derive(Clone, Debug)]
pub struct MediaRow {
    pub source: Source,
    pub name: String,
    pub state: State,
    /// How the last search found it, when it did.
    pub found: Option<How>,
}

pub(crate) struct MediaPanel {
    pub zone: Rect,
    window_h: f32,
    /// The sources whose file could not be read, with why.
    pub offline: BTreeMap<SourceId, String>,
    /// How the last search found each file it found.
    found: HashMap<SourceId, How>,
    pub task: Option<Task>,
    /// The line chosen: the missing file a chosen file is for.
    pub chosen: Option<SourceId>,
    scroll: f32,
    grip: Option<(f32, f32)>,
    grip_click: Option<f64>,
    /// How many offline files the status line has told of.
    told: usize,
    /// How often the system's chooser was asked for; tests count it, as none opens there.
    pub asked: usize,
    /// What the system's chooser chose, handed over on the next frame.
    picked: Rc<RefCell<Option<PathBuf>>>,
    /// To wake the window when the chooser closes.
    ctx: Option<egui::Context>,
}

impl Default for MediaPanel {
    fn default() -> Self {
        MediaPanel {
            zone: Rect::NOTHING,
            window_h: 900.0,
            offline: BTreeMap::new(),
            found: HashMap::new(),
            task: None,
            chosen: None,
            scroll: 0.0,
            grip: None,
            grip_click: None,
            told: 0,
            asked: 0,
            picked: Rc::default(),
            ctx: None,
        }
    }
}

impl MediaPanel {
    /// Forgets what belonged to the project that was open.
    pub fn clear(&mut self) {
        self.offline.clear();
        self.found.clear();
        self.task = None;
        self.chosen = None;
        self.told = 0;
    }
}

/// Where the panel's parts are, for drawing, the pointer, and tests.
#[derive(Clone, Debug)]
pub struct MediaLayout {
    pub zone: Rect,
    pub grip: Rect,
    pub relink: Rect,
    pub collect: Rect,
    /// The job's line with its bar, and its cancel while it runs.
    pub job: Option<(Rect, Option<Rect>)>,
    pub list: Rect,
    /// A row per file in sight, within `rows_area`, where they scroll; `rows_h` is how
    /// tall they are all together.
    pub rows: Vec<(SourceId, Rect)>,
    pub rows_area: Rect,
    pub rows_h: f32,
}

impl MediaLayout {
    pub fn row(&self, id: SourceId) -> Option<Rect> {
        self.rows.iter().find(|(s, _)| *s == id).map(|(_, r)| *r)
    }
}

/// `~/…` as the home folder: what a path typed into the palette may start with.
fn expand(path: &str) -> PathBuf {
    let path = path.trim();
    match path.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(rest),
        None => PathBuf::from(path),
    }
}

impl App {
    /// Whether the lower zone shows the Media panel.
    pub fn media_shown(&self) -> bool {
        self.lower == Some(Lower::Media)
    }

    /// Where the Media panel is, while it is shown.
    pub fn media_layout(&self) -> Option<MediaLayout> {
        (self.media_shown() && self.files.zone.is_positive()).then(|| self.media_layout_in(self.files.zone))
    }

    /// The sources whose file is offline.
    pub fn offline(&self) -> Vec<SourceId> {
        self.files.offline.keys().copied().collect()
    }

    /// Whether a relink or collect is running.
    pub fn media_busy(&self) -> bool {
        self.files.task.as_ref().is_some_and(|t| !t.is_done())
    }

    /// How often "Relink…" asked for the system's chooser.
    pub fn media_asked(&self) -> usize {
        self.files.asked
    }

    /// Whether the source's items are drawn as offline.
    pub(crate) fn is_offline(&self, id: SourceId) -> bool {
        self.files.offline.contains_key(&id)
    }

    /// The files the project's items use, in the order of the document, with where each
    /// stands. Sources no item uses are left out: nothing would be heard of them.
    pub fn media_rows(&self) -> Vec<MediaRow> {
        let project = self.session.project();
        let mut used = BTreeSet::new();
        for track in project.all_tracks() {
            for item in track.items() {
                if let Content::Audio { source, .. } = item.content {
                    used.insert(source);
                }
            }
        }
        let inside = |s: &Source| {
            !Path::new(&s.path).is_absolute() || self.store().is_none_or(|st| s.path.starts_with(&*st.dir().to_string_lossy()))
        };
        project
            .sources
            .iter()
            .filter(|s| used.contains(&s.id))
            .map(|s| MediaRow {
                source: s.clone(),
                name: relink::file_name(&s.path),
                state: match self.files.offline.get(&s.id) {
                    Some(why) => State::Offline(why.clone()),
                    None if inside(s) => State::Inside,
                    None => State::Outside,
                },
                found: self.files.found.get(&s.id).copied(),
            })
            .collect()
    }

    /// Takes in a file the loader is done with: its audio and peaks, or why it is offline.
    pub(crate) fn take_loaded(&mut self, loaded: Loaded) {
        let id = loaded.id;
        let source = self.session.project().source(id).cloned();
        match loaded.result {
            Ok((audio, peaks)) => {
                let read = (audio.rate, audio.channels.len() as u16, audio.frames() as u64);
                if let Some(source) = source.filter(|s| read != (s.rate, s.channels, s.frames)) {
                    let why = format!("another file is there ({:.2} s, not {:.2} s)", audio.secs(), source.secs());
                    self.files.offline.insert(id, why);
                    return;
                }
                self.files.offline.remove(&id);
                self.peaks.insert(id, peaks);
                self.media.insert(id, audio);
                // The engine has the project already, but not this audio.
                self.synced = None;
            }
            Err(e) => {
                let Some(source) = source else { return self.message = e };
                let file = self.store().map_or_else(|| PathBuf::from(&source.path), |s| s.resolve(&source.path));
                let why = if file.exists() { e } else { "not found".into() };
                self.files.offline.insert(id, why);
            }
        }
    }

    /// Each frame: what the chooser chose, how the job is doing, and, once all files are
    /// read, how many are offline, said once.
    pub(crate) fn tick_media(&mut self, ctx: &egui::Context) {
        if self.files.ctx.is_none() {
            self.files.ctx = Some(ctx.clone());
        }
        let picked = self.files.picked.borrow_mut().take();
        if let Some(path) = picked {
            let chosen = self.files.chosen.map_or(String::new(), |c| c.to_string());
            self.run_command("media.relink", json!({ "path": path.to_string_lossy(), "source": chosen }));
        }
        let outcome = self.files.task.as_mut().and_then(Task::poll);
        if let Some(outcome) = outcome {
            self.media_done(outcome);
        }
        if self.media_busy() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        let offline = self.files.offline.len();
        if self.loading() == 0 && offline != self.files.told {
            if offline > self.files.told {
                let project = self.session.project();
                let names: Vec<String> =
                    self.files.offline.keys().filter_map(|id| project.source(*id)).map(|s| relink::file_name(&s.path)).collect();
                self.message = match &names[..] {
                    [one] => format!("{one} is offline: File > Media files relinks it"),
                    [first, ..] => format!("{offline} audio files are offline ({first}, …): File > Media files relinks them"),
                    [] => format!("{offline} audio files are offline"),
                };
                // The list is the place to see them, so it shows itself when the zone is free.
                if self.lower.is_none() {
                    self.lower = Some(Lower::Media);
                }
            }
            self.files.told = offline;
        }
    }

    /// The `media.*` commands.
    pub(crate) fn media_command(&mut self, id: &str, args: &Value) {
        match id {
            "media.panel" => self.toggle_lower(Lower::Media),
            "media.choose" => self.choose_media(),
            "media.relink" => {
                let path = args["path"].as_str().unwrap_or_default();
                let chosen = args["source"].as_str().and_then(|s| s.parse().ok());
                self.start_relink(expand(path), chosen);
            }
            "media.collect" => self.start_collect(),
            "media.cancel" => match &self.files.task {
                Some(task) if !task.is_done() => task.cancel(),
                _ => self.message = "nothing is being relinked or collected".into(),
            },
            _ => {}
        }
    }

    /// "Relink…": the system's chooser, for a file or a folder. Tests never open it.
    fn choose_media(&mut self) {
        if self.files.offline.is_empty() {
            self.message = "no audio file is offline".into();
            return;
        }
        self.files.asked += 1;
        if !self.finder {
            return;
        }
        let what = match self.files.chosen.and_then(|c| self.session.project().source(c)) {
            Some(source) => format!("Where is {}? Choose it, or a folder to look in", relink::file_name(&source.path)),
            None => "Choose a missing file, or a folder to look for the missing files in".to_string(),
        };
        #[cfg(target_os = "macos")]
        if let Some(ctx) = self.files.ctx.clone()
            && crate::picker::choose(&ctx, &what, self.files.picked.clone())
        {
            return;
        }
        self.message = format!("{what}: drop it on the Media panel");
    }

    fn start_relink(&mut self, place: PathBuf, chosen: Option<SourceId>) {
        if let Some(why) = self.media_refused() {
            self.message = why;
            return;
        }
        let wanted: Vec<Source> =
            self.files.offline.keys().filter_map(|id| self.session.project().source(*id)).cloned().collect();
        if wanted.is_empty() {
            self.message = "no audio file is offline".into();
            return;
        }
        let Ok(place) = std::fs::canonicalize(&place) else {
            self.message = format!("{} is not there", place.display());
            return;
        };
        self.files.found.clear();
        self.files.task = Some(relink::search(place, wanted, chosen));
        if !self.media_shown() {
            self.toggle_lower(Lower::Media);
        }
    }

    fn start_collect(&mut self) {
        if let Some(why) = self.media_refused() {
            self.message = why;
            return;
        }
        let Some(store) = self.ensure_store() else { return };
        let rows = self.media_rows();
        let files: Vec<ToCollect> = rows
            .iter()
            .filter(|r| r.state == State::Outside)
            .map(|r| ToCollect { source: r.source.id, from: store.resolve(&r.source.path), hash: r.source.hash.clone() })
            .collect();
        if files.is_empty() {
            let offline = rows.iter().filter(|r| matches!(r.state, State::Offline(_))).count();
            self.message = match offline {
                0 => "every file the project uses is in its folder already".into(),
                n => format!("nothing to collect: relink the {n} offline file{} first", if n == 1 { "" } else { "s" }),
            };
            return;
        }
        self.files.task = Some(relink::collect(store.audio_dir(), files));
        if !self.media_shown() {
            self.toggle_lower(Lower::Media);
        }
    }

    /// Why no job may start now, if none may.
    fn media_refused(&self) -> Option<String> {
        if self.media_busy() {
            return Some("a relink or collect is running: wait for it, or cancel it".into());
        }
        self.read_only()
    }

    /// Points the project at what a job found or copied, in one undo step.
    fn media_done(&mut self, outcome: Outcome) {
        let label = self.files.task.as_ref().map(|t| t.label.clone()).unwrap_or_default();
        let store = self.store().cloned();
        let path_of = |file: &Path| store.as_ref().map_or_else(|| file.to_string_lossy().into_owned(), |s| s.source_path(file));
        match outcome {
            Outcome::Cancelled => self.message = format!("{label}: cancelled, nothing changed"),
            Outcome::Failed(why) => self.message = why,
            Outcome::Found(found) => {
                let wanted = self.files.offline.len();
                if found.is_empty() {
                    self.message = format!("{label}: none of the {wanted} missing files is there");
                    return;
                }
                let project = self.session.project();
                let sources: Vec<Source> = found
                    .iter()
                    .filter_map(|f| {
                        let old = project.source(f.source)?;
                        Some(Source { path: path_of(&f.file), hash: f.hash.clone(), ..old.clone() })
                    })
                    .collect();
                let result =
                    self.session.edit("Relink media", |t| sources.into_iter().try_for_each(|s| t.apply(Op::SetSource(s))));
                if let Err(e) = result {
                    self.message = e.to_string();
                    return;
                }
                for f in &found {
                    self.files.found.insert(f.source, f.how);
                    self.loader.load(f.source, f.file.clone(), f.hash.clone());
                }
                let left = wanted - found.len().min(wanted);
                self.message = match left {
                    0 => format!("Relinked {} file{}", found.len(), if found.len() == 1 { "" } else { "s" }),
                    _ => format!("Relinked {} of {wanted} missing files; {left} still offline", found.len()),
                };
                self.files.chosen = None;
            }
            Outcome::Collected { copies, reused } => {
                let project = self.session.project();
                let sources: Vec<Source> = copies
                    .iter()
                    .filter_map(|(id, file)| Some(Source { path: path_of(file), ..project.source(*id)?.clone() }))
                    .collect();
                let result =
                    self.session.edit("Collect media", |t| sources.into_iter().try_for_each(|s| t.apply(Op::SetSource(s))));
                if let Err(e) = result {
                    self.message = e.to_string();
                    return;
                }
                let copied = copies.len() - reused;
                let offline = self.files.offline.len();
                let mut text = format!("Collected {copied} file{} into audio/", if copied == 1 { "" } else { "s" });
                if reused > 0 {
                    text += &format!(", {reused} there already");
                }
                if offline > 0 {
                    text += &format!("; {offline} offline not collected");
                }
                self.message = text;
            }
        }
    }

    fn media_layout_in(&self, zone: Rect) -> MediaLayout {
        let grip = Rect::from_min_max(zone.min, pos2(zone.right(), zone.top() + GRIP_H));
        let inner = Rect::from_min_max(zone.min + vec2(PAD, GRIP_H + PAD - 2.0), zone.max - vec2(PAD, PAD));
        let collect = Rect::from_min_size(pos2(inner.right() - 150.0, inner.top() + 2.0), vec2(150.0, BUTTON_H));
        let relink = Rect::from_min_size(pos2(collect.left() - 96.0, inner.top() + 2.0), vec2(90.0, BUTTON_H));
        let mut top = inner.top() + TOP_H + 4.0;
        let job = self.files.task.as_ref().map(|task| {
            let r = Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), JOB_H - 6.0));
            let cancel =
                (!task.is_done()).then(|| Rect::from_center_size(pos2(r.right() - 8.0, r.top() + 8.0), vec2(14.0, 14.0)));
            (r, cancel)
        });
        if job.is_some() {
            top += JOB_H;
        }
        let list = Rect::from_min_max(pos2(inner.left(), top), inner.max);
        // While files are offline, the foot of the list says how to relink them.
        let foot = if self.files.offline.is_empty() { 0.0 } else { HINT_H };
        let room = Rect::from_min_max(list.min, pos2(list.right(), list.bottom() - foot));
        let sources = self.media_rows();
        let spans = Spans::stacked(std::iter::repeat_n(ROW_H, sources.len()), 4.0, 0.0);
        let rows = sources
            .iter()
            .zip(spans.place(room.height(), self.files.scroll))
            .filter_map(|(row, at)| {
                let at = at?;
                Some((row.source.id, Rect::from_min_size(pos2(list.left(), room.top() + at), vec2(list.width(), ROW_H))))
            })
            .collect();
        MediaLayout { zone, grip, relink, collect, job, list, rows, rows_area: room, rows_h: spans.total }
    }

    /// The lower zone, when it shows the Media panel: takes the pointer and what is
    /// dropped on it, then draws.
    pub(crate) fn media_panel(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::hover());
        self.files.zone = resp.rect;
        self.files.window_h = ui.ctx().content_rect().height();
        self.media_pointer(ui, resp.rect);
        let layout = self.media_layout_in(resp.rect);
        let hovering = ui.input(|i| !i.raw.hovered_files.is_empty());
        self.draw_media(&painter, &layout, hovering);
    }

    fn media_pointer(&mut self, ui: &mut egui::Ui, zone: Rect) {
        let (hover, pressed, down, released, now, events, dropped) = ui.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.time,
                i.events.clone(),
                i.raw.dropped_files.clone(),
            )
        });
        let blocked = self.palette.is_some() || self.context.is_some() || self.input_menu.is_some();
        let over = hover.filter(|p| zone.contains(*p) && !blocked);
        let layout = self.media_layout_in(zone);
        // A file or folder dropped here is for relinking, not for importing as a track.
        if over.is_some() && !dropped.is_empty() {
            ui.ctx().input_mut(|i| i.raw.dropped_files.clear());
            if let Some(path) = dropped.first().map(|f| f.path().to_path_buf()) {
                let chosen = self.files.chosen.map_or(String::new(), |c| c.to_string());
                self.run_command("media.relink", json!({ "path": path.to_string_lossy(), "source": chosen }));
            }
        }
        if let Some(p) = over.filter(|_| pressed) {
            self.media_press(p, &layout, now);
        }
        if let (true, Some(p), Some((at, base))) = (down, hover, self.files.grip) {
            let most = (self.files.window_h - 300.0).max(MIN_LOWER_H);
            self.lower_h = (base + at - p.y).clamp(MIN_LOWER_H, most);
        }
        if released {
            self.files.grip = None;
        }
        if over.is_some_and(|p| layout.list.contains(p)) {
            self.files.scroll -= crate::scroll::wheel(&events).y;
        }
        self.files.scroll = self.files.scroll.clamp(0.0, (layout.rows_h - layout.rows_area.height()).max(0.0));
        let busy = self.media_busy();
        let can = |r: Rect, ok: bool| ok && over.is_some_and(|p| r.contains(p));
        let pointing = can(layout.relink, !self.files.offline.is_empty() && !busy)
            || can(layout.collect, !busy)
            || layout.job.and_then(|(_, c)| c).is_some_and(|c| can(c, true));
        if self.files.grip.is_some() || over.is_some_and(|p| layout.grip.contains(p)) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        } else if pointing {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
    }

    fn media_press(&mut self, p: Pos2, layout: &MediaLayout, now: f64) {
        if layout.grip.contains(p) {
            match self.files.grip_click.take() {
                Some(at) if now - at < DOUBLE_CLICK => self.lower_h = LOWER_H,
                _ => {
                    self.files.grip_click = Some(now);
                    self.files.grip = Some((p.y, self.lower_height(self.files.window_h)));
                }
            }
            return;
        }
        if layout.relink.contains(p) {
            return self.run_command("media.choose", Value::Null);
        }
        if layout.collect.contains(p) {
            return self.run_command("media.collect", Value::Null);
        }
        if let Some((_, Some(cancel))) = layout.job
            && cancel.contains(p)
        {
            return self.run_command("media.cancel", Value::Null);
        }
        if layout.list.contains(p)
            && let Some((id, _)) = layout.rows.iter().find(|(_, r)| r.contains(p))
        {
            // An offline line is chosen: a file chosen next is for it.
            let offline = self.files.offline.contains_key(id);
            self.files.chosen = (offline && self.files.chosen != Some(*id)).then_some(*id);
        }
    }

    fn draw_media(&self, painter: &Painter, layout: &MediaLayout, hovering: bool) {
        let t = &self.theme;
        let zone = layout.zone;
        painter.rect_filled(zone, 0.0, t.bg);
        let lit = self.files.grip.is_some();
        painter.line_segment(
            [pos2(zone.left(), zone.top() + 0.5), pos2(zone.right(), zone.top() + 0.5)],
            Stroke::new(1.0, if lit { t.accent } else { t.line }),
        );
        let small = FontId::proportional(10.0);
        let body = FontId::proportional(11.0);
        let rows = self.media_rows();
        let offline = rows.iter().filter(|r| matches!(r.state, State::Offline(_))).count();
        let outside = rows.iter().filter(|r| r.state == State::Outside).count();
        let y = layout.relink.center().y;
        let left = zone.left() + PAD;
        painter.text(pos2(left, y), Align2::LEFT_CENTER, "Media", FontId::proportional(13.0), t.text);
        let s = |n: usize| if n == 1 { "" } else { "s" };
        let mut summary = format!("{} file{}", rows.len(), s(rows.len()));
        if offline > 0 {
            summary += &format!(" · {offline} offline");
        }
        if outside > 0 {
            summary += &format!(" · {outside} outside the project");
        }
        let summary = crate::scroll::fitted(painter, summary, body.clone(), t.dim, layout.relink.left() - 8.0 - (left + 50.0));
        painter.galley(pos2(left + 50.0, y - summary.size().y * 0.5), summary, t.dim);
        let busy = self.media_busy();
        let button = |r: Rect, text: &str, strong: bool, can: bool| {
            let fill = if strong && can { t.accent } else { t.line };
            let ink = match (strong && can, can) {
                (true, _) => t.bg,
                (false, true) => t.text,
                (false, false) => t.faint,
            };
            painter.rect_filled(r, 3.0, fill);
            painter.text(r.center(), Align2::CENTER_CENTER, text, small.clone(), ink);
        };
        button(layout.relink, "Relink…", offline > 0, offline > 0 && !busy);
        button(layout.collect, "Collect into project", offline == 0 && outside > 0, outside > 0 && !busy);

        if let (Some((r, cancel)), Some(task)) = (layout.job, &self.files.task) {
            let state = match &task.outcome {
                None => format!("{:.0}%", task.progress().fraction() * 100.0),
                Some(Outcome::Cancelled) => "cancelled".into(),
                Some(Outcome::Failed(_)) => "failed".into(),
                Some(_) => "done".into(),
            };
            let mut line = egui::text::LayoutJob::default();
            line.append(&task.label, 0.0, egui::TextFormat::simple(body.clone(), t.text));
            line.append(&format!("  {state}"), 0.0, egui::TextFormat::simple(small.clone(), t.dim));
            line.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 24.0);
            let galley = painter.layout_job(line);
            painter.galley(pos2(r.left(), r.top() + 8.0 - galley.size().y * 0.5), galley, t.text);
            let bar = Rect::from_min_size(pos2(r.left(), r.top() + 17.0), vec2(r.width(), 5.0));
            painter.rect_filled(bar, 2.0, t.groove);
            let fraction = match &task.outcome {
                None => task.progress().fraction(),
                Some(Outcome::Found(_) | Outcome::Collected { .. }) => 1.0,
                Some(_) => 0.0,
            };
            painter.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * fraction, bar.height())), 2.0, t.meter);
            if let Some(c) = cancel {
                let c = c.shrink(3.5);
                let stroke = Stroke::new(1.4, t.dim);
                painter.line_segment([c.left_top(), c.right_bottom()], stroke);
                painter.line_segment([c.right_top(), c.left_bottom()], stroke);
            }
        }

        let list = layout.list;
        painter.rect_filled(list, 4.0, t.strip);
        if hovering && offline > 0 {
            painter.rect_stroke(list, 4.0, Stroke::new(1.5, t.accent), egui::StrokeKind::Inside);
        }
        let clip = painter.with_clip_rect(list.shrink(1.0));
        if rows.is_empty() {
            clip.text(list.center(), Align2::CENTER_CENTER, "The project uses no audio files yet", body.clone(), t.dim);
            return;
        }
        let name_w = (list.width() * 0.28).clamp(140.0, 280.0);
        let state_w = 230.0;
        let warn = t.clip;
        let a = layout.rows_area;
        let track = Rect::from_min_max(pos2(a.right() - 4.0, a.top() + 4.0), pos2(a.right() - 2.0, a.bottom() - 2.0));
        crate::scroll::draw_bar(painter, t, track, a.height(), layout.rows_h, self.files.scroll);
        for (id, r) in &layout.rows {
            let Some(row) = rows.iter().find(|row| row.source.id == *id) else { continue };
            if self.files.chosen == Some(row.source.id) {
                clip.rect_filled(r.shrink2(vec2(3.0, 1.0)), 3.0, t.line);
            }
            let cy = r.center().y;
            let mark = Rect::from_center_size(pos2(r.left() + 12.0, cy), vec2(8.0, 8.0));
            let (mark_ink, state, state_ink) = match &row.state {
                State::Offline(why) => (warn, format!("offline: {why}"), warn),
                State::Outside => (t.dim, "outside the project".to_string(), t.dim),
                State::Inside => (t.faint, "in the project".to_string(), t.faint),
            };
            match &row.state {
                State::Offline(_) => hatch(&clip, mark, warn),
                _ => {
                    clip.circle_filled(mark.center(), 3.0, mark_ink);
                }
            }
            let state = match row.found {
                Some(how) if !matches!(row.state, State::Offline(_)) => format!("relinked: {}", how.text()),
                _ => state,
            };
            let text = |x: f32, w: f32, s: &str, font: &FontId, ink: Color32| {
                let mut job = egui::text::LayoutJob::simple_singleline(s.to_string(), font.clone(), ink);
                job.wrap = egui::text::TextWrapping::truncate_at_width(w.max(0.0));
                let galley = clip.layout_job(job);
                clip.galley(pos2(x, cy - galley.size().y * 0.5), galley, ink);
            };
            let name_ink = if matches!(row.state, State::Offline(_)) { warn } else { t.text };
            text(r.left() + 24.0, name_w - 28.0, &row.name, &body, name_ink);
            let path_w = r.width() - name_w - state_w - 16.0;
            text(r.left() + name_w, path_w, &row.source.path, &small, t.faint);
            let length = format!("{:.1} s", row.source.secs());
            text(r.right() - state_w, state_w - 8.0, &format!("{length} · {state}"), &small, state_ink);
        }
        if offline > 0 {
            let hint = match self.files.chosen {
                Some(_) => "Drop the file for the chosen line here, or a folder to look in",
                None => "Drop a file or a folder here to relink · click a missing line to choose the file for it",
            };
            let hint = crate::scroll::fitted(painter, hint, small, t.faint, list.width() - 24.0);
            let y = layout.rows_area.bottom() + HINT_H * 0.5;
            clip.galley(pos2(list.left() + 12.0, y - hint.size().y * 0.5), hint, t.faint);
        }
    }
}

/// Diagonal stripes in `ink` over `r`: what offline is drawn as, never as quiet audio.
pub(crate) fn hatch(painter: &Painter, r: Rect, ink: Color32) {
    let painter = painter.with_clip_rect(r.intersect(painter.clip_rect()));
    let step = 6.0;
    let mut x = r.left() - r.height();
    while x < r.right() {
        painter.line_segment([pos2(x, r.bottom()), pos2(x + r.height(), r.top())], Stroke::new(1.5, ink));
        x += step;
    }
}
