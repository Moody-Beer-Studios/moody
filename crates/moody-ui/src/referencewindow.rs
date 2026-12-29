//! Holding the mix against a finished recording (the design page's `reference`): *Ref* and
//! `⇧B` play a passage of it in the mix's place, equally loud, and the Reference window has
//! the project's recordings. The song waits meanwhile and goes on from where it stood. That it
//! is not the mix that is heard is said three times over: the position display has the
//! recording's name, the rows are faded, and a bar lies over the lanes.
//!
//! What plays is the engine's (`moody_engine::Reference`). The list is the project's, kept
//! with its view (`viewfile.rs`): no undo step, and the files stay where they are. One is
//! read on a thread of its own, when it is wanted: by the window, or to be heard.

use crate::app::App;
use crate::gestures::reference as places;
use crate::gestures::{Kind, Place};
use crate::kit::{self, State, button, font};
use crate::panel::Lower;
use crate::pointer::{Part, Pointer};
use eframe::egui::{self, Align2, CursorIcon, FontId, Painter, Pos2, Rect, Vec2, pos2, vec2};
use moody_core::sound::Wants;
use moody_engine::{Audio, Reference};
use serde_json::Value;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// Hears the reference in the mix's place, or the mix again.
pub(crate) const TOGGLE: &str = "monitor.toggle_reference";
/// Shows and hides the window.
pub(crate) const WINDOW: &str = "view.reference";
/// Puts a recording on the project's list.
pub(crate) const ADD: &str = "monitor.add_reference";

const PAD: f32 = 12.0;
const GAP: f32 = 10.0;
const WAVE_H: f32 = 92.0;
const ROW_H: f32 = 26.0;
const ROW_STEP: f32 = 28.0;
pub(crate) const SIZE: Vec2 = vec2(480.0, 292.0);
pub(crate) const LEAST: Vec2 = vec2(400.0, 230.0);

/// The passage a recording begins with: its loudest stretch of this many seconds.
const PASSAGE: f64 = 30.0;
/// The shortest passage a drag makes, seconds: a shorter one is no passage to compare with.
const LEAST_PASSAGE: f64 = 1.0;
/// How many stretches a waveform is kept as.
const BINS: usize = 1200;
/// How much of the rows is left while the reference is heard.
const FADED: f32 = 0.45;

/// A recording of the project's list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub file: PathBuf,
    /// The passage that repeats, seconds; none until the file was read once.
    pub passage: Option<(f64, f64)>,
    /// How loud the passage is, LUFS.
    pub lufs: Option<f64>,
    /// How long it is, seconds, once read since the project was opened.
    secs: Option<f64>,
    /// Why it cannot be heard.
    trouble: Option<String>,
    /// Just added: one that cannot be read does not stay.
    fresh: bool,
}

impl Entry {
    pub fn new(file: PathBuf, passage: Option<(f64, f64)>, lufs: Option<f64>) -> Self {
        Self { file, passage, lufs, secs: None, trouble: None, fresh: false }
    }

    fn name(&self) -> String {
        self.file.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    }
}

/// What of a file is made ready: its passage, for an engine at a rate (none while there is no
/// device).
#[derive(Clone, Debug, PartialEq)]
struct Wanted {
    file: PathBuf,
    passage: Option<(f64, f64)>,
    rate: Option<u32>,
}

struct Read {
    secs: f64,
    bins: Vec<[f32; 2]>,
    passage: (f64, f64),
    lufs: f64,
    reference: Option<Arc<Reference>>,
}

/// A drag over the waveform: where it began, seconds, and the passage there was.
#[derive(Clone, Copy, Debug)]
struct Held {
    from: f64,
    before: (f64, f64),
    moved: bool,
}

/// What was asked for, and what its file gave.
type Answer = (Wanted, Result<Read, String>);

pub(crate) struct References {
    pub list: Vec<Entry>,
    pub chosen: usize,
    /// The waveform of the file read last.
    bins: Option<(PathBuf, Vec<[f32; 2]>)>,
    /// What was read last, which the engine has if it is for a rate; and what is being read.
    made: Option<Wanted>,
    asked: Option<Wanted>,
    results: (mpsc::Sender<Answer>, mpsc::Receiver<Answer>),
    /// It is heard as soon as it is ready.
    want: bool,
    /// It is heard; whether the song played before, and where it stood.
    heard: bool,
    resume: bool,
    at: f64,
    held: Option<Held>,
    scroll: f32,
    /// What the system's chooser chose.
    picked: Rc<RefCell<Vec<PathBuf>>>,
    /// Where the bar over the lanes and its button are, while it is there.
    notice: Option<(Rect, Rect)>,
    over_back: State,
}

