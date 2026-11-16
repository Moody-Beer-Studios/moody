//! The window of the spike. A track is drawn as what it plays (its active pieces, as
//! items) with its lanes beneath when open. Every drag is one model operation applied to
//! the project as it was at the press, so a drag is always a preview of that operation.

use crate::audio::{BAR, BEAT, Bank, RATE, Source, render};
use crate::model::*;
use crate::play::{Input, Player};
use crate::rec::{self, Take};
use eframe::egui::{self, Color32, CursorIcon, FontId, Key, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use std::sync::Arc;

const HEADER_W: f32 = 150.0;
const RULER_H: f32 = 26.0;
pub const TRACK_H: f32 = 84.0;
pub const LANE_H: f32 = 46.0;

const BG: Color32 = Color32::from_rgb(0x13, 0x14, 0x1a);
const PANEL: Color32 = Color32::from_rgb(0x1b, 0x1d, 0x25);
const LANE: Color32 = Color32::from_rgb(0x18, 0x1a, 0x21);
const SUB_LANE: Color32 = Color32::from_rgb(0x20, 0x22, 0x2b);
const LINE: Color32 = Color32::from_rgb(0x2d, 0x30, 0x3c);
const TEXT: Color32 = Color32::from_rgb(0xe9, 0xea, 0xf1);
const DIM: Color32 = Color32::from_rgb(0xa3, 0xa7, 0xb9);
const ACCENT: Color32 = Color32::from_rgb(0xf4, 0xb6, 0x3f);
const RED: Color32 = Color32::from_rgb(0xe8, 0x5a, 0x5a);
/// One colour per lane, so that the track's row tells which lane each piece comes from.
const PALETTE: [[u8; 3]; 6] =
    [[0x6a, 0xa9, 0xf2], [0xe8, 0x89, 0xb6], [0x56, 0xc7, 0xb6], [0xe3, 0xbd, 0x55], [0xb0, 0x8c, 0xf0], [0xf0, 0x94, 0x5c]];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Split,
    Comp,
}

const TOOLS: [(Tool, &str, Key); 3] =
    [(Tool::Select, "Select", Key::Num1), (Tool::Split, "Split", Key::Num2), (Tool::Comp, "Comp", Key::Num3)];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Body,
    TrimL,
    TrimR,
    FadeIn,
    FadeOut,
    Gain,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    None,
    Ruler,
    Header {
        track: usize,
    },
    /// The button in a track's header that arms it for recording.
    Arm {
        track: usize,
    },
    Disclosure {
        track: usize,
    },
    Solo {
        track: usize,
        lane: Id,
    },
    /// An item, on the track's row (`row`) or on its lane.
    Item {
        track: usize,
        id: Id,
        zone: Zone,
        row: bool,
    },
    /// Where two pieces of what plays meet, on the track's row.
    Cut {
        track: usize,
        left: Id,
        right: Id,
    },
    Lane {
        track: usize,
        lane: Id,
    },
    Track {
        track: usize,
    },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Drag {
    None,
    Move,
    Copy,
    Slip,
    TrimL,
    TrimR,
    StretchL,
    StretchR,
    FadeIn,
    FadeOut,
    Gain,
    Cut,
    CutFade,
    Swipe {
        lane: Id,
    },
    Locators,
    /// A rubber band from empty space: selects what it touches on the pressed track.
    Band,
}

#[derive(Clone)]
struct Press {
    at: Pos2,
    t: f64,
    hit: Hit,
    drag: Drag,
    before: Project,
    moved: bool,
    track: usize,
    /// What a move or a copy takes along, and where the grabbed thing started.
    ids: Vec<Id>,
    anchor: f64,
}

/// The selection: items of one track.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sel {
    pub track: usize,
    pub ids: Vec<Id>,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub lanes: Rect,
    /// Per track: the top of its row and how many lanes are shown beneath it.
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

    /// The track's own row: what it plays, over the track's whole height.
    pub fn track_y(&self, track: usize) -> (f32, f32) {
        let top = self.rows[track].0;
        (top + 3.0, top + TRACK_H - 3.0)
    }

    pub fn lane_y(&self, track: usize, k: usize) -> (f32, f32) {
        let top = self.rows[track].0 + TRACK_H + k as f32 * LANE_H;
        (top + 1.0, top + LANE_H - 2.0)
    }

    fn rect(&self, a: f64, b: f64, y: (f32, f32)) -> Rect {
        Rect::from_min_max(pos2(self.x(a), y.0), pos2(self.x(b), y.1))
    }

    pub fn row_rect(&self, track: usize, it: &Item) -> Rect {
        self.rect(it.start, it.end(), self.track_y(track))
    }

    pub fn lane_rect(&self, track: usize, k: usize, it: &Item) -> Rect {
        self.rect(it.start, it.end(), self.lane_y(track, k))
    }

    /// The track's row and the lanes shown beneath it, across the window.
    pub fn block(&self, track: usize) -> Rect {
        let (top, lanes) = self.rows[track];
        Rect::from_min_max(pos2(0.0, top), pos2(self.lanes.right(), top + TRACK_H + lanes as f32 * LANE_H))
    }

    /// The button in a lane's header that solos it.
    pub fn solo_rect(&self, track: usize, k: usize) -> Rect {
        let (y0, y1) = self.lane_y(track, k);
        Rect::from_center_size(pos2(self.lanes.left() - 22.0, (y0 + y1) / 2.0), vec2(22.0, 18.0))
    }

    /// The button in a track's header that arms it.
    pub fn arm_rect(&self, track: usize) -> Rect {
        Rect::from_center_size(pos2(self.lanes.left() - 22.0, self.rows[track].0 + 16.0), vec2(18.0, 18.0))
    }

    /// The triangle in a track's header that shows and hides its lanes.
    pub fn disclosure(&self, track: usize) -> Rect {
        Rect::from_min_size(pos2(self.lanes.left() - HEADER_W + 4.0, self.rows[track].0 + 8.0), vec2(16.0, 16.0))
    }
}

/// Where recordings are written: `recordings/` beside Cargo.toml, whatever the working folder.
pub fn recordings() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("recordings")
}

