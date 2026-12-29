//! Prepare for sharing (the design page, section `sharing`, issue #416): says what goes into
//! one file for someone else, makes it on a thread of its own and opens it to check it
//! (`moody_core::share`), then says what they still need. It lies over the window as the
//! feedback window does. The project is only read: the tracks it prints to audio (#417) are
//! printed in the copy alone.

use crate::app::App;
use crate::gestures::Kind as Gest;
use crate::gestures::overlays as places;
use crate::kit::{State, form};
use crate::pointer::Part;
use crate::scroll::{self, fitted};
use crate::timeline::Press;
use eframe::egui::{self, Align2, Color32, FontId, Key, Painter, Rect, Stroke, StrokeKind, pos2, vec2};
use moody_core::share::{Amount, Lost, Needed, Pack, Printed, Progress, Stopped, free_place, read_me};
use moody_engine::render::{Outcome, TAIL_CAP};
use moody_engine::{freeze, print};
use moody_model::{Freeze, FxKind, Project, SourceId, Track, TrackId};
use moody_plugins::RenderTask;
use serde_json::json;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

pub(crate) const OPEN: &str = "project.share";

const WIDTH: f32 = 640.0;
const HEAD_H: f32 = 46.0;
const FOOT_H: f32 = 50.0;
const PAD: f32 = 18.0;
const LINE_H: f32 = 30.0;
const TITLE_H: f32 = 30.0;
const STEP_H: f32 = 30.0;
const PARA_H: f32 = 22.0;
const BUTTON_H: f32 = 26.0;
const FIND_W: f32 = 56.0;

/// The bar's part for the printing, before the writing and the check.
const PRINTING: f32 = 0.6;

enum Step {
    Ask,
    Printing(Box<Printing>),
    Making { progress: Arc<Progress>, done: Receiver<Result<Vec<Lost>, Stopped>>, to: PathBuf },
    Ready { file: PathBuf, bytes: u64, lacks: Vec<Lost> },
}