impl Default for References {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            chosen: 0,
            bins: None,
            made: None,
            asked: None,
            results: mpsc::channel(),
            want: false,
            heard: false,
            resume: false,
            at: 0.0,
            held: None,
            scroll: 0.0,
            picked: Default::default(),
            notice: None,
            over_back: State::Rest,
        }
    }
}

impl References {
    fn now(&self) -> Option<&Entry> {
        self.list.get(self.chosen)
    }
}

/// A line of the window's list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReferenceRow {
    pub n: usize,
    pub rect: Rect,
    pub remove: Rect,
}

/// Where the window's parts are, for drawing, the pointer, and tests.
#[derive(Clone, Debug, PartialEq)]
pub struct ReferenceLayout {
    pub zone: Rect,
    /// *Mix* and *Reference*.
    pub words: [Rect; 2],
    pub wave: Option<Rect>,
    pub list: Rect,
    /// Those in sight, the first and the last maybe in part.
    pub rows: Vec<ReferenceRow>,
    pub add: Rect,
    all: f32,
}

impl ReferenceLayout {
    fn at(&self, p: Pos2) -> (Place, Option<usize>) {
        if self.words.iter().any(|r| r.contains(p)) {
            return (places::REF_WORDS, None);
        }
        if self.wave.is_some_and(|r| r.contains(p)) {
            return (places::REF_WAVE, None);
        }
        if self.list.contains(p) {
            if let Some(row) = self.rows.iter().find(|row| row.rect.contains(p)) {
                return (if row.remove.contains(p) { places::REF_REMOVE } else { places::REF_ROW }, Some(row.n));
            }
            if self.add.contains(p) {
                return (places::REF_ADD, None);
            }
        }
        (places::REF_REST, None)
    }
}

