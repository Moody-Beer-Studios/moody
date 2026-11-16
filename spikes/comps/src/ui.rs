//! The window of the spike. Everything it shows of the audio comes from `eval_row`, and
//! every gesture is one model operation applied to the project as it was at the press, so
//! a drag is always a preview of exactly one operation.

use crate::audio::{BAR, BEAT, Bank, RATE, Source};
use crate::model::*;
use crate::play::{Input, Player};
use crate::rec::{self, Take};
use eframe::egui::{self, Color32, CursorIcon, FontId, Key, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use std::collections::HashSet;
use std::sync::Arc;

const HEADER_W: f32 = 150.0;
const RULER_H: f32 = 26.0;
pub const TRACK_H: f32 = 96.0;
pub const TAKE_H: f32 = 58.0;
const TITLE_H: f32 = 15.0;

const BG: Color32 = Color32::from_rgb(0x13, 0x14, 0x1a);
const PANEL: Color32 = Color32::from_rgb(0x1b, 0x1d, 0x25);
const LANE: Color32 = Color32::from_rgb(0x18, 0x1a, 0x21);
const TAKE_LANE: Color32 = Color32::from_rgb(0x20, 0x22, 0x2b);
const LINE: Color32 = Color32::from_rgb(0x2d, 0x30, 0x3c);
const TEXT: Color32 = Color32::from_rgb(0xe9, 0xea, 0xf1);
const DIM: Color32 = Color32::from_rgb(0xa3, 0xa7, 0xb9);
const ACCENT: Color32 = Color32::from_rgb(0xf4, 0xb6, 0x3f);
const RED: Color32 = Color32::from_rgb(0xe8, 0x5a, 0x5a);
const PALETTE: [[u8; 3]; 4] = [[0xe8, 0x89, 0xb6], [0x6a, 0xa9, 0xf2], [0x56, 0xc7, 0xb6], [0xe3, 0xbd, 0x55]];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Select,
    Split,
    Stretch,
    Comp,
    Mute,
}