/// Tracks being printed, one after another, into a folder that goes when the file is made.
struct Printing {
    left: Vec<TrackId>,
    now: Option<(TrackId, Freeze, RenderTask)>,
    done: Vec<Printed>,
    folder: Scratch,
    to: PathBuf,
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> std::io::Result<Scratch> {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let n = MADE.fetch_add(1, Relaxed);
        let dir = moody_model::system::temp_dir().join(format!("moody-share-{}-{n}", moody_model::system::process_id()));
        std::fs::create_dir_all(&dir).map(|()| Scratch(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What printing the tracks with plug-ins comes to.
#[derive(Default)]
struct Prints {
    /// To render, with the project they are rendered from: the song as it is heard.
    todo: Vec<TrackId>,
    heard: Project,
    rate: u32,
    /// Frozen tracks, whose files are what a print is.
    frozen: Vec<(TrackId, Freeze)>,
    /// How many are in the song already and stay as they are.
    kept: usize,
    /// Those that cannot be printed, by name.
    cannot: Vec<String>,
}

impl Prints {
    fn count(&self) -> usize {
        self.todo.len() + self.frozen.len()
    }

    /// About how many bytes the rendered ones take.
    fn bytes(&self) -> u64 {
        ((self.heard.end() + TAIL_CAP) * self.rate as f64) as u64 * 8 * self.todo.len() as u64
    }
}

pub(crate) struct ShareWindow {
    pack: Arc<Pack>,
    plugins: Vec<Needed>,
    /// The document as it was packed.
    project: Project,
    prints: Prints,
    /// Whether tracks with plug-ins are printed.
    print: bool,
    /// Prints that did not work out, with why.
    failed: Vec<String>,
    /// Whether the recordings nothing plays go in too.
    spare: bool,
    /// The folder the file goes into.
    folder: PathBuf,
    step: Step,
    error: Option<String>,
    scroll: f32,
    /// What the system's chooser chose, handed over on the next frame.
    picked: Rc<RefCell<Option<PathBuf>>>,
    layout: ShareLayout,
}

/// What a button of the window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareButton {
    /// Another folder for the file.
    Change,
    /// Closes the window; while the file is made, stops that.
    Cancel,
    Make,
    CopyList,
    Reveal,
    Done,
}

/// Where the window was drawn last frame.
#[derive(Clone, Debug)]
pub struct ShareLayout {
    pub frame: Rect,
    /// Where its lines scroll, and how tall they are together.
    pub body: Rect,
    pub body_h: f32,
    pub spare: Option<Rect>,
    /// The tick that prints tracks to audio.
    pub print: Option<Rect>,
    /// *Find…* of each missing file.
    pub find: Vec<(SourceId, Rect)>,
    pub buttons: Vec<(ShareButton, Rect)>,
}

impl Default for ShareLayout {
    fn default() -> Self {
        let none = Rect::NOTHING;
        ShareLayout { frame: none, body: none, body_h: 0.0, spare: None, print: None, find: Vec::new(), buttons: Vec::new() }
    }
}

impl ShareLayout {
    pub fn button(&self, which: ShareButton) -> Option<Rect> {
        self.buttons.iter().find(|(b, _)| *b == which).map(|(_, r)| *r)
    }
}

/// The mark before a line.
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    /// Always in it.
    In,
    /// Ticked or not: the recordings nothing plays.
    Spare(bool),
    /// Ticked or not: printing tracks.
    Print(bool),
    /// Missing.
    Bad(SourceId, bool),
    None,
}

/// A line of the body, from the top.
enum Line {
    Title(String),
    Thing {
        mark: Mark,
        name: String,
        note: String,
        right: String,
    },
    Big(String),
    Para(String),
    /// A step of the making: done, under way or to come.
    Step(String, std::cmp::Ordering),
    Bar(f32),
}

impl Line {
    fn height(&self) -> f32 {
        match self {
            Line::Title(_) => TITLE_H,
            Line::Thing { .. } => LINE_H,
            Line::Big(_) => 34.0,
            Line::Para(_) => PARA_H,
            Line::Step(..) => STEP_H,
            Line::Bar(_) => 18.0,
        }
    }
}

/// "311 MB", "1.2 GB"; under a megabyte its tenths.
fn size_text(bytes: u64) -> String {
    match bytes as f64 / 1e6 {
        mb if mb >= 1000.0 => format!("{:.1} GB", mb / 1000.0),
        mb if mb >= 1.0 => format!("{mb:.0} MB"),
        mb => format!("{:.1} MB", mb.max(0.1)),
    }
}

/// Printing changes nothing of a track, so an armed one is printed too, which a freeze refuses.
pub(crate) fn disarm(tracks: &mut [Track]) {
    for t in tracks {
        t.props.armed = false;
        disarm(&mut t.children);
    }
}

fn is_plugin(kind: &FxKind) -> bool {
    matches!(kind, FxKind::Plugin { .. })
}

fn count(n: usize, one: &str, more: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {more}") }
}

impl ShareWindow {
    fn lines(&self) -> Vec<Line> {
        let pack = &self.pack;
        let mut out = Vec::new();
        let thing = |mark, name: String, note: String, right: String| Line::Thing { mark, name, note, right };
        let missing = |l: &Lost, find| {
            let on = if l.on.is_empty() { "nothing plays it".into() } else { format!("on {}: silent there", l.on.join(", ")) };
            thing(Mark::Bad(l.id, find), format!("{} is missing", l.name), on, String::new())
        };
        let plugins = |out: &mut Vec<Line>| {
            out.extend(self.plugins.iter().map(|p| thing(Mark::None, p.name.clone(), p.version.clone(), p.on.join(", "))));
        };
        match &self.step {
            Step::Ask => {
                out.push(Line::Title("What goes in".into()));
                let song = "tracks, takes, comments, sections, settings".into();
                out.push(thing(Mark::In, "The song".into(), song, size_text(pack.song)));
                let mut outside = match pack.outside {
                    0 => String::new(),
                    n => format!("{n} from outside the project"),
                };
                let mut files = |what: Amount, one: &str, more: &str| {
                    if what.files > 0 {
                        let note = std::mem::take(&mut outside);
                        out.push(thing(Mark::In, count(what.files, one, more), note, size_text(what.bytes)));
                    }
                };
                files(pack.recordings, "recording", "recordings and other audio files");
                files(pack.fx, "file effects play from", "files effects play from");
                if pack.spare.files > 0 {
                    let name = count(pack.spare.files, "recording nothing plays", "recordings nothing plays");
                    out.push(thing(Mark::Spare(self.spare), name, String::new(), size_text(pack.spare.bytes)));
                }
                out.extend(pack.lost.iter().map(|l| missing(l, true)));
                out.push(Line::Title("Plug-ins the other needs".into()));
                if self.plugins.is_empty() {
                    out.push(Line::Para("None but Moody's own".into()));
                }
                plugins(&mut out);
                if self.prints.count() > 0 {
                    let note = "so the song sounds right without the plug-ins".into();
                    let size = size_text(self.prints.bytes());
                    out.push(thing(Mark::Print(self.print), "Print these tracks to audio too".into(), note, size));
                }
                if (self.print || self.prints.count() == 0) && !self.prints.cannot.is_empty() {
                    let note = "they are silent or dry there without the plug-ins".into();
                    out.push(thing(Mark::None, format!("Not printed: {}", self.prints.cannot.join(", ")), note, String::new()));
                }
            }
            Step::Printing(printing) => {
                let all = self.prints.todo.len().max(1);
                let at = all - printing.left.len() - usize::from(printing.now.is_some());
                let part = printing.now.as_ref().map_or(0.0, |(.., task)| task.fraction());
                self.steps(&mut out, 0, (at as f64 + part) as f32 / all as f32 * PRINTING);
            }
            Step::Making { progress, .. } => {
                let from = if self.prints_any() { PRINTING } else { 0.0 };
                self.steps(&mut out, 1 + usize::from(progress.checking.load(Relaxed)), from + progress.fraction() * (1.0 - from));
            }
            Step::Ready { file, bytes, lacks } => {
                let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                out.push(Line::Big(format!("{name} is ready")));
                let what = match lacks.len() {
                    0 => "everything the song plays is in it",
                    1 => "one file is missing, the rest is in it",
                    n => &format!("{n} files are missing, the rest is in it"),
                };
                out.push(Line::Para(format!("Moody opened the copy without your files: {what}.")));
                let folder = file.parent().map(crate::home::short).unwrap_or_default();
                out.push(Line::Para(format!("{}, in {folder}", size_text(*bytes))));
                out.extend(lacks.iter().map(|l| missing(l, false)));
                out.extend(self.failed.iter().map(|why| thing(Mark::None, why.clone(), String::new(), String::new())));
                if !self.plugins.is_empty() {
                    let whole = self.has_prints() && self.prints.cannot.is_empty() && self.failed.is_empty();
                    out.push(Line::Title(match whole {
                        true => "To hear the song they need only Moody. To change these sounds they need".into(),
                        false => "To hear these tracks as you do they need".into(),
                    }));
                    plugins(&mut out);
                }
                out.push(Line::Para(format!("This list is in the file too, as {}.", moody_core::share::READ_ME)));
            }
        }
        out
    }

    /// What is done of the making, and its bar: `now` is 0 while tracks are printed.
    fn steps(&self, out: &mut Vec<Line>, now: usize, bar: f32) {
        if self.prints_any() {
            let title = format!("Printing {} to audio", count(self.prints.count(), "track", "tracks"));
            out.push(Line::Step(title, 0.cmp(&now)));
        }
        let steps = ["Putting everything in one file", "Opening the copy without your files, to check it"];
        out.extend(steps.into_iter().zip(1..).map(|(s, n)| Line::Step(s.into(), n.cmp(&now))));
        out.push(Line::Bar(bar));
    }

    /// Whether it prints tracks.
    fn prints_any(&self) -> bool {
        self.print && self.prints.count() > 0
    }

    /// Whether the copy has tracks with printed audio.
    fn has_prints(&self) -> bool {
        self.prints_any() || self.prints.kept > 0
    }

    fn list(&self) -> String {
        let lost = if let Step::Ready { lacks, .. } = &self.step { lacks } else { &self.pack.lost };
        read_me(&self.pack.name, &self.plugins, lost, self.has_prints())
    }

    /// Stops the making, if it is under way: nothing is left behind.
    fn stop(&mut self) {
        match &mut self.step {
            Step::Making { progress, .. } => progress.cancel.store(true, Relaxed),
            Step::Printing(printing) => {
                if let Some((.., task)) = &mut printing.now {
                    task.cancel();
                }
            }
            _ => {}
        }
    }

    /// Where the window is, for tests.
    fn making(&self) -> bool {
        matches!(self.step, Step::Making { .. } | Step::Printing(_))
    }
}

impl Drop for ShareWindow {
    fn drop(&mut self) {
        self.stop();
    }
}

impl App {
    /// `project.share`.
    pub(crate) fn open_sharing(&mut self) {
        if self.loading() > 0 {
            return self.message = "audio files are still loading: share it when they are in".into();
        }
        if self.recording() {
            return self.message = "a recording is running: stop it before sharing the song".into();
        }
        self.session.commit_preview();
        // The settings of its plug-ins as they are now, as a save takes them.
        self.store_plugin_states();
        let Some(pack) = self.pack(false) else { return };
        let prints = self.prints_to_make();
        self.press = Press::None;
        self.input_menu = None;
        self.close_fx_list();
        self.close_io_list();
        self.close_colour_picker();
        self.context = None;
        self.palette = None;
        self.settings_window = None;
        self.about = None;
        self.feedback = None;
        self.sharing = Some(ShareWindow {
            pack: Arc::new(pack),
            plugins: self.plugins.needed(self.session.project()),
            project: self.session.project().clone(),
            print: prints.count() > 0,
            prints,
            failed: Vec::new(),
            spare: false,
            folder: self.share_folder(),
            step: Step::Ask,
            error: None,
            scroll: 0.0,
            picked: Rc::default(),
            layout: ShareLayout::default(),
        });
    }

    fn pack(&mut self, spare: bool) -> Option<Pack> {
        let store = self.ensure_store()?;
        let offline = self.offline().into_iter().collect();
        Some(Pack::of(&store, self.session.project(), &offline, spare))
    }

    /// Which tracks with plug-ins can be printed: those whose own chain has one that is heard, as
    /// they play now. Silent ones need no print.
    fn prints_to_make(&self) -> Prints {
        let mut heard = self.as_heard();
        disarm(&mut heard.tracks);
        let doc = self.session.project();
        let mut out = Prints { rate: self.engine.rate().or(doc.record_rate).unwrap_or(48_000), ..Prints::default() };
        let missing = |t: &Track| print::plugins(t).iter().any(|s| self.plugins.why_not_rendered(s).is_some());
        for t in heard.all_tracks() {
            if heard.frozen_above(t.id).is_some() {
                continue;
            }
            let own_print = doc.track(t.id).and_then(|t| t.props.print.as_ref());
            let all = || std::iter::once(t).chain(freeze::within(t).into_iter().map(|(t, _)| t));
            if let Some(frozen) = &t.props.freeze {
                match own_print.is_some_and(|p| p.audio.id == frozen.id) {
                    true => out.kept += 1,
                    false if all().any(|t| !print::plugins(t).is_empty()) => out.frozen.push((t.id, frozen.clone())),
                    false => {}
                }
            } else if print::plugins(t).is_empty() || all().all(|t| t.items().next().is_none()) || t.props.midi_out.is_some() {
            } else if all().any(missing) {
                match own_print {
                    Some(_) => out.kept += 1,
                    None => out.cannot.push(t.props.name.clone()),
                }
            } else if freeze::refusal(&heard, t.id).is_some() {
                out.cannot.push(t.props.name.clone());
            } else {
                out.todo.push(t.id);
            }
        }
        let on_master = heard.props.master.fx.iter().filter(|s| !s.bypass);
        if on_master.flat_map(|s| s.board.iter().flat_map(|b| b.nodes.iter().map(|n| &n.kind)).chain([&s.kind])).any(is_plugin) {
            out.cannot.push("the master".into());
        }
        out.heard = heard;
        out
    }

    /// The desktop, where a file to send is looked for; else beside the project.
    fn share_folder(&self) -> PathBuf {
        let desktop = crate::home::dir().map(|home| home.join("Desktop")).filter(|d| self.finder && d.is_dir());
        let beside = || self.store().and_then(|s| s.dir().parent().map(PathBuf::from)).unwrap_or_default();
        desktop.unwrap_or_else(beside)
    }

    /// The keys of the window: Return does what its lit button does, Escape closes it.
    pub(crate) fn sharing_input(&mut self, events: &[egui::Event]) {
        for event in events {
            let egui::Event::Key { key, pressed: true, .. } = event else { continue };
            let Some(window) = &self.sharing else { return };
            match (key, &window.step) {
                (Key::Escape, _) => self.share_does(ShareButton::Cancel, None),
                (Key::Enter, Step::Ask) => self.share_does(ShareButton::Make, None),
                (Key::Enter, Step::Ready { .. }) => self.share_does(ShareButton::Done, None),
                _ => {}
            }
        }
    }

    fn share_does(&mut self, button: ShareButton, ctx: Option<&egui::Context>) {
        let Some(window) = &mut self.sharing else { return };
        match button {
            ShareButton::Make => self.make_share(),
            ShareButton::Cancel if window.making() => {
                window.stop();
                self.message = "stopped: no file was made".into();
                window.step = Step::Ask;
            }
            ShareButton::Cancel | ShareButton::Done => self.sharing = None,
            ShareButton::CopyList => {
                if let Some(ctx) = ctx {
                    ctx.copy_text(window.list());
                }
                self.message = "copied the list, to paste in a message".into();
            }
            ShareButton::Reveal => {
                if let Step::Ready { file, .. } = &window.step {
                    let file = file.clone();
                    self.reveal(file);
                }
            }
            ShareButton::Change =>
            {
                #[cfg(target_os = "macos")]
                if let Some(ctx) = ctx.filter(|_| self.finder) {
                    let (folder, into) = (window.folder.clone(), window.picked.clone());
                    crate::picker::choose_folder(ctx, "Choose the folder for the file to share", "Choose", &folder, into);
                }
            }
        }
    }

    fn make_share(&mut self) {
        let freeze_dir = self.store().map(|s| s.freeze_dir()).unwrap_or_default();
        let Some(window) = &mut self.sharing else { return };
        window.error = None;
        window.failed.clear();
        window.scroll = 0.0;
        let to = free_place(&window.folder, &window.pack.name);
        if !window.prints_any() {
            return self.pack_share(Vec::new(), None, to);
        }
        let files = |f: &Freeze| f.files().map(|id| freeze::path(&freeze_dir, id)).collect();
        let done = window.prints.frozen.iter().map(|(t, f)| Printed { track: *t, audio: f.clone(), files: files(f) }).collect();
        let left = window.prints.todo.iter().rev().copied().collect();
        match Scratch::new() {
            Ok(folder) => window.step = Step::Printing(Box::new(Printing { left, now: None, done, folder, to })),
            Err(e) => window.error = Some(format!("Not made: {e}")),
        }
    }

    /// Moves the printing on: the next track once one is done, and the packing after the last.
    fn follow_prints(&mut self, ctx: &egui::Context) {
        let may_load = self.plugins.loading().is_none();
        let Some(window) = &mut self.sharing else { return };
        let Step::Printing(printing) = &mut window.step else { return };
        ctx.request_repaint_after(Duration::from_millis(50));
        if let Some((_, _, task)) = &mut printing.now {
            task.tick(may_load);
            if !task.is_done() {
                return;
            }
        }
        let heard = &window.prints.heard;
        let name = |id: TrackId| heard.track(id).map(|t| t.props.name.clone()).unwrap_or_default();
        if let Some((track, audio, task)) = printing.now.take() {
            let bad = task.results().iter().flatten().find_map(|r| match &r.outcome {
                Outcome::Wrote => None,
                Outcome::Failed(why) => Some(why.clone()),
                Outcome::Cancelled => Some("it was stopped".into()),
            });
            match bad {
                Some(why) => window.failed.push(format!("{} is not printed: {why}", name(track))),
                None => {
                    let files = audio.files().map(|id| freeze::path(&printing.folder.0, id)).collect();
                    printing.done.push(Printed { track, audio, files });
                }
            }
        }
        if let Some(track) = printing.left.pop() {
            let Some(t) = heard.track(track) else { return };
            let audio = freeze::planned(heard, t);
            match freeze::job_of(heard, track, &audio, &printing.folder.0, window.prints.rate, &self.media) {
                Ok(job) => printing.now = Some((track, audio, RenderTask::start(&self.plugins, job, true))),
                Err(why) => window.failed.push(format!("{} is not printed: {why}", name(track))),
            }
            return;
        }
        if let Step::Printing(printing) = std::mem::replace(&mut window.step, Step::Ask) {
            let Printing { done, folder, to, .. } = *printing;
            self.pack_share(done, Some(folder), to);
        }
    }

    /// Writes the file on a thread of its own, with `made` printed; `folder` has their audio.
    fn pack_share(&mut self, made: Vec<Printed>, folder: Option<Scratch>, to: PathBuf) {
        let Some(window) = &mut self.sharing else { return };
        let pack = (*window.pack).clone().with_prints(&window.project, &made, &print::key);
        let list = window.list();
        let progress = Arc::new(Progress::default());
        let (tx, done) = channel();
        let (at, told) = (to.clone(), progress.clone());
        let started = std::thread::Builder::new().name("moody-share".into()).spawn(move || {
            let _ = tx.send(pack.make(&at, &list, &told));
            drop(folder);
        });
        match started {
            Ok(_) => window.step = Step::Making { progress, done, to },
            Err(e) => window.error = Some(format!("it cannot be made: {e}")),
        }
    }

    /// Takes what the thread made, once it has.
    fn follow_share(&mut self, ctx: &egui::Context) {
        self.follow_prints(ctx);
        let Some(window) = &mut self.sharing else { return };
        if let Some(folder) = window.picked.borrow_mut().take() {
            window.folder = folder;
        }
        let Step::Making { done, to, .. } = &window.step else { return };
        let made = match done.try_recv() {
            Ok(made) => made,
            Err(TryRecvError::Empty) => return ctx.request_repaint_after(Duration::from_millis(50)),
            Err(TryRecvError::Disconnected) => Err(Stopped::Failed("it stopped while it was being made".into())),
        };
        window.step = match made {
            Ok(lacks) => {
                let bytes = std::fs::metadata(to).map_or(0, |m| m.len());
                Step::Ready { file: to.clone(), bytes, lacks }
            }
            Err(why) => {
                window.error = match why {
                    Stopped::Cancelled => None,
                    Stopped::Failed(why) => Some(format!("Not made: {why}")),
                };
                Step::Ask
            }
        };
    }

    /// Draws the window over the main one and takes the clicks on it.
    pub(crate) fn sharing_ui(&mut self, ctx: &egui::Context) {
        self.follow_share(ctx);
        if self.sharing.is_none() {
            return;
        }
        let pointer = self.pointer_in(Part::Sharing, ctx.content_rect());
        if let Some(p) = pointer.press() {
            self.share_press(p, ctx);
        }
        let events = self.turned(&pointer);
        let wheel = scroll::wheel(&events).y;
        if wheel != 0.0 && pointer.over.is_some() {
            self.did(places::SHARE_OPEN, Gest::Wheel);
        }
        let Some(mut window) = self.sharing.take() else { return };
        let most = (window.layout.body_h - window.layout.body.height()).max(0.0);
        window.scroll = (window.scroll - wheel).clamp(0.0, most);
        window.layout = self.draw_sharing(ctx, &window, pointer.over);
        self.sharing = Some(window);
    }

    fn share_press(&mut self, p: egui::Pos2, ctx: &egui::Context) {
        let Some(window) = &self.sharing else { return };
        let layout = window.layout.clone();
        let in_body = layout.body.contains(p);
        if layout.frame.is_positive() && !layout.frame.contains(p) {
            self.press_on(places::SHARE_BESIDE);
        } else if let Some((button, _)) = layout.buttons.iter().find(|(_, r)| r.contains(p)) {
            self.did(places::SHARE_BUTTON, Gest::Click);
            self.share_does(*button, Some(ctx));
        } else if in_body && layout.spare.is_some_and(|r| r.contains(p)) {
            let spare = !window.spare;
            self.did(places::SHARE_CHECK, Gest::Click);
            if let Some(pack) = self.pack(spare)
                && let Some(window) = &mut self.sharing
            {
                (window.pack, window.spare) = (Arc::new(pack), spare);
            }
        } else if in_body && layout.print.is_some_and(|r| r.contains(p)) {
            self.did(places::SHARE_CHECK, Gest::Click);
            if let Some(window) = &mut self.sharing {
                window.print = !window.print;
            }
        } else if let Some((id, _)) = layout.find.iter().find(|(_, r)| in_body && r.contains(p)) {
            // Media files looks for it and offers what it finds: the window makes way.
            self.did(places::SHARE_FIND, Gest::Click);
            self.sharing = None;
            self.run_command(crate::mediapanel::FIND_FILE, json!({ "source": id.to_string() }));
        } else {
            self.press_on(places::SHARE_REST);
        }
    }

    fn draw_sharing(&self, ctx: &egui::Context, window: &ShareWindow, over: Option<egui::Pos2>) -> ShareLayout {
        let t = &self.theme;
        let mut out = ShareLayout::default();
        let screen = ctx.content_rect();
        let lines = window.lines();
        out.body_h = lines.iter().map(Line::height).sum::<f32>() + 18.0;
        let room = screen.height() - 32.0 - HEAD_H - FOOT_H;
        let height = HEAD_H + out.body_h.min(room) + FOOT_H;
        let frame = Rect::from_center_size(screen.center(), vec2(WIDTH.min(screen.width() - 32.0), height));
        out.frame = frame;
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("share-window")));
        painter.rect_filled(screen, 0.0, t.scrim);
        painter.rect_filled(frame, 8.0, t.panel);
        painter.rect_stroke(frame, 8.0, Stroke::new(1.0, t.line), StrokeKind::Outside);
        let painter = painter.with_clip_rect(frame);
        let line = Stroke::new(1.0, t.line);
        let head = pos2(frame.left() + PAD, frame.top() + HEAD_H * 0.5);
        let title = painter.text(head, Align2::LEFT_CENTER, "Prepare for sharing", FontId::proportional(13.0), t.text);
        let at = pos2(title.right() + 8.0, head.y + 0.5);
        painter.text(at, Align2::LEFT_CENTER, &window.pack.name, FontId::monospace(10.0), t.faint);

        let body = Rect::from_min_max(pos2(frame.left(), frame.top() + HEAD_H), pos2(frame.right(), frame.bottom() - FOOT_H));
        out.body = body;
        for y in [body.top(), body.bottom()] {
            painter.line_segment([pos2(frame.left(), y), pos2(frame.right(), y)], line);
        }
        let view = scroll::view(&painter, body, scroll::Axis::Down);
        let mut y = body.top() + 6.0 - window.scroll;
        for l in &lines {
            let row = Rect::from_min_size(pos2(frame.left() + PAD, y), vec2(frame.width() - 2.0 * PAD, l.height()));
            self.draw_share_line(&view, l, row, over.filter(|p| body.contains(*p)), &mut out);
            y += l.height();
        }
        let bar = Rect::from_min_max(pos2(body.right() - 5.0, body.top() + 4.0), pos2(body.right() - 3.0, body.bottom() - 4.0));
        scroll::draw_bar(&painter, t, bar, body.height(), out.body_h, window.scroll);
        self.draw_share_foot(&painter, window, over, &mut out);
        out
    }