fn time(secs: f64) -> String {
    let secs = secs.max(0.0).floor() as u64;
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn signed(db: f64) -> String {
    let db = (db * 10.0).round() / 10.0;
    format!("{}{:.1} dB", if db < 0.0 { "−" } else { "+" }, db.abs())
}

/// Reads `wanted`: the whole file is in memory only while this runs.
fn read(wanted: &Wanted) -> Result<Read, String> {
    let audio = Audio::load(&wanted.file).map_err(|e| e.to_string())?;
    let (frames, secs) = (audio.frames(), audio.secs());
    if frames == 0 || audio.rate == 0 {
        return Err("there is no sound in it".into());
    }
    let count = BINS.min(frames);
    let mut power = Vec::with_capacity(count);
    let mut bins = Vec::with_capacity(count);
    for n in 0..count {
        let (from, to) = (n * frames / count, (n + 1) * frames / count);
        let (mut low, mut high, mut sum) = (0.0f32, 0.0f32, 0.0f64);
        for x in audio.channels.iter().take(2).flat_map(|c| &c[from..to]) {
            (low, high) = (low.min(*x), high.max(*x));
            sum += (*x as f64).powi(2);
        }
        bins.push([low, high]);
        power.push(sum);
    }
    let passage = wanted.passage.map(|(from, to)| (from.clamp(0.0, secs), to.clamp(0.0, secs)));
    // One that a shorter file under the same name no longer has is chosen again.
    let passage = passage.filter(|(from, to)| to - from >= LEAST_PASSAGE.min(secs)).unwrap_or_else(|| loudest(&power, secs));
    let made = |rate| Reference::new(&audio, passage.0, passage.1, rate).map(Arc::new);
    let reference = made(wanted.rate.unwrap_or(audio.rate)).ok_or("it is shorter than half a second")?;
    let lufs = reference.loudness();
    Ok(Read { secs, bins, passage, lufs, reference: wanted.rate.map(|_| reference) })
}

/// The loudest `PASSAGE` seconds of a recording, by the power of its stretches: its chorus,
/// more often than not.
fn loudest(power: &[f64], secs: f64) -> (f64, f64) {
    if secs <= PASSAGE {
        return (0.0, secs);
    }
    let each = secs / power.len() as f64;
    let n = ((PASSAGE / each).round() as usize).clamp(1, power.len());
    let mut sum: f64 = power[..n].iter().sum();
    let (mut best, mut at) = (sum, 0);
    for from in 1..=power.len() - n {
        sum += power[from + n - 1] - power[from - 1];
        // Clearly louder only: rounding must not move a level recording's off its start.
        if sum > best * (1.0 + 1e-6) {
            (best, at) = (sum, from);
        }
    }
    let from = (at as f64 * each).min(secs - PASSAGE);
    (from, from + PASSAGE)
}

impl App {
    // What is heard.

    /// Whether the reference is heard in the mix's place.
    pub fn reference_heard(&self) -> bool {
        self.references.heard
    }

    /// Whether a file of the list is being read.
    pub fn reading_reference(&self) -> bool {
        self.references.asked.is_some()
    }

    /// Whether it plays: heard, and not stopped.
    pub(crate) fn reference_runs(&self) -> bool {
        self.references.heard && self.engine.reference().is_some_and(|r| r.running)
    }

    /// `⇧B`, and *Ref*.
    pub(crate) fn toggle_reference(&mut self) {
        if self.references.heard || self.references.want {
            self.hear_mix(true);
            self.message = "Back to the mix, where you left it".into();
        } else {
            self.hear_reference();
        }
    }

    fn hear_reference(&mut self) {
        if self.recording() {
            return self.message = "not while recording: that needs the song".into();
        }
        if self.measuring() {
            return;
        }
        let Some(entry) = self.references.now() else {
            self.open_task(Lower::Reference);
            return self.message = "Add a recording to hold the mix against".into();
        };
        if let Some(why) = &entry.trouble {
            return self.message = format!("{}: {why}", entry.name());
        }
        if !self.audio {
            return self.message = "cannot play a reference: audio is off".into();
        }
        if let Some(why) = self.cannot_play() {
            return self.message = why.into();
        }
        if !self.sound_for(Wants::Play, Some(TOGGLE)) {
            return;
        }
        // One thing at a time in the song's place.
        if self.practising() {
            self.stop(true);
        }
        self.references.want = true;
        self.start_reference();
        if let Some(entry) = self.references.now().filter(|_| self.references.want) {
            self.message = format!("Reading {}…", entry.name());
        }
    }

    /// Hears it once it is ready, if it is waited for.
    fn start_reference(&mut self) {
        if !self.references.want || self.references.made != self.wanted_reference() {
            return;
        }
        let pos = self.engine.pos();
        if !self.engine.hear_reference(true) {
            return;
        }
        self.references.want = false;
        (self.references.heard, self.references.resume) = (true, self.playing);
        if self.playing {
            // The song stands where it was heard last; Space's place to return to stays.
            self.song_waits(pos);
        }
        self.references.at = self.cursor();
        self.message = format!(
            "You hear {}, {}",
            self.reference_name(),
            match self.engine.reference().and_then(|r| r.gain_db) {
                Some(db) => format!("{} to be as loud as the mix", signed(db)),
                None => "as loud as it is: the mix has not played yet".into(),
            }
        );
    }

    /// Hears the mix again: with `resume` the song goes on if it played before, from where it
    /// waits, or from where the playhead was put meanwhile. Nothing while the mix is heard.
    pub(crate) fn hear_mix(&mut self, resume: bool) {
        self.references.want = false;
        if !std::mem::take(&mut self.references.heard) {
            return;
        }
        let resume = std::mem::take(&mut self.references.resume) && resume;
        if !resume {
            self.engine.stop();
        } else if self.cursor() != self.references.at {
            self.seek(self.cursor());
            self.play_from_here();
        }
        self.engine.hear_reference(false);
        if resume {
            self.song_goes_on();
        }
    }

    /// Space while it is heard: stops it, or starts it again. Whether it was heard.
    pub(crate) fn run_reference(&mut self) -> bool {
        if self.references.heard {
            let runs = self.reference_runs();
            self.engine.run_reference(!runs);
        }
        self.references.heard
    }

    /// The project goes: its list with it.
    pub(crate) fn forget_references(&mut self) {
        self.hear_mix(false);
        self.engine.set_reference(None);
        // The window's scroll and a file still being read are the old one's too.
        self.references = References::default();
    }

    // The list.

    /// Takes in the list kept with a project.
    pub(crate) fn restore_references(&mut self, list: Vec<Entry>, chosen: usize) {
        self.references.chosen = if chosen < list.len() { chosen } else { 0 };
        self.references.list = list;
    }

    pub(crate) fn add_reference_command(&mut self, file: &str) {
        if !file.trim().is_empty() {
            return self.add_references(vec![PathBuf::from(file.trim())]);
        }
        self.open_task(Lower::Reference);
        #[cfg(target_os = "macos")]
        if self.finder
            && let Some(ctx) = self.imports_ctx()
        {
            let sounds = [&["wav", "wave"][..], &moody_engine::decode::extensions()].concat();
            let message = "Choose a recording to hold the mix against";
            if crate::picker::choose_files(&ctx, message, "Add", &sounds, self.references.picked.clone()) {
                return;
            }
        }
        self.message = "Drop a recording on the Reference window".into();
    }

    /// Puts files on the list, the first of them chosen. They are looked at on their own thread.
    fn add_references(&mut self, files: Vec<PathBuf>) {
        let mut first = None;
        for file in files {
            let file = moody_core::canonical(&file).unwrap_or(file);
            let at = self.references.list.iter().position(|e| e.file == file).unwrap_or_else(|| {
                self.references.list.push(Entry { fresh: true, ..Entry::new(file, None, None) });
                self.references.list.len() - 1
            });
            // Back where it was not there before.
            self.references.list[at].trouble = None;
            first.get_or_insert(at);
        }
        if let Some(at) = first {
            self.choose_reference(at);
        }
    }

    fn choose_reference(&mut self, n: usize) {
        self.references.chosen = n;
        self.references.held = None;
        let Some(entry) = self.references.list.get_mut(n) else { return };
        // Looked for again: it may be back.
        entry.trouble = None;
        self.message = format!("Reference: {}", entry.name());
    }

    fn remove_reference(&mut self, n: usize) {
        if n >= self.references.list.len() {
            return;
        }
        let entry = self.references.list.remove(n);
        self.references.held = None;
        if n < self.references.chosen || self.references.chosen == self.references.list.len() {
            self.references.chosen = self.references.chosen.saturating_sub(1);
        }
        if self.references.list.is_empty() {
            self.hear_mix(true);
            self.engine.set_reference(None);
            self.references.made = None;
        }
        self.message = format!("{} is off the list; its file stays", entry.name());
    }

    pub(crate) fn reference_name(&self) -> String {
        self.references.now().map(Entry::name).unwrap_or_default()
    }

    /// What has to be read for the one chosen to be heard; none without one, or while its
    /// passage is being dragged.
    fn wanted_reference(&self) -> Option<Wanted> {
        let entry = self.references.now().filter(|e| e.trouble.is_none() && self.references.held.is_none())?;
        Some(Wanted { file: entry.file.clone(), passage: entry.passage, rate: self.engine.rate() })
    }

    /// Each frame: takes in what was read, asks for what is wanted next, one at a time, and
    /// follows the engine, which goes back to the mix by itself when the device changes.
    pub(crate) fn tick_references(&mut self, ctx: &egui::Context) {
        if self.references.heard && !self.engine.reference().is_some_and(|r| r.heard) {
            (self.references.heard, self.references.resume) = (false, false);
            self.message = "Back to the mix: the audio output changed".into();
        }
        let picked: Vec<PathBuf> = self.references.picked.borrow_mut().drain(..).collect();
        if !picked.is_empty() {
            self.add_references(picked);
        }
        while let Ok((asked, read)) = self.references.results.1.try_recv() {
            if self.references.asked.as_ref() == Some(&asked) {
                self.references.asked = None;
                self.take_reference(asked, read);
                // This frame may be drawn already, still saying that it reads.
                ctx.request_repaint();
            }
        }
        let idle = self.references.asked.is_none();
        let needed = self.references.want || self.references.heard || self.panel_shown(Lower::Reference);
        let next = || {
            let now = self.wanted_reference().filter(|w| self.references.made.as_ref() != Some(w));
            // One not chosen is read once, for its passage and how loud that is.
            let mut others = self.references.list.iter().filter(|e| e.passage.is_none() && e.trouble.is_none());
            now.or_else(|| others.next().map(|e| Wanted { file: e.file.clone(), passage: None, rate: None }))
        };
        if let Some(wanted) = (idle && needed).then(next).flatten() {
            self.references.asked = Some(wanted.clone());
            let (done, ctx) = (self.references.results.0.clone(), ctx.clone());
            std::thread::spawn(move || {
                let read = read(&wanted);
                let _ = done.send((wanted, read));
                ctx.request_repaint();
            });
        }
        self.start_reference();
        if self.references.asked.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        if self.reference_runs() {
            self.repaint_moving(ctx);
        }
    }

    fn take_reference(&mut self, asked: Wanted, read: Result<Read, String>) {
        // Taken off the list meanwhile.
        let Some(n) = self.references.list.iter().position(|e| e.file == asked.file) else { return };
        let chosen = n == self.references.chosen;
        let entry = &mut self.references.list[n];
        let read = match read {
            Ok(read) => read,
            Err(why) => {
                let there = entry.file.is_file();
                let why = if there { format!("cannot be read: {why}") } else { "the file is not there".into() };
                let (name, fresh) = (entry.name(), entry.fresh);
                entry.trouble = Some(why.clone());
                if fresh {
                    self.remove_reference(n);
                }
                if chosen {
                    self.references.want = false;
                    if !self.references.list.is_empty() {
                        self.hear_mix(true);
                    }
                }
                return self.message = format!("{name}: {why}");
            }
        };
        entry.secs = Some(read.secs);
        // Another passage was chosen since: that one is read next.
        if entry.passage != asked.passage {
            return;
        }
        (entry.passage, entry.lufs, entry.fresh) = (Some(read.passage), Some(read.lufs).filter(|l| l.is_finite()), false);
        if chosen {
            self.references.bins = Some((asked.file.clone(), read.bins));
            if read.reference.is_some() {
                self.engine.set_reference(read.reference);
            }
            self.references.made = Some(Wanted { passage: Some(read.passage), ..asked });
        }
    }

    // The window.

    /// Where the window's parts are, while it is shown.
    pub fn reference_layout(&self) -> Option<ReferenceLayout> {
        self.shown_zone(Lower::Reference).map(|zone| self.reference_layout_in(zone))
    }

    fn reference_layout_in(&self, zone: Rect) -> ReferenceLayout {
        let room = zone.shrink(PAD);
        let (ground, words) = kit::reference::words_at(room.min);
        let mut top = ground.bottom() + GAP;
        let wave = self.references.now().map(|_| Rect::from_min_size(pos2(room.left(), top), vec2(room.width(), WAVE_H)));
        if let Some(wave) = wave {
            top = wave.bottom() + GAP;
        }
        let list = Rect::from_min_max(pos2(room.left(), top), pos2(room.right(), room.bottom().max(top)));
        let line = |n: usize| {
            Rect::from_min_size(pos2(list.left(), top + n as f32 * ROW_STEP - self.references.scroll), vec2(list.width(), ROW_H))
        };
        let rows = (0..self.references.list.len())
            .map(|n| {
                let rect = line(n);
                let remove = Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), vec2(18.0, 18.0));
                ReferenceRow { n, rect, remove }
            })
            .filter(|row| row.rect.intersects(list))
            .collect();
        let count = self.references.list.len();
        let all = count as f32 * ROW_STEP + ROW_H;
        ReferenceLayout { zone, words, wave, list, rows, add: line(count), all }
    }

    /// Escape: a passage being dragged goes back to what it was. Whether one was.
    pub(crate) fn reference_escape(&mut self) -> bool {
        let Some(held) = self.references.held.take() else { return false };
        self.set_passage(held.before);
        true
    }

    fn set_passage(&mut self, passage: (f64, f64)) {
        let chosen = self.references.chosen;
        if let Some(entry) = self.references.list.get_mut(chosen) {
            entry.passage = Some(passage);
        }
    }

    pub(crate) fn reference_panel(&mut self, ui: &mut egui::Ui, painter: &Painter, zone: Rect) {
        let part = self.part_of(Lower::Reference);
        let pointer = self.pointer_in(part, zone);
        let events = self.turned(&pointer);
        let layout = self.reference_layout_in(zone);
        // A file let go here is a reference, not a track.
        if pointer.over.is_some() && self.files_dropped() {
            let files = self.take_dropped(part).iter().map(|f| f.path().to_path_buf()).collect();
            self.did(places::REF_WINDOW, Kind::Drop);
            self.add_references(files);
        }
        if let Some(held) = self.references.held {
            self.drag_passage(held, &layout, &pointer);
        } else if let Some(p) = pointer.press() {
            self.press_reference(&layout, p);
        }
        let turned = crate::scroll::wheel(&events).y;
        if turned != 0.0 && pointer.over.is_some() {
            self.did(places::REF_WINDOW, Kind::Wheel);
            self.references.scroll -= turned;
        }
        let layout = self.reference_layout_in(zone);
        self.references.scroll = self.references.scroll.clamp(0.0, (layout.all - layout.list.height()).max(0.0));
        let layout = self.reference_layout_in(zone);
        let over = pointer.over.filter(|_| self.references.held.is_none());
        if let Some(p) = over {
            self.reference_tips(&layout, p, &pointer);
        }
        if self.references.held.is_some() || over.is_some_and(|p| layout.at(p).0 == places::REF_WAVE) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        self.draw_reference(painter, &layout, over, pointer.down);
    }

    fn press_reference(&mut self, layout: &ReferenceLayout, p: Pos2) {
        let (place, n) = layout.at(p);
        self.press_on(place);
        match (place, n) {
            (places::REF_WORDS, _) => {
                self.does(Kind::Click);
                let reference = layout.words[1].contains(p);
                if reference != (self.references.heard || self.references.want) {
                    self.toggle_reference();
                }
            }
            (places::REF_ROW, Some(n)) => {
                self.does(Kind::Click);
                self.choose_reference(n);
            }
            (places::REF_REMOVE, Some(n)) => {
                self.does(Kind::Click);
                self.remove_reference(n);
            }
            (places::REF_ADD, _) => {
                self.does(Kind::Click);
                self.run_command(ADD, Value::Null);
            }
            (places::REF_WAVE, _) => {
                let entry = self.references.now();
                if let (Some(wave), Some((secs, before))) = (layout.wave, entry.and_then(|e| Some((e.secs?, e.passage?)))) {
                    let from = ((p.x - wave.left()) / wave.width()).clamp(0.0, 1.0) as f64 * secs;
                    self.references.held = Some(Held { from, before, moved: false });
                }
            }
            _ => {}
        }
    }

    /// Follows a drag over the waveform: the passage is from where it began to the pointer.
    fn drag_passage(&mut self, mut held: Held, layout: &ReferenceLayout, pointer: &Pointer) {
        let secs = self.references.now().and_then(|e| e.secs);
        if let (Some(p), Some(wave), Some(secs)) = (pointer.hover, layout.wave, secs) {
            let at = ((p.x - wave.left()) / wave.width()).clamp(0.0, 1.0) as f64 * secs;
            if held.moved || (at - held.from).abs() >= LEAST_PASSAGE.min(secs) {
                self.does(Kind::Drag);
                held.moved = true;
                let least = LEAST_PASSAGE.min(secs);
                let from = held.from.min(at).min(secs - least);
                self.set_passage((from, held.from.max(at).max(from + least)));
            }
        }
        self.references.held = (pointer.down && !pointer.released).then_some(held);
    }

    fn reference_tips(&self, layout: &ReferenceLayout, p: Pos2, pointer: &Pointer) {
        let (place, n) = layout.at(p);
        let entry = n.and_then(|n| self.references.list.get(n));
        match (place, entry) {
            (places::REF_WORDS, _) => {
                let n = usize::from(layout.words[1].contains(p));
                self.tip(pointer, layout.words[n], ["Hear the mix", "Hear the reference in its place"][n], TOGGLE);
            }
            (places::REF_WAVE, _) => {
                self.tip(pointer, layout.wave.unwrap_or(Rect::NOTHING), "Drag to choose the passage that repeats", "");
            }
            (places::REF_REMOVE, _) => {
                let remove = layout.rows.iter().find(|row| Some(row.n) == n).map_or(Rect::NOTHING, |row| row.remove);
                self.tip(pointer, remove, "Take it off the list; the file stays", "");
            }
            (places::REF_ROW, Some(entry)) => {
                let row = layout.rows.iter().find(|row| Some(row.n) == n).map_or(Rect::NOTHING, |row| row.rect);
                self.tip(pointer, row, entry.file.to_string_lossy(), "");
            }
            _ => {}
        }
    }

    /// What the reference is turned by, for the window and the bar.
    fn reference_gain(&self) -> String {
        match self.engine.reference() {
            Some(r) if r.held_back => r.gain_db.map_or(String::new(), |db| format!("{}, as far as its peaks allow", signed(db))),
            Some(r) => r.gain_db.map(signed).unwrap_or_default(),
            None => String::new(),
        }
    }

    fn draw_reference(&self, painter: &Painter, layout: &ReferenceLayout, over: Option<Pos2>, down: bool) {
        let t = &self.theme;
        let state = |r: Rect| State::at(r, over, down);
        painter.rect_filled(layout.zone, 0.0, t.panel);
        let ground = layout.zone.min + vec2(PAD, PAD);
        kit::reference::words(painter, t, ground, self.references.heard, layout.words.map(state));
        let small = || FontId::monospace(11.0);
        let y = layout.words[0].center().y;
        let mut left = layout.words[1].right() + 3.0 + PAD;
        let key = self.key_label(TOGGLE).unwrap_or_default();
        let key = painter.text(pos2(layout.zone.right() - PAD, y), Align2::RIGHT_CENTER, key, small(), t.dim);
        let gain = self.reference_gain();
        let known = self.engine.reference().is_some_and(|r| r.gain_db.is_some());
        let gain = match (self.references.now(), &self.references.made, known) {
            (None, ..) => String::new(),
            (_, None, _) => String::new(),
            (.., false) => "play the mix a moment to match it".into(),
            (.., true) if gain.contains(',') => gain,
            (.., true) => format!("{gain} to match"),
        };
        let gain = crate::scroll::fitted(painter, gain, small(), t.dim, (key.left() - GAP - left).max(0.0));
        painter.galley(pos2(left, y - gain.size().y / 2.0), gain, t.dim);

        if let (Some(rect), Some(entry)) = (layout.wave, self.references.now()) {
            let bins = self.references.bins.as_ref().filter(|(file, _)| *file == entry.file).map(|(_, bins)| &bins[..]);
            match (bins, entry.passage, entry.secs, &entry.trouble) {
                (Some(bins), Some((from, to)), Some(secs), None) => {
                    let playing =
                        self.references.made.as_ref().is_some_and(|m| m.file == entry.file && m.passage == entry.passage);
                    let at = self.engine.reference().filter(|r| r.heard && playing).map(|r| (from + r.secs) / secs);
                    let says = format!("{} – {}", time(from.round()), time(to.round()));
                    let wave = kit::reference::Wave { bins, passage: (from / secs, to / secs), says: &says, at };
                    kit::reference::wave(painter, t, rect, &wave);
                }
                (.., trouble) => {
                    painter.rect_filled(rect, 6.0, t.groove);
                    let says = trouble.clone().unwrap_or_else(|| "Reading it…".into());
                    painter.text(rect.center(), Align2::CENTER_CENTER, says, FontId::proportional(12.0), t.dim);
                }
            }
        }
        let list = painter.with_clip_rect(layout.list.intersect(painter.clip_rect()));
        let shown = |r: Rect| state(r.intersect(layout.list));
        for row in &layout.rows {
            let Some(entry) = self.references.list.get(row.n) else { continue };
            let chosen = row.n == self.references.chosen;
            if chosen || shown(row.rect) != State::Rest {
                list.rect_filled(row.rect, 5.0, if chosen { t.button_hover } else { t.button });
            }
            let y = row.rect.center().y;
            let says = match (&entry.trouble, entry.lufs) {
                (Some(_), _) => "not there".to_string(),
                (None, Some(lufs)) => format!("{lufs:.1} LUFS").replace('-', "−"),
                (None, None) => String::new(),
            };
            let ink = if entry.trouble.is_some() { t.armed } else { t.dim };
            let said = list.text(pos2(row.remove.left() - 6.0, y), Align2::RIGHT_CENTER, says, FontId::monospace(10.5), ink);
            left = row.rect.left() + 8.0;
            let name = entry.file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let ink = if entry.trouble.is_some() { t.dim } else { t.text };
            let name = crate::scroll::fitted(&list, name, FontId::proportional(12.0), ink, (said.left() - 8.0 - left).max(0.0));
            list.galley(pos2(left, y - name.size().y / 2.0), name, ink);
            button::close(&list, t, row.remove, shown(row.remove));
        }
        let lit = shown(layout.add) != State::Rest || (!self.hand.files_over().is_empty());
        if lit {
            list.rect_filled(layout.add, 5.0, t.button);
        }
        let at = pos2(layout.add.left() + 8.0, layout.add.center().y);
        let ink = if lit { t.text } else { t.dim };
        list.text(at, Align2::LEFT_CENTER, "+ Add a recording, or drop one here", FontId::proportional(12.0), ink);
        let bar = Rect::from_min_max(
            pos2(layout.zone.right() - 6.0, layout.list.top()),
            pos2(layout.zone.right() - 3.5, layout.list.bottom()),
        );
        crate::scroll::draw_bar(painter, t, bar, layout.list.height(), layout.all, self.references.scroll);
    }

    // In the main window.

    /// *Ref*, among the monitor's buttons: whether it is lit, and what its tip says.
    pub(crate) fn reference_button(&self) -> (bool, &'static str) {
        match self.references.heard {
            true => (true, "Back to the mix"),
            false => (false, "Hear the reference in the mix’s place; right click for its window"),
        }
    }

    /// The bar over the foot of the lanes and its button, while the reference is heard.
    pub fn reference_notice(&self) -> Option<(Rect, Rect)> {
        self.references.notice
    }

    fn notice(&self, painter: &Painter) -> kit::reference::Notice {
        let lanes = self.layout().lanes;
        let margin = kit::voice::MARGIN;
        let room = lanes.width() - 2.0 * margin;
        let lay = |foot: f32| {
            kit::reference::notice(painter, pos2(lanes.center().x, foot), room, &self.reference_name(), &self.reference_gain())
        };
        let notice = lay(lanes.bottom() - margin);
        // Over the voice's words, where they are in its way.
        let words = self.words_at_foot().filter(|r| r.intersects(notice.rect.expand(4.0)));
        words.map_or(notice, |r| lay(r.top() - 8.0))
    }

    /// Takes the bar's pointer, before the lanes under it.
    pub(crate) fn reference_notice_ui(&mut self, ui: &egui::Ui) {
        self.references.notice = None;
        if !self.references.heard {
            return;
        }
        let notice = self.notice(ui.painter());
        let pointer = self.pointer_in(Part::Reference, notice.rect);
        self.references.notice = Some((notice.rect, notice.back));
        self.references.over_back = State::at(notice.back, pointer.over, pointer.down);
        if let Some(p) = pointer.press() {
            if notice.back.contains(p) {
                self.did(places::REF_BACK, Kind::Click);
                self.toggle_reference();
            } else {
                self.did(places::REF_NOTICE, Kind::Click);
            }
        }
    }

    /// Over the tracks while it is not the mix that is heard: the rows faded, and the bar.
    pub(crate) fn draw_reference_heard(&self, painter: &Painter, rows: Rect) {
        if self.references.heard {
            painter.rect_filled(rows, 0.0, self.theme.bg.gamma_multiply(1.0 - FADED));
            self.notice(painter).paint(painter, &self.theme, self.references.over_back);
        }
    }

    /// The position display while the reference is heard, in `rect`: its name and its time.
    pub(crate) fn draw_reference_position(&self, painter: &Painter, rect: Rect) {
        let t = &self.theme;
        painter.rect_filled(rect, 6.0, t.groove);
        painter.rect_filled(rect, 6.0, t.reference.gamma_multiply(0.22));
        button::edge(painter, rect, 6.0, t.reference);
        let from = self.references.now().and_then(|e| e.passage).map_or(0.0, |p| p.0);
        let at = from + self.engine.reference().map_or(0.0, |r| r.secs);
        let label = |x: f32, align: Align2, says: &str| {
            painter.text(pos2(x, rect.top() + 14.0), align, says, FontId::proportional(8.0), t.text);
        };
        let (left, right) = (rect.left() + 12.0, rect.right() - 12.0);
        label(left, Align2::LEFT_BOTTOM, "REFERENCE");
        label(right, Align2::RIGHT_BOTTOM, "TIME");
        let foot = rect.bottom() - 5.0;
        let time = painter.text(pos2(right, foot), Align2::RIGHT_BOTTOM, time(at), FontId::monospace(12.0), t.text);
        let name = crate::scroll::fitted(painter, self.reference_name(), font::bold(13.0), t.text, time.left() - 8.0 - left);
        painter.galley(pos2(left, foot - name.size().y), name, t.text);
    }

    /// The list as the view file keeps it: a file in the project's folder by its place there.
    pub(crate) fn kept_references(&self) -> Vec<crate::viewfile::KeptReference> {
        let folder = self.store().map(|s| s.dir());
        let kept = |e: &Entry| crate::viewfile::KeptReference {
            file: folder.and_then(|dir| e.file.strip_prefix(dir).ok()).unwrap_or(&e.file).to_string_lossy().into_owned(),
            passage: e.passage,
            lufs: e.lufs,
        };
        // Not one that is still to show that it can be read.
        self.references.list.iter().filter(|e| !e.fresh).map(kept).collect()
    }

    pub(crate) fn chosen_reference(&self) -> usize {
        self.references.chosen
    }
}

/// The list from the view file, of the project in `folder`.
pub(crate) fn entries(kept: Vec<crate::viewfile::KeptReference>, folder: &Path) -> Vec<Entry> {
    kept.into_iter().map(|k| Entry::new(folder.join(k.file), k.passage, k.lufs)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_begins_with_its_loudest_stretch() {
        let mut power = vec![1.0; 100];
        power[60..75].fill(4.0);
        let (from, to) = loudest(&power, 200.0);
        assert!((from, to) == (120.0, 150.0), "{from} {to}");
        assert_eq!(loudest(&[1.0; 100], 200.0), (0.0, 30.0), "as loud everywhere: from its start");
        assert_eq!(loudest(&power, 12.0), (0.0, 12.0), "a short one whole");
    }
}