const TOOLS: [(Tool, &str, Key); 5] = [
    (Tool::Select, "Select", Key::Num1),
    (Tool::Split, "Split", Key::Num2),
    (Tool::Stretch, "Stretch", Key::Num3),
    (Tool::Comp, "Comp", Key::Num4),
    (Tool::Mute, "Mute", Key::Num5),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zone {
    Body,
    TrimL,
    TrimR,
    FadeIn,
    FadeOut,
    Gain,
}

/// What is under the pointer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    None,
    Ruler,
    Item {
        track: usize,
        id: Id,
        zone: Zone,
    },
    Disclosure {
        track: usize,
        id: Id,
    },
    /// A fill point: where the playing take changes without a stored transition, at
    /// local time `at`. Drawn and grabbed like a transition.
    Fill {
        track: usize,
        comp: Id,
        at: f64,
    },
    Transition {
        track: usize,
        comp: Id,
        index: usize,
    },
    TakeItem {
        track: usize,
        comp: Id,
        take: Id,
        id: Id,
        zone: Zone,
    },
    TakeRow {
        track: usize,
        comp: Id,
        take: Id,
    },
    /// The name tag of a take's row. Only the Mute tool sees it.
    TakeHead {
        track: usize,
        comp: Id,
        take: Id,
    },
    /// The button in a track's header that arms it for recording.
    Arm {
        track: usize,
    },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sel {
    None,
    Item { track: usize, id: Id },
    Inner { track: usize, comp: Id, take: Id, id: Id },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Drag {
    None,
    Move,
    TrimL,
    TrimR,
    StretchL,
    StretchR,
    FadeIn,
    FadeOut,
    Gain,
    Slip,
    Transition,
    TransitionFade,
    Swipe,
    Copy,
}

struct Press {
    hit: Hit,
    drag: Drag,
    at: Pos2,
    orig: Project,
    moved: bool,
}

/// Where the rows are, for the gestures and for the tests.
#[derive(Clone)]
pub struct Layout {
    pub lanes: Rect,
    /// Per track: the top of its row, and how many take rows are open beneath it.
    pub rows: Vec<(f32, usize)>,
    pub pps: f64,
    pub scroll_t: f64,
}

impl Layout {
    pub fn x(&self, t: f64) -> f32 {
        self.lanes.left() + ((t - self.scroll_t) * self.pps) as f32
    }

    pub fn t(&self, x: f32) -> f64 {
        self.scroll_t + (x - self.lanes.left()) as f64 / self.pps
    }

    /// The band a track's items are in.
    pub fn track_y(&self, track: usize) -> (f32, f32) {
        let top = self.rows.get(track).map_or(0.0, |r| r.0);
        (top + 2.0, top + TRACK_H - 3.0)
    }

    /// The band of take row `k` beneath a track.
    pub fn take_y(&self, track: usize, k: usize) -> (f32, f32) {
        let top = self.rows.get(track).map_or(0.0, |r| r.0) + TRACK_H + k as f32 * TAKE_H;
        (top, top + TAKE_H - 2.0)
    }

    /// The button in a track's header that arms it.
    pub fn arm_rect(&self, track: usize) -> Rect {
        Rect::from_center_size(pos2(self.lanes.left() - 22.0, self.rows[track].0 + 16.0), vec2(18.0, 18.0))
    }

    pub fn item_rect(&self, track: usize, it: &Item) -> Rect {
        let (y0, y1) = self.track_y(track);
        Rect::from_min_max(pos2(self.x(it.start), y0), pos2(self.x(it.end()), y1))
    }

    /// A take's item as it lies under its comp: through the comp's time map.
    pub fn take_item_rect(&self, track: usize, comp: &Item, k: usize, it: &Item) -> Rect {
        let (y0, y1) = self.take_y(track, k);
        Rect::from_min_max(
            pos2(self.x(comp.from_content(it.start)), y0 + 1.0),
            pos2(self.x(comp.from_content(it.end())), y1 - 1.0),
        )
    }
}

/// The time map between a row and the timeline: the identity for a track, the comp's map
/// for a take.
#[derive(Clone, Copy)]
struct Map {
    start: f64,
    offset: f64,
    rate: f64,
}

impl Map {
    fn of(p: &Project, r: RowRef) -> Map {
        match r {
            RowRef::Take { track, comp, .. } => p.item(track, comp).map_or(Map { start: 0.0, offset: 0.0, rate: 1.0 }, |c| Map {
                start: c.start,
                offset: c.offset,
                rate: c.rate,
            }),
            RowRef::Track(_) => Map { start: 0.0, offset: 0.0, rate: 1.0 },
        }
    }
    fn out(&self, c: f64) -> f64 {
        self.start + (c - self.offset) / self.rate
    }
    fn inn(&self, t: f64) -> f64 {
        self.offset + (t - self.start) * self.rate
    }
}

fn target(hit: Hit) -> Option<(RowRef, Id)> {
    match hit {
        Hit::Item { track, id, .. } => Some((RowRef::Track(track), id)),
        Hit::TakeItem { track, comp, take, id, .. } => Some((RowRef::Take { track, comp, take }, id)),
        _ => None,
    }
}

fn zone_at(x: f32, y: f32, w: f32) -> Zone {
    if w < 24.0 {
        return Zone::Body;
    }
    if y < 12.0 && x < 14.0 {
        Zone::FadeIn
    } else if y < 12.0 && x > w - 14.0 {
        Zone::FadeOut
    } else if x < 6.0 {
        Zone::TrimL
    } else if x > w - 6.0 {
        Zone::TrimR
    } else if w > 90.0 && y < 9.0 && (x - w * 0.5).abs() < w * 0.15 {
        Zone::Gain
    } else {
        Zone::Body
    }
}

fn tint(c: [u8; 3], amount: f32, over: Color32) -> Color32 {
    let m = |a: u8, b: u8| (a as f32 * amount + b as f32 * (1.0 - amount)) as u8;
    Color32::from_rgb(m(c[0], over.r()), m(c[1], over.g()), m(c[2], over.b()))
}

/// What a frame draws, in three layers: grounds, then every waveform as one mesh, then
/// lines and text on top.
struct Draw {
    ground: Vec<(Rect, Shape)>,
    mesh: Mesh,
    over: Vec<(Rect, Shape)>,
}

impl Draw {
    fn text(&mut self, painter: &Painter, clip: Rect, at: Pos2, text: &str, size: f32, color: Color32) {
        let galley = painter.layout_no_wrap(text.to_string(), FontId::proportional(size), color);
        self.over.push((clip, Shape::galley(at, galley, color)));
    }

    fn line(&mut self, clip: Rect, a: Pos2, b: Pos2, width: f32, color: Color32) {
        self.over.push((clip, Shape::line_segment([a, b], Stroke::new(width, color))));
    }

    /// One span as a waveform between `x0` and `x1`, around `cy`.
    #[allow(clippy::too_many_arguments)]
    fn wave(&mut self, l: &Layout, bank: &Bank, s: &Span, x0: f32, x1: f32, cy: f32, half: f32, color: Color32) {
        let Some(src) = bank.sources.get(s.source) else { return };
        let xa = l.x(s.out_start).max(x0).max(l.lanes.left()).floor();
        let xb = l.x(s.out_end).min(x1).min(l.lanes.right());
        let col = 1.0 / l.pps;
        let base = self.mesh.vertices.len() as u32;
        let mut n = 0u32;
        let mut x = xa;
        while x <= xb {
            let t = l.t(x).clamp(s.out_start, s.out_end);
            let (lo, hi) = src.range(s.src_at(t), s.src_at(t + col));
            let amp = s.amp(t) * half;
            let top = (hi * amp).clamp(0.5, half);
            let bot = (-lo * amp).clamp(0.5, half);
            self.mesh.colored_vertex(pos2(x, cy - top), color);
            self.mesh.colored_vertex(pos2(x, cy + bot), color);
            if n > 0 {
                let i = base + n * 2;
                self.mesh.add_triangle(i - 2, i - 1, i);
                self.mesh.add_triangle(i - 1, i + 1, i);
            }
            n += 1;
            x += 1.0;
        }
    }
}

pub struct App {
    pub proj: Project,
    pub bank: Arc<Bank>,
    pub pps: f64,
    pub scroll_t: f64,
    pub scroll_y: f32,
    /// A ⌘-scroll zoom is under way: the rest of its gesture after ⌘ is let go is swallowed.
    cmd_gesture: bool,
    last_wheel: f64,
    pub tool: Tool,
    pub playhead: f64,
    pub playing: bool,
    pub sel: Sel,
    pub cur_track: usize,
    /// The comps that are open, by item id.
    pub open: HashSet<Id>,
    pub layout: Layout,
    /// The status line: what is under the pointer and what a drag there does.
    pub status: String,
    /// What the last command did, or why it did nothing.
    pub note: String,
    /// Never open an audio device.
    pub mute: bool,
    /// Whether a recording over what is there opens the comp it makes. O toggles it.
    pub record_opens: bool,
    /// The locators, seconds, and whether R records between them.
    pub left: f64,
    pub right: f64,
    pub punch: bool,
    /// Where bar 1 is, seconds: what is before it is the count-in.
    pub origin: f64,
    recording_from: Option<f64>,
    /// Record from the input device; otherwise a recording is cut from the bank's
    /// performances. Off unless main turns it on, so the tests never open a device.
    pub live: bool,
    /// The track R records on. With none armed, a simulated recording goes to the current track.
    pub armed: Option<usize>,
    /// The metronome, during playback and recording.
    pub click: bool,
    /// Where playback started: stopping returns there.
    pub play_from: Option<f64>,
    /// The track the recording that runs goes to.
    pub rec_track: usize,
    input: Option<Input>,
    /// The real recording that runs, as it comes in.
    pub take: Option<Take>,
    /// Where the real recording that is running started.
    pub rec: Option<f64>,
    press: Option<Press>,
    undo: Vec<Project>,
    redo: Vec<Project>,
    player: Option<Player>,
    sent: Arc<Vec<Span>>,
    recorded: usize,
}

impl App {
    pub fn new(proj: Project, bank: Arc<Bank>) -> Self {
        Self {
            proj,
            bank,
            pps: 62.0,
            scroll_t: 0.0,
            scroll_y: 0.0,
            cmd_gesture: false,
            last_wheel: 0.0,
            tool: Tool::Select,
            playhead: 2.0,
            playing: false,
            sel: Sel::None,
            cur_track: 0,
            open: HashSet::new(),
            layout: Layout { lanes: Rect::ZERO, rows: Vec::new(), pps: 62.0, scroll_t: 0.0 },
            status: String::new(),
            note: String::new(),
            mute: false,
            record_opens: true,
            left: 0.0,
            right: 0.0,
            punch: false,
            origin: 0.0,
            recording_from: None,
            live: false,
            armed: None,
            click: false,
            play_from: None,
            rec_track: 0,
            input: None,
            take: None,
            rec: None,
            press: None,
            undo: Vec::new(),
            redo: Vec::new(),
            player: None,
            sent: Arc::default(),
            recorded: 0,
        }
    }

    /// One command on the project, as one undo step.
    pub fn edit(&mut self, f: impl FnOnce(&mut Project)) {
        let before = self.proj.clone();
        f(&mut self.proj);
        // The one place after every edit: no empty take, no comp of one take.
        self.proj.tidy();
        if self.proj != before {
            self.undo.push(before);
            self.redo.clear();
        }
        debug_assert_eq!(self.proj.check(), Ok(()));
    }

    pub fn undo(&mut self) {
        if let Some(p) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.proj, p));
        }
    }

    pub fn redo(&mut self) {
        if let Some(p) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.proj, p));
        }
    }

    /// The finest power-of-two division of the beat whose lines are 12 points apart.
    fn snap_grid(&self) -> f64 {
        let mut g = BEAT / 16.0;
        while g * self.pps < 12.0 {
            g *= 2.0;
        }
        g
    }

    /// R: a take is recorded on the current track, two bars from the playhead.
    /// R: a take is recorded on the current track. With punch on, between the locators;
    /// without, two bars from the playhead.
    pub fn record(&mut self) {
        if self.punch && self.right > self.left {
            self.record_range(self.left, self.right - self.left);
        } else {
            self.record_range(self.playhead, 2.0 * BAR);
        }
    }

    /// Shift-R: the first starts a recording at the playhead, the second ends it where
    /// the playhead is then. (Nothing is really recorded: the take is cut from a source.)
    pub fn record_free(&mut self) {
        match self.recording_from.take() {
            None => {
                self.recording_from = Some(self.playhead);
                self.note = "Recording from the playhead: put the playhead where it should stop and press shift-R again.".into();
            }
            Some(from) if self.playhead > from + 0.05 => self.record_range(from, self.playhead - from),
            Some(_) => self.note = "The recording was given up: it would have ended before it began.".into(),
        }
    }

    fn record_range(&mut self, start: f64, len: f64) {
        let track = self.armed.unwrap_or(self.cur_track);
        let source = (self.recorded + 3) % self.bank.sources.len();
        self.recorded += 1;
        let whole = self.bank.sources[source].len();
        let len = len.min(whole);
        // The player played in time: the take is the source from where the song is.
        let offset = if start >= 0.0 && start + len <= whole { start } else { 0.0 };
        let mut made = None;
        self.edit(|p| made = p.record_at(track, start, len, source, offset));
        self.landed(track, made);
    }

    /// What a recording made: a plain item, or a comp it went into.
    fn landed(&mut self, track: usize, made: Option<Id>) {
        if let Some(id) = made {
            let comp = self.proj.item(track, id).and_then(Item::comp).map(|c| c.takes.len());
            self.note = match comp {
                Some(n) => {
                    if self.record_opens && !self.open.contains(&id) {
                        self.toggle_open(id);
                    }
                    format!(
                        "Recorded over what was there: a comp of {n} takes, the new one chosen where it was recorded. O sets whether that opens the comp."
                    )
                }
                None => "Recorded on empty track: a plain item. Record over it (R again) and it becomes a comp.".into(),
            };
            self.sel = Sel::Item { track, id };
        }
    }

    /// R with an input device: starts a recording at the playhead on the armed track, or
    /// stops the one that runs. With punch on it lands between the locators only and stops
    /// by itself at the right one.
    pub fn toggle_record(&mut self) {
        if self.rec.is_some() {
            self.finish_recording();
            return;
        }
        let Some(track) = self.armed else {
            self.note = "Nothing armed: arm a track first (the circle in its header, or A for the current track).".into();
            return;
        };
        {
            let Some(input) = &mut self.input else {
                self.note = "The input is not open: arm the track again.".into();
                return;
            };
            input.start();
            self.recorded += 1;
            let path = rec::wav_path(&recordings(), &self.proj.tracks[track].name, self.recorded);
            self.take = Some(Take::new(input.rate, RATE, Some(path)));
        }
        self.rec_track = track;
        self.rec = Some(self.playhead);
        if !self.playing {
            self.toggle_play();
        }
        self.note = if self.punch && self.right > self.left {
            "Recording: only between the locators. It stops by itself at the right one.".into()
        } else {
            "Recording from the playhead. R or Space stops.".into()
        };
    }

    /// The real recording becomes a take, by the same model call as a simulated one.
    fn finish_recording(&mut self) {
        let Some(start) = self.rec.take() else { return };
        let (end, anchor) = (self.playhead, self.anchor());
        if self.playing {
            self.toggle_play();
        }
        let (mut a, mut b) = (start, end);
        if self.punch && self.right > self.left {
            a = a.max(self.left);
            b = b.min(self.right);
        }
        let track = self.rec_track;
        let Some((source, saved)) = self.land_take(track, start, anchor) else { return };
        b = b.min(self.bank.sources[source].len());
        if b - a < 0.05 {
            self.note = format!("Nothing recorded: the playhead never came between the locators.{saved}");
            return;
        }
        let mut made = None;
        // The source lies on the timeline, so the take is the source from where it lies.
        self.edit(|p| made = p.record_at(track, a, b - a, source, a));
        self.landed(track, made);
        self.note += &saved;
    }

    /// What the input gave, as a source in the bank, on the project's timeline where it
    /// was played; and what to say about the file. None (and a note) if nothing came in.
    fn land_take(&mut self, track: usize, start: f64, anchor: Option<(u128, f64)>) -> Option<(usize, String)> {
        let Some(mut take) = self.take.take() else {
            self.note = "Nothing recorded: the input was closed.".into();
            return None;
        };
        // Without an input (a test hands the take over) the start stands in for the clock.
        let first = self.input.as_mut().and_then(|input| {
            let first = input.stop();
            take.feed(input.take());
            first
        });
        let (samples, path, error) = take.finish();
        let file = match (&path, error) {
            (_, Some(e)) => format!(" The WAV file could not be written: {e}."),
            (Some(p), None) => format!(" Saved as recordings/{}.", p.file_name().unwrap_or_default().to_string_lossy()),
            (None, None) => String::new(),
        };
        if samples.is_empty() {
            self.note = format!("Nothing recorded: no audio came from the input.{file}");
            return None;
        }
        let silent = if rec::is_silent(&samples) {
            " The input was silent: on macOS, allow the terminal the microphone (System Settings, Privacy & Security, Microphone) and start it again."
        } else {
            ""
        };
        let first = rec::place(first, anchor, start);
        let name = format!("{} {}", self.proj.tracks[track].name.to_lowercase(), self.recorded);
        let mut bank = (*self.bank).clone();
        let source = bank.add(Source::new(&name, RATE, rec::on_timeline(&samples, RATE, first)));
        self.set_bank(bank);
        self.proj.source_lens = self.bank.lens();
        Some((source, format!("{silent}{file}")))
    }

    /// A: arms the track for recording, or disarms it. One track at a time; the input is
    /// open while one is armed, and only then.
    pub fn arm(&mut self, track: usize) {
        if self.rec.is_some() {
            self.note = "Stop the recording first.".into();
            return;
        }
        if self.armed == Some(track) {
            self.armed = None;
            self.input = None;
            self.note = format!("{} disarmed.", self.proj.tracks[track].name);
            return;
        }
        let name = &self.proj.tracks[track].name;
        if self.live && self.input.is_none() {
            match Input::open() {
                Ok(input) => {
                    self.note = format!("{name} armed: R records from {} at {} Hz.", input.name, input.rate);
                    self.input = Some(input);
                }
                Err(e) => {
                    self.note = format!(
                        "Cannot record: {e}. On macOS the terminal needs the microphone (System Settings, Privacy & Security, Microphone)."
                    );
                    return;
                }
            }
        } else {
            self.note = format!("{name} armed: R records here{}.", if self.live { "" } else { " (simulated)" });
        }
        self.armed = Some(track);
    }

    /// C: the metronome on or off.
    pub fn toggle_click(&mut self) {
        self.click = !self.click;
        if let Some(p) = &self.player
            && let Ok(mut s) = p.shared.lock()
        {
            s.click = self.click;
        }
        self.note = format!("Click {}.", if self.click { "on: a tick on every beat, higher on the bar" } else { "off" });
    }

    /// `[` and `]`: the playhead a bar earlier or later. Not while recording.
    pub fn step_bars(&mut self, bars: i32) {
        if self.rec.is_some() {
            return;
        }
        let grace = if self.playing { rec::GRACE } else { 0.0 };
        self.set_playhead(rec::step_bars(self.playhead, bars, BAR, self.origin, grace));
    }

    /// When the output will play what project time: None until the first buffer plays.
    fn anchor(&self) -> Option<(u128, f64)> {
        self.player.as_ref().and_then(|p| p.shared.lock().ok().and_then(|s| s.anchor))
    }

    /// A bank with a new source in it, for the window and the player.
    fn set_bank(&mut self, bank: Bank) {
        self.bank = Arc::new(bank);
        if let Some(p) = &self.player
            && let Ok(mut s) = p.shared.lock()
        {
            // The old bank is dropped here, not in the callback.
            s.bank = self.bank.clone();
        }
    }

    /// Every frame of a recording: what the input gave since the last.
    fn capture(&mut self) {
        if let (Some(input), Some(take)) = (self.input.as_mut(), self.take.as_mut()) {
            take.feed(input.take());
        }
    }

    /// `-` and `=`: the selected item (a comp, or a piece of a take) down or up 2 dB.
    pub fn nudge_gain(&mut self, db: f32) {
        let (row, id) = match self.sel {
            Sel::Item { track, id } => (RowRef::Track(track), id),
            Sel::Inner { track, comp, take, id } => (RowRef::Take { track, comp, take }, id),
            Sel::None => return,
        };
        let mut now = 1.0;
        self.edit(|p| {
            if let Some(items) = p.row_mut(row)
                && let Some(gain) = items.iter().find(|i| i.id == id).map(|i| i.gain)
            {
                now = gain * 10f32.powf(db / 20.0);
                set_gain(items, id, now);
            }
        });
        self.note = format!("Gain {:+.1} dB.", 20.0 * now.log10());
    }

    pub fn flatten(&mut self) {
        let Sel::Item { track, id } = self.sel else { return };
        let mut done = false;
        self.edit(|p| {
            let mut next = p.next_id;
            done = flatten(&mut p.tracks[track].items, id, &mut next);
            p.next_id = next;
        });
        if done {
            self.sel = Sel::None;
            self.note =
                "Flattened: the comp is now plain items of what it played. The takes are gone (undo brings them back).".into();
        }
    }

    pub fn glue(&mut self) {
        let (row, id) = match self.sel {
            Sel::Item { track, id } => (RowRef::Track(track), id),
            Sel::Inner { track, comp, take, id } => (RowRef::Take { track, comp, take }, id),
            Sel::None => return,
        };
        let mut result = Ok(0);
        self.edit(|p| {
            let Some(items) = p.row_mut(row) else { return };
            let Some(end) = items.iter().find(|i| i.id == id).map(Item::end) else { return };
            let next = items
                .iter()
                .filter(|i| i.id != id && i.start >= end - 1e-6)
                .min_by(|a, b| a.start.total_cmp(&b.start))
                .map(|i| i.id);
            result = match next {
                Some(next) => glue(items, id, next),
                None => Err("glue: nothing after the selected item"),
            };
        });
        self.note = match result {
            Ok(now) => {
                if let Sel::Item { track, .. } = self.sel {
                    self.sel = Sel::Item { track, id: now };
                }
                "Glued with the item after it.".into()
            }
            Err(e) => e.into(),
        };
    }

    /// D: a copy of the selection right after itself, on the same row.
    pub fn duplicate(&mut self) {
        let (row, id) = match self.sel {
            Sel::Item { track, id } => (RowRef::Track(track), id),
            Sel::Inner { track, comp, take, id } => (RowRef::Take { track, comp, take }, id),
            Sel::None => return,
        };
        let mut made = None;
        self.edit(|p| {
            let mut next = p.next_id;
            if let Some(items) = p.row_mut(row)
                && let Some(end) = items.iter().find(|i| i.id == id).map(Item::end)
            {
                made = duplicate(items, id, end, &mut next);
                if let Some(copy) = made {
                    resolve(items, copy, &mut next);
                }
            }
            p.next_id = next;
        });
        if let Some(copy) = made {
            self.sel = match self.sel {
                Sel::Item { track, .. } => Sel::Item { track, id: copy },
                Sel::Inner { track, comp, take, .. } => Sel::Inner { track, comp, take, id: copy },
                Sel::None => Sel::None,
            };
            self.note =
                "Duplicated right after itself. A copy of a comp is a comp of its own; a copy inside a take moves no transition."
                    .into();
        }
    }

    pub fn delete(&mut self, whole_take: bool) {
        match self.sel {
            Sel::Item { track, id } => self.edit(|p| delete(&mut p.tracks[track].items, id)),
            Sel::Inner { track, comp, take, id } => {
                let mut said = "";
                self.edit(|p| {
                    if whole_take {
                        said = match p.remove_take(track, comp, take) {
                            Some(true) => "Removed the take. One take was left, so the comp is plain items of that take now.",
                            Some(false) => "Removed the take. Where it was chosen, the choice before it carries on.",
                            None => "Nothing removed.",
                        };
                    } else {
                        let before = p.item(track, comp).and_then(Item::comp).map(Comp::fills).unwrap_or_default();
                        if let Some(row) = p.row_mut(RowRef::Take { track, comp, take }) {
                            delete(row, id);
                        }
                        // As after a drag: what fills the gap is chosen there outright.
                        if let Some(c) = p.comp_mut(track, comp) {
                            c.realise_new(&before);
                        }
                        said = "Deleted the take's item. The takes beside it fill the gap, and where they take over is a transition now. (A take's last item takes the take with it.)";
                    }
                });
                self.note = said.into();
            }
            Sel::None => {}
        }
        self.sel = Sel::None;
    }

    pub fn split_at(&mut self, row: RowRef, id: Id, t: f64) {
        self.edit(|p| {
            let at = Map::of(p, row).inn(t);
            let mut next = p.next_id;
            if let Some(items) = p.row_mut(row) {
                split(items, id, at, &mut next);
            }
            p.next_id = next;
        });
    }

    fn keys(&mut self, ctx: &egui::Context) {
        let (pressed, mods): (Vec<Key>, egui::Modifiers) = ctx.input(|i| {
            let keys = i.events.iter().filter_map(|e| match e {
                egui::Event::Key { key, pressed: true, repeat: false, .. } => Some(*key),
                _ => None,
            });
            (keys.collect(), i.modifiers)
        });
        for key in pressed {
            if let Some((tool, _, _)) = TOOLS.iter().find(|t| t.2 == key) {
                self.tool = *tool;
                continue;
            }
            match key {
                Key::Space if self.rec.is_some() => self.finish_recording(),
                Key::Space => self.toggle_play(),
                Key::Z if mods.command && mods.shift => self.redo(),
                Key::Z if mods.command => self.undo(),
                Key::R if self.live => self.toggle_record(),
                Key::R if mods.shift => self.record_free(),
                Key::R => self.record(),
                Key::A if !mods.command => self.arm(self.cur_track),
                Key::C => self.toggle_click(),
                // Shift-[ and shift-] arrive as { and } on most layouts.
                Key::OpenBracket | Key::OpenCurlyBracket if mods.shift => {
                    self.left = self.playhead;
                    self.note = "Left locator at the playhead (shift-]: the right one). P turns punch on: R then records between the locators.".into();
                }
                Key::CloseBracket | Key::CloseCurlyBracket if mods.shift => {
                    self.right = self.playhead;
                    self.note = "Right locator at the playhead.".into();
                }
                Key::OpenBracket => self.step_bars(-1),
                Key::CloseBracket => self.step_bars(1),
                Key::P => {
                    self.punch = !self.punch;
                    self.note = format!(
                        "Punch {}.",
                        if self.punch {
                            "on: R records between the locators"
                        } else {
                            "off: R records two bars from the playhead"
                        }
                    );
                }
                Key::Minus => self.nudge_gain(-2.0),
                Key::Equals => self.nudge_gain(2.0),
                Key::F => self.flatten(),
                Key::G => self.glue(),
                Key::D => self.duplicate(),
                Key::O => {
                    self.record_opens = !self.record_opens;
                    self.note = format!(
                        "A recording over what is there {} the comp it makes (O).",
                        if self.record_opens { "opens" } else { "does not open" }
                    );
                }
                Key::T | Key::Enter => {
                    if let Sel::Item { id, .. } | Sel::Inner { comp: id, .. } = self.sel {
                        self.toggle_open(id);
                    }
                }
                Key::S => {
                    let t = self.playhead;
                    match self.sel {
                        Sel::Item { track, id } => self.split_at(RowRef::Track(track), id, t),
                        Sel::Inner { track, comp, take, id } => self.split_at(RowRef::Take { track, comp, take }, id, t),
                        Sel::None => {}
                    }
                }
                Key::Delete | Key::Backspace => self.delete(mods.shift),
                Key::Home => self.playhead = 0.0,
                _ => {}
            }
        }
    }

    /// Opens or closes a comp. One comp is open per track: opening one closes the other.
    pub fn toggle_open(&mut self, id: Id) {
        if self.open.remove(&id) {
            return;
        }
        if let Some(track) = self.proj.tracks.iter().find(|t| t.items.iter().any(|i| i.id == id)) {
            track.items.iter().for_each(|i| {
                self.open.remove(&i.id);
            });
        }
        self.open.insert(id);
    }

    fn all_spans(&self) -> Vec<Span> {
        (0..self.proj.tracks.len()).flat_map(|t| self.proj.played(t)).collect()
    }

    /// Space: plays from the playhead, or stops and returns to where it started.
    fn toggle_play(&mut self) {
        self.playing = !self.playing;
        if self.playing {
            self.play_from = Some(self.playhead);
        }
        if self.playing && self.player.is_none() && !self.mute {
            match Player::start(self.bank.clone()) {
                Ok(p) => {
                    self.note = format!("Playing through {}.", p.name);
                    self.player = Some(p);
                }
                Err(e) => {
                    self.note = format!("No sound ({e}): the playhead runs silently.");
                    self.mute = true;
                }
            }
        }
        if let Some(p) = &self.player
            && let Ok(mut s) = p.shared.lock()
        {
            s.pos = self.playhead;
            s.playing = self.playing;
            s.click = self.click;
            s.origin = self.origin;
            s.anchor = None;
        }
        if !self.playing
            && let Some(t) = self.play_from.take()
        {
            self.set_playhead(t);
        }
    }

    /// Hands the player what the project plays now, if that changed, and reads the
    /// playhead back from it.
    fn sync_player(&mut self, dt: f64) {
        if !self.playing {
            return;
        }
        let Some(p) = &self.player else {
            self.playhead += dt;
            return;
        };
        let spans = self.all_spans();
        let changed = *self.sent != spans;
        if changed {
            self.sent = Arc::new(spans);
        }
        if let Ok(mut s) = p.shared.lock() {
            if changed {
                s.spans = self.sent.clone();
            }
            self.playhead = s.pos;
        }
    }

    /// Not while recording: the take is placed by where the output was when it began.
    fn set_playhead(&mut self, t: f64) {
        if self.rec.is_some() {
            return;
        }
        self.playhead = t.max(0.0);
        if let Some(p) = &self.player
            && let Ok(mut s) = p.shared.lock()
        {
            s.pos = self.playhead;
            s.anchor = None;
        }
    }

    // ---- what is where -----------------------------------------------------------------

    fn lay_out(&mut self, lanes: Rect) {
        let mut top = lanes.top() - self.scroll_y;
        let rows = self
            .proj
            .tracks
            .iter()
            .map(|t| {
                let takes = t
                    .items
                    .iter()
                    .filter(|i| self.open.contains(&i.id))
                    .filter_map(Item::comp)
                    .map(|c| c.takes.len())
                    .max()
                    .unwrap_or(0);
                let row = (top, takes);
                top += TRACK_H + takes as f32 * TAKE_H + if takes > 0 { 6.0 } else { 0.0 };
                row
            })
            .collect();
        self.layout = Layout { lanes, rows, pps: self.pps, scroll_t: self.scroll_t };
    }

    pub fn hit(&self, p: Pos2) -> Hit {
        let l = &self.layout;
        if let Some(track) = (0..l.rows.len()).find(|n| l.arm_rect(*n).contains(p)) {
            return Hit::Arm { track };
        }
        if !l.lanes.contains(p) {
            return if p.x >= l.lanes.left() && p.y < l.lanes.top() && p.y > l.lanes.top() - RULER_H {
                Hit::Ruler
            } else {
                Hit::None
            };
        }
        let t = l.t(p.x);
        for (track, tr) in self.proj.tracks.iter().enumerate() {
            let (y0, y1) = l.track_y(track);
            if p.y >= y0 && p.y < y1 {
                // Where two overlap, the selected one, else the later one.
                let mut under: Vec<&Item> = tr.items.iter().filter(|i| t >= i.start && t < i.end()).collect();
                under.sort_by(|a, b| a.start.total_cmp(&b.start));
                // A disclosure is small and always wins, whichever item is on top.
                for it in under.iter().rev().filter(|i| i.comp().is_some()) {
                    let r = l.item_rect(track, it);
                    if (14.0..32.0).contains(&(p.x - r.left())) && p.y - r.top() < TITLE_H {
                        return Hit::Disclosure { track, id: it.id };
                    }
                }
                let selected = under.iter().find(|i| self.sel == Sel::Item { track, id: i.id }).copied();
                let Some(it) = selected.or(under.last().copied()) else { return Hit::None };
                let r = l.item_rect(track, it);
                let (x, y) = (p.x - r.left(), p.y - r.top());
                let zone = zone_at(x, y, r.width());
                // The comp's own edges and corners come before a transition that lies on them.
                // (And the Split tool cuts where it clicks, also on a transition.)
                if let Some(c) = it.comp().filter(|_| zone == Zone::Body && y > TITLE_H + 2.0 && self.tool != Tool::Split) {
                    let (w0, w1) = it.window();
                    let near = |tr: &Transition| tr.at > w0 && tr.at < w1 && (l.x(it.from_content(tr.at)) - p.x).abs() < 4.0;
                    if let Some(index) = c.transitions.iter().position(near) {
                        return Hit::Transition { track, comp: it.id, index };
                    }
                    if let Some(at) =
                        c.fills().into_iter().find(|at| *at > w0 && *at < w1 && (l.x(it.from_content(*at)) - p.x).abs() < 4.0)
                    {
                        return Hit::Fill { track, comp: it.id, at };
                    }
                }
                return Hit::Item { track, id: it.id, zone };
            }
            for k in 0..l.rows[track].1 {
                let (y0, y1) = l.take_y(track, k);
                if p.y < y0 || p.y >= y1 {
                    continue;
                }
                let comps = || {
                    tr.items
                        .iter()
                        .filter(|i| self.open.contains(&i.id))
                        .filter_map(|i| Some((i, i.comp()?, i.comp()?.takes.get(k)?)))
                };
                // Only inside the comp's edges: what a take has beyond them is out of
                // sight and out of reach until the comp is trimmed open or slipped.
                let inside = comps().find(|(i, _, _)| t >= i.start && t < i.end());
                if let Some((it, c, take)) = inside {
                    let tag = l.x(it.start).max(l.lanes.left());
                    if self.tool == Tool::Mute && p.x < tag + 64.0 && p.y < y0 + 18.0 {
                        return Hit::TakeHead { track, comp: it.id, take: take.id };
                    }
                    let (w0, w1) = it.window();
                    // In the take rows the Comp tool swipes and the Split tool cuts, also from
                    // a transition: with them a transition is grabbed in the comp itself.
                    let grabs = !matches!(self.tool, Tool::Comp | Tool::Split);
                    let near =
                        |tr: &Transition| grabs && tr.at > w0 && tr.at < w1 && (l.x(it.from_content(tr.at)) - p.x).abs() < 3.0;
                    if let Some(index) = c.transitions.iter().position(near) {
                        return Hit::Transition { track, comp: it.id, index };
                    }
                    if let Some(at) = c
                        .fills()
                        .into_iter()
                        .find(|at| grabs && *at > w0 && *at < w1 && (l.x(it.from_content(*at)) - p.x).abs() < 3.0)
                    {
                        return Hit::Fill { track, comp: it.id, at };
                    }
                    let local = it.to_content(t);
                    if let Some(x) = take.items.iter().rev().find(|x| local >= x.start && local < x.end()) {
                        let r = l.take_item_rect(track, it, k, x);
                        let zone = zone_at(p.x - r.left(), p.y - r.top(), r.width());
                        return Hit::TakeItem { track, comp: it.id, take: take.id, id: x.id, zone };
                    }
                    return Hit::TakeRow { track, comp: it.id, take: take.id };
                }
                return Hit::None;
            }
        }
        Hit::None
    }

    fn drag_for(&self, hit: Hit, mods: egui::Modifiers, p: Pos2) -> Drag {
        let zone = match hit {
            Hit::Item { zone, .. } | Hit::TakeItem { zone, .. } => Some(zone),
            _ => None,
        };
        match (self.tool, hit) {
            (_, Hit::Transition { .. } | Hit::Fill { .. }) => {
                if mods.alt {
                    Drag::TransitionFade
                } else {
                    Drag::Transition
                }
            }
            (Tool::Comp, Hit::TakeItem { .. } | Hit::TakeRow { .. }) => Drag::Swipe,
            (Tool::Stretch, Hit::Item { .. } | Hit::TakeItem { .. }) => {
                let Some((row, id)) = target(hit) else { return Drag::None };
                let map = Map::of(&self.proj, row);
                let Some(it) = self.proj.row(row).and_then(|r| r.iter().find(|i| i.id == id)) else { return Drag::None };
                let mid = (map.out(it.start) + map.out(it.end())) / 2.0;
                if self.layout.t(p.x) < mid { Drag::StretchL } else { Drag::StretchR }
            }
            (Tool::Select, Hit::Item { .. } | Hit::TakeItem { .. }) => match zone.unwrap_or(Zone::Body) {
                Zone::Body if mods.ctrl => Drag::Slip,
                Zone::Body if mods.alt => Drag::Copy,
                Zone::Body => Drag::Move,
                Zone::TrimL if mods.alt => Drag::StretchL,
                Zone::TrimR if mods.alt => Drag::StretchR,
                Zone::TrimL => Drag::TrimL,
                Zone::TrimR => Drag::TrimR,
                Zone::FadeIn => Drag::FadeIn,
                Zone::FadeOut => Drag::FadeOut,
                Zone::Gain => Drag::Gain,
            },
            _ => Drag::None,
        }
    }

    /// The status line: names what is under the pointer and what a drag there does.
    fn describe(&self, hit: Hit, mods: egui::Modifiers) -> String {
        let item = target(hit).and_then(|(row, id)| self.proj.row(row)?.iter().find(|i| i.id == id));
        let is_comp = item.is_some_and(|i| i.comp().is_some());
        let inside = matches!(hit, Hit::TakeItem { .. });
        let what = match (inside, is_comp) {
            (true, _) => "Item of a take",
            (false, true) => "Comp",
            (false, false) => "Item",
        };
        let name = item.map_or(String::new(), |i| if i.muted { format!("{}, muted", i.name) } else { i.name.clone() });
        let drag = self.drag_for(hit, mods, pos2(self.layout.x(item.map_or(0.0, |i| i.start)), 0.0));
        let zone = match hit {
            Hit::Item { zone, .. } | Hit::TakeItem { zone, .. } => zone,
            _ => Zone::Body,
        };
        match hit {
            Hit::None => "Empty: click puts the playhead here and makes this the current track. R records a take there.".into(),
            Hit::Ruler => "Ruler: click puts the playhead.".into(),
            Hit::Arm { track } if self.armed == Some(track) => "Armed: R records here. Click to disarm.".into(),
            Hit::Arm { .. } => {
                "Arm for recording (A: the current track). One track at a time; the input is open while one is armed.".into()
            }
            Hit::Disclosure { .. } => "Disclosure: click opens or closes the comp's takes (T does it for the selection).".into(),
            Hit::Transition { .. } => {
                if mods.alt {
                    "Transition: alt-drag sets its crossfade.".into()
                } else {
                    "Transition: drag moves the point where the next take takes over. No audio moves. Alt-drag sets its crossfade.".into()
                }
            }
            Hit::Fill { .. } => "Fill point: the take changes here because the chosen take's audio starts or ends. It is worked out, not stored: it goes when the gap goes. Drag it, or alt-drag for a crossfade, and it becomes a transition of its own.".into(),
            Hit::TakeRow { .. } => match self.tool {
                Tool::Comp => "Take row (empty here): swipe to choose this take over the stretch; where it has nothing, the takes beside it fill in.".into(),
                _ => "Take row (empty here): double-click switches the stretch above to this take. 4 is the Comp tool for swiping.".into(),
            },
            Hit::TakeHead { track, comp, take } => {
                let muted = self.proj.item(track, comp).and_then(Item::comp).and_then(|c| c.take(take)).is_some_and(|t| t.muted);
                format!("Take ({}): click to {} the whole take. Muted, it is silent where it would play; no other take plays instead.", if muted { "muted" } else { "playing" }, if muted { "unmute" } else { "mute" })
            }
            Hit::Item { .. } | Hit::TakeItem { .. } if self.tool == Tool::Mute => {
                let muted = item.is_some_and(|i| i.muted);
                let name = item.map_or("", |i| i.name.as_str());
                format!("{what} '{name}' ({}): click to {} it. Muted, it is silent in place; nothing else changes.", if muted { "muted" } else { "playing" }, if muted { "unmute" } else { "mute" })
            }
            Hit::Item { .. } | Hit::TakeItem { .. } => match (self.tool, drag) {
                (Tool::Split, _) => {
                    if is_comp {
                        format!("{what} '{name}': click splits it in two comps: every take is cut here, and each half holds its side.")
                    } else {
                        format!("{what} '{name}': click splits it here.")
                    }
                }
                (Tool::Comp, Drag::Swipe) => format!("Take: swipe to make it play over that stretch, click to switch the whole stretch above to it. ('{name}')"),
                (Tool::Comp, _) => "Comp tool: swipe on a take row of an open comp. On items it does nothing.".into(),
                (_, Drag::StretchL | Drag::StretchR) => {
                    if is_comp {
                        format!("{what} '{name}': drag stretches the comp. Takes and transitions stretch together, in phase.")
                    } else {
                        format!("{what} '{name}': drag stretches it (the spike resamples: pitch follows speed).")
                    }
                }
                (_, Drag::Copy) => {
                    if is_comp {
                        format!("{what} '{name}': alt-drag copies it, takes and transitions and all, as a comp of its own.")
                    } else if inside {
                        format!("{what} '{name}': alt-drag copies it within its take. No transition moves: it is heard where this take is chosen, or fills a gap.")
                    } else {
                        format!("{what} '{name}': alt-drag copies it. Onto a neighbour = crossfade.")
                    }
                }
                (_, Drag::Slip) => {
                    if is_comp {
                        format!("{what} '{name}': ctrl-drag slips. Every take and every transition slides under the comp's fixed edges.")
                    } else {
                        format!("{what} '{name}': ctrl-drag slips the audio under its fixed edges.")
                    }
                }
                (_, Drag::Move) => {
                    if is_comp {
                        format!("{what} '{name}': drag moves it; nothing inside changes. Onto a neighbour = crossfade. Ctrl-drag slips. Double-click opens.")
                    } else if inside {
                        format!("{what} '{name}': drag moves it under the transitions, which stay; where it leaves a gap the take beside it fills in. Ctrl-drag slips its audio and keeps its edges. Double-click chooses this take here.")
                    } else {
                        format!("{what} '{name}': drag moves it. Onto a neighbour = crossfade. Ctrl-drag slips.")
                    }
                }
                (_, Drag::TrimL | Drag::TrimR) => {
                    if is_comp {
                        format!("{what} '{name}': drag the edge to trim: shows or hides more of the takes inside. Alt-drag stretches.")
                    } else {
                        format!("{what} '{name}': drag the edge to trim. Alt-drag stretches.")
                    }
                }
                (_, Drag::FadeIn | Drag::FadeOut) => {
                    if is_comp {
                        format!("{what} '{name}': drag sets the fade of the comp as a whole, over whatever takes play there.")
                    } else {
                        format!("{what} '{name}': drag sets the fade.")
                    }
                }
                (_, Drag::Gain) => format!("{what} '{name}': drag up or down sets its gain ({:.2}).", item.map_or(1.0, |i| i.gain)),
                _ => format!("{what} '{name}' ({zone:?})"),
            },
        }
    }

    fn apply_drag(&mut self, p: Pos2, snap: bool) {
        let grid = self.snap_grid();
        let Some(press) = &mut self.press else { return };
        if !press.moved && (p - press.at).length() < 3.0 {
            return;
        }
        press.moved = true;
        let (hit, drag, at) = (press.hit, press.drag, press.at);
        let mut proj = press.orig.clone();
        let l = &self.layout;
        let dt = (p.x - at.x) as f64 / l.pps;
        let sn = |t: f64| if snap { (t / grid).round() * grid } else { t };
        let lens = proj.source_lens.clone();
        let mut next = proj.next_id;
        match (drag, hit) {
            (Drag::None, _) => return,
            (Drag::Swipe, Hit::TakeItem { track, comp, take, .. } | Hit::TakeRow { track, comp, take }) => {
                let Some(it) = proj.item_mut(track, comp) else { return };
                let (a, b) = (it.to_content(sn(l.t(at.x))), it.to_content(sn(l.t(p.x))));
                if let Some(c) = it.comp_mut() {
                    c.swipe(take, a, b);
                }
            }
            (_, Hit::Transition { track, comp, .. } | Hit::Fill { track, comp, .. }) => {
                let Some(it) = proj.item_mut(track, comp) else { return };
                let map = Map { start: it.start, offset: it.offset, rate: it.rate };
                let Some(c) = it.comp_mut() else { return };
                // A fill point that is dragged is a transition from here on.
                let index = match hit {
                    Hit::Fill { at, .. } => c.realise(at),
                    Hit::Transition { index, .. } => Some(index),
                    _ => None,
                };
                let Some(index) = index else { return };
                let Some(old) = c.transitions.get(index).copied() else { return };
                if drag == Drag::TransitionFade {
                    c.set_fade(index, old.fade + dt * map.rate * 2.0);
                } else {
                    c.move_transition(index, map.inn(sn(map.out(old.at) + dt)));
                }
            }
            (_, Hit::Item { .. } | Hit::TakeItem { .. }) => {
                let Some((r, id)) = target(hit) else { return };
                let map = Map::of(&proj, r);
                let top = matches!(r, RowRef::Track(_));
                let Some(row) = proj.row_mut(r) else { return };
                let Some(orig) = row.iter().find(|i| i.id == id).cloned() else { return };
                let (t0, t1) = (map.out(orig.start), map.out(orig.end()));
                match drag {
                    Drag::Move => {
                        let t = sn(t0 + dt);
                        move_to(row, id, map.inn(if top { t.max(0.0) } else { t }));
                    }
                    Drag::TrimL => trim_start(row, id, map.inn(sn(t0 + dt)), &lens),
                    Drag::TrimR => trim_end(row, id, map.inn(sn(t1 + dt)), &lens),
                    Drag::StretchL => stretch_start(row, id, map.inn(sn(t0 + dt))),
                    Drag::StretchR => stretch_end(row, id, map.inn(sn(t1 + dt))),
                    Drag::FadeIn => set_fade_in(row, id, orig.fade_in + dt * map.rate),
                    Drag::FadeOut => set_fade_out(row, id, orig.fade_out - dt * map.rate),
                    Drag::Gain => set_gain(row, id, orig.gain - (p.y - at.y) * 0.012),
                    Drag::Slip => {
                        slip(row, id, dt * map.rate, &lens);
                    }
                    Drag::Copy => {
                        // The original stays; the copy lands where a move would have.
                        let t = sn(t0 + dt);
                        if let Some(copy) = duplicate(row, id, map.inn(if top { t.max(0.0) } else { t }), &mut next) {
                            resolve(row, copy, &mut next);
                        }
                    }
                    _ => {}
                }
                if matches!(drag, Drag::Move | Drag::TrimL | Drag::TrimR | Drag::StretchL | Drag::StretchR) {
                    resolve(row, id, &mut next);
                }
            }
            _ => return,
        }
        proj.next_id = next;
        self.proj = proj;
    }

    fn press(&mut self, p: Pos2, hit: Hit, mods: egui::Modifiers) {
        let l = self.layout.clone();
        let t = l.t(p.x);
        let grid = self.snap_grid();
        let snapped = if mods.command { t } else { (t / grid).round() * grid };
        if let Hit::Item { track, .. }
        | Hit::Disclosure { track, .. }
        | Hit::Transition { track, .. }
        | Hit::Fill { track, .. }
        | Hit::TakeItem { track, .. }
        | Hit::TakeRow { track, .. }
        | Hit::TakeHead { track, .. }
        | Hit::Arm { track } = hit
        {
            self.cur_track = track;
        }
        if self.tool == Tool::Mute && self.mute(hit) {
            return;
        }
        match hit {
            Hit::Arm { track } => self.arm(track),
            Hit::Ruler => self.set_playhead(snapped),
            Hit::None => {
                if l.lanes.contains(p) {
                    self.set_playhead(snapped);
                    self.sel = Sel::None;
                    if let Some(track) = (0..l.rows.len()).rev().find(|n| p.y >= l.rows[*n].0) {
                        self.cur_track = track;
                    }
                }
            }
            Hit::Disclosure { id, track } => {
                self.sel = Sel::Item { track, id };
                self.toggle_open(id);
            }
            Hit::Item { track, id, .. } => {
                self.sel = Sel::Item { track, id };
                if self.tool == Tool::Split {
                    self.split_at(RowRef::Track(track), id, snapped);
                } else {
                    self.begin(p, hit, mods);
                }
            }
            Hit::TakeItem { track, comp, take, id, .. } => {
                self.sel = Sel::Inner { track, comp, take, id };
                if self.tool == Tool::Split {
                    self.split_at(RowRef::Take { track, comp, take }, id, snapped);
                } else {
                    self.begin(p, hit, mods);
                }
            }
            Hit::TakeRow { track, comp, .. } => {
                self.sel = Sel::Item { track, id: comp };
                self.begin(p, hit, mods);
            }
            Hit::Transition { track, comp, .. } | Hit::Fill { track, comp, .. } => {
                self.sel = Sel::Item { track, id: comp };
                self.begin(p, hit, mods);
            }
            Hit::TakeHead { .. } => {}
        }
    }

    /// The Mute tool's click: an item, a comp, an item of a take, or a whole take (by its
    /// name tag) plays nothing until clicked again. Nothing else changes.
    fn mute(&mut self, hit: Hit) -> bool {
        match hit {
            Hit::Item { .. } | Hit::TakeItem { .. } => {
                let Some((row, id)) = target(hit) else { return false };
                self.edit(|p| {
                    if let Some(row) = p.row_mut(row) {
                        toggle_mute(row, id);
                    }
                });
            }
            Hit::TakeHead { track, comp, take } => self.edit(|p| {
                if let Some(t) = p.comp_mut(track, comp).and_then(|c| c.take_mut(take)) {
                    t.muted = !t.muted;
                }
            }),
            _ => return false,
        }
        self.note = "Muted things are silent in place: nothing else plays instead, and no transition moves.".into();
        true
    }

    /// A double click: on a comp it opens or closes it, on a take it makes that take play
    /// over the stretch there.
    fn double_click(&mut self, p: Pos2) {
        let t = self.layout.t(p.x);
        match self.hit(p) {
            Hit::Item { track, id, .. }
                if self.tool == Tool::Select && self.proj.item(track, id).is_some_and(|i| i.comp().is_some()) =>
            {
                self.toggle_open(id)
            }
            Hit::TakeItem { track, comp, take, .. } | Hit::TakeRow { track, comp, take } if self.tool != Tool::Split => {
                self.switch(track, comp, take, t)
            }
            _ => {}
        }
    }

    fn begin(&mut self, p: Pos2, hit: Hit, mods: egui::Modifiers) {
        let drag = self.drag_for(hit, mods, p);
        self.press = Some(Press { hit, drag, at: p, orig: self.proj.clone(), moved: false });
    }

    /// The stretch at timeline time `t` of a comp plays `take`.
    pub fn switch(&mut self, track: usize, comp: Id, take: Id, t: f64) {
        self.edit(|p| {
            if let Some(it) = p.item_mut(track, comp) {
                let at = it.to_content(t);
                if let Some(c) = it.comp_mut() {
                    c.switch(at, take);
                }
            }
        });
    }

    fn release(&mut self) {
        let Some(press) = self.press.take() else { return };
        if press.moved {
            self.proj.tidy();
            if press.drag == Drag::Copy {
                // The copy is the first thing the drag made: select it.
                let id = press.orig.next_id;
                self.sel = match press.hit {
                    Hit::Item { track, .. } => Sel::Item { track, id },
                    Hit::TakeItem { track, comp, take, .. } => Sel::Inner { track, comp, take, id },
                    _ => self.sel,
                };
            }
            // A drag of a take's item that leaves a gap for another take to fill: the
            // fill points are transitions from here on.
            let edges = matches!(
                press.drag,
                Drag::Move | Drag::Copy | Drag::TrimL | Drag::TrimR | Drag::Slip | Drag::StretchL | Drag::StretchR
            );
            if let (Hit::TakeItem { track, comp, .. }, true) = (press.hit, edges)
                && let Some(c) = self.proj.comp_mut(track, comp)
            {
                let before = press.orig.item(track, comp).and_then(Item::comp).map(Comp::fills).unwrap_or_default();
                c.realise_new(&before);
            }
            if self.proj != press.orig {
                self.undo.push(press.orig);
                self.redo.clear();
            }
            debug_assert_eq!(self.proj.check(), Ok(()));
        } else if press.drag == Drag::Swipe
            && let Hit::TakeItem { track, comp, take, .. } | Hit::TakeRow { track, comp, take } = press.hit
        {
            // A click with the Comp tool: the whole stretch goes to this take.
            self.switch(track, comp, take, self.layout.t(press.at.x));
        } else if self.tool == Tool::Select && matches!(press.drag, Drag::Move | Drag::None) {
            // A click on an item puts the playhead there, as a click beside it does.
            let grid = self.snap_grid();
            self.set_playhead((self.layout.t(press.at.x) / grid).round() * grid);
        }
    }

    // ---- the frame ---------------------------------------------------------------------

    /// Zoom time around a screen x in the lanes, so the content under it does not move.
    fn zoom_time(&mut self, factor: f64, anchor: f64) {
        let t = self.scroll_t + anchor / self.pps;
        self.pps = (self.pps * factor).clamp(8.0, 4000.0);
        self.scroll_t = t - anchor / self.pps;
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        let rect = resp.rect;
        let lanes = Rect::from_min_max(pos2(rect.left() + HEADER_W, rect.top() + RULER_H), rect.max);
        let (mods, hover, pressed, down, released, double) = ui.input(|i| {
            (
                i.modifiers,
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.pointer.button_double_clicked(egui::PointerButton::Primary),
            )
        });
        let over = hover.filter(|p| rect.contains(*p));

        // Camera, as in the app: two-finger scroll pans, pinch or ⌘-scroll zooms around the
        // pointer. Raw events, not egui's smoothed ones: a ⌘-scroll zoom stops dead when ⌘ is
        // released, instead of its momentum tail turning into a pan.
        let (events, now) = ui.input(|i| (i.events.clone(), i.time));
        if now - self.last_wheel > 0.15 {
            self.cmd_gesture = false;
        }
        if let Some(p) = over {
            let anchor = (p.x - lanes.left()).max(0.0) as f64;
            for ev in &events {
                match ev {
                    egui::Event::Zoom(f) => self.zoom_time(*f as f64, anchor),
                    egui::Event::MouseWheel { unit, delta, modifiers, phase, source } => {
                        self.last_wheel = now;
                        // The swallow covers only the rest of that gesture: fingers touching
                        // down again, or a physical wheel, which has no tail, are new input.
                        let fresh_touch = *phase == egui::TouchPhase::Start && *source != egui::MouseWheelSource::Momentum;
                        if !modifiers.command && (fresh_touch || *source == egui::MouseWheelSource::Wheel) {
                            self.cmd_gesture = false;
                        }
                        let d = match unit {
                            egui::MouseWheelUnit::Point => *delta,
                            egui::MouseWheelUnit::Line => *delta * 40.0,
                            egui::MouseWheelUnit::Page => *delta * 400.0,
                        };
                        if modifiers.command {
                            self.cmd_gesture = true;
                            // Scroll up / away = zoom out.
                            self.zoom_time((-(d.x + d.y) as f64 / 200.0).exp(), anchor);
                        } else if !self.cmd_gesture {
                            // A plain mouse wheel has no x axis: ⇧ turns it sideways.
                            let d = if modifiers.shift && d.x == 0.0 { vec2(d.y, 0.0) } else { d };
                            self.scroll_t -= d.x as f64 / self.pps;
                            self.scroll_y -= d.y;
                        }
                    }
                    _ => {}
                }
            }
        }
        self.scroll_t = self.scroll_t.clamp(0.0, (self.proj.end() - 4.0).max(0.0));
        self.lay_out(lanes);
        let total = self.layout.rows.last().map_or(0.0, |r| r.0 + TRACK_H + r.1 as f32 * TAKE_H) - lanes.top() + self.scroll_y;
        let max_y = (total - lanes.height() * 0.7).max(0.0);
        if self.scroll_y > max_y || self.scroll_y < 0.0 {
            self.scroll_y = self.scroll_y.clamp(0.0, max_y);
            self.lay_out(lanes);
        }
        let l = self.layout.clone();

        // Pointer.
        if pressed && let Some(p) = over {
            let hit = self.hit(p);
            self.press(p, hit, mods);
        }
        if down && let Some(p) = hover {
            self.apply_drag(p, !mods.command);
        }
        if released {
            self.release();
        }
        if double && let Some(p) = over {
            self.double_click(p);
        }
        let hit = match &self.press {
            Some(press) => press.hit,
            None => over.map_or(Hit::None, |p| self.hit(p)),
        };
        if over.is_some() || self.press.is_some() {
            self.status = self.describe(hit, mods);
        }
        let drag = match &self.press {
            Some(press) => press.drag,
            None => self.drag_for(hit, mods, over.unwrap_or_default()),
        };
        ui.ctx().set_cursor_icon(match (hit, drag) {
            (Hit::Disclosure { .. }, _) => CursorIcon::PointingHand,
            (_, Drag::Move) => CursorIcon::Grab,
            (_, Drag::Copy) => CursorIcon::Copy,
            (_, Drag::Slip) => CursorIcon::AllScroll,
            (_, Drag::TrimL | Drag::TrimR | Drag::StretchL | Drag::StretchR | Drag::Transition | Drag::TransitionFade) => {
                CursorIcon::ResizeHorizontal
            }
            (_, Drag::FadeIn | Drag::FadeOut) => CursorIcon::Crosshair,
            (_, Drag::Gain) => CursorIcon::ResizeVertical,
            (_, Drag::Swipe) => CursorIcon::Cell,
            _ if self.tool == Tool::Split && target(hit).is_some() => CursorIcon::VerticalText,
            _ => CursorIcon::Default,
        });

        // Ground, ruler, grid.
        painter.rect_filled(rect, 0.0, BG);
        painter.rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), lanes.top())), 0.0, PANEL);
        let lane_clip = painter.with_clip_rect(lanes);
        let ruler_clip =
            painter.with_clip_rect(Rect::from_min_max(pos2(lanes.left(), rect.top()), pos2(rect.right(), lanes.top())));
        let head_clip =
            painter.with_clip_rect(Rect::from_min_max(pos2(rect.left(), lanes.top()), pos2(lanes.left(), rect.bottom())));
        let (t_left, t_right) = (l.t(lanes.left()), l.t(lanes.right()));
        for (n, tr) in self.proj.tracks.iter().enumerate() {
            let (top, takes) = l.rows[n];
            let bottom = top + TRACK_H + takes as f32 * TAKE_H;
            lane_clip.rect_filled(
                Rect::from_min_max(pos2(lanes.left(), top), pos2(lanes.right(), top + TRACK_H - 1.0)),
                0.0,
                LANE,
            );
            head_clip.rect_filled(Rect::from_min_max(pos2(rect.left(), top), pos2(lanes.left() - 1.0, bottom - 1.0)), 0.0, PANEL);
            let c = PALETTE[n % PALETTE.len()];
            head_clip.rect_filled(
                Rect::from_min_max(pos2(rect.left() + 8.0, top + 6.0), pos2(rect.left() + 12.0, top + TRACK_H - 7.0)),
                2.0,
                tint(c, 1.0, BG),
            );
            let color = if n == self.cur_track { TEXT } else { DIM };
            head_clip.text(
                pos2(rect.left() + 20.0, top + 12.0),
                egui::Align2::LEFT_TOP,
                &tr.name,
                FontId::proportional(13.0),
                color,
            );
            let said = match (self.armed == Some(n), n == self.cur_track) {
                (true, _) => Some("armed"),
                (false, true) => Some("current track"),
                _ => None,
            };
            if let Some(said) = said {
                head_clip.text(
                    pos2(rect.left() + 20.0, top + 32.0),
                    egui::Align2::LEFT_TOP,
                    said,
                    FontId::proportional(10.0),
                    DIM,
                );
            }
            let arm = l.arm_rect(n);
            if self.armed == Some(n) {
                head_clip.circle_filled(arm.center(), 6.0, RED);
            } else {
                head_clip.circle_stroke(arm.center(), 5.5, Stroke::new(1.5, DIM));
            }
        }
        let mut step = BAR;
        while step * self.pps < 70.0 {
            step *= 2.0;
        }
        let mut t = (t_left / step).floor() * step;
        while t < t_right {
            let x = l.x(t).round();
            lane_clip
                .line_segment([pos2(x, lanes.top()), pos2(x, lanes.bottom())], Stroke::new(1.0, Color32::from_white_alpha(16)));
            ruler_clip.text(
                pos2(x + 4.0, rect.top() + 7.0),
                egui::Align2::LEFT_TOP,
                format!("{}", ((t - self.origin) / BAR).round() as i64 + 1),
                FontId::monospace(10.0),
                DIM,
            );
            t += step;
        }

        // Items, takes, waveforms.
        let mut d = Draw { ground: Vec::new(), mesh: Mesh::default(), over: Vec::new() };
        for track in 0..self.proj.tracks.len() {
            self.draw_track(&mut d, &painter, track, hit);
        }
        for (clip, shape) in d.ground {
            painter.with_clip_rect(clip.intersect(lanes)).add(shape);
        }
        lane_clip.add(Shape::mesh(d.mesh));
        for (clip, shape) in d.over {
            painter.with_clip_rect(clip.intersect(lanes)).add(shape);
        }

        // The locators: a band in the ruler, lit when punch is on, and a line down each.
        if self.right > self.left {
            let (xa, xb) = (l.x(self.left).round(), l.x(self.right).round());
            let color = if self.punch { Color32::from_rgb(0xe0, 0x5a, 0x5a) } else { DIM.gamma_multiply(0.6) };
            ruler_clip.rect_filled(Rect::from_min_max(pos2(xa, lanes.top() - 6.0), pos2(xb, lanes.top())), 0.0, color);
            for x in [xa, xb] {
                lane_clip
                    .line_segment([pos2(x, lanes.top()), pos2(x, lanes.bottom())], Stroke::new(1.0, color.gamma_multiply(0.5)));
            }
        }

        // The real recording that runs.
        if let Some(start) = self.rec {
            let punch = self.punch && self.right > self.left;
            let (a, b) = if punch { (start.max(self.left), self.playhead.min(self.right)) } else { (start, self.playhead) };
            if b > a {
                let (y0, y1) = l.track_y(self.rec_track);
                let r = Rect::from_min_max(pos2(l.x(a), y0), pos2(l.x(b), y1));
                lane_clip.rect_filled(r, 2.0, Color32::from_rgba_unmultiplied(0xe8, 0x5a, 0x5a, 110));
                if let Some(take) = &self.take {
                    live_wave(&lane_clip, &l, r, start, &take.peaks);
                }
            }
        }

        // Playhead and chrome.
        let px = l.x(self.playhead).round();
        if px >= lanes.left() {
            painter.line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(1.0, ACCENT));
            painter.add(Shape::convex_polygon(
                vec![pos2(px - 5.0, rect.top()), pos2(px + 6.0, rect.top()), pos2(px + 0.5, rect.top() + 9.0)],
                ACCENT,
                Stroke::NONE,
            ));
        }
        painter.line_segment(
            [pos2(lanes.left() - 1.0, rect.top()), pos2(lanes.left() - 1.0, rect.bottom())],
            Stroke::new(1.0, LINE),
        );
        painter.line_segment([pos2(rect.left(), lanes.top()), pos2(rect.right(), lanes.top())], Stroke::new(1.0, LINE));
    }

    fn draw_track(&self, d: &mut Draw, painter: &Painter, track: usize, hit: Hit) {
        let l = &self.layout;
        let lanes = l.lanes;
        let tr = &self.proj.tracks[track];
        let c = PALETTE[track % PALETTE.len()];
        // Everything the row holds, what is muted too: that is drawn dimmed.
        let spans = eval_row(&tr.items);
        let order = {
            let mut o: Vec<&Item> = tr.items.iter().collect();
            o.sort_by(|a, b| a.start.total_cmp(&b.start));
            o
        };
        for (n, it) in order.iter().enumerate() {
            let r = l.item_rect(track, it);
            if r.right() < lanes.left() || r.left() > lanes.right() {
                continue;
            }
            let selected = self.sel == Sel::Item { track, id: it.id };
            let comp = it.comp();
            let fill = if selected { tint(c, 0.36, LANE) } else { tint(c, 0.22, LANE) };
            d.ground.push((lanes, Shape::rect_filled(r, 4.0, fill.gamma_multiply(0.92))));
            let body_top = if comp.is_some() { r.top() + TITLE_H } else { r.top() };
            let (cy, half) = ((body_top + r.bottom()) / 2.0, (r.bottom() - body_top) / 2.0 - 1.0);
            for s in spans.iter().filter(|s| s.item == it.id) {
                d.wave(l, &self.bank, s, r.left(), r.right(), cy, half, tint(c, if s.muted { 0.3 } else { 1.0 }, LANE));
            }
            // Where it plays nothing, say so: a chosen take with a hole, or an edge
            // opened past the takes.
            let mut covered: Vec<(f64, f64)> =
                spans.iter().filter(|s| s.item == it.id).map(|s| (s.out_start, s.out_end)).collect();
            covered.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut at = it.start;
            for (a, b) in covered.into_iter().chain([(it.end(), it.end())]) {
                if a - at > 3.0 / l.pps {
                    self.hatch(d, Rect::from_min_max(pos2(l.x(at), body_top), pos2(l.x(a), r.bottom())));
                }
                at = at.max(b);
            }
            // The crossfade with the item before, where they overlap.
            if n > 0 && order[n - 1].end() > it.start {
                let x1 = l.x(order[n - 1].end().min(it.end()));
                d.line(lanes, pos2(r.left(), r.bottom()), pos2(x1, r.top()), 1.0, TEXT);
                d.line(lanes, pos2(r.left(), r.top()), pos2(x1, r.bottom()), 1.0, TEXT);
            }
            if it.fade_in > 0.0 {
                self.fade_curve(d, r, l.x(it.start), l.x(it.start + it.fade_in));
            }
            if it.fade_out > 0.0 {
                self.fade_curve(d, r, l.x(it.end()), l.x(it.end() - it.fade_out));
            }
            let label_x = r.left().max(lanes.left());
            if let Some(comp) = comp {
                let open = self.open.contains(&it.id);
                // The head, as in a take folder: disclosure, number of takes, name.
                d.ground.push((
                    r,
                    Shape::rect_filled(Rect::from_min_max(r.min, pos2(r.right(), r.top() + TITLE_H)), 4.0, tint(c, 0.5, LANE)),
                ));
                let (tx, ty) = (r.left() + 18.0, r.top() + 3.5);
                let tri = if open {
                    vec![pos2(tx, ty), pos2(tx + 9.0, ty), pos2(tx + 4.5, ty + 8.0)]
                } else {
                    vec![pos2(tx, ty - 0.5), pos2(tx + 8.0, ty + 4.0), pos2(tx, ty + 8.5)]
                };
                d.over.push((r, Shape::convex_polygon(tri, TEXT, Stroke::NONE)));
                let rate = if (it.rate - 1.0).abs() > 1e-3 { format!("  x{:.2}", 1.0 / it.rate) } else { String::new() };
                let muted = if it.muted { "  (muted)" } else { "" };
                let title = format!("{}  ({} takes){rate}{muted}", it.name, comp.takes.len());
                d.text(painter, r, pos2(r.left() + 33.0, r.top() + 1.0), &title, 10.5, TEXT);
                // Each stretch says which take plays there (which is the chosen one, or
                // the one filling a gap); a line at each transition.
                let (w0, w1) = it.window();
                let plan = comp.plan();
                for st in &plan {
                    let (a, b) = (st.start.max(w0), st.end.min(w1));
                    let Some(playing) = st.take.filter(|_| b > a) else { continue };
                    let (xa, xb) = (l.x(it.from_content(a)), l.x(it.from_content(b)));
                    if xb - xa > 34.0 {
                        let name = comp.take(playing).map_or("?", |t| t.name.as_str());
                        let clip = Rect::from_min_max(pos2(xa, r.top()), pos2(xb - 3.0, r.bottom()));
                        d.text(
                            painter,
                            clip.intersect(r),
                            pos2(xa.max(lanes.left()) + 4.0, r.top() + TITLE_H + 1.0),
                            name,
                            10.0,
                            TEXT.gamma_multiply(0.85),
                        );
                    }
                }
                // A fill point: where the playing take changes without a transition. The
                // same line as a transition's, through the comp and its take rows, a
                // shade lighter, and without a crossfade band (its 10 ms would not show).
                for at in comp.fills().into_iter().filter(|at| *at > w0 && *at < w1) {
                    let x = l.x(it.from_content(at)).round();
                    let hot = matches!(hit, Hit::Fill { comp: c, at: h, .. } if c == it.id && (h - at).abs() < 1e-9);
                    let bottom = if open { l.take_y(track, comp.takes.len() - 1).1 } else { r.bottom() };
                    let clip = Rect::from_min_max(pos2(r.left(), r.top()), pos2(r.right(), bottom));
                    let color = if hot { ACCENT } else { TEXT.gamma_multiply(0.36) };
                    d.line(clip, pos2(x, r.top() + TITLE_H), pos2(x, bottom), if hot { 2.0 } else { 1.0 }, color);
                }
                for (index, t) in comp.transitions.iter().enumerate() {
                    if t.at <= w0 || t.at >= w1 {
                        continue;
                    }
                    let x = l.x(it.from_content(t.at)).round();
                    let hot = hit == Hit::Transition { track, comp: it.id, index };
                    // Faint when nothing changes there: the take it names has no audio
                    // at that point, so the takes beside it fill in across it.
                    let live = plan.iter().any(|st| (st.start - t.at).abs() < 1e-9);
                    let color = if hot { ACCENT } else { TEXT.gamma_multiply(if live { 0.6 } else { 0.22 }) };
                    let bottom = if open { l.take_y(track, comp.takes.len() - 1).1 } else { r.bottom() };
                    let clip = Rect::from_min_max(pos2(r.left(), r.top()), pos2(r.right(), bottom));
                    d.line(clip, pos2(x, r.top() + TITLE_H), pos2(x, bottom), if hot { 2.0 } else { 1.0 }, color);
                    let half_fade = (t.fade / 2.0 / it.rate * l.pps) as f32;
                    if half_fade > 2.0 && live {
                        let band = Rect::from_min_max(pos2(x - half_fade, r.top() + TITLE_H), pos2(x + half_fade, r.bottom()));
                        d.over.push((clip, Shape::rect_filled(band, 0.0, Color32::from_white_alpha(22))));
                    }
                }
                if open {
                    self.draw_takes(d, painter, track, it, comp, c, hit);
                }
            } else if r.width() > 40.0 {
                let label = if it.muted { format!("{} (muted)", it.name) } else { it.name.clone() };
                d.text(painter, r, pos2(label_x + 5.0, r.top() + 2.0), &label, 10.5, if it.muted { DIM } else { TEXT });
            }
            if selected {
                d.over.push((lanes, Shape::rect_stroke(r, 4.0, Stroke::new(1.5, ACCENT), egui::StrokeKind::Inside)));
            }
            if let Hit::Item { track: ht, id, zone } = hit
                && ht == track
                && id == it.id
                && self.tool == Tool::Select
            {
                self.zone_mark(d, r, zone);
            }
        }
    }

    /// The rows of an open comp: each take's items through the comp's time map, lit where
    /// that take is the one playing, cut off at the comp's edges.
    #[allow(clippy::too_many_arguments)]
    fn draw_takes(&self, d: &mut Draw, painter: &Painter, track: usize, it: &Item, comp: &Comp, c: [u8; 3], hit: Hit) {
        let l = &self.layout;
        let lanes = l.lanes;
        let (w0, w1) = it.window();
        let (x0, x1) = (l.x(it.start), l.x(it.end()));
        let plan = comp.plan();
        for (k, take) in comp.takes.iter().enumerate() {
            let (y0, y1) = l.take_y(track, k);
            let band = Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
            d.ground.push((lanes, Shape::rect_filled(band, 0.0, TAKE_LANE)));
            // Lit: where this take is the one that plays, chosen or filling a gap.
            let mut lit: Vec<(f32, f32)> = Vec::new();
            for reg in plan.iter().filter(|r| r.take == Some(take.id)) {
                let (a, b) = (reg.start.max(w0), reg.end.min(w1));
                if b > a {
                    let (xa, xb) = (l.x(it.from_content(a)), l.x(it.from_content(b)));
                    lit.push((xa, xb));
                    d.ground.push((
                        lanes,
                        Shape::rect_filled(Rect::from_min_max(pos2(xa, y0), pos2(xb, y1)), 0.0, tint(c, 0.30, LANE)),
                    ));
                }
            }
            let (cy, half) = ((y0 + y1) / 2.0, (y1 - y0) / 2.0 - 2.0);
            for x in &take.items {
                let r = l.take_item_rect(track, it, k, x);
                let selected = self.sel == Sel::Inner { track, comp: it.id, take: take.id, id: x.id };
                let edge = if selected { ACCENT } else { tint(c, 0.55, LANE) };
                // Cut off at the comp's edges, as everything in the take rows is.
                d.over.push((
                    band,
                    Shape::rect_stroke(r, 3.0, Stroke::new(if selected { 1.5 } else { 1.0 }, edge), egui::StrokeKind::Inside),
                ));
                if x.fade_in > 0.0 {
                    self.fade_curve(d, r.intersect(band), r.left(), l.x(it.from_content(x.start + x.fade_in)));
                }
                if x.fade_out > 0.0 {
                    self.fade_curve(d, r.intersect(band), r.right(), l.x(it.from_content(x.end() - x.fade_out)));
                }
                if let Hit::TakeItem { comp: hc, take: ht, id, zone, .. } = hit
                    && hc == it.id
                    && ht == take.id
                    && id == x.id
                    && self.tool == Tool::Select
                {
                    self.zone_mark(d, r, zone);
                }
            }
            for s in eval_row(&take.items) {
                let mut s = it.map(s);
                s.gain /= it.gain;
                let silent = s.muted || take.muted || it.muted;
                d.wave(l, &self.bank, &s, x0, x1, cy, half, tint(c, if silent { 0.25 } else { 0.5 }, LANE));
                for (xa, xb) in lit.iter().filter(|_| !silent) {
                    d.wave(l, &self.bank, &s, *xa, *xb, cy, half, tint(c, 1.0, LANE));
                }
            }
            // The take's name, on a tag at the comp's left edge, as in the folder.
            let tag = pos2(x0.max(lanes.left()) + 3.0, y0 + 3.0);
            let tag_text = if take.muted { format!("{} (muted)", take.name) } else { take.name.clone() };
            let galley = painter.layout_no_wrap(tag_text, FontId::proportional(10.0), if take.muted { DIM } else { TEXT });
            let back = Rect::from_min_size(tag, galley.size() + vec2(8.0, 2.0));
            d.over.push((lanes, Shape::rect_filled(back, 3.0, tint(c, 0.35, PANEL))));
            d.over.push((lanes, Shape::galley(tag + vec2(4.0, 1.0), galley, TEXT)));
            d.line(lanes, pos2(x0, y1), pos2(x1, y1), 1.0, LINE);
        }
        // The comp's edges carried down: the take rows end where the comp does.
        let bottom = l.take_y(track, comp.takes.len() - 1).1;
        for x in [x0, x1] {
            d.line(lanes, pos2(x, l.track_y(track).1), pos2(x, bottom), 1.0, tint(c, 0.7, LANE));
        }
    }

    fn hatch(&self, d: &mut Draw, r: Rect) {
        let color = Color32::from_white_alpha(26);
        let mut x = r.left() - r.height();
        while x < r.right() {
            d.over.push((r, Shape::line_segment([pos2(x, r.bottom()), pos2(x + r.height(), r.top())], Stroke::new(1.0, color))));
            x += 7.0;
        }
    }

    /// An equal-power fade as a curve from the foot at `x_from` to full at `x_to`.
    fn fade_curve(&self, d: &mut Draw, r: Rect, x_from: f32, x_to: f32) {
        let points: Vec<Pos2> = (0..=12)
            .map(|n| {
                let f = n as f32 / 12.0;
                pos2(x_from + (x_to - x_from) * f, r.bottom() - (r.height() - 2.0) * (f * std::f32::consts::FRAC_PI_2).sin())
            })
            .collect();
        d.over.push((r, Shape::line(points, Stroke::new(1.0, TEXT.gamma_multiply(0.8)))));
    }

    fn zone_mark(&self, d: &mut Draw, r: Rect, zone: Zone) {
        let (x0, x1, y0, y1, w) = (r.left(), r.right(), r.top(), r.bottom(), r.width());
        let mark = match zone {
            Zone::Body => return,
            Zone::TrimL => Rect::from_min_max(pos2(x0, y0), pos2(x0 + 6.0, y1)),
            Zone::TrimR => Rect::from_min_max(pos2(x1 - 6.0, y0), pos2(x1, y1)),
            Zone::FadeIn => Rect::from_min_max(pos2(x0, y0), pos2(x0 + 14.0, y0 + 12.0)),
            Zone::FadeOut => Rect::from_min_max(pos2(x1 - 14.0, y0), pos2(x1, y0 + 12.0)),
            Zone::Gain => Rect::from_min_max(pos2(x0 + w * 0.35, y0), pos2(x0 + w * 0.65, y0 + 9.0)),
        };
        d.over.push((self.layout.lanes, Shape::rect_filled(mark, 2.0, Color32::from_rgba_unmultiplied(0xf4, 0xb6, 0x3f, 150))));
    }

    /// One frame of the window: what eframe calls, and what the pictures call without it.
    pub fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let dt = ctx.input(|i| i.stable_dt) as f64;
        self.keys(&ctx);
        self.sync_player(dt);
        self.capture();
        // With punch on, a real recording ends at the right locator.
        if self.rec.is_some() && self.punch && self.right > self.left && self.playhead >= self.right {
            self.finish_recording();
        }
        if self.playing {
            ctx.request_repaint();
        }
        egui::Panel::top("bar").frame(egui::Frame::new().fill(PANEL).inner_margin(8.0)).show(ui, |ui| {
            ui.horizontal(|ui| {
                for (n, (tool, name, _)) in TOOLS.iter().enumerate() {
                    let color = if *tool == self.tool { ACCENT } else { DIM };
                    let label = egui::RichText::new(format!("{} {}", n + 1, name)).color(color).size(12.0);
                    if ui.add(egui::Label::new(label).sense(egui::Sense::click())).clicked() {
                        self.tool = *tool;
                    }
                }
                ui.separator();
                let click = egui::RichText::new(if self.click { "click on" } else { "click off" });
                let click = click.color(if self.click { ACCENT } else { DIM }).size(12.0);
                if ui.add(egui::Label::new(click).sense(egui::Sense::click())).clicked() {
                    self.toggle_click();
                }
                if !self.live {
                    ui.label(egui::RichText::new("simulated recording").color(DIM).size(12.0));
                }
                if self.rec.is_some() {
                    ui.label(egui::RichText::new("recording").color(RED).size(12.0));
                }
                ui.separator();
                let opens = if self.record_opens { "opens" } else { "leaves closed" };
                let punch = if self.punch { "on" } else { "off" };
                let free = if self.live { "" } else { "; shift-R: from/to the playhead" };
                let keys = format!("Space play   R record (O: {opens} the comp{free})   A arm   C click   [ ] bar   shift-[ ] locators   P punch {punch}   T open   S split   D duplicate   G glue   F flatten   - = gain   Del (shift: the take)");
                ui.label(egui::RichText::new(keys).color(DIM).size(11.0));
            });
        });
        egui::Panel::bottom("status").frame(egui::Frame::new().fill(PANEL).inner_margin(8.0)).show(ui, |ui| {
            ui.label(egui::RichText::new(&self.status).color(TEXT).size(12.5));
            ui.label(egui::RichText::new(&self.note).color(DIM).size(11.5));
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ui, |ui| self.timeline(ui));
    }
}

/// Where recordings are written: `recordings/` beside Cargo.toml, whatever the working folder.
pub fn recordings() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("recordings")
}

/// The recording that runs, as it comes in: its peaks from `start` on, inside `r`.
fn live_wave(painter: &Painter, l: &Layout, r: Rect, start: f64, peaks: &[(f32, f32)]) {
    let (cy, half) = (r.center().y, r.height() / 2.0 - 4.0);
    let mut x = r.left().max(l.lanes.left()).floor();
    while x < r.right().min(l.lanes.right()) {
        let at = |x: f32| (((l.t(x) - start) * rec::LIVE_PEAKS).max(0.0) as usize).min(peaks.len());
        let (lo, hi) = peaks[at(x)..at(x + 1.0)].iter().fold((0.0f32, 0.0f32), |(lo, hi), p| (lo.min(p.0), hi.max(p.1)));
        if hi > lo {
            let (top, bot) = ((hi * half).clamp(0.5, half), (-lo * half).clamp(0.5, half));
            painter.line_segment([pos2(x, cy - top), pos2(x, cy + bot)], Stroke::new(1.0, TEXT));
        }
        x += 1.0;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }
}