    fn draw_share_line(&self, painter: &Painter, l: &Line, row: Rect, over: Option<egui::Pos2>, out: &mut ShareLayout) {
        let t = &self.theme;
        let (left, mid) = (row.left(), row.center().y);
        let text = |x: f32, y: f32, s: &str, size: f32, ink: Color32, room: f32| {
            let galley = fitted(painter, s, FontId::proportional(size), ink, room);
            let w = galley.size().x;
            painter.galley(pos2(x, y - galley.size().y * 0.5), galley, ink);
            x + w
        };
        match l {
            Line::Title(s) => _ = text(left, row.bottom() - 10.0, s, 11.0, t.dim, row.width()),
            Line::Big(s) => _ = text(left, row.bottom() - 12.0, s, 15.0, t.text, row.width()),
            Line::Para(s) => _ = text(left, mid, s, 12.0, t.dim, row.width()),
            Line::Bar(fraction) => {
                let bar = Rect::from_min_size(pos2(left, row.top() + 8.0), vec2(row.width(), 4.0));
                crate::panel::draw_progress(painter, t, bar, *fraction);
            }
            Line::Step(s, at) => {
                let (mark, ink) = match at {
                    std::cmp::Ordering::Less => ("✓", t.text),
                    std::cmp::Ordering::Equal => ("•", t.text),
                    std::cmp::Ordering::Greater => ("", t.dim),
                };
                painter.text(pos2(left + 7.0, mid), Align2::CENTER_CENTER, mark, FontId::proportional(13.0), t.meter);
                text(left + 24.0, mid, s, 13.0, ink, row.width() - 24.0);
            }
            Line::Thing { mark, name, note, right } => {
                painter.line_segment([row.left_top(), row.right_top()], Stroke::new(1.0, t.line));
                let sign = Rect::from_center_size(pos2(left + 7.0, mid), vec2(form::CHECK, form::CHECK));
                let said = |s: &str, ink| painter.text(sign.center(), Align2::CENTER_CENTER, s, FontId::proportional(11.0), ink);
                let mut end = row.right();
                let x = if *mark == Mark::None { left } else { left + 23.0 };
                let mut ink = t.text;
                match *mark {
                    Mark::None => {}
                    Mark::In => _ = said("✓", t.dim),
                    Mark::Spare(on) => {
                        form::check(painter, t, sign, on, State::hovered(row, over));
                        out.spare = Some(row);
                    }
                    Mark::Print(on) => {
                        form::check(painter, t, sign, on, State::hovered(row, over));
                        out.print = Some(row);
                    }
                    Mark::Bad(id, find) => {
                        said("!", t.armed);
                        ink = t.armed;
                        if find {
                            let button = Rect::from_min_size(pos2(end - FIND_W, mid - 10.0), vec2(FIND_W, 20.0));
                            form::push(painter, t, button, "Find…", State::hovered(button, over));
                            out.find.push((id, button));
                            end = button.left() - 8.0;
                        }
                    }
                }
                if !right.is_empty() {
                    let galley = fitted(painter, right, FontId::proportional(11.0), t.dim, row.width() * 0.4);
                    end -= galley.size().x;
                    painter.galley(pos2(end, mid - galley.size().y * 0.5), galley, t.dim);
                    end -= 8.0;
                }
                let x = text(x, mid, name, 12.0, ink, end - x) + 7.0;
                if !note.is_empty() && x < end {
                    text(x, mid + 0.5, note, 11.0, t.dim, end - x);
                }
            }
        }
    }

