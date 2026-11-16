//! The window of the spike. A comp is drawn on the track's row as what it plays, pieces
//! named after their takes, under a title strip. One comp per track is open: its takes are
//! lanes beneath, and each take's recording carries on, dimmed, beyond the comp's edges. Every drag is one model operation applied to the project as it was at the press,
//! so a drag is always a preview of that operation.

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
const STRIP_H: f32 = 13.0;

const BG: Color32 = Color32::from_rgb(0x13, 0x14, 0x1a);
const PANEL: Color32 = Color32::from_rgb(0x1b, 0x1d, 0x25);
const LANE: Color32 = Color32::from_rgb(0x18, 0x1a, 0x21);
const SUB_LANE: Color32 = Color32::from_rgb(0x20, 0x22, 0x2b);
const LINE: Color32 = Color32::from_rgb(0x2d, 0x30, 0x3c);
const TEXT: Color32 = Color32::from_rgb(0xe9, 0xea, 0xf1);
const DIM: Color32 = Color32::from_rgb(0xa3, 0xa7, 0xb9);
const ACCENT: Color32 = Color32::from_rgb(0xf4, 0xb6, 0x3f);
const RED: Color32 = Color32::from_rgb(0xe8, 0x5a, 0x5a);
/// One colour per recording, wherever it shows: in each comp that has it and as a plain item.
const PALETTE: [[u8; 3]; 6] =
    [[0x6a, 0xa9, 0xf2], [0xe8, 0x89, 0xb6], [0x56, 0xc7, 0xb6], [0xe3, 0xbd, 0x55], [0xb0, 0x8c, 0xf0], [0xf0, 0x94, 0x5c]];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Split,
    Range,
    Comp,
}

const TOOLS: [(Tool, &str, Key); 4] = [
    (Tool::Select, "Select", Key::Num1),
    (Tool::Split, "Split", Key::Num2),
    (Tool::Range, "Range", Key::Num3),
    (Tool::Comp, "Comp", Key::Num4),
];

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
    /// The triangle in a comp's title strip.
    Disclosure {
        track: usize,
        comp: Id,
    },
    Solo {
        track: usize,
        comp: Id,
        lane: Id,
    },
    /// An item of the track, plain or a comp, on the track's row.
    Item {
        track: usize,
        id: Id,
        zone: Zone,
    },
    /// A piece of a comp, on its lane.
    Piece {
        track: usize,
        comp: Id,
        id: Id,
        zone: Zone,
    },
    /// Where two pieces of what a comp plays meet, on the track's row.
    Cut {
        track: usize,
        comp: Id,
        left: Id,
        right: Id,
    },
    /// A lane of an open comp, where it has nothing.
    Lane {
        track: usize,
        comp: Id,
        lane: Id,
    },
    /// A lane of the open comp beyond the comp's edges: the recordings carry on there,
    /// to look at.
    Beyond {
        track: usize,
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
    /// An edge that takes the neighbour's edge along.
    PushL,
    PushR,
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
    Range,
    RangeCopy,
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
    /// The comp the gesture is inside, if it is.
    comp: Option<Id>,
    /// What a move or a copy takes along, and where the grabbed thing started on the track.
    ids: Vec<Id>,
    anchor: f64,
}

