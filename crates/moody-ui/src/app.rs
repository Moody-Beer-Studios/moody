//! The window: owns the session, the engine and the view, and turns keys and pointer
//! gestures into actions. Nothing here changes the document except through the session.

use crate::peaks::Peaks;
use crate::theme::*;
use crate::timeline::Press;
use eframe::egui::{self, Key};
use moody_core::{Error, Session};
use moody_engine::{Audio, Engine, Event, Media};
use moody_model::{Colour, Item, Op, Parent, Project, Source, SourceId, Track, TrackId, TrackSlot};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(crate) const TOOLS: [&str; 9] = ["Select", "Range", "Split", "Glue", "Erase", "Mute", "Draw", "Stretch", "Listen"];
/// The tools that do something so far.
pub(crate) const TOOL_READY: [bool; 9] = [true, false, true, false, true, true, false, false, false];
const TOOL_KEYS: [Key; 9] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];

pub(crate) const SELECT: usize = 0;
pub(crate) const SPLIT: usize = 2;
pub(crate) const ERASE: usize = 4;
pub(crate) const MUTE: usize = 5;

pub struct App {
    pub(crate) session: Session,
    pub(crate) engine: Engine,
    pub(crate) media: Media,
    pub(crate) peaks: HashMap<SourceId, Peaks>,
    audio: bool,
    /// Where the lanes were drawn last frame.
    pub(crate) lanes: egui::Rect,
    /// Files named on the command line, imported on the first frame.
    pending: Vec<PathBuf>,
    /// The document revision the engine was last given.
    synced: Option<u64>,
    frames: u64,
    /// What the user asked for; the engine follows within a buffer.
    pub(crate) playing: bool,
    /// The last position the engine reported and when it changed, to move the playhead
    /// smoothly between audio callbacks.
    heard: (f64, Instant),
    /// After a seek, until when the engine's old position is ignored.
    hold_until: Option<Instant>,
    pub(crate) message: String,

    // The camera and gesture state, as tuned in the feel spike.
    pub(crate) pps: f64,
    pub(crate) scroll_t: f64,
    pub(crate) track_h: f32,
    pub(crate) scroll_y: f32,
    pub(crate) wave_zoom: f32,
    pub(crate) tool: usize,
    prev_tool: usize,
    tool_down: Option<(usize, Instant)>,
    pub(crate) press: Press,
    pub(crate) follow: bool,
    pub(crate) reveal: bool,
    shuttle: f64,
    glide_back: bool,
    glide_fwd: bool,
    pub(crate) view_dur: f64,
    pub(crate) view_h: f32,
    pub(crate) mid_pan: bool,
    pub(crate) wheel_pending: Option<(f64, egui::Vec2, egui::Modifiers, f32, f32)>,
    pub(crate) last_phys_wheel: f64,
    pub(crate) mid_released_at: f64,
    pub(crate) min_pps: f64,
    pub(crate) cmd_gesture: bool,
    pub(crate) last_wheel: f64,

    started: Instant,
    startup_ms: Option<f32>,
    cpu_ms: f32,
}

impl App {
    /// `files` are imported as one track each on the first frame. With `audio` off no
    /// output device is opened, which is how the tests run the window.
    pub fn new(files: Vec<PathBuf>, started: Instant, audio: bool) -> Self {
        Self {
            audio,
            lanes: egui::Rect::NOTHING,
            session: Session::new(Project::new()),
            engine: Engine::new(),
            media: Media::new(),
            peaks: HashMap::new(),
            pending: files,
            synced: None,
            frames: 0,
            playing: false,
            heard: (0.0, Instant::now()),
            hold_until: None,
            message: String::new(),
            pps: 60.0,
            scroll_t: 0.0,
            track_h: 72.0,
            scroll_y: 0.0,
            wave_zoom: 1.0,
            tool: SELECT,
            prev_tool: SELECT,
            tool_down: None,
            press: Press::None,
            follow: true,
            reveal: false,
            shuttle: 0.0,
            glide_back: false,
            glide_fwd: false,
            view_dur: 100.0,
            view_h: 600.0,
            mid_pan: false,
            wheel_pending: None,
            last_phys_wheel: -1.0,
            mid_released_at: -1.0,
            min_pps: 1.0,
            cmd_gesture: false,
            last_wheel: -1.0,
            started,
            startup_ms: None,
            cpu_ms: 0.0,
        }
    }

    pub(crate) fn cursor(&self) -> f64 {
        self.session.view().cursor
    }