    fn draw_share_foot(&self, painter: &Painter, window: &ShareWindow, over: Option<egui::Pos2>, out: &mut ShareLayout) {
        let t = &self.theme;
        let mid = out.frame.bottom() - FOOT_H * 0.5;
        let (left, mut right) = (out.frame.left() + PAD, out.frame.right() - PAD);
        let buttons: &[(ShareButton, &str, f32)] = match window.step {
            Step::Ask => &[(ShareButton::Make, "Make it", 84.0), (ShareButton::Cancel, "Cancel", 76.0)],
            Step::Making { .. } | Step::Printing(_) => &[(ShareButton::Cancel, "Cancel", 76.0)],
            Step::Ready { .. } => &[(ShareButton::Done, "Done", 76.0), (ShareButton::Reveal, "Reveal", 76.0)],
        };
        let mut draw = |button: ShareButton, word: &str, rect: Rect| {
            match button {
                ShareButton::Make | ShareButton::Done => form::primary(painter, t, rect, word, true),
                _ => form::push(painter, t, rect, word, State::hovered(rect, over)),
            }
            out.buttons.push((button, rect));
        };
        let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, mid - BUTTON_H * 0.5), vec2(w, BUTTON_H));
        for (button, word, w) in buttons {
            draw(*button, word, at(right - w, *w));
            right -= w + 8.0;
        }
        let (said, ink) = match (&window.step, &window.error) {
            (_, Some(why)) => (why.clone(), t.armed),
            (Step::Ask, None) => {
                let to = free_place(&window.folder, &window.pack.name);
                let name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let prints = if window.prints_any() { window.prints.bytes() } else { 0 };
                let size = size_text(window.pack.bytes() + prints);
                (format!("{name} · about {size} · in {}", crate::home::short(&window.folder)), t.dim)
            }
            (Step::Making { .. } | Step::Printing(_), None) => ("Your own project stays as it is".into(), t.dim),
            (Step::Ready { .. }, None) => return draw(ShareButton::CopyList, "Copy the list", at(left, 110.0)),
        };
        // The chooser is the Mac's; elsewhere the file is moved once it is there.
        let change = matches!(window.step, Step::Ask) && cfg!(target_os = "macos");
        let room = right - left - if change { 84.0 } else { 0.0 };
        let galley = fitted(painter, said, FontId::proportional(12.0), ink, room);
        let end = left + galley.size().x;
        painter.galley(pos2(left, mid - galley.size().y * 0.5), galley, ink);
        if change {
            draw(ShareButton::Change, "Change…", at(end + 8.0, 76.0));
        }
    }

    /// The window as it was drawn last, while it is open.
    pub fn share_layout(&self) -> Option<&ShareLayout> {
        self.sharing.as_ref().map(|w| &w.layout)
    }

    /// Whether the file to share is being made.
    pub fn sharing_busy(&self) -> bool {
        self.sharing.as_ref().is_some_and(ShareWindow::making)
    }
}