fn zone_at(r: Rect, p: Pos2) -> Zone {
    let (x0, x1, y) = (p.x - r.left(), r.right() - p.x, p.y - r.top());
    let w = r.width();
    let edge = (w * 0.25).min(6.0);
    let corner = (w * 0.3).min(14.0);
    if y < 12.0 && x0 < corner && w > 24.0 {
        Zone::FadeIn
    } else if y < 12.0 && x1 < corner && w > 24.0 {
        Zone::FadeOut
    } else if x0 < edge {
        Zone::TrimL
    } else if x1 < edge {
        Zone::TrimR
    } else if y < 9.0 && (p.x - r.center().x).abs() < w * 0.15 {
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

    /// One span as a waveform inside `r`.
    fn wave(&mut self, l: &Layout, bank: &Bank, s: &Span, r: Rect, color: Color32) {
        let Some(src) = bank.sources.get(s.source) else { return };
        let (cy, half) = (r.center().y + 5.0, r.height() / 2.0 - 7.0);
        let xa = l.x(s.out_start).max(r.left()).max(l.lanes.left()).floor();
        let xb = l.x(s.out_end).min(r.right()).min(l.lanes.right());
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
    /// The rubber band being dragged, in the window.
    band: Option<Rect>,
    pub cur_track: usize,
    /// Per track, whether its lanes are shown.
    pub open: Vec<bool>,
    /// The left and right locator, and whether recording only happens between them.
    pub loc: (f64, f64),
    pub punch: bool,
    /// Where the recording that is running started.
    pub rec: Option<f64>,
    pub layout: Layout,
    /// The status line: what is under the pointer and what a drag there does.
    pub status: String,
    /// What the last command did, or why it did nothing.
    pub note: String,
    /// Never open an audio device.
    pub mute: bool,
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
    recorded: usize,
    press: Option<Press>,
    undo: Vec<Project>,
    redo: Vec<Project>,
    player: Option<Player>,
    sent: Arc<Vec<Span>>,
    flats: usize,
}

impl App {
    pub fn new(proj: Project, bank: Arc<Bank>) -> Self {
        let open = proj.tracks.iter().map(|t| t.lanes.len() > 1).collect();
        Self {
            proj,
            bank,
            pps: 26.0,
            scroll_t: 0.0,
            scroll_y: 0.0,
            cmd_gesture: false,
            last_wheel: 0.0,
            tool: Tool::Select,
            playhead: BAR,
            playing: false,
            sel: Sel::default(),
            band: None,
            cur_track: 0,
            open,
            loc: (5.0 * BAR, 7.0 * BAR),
            punch: false,
            rec: None,
            layout: Layout { lanes: Rect::ZERO, rows: Vec::new(), pps: 26.0, scroll_t: 0.0 },
            status: String::new(),
            note: String::new(),
            mute: false,
            live: false,
            armed: None,
            click: false,
            play_from: None,
            rec_track: 0,
            input: None,
            take: None,
            recorded: 0,
            press: None,
            undo: Vec::new(),
            redo: Vec::new(),
            player: None,
            sent: Arc::default(),
            flats: 0,
        }
    }

    /// One command on the project, as one undo step.
    pub fn edit(&mut self, f: impl FnOnce(&mut Project)) {
        let before = self.proj.clone();
        f(&mut self.proj);
        if self.proj != before {
            self.undo.push(before);
            self.redo.clear();
        }
        self.prune();
        debug_assert_eq!(self.proj.check(), Ok(()));
    }

    /// A choice can glue pieces together: what is gone is no longer selected.
    fn prune(&mut self) {
        match self.proj.tracks.get(self.sel.track) {
            Some(tr) => self.sel.ids.retain(|id| tr.item(*id).is_some()),
            None => self.sel.ids.clear(),
        }
    }

    pub fn undo(&mut self) {
        if let Some(p) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.proj, p));
            self.prune();
        }
    }

    pub fn redo(&mut self) {
        if let Some(p) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.proj, p));
            self.prune();
        }
    }

    /// The finest power-of-two division of the beat whose lines are 12 points apart.
    pub fn snap_grid(&self) -> f64 {
        let mut g = BEAT / 16.0;
        while g * self.pps < 12.0 {
            g *= 2.0;
        }
        g
    }

    fn snapped(&self, t: f64, snap: bool) -> f64 {
        if snap {
            let g = self.snap_grid();
            ((t / g).round() * g).max(0.0)
        } else {
            t.max(0.0)
        }
    }

    // ---- commands ----------------------------------------------------------------------

    /// R: starts a recording at the playhead, or stops the one that runs.
    pub fn toggle_record(&mut self) {
        if self.rec.is_some() {
            self.finish_recording();
            return;
        }
        let track = match (self.armed, self.live) {
            (Some(t), _) => t,
            (None, false) => self.cur_track,
            (None, true) => {
                self.note = "Nothing armed: arm a track first (the circle in its header, or A for the current track).".into();
                return;
            }
        };
        if self.live {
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
        self.note = if self.punch {
            "Recording: it lands between the locators only, and runs on past them until R or Space stops it.".into()
        } else {
            "Recording from the playhead. R or Space stops.".into()
        };
    }

    /// The recording becomes an item on the first lane free there, active where it lies.
    fn finish_recording(&mut self) {
        let Some(start) = self.rec.take() else { return };
        let (end, anchor) = (self.playhead, self.anchor());
        if self.playing {
            self.toggle_play();
        }
        let (mut a, mut b) = (start, end);
        if self.punch {
            a = a.max(self.loc.0);
            b = b.min(self.loc.1);
        }
        let track = self.rec_track;
        let (source, saved) = if self.live {
            match self.land_take(track, start, anchor) {
                Some(landed) => landed,
                None => return,
            }
        } else {
            self.take = None;
            (self.proj.tracks[track].next_source(), String::new())
        };
        b = b.min(self.proj.source_lens[source]);
        if b - a < 0.05 {
            self.note = "Nothing recorded: the playhead never came between the locators.".into();
            return;
        }
        let mut made = 0;
        let lanes = self.proj.tracks[track].lanes.len();
        self.edit(|p| {
            let len = p.source_lens[source];
            let (tr, next) = p.tr(track);
            made = tr.record(a, b, source, len, next);
        });
        self.show_new_lanes(track, lanes);
        self.sel = Sel { track, ids: vec![made] };
        let lane = self.proj.tracks[track].lane_of(made).map_or(0, |k| k + 1);
        self.note = format!(
            "Recorded on lane {lane}: it plays where it lies, and what played there was cut at its ends and made inactive."
        );
        self.note += &saved;
    }

    /// The lanes of a track show when it gained one and has more than one: a first take is
    /// only what plays, and needs no lanes.
    fn show_new_lanes(&mut self, track: usize, before: usize) {
        let lanes = self.proj.tracks[track].lanes.len();
        if lanes > before && lanes > 1 {
            self.open[track] = true;
        }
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
        self.set_playhead(rec::step_bars(self.playhead, bars, BAR, 0.0, grace));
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

    /// S: cuts the selected items at the playhead, or every lane of the current track.
    pub fn split_at_playhead(&mut self) {
        let (t, track, ids) = (self.playhead, self.cur_track, self.sel.ids.clone());
        let sel_track = self.sel.track;
        self.edit(|p| {
            if ids.is_empty() {
                let (tr, next) = p.tr(track);
                tr.split_all(t, &[], next);
            } else {
                let (tr, next) = p.tr(sel_track);
                for id in ids {
                    tr.split(id, t, next);
                }
            }
        });
    }

    /// M: the selected pieces play or do not. Making one play displaces what played there;
    /// making one silent leaves silence, nothing else comes up.
    pub fn toggle_active(&mut self) {
        let Sel { track, ids } = self.sel.clone();
        self.edit(|p| {
            let (tr, next) = p.tr(track);
            let all_active = ids.iter().all(|id| tr.item(*id).is_some_and(|i| i.active));
            for id in ids {
                if all_active {
                    tr.item_mut(id).unwrap().active = false;
                } else {
                    tr.choose(id, next);
                }
            }
        });
    }

    pub fn clean_up(&mut self) {
        let track = self.cur_track;
        self.edit(|p| {
            let (tr, next) = p.tr(track);
            tr.clean_up(next);
        });
        self.note = "Cleaned up: what did not play is deleted, what plays is on as few lanes as it fits on.".into();
    }

    /// F: the selected items become one item of what they play, in a file of its own.
    pub fn flatten(&mut self) {
        let Sel { track, ids } = self.sel.clone();
        let tr = &self.proj.tracks[track];
        let sounding: Vec<&Item> = tr.items().filter(|i| ids.contains(&i.id) && i.active).collect();
        if sounding.is_empty() {
            self.note = "Nothing to flatten: select the pieces first (a rubber band, or cmd-A).".into();
            return;
        }
        let a = sounding.iter().map(|i| i.start).fold(f64::MAX, f64::min);
        let b = sounding.iter().map(|i| i.end()).fold(0.0, f64::max);
        let samples = render(&spans(&sounding), &self.bank, RATE, a, ((b - a) * RATE) as usize);
        self.flats += 1;
        let mut bank = (*self.bank).clone();
        let source = bank.add(Source::new(&format!("flat {}", self.flats), RATE, samples));
        self.bank = Arc::new(bank);
        // The player holds the old sources.
        self.player = None;
        self.playing = false;
        let name = format!("Flat {}", self.flats);
        let mut made = 0;
        self.edit(|p| {
            p.source_lens.push(b - a);
            let id = p.id();
            let item = Item {
                id,
                name,
                source,
                start: a,
                len: b - a,
                offset: 0.0,
                rate: 1.0,
                gain: 1.0,
                fade_in: 0.0,
                fade_out: 0.0,
                active: true,
                lo: 0.0,
                hi: b - a,
            };
            let (tr, next) = p.tr(track);
            made = tr.replace(&ids, item, next);
        });
        self.sel = Sel { track, ids: vec![made] };
        self.note =
            "Flattened: one item of what the selected pieces played. The pieces and what they left unused are gone.".into();
    }

    pub fn delete(&mut self) {
        let Sel { track, ids } = self.sel.clone();
        self.edit(|p| {
            let tr = &mut p.tracks[track];
            tr.delete(&ids);
            tr.drop_empty_lanes();
        });
        self.fold_if_single(track);
    }

    /// A track left with one lane, or none, has nothing to show beneath its row.
    fn fold_if_single(&mut self, track: usize) {
        if self.proj.tracks[track].lanes.len() <= 1 {
            self.open[track] = false;
        }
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
                Key::A if mods.command => {
                    let track = self.cur_track;
                    self.sel = Sel { track, ids: self.proj.tracks[track].items().map(|i| i.id).collect() };
                }
                Key::R => self.toggle_record(),
                Key::A => self.arm(self.cur_track),
                Key::C => self.toggle_click(),
                // Shift-[ and shift-] arrive as { and } on most layouts.
                Key::OpenBracket | Key::OpenCurlyBracket if mods.shift => {
                    self.loc.0 = self.playhead;
                    self.note = "Left locator at the playhead (shift-]: the right one). P: punch between them.".into();
                }
                Key::CloseBracket | Key::CloseCurlyBracket if mods.shift => {
                    self.loc.1 = self.playhead;
                    self.note = "Right locator at the playhead.".into();
                }
                Key::OpenBracket => self.step_bars(-1),
                Key::CloseBracket => self.step_bars(1),
                Key::P => {
                    self.punch = !self.punch;
                    self.note = format!("Punch {}.", if self.punch { "on: R records between the locators only" } else { "off" });
                }
                Key::L => self.open[self.cur_track] = !self.open[self.cur_track],
                Key::S => self.split_at_playhead(),
                Key::M => self.toggle_active(),
                Key::K => self.clean_up(),
                Key::F => self.flatten(),
                Key::Delete | Key::Backspace => self.delete(),
                Key::Escape => self.sel.ids.clear(),
                _ => {}
            }
        }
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
            .enumerate()
            .map(|(n, t)| {
                let shown = if self.open[n] { t.lanes.len() } else { 0 };
                let row = (top, shown);
                top += TRACK_H + shown as f32 * LANE_H + 6.0;
                row
            })
            .collect();
        self.layout = Layout { lanes, rows, pps: self.pps, scroll_t: self.scroll_t };
    }

    pub fn hit(&self, p: Pos2) -> Hit {
        let l = &self.layout;
        if p.y < l.lanes.top() {
            return if p.x >= l.lanes.left() { Hit::Ruler } else { Hit::None };
        }
        let Some(track) = (0..l.rows.len()).find(|n| l.block(*n).contains(p)) else { return Hit::None };
        let tr = &self.proj.tracks[track];
        let lane = (0..l.rows[track].1).find(|k| {
            let (y0, y1) = l.lane_y(track, *k);
            p.y >= y0 - 1.0 && p.y <= y1 + 2.0
        });
        if p.x < l.lanes.left() {
            if l.arm_rect(track).contains(p) {
                return Hit::Arm { track };
            }
            return match lane {
                Some(k) if l.solo_rect(track, k).contains(p) => Hit::Solo { track, lane: tr.lanes[k].id },
                None if l.disclosure(track).expand(3.0).contains(p) => Hit::Disclosure { track },
                _ => Hit::Header { track },
            };
        }
        if let Some(k) = lane {
            let found = tr.lanes[k].items.iter().rev().find(|it| l.lane_rect(track, k, it).contains(p));
            return match found {
                Some(it) => Hit::Item { track, id: it.id, zone: zone_at(l.lane_rect(track, k, it), p), row: false },
                None => Hit::Lane { track, lane: tr.lanes[k].id },
            };
        }
        if let Some(cut) = tr.cuts().iter().find(|c| (l.x(c.at) - p.x).abs() <= 5.0) {
            return Hit::Cut { track, left: cut.left, right: cut.right };
        }
        if let Some(it) = tr.sounding().iter().rev().find(|it| l.row_rect(track, it).contains(p)) {
            return Hit::Item { track, id: it.id, zone: zone_at(l.row_rect(track, it), p), row: true };
        }
        // A piece that does not play, shown where nothing does: its edges there may not be
        // its own, so only its body is taken.
        match tr.ghosts().into_iter().find(|(_, a, b)| l.rect(*a, *b, l.track_y(track)).contains(p)) {
            Some((it, ..)) => Hit::Item { track, id: it.id, zone: Zone::Body, row: true },
            None => Hit::Track { track },
        }
    }

    fn drag_for(&self, hit: Hit, mods: egui::Modifiers) -> Drag {
        match (self.tool, hit) {
            (_, Hit::Ruler) => Drag::Locators,
            (Tool::Select | Tool::Comp, Hit::Cut { .. }) => {
                if mods.alt {
                    Drag::CutFade
                } else {
                    Drag::Cut
                }
            }
            (Tool::Select, Hit::Item { zone, .. }) => match zone {
                Zone::Body if mods.alt => Drag::Copy,
                Zone::Body if mods.ctrl => Drag::Slip,
                Zone::Body => Drag::Move,
                Zone::TrimL if mods.alt => Drag::StretchL,
                Zone::TrimR if mods.alt => Drag::StretchR,
                Zone::TrimL => Drag::TrimL,
                Zone::TrimR => Drag::TrimR,
                Zone::FadeIn => Drag::FadeIn,
                Zone::FadeOut => Drag::FadeOut,
                Zone::Gain => Drag::Gain,
            },
            (Tool::Comp, Hit::Item { track, id, row: false, .. }) => {
                let tr = &self.proj.tracks[track];
                tr.lane_of(id).map_or(Drag::None, |k| Drag::Swipe { lane: tr.lanes[k].id })
            }
            (Tool::Comp, Hit::Lane { lane, .. }) => Drag::Swipe { lane },
            (Tool::Select, Hit::Lane { .. } | Hit::Track { .. }) => Drag::Band,
            _ => Drag::None,
        }
    }

    fn describe(&self, hit: Hit, mods: egui::Modifiers) -> String {
        let drag = self.drag_for(hit, mods);
        match (hit, drag) {
            (Hit::Ruler, _) => "Ruler: click puts the playhead, drag sets the locators (P: punch between them).".into(),
            (Hit::Solo { .. }, _) => {
                "Solo this lane: it is heard instead of the active pieces. Click again to hear the comp.".into()
            }
            (Hit::Disclosure { .. }, _) => "Show or hide the lanes (L).".into(),
            (Hit::Header { .. }, _) => "Click: the current track. Double-click: its takes.".into(),
            (Hit::Arm { track }, _) if self.armed == Some(track) => "Armed: R records here. Click to disarm.".into(),
            (Hit::Arm { .. }, _) => {
                "Arm for recording (A: the current track). One track at a time; the input is open while one is armed.".into()
            }
            (Hit::Cut { .. }, Drag::CutFade) => "A cut: drag away from it for a crossfade (both pieces reach over).".into(),
            (Hit::Cut { .. }, _) => {
                "A cut: drag moves it (both pieces, and the inactive pieces cut there). Alt-drag: crossfade.".into()
            }
            (Hit::Item { track, id, row, .. }, _) => {
                let tr = &self.proj.tracks[track];
                let Some(it) = tr.item(id) else { return String::new() };
                let lane = tr.lane_of(id).map_or(0, |k| k + 1);
                let what = match (self.tool, drag) {
                    (Tool::Split, _) => "click cuts this piece here (alt: every lane)".to_string(),
                    (Tool::Comp, _) if row => "what plays; choose in the lanes beneath".to_string(),
                    (Tool::Comp, _) => {
                        "click: this piece plays; drag along the lane: this lane plays over the stretch".to_string()
                    }
                    (_, Drag::Move) if row => {
                        "drag moves (alt: copy, ctrl: slip), also onto another track; double-click: the lanes".to_string()
                    }
                    (_, Drag::Move) => "drag moves (alt: copy, ctrl: slip), also onto another track; double-click: it plays, and again: glued to its neighbours".to_string(),
                    (_, d) => format!("{d:?}").to_lowercase(),
                };
                format!("{} on lane {lane}, {}: {what}", it.name, if it.active { "plays" } else { "inactive" })
            }
            (Hit::Lane { .. }, Drag::Swipe { .. }) => "Drag along the lane: this lane plays over the stretch.".into(),
            (_, Drag::Band) => {
                "Drag: a rubber band selects what it touches on this track (shift or cmd: adds to the selection).".into()
            }
            _ => String::new(),
        }
    }

    fn apply_drag(&mut self, p: Pos2, snap: bool) {
        let Some(press) = &mut self.press else { return };
        if !press.moved && (p - press.at).length() < 3.0 {
            return;
        }
        press.moved = true;
        let press = press.clone();
        if press.drag == Drag::Band {
            self.drag_band(&press, p);
            return;
        }
        let t = self.layout.t(p.x);
        let dt = t - press.t;
        let track = press.track;
        if !matches!(press.drag, Drag::Locators | Drag::None) {
            self.proj = press.before.clone();
        }
        let grabbed = match press.hit {
            Hit::Item { id, .. } => Some(id),
            _ => None,
        };
        let (a, b) = {
            let (a, b) = (self.snapped(press.t, snap), self.snapped(t, snap));
            (a.min(b), a.max(b))
        };
        match press.drag {
            Drag::None => {}
            Drag::Move | Drag::Copy => {
                let d = self.snapped(press.anchor + dt, snap) - press.anchor;
                let to = self.track_at(p.y).unwrap_or(track);
                let (tr, next) = self.proj.tr(track);
                let first = tr.items().filter(|i| press.ids.contains(&i.id)).map(|i| i.start).fold(f64::MAX, f64::min);
                let d = d.max(-first);
                if to != track {
                    // Onto another track: there they land as a recording would, on the first
                    // lane free where they lie.
                    let mut items = if press.drag == Drag::Move {
                        tr.take_out(&press.ids)
                    } else {
                        let mut copies: Vec<Item> = tr.items().filter(|i| press.ids.contains(&i.id)).cloned().collect();
                        copies.iter_mut().for_each(|c| c.id = fresh(next));
                        copies
                    };
                    items.iter_mut().for_each(|i| i.move_to(i.start + d));
                    let (other, next) = self.proj.tr(to);
                    let made = other.receive(items, next);
                    self.sel = Sel { track: to, ids: made };
                    return;
                }
                if press.drag == Drag::Move {
                    self.sel = Sel { track, ids: press.ids.clone() };
                    for id in &press.ids {
                        if let Some(it) = tr.item_mut(*id) {
                            it.move_to(it.start + d);
                        }
                    }
                } else if d.abs() > NEAR {
                    let made = tr.copy(&press.ids, d, next);
                    self.sel = Sel { track, ids: made };
                }
            }
            Drag::Locators => {
                if b - a > MIN_LEN {
                    self.loc = (a, b);
                }
            }
            Drag::Swipe { lane } => {
                if b - a > MIN_LEN {
                    let (tr, next) = self.proj.tr(track);
                    tr.activate(lane, a, b, true, true, next);
                }
            }
            Drag::Cut | Drag::CutFade => {
                let Hit::Cut { left, right, .. } = press.hit else { return };
                let tr = &mut self.proj.tracks[track];
                if press.drag == Drag::Cut {
                    tr.move_cut(left, right, self.layout.t(p.x).max(0.0));
                    if snap {
                        // Snapped as a cut, not as a pointer: the cut may have a crossfade around it.
                        let to = ((t / self.snap_grid()).round() * self.snap_grid()).max(0.0);
                        self.proj = press.before.clone();
                        self.proj.tracks[track].move_cut(left, right, to);
                    }
                } else {
                    tr.set_cut_fade(left, right, 2.0 * dt.abs());
                }
            }
            Drag::Gain => {
                // Every selected piece, by as many decibels.
                let factor = 10f32.powf((press.at.y - p.y) * 0.25 / 20.0);
                let tr = &mut self.proj.tracks[track];
                for id in &press.ids {
                    if let Some(it) = tr.item_mut(*id) {
                        it.set_gain(it.gain * factor);
                    }
                }
            }
            _ => {
                let to = self.snapped(t, snap);
                let Some(it) = grabbed.and_then(|id| self.proj.tracks[track].item_mut(id)) else { return };
                match press.drag {
                    Drag::Slip => {
                        it.slip(dt);
                    }
                    Drag::TrimL => it.trim_start(to),
                    Drag::TrimR => it.trim_end(to),
                    Drag::StretchL => it.stretch_start(to),
                    Drag::StretchR => it.stretch_end(to),
                    Drag::FadeIn => it.set_fade_in(t - it.start),
                    Drag::FadeOut => it.set_fade_out(it.end() - t),
                    _ => {}
                }
            }
        }
    }

    fn press(&mut self, p: Pos2, hit: Hit, mods: egui::Modifiers) {
        let t = self.layout.t(p.x);
        let track = match hit {
            Hit::Header { track }
            | Hit::Arm { track }
            | Hit::Disclosure { track }
            | Hit::Solo { track, .. }
            | Hit::Item { track, .. }
            | Hit::Cut { track, .. }
            | Hit::Lane { track, .. }
            | Hit::Track { track } => {
                self.cur_track = track;
                track
            }
            Hit::Ruler | Hit::None => self.cur_track,
        };
        let mut drag = self.drag_for(hit, mods);
        let mut ids = Vec::new();
        let mut anchor = t;
        match hit {
            Hit::Arm { track } => self.arm(track),
            Hit::Disclosure { track } => self.open[track] = !self.open[track],
            Hit::Solo { track, lane } => {
                let tr = &mut self.proj.tracks[track];
                tr.solo = if tr.solo == Some(lane) { None } else { Some(lane) };
            }
            Hit::Item { track, id, .. } if self.tool == Tool::Split => {
                let at = self.snapped(t, !mods.command);
                self.edit(|p| {
                    let (tr, next) = p.tr(track);
                    if mods.alt {
                        tr.split_all(at, &[], next);
                    } else {
                        tr.split(id, at, next);
                    }
                });
                drag = Drag::None;
            }
            Hit::Item { track, id, .. } if self.tool == Tool::Select => {
                if self.sel.track != track {
                    self.sel = Sel { track, ids: Vec::new() };
                }
                if mods.shift {
                    match self.sel.ids.iter().position(|x| *x == id) {
                        Some(n) => {
                            self.sel.ids.remove(n);
                        }
                        None => self.sel.ids.push(id),
                    }
                    drag = Drag::None;
                } else if !self.sel.ids.contains(&id) {
                    self.sel.ids = vec![id];
                }
                ids = self.sel.ids.clone();
                anchor = self.proj.tracks[track].item(id).map_or(t, |i| i.start);
            }
            Hit::Lane { .. } | Hit::Track { .. } if self.tool == Tool::Select => {
                // A band adds to what was selected, with shift or cmd, when that is of the same track.
                if !(mods.shift || mods.command) || self.sel.track != track {
                    self.sel = Sel { track, ids: Vec::new() };
                }
                ids = self.sel.ids.clone();
            }
            _ => {}
        }
        self.press = Some(Press { at: p, t, hit, drag, before: self.proj.clone(), moved: false, track, ids, anchor });
    }

    /// The track whose row or lanes are at `y`.
    fn track_at(&self, y: f32) -> Option<usize> {
        let l = &self.layout;
        (0..l.rows.len()).find(|n| {
            let b = l.block(*n);
            y >= b.top() && y <= b.bottom()
        })
    }

    /// Follows a rubber band from the press to `p`: what it touches on the pressed track,
    /// on its row and on the lanes shown beneath it, is selected, after what was selected
    /// at the press.
    fn drag_band(&mut self, press: &Press, p: Pos2) {
        let (l, track) = (&self.layout, press.track);
        let band = Rect::from_two_pos(press.at, p).intersect(l.lanes);
        let tr = &self.proj.tracks[track];
        let row = tr.sounding().into_iter().filter(|it| l.row_rect(track, it).intersects(band));
        let lanes = tr.lanes.iter().enumerate().take(l.rows[track].1);
        let lanes = lanes.flat_map(|(k, lane)| lane.items.iter().filter(move |it| l.lane_rect(track, k, it).intersects(band)));
        let mut ids = press.ids.clone();
        for it in row.chain(lanes) {
            if !ids.contains(&it.id) {
                ids.push(it.id);
            }
        }
        self.band = Some(band);
        self.sel = Sel { track, ids };
    }

    /// The piece plays: what a click with the Comp tool or a double-click does.
    pub fn choose(&mut self, track: usize, id: Id) {
        self.edit(|p| {
            let (tr, next) = p.tr(track);
            tr.choose(id, next);
        });
    }

    fn release(&mut self, snap: bool) {
        self.band = None;
        let Some(press) = self.press.take() else { return };
        if !press.moved {
            match (press.drag, press.hit) {
                (Drag::Locators, _) => self.set_playhead(self.snapped(press.t, snap)),
                (Drag::Swipe { .. }, Hit::Item { track, id, .. }) => self.choose(track, id),
                _ => {}
            }
            return;
        }
        // Pieces taken to another track: it is the current one now, and shows its lanes if
        // they took a new one.
        if matches!(press.drag, Drag::Move | Drag::Copy) && self.sel.track != press.track {
            let to = self.sel.track;
            self.cur_track = to;
            self.show_new_lanes(to, press.before.tracks[to].lanes.len());
            // What a move left empty behind goes, here and not while dragging, so that the
            // rows do not shift under the pointer.
            self.proj.tracks[press.track].drop_empty_lanes();
            self.fold_if_single(press.track);
        }
        if self.proj != press.before {
            self.undo.push(press.before);
            self.redo.clear();
        }
        self.prune();
        debug_assert_eq!(self.proj.check(), Ok(()));
    }

    /// On a lane: a piece that does not play plays, as itself; one that plays is glued to the
    /// neighbours that carry on from it. On the track's row or its header: the lanes show or
    /// hide.
    fn double_click(&mut self, p: Pos2) {
        match self.hit(p) {
            Hit::Item { track, id, row: false, .. } if self.tool == Tool::Select => {
                if self.proj.tracks[track].item(id).is_some_and(|i| i.active) {
                    self.glue(track, id);
                } else {
                    self.choose(track, id);
                }
            }
            Hit::Item { track, row: true, .. } | Hit::Header { track } => self.open[track] = !self.open[track],
            _ => {}
        }
    }

    /// A piece that plays, glued to the pieces beside it on its lane that play and carry on
    /// from it.
    fn glue(&mut self, track: usize, id: Id) {
        let mut glued = false;
        self.edit(|p| glued = p.tracks[track].glue_around(id));
        self.note = if glued {
            "Glued to the pieces beside it that play and carry on from it.".into()
        } else {
            "It plays already, and nothing beside it carries on from it to glue to.".into()
        };
    }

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
        let total = self.layout.rows.last().map_or(0.0, |r| r.0 + TRACK_H + r.1 as f32 * LANE_H) - lanes.top() + self.scroll_y;
        let max_y = (total - lanes.height() * 0.7).max(0.0);
        if self.scroll_y > max_y || self.scroll_y < 0.0 {
            self.scroll_y = self.scroll_y.clamp(0.0, max_y);
            self.lay_out(lanes);
        }

        // Pointer.
        if pressed && let Some(p) = over {
            let hit = self.hit(p);
            self.press(p, hit, mods);
        }
        if down && let Some(p) = hover {
            self.apply_drag(p, !mods.command);
        }
        if released {
            self.release(!mods.command);
        }
        if double && let Some(p) = over {
            self.double_click(p);
        }
        // A gesture may have added a lane.
        self.lay_out(lanes);
        let l = self.layout.clone();
        let hit = match &self.press {
            Some(press) => press.hit,
            None => over.map_or(Hit::None, |p| self.hit(p)),
        };
        if over.is_some() || self.press.is_some() {
            self.status = self.describe(hit, mods);
        }
        let drag = match &self.press {
            Some(press) => press.drag,
            None => self.drag_for(hit, mods),
        };
        ui.ctx().set_cursor_icon(match (hit, drag) {
            (Hit::Disclosure { .. } | Hit::Solo { .. }, _) => CursorIcon::PointingHand,
            (_, Drag::Move) => CursorIcon::Grab,
            (_, Drag::Copy) => CursorIcon::Copy,
            (_, Drag::Slip) => CursorIcon::AllScroll,
            (_, Drag::TrimL | Drag::TrimR | Drag::StretchL | Drag::StretchR | Drag::Cut | Drag::CutFade) => {
                CursorIcon::ResizeHorizontal
            }
            (_, Drag::FadeIn | Drag::FadeOut) => CursorIcon::Crosshair,
            (_, Drag::Gain) => CursorIcon::ResizeVertical,
            (_, Drag::Swipe { .. }) => CursorIcon::Cell,
            (Hit::Item { .. }, _) if self.tool == Tool::Split => CursorIcon::VerticalText,
            _ => CursorIcon::Default,
        });

        // Ground, headers, ruler, grid.
        painter.rect_filled(rect, 0.0, BG);
        painter.rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), lanes.top())), 0.0, PANEL);
        let lane_clip = painter.with_clip_rect(lanes);
        let ruler = Rect::from_min_max(pos2(lanes.left(), rect.top()), pos2(rect.right(), lanes.top()));
        let ruler_clip = painter.with_clip_rect(ruler);
        let head_clip =
            painter.with_clip_rect(Rect::from_min_max(pos2(rect.left(), lanes.top()), pos2(lanes.left(), rect.bottom())));
        let (t_left, t_right) = (l.t(lanes.left()), l.t(lanes.right()));
        for (n, tr) in self.proj.tracks.iter().enumerate() {
            let (top, shown) = l.rows[n];
            lane_clip.rect_filled(
                Rect::from_min_max(pos2(lanes.left(), top), pos2(lanes.right(), top + TRACK_H - 1.0)),
                0.0,
                LANE,
            );
            head_clip.rect_filled(l.block(n).with_max_x(lanes.left() - 1.0), 0.0, PANEL);
            // The track's colour, down the header's edge.
            let edge =
                Rect::from_min_max(pos2(lanes.left() - HEADER_W, top), pos2(lanes.left() - HEADER_W + 4.0, top + TRACK_H - 1.0));
            head_clip.rect_filled(edge, 0.0, tint(tr.colour, 1.0, BG));
            let color = if n == self.cur_track { TEXT } else { DIM };
            let d = l.disclosure(n);
            let tri = if shown > 0 {
                vec![d.left_top() + vec2(3.0, 5.0), d.right_top() + vec2(-3.0, 5.0), d.center_bottom() - vec2(0.0, 3.0)]
            } else {
                vec![d.left_top() + vec2(5.0, 3.0), d.right_center() - vec2(3.0, 0.0), d.left_bottom() + vec2(5.0, -3.0)]
            };
            head_clip.add(Shape::convex_polygon(tri, color, Stroke::NONE));
            head_clip.text(pos2(d.right() + 4.0, top + 9.0), egui::Align2::LEFT_TOP, &tr.name, FontId::proportional(13.0), color);
            let lanes_said = match (tr.lanes.len(), tr.solo.and_then(|id| tr.lanes.iter().find(|x| x.id == id))) {
                (_, Some(lane)) => format!("solo: {}", lane.name),
                (1, _) => "1 lane".to_string(),
                (k, _) => format!("{k} lanes"),
            };
            let said = if self.armed == Some(n) {
                format!("{lanes_said}, armed")
            } else if self.armed.is_none() && !self.live && n == self.cur_track {
                format!("{lanes_said}, records here")
            } else {
                lanes_said
            };
            head_clip.text(pos2(d.right() + 4.0, top + 29.0), egui::Align2::LEFT_TOP, said, FontId::proportional(10.0), DIM);
            let arm = l.arm_rect(n);
            if self.armed == Some(n) {
                head_clip.circle_filled(arm.center(), 6.0, RED);
            } else {
                head_clip.circle_stroke(arm.center(), 5.5, Stroke::new(1.5, DIM));
            }
            for k in 0..shown {
                let (y0, y1) = l.lane_y(n, k);
                lane_clip.rect_filled(Rect::from_min_max(pos2(lanes.left(), y0), pos2(lanes.right(), y1)), 0.0, SUB_LANE);
                let c = PALETTE[k % PALETTE.len()];
                head_clip.rect_filled(
                    Rect::from_min_max(pos2(d.right() + 4.0, y0 + 8.0), pos2(d.right() + 8.0, y1 - 8.0)),
                    2.0,
                    tint(c, 1.0, BG),
                );
                head_clip.text(
                    pos2(d.right() + 14.0, (y0 + y1) / 2.0),
                    egui::Align2::LEFT_CENTER,
                    &tr.lanes[k].name,
                    FontId::proportional(11.0),
                    DIM,
                );
                let solo = tr.solo == Some(tr.lanes[k].id);
                let s = l.solo_rect(n, k);
                head_clip.rect_filled(s, 3.0, if solo { ACCENT } else { LINE });
                head_clip.text(
                    s.center(),
                    egui::Align2::CENTER_CENTER,
                    "S",
                    FontId::proportional(10.5),
                    if solo { BG } else { DIM },
                );
            }
        }
        let mut step = BAR;
        while step * self.pps < 40.0 {
            step *= 2.0;
        }
        let mut t = (t_left / step).floor() * step;
        while t < t_right {
            let x = l.x(t).round();
            lane_clip
                .line_segment([pos2(x, lanes.top()), pos2(x, lanes.bottom())], Stroke::new(1.0, Color32::from_white_alpha(16)));
            // Bar 1 is at two seconds: what is before it has no number.
            if t >= BAR {
                ruler_clip.text(
                    pos2(x + 4.0, rect.top() + 7.0),
                    egui::Align2::LEFT_TOP,
                    format!("{}", (t / BAR).round() as i64),
                    FontId::monospace(10.0),
                    DIM,
                );
            }
            t += step;
        }
        // The locators: a band in the ruler, lit when punch is on.
        let band = Rect::from_min_max(pos2(l.x(self.loc.0), lanes.top() - 6.0), pos2(l.x(self.loc.1), lanes.top() - 1.0));
        let loc_color = if self.punch { RED } else { DIM.gamma_multiply(0.6) };
        ruler_clip.rect_filled(band, 1.0, loc_color);
        for x in [band.left(), band.right()] {
            lane_clip
                .line_segment([pos2(x, lanes.top()), pos2(x, lanes.bottom())], Stroke::new(1.0, loc_color.gamma_multiply(0.45)));
        }

        // Items, lanes, waveforms.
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

        // The rubber band, in the accent with a faint fill, as in the app.
        if let Some(band) = self.band {
            lane_clip.rect_filled(band, 0.0, ACCENT.gamma_multiply(0.12));
            lane_clip.rect_stroke(band, 0.0, Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
        }
        // The recording that runs, the playhead.
        if let Some(start) = self.rec {
            let (a, b) = if self.punch { (start.max(self.loc.0), self.playhead.min(self.loc.1)) } else { (start, self.playhead) };
            if b > a {
                let r = l.rect(a, b, l.track_y(self.rec_track));
                lane_clip.rect_filled(r, 2.0, Color32::from_rgba_unmultiplied(0xe8, 0x5a, 0x5a, 110));
                if let Some(take) = &self.take {
                    live_wave(&lane_clip, &l, r, start, &take.peaks);
                }
            }
        }
        let px = l.x(self.playhead).round();
        if px >= lanes.left() {
            let color = if self.rec.is_some() { RED } else { ACCENT };
            painter.line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(1.0, color));
            painter.add(Shape::convex_polygon(
                vec![pos2(px - 5.0, rect.top()), pos2(px + 6.0, rect.top()), pos2(px + 0.5, rect.top() + 9.0)],
                color,
                Stroke::NONE,
            ));
        }
        painter.line_segment(
            [pos2(lanes.left() - 1.0, rect.top()), pos2(lanes.left() - 1.0, rect.bottom())],
            Stroke::new(1.0, LINE),
        );
        painter.line_segment([pos2(rect.left(), lanes.top()), pos2(rect.right(), lanes.top())], Stroke::new(1.0, LINE));
    }

    /// One item in `r`: on the track's row (`span` is what it plays there, crossfades
    /// included) or on its lane.
    #[allow(clippy::too_many_arguments)]
    fn draw_item(&self, d: &mut Draw, painter: &Painter, r: Rect, it: &Item, span: &Span, c: [u8; 3], row: bool, hit: Hit) {
        let lanes = self.layout.lanes;
        if r.right() < lanes.left() || r.left() > lanes.right() {
            return;
        }
        let lit = it.active || row;
        let ground = if lit { tint(c, 0.34, LANE) } else { tint(c, 0.07, SUB_LANE) };
        d.ground.push((lanes, Shape::rect_filled(r, 3.0, ground)));
        let edge = if lit { tint(c, 0.8, LANE) } else { tint(c, 0.3, SUB_LANE) };
        d.over.push((lanes, Shape::rect_stroke(r, 3.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside)));
        d.wave(&self.layout, &self.bank, span, r, if lit { tint(c, 1.0, LANE) } else { tint(c, 0.4, SUB_LANE) });
        let mut name = it.name.clone();
        if (it.gain - 1.0).abs() > 0.005 {
            name += &format!("  {:+.1} dB", 20.0 * it.gain.log10());
        }
        if (it.rate - 1.0).abs() > 0.001 {
            name += &format!("  x{:.2}", 1.0 / it.rate);
        }
        d.text(
            painter,
            r.shrink(1.0),
            r.left_top() + vec2(4.0, 2.0),
            &name,
            10.0,
            if lit { TEXT } else { DIM.gamma_multiply(0.75) },
        );
        if it.fade_in > 0.0 {
            self.fade_curve(d, r, r.left(), self.layout.x(it.start + it.fade_in));
        }
        if it.fade_out > 0.0 {
            self.fade_curve(d, r, r.right(), self.layout.x(it.end() - it.fade_out));
        }
        if self.sel.ids.contains(&it.id) {
            d.over.push((lanes, Shape::rect_stroke(r, 3.0, Stroke::new(1.5, ACCENT), egui::StrokeKind::Inside)));
        }
        if let Hit::Item { id, zone, row: on_row, .. } = hit
            && id == it.id
            && on_row == row
            && self.tool == Tool::Select
        {
            self.zone_mark(d, r, zone);
        }
    }

    fn draw_track(&self, d: &mut Draw, painter: &Painter, track: usize, hit: Hit) {
        let l = &self.layout;
        let lanes = l.lanes;
        let tr = &self.proj.tracks[track];
        // With the lanes open each piece has its lane's colour, to tell the takes apart; folded,
        // the track's own.
        let color_of =
            |id: Id| if l.rows[track].1 > 0 { PALETTE[tr.lane_of(id).unwrap_or(0) % PALETTE.len()] } else { tr.colour };

        // The row: what plays.
        let sounding = tr.sounding();
        let played = spans(&sounding);
        for (it, span) in sounding.iter().zip(&played) {
            self.draw_item(d, painter, l.row_rect(track, it), it, span, color_of(it.id), true, hit);
        }
        let (y0, y1) = l.track_y(track);
        // Where nothing plays, what lies beneath and could: dim, as on its lane.
        for (it, a, b) in tr.ghosts() {
            let span = Span { out_start: a, out_end: b, src_start: it.src_at(a), envs: Vec::new(), ..it.span() };
            self.draw_item(d, painter, l.rect(a, b, (y0, y1)), it, &span, color_of(it.id), false, hit);
        }
        // Where the lanes hold more than one piece, slanted lines behind the waveform on the
        // row, as Cubase marks a track whose lanes overlap. A crossfade's overlap is not counted.
        for (a, b) in tr.stacked(OVERHANG) {
            let r = l.rect(a, b, (y0, y1)).shrink2(vec2(0.0, 1.0));
            let h = r.height();
            let mut x = (r.left() / 9.0).floor() * 9.0 - h;
            while x < r.right() {
                let line = Shape::line_segment(
                    [pos2(x, r.bottom()), pos2(x + h, r.top())],
                    Stroke::new(1.0, Color32::from_white_alpha(22)),
                );
                d.ground.push((r, line));
                x += 9.0;
            }
        }
        let bottom = l.block(track).bottom();
        for cut in tr.cuts() {
            let x = l.x(cut.at).round();
            let hot = matches!(hit, Hit::Cut { left, right, .. } if left == cut.left && right == cut.right);
            if cut.fade > 0.0 {
                // The crossfade: both pieces sound from one line's foot to the other's.
                let (xa, xb) = (l.x(cut.at - cut.fade / 2.0), l.x(cut.at + cut.fade / 2.0));
                let r = Rect::from_min_max(pos2(xa, y0), pos2(xb, y1));
                d.over.push((lanes, Shape::rect_filled(r, 0.0, Color32::from_black_alpha(70))));
                d.line(lanes, pos2(xa, y0), pos2(xb, y1), 1.0, TEXT);
                d.line(lanes, pos2(xa, y1), pos2(xb, y0), 1.0, TEXT);
            }
            d.line(lanes, pos2(x, y0 - 2.0), pos2(x, y1 + 2.0), if hot { 2.0 } else { 1.0 }, if hot { ACCENT } else { TEXT });
            d.line(lanes, pos2(x, y1 + 2.0), pos2(x, bottom), 1.0, Color32::from_white_alpha(if hot { 90 } else { 28 }));
        }

        // The lanes: everything there is, lit where it plays.
        for k in 0..l.rows[track].1 {
            let c = PALETTE[k % PALETTE.len()];
            for it in &tr.lanes[k].items {
                self.draw_item(d, painter, l.lane_rect(track, k, it), it, &it.span(), c, false, hit);
            }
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

    /// One frame of the window: what eframe calls, and what the tests call without it.
    pub fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let dt = ctx.input(|i| i.stable_dt) as f64;
        self.keys(&ctx);
        self.sync_player(dt);
        self.capture();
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
                let punch = if self.punch { "punch on" } else { "punch off" };
                ui.label(egui::RichText::new(punch).color(if self.punch { RED } else { DIM }).size(12.0));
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
                let keys = "Space play   R record   A arm   P punch   C click   [ ] bar   shift-[ ] locators   L lanes   S split   M play/silence   K clean up   F flatten   Del   cmd-A   cmd-Z";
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