    /// Runs an action. An action with nothing to work on is not an error worth showing.
    pub(crate) fn act(&mut self, id: &str, args: Value) {
        let before = self.cursor();
        let result = self.session.run(id, args);
        self.settle(result, before);
    }

    /// Runs an action as the current state of a drag (see `Session::preview`).
    pub(crate) fn preview(&mut self, id: &str, args: Value) {
        let before = self.cursor();
        let result = self.session.preview(id, args);
        self.settle(result, before);
    }

    fn settle(&mut self, result: Result<(), Error>, cursor_before: f64) {
        match result {
            Ok(()) | Err(Error::Disabled(_)) => {}
            Err(e) => self.message = e.to_string(),
        }
        let cursor = self.cursor();
        if cursor != cursor_before {
            self.reveal = true;
            if self.playing {
                self.seek(cursor);
            }
        }
    }

    fn seek(&mut self, secs: f64) {
        self.engine.seek(secs);
        self.heard = (secs, Instant::now());
        self.hold_until = Some(Instant::now() + Duration::from_millis(80));
    }

    fn toggle_play(&mut self) {
        if self.playing {
            self.engine.stop();
            self.playing = false;
        } else {
            self.seek(self.cursor());
            self.engine.play();
            self.playing = true;
            self.follow = true;
        }
    }