/// The selection: items of one track, or (`comp`) pieces of one comp.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sel {
    pub track: usize,
    pub comp: Option<Id>,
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

    /// The strip above a track's row, where a comp has its title.
    pub fn strip_y(&self, track: usize) -> (f32, f32) {
        let top = self.rows[track].0;
        (top + 2.0, top + 2.0 + STRIP_H)
    }

    /// The track's own row: its items, and for a comp what it plays.
    pub fn track_y(&self, track: usize) -> (f32, f32) {
        let top = self.rows[track].0;
        (top + STRIP_H + 4.0, top + TRACK_H - 3.0)
    }

    pub fn lane_y(&self, track: usize, k: usize) -> (f32, f32) {
        let top = self.rows[track].0 + TRACK_H + k as f32 * LANE_H;
        (top + 1.0, top + LANE_H - 2.0)
    }

    pub fn rect(&self, a: f64, b: f64, y: (f32, f32)) -> Rect {
        Rect::from_min_max(pos2(self.x(a), y.0), pos2(self.x(b), y.1))
    }

    /// An item of the track on the track's row.
    pub fn row_rect(&self, track: usize, it: &Item) -> Rect {
        self.rect(it.start, it.end(), self.track_y(track))
    }

    /// A piece of the comp `it` on lane `k`, where it would be if the comp's edges did not
    /// cut it off.
    pub fn piece_rect(&self, track: usize, it: &Item, k: usize, piece: &Item) -> Rect {
        self.rect(it.from_content(piece.start), it.from_content(piece.end()), self.lane_y(track, k))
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

    /// The triangle in a comp's title strip that shows and hides its lanes.
    pub fn disclosure(&self, track: usize, it: &Item) -> Rect {
        let (y0, y1) = self.strip_y(track);
        Rect::from_min_max(pos2(self.x(it.start) + 2.0, y0), pos2(self.x(it.start) + 16.0, y1))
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

/// The colour of a take, by the number in its name; what has none (a flat item, the
/// double, the lane of copies) takes the first.
fn colour(name: &str) -> [u8; 3] {
    let n: usize = name.rsplit(' ').next().and_then(|n| n.parse().ok()).unwrap_or(1);
    PALETTE[(n + PALETTE.len() - 1) % PALETTE.len()]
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
    /// Per track, the comp whose takes are shown, by item id: one at a time on a track.
    /// It may name a comp that is gone, so that undo brings it back open.
    pub open: Vec<Option<Id>>,
    /// A stretch of one comp, made with the Range tool, in the track's time: alt-drag
    /// copies what plays in it.
    pub range: Option<(usize, Id, f64, f64)>,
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
        let first = |t: &Track| {
            let mut comps: Vec<&Item> = t.items.iter().filter(|i| i.comp.is_some()).collect();
            comps.sort_by(|a, b| a.start.total_cmp(&b.start));
            comps.first().map(|i| i.id)
        };
        let open = proj.tracks.iter().map(first).collect();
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
            range: None,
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
        self.settle(before);
    }

    /// After a command or a drag: no empty lane, no comp of one lane; an undo step if
    /// anything changed; and nothing selected that is gone.
    fn settle(&mut self, before: Project) {
        self.proj.tidy();
        if self.proj != before {
            self.undo.push(before);
            self.redo.clear();
        }
        self.prune();
        debug_assert_eq!(self.proj.check(), Ok(()));
    }

    /// A choice can glue pieces together, and a comp can become plain items: what is gone
    /// is no longer selected, open or ranged over.
    fn prune(&mut self) {
        let Some(tr) = self.proj.tracks.get(self.sel.track) else {
            self.sel = Sel::default();
            return;
        };
        match self.sel.comp {
            Some(c) => match tr.comp(c) {
                Some(comp) => self.sel.ids.retain(|id| comp.item(*id).is_some()),
                None => self.sel = Sel { track: self.sel.track, comp: None, ids: Vec::new() },
            },
            None => self.sel.ids.retain(|id| tr.item(*id).is_some()),
        }
        if self.range.is_some_and(|(track, comp, ..)| self.proj.tracks[track].comp(comp).is_none()) {
            self.range = None;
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

    /// The comps the selection is about: the one its pieces are in, or the selected comps.
    fn selected_comps(&self) -> Vec<Id> {
        let tr = &self.proj.tracks[self.sel.track];
        match self.sel.comp {
            Some(c) => vec![c],
            None => self.sel.ids.iter().copied().filter(|id| tr.comp(*id).is_some()).collect(),
        }
    }

    // ---- commands ----------------------------------------------------------------------

    /// R: starts a recording at the playhead on the armed track, or stops the one that runs.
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

    /// The recording becomes a plain item, or a take of the item it was made over.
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
        let mut made = Vec::new();
        self.edit(|p| {
            let len = p.source_lens[source];
            let (tr, next) = p.tr(track);
            made = tr.record(a, b, source, len, next);
        });
        let tr = &self.proj.tracks[track];
        let takes: Vec<(Id, Id)> = made.iter().copied().filter(|(item, _)| tr.comp(*item).is_some()).collect();
        let plain = made.len() - takes.len();
        // The first comp the recording landed in is the one to look at.
        match takes.first() {
            Some((item, piece)) => {
                self.open[track] = Some(*item);
                self.sel = Sel { track, comp: Some(*item), ids: vec![*piece] };
            }
            None => self.sel = Sel { track, comp: None, ids: made.iter().map(|m| m.0).collect() },
        }
        self.note = match (takes.len(), plain) {
            (0, _) => "Recorded on empty track: a plain item. Record over it and it becomes a comp.".into(),
            (1, 0) => "Recorded over what was there: a take of that comp. It plays where it lies; what played there is cut at its ends and silent.".into(),
            (k, 0) => format!("Recorded across {k} items: cut at their edges, a take in each comp. G glues them into one."),
            (k, n) => format!(
                "Recorded across edges: cut there, a take in {k} comp{}, and {n} plain item{} of its own where nothing was. G glues them into one.",
                if k == 1 { "" } else { "s" },
                if n == 1 { "" } else { "s" }
            ),
        };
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

    /// S: cuts the selection at the playhead, or every item of the current track there.
    pub fn split_at_playhead(&mut self) {
        let (t, cur, sel) = (self.playhead, self.cur_track, self.sel.clone());
        self.edit(|p| match sel.comp {
            Some(c) => {
                let local = p.tracks[sel.track].item(c).map(|i| i.to_content(t));
                if let Some(((comp, next), local)) = p.comp(sel.track, c).zip(local) {
                    for id in &sel.ids {
                        comp.split(*id, local, next);
                    }
                }
            }
            None => {
                let track = if sel.ids.is_empty() { cur } else { sel.track };
                let (tr, next) = p.tr(track);
                let ids = if sel.ids.is_empty() { tr.items.iter().map(|i| i.id).collect() } else { sel.ids };
                for id in ids {
                    tr.split(id, t, next);
                }
            }
        });
    }

    /// M: the selection plays or does not. Making a piece silent leaves silence; making it
    /// play again displaces what played there.
    pub fn toggle_active(&mut self) {
        let sel = self.sel.clone();
        self.edit(|p| match sel.comp {
            Some(c) => {
                let Some(window) = p.tracks[sel.track].item(c).map(Item::window) else { return };
                let Some((comp, next)) = p.comp(sel.track, c) else { return };
                let all = sel.ids.iter().all(|id| comp.item(*id).is_some_and(|i| i.active));
                for id in sel.ids {
                    if all {
                        comp.item_mut(id).unwrap().active = false;
                    } else {
                        comp.choose(id, 0.0, true, window, next);
                    }
                }
            }
            None => {
                let tr = &mut p.tracks[sel.track];
                let all = sel.ids.iter().all(|id| tr.item(*id).is_some_and(|i| i.active));
                tr.items.iter_mut().filter(|i| sel.ids.contains(&i.id)).for_each(|i| i.active = !all);
            }
        });
    }

    /// K: in the selected comps (or every comp of the current track), what does not play
    /// is deleted. A comp left with one take is plain items again.
    pub fn clean_up(&mut self) {
        let (track, mut comps) = (self.sel.track, self.selected_comps());
        let cur = self.cur_track;
        self.edit(|p| {
            let track = if comps.is_empty() {
                comps = p.tracks[cur].items.iter().filter(|i| i.comp.is_some()).map(|i| i.id).collect();
                cur
            } else {
                track
            };
            for c in comps {
                if let Some(comp) = p.tracks[track].comp_mut(c) {
                    comp.clean_up();
                }
            }
        });
        self.note = "Cleaned up: what did not play is deleted. A comp left with one take is plain items.".into();
    }

    /// F: the selected comp (or the comp the selected pieces are in) becomes one plain
    /// item of what it played, in a file of its own.
    pub fn flatten(&mut self) {
        let track = self.sel.track;
        let ids = match self.sel.comp {
            Some(c) => vec![c],
            None => self.sel.ids.clone(),
        };
        let mut made = Vec::new();
        for id in ids {
            let Some(it) = self.proj.tracks[track].item(id).filter(|i| i.active).cloned() else { continue };
            let samples = render(&spans(&[&it]), &self.bank, RATE, it.start, (it.len * RATE) as usize);
            self.flats += 1;
            let mut bank = (*self.bank).clone();
            let source = bank.add(Source::new(&format!("flat {}", self.flats), RATE, samples));
            self.bank = Arc::new(bank);
            // The player holds the old sources.
            self.player = None;
            self.playing = false;
            let name = format!("Flat {}", self.flats);
            self.edit(|p| {
                p.source_lens.push(it.len);
                let flat = Item::audio(p.id(), &name, source, it.start, it.len, 0.0, (0.0, it.len));
                made.push(flat.id);
                let tr = &mut p.tracks[track];
                tr.delete(&[id]);
                tr.items.push(flat);
            });
        }
        if made.is_empty() {
            self.note = "Nothing to flatten: select an item first.".into();
        } else {
            self.sel = Sel { track, comp: None, ids: made };
            self.note = "Flattened: one plain item of what it played. The takes are gone (undo brings them back).".into();
        }
    }

    pub fn delete(&mut self) {
        let sel = self.sel.clone();
        self.edit(|p| match sel.comp {
            Some(c) => {
                if let Some(comp) = p.tracks[sel.track].comp_mut(c) {
                    comp.delete(&sel.ids);
                }
            }
            None => p.tracks[sel.track].delete(&sel.ids),
        });
    }

    /// The comp's takes are shown, and those of no other comp of its track; or hidden if
    /// they were.
    pub fn toggle_open(&mut self, track: usize, comp: Id) {
        self.open[track] = if self.open[track] == Some(comp) { None } else { Some(comp) };
    }

    /// L: hides the takes of the track's open comp, or shows those of the comp that is
    /// selected, else under the playhead, else the track's first.
    pub fn toggle_lanes(&mut self, track: usize) {
        let tr = &self.proj.tracks[track];
        if self.open[track].is_some_and(|c| tr.comp(c).is_some()) {
            self.open[track] = None;
            return;
        }
        let mut comps: Vec<&Item> = tr.items.iter().filter(|i| i.comp.is_some()).collect();
        comps.sort_by(|a, b| a.start.total_cmp(&b.start));
        let selected = if self.sel.track == track { self.selected_comps() } else { Vec::new() };
        let found = comps
            .iter()
            .find(|i| selected.contains(&i.id))
            .or_else(|| comps.iter().find(|i| i.start <= self.playhead && i.end() > self.playhead))
            .or(comps.first());
        if let Some(it) = found {
            self.open[track] = Some(it.id);
        }
    }

    /// G: the selected items of a track become one comp; with one selected, it and what
    /// touches it on either side.
    pub fn glue(&mut self) {
        let track = self.sel.track;
        let tr = &self.proj.tracks[track];
        let mut ids: Vec<Id> = match self.sel.comp {
            Some(c) => vec![c],
            None => self.sel.ids.clone(),
        };
        if let [one] = ids[..]
            && let Some(it) = tr.item(one)
        {
            let touching = |i: &&Item| (i.end() - it.start).abs() < NEAR || (i.start - it.end()).abs() < NEAR;
            ids.extend(tr.items.iter().filter(touching).map(|i| i.id));
        }
        let span = tr
            .items
            .iter()
            .filter(|i| ids.contains(&i.id))
            .fold((f64::MAX, f64::MIN), |(a, b), i| (a.min(i.start), b.max(i.end())));
        let mut done = false;
        self.edit(|p| {
            let (tr, next) = p.tr(track);
            done = tr.glue(&ids, next);
        });
        if !done {
            self.note =
                "Nothing to glue: select two or more items in a row (shift-click, or cmd-A), or one that touches another.".into();
            return;
        }
        let made: Vec<&Item> =
            self.proj.tracks[track].items.iter().filter(|i| i.start >= span.0 - NEAR && i.end() <= span.1 + NEAR).collect();
        self.sel = Sel { track, comp: None, ids: made.iter().map(|i| i.id).collect() };
        if let Some(id) = made.iter().find(|i| i.comp.is_some()).map(|i| i.id) {
            self.open[track] = Some(id);
        }
        self.note = "Glued: one comp. A take that carried on from one item into the next is one lane again.".into();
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
                    self.sel = Sel { track, comp: None, ids: self.proj.tracks[track].items.iter().map(|i| i.id).collect() };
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
                Key::L => self.toggle_lanes(self.cur_track),
                Key::G => self.glue(),
                Key::S => self.split_at_playhead(),
                Key::M => self.toggle_active(),
                Key::K => self.clean_up(),
                Key::F => self.flatten(),
                Key::Delete | Key::Backspace => self.delete(),
                Key::Escape => {
                    self.range = None;
                    self.sel.ids.clear();
                }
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
                let shown = self.open[n].and_then(|c| t.comp(c)).map_or(0, |c| c.lanes.len());
                let row = (top, shown);
                top += TRACK_H + shown as f32 * LANE_H + 6.0;
                row
            })
            .collect();
        self.layout = Layout { lanes, rows, pps: self.pps, scroll_t: self.scroll_t };
    }

    /// The open comp of this track: its takes are the lanes beneath.
    pub fn focus(&self, track: usize) -> Option<&Item> {
        self.open[track].and_then(|c| self.proj.tracks[track].item(c)).filter(|i| i.comp.is_some())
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
            return match (lane, self.focus(track)) {
                (Some(k), Some(it)) if l.solo_rect(track, k).contains(p) => match it.comp.as_ref().and_then(|c| c.lanes.get(k)) {
                    Some(lane) => Hit::Solo { track, comp: it.id, lane: lane.id },
                    None => Hit::Header { track },
                },
                _ => Hit::Header { track },
            };
        }
        let t = l.t(p.x);
        let mut order: Vec<&Item> = tr.items.iter().filter(|i| i.start <= t && i.end() >= t).collect();
        order.sort_by(|a, b| b.start.total_cmp(&a.start));
        if let Some(k) = lane {
            // The lanes of the open comp, between its edges: beyond them there is only to look.
            let Some(it) = order.iter().find(|i| self.open[track] == Some(i.id)) else { return Hit::Beyond { track } };
            let Some(lane) = it.comp.as_ref().and_then(|c| c.lanes.get(k)) else { return Hit::Track { track } };
            return match lane.items.iter().rev().find(|piece| l.piece_rect(track, it, k, piece).contains(p)) {
                Some(piece) => {
                    Hit::Piece { track, comp: it.id, id: piece.id, zone: zone_at(l.piece_rect(track, it, k, piece), p) }
                }
                None => Hit::Lane { track, comp: it.id, lane: lane.id },
            };
        }
        let Some(it) = order.first() else { return Hit::Track { track } };
        let (y0, _) = l.track_y(track);
        let Some(comp) = &it.comp else {
            return if p.y >= y0 {
                Hit::Item { track, id: it.id, zone: zone_at(l.row_rect(track, it), p) }
            } else {
                Hit::Track { track }
            };
        };
        if p.y < y0 {
            return if l.disclosure(track, it).expand(2.0).contains(p) {
                Hit::Disclosure { track, comp: it.id }
            } else {
                Hit::Item { track, id: it.id, zone: Zone::Body }
            };
        }
        let near = |c: &&Cut| (l.x(it.from_content(c.at)) - p.x).abs() <= 5.0 && c.at > it.window().0 && c.at < it.window().1;
        if let Some(cut) = comp.cuts().iter().find(near) {
            return Hit::Cut { track, comp: it.id, left: cut.left, right: cut.right };
        }
        Hit::Item { track, id: it.id, zone: zone_at(l.row_rect(track, it), p) }
    }

    fn drag_for(&self, hit: Hit, mods: egui::Modifiers, t: f64) -> Drag {
        let by_zone = |zone: Zone| match zone {
            Zone::Body if mods.alt => Drag::Copy,
            Zone::Body if mods.ctrl => Drag::Slip,
            Zone::Body => Drag::Move,
            Zone::TrimL if mods.alt => Drag::StretchL,
            Zone::TrimR if mods.alt => Drag::StretchR,
            Zone::TrimL if mods.ctrl => Drag::PushL,
            Zone::TrimR if mods.ctrl => Drag::PushR,
            Zone::TrimL => Drag::TrimL,
            Zone::TrimR => Drag::TrimR,
            Zone::FadeIn => Drag::FadeIn,
            Zone::FadeOut => Drag::FadeOut,
            Zone::Gain => Drag::Gain,
        };
        let comp_of = |hit: Hit| match hit {
            Hit::Item { track, id, .. } => self.proj.tracks[track].comp(id).map(|_| id),
            Hit::Piece { comp, .. } | Hit::Lane { comp, .. } | Hit::Cut { comp, .. } => Some(comp),
            _ => None,
        };
        match (self.tool, hit) {
            (_, Hit::Ruler) => Drag::Locators,
            (Tool::Select | Tool::Comp, Hit::Cut { .. }) => {
                if mods.alt {
                    Drag::CutFade
                } else {
                    Drag::Cut
                }
            }
            (Tool::Select, Hit::Item { zone, .. } | Hit::Piece { zone, .. }) => by_zone(zone),
            (Tool::Range, _) => match (comp_of(hit), self.range) {
                (Some(c), Some((_, comp, a, b))) if mods.alt && c == comp && t >= a && t <= b => Drag::RangeCopy,
                (Some(_), _) => Drag::Range,
                _ => Drag::None,
            },
            (Tool::Comp, Hit::Piece { track, comp, id, .. }) => {
                let found = self.proj.tracks[track].comp(comp).and_then(|c| c.lane_of(id).map(|k| c.lanes[k].id));
                found.map_or(Drag::None, |lane| Drag::Swipe { lane })
            }
            (Tool::Comp, Hit::Lane { lane, .. }) => Drag::Swipe { lane },
            (Tool::Select, Hit::Lane { .. } | Hit::Track { .. } | Hit::Beyond { .. }) => Drag::Band,
            _ => Drag::None,
        }
    }

    fn describe(&self, hit: Hit, mods: egui::Modifiers, t: f64) -> String {
        let drag = self.drag_for(hit, mods, t);
        match (hit, drag) {
            (Hit::Ruler, _) => "Ruler: click puts the playhead, drag sets the locators (P: punch between them).".into(),
            (Hit::Beyond { .. }, _) => {
                "Beyond the comp's edge: what the takes' recordings hold out here. Drag the comp's edge outward to bring it in."
                    .into()
            }
            (Hit::Solo { .. }, _) => "Solo this take: it is heard instead of the choice. Click again to hear the comp.".into(),
            (Hit::Disclosure { .. }, _) => "Show or hide the takes of this comp (also: double-click the comp).".into(),
            (Hit::Header { .. }, _) => "Click: the current track. Double-click: its takes.".into(),
            (Hit::Arm { track }, _) if self.armed == Some(track) => "Armed: R records here. Click to disarm.".into(),
            (Hit::Arm { .. }, _) => {
                "Arm for recording (A: the current track). One track at a time; the input is open while one is armed.".into()
            }
            (Hit::Cut { .. }, Drag::CutFade) => "A cut: drag away from it for a crossfade (both pieces reach over).".into(),
            (Hit::Cut { .. }, Drag::Cut) => "A cut: drag moves it (both pieces). Alt-drag: crossfade.".into(),
            (_, Drag::RangeCopy) => {
                "Drag: what plays in the range is copied to where you drop it, as pieces of this comp.".into()
            }
            (_, Drag::Range) => "Drag a range over the comp; alt-drag the range to copy what plays in it.".into(),
            (Hit::Item { track, id, .. }, _) => {
                let Some(it) = self.proj.tracks[track].item(id) else { return String::new() };
                let what = match (self.tool, drag) {
                    (Tool::Split, _) => "click cuts it here".to_string(),
                    (Tool::Comp, _) => "what plays; choose in the takes beneath (double-click opens them)".to_string(),
                    (_, Drag::Move) => "drag moves it (alt: copy, ctrl: slip); F flattens, G glues it to what it touches".to_string(),
                    (_, Drag::TrimL | Drag::TrimR) => {
                        "drag the edge: outward shows more of what was recorded, and over a neighbour it crossfades (ctrl: push the neighbour's edge instead; alt: stretch)".to_string()
                    }
                    (_, Drag::PushL | Drag::PushR) => {
                        "drag the edge outward: the neighbour's edge goes before it, one grows as the other shrinks".to_string()
                    }
                    (_, d) => format!("{d:?}").to_lowercase(),
                };
                match &it.comp {
                    Some(c) => format!("A comp, a view on {} takes: {what}", c.lanes.len()),
                    None => format!("{}, a plain item: {what}", it.name),
                }
            }
            (Hit::Piece { track, comp, id, .. }, _) => {
                let Some(it) = self.proj.tracks[track].comp(comp).and_then(|c| c.item(id)) else { return String::new() };
                let what = match (self.tool, drag) {
                    (Tool::Split, _) => "click cuts this piece here (alt: every take)".to_string(),
                    (Tool::Comp, _) => {
                        "click: this take plays where the piece under the pointer plays (alt: over its own length); drag: over the stretch".to_string()
                    }
                    (_, Drag::Move) => "drag moves (alt: copy, heard where it lands; ctrl: slip); double-click: this take plays here".to_string(),
                    (_, d) => format!("{d:?}").to_lowercase(),
                };
                format!("{}, {}: {what}", it.name, if it.active { "plays" } else { "silent" })
            }
            (Hit::Lane { .. }, Drag::Swipe { .. }) => {
                "Drag along the take: it plays over the stretch, where it has anything.".into()
            }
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
        if !matches!(press.drag, Drag::Range | Drag::Locators | Drag::None) {
            self.proj = press.before.clone();
        }
        let (a, b) = {
            let (a, b) = (self.snapped(press.t, snap), self.snapped(t, snap));
            (a.min(b), a.max(b))
        };
        // Inside a comp, times are its local ones.
        let map = press.comp.and_then(|c| self.proj.tracks[track].item(c)).map(|i| (i.start, i.offset, i.rate));
        let local = |t: f64| map.map_or(t, |(start, offset, rate)| offset + (t - start) * rate);
        let scale = map.map_or(1.0, |m| m.2);
        let moved = self.snapped(press.anchor + dt, snap) - press.anchor;
        let to = self.snapped(t, snap);
        let grid = self.snap_grid();
        let mut made: Option<Vec<Id>> = None;
        match (press.drag, press.comp) {
            (Drag::None, _) => {}
            (Drag::Range, Some(comp)) => self.range = (b - a > MIN_LEN).then_some((track, comp, a, b)),
            (Drag::Locators, _) => {
                if b - a > MIN_LEN {
                    self.loc = (a, b);
                }
            }
            (Drag::Move | Drag::Copy, None) => {
                let (tr, next) = self.proj.tr(track);
                let first = tr.items.iter().filter(|i| press.ids.contains(&i.id)).map(|i| i.start).fold(f64::MAX, f64::min);
                let d = moved.max(-first);
                if press.drag == Drag::Move {
                    tr.items.iter_mut().filter(|i| press.ids.contains(&i.id)).for_each(|i| i.move_to(i.start + d));
                } else if d.abs() > NEAR {
                    let copies = tr.copy(&press.ids, d, next);
                    self.sel = Sel { track, comp: None, ids: copies };
                }
            }
            (drag, Some(c)) => {
                let Some((comp, next)) = self.proj.comp(track, c) else { return };
                let grabbed = match press.hit {
                    Hit::Piece { id, .. } => Some(id),
                    _ => None,
                };
                match drag {
                    Drag::Move => {
                        for id in &press.ids {
                            if let Some(it) = comp.item_mut(*id) {
                                it.move_to(it.start + moved * scale);
                            }
                        }
                    }
                    Drag::Copy if moved.abs() > NEAR => made = Some(comp.copy_pieces(&press.ids, moved * scale, next)),
                    Drag::RangeCopy if moved.abs() > NEAR => {
                        let Some((_, _, a, b)) = self.range else { return };
                        made = Some(comp.copy_range(local(a), local(b), moved * scale, next));
                    }
                    Drag::Swipe { lane } if b - a > MIN_LEN => {
                        comp.activate(lane, local(a), local(b), next);
                    }
                    Drag::Cut | Drag::CutFade => {
                        let Hit::Cut { left, right, .. } = press.hit else { return };
                        if drag == Drag::CutFade {
                            comp.set_cut_fade(left, right, 2.0 * dt.abs() * scale);
                        } else if snap {
                            // Snapped as a cut, not as a pointer: it may have a crossfade around it.
                            comp.move_cut(left, right, local(((t / grid).round() * grid).max(0.0)));
                        } else {
                            comp.move_cut(left, right, local(t));
                        }
                    }
                    _ => {
                        let Some(it) = grabbed.and_then(|id| comp.item_mut(id)) else { return };
                        Self::edge_drag(it, drag, local(to), local(t), dt * scale, press.at.y - p.y);
                    }
                }
            }
            (drag, None) => {
                let Hit::Item { id, .. } = press.hit else { return };
                let tr = &mut self.proj.tracks[track];
                match drag {
                    Drag::PushL | Drag::PushR => tr.trim(id, drag == Drag::PushL, to, true),
                    _ => {
                        let Some(it) = tr.item_mut(id) else { return };
                        Self::edge_drag(it, drag, to, t, dt, press.at.y - p.y);
                    }
                }
            }
        }
        // Copies that land beyond the comp's edges stay out there: only its edge grows a comp.
        if let (Some(made), Some(c)) = (made, press.comp) {
            self.sel = Sel { track, comp: Some(c), ids: made };
        }
    }

    /// Follows a rubber band from the press to `p`: what it touches where it began (the
    /// track's items, or the pieces of the comp on its lanes) is selected, after what was
    /// selected at the press.
    fn drag_band(&mut self, press: &Press, p: Pos2) {
        let (l, track) = (&self.layout, press.track);
        let band = Rect::from_two_pos(press.at, p).intersect(l.lanes);
        let tr = &self.proj.tracks[track];
        let touched: Vec<Id> = match press.comp {
            None => {
                // A comp is grabbed by its title strip too.
                let y = (l.strip_y(track).0, l.track_y(track).1);
                let rect = |it: &Item| if it.comp.is_some() { l.rect(it.start, it.end(), y) } else { l.row_rect(track, it) };
                tr.items.iter().filter(|it| rect(it).intersects(band)).map(|it| it.id).collect()
            }
            Some(c) => {
                let Some(it) = tr.item(c) else { return };
                let lanes = it.comp.iter().flat_map(|comp| comp.lanes.iter().enumerate()).take(l.rows[track].1);
                lanes
                    .flat_map(|(k, lane)| {
                        lane.items.iter().filter(move |piece| l.piece_rect(track, it, k, piece).intersects(band))
                    })
                    .map(|piece| piece.id)
                    .collect()
            }
        };
        let mut ids = press.ids.clone();
        ids.extend(touched.into_iter().filter(|id| !press.ids.contains(id)));
        self.band = Some(band);
        self.sel = Sel { track, comp: press.comp, ids };
    }

    /// The drags that are one item's own, on a track or in a lane: `to` is the snapped
    /// time and `t` the pointer's, on the item's row; `d` how far the pointer went.
    fn edge_drag(it: &mut Item, drag: Drag, to: f64, t: f64, d: f64, up: f32) {
        match drag {
            Drag::Slip => {
                it.slip(d);
            }
            Drag::TrimL => it.trim_start(to),
            Drag::TrimR => it.trim_end(to),
            Drag::StretchL => it.stretch_start(to),
            Drag::StretchR => it.stretch_end(to),
            Drag::FadeIn => it.set_fade_in(t - it.start),
            Drag::FadeOut => it.set_fade_out(it.end() - t),
            Drag::Gain => it.set_gain(it.gain * 10f32.powf(up * 0.25 / 20.0)),
            _ => {}
        }
    }

    fn press(&mut self, p: Pos2, hit: Hit, mods: egui::Modifiers) {
        let t = self.layout.t(p.x);
        let track = match hit {
            Hit::Header { track }
            | Hit::Arm { track }
            | Hit::Disclosure { track, .. }
            | Hit::Solo { track, .. }
            | Hit::Item { track, .. }
            | Hit::Piece { track, .. }
            | Hit::Cut { track, .. }
            | Hit::Lane { track, .. }
            | Hit::Beyond { track }
            | Hit::Track { track } => {
                self.cur_track = track;
                track
            }
            Hit::Ruler | Hit::None => self.cur_track,
        };
        let mut drag = self.drag_for(hit, mods, t);
        let mut comp = match hit {
            Hit::Piece { comp, .. } | Hit::Cut { comp, .. } | Hit::Lane { comp, .. } => Some(comp),
            _ => None,
        };
        let mut anchor = t;
        // What is selected after this press, when the press is on something selectable.
        let mut pick = |app: &mut Self, within: Option<Id>, id: Id| {
            if app.sel.track != track || app.sel.comp != within {
                app.sel = Sel { track, comp: within, ids: Vec::new() };
            }
            if mods.shift {
                match app.sel.ids.iter().position(|x| *x == id) {
                    Some(n) => drop(app.sel.ids.remove(n)),
                    None => app.sel.ids.push(id),
                }
                drag = Drag::None;
            } else if !app.sel.ids.contains(&id) {
                app.sel.ids = vec![id];
            }
        };
        match (self.tool, hit) {
            (_, Hit::Arm { track }) => self.arm(track),
            (_, Hit::Disclosure { track, comp }) => self.toggle_open(track, comp),
            (_, Hit::Solo { track, comp, lane }) => {
                if let Some(c) = self.proj.tracks[track].comp_mut(comp) {
                    c.solo = if c.solo == Some(lane) { None } else { Some(lane) };
                }
            }
            (Tool::Split, Hit::Item { track, id, .. }) => {
                let at = self.snapped(t, !mods.command);
                self.edit(|p| {
                    let (tr, next) = p.tr(track);
                    tr.split(id, at, next);
                });
                drag = Drag::None;
            }
            (Tool::Split, Hit::Piece { track, comp, id, .. }) => {
                let at = self.snapped(t, !mods.command);
                self.edit(|p| {
                    let local = p.tracks[track].item(comp).map(|i| i.to_content(at));
                    let Some(((c, next), local)) = p.comp(track, comp).zip(local) else { return };
                    if mods.alt {
                        c.split_all(local, next);
                    } else {
                        c.split(id, local, next);
                    }
                });
                drag = Drag::None;
            }
            (Tool::Select, Hit::Item { track, id, .. }) => {
                pick(self, None, id);
                anchor = self.proj.tracks[track].item(id).map_or(t, |i| i.start);
            }
            (Tool::Select, Hit::Piece { track, comp, id, .. }) => {
                pick(self, Some(comp), id);
                let it = self.proj.tracks[track].item(comp);
                anchor = it.and_then(|it| Some(it.from_content(it.comp.as_ref()?.item(id)?.start))).unwrap_or(t);
            }
            (Tool::Range, _) => match (drag, self.range) {
                (Drag::RangeCopy, Some((_, c, a, _))) => {
                    comp = Some(c);
                    anchor = a;
                }
                (Drag::Range, _) => {
                    comp = match hit {
                        Hit::Item { id, .. } => Some(id),
                        _ => comp,
                    };
                    self.range = None;
                }
                _ => self.range = None,
            },
            (Tool::Select, Hit::Lane { .. } | Hit::Track { .. } | Hit::Beyond { .. }) => {
                comp = match hit {
                    Hit::Beyond { track } => self.open[track],
                    _ => comp,
                };
                // A band adds to what was selected, with shift or cmd, when that is of the same place.
                if !(mods.shift || mods.command) || self.sel.track != track || self.sel.comp != comp {
                    self.sel = Sel { track, comp, ids: Vec::new() };
                }
            }
            _ => {}
        }
        let ids = self.sel.ids.clone();
        self.press = Some(Press { at: p, t, hit, drag, before: self.proj.clone(), moved: false, track, comp, ids, anchor });
    }

    /// A take plays: over the stretch of what plays at `t` (a piece or a gap), or with
    /// `whole` over the clicked piece's own length. What a click with the Comp tool or a
    /// double-click does.
    pub fn choose(&mut self, track: usize, comp: Id, id: Id, t: f64, whole: bool) {
        self.edit(|p| {
            let Some((window, local)) = p.tracks[track].item(comp).map(|i| (i.window(), i.to_content(t))) else { return };
            let Some((c, next)) = p.comp(track, comp) else { return };
            c.choose(id, local, whole, window, next);
        });
    }

    fn release(&mut self, snap: bool, mods: egui::Modifiers) {
        self.band = None;
        let Some(press) = self.press.take() else { return };
        if !press.moved {
            match (press.drag, press.hit) {
                (Drag::Locators, _) => self.set_playhead(self.snapped(press.t, snap)),
                (Drag::Swipe { .. }, Hit::Piece { track, comp, id, .. }) => self.choose(track, comp, id, press.t, mods.alt),
                _ => {}
            }
            return;
        }
        if !matches!(press.drag, Drag::Range | Drag::Locators | Drag::None) {
            self.settle(press.before);
        }
    }

    fn double_click(&mut self, p: Pos2, mods: egui::Modifiers) {
        match self.hit(p) {
            Hit::Piece { track, comp, id, .. } if self.tool == Tool::Select => {
                self.choose(track, comp, id, self.layout.t(p.x), mods.alt)
            }
            Hit::Item { track, id, .. } | Hit::Cut { track, comp: id, .. } if self.proj.tracks[track].comp(id).is_some() => {
                self.toggle_open(track, id)
            }
            Hit::Header { track } => self.toggle_lanes(track),
            _ => {}
        }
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
            self.release(!mods.command, mods);
        }
        if double && let Some(p) = over {
            self.double_click(p, mods);
        }
        // A gesture may have added a lane.
        self.lay_out(lanes);
        let l = self.layout.clone();
        let at = over.map_or(0.0, |p| l.t(p.x));
        let hit = match &self.press {
            Some(press) => press.hit,
            None => over.map_or(Hit::None, |p| self.hit(p)),
        };
        if over.is_some() || self.press.is_some() {
            self.status = self.describe(hit, mods, at);
        }
        let drag = match &self.press {
            Some(press) => press.drag,
            None => self.drag_for(hit, mods, at),
        };
        ui.ctx().set_cursor_icon(match (hit, drag) {
            (Hit::Disclosure { .. } | Hit::Solo { .. }, _) => CursorIcon::PointingHand,
            (_, Drag::Move) => CursorIcon::Grab,
            (_, Drag::Copy | Drag::RangeCopy) => CursorIcon::Copy,
            (_, Drag::Slip) => CursorIcon::AllScroll,
            (
                _,
                Drag::TrimL
                | Drag::TrimR
                | Drag::PushL
                | Drag::PushR
                | Drag::StretchL
                | Drag::StretchR
                | Drag::Cut
                | Drag::CutFade,
            ) => CursorIcon::ResizeHorizontal,
            (_, Drag::FadeIn | Drag::FadeOut) => CursorIcon::Crosshair,
            (_, Drag::Gain) => CursorIcon::ResizeVertical,
            (_, Drag::Swipe { .. }) => CursorIcon::Cell,
            (Hit::Item { .. } | Hit::Piece { .. }, _) if self.tool == Tool::Split => CursorIcon::VerticalText,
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
            let color = if n == self.cur_track { TEXT } else { DIM };
            let x = rect.left() + 12.0;
            head_clip.text(pos2(x, top + 9.0), egui::Align2::LEFT_TOP, &tr.name, FontId::proportional(13.0), color);
            let comps = tr.items.iter().filter(|i| i.comp.is_some()).count();
            let said = match comps {
                0 => "no comp".to_string(),
                1 => "1 comp".to_string(),
                k => format!("{k} comps"),
            };
            let said = if self.armed == Some(n) {
                format!("{said}, armed")
            } else if self.armed.is_none() && !self.live && n == self.cur_track {
                format!("{said}, records here")
            } else {
                said
            };
            head_clip.text(pos2(x, top + 29.0), egui::Align2::LEFT_TOP, said, FontId::proportional(10.0), DIM);
            let arm = l.arm_rect(n);
            if self.armed == Some(n) {
                head_clip.circle_filled(arm.center(), 6.0, RED);
            } else {
                head_clip.circle_stroke(arm.center(), 5.5, Stroke::new(1.5, DIM));
            }
            // The takes of the comp in focus, with a solo button each.
            let focus = self.focus(n).and_then(|it| it.comp.as_ref());
            for k in 0..shown {
                let (y0, y1) = l.lane_y(n, k);
                lane_clip.rect_filled(Rect::from_min_max(pos2(lanes.left(), y0), pos2(lanes.right(), y1)), 0.0, LANE);
                let Some((comp, lane)) = focus.and_then(|c| c.lanes.get(k).map(|lane| (c, lane))) else { continue };
                let c = colour(&lane.name);
                head_clip.rect_filled(Rect::from_min_max(pos2(x, y0 + 8.0), pos2(x + 4.0, y1 - 8.0)), 2.0, tint(c, 1.0, BG));
                head_clip.text(
                    pos2(x + 10.0, (y0 + y1) / 2.0),
                    egui::Align2::LEFT_CENTER,
                    &lane.name,
                    FontId::proportional(11.0),
                    DIM,
                );
                let solo = comp.solo == Some(lane.id);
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
        // The range, the recording that runs, the playhead.
        if let Some((track, _, a, b)) = self.range {
            let r = l.block(track).with_min_x(l.x(a)).with_max_x(l.x(b));
            lane_clip.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0xf4, 0xb6, 0x3f, 34));
            lane_clip.rect_stroke(r, 0.0, Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
        }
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

    /// One audio item in `r`, cut off at `clip`: a plain item, a piece on its lane, or a
    /// piece as the comp plays it on the track's row. `span` is what it plays there.
    #[allow(clippy::too_many_arguments)]
    fn draw_piece(
        &self,
        d: &mut Draw,
        painter: &Painter,
        r: Rect,
        clip: Rect,
        it: &Item,
        span: &Span,
        c: [u8; 3],
        lit: bool,
        zone: Option<Zone>,
    ) {
        let lanes = self.layout.lanes;
        let seen = r.intersect(clip);
        if seen.right() < lanes.left() || seen.left() > lanes.right() || seen.width() <= 0.0 {
            return;
        }
        let ground = if lit { tint(c, 0.34, LANE) } else { tint(c, 0.07, SUB_LANE) };
        d.ground.push((clip, Shape::rect_filled(r, 3.0, ground)));
        let edge = if lit { tint(c, 0.8, LANE) } else { tint(c, 0.3, SUB_LANE) };
        d.over.push((clip, Shape::rect_stroke(r, 3.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside)));
        d.wave(&self.layout, &self.bank, span, seen, if lit { tint(c, 1.0, LANE) } else { tint(c, 0.4, SUB_LANE) });
        let mut name = it.name.clone();
        if (it.gain - 1.0).abs() > 0.005 {
            name += &format!("  {:+.1} dB", 20.0 * it.gain.log10());
        }
        if (it.rate - 1.0).abs() > 0.001 {
            name += &format!("  x{:.2}", 1.0 / it.rate);
        }
        let at = pos2(r.left().max(clip.left()) + 4.0, r.top() + 2.0);
        d.text(painter, seen.shrink(1.0), at, &name, 10.0, if lit { TEXT } else { DIM.gamma_multiply(0.75) });
        let scale = r.width() as f64 / it.len.max(MIN_LEN);
        if it.fade_in > 0.0 {
            self.fade_curve(d, seen, r.left(), r.left() + (it.fade_in * scale) as f32);
        }
        if it.fade_out > 0.0 {
            self.fade_curve(d, seen, r.right(), r.right() - (it.fade_out * scale) as f32);
        }
        if let Some(zone) = zone {
            self.zone_mark(d, r, zone);
        }
    }

    fn draw_track(&self, d: &mut Draw, painter: &Painter, track: usize, hit: Hit) {
        let l = &self.layout;
        let lanes = l.lanes;
        let tr = &self.proj.tracks[track];
        let picked =
            |within: Option<Id>, id: Id| self.sel.track == track && self.sel.comp == within && self.sel.ids.contains(&id);
        let outline = |d: &mut Draw, clip: Rect, r: Rect| {
            d.over.push((clip, Shape::rect_stroke(r, 3.0, Stroke::new(1.5, ACCENT), egui::StrokeKind::Inside)));
        };
        let select = self.tool == Tool::Select;
        let mut order: Vec<&Item> = tr.items.iter().collect();
        order.sort_by(|a, b| a.start.total_cmp(&b.start));
        // Where two items of the track overlap in part they crossfade: an X over the overlap.
        let playing: Vec<&Item> = order.iter().copied().filter(|i| i.active).collect();
        for w in playing.windows(2) {
            let (a, b) = (w[1].start, w[0].end().min(w[1].end()));
            if b > a + NEAR && w[1].start > w[0].start + NEAR {
                let r = l.rect(a, b, l.track_y(track));
                d.over.push((lanes, Shape::rect_filled(r, 0.0, Color32::from_black_alpha(90))));
                d.line(lanes, r.left_top(), r.right_bottom(), 1.0, TEXT);
                d.line(lanes, r.left_bottom(), r.right_top(), 1.0, TEXT);
            }
        }
        for it in order {
            let body = l.row_rect(track, it);
            let zone = match hit {
                Hit::Item { id, zone, .. } if id == it.id && select => Some(zone),
                _ => None,
            };
            let Some(comp) = &it.comp else {
                self.draw_piece(d, painter, body, lanes, it, &it.span(), colour(&it.name), it.active, zone);
                if picked(None, it.id) {
                    outline(d, lanes, body);
                }
                continue;
            };

            // The title strip: a comp is one item.
            let strip = l.rect(it.start, it.end(), l.strip_y(track));
            let whole = picked(None, it.id);
            d.ground.push((lanes, Shape::rect_filled(strip, 3.0, ACCENT.gamma_multiply(if whole { 0.75 } else { 0.4 }))));
            let tri = l.disclosure(track, it).shrink(2.0);
            let points = if self.open[track] == Some(it.id) {
                vec![tri.left_top() + vec2(0.0, 2.0), tri.right_top() + vec2(0.0, 2.0), tri.center_bottom()]
            } else {
                vec![tri.left_top(), tri.right_center(), tri.left_bottom()]
            };
            d.over.push((strip, Shape::convex_polygon(points, TEXT, Stroke::NONE)));
            let copies = comp.lanes.iter().filter(|x| x.name.starts_with(COPIES)).count();
            let mut title = format!("Comp, {} takes", comp.lanes.len() - copies);
            if copies > 0 {
                title += " and copies";
            }
            if let Some(lane) = comp.solo.and_then(|s| comp.lanes.iter().find(|x| x.id == s)) {
                title += &format!(", solo: {}", lane.name);
            }
            if (it.gain - 1.0).abs() > 0.005 {
                title += &format!("  {:+.1} dB", 20.0 * it.gain.log10());
            }
            if (it.rate - 1.0).abs() > 0.001 {
                title += &format!("  x{:.2}", 1.0 / it.rate);
            }
            if !it.active {
                title += "  (silent)";
            }
            d.text(painter, strip, pos2(strip.left().max(lanes.left()) + 18.0, strip.top() + 0.5), &title, 9.5, TEXT);

            // The row: what the comp plays, each piece in the colour of its take.
            d.ground.push((lanes, Shape::rect_filled(body, 3.0, Color32::from_black_alpha(90))));

            let played = it.spans();
            for piece in comp.sounding() {
                let Some(span) = played.iter().find(|s| s.item == piece.id) else { continue };
                let r = l.rect(span.out_start, span.out_end, l.track_y(track));
                self.draw_piece(d, painter, r, body, piece, span, colour(&piece.name), it.active, None);
            }
            let scale = body.width() as f64 / it.len.max(MIN_LEN);
            if it.fade_in > 0.0 {
                self.fade_curve(d, body, body.left(), body.left() + (it.fade_in * scale) as f32);
            }
            if it.fade_out > 0.0 {
                self.fade_curve(d, body, body.right(), body.right() - (it.fade_out * scale) as f32);
            }
            if let Some(zone) = zone {
                self.zone_mark(d, body, zone);
            }
            if whole {
                outline(d, lanes, body);
            }
            let open = self.open[track] == Some(it.id);
            let shown = if open { comp.lanes.len() } else { 0 };
            let foot = if shown > 0 { l.lane_y(track, shown - 1).1 } else { body.bottom() + 2.0 };
            let (w0, w1) = it.window();
            for cut in comp.cuts().iter().filter(|c| c.at > w0 && c.at < w1) {
                let x = l.x(it.from_content(cut.at)).round();
                let hot = matches!(hit, Hit::Cut { left, right, .. } if left == cut.left && right == cut.right);
                if cut.fade > 0.0 {
                    // The crossfade: both pieces sound from one line's foot to the other's.
                    let (xa, xb) = (l.x(it.from_content(cut.at - cut.fade / 2.0)), l.x(it.from_content(cut.at + cut.fade / 2.0)));
                    let r = Rect::from_min_max(pos2(xa, body.top()), pos2(xb, body.bottom()));
                    d.over.push((body, Shape::rect_filled(r, 0.0, Color32::from_black_alpha(70))));
                    d.line(body, pos2(xa, body.top()), pos2(xb, body.bottom()), 1.0, TEXT);
                    d.line(body, pos2(xa, body.bottom()), pos2(xb, body.top()), 1.0, TEXT);
                }
                let (width, color) = if hot { (2.0, ACCENT) } else { (1.0, TEXT) };
                d.line(lanes, pos2(x, body.top() - 2.0), pos2(x, body.bottom() + 2.0), width, color);
                d.line(
                    lanes,
                    pos2(x, body.bottom() + 2.0),
                    pos2(x, foot),
                    1.0,
                    Color32::from_white_alpha(if hot { 90 } else { 28 }),
                );
            }
            if !open {
                continue;
            }

            // The takes: everything there is inside the comp's edges, lit where it plays.
            // Beyond the edges each take's recording carries on, dimmed: the pieces that lie
            // out there, and what the recording holds before its first and after its last.
            for (k, lane) in comp.lanes.iter().enumerate() {
                let clip = l.rect(it.start, it.end(), l.lane_y(track, k));
                d.ground.push((lanes, Shape::rect_filled(clip, 0.0, SUB_LANE)));
                let sides = [
                    clip.with_min_x(lanes.left()).with_max_x(clip.left()),
                    clip.with_min_x(clip.right()).with_max_x(lanes.right()),
                ];
                for ghost in lane.items.iter().chain(&lane.ghosts()) {
                    let r = l.piece_rect(track, it, k, ghost);
                    for side in sides {
                        let seen = r.intersect(side);
                        if seen.width() > 0.5 {
                            let c = colour(&ghost.name);
                            d.ground.push((side, Shape::rect_filled(r.shrink2(vec2(0.0, 5.0)), 2.0, tint(c, 0.06, BG))));
                            d.wave(l, &self.bank, &it.map(ghost.span()), seen, tint(c, 0.3, BG));
                        }
                    }
                }
                let solo = comp.solo == Some(lane.id);
                for piece in &lane.items {
                    let r = l.piece_rect(track, it, k, piece);
                    let zone = match hit {
                        Hit::Piece { id, zone, .. } if id == piece.id && select => Some(zone),
                        _ => None,
                    };
                    let lit = if comp.solo.is_some() { solo } else { piece.active };
                    self.draw_piece(d, painter, r, clip, piece, &it.map(piece.span()), colour(&piece.name), lit, zone);
                    if picked(Some(it.id), piece.id) {
                        outline(d, clip, r);
                    }
                }
            }
            for x in [body.left(), body.right()] {
                d.line(lanes, pos2(x, body.bottom()), pos2(x, foot), 1.0, ACCENT.gamma_multiply(0.5));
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
                let keys = "Space play   R record   A arm   P punch   C click   [ ] bar   shift-[ ] locators   L takes   G glue   S split   M play/silence   K clean up   F flatten   Del   cmd-A   cmd-Z";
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