    /// Adds a WAV file as an item at `at` seconds, on `track` or on a new track.
    pub(crate) fn import(&mut self, path: &Path, at: f64, track: Option<TrackId>) {
        let audio = match Audio::load_wav(path) {
            Ok(audio) => audio,
            Err(e) => return self.message = e.to_string(),
        };
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let source = Source {
            id: SourceId::new(),
            path: path.to_string_lossy().to_string(),
            hash: String::new(),
            rate: audio.rate,
            channels: audio.channels.len() as u16,
            frames: audio.frames() as u64,
        };
        let item = Item::new(source.id, at.max(0.0), audio.secs(), 0.0);
        self.peaks.insert(source.id, Peaks::build(&audio));
        self.media.insert(source.id, audio);
        let composition = self.session.view().composition;
        // Until project folders exist there is no import action; this is the one edit
        // the window makes by hand.
        let result = self.session.edit("Import audio", |t| {
            t.apply(Op::AddSource(source))?;
            let lane = match track.and_then(|id| t.project().track(id)) {
                Some(track) => track.lanes[0].id,
                None => {
                    let index = t.composition().tracks.len();
                    let mut track = Track::new(name);
                    let [r, g, b] = PALETTE[index % PALETTE.len()];
                    track.props.colour = Some(Colour(r, g, b));
                    let lane = track.lanes[0].id;
                    t.apply(Op::InsertTrack { slot: TrackSlot { parent: Parent::Composition(composition), index }, track })?;
                    lane
                }
            };
            t.apply(Op::InsertItem { lane, item })
        });
        if let Err(e) = result {
            self.message = e.to_string();
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        let mut actions: Vec<(&str, Value)> = Vec::new();
        let mut toggle_play = false;
        let mut escape = false;
        let mut zoom: Option<(f64, bool)> = None;
        let mut glide = 0.0;
        ctx.input(|i| {
            let (cmd, shift) = (i.modifiers.command, i.modifiers.shift);
            for (n, key) in TOOL_KEYS.iter().enumerate() {
                if i.key_pressed(*key) && self.tool_down.is_none() && !cmd {
                    self.prev_tool = self.tool;
                    self.tool = n;
                    self.tool_down = Some((n, Instant::now()));
                }
                if i.key_released(*key)
                    && let Some((held, since)) = self.tool_down
                    && held == n
                {
                    // Tap = switch tool. Hold = borrow the tool, then return.
                    if since.elapsed().as_millis() > 300 {
                        self.tool = self.prev_tool;
                    }
                    self.tool_down = None;
                }
            }
            toggle_play = i.key_pressed(Key::Space);
            escape = i.key_pressed(Key::Escape);
            // The bindings below are fixed until the keymap file exists (A-3).
            if cmd {
                if i.key_pressed(Key::Z) {
                    actions.push((if shift { "edit.redo" } else { "edit.undo" }, Value::Null));
                }
                for (key, action) in [(Key::D, "item.duplicate"), (Key::A, "select.all_items"), (Key::T, "track.add")] {
                    if i.key_pressed(key) {
                        actions.push((action, Value::Null));
                    }
                }
            } else {
                for (key, action) in [(Key::S, "item.split_at_cursor"), (Key::M, "item.toggle_mute")] {
                    if i.key_pressed(key) {
                        actions.push((action, Value::Null));
                    }
                }
                if i.key_pressed(Key::Backspace) || i.key_pressed(Key::Delete) {
                    actions.push(("item.delete", Value::Null));
                }
                let bars = if shift { 4 } else { 1 };
                if i.key_pressed(Key::OpenBracket) || i.key_pressed(Key::OpenCurlyBracket) {
                    actions.push(("cursor.move_by_bars", json!({ "bars": -bars })));
                }
                if i.key_pressed(Key::CloseBracket) || i.key_pressed(Key::CloseCurlyBracket) {
                    actions.push(("cursor.move_by_bars", json!({ "bars": bars })));
                }
            }
            // ⌘ + bracket glides the playhead while held. Held state is tracked from the
            // physical key: with ⇧ the same key reports as `{` on press and `[` on release
            // (or the reverse), which would leave a phantom key down. Letting go of ⌘, or
            // losing focus, always clears it.
            for ev in &i.events {
                if let egui::Event::Key { key, physical_key, pressed, .. } = ev {
                    match physical_key.unwrap_or(*key) {
                        Key::OpenBracket | Key::OpenCurlyBracket => self.glide_back = *pressed,
                        Key::CloseBracket | Key::CloseCurlyBracket => self.glide_fwd = *pressed,
                        _ => {}
                    }
                }
            }
            if !cmd || !i.focused {
                self.glide_back = false;
                self.glide_fwd = false;
            }
            self.shuttle = 0.0;
            if cmd {
                self.shuttle = (self.glide_fwd as i32 - self.glide_back as i32) as f64;
                if i.key_pressed(Key::Equals) || i.key_pressed(Key::Plus) {
                    zoom = Some((1.25, i.modifiers.alt));
                } else if i.key_pressed(Key::Minus) {
                    zoom = Some((0.8, i.modifiers.alt));
                }
            }
            if self.shuttle != 0.0 {
                // A fraction of the screen per second, whatever the zoom; ⇧ is the fast gear.
                let speed = if shift { 0.9 } else { 0.3 };
                glide = self.shuttle * speed * self.view_dur * i.stable_dt as f64;
            }
        });

        if escape {
            if self.session.previewing() {
                self.session.cancel_preview();
                self.press = Press::None;
            } else {
                self.act("select.none", Value::Null);
            }
        }
        if toggle_play {
            self.toggle_play();
        }
        for (id, args) in actions {
            self.act(id, args);
        }
        if glide != 0.0 {
            self.act("cursor.move_by", json!({ "seconds": glide }));
        }
        if let Some((step, tracks)) = zoom {
            if tracks {
                // Keep the selected track in place; bring it to the centre first if it is
                // off screen. With no selection, zoom around the centre.
                let mid = self.view_h * 0.5;
                let anchor = match self.selection_y() {
                    Some(y) if y >= 0.0 && y <= self.view_h => y,
                    Some(y) => {
                        self.scroll_y = (self.scroll_y + y - mid).max(0.0);
                        mid
                    }
                    None => mid,
                };
                self.zoom_tracks(step as f32, anchor);
            } else {
                // Anchor at the playhead when it is on screen, else at the centre.
                let view_w = self.view_dur * self.pps;
                let x = (self.cursor() - self.scroll_t) * self.pps;
                let anchor = if x >= 0.0 && x <= view_w { x } else { view_w * 0.5 };
                self.zoom_time(step, anchor as f32);
            }
        }
    }

    /// Start-up work that should not delay the first frame.
    fn first_frames(&mut self) {
        if self.frames == 1 {
            for path in std::mem::take(&mut self.pending) {
                self.import(&path, 0.0, None);
            }
            if self.audio {
                match self.engine.open() {
                    Ok(event) => self.note(&event),
                    Err(e) => self.message = format!("no audio output: {e}"),
                }
            }
        }
        self.frames += 1;
    }

    fn note(&mut self, event: &Event) {
        self.message = match event {
            Event::Opened { device, rate, channels } => format!("output: {device}, {rate} Hz, {channels} ch"),
            Event::Changed => "the output device changed; reopening".into(),
            Event::Failed(why) => format!("no audio output: {why}"),
        };
    }

    /// Keeps the engine and the playhead in step with the session.
    fn sync(&mut self, ctx: &egui::Context) {
        for event in self.engine.tick() {
            self.note(&event);
        }
        if self.synced != Some(self.session.revision()) {
            self.engine.set_project(self.session.project(), self.session.view().composition, &self.media);
            self.synced = Some(self.session.revision());
        }
        if self.playing {
            let now = Instant::now();
            if self.hold_until.is_some_and(|until| now >= until) {
                self.hold_until = None;
            }
            let pos = self.engine.pos();
            if self.hold_until.is_none() && pos != self.heard.0 {
                self.heard = (pos, now);
            }
            let shown = self.heard.0 + now.duration_since(self.heard.1).as_secs_f64().min(0.05);
            self.session.view_mut().cursor = shown;
            ctx.request_repaint();
        } else {
            // Device changes are noticed in `tick`, so keep ticking while idle.
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (n, name) in TOOLS.iter().enumerate() {
                let colour = if n == self.tool {
                    ACCENT
                } else if TOOL_READY[n] {
                    DIM
                } else {
                    FAINT
                };
                let label = egui::RichText::new(format!("{} {}", n + 1, name)).color(colour).size(12.0);
                if ui.add(egui::Label::new(label).sense(egui::Sense::click())).clicked() {
                    self.tool = n;
                }
            }
            ui.separator();
            let tempo =
                self.session.project().composition(self.session.view().composition).map(|c| c.props.tempo).unwrap_or_default();
            let t = self.cursor();
            let beats = t / tempo.beat_secs();
            let position = format!(
                "{}.{}   {}:{:06.3}",
                (beats / tempo.beats_per_bar as f64) as u64 + 1,
                beats as u64 % tempo.beats_per_bar as u64 + 1,
                (t / 60.0) as u64,
                t % 60.0
            );
            ui.label(
                egui::RichText::new(if self.playing { "▶" } else { "■" })
                    .color(if self.playing { ACCENT } else { DIM })
                    .size(12.0),
            );
            ui.label(egui::RichText::new(position).color(TEXT).monospace().size(13.0));
            ui.separator();
            let grid = self.snap_grid();
            let (bar, whole) = (tempo.bar_secs(), tempo.beat_secs() * tempo.beat_unit as f64);
            let snap = if grid < bar { format!("1/{:.0}", whole / grid) } else { format!("{:.0} bar", grid / bar) };
            let info = format!("{:.0} bpm · {}/{} · snap {snap}", tempo.bpm, tempo.beats_per_bar, tempo.beat_unit);
            ui.label(egui::RichText::new(info).color(DIM).monospace().size(11.0));
        });
    }

    fn status_line(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let load = self.engine.load();
            let device = match (self.engine.device(), self.engine.rate()) {
                (Some(name), Some(rate)) => {
                    format!("{name} · {rate} Hz · load {:.0}% · {} xruns", load.average * 100.0, load.xruns)
                }
                _ => "no audio output".into(),
            };
            let undo = self.session.undo_title().map(|t| format!(" · undo: {t}")).unwrap_or_default();
            let text = format!("{device}{undo} · ui {:.1} ms · start {:.0} ms", self.cpu_ms, self.startup_ms.unwrap_or(0.0));
            ui.label(egui::RichText::new(text).color(DIM).monospace().size(11.0));
            if !self.message.is_empty() {
                ui.separator();
                ui.label(egui::RichText::new(&self.message).color(TEXT).size(11.0));
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }
}

/// Where things are on screen, for tests that drive the window with a simulated pointer.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    /// The area the lanes are drawn in; the ruler is above it and the headers to its left.
    pub lanes: egui::Rect,
    /// Points per second.
    pub pps: f64,
    /// The time at the left edge of the lanes.
    pub scroll_t: f64,
    pub track_h: f32,
}

impl App {
    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn layout(&self) -> Layout {
        Layout { lanes: self.lanes, pps: self.pps, scroll_t: self.scroll_t, track_h: self.track_h }
    }

    /// The last thing the window had to tell the user.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Builds one frame of the whole window.
    pub fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let frame_start = Instant::now();
        if self.startup_ms.is_none() {
            self.startup_ms = Some(self.started.elapsed().as_secs_f32() * 1000.0);
        }
        self.first_frames();
        self.sync(ctx);
        self.keys(ctx);
        if self.shuttle != 0.0 || self.frames < 3 {
            ctx.request_repaint();
        }

        egui::Panel::top("bar").frame(egui::Frame::new().fill(PANEL).inner_margin(8.0)).show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status").frame(egui::Frame::new().fill(PANEL).inner_margin(6.0)).show(ui, |ui| self.status_line(ui));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ui, |ui| self.timeline(ui));
        // An edit made this frame should be heard without waiting for the next one.
        self.sync(ctx);

        let cpu_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        self.cpu_ms = self.cpu_ms * 0.9 + cpu_ms * 0.1;
    }
}
