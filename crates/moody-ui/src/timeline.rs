//! The timeline: camera, pointer gestures and drawing. The feel (pan, zoom, paging,
//! smart zones) is the one tuned in the M0 spike; what is new is that it shows the real
//! project and that every gesture ends up as an action.

use crate::app::{App, DEFAULT_INPUT, DRAW, ERASE, GLUE, LiveWave, MAX_TRACK_H, MIN_TRACK_H, MUTE, RANGE, Rename, SELECT, SPLIT};
use crate::field::TextField;
use crate::meter::{self, MeterReading};
use crate::takes::{Canvas, Row};
use crate::theme::tint;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Mesh, Pos2, Rect, Shape, Stroke, pos2};
use moody_dsp::db_to_gain;
use moody_model::{
    ChannelFormat, ClickPattern, Comp, CompId, Content, Crossfade, Envelope, Fade, FadeShape, Input, Item, ItemId, LaneId,
    Parent, TempoMap, TrackId, TrackSlot,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) const HEADER_W: f32 = 200.0;
/// How far up from the foot of a track's header its grip for the height reaches.
const GRIP: f32 = 4.0;
pub(crate) const RULER_H: f32 = 28.0;
/// The timeline never ends before this, so there is room to record into.
const MIN_EXTENT: f64 = 30.0;

/// How long the first notch of a wheel burst waits for a possible middle press, and how
/// long after a middle release wheel notches are ignored. Seconds.
const WHEEL_GUARD: f64 = 0.06;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Zone {
    Body,
    TrimL,
    TrimR,
    FadeIn,
    FadeOut,
    Gain,
}

/// Items lower than this have no fade handles: they would be all corner. Trim and gain stay.
const FADES_MIN_H: f32 = 24.0;

/// How much the fade and gain handles shrink on an item of height `h`: not at all from
/// 40 points up, which is what a track's own row has, and to 0.6 on a low take row.
fn zone_scale(h: f32) -> f32 {
    (h / 40.0).clamp(0.6, 1.0)
}

/// Which smart zone of an item a point is in; `x`, `y` are from the item's top-left, `w`
/// is its width and `h` its height. Zones give way when the item is too small: gain first
/// when narrow, fades when low. One test for the rows of tracks and of takes alike.
pub(crate) fn zone_at(x: f32, y: f32, w: f32, h: f32) -> Zone {
    if w < 24.0 {
        return Zone::Body;
    }
    let s = zone_scale(h);
    let fades = h >= FADES_MIN_H;
    if fades && y < 12.0 * s && x < 14.0 * s {
        Zone::FadeIn
    } else if fades && y < 12.0 * s && x > w - 14.0 * s {
        Zone::FadeOut
    } else if x < 6.0 {
        Zone::TrimL
    } else if x > w - 6.0 {
        Zone::TrimR
    } else if w > 60.0 && y < 9.0 * s && (x - w * 0.5).abs() < w * 0.2 {
        Zone::Gain
    } else {
        Zone::Body
    }
}

/// How far from a fade's handle a press still takes hold of it, points.
const HANDLE_R: f32 = 6.0;

/// `zone_at`, with the handles of the fades an item has: `fade_in` and `fade_out` are their
/// lengths in points. A handle sits at the top, where its fade ends, and takes hold of
/// the fade before the trim and gain zones do; the corner still does when a fade has no
/// length, or the handle is somewhere else.
pub(crate) fn zone_with_fades(x: f32, y: f32, w: f32, h: f32, fade_in: f32, fade_out: f32) -> Zone {
    if w >= 24.0 && h >= FADES_MIN_H && y < 12.0 * zone_scale(h) {
        if fade_in > 0.0 && (x - fade_in).abs() <= HANDLE_R {
            return Zone::FadeIn;
        }
        if fade_out > 0.0 && (x - (w - fade_out)).abs() <= HANDLE_R {
            return Zone::FadeOut;
        }
    }
    zone_at(x, y, w, h)
}

/// Where a zone is on an item drawn in `r`, as `zone_at` finds it: what lights up under
/// the pointer.
pub(crate) fn zone_rect(zone: Zone, r: Rect) -> Option<Rect> {
    let (x0, x1, y0, y1, w) = (r.left(), r.right(), r.top(), r.bottom(), r.width());
    let s = zone_scale(r.height());
    match zone {
        Zone::Body => None,
        Zone::TrimL => Some(Rect::from_min_max(pos2(x0, y0), pos2(x0 + 6.0, y1))),
        Zone::TrimR => Some(Rect::from_min_max(pos2(x1 - 6.0, y0), pos2(x1, y1))),
        Zone::FadeIn => Some(Rect::from_min_max(pos2(x0, y0), pos2(x0 + 14.0 * s, y0 + 12.0 * s))),
        Zone::FadeOut => Some(Rect::from_min_max(pos2(x1 - 14.0 * s, y0), pos2(x1, y0 + 12.0 * s))),
        Zone::Gain => Some(Rect::from_min_max(pos2(x0 + w * 0.3, y0), pos2(x0 + w * 0.7, y0 + 9.0 * s))),
    }
}

/// Where on a crossfade a press landed: an edge trims one item, the body slides both.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum XZone {
    /// The start of the later item.
    EdgeL,
    /// The end of the earlier item.
    EdgeR,
    Body,
}

/// What a fade belongs to: an item, or a comp in the top row of a track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FadeTarget {
    Item(ItemId),
    Comp(CompId),
}

/// What letting go of a press that never became a drag does to the selection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Release {
    /// Selects what was pressed, and nothing else: a click among several selected things.
    Only,
    /// Leaves the selection as the press made it: `⌘` added the thing, a drag may follow.
    Keep,
    /// Takes the thing out of the selection: `⌘` on one that was in it. It is decided on
    /// release because `⌘` also suspends snap in a drag, which this press may become.
    Remove,
}

pub(crate) enum Press {
    None,
    /// A press on a crossfade with the Select tool: `x` is the crossfade as it was.
    Crossfade {
        x: Crossfade,
        zone: XZone,
        at: Pos2,
        moved: bool,
    },
    /// A press on an item with the Select tool. `orig` is the item as it was.
    Item {
        id: ItemId,
        zone: Zone,
        at: Pos2,
        orig: Box<Item>,
        moved: bool,
        /// ⌥ was held at the press: the drag places a copy and leaves the item.
        copy: bool,
        /// A fade handle has been pulled up or down far enough to bend the fade.
        bent: bool,
        release: Release,
    },
    /// A press on a comp, in the top row of a track with takes, with the Select tool.
    /// `orig` is the comp as it was, as an item (`comp_item`).
    Comp {
        comp: CompId,
        zone: Zone,
        at: Pos2,
        orig: Box<Item>,
        /// The tracks' rows at the press, which a move to another track leaves as they were
        /// for measuring the pointer: its takes leave their lanes and arrive in others.
        rows: Vec<Row>,
        moved: bool,
        /// As for `Item`.
        bent: bool,
        release: Release,
    },
    /// A press on empty lane space: a click places the playhead; a drag with the Select
    /// tool is a rubber band that selects what it touches. `base` is what was selected
    /// at the press, which `⇧` and `⌘` add to.
    Empty {
        at: Pos2,
        moved: bool,
        base: (BTreeSet<ItemId>, BTreeSet<CompId>),
    },
    /// A press on a track header: a drag from it moves the track, `drop` being where it
    /// would land if let go now. `name` is whether the press was on the track's name, where
    /// two clicks edit it.
    Header {
        track: TrackId,
        at: Pos2,
        moved: bool,
        drop: Option<HeaderDrop>,
        name: bool,
    },
    /// A drag of the lower edge of a header: the height of `tracks` follows the pointer.
    /// `at` is where the press was and `base` how high the pressed track was then;
    /// `before` is every track's factor then, which Escape puts back.
    Grip {
        at: f32,
        base: f32,
        tracks: Vec<TrackId>,
        before: BTreeMap<TrackId, f32>,
    },
    /// A drag of the lower edge of the Tempo lane's header: `at` is where the press was
    /// and `base` how tall the lane was then, which Escape puts back.
    TempoGrip {
        at: f32,
        base: f32,
    },
    /// Drawing the time range, or dragging one of its edges: `anchor` is the end that stays.
    Range {
        anchor: f64,
        at: Pos2,
        moved: bool,
        /// The range as it was, which Escape puts back.
        before: Option<(f64, f64)>,
        /// Whether a click without a drag clears the range: only with the Range tool, and
        /// not when it grabbed an edge.
        click_clears: bool,
        /// Whether a click without a drag turns the range off or on again: one on its
        /// band in the ruler.
        click_toggles: bool,
    },
    /// A drag on the body of an item in a lane row: it goes to the lane row under the
    /// pointer, of its track or another, and in time once the pointer has gone far enough
    /// sideways (`free`), so that a change of lane keeps a take in time. `orig` is the item as
    /// it was. `rows` is the tracks' rows at the press: a preview adds a lane on the empty
    /// row and takes away one left empty, neither of which may move the rows the pointer is
    /// measured against.
    TakeMove {
        id: ItemId,
        track: TrackId,
        rows: Vec<Row>,
        at: Pos2,
        orig: Box<Item>,
        moved: bool,
        free: bool,
        /// ⌥ was held at the press: the drag places a copy and leaves the take.
        copy: bool,
        release: Release,
    },
    /// A swipe along a take's row with the Select tool, from the time `from`.
    Swipe {
        lane: LaneId,
        from: f64,
        at: Pos2,
        moved: bool,
    },
    /// Dragging the comp boundary that was at `at` on `track`.
    Boundary {
        track: TrackId,
        at: f64,
        grab: Pos2,
        moved: bool,
    },
}

/// Where a dragged track header would land.
pub(crate) struct HeaderDrop {
    /// The folder it goes into; none is the top level.
    parent: Option<TrackId>,
    /// Its place among the tracks of the folder that stay.
    index: usize,
    shown: DropShown,
}

enum DropShown {
    /// Into the folder: its header is lit.
    Onto(TrackId),
    /// Between rows: a line at the top or bottom edge of `row`, indented to `depth`.
    Line { row: usize, below: bool, depth: usize },
}

struct Hit {
    item: ItemId,
    zone: Zone,
}

/// A comp under the pointer, and the zone of it the pointer is in.
pub(crate) struct CompHit {
    pub(crate) comp: Comp,
    zone: Zone,
}

/// A comp as an item, for the gestures and handles items have: its span, level and
/// fades. It plays nothing itself.
fn comp_item(comp: &Comp) -> Item {
    let mut item = Item::click(ClickPattern::default(), comp.start, comp.len());
    (item.gain_db, item.fade_in, item.fade_out) = (comp.gain_db, comp.fade_in, comp.fade_out);
    item
}

/// The clicks to draw when there is room for `room` of them: all if they fit, else the
/// beats, else the accents and bar starts, else the starts of every 2nd, 4th, 8th... bar,
/// so that something readable always shows. Whether what is left is all bar starts, which
/// are then drawn tall.
fn thin_clicks(mut ticks: Vec<moody_model::Click>, room: usize) -> (Vec<moody_model::Click>, bool) {
    if ticks.len() <= room {
        return (ticks, false);
    }
    ticks.retain(|t| t.beat);
    if ticks.len() <= room {
        return (ticks, false);
    }
    ticks.retain(|t| t.accent || t.downbeat);
    if ticks.len() <= room {
        return (ticks, false);
    }
    ticks.retain(|t| t.downbeat);
    let mut every = 2;
    while ticks.iter().filter(|t| t.bar % every == 0).count() > room.max(1) && every < 1 << 24 {
        every *= 2;
    }
    ticks.retain(|t| t.bar % every == 0);
    (ticks, true)
}

/// Points of vertical drag per unit of bend.
const BEND_POINTS: f32 = 80.0;
/// How far a fade handle must be pulled up or down before that bends the fade, so that
/// a drag that means to set the length does not bend it by accident.
const BEND_AFTER: f32 = 6.0;

/// The bend a fade handle dragged `dy` points down (up is negative) stands for, from the
/// `orig` bend it started with; `None` while the drag has not yet gone far enough up or
/// down. Once it has, it stays on, even if the pointer comes back.
fn fade_bend(bent: &mut bool, dy: f32, orig: f64) -> Option<f64> {
    *bent |= dy.abs() > BEND_AFTER;
    // Counted from where the threshold was passed, so the curve does not jump there.
    let past = dy.signum() * (dy.abs() - BEND_AFTER).max(0.0);
    bent.then(|| (orig + (-past / BEND_POINTS) as f64).clamp(-1.0, 1.0))
}

/// The arguments of a fade action: its length and, once there is one, the bend.
fn fade_args(comp: Option<&str>, seconds: f64, bend: Option<f64>) -> Value {
    let mut args = json!({ "seconds": seconds });
    if let Some(comp) = comp {
        args["comp"] = json!(comp);
    }
    if let Some(bend) = bend {
        args["bend"] = json!(bend);
    }
    args
}

fn curve(fade: &Fade, x: f64) -> f32 {
    fade.gain(x) as f32
}

/// What the meter at the right edge of a header takes: two bars of 3 points, a point
/// between, and some air before the buttons and the edge.
const METER_ROOM: f32 = 5.0;

/// The meter strip of a header whose row spans `y0..y1` and ends at `right`: clear of the
/// grip at the lower edge, with the clip mark in its top three points.
fn meter_strip(right: f32, y0: f32, y1: f32) -> Rect {
    Rect::from_min_max(pos2(right - 10.0, y0 + 4.0), pos2(right - 3.0, y1 - GRIP - 3.0))
}

/// Where the parts of a track's header are. Line 1 holds the fold triangle, the name, the
/// mute, solo and record-arm buttons and, at the right edge over the whole row, the meter.
/// In a row of `TWO_LINES` or more a second line under the name holds the input, the freeze
/// button and the channel format, laid left to right, and the takes control under the
/// buttons; what does not fit before the meter is left out. A click track records nothing,
/// so it has no record-arm button and no input; the rest stay where they are on any track. Drawing, pressing and the tests
/// all go by this, so they cannot drift apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderLayout {
    pub track: TrackId,
    /// The header of the track's own row, take rows left out.
    pub rect: Rect,
    /// Whether the row is tall enough for line 2.
    pub two_lines: bool,
    /// Where a folder's triangle is, and is clicked.
    pub triangle: Rect,
    /// Where the name is drawn, edited, and clicked to edit.
    pub name: Rect,
    /// Mute and solo, when the row is tall enough for buttons.
    pub buttons: Option<[Rect; 2]>,
    /// Record-arm, right of solo, on a track that can record.
    pub arm: Option<Rect>,
    pub meter: Rect,
    /// Line 2: the input the track records from, which opens the menu of inputs.
    pub input: Option<Rect>,
    pub freeze: Option<Rect>,
    /// The channel format as a word; a click switches it.
    pub format: Option<Rect>,
    /// The control that shows and hides a track's take lanes, when it has takes.
    pub takes: Option<Rect>,
}

/// The height from which a track's header has its second line: two lines of 16 points, 4
/// apart, 3 clear of the top and of the grip at the lower edge.
pub(crate) const TWO_LINES: f32 = 46.0;
const BUTTON: egui::Vec2 = egui::vec2(18.0, 16.0);
const INPUT_W: f32 = 44.0;
/// Room for "stereo", in the 10-point type it is drawn in.
const FORMAT_W: f32 = 30.0;
const TAKES_W: f32 = 30.0;

/// The layout of the header of a row spanning `y0..y0 + h` whose header ends at `right`,
/// at `depth` in the tree. `takes` says whether the track has takes, `records` whether it
/// can record (it is not a click track).
fn header_layout(track: TrackId, right: f32, y0: f32, h: f32, depth: usize, takes: bool, records: bool) -> HeaderLayout {
    let left = right + 1.0 - HEADER_W;
    let y1 = y0 + h - 1.0;
    let two_lines = h >= TWO_LINES;
    // The two lines sit together in the middle of the row above the grip.
    let middle = y0 + (h - GRIP) * 0.5;
    let cy = if two_lines { middle - 10.0 } else { (y0 + y1) * 0.5 };
    let indent = left + 8.0 + depth as f32 * 12.0;
    let triangle = Rect::from_center_size(pos2(indent + 11.0, cy), egui::vec2(14.0, 20.0));
    let at = |x: f32, cy: f32| Rect::from_center_size(pos2(right - METER_ROOM - 18.0 - x, cy), BUTTON);
    let buttons = (h >= 20.0).then(|| [at(44.0, cy), at(22.0, cy)]);
    let arm = buttons.filter(|_| records).map(|_| at(0.0, cy));
    let name_left = indent + 18.0;
    let name_right = buttons.map_or(right - 7.0, |b| b[0].left() - 4.0);
    let (top, bottom) = if two_lines { (cy - 11.0, cy + 11.0) } else { (y0, y1) };
    let name = Rect::from_min_max(pos2(name_left, top), pos2(name_right.max(name_left), bottom));
    let meter = meter_strip(right, y0, y1);
    let mut layout = HeaderLayout {
        track,
        rect: Rect::from_min_max(pos2(left, y0), pos2(right, y1)),
        two_lines,
        triangle,
        name,
        buttons,
        arm,
        meter,
        input: None,
        freeze: None,
        format: None,
        takes: None,
    };
    if !two_lines {
        return layout;
    }
    let cy = middle + 10.0;
    let mut end = meter.left() - 4.0;
    // The takes control is under the buttons, and the rest makes way for it.
    if takes {
        let r = Rect::from_min_max(pos2(right - METER_ROOM - 9.0 - TAKES_W, cy - 6.0), pos2(right - METER_ROOM - 9.0, cy + 6.0));
        layout.takes = Some(r);
        end = r.left() - 4.0;
    }
    // Left to right under the name; more controls go in this list.
    let mut x = name_left;
    let mut place = |w: f32| {
        let r = Rect::from_min_max(pos2(x, cy - BUTTON.y * 0.5), pos2(x + w, cy + BUTTON.y * 0.5));
        x = r.right() + 4.0;
        (r.right() <= end).then_some(r)
    };
    // A click track keeps the input's room empty, so that F and the format line up.
    layout.input = place(INPUT_W).filter(|_| records);
    layout.freeze = place(BUTTON.x);
    layout.format = place(FORMAT_W);
    layout
}

fn input_name(input: Input) -> String {
    match input.count {
        1 => format!("in {}", input.first),
        n => format!("in {}–{}", input.first, input.first + n - 1),
    }
}

/// A meter in `strip`: a faint scale, the bar of each channel from the foot up (hot from
/// -6 dB), the peak-hold line, and the clip mark in the top three points.
pub(crate) fn draw_meter(painter: &egui::Painter, strip: Rect, reading: &MeterReading, theme: &crate::theme::Theme) {
    draw_meter_on(painter, strip, reading, theme, &|db| ((db - meter::FLOOR) / -meter::FLOOR).clamp(0.0, 1.0));
}

/// As `draw_meter`, with `part` saying how far up its scale a level is, from 0 to 1: the
/// mixer draws its meters on the scale of the fader beside them.
pub(crate) fn draw_meter_on(
    painter: &egui::Painter,
    strip: Rect,
    reading: &MeterReading,
    theme: &crate::theme::Theme,
    part: &dyn Fn(f32) -> f32,
) {
    let scale = Rect::from_min_max(pos2(strip.left(), strip.top() + 4.0), strip.max);
    let height = |db: f32| scale.height() * part(db);
    let at = |db: f32| scale.bottom() - height(db);
    let bars: &[f32] = if reading.channels == 1 { &[2.0] } else { &[0.0, 4.0] };
    for (n, dx) in bars.iter().enumerate() {
        let (left, width) = (strip.left() + dx, 3.0);
        let column = |top: f32, bottom: f32| Rect::from_min_max(pos2(left, top), pos2(left + width, bottom));
        painter.rect_filled(column(scale.top(), scale.bottom()), 0.0, theme.meter_back);
        let (db, hold) = (reading.db[n], reading.hold[n]);
        if db > meter::FLOOR {
            painter.rect_filled(column(at(db.min(meter::HOT)), scale.bottom()), 0.0, theme.meter);
            if db > meter::HOT {
                painter.rect_filled(column(at(db), at(meter::HOT)), 0.0, theme.meter_hot);
            }
        }
        if hold > meter::FLOOR {
            let y = at(hold).clamp(scale.top(), scale.bottom() - 1.0);
            let colour = if hold >= meter::HOT { theme.meter_hot } else { theme.meter };
            painter.rect_filled(column(y, y + 1.0), 0.0, colour);
        }
    }
    let mark = Rect::from_min_max(strip.min, pos2(strip.right(), strip.top() + 3.0));
    painter.rect_filled(mark, 0.0, if reading.clip { theme.clip } else { theme.meter_back });
}

impl App {
    pub(crate) fn tempo(&self) -> TempoMap {
        self.session.project().composition(self.session.view().composition).map(|c| c.props.tempo.clone()).unwrap_or_default()
    }

    /// The tracks shown, in display order, with their depth in the tree: a folded folder
    /// hides what is inside it.
    pub(crate) fn rows(&self) -> Vec<(TrackId, usize)> {
        let composition = self.session.project().composition(self.session.view().composition);
        let view = self.session.view();
        composition.map(|c| view.visible_tracks(c).into_iter().map(|(t, depth)| (t.id, depth)).collect()).unwrap_or_default()
    }

    /// Where the row of the track list at `row` is on screen: its top and bottom.
    fn row_span(&self, lanes: Rect, row: usize) -> (f32, f32) {
        let top = lanes.top() + self.row_top(row) - self.scroll_y;
        (top, top + self.track_rows().get(row).map_or(self.track_h, |r| r.total()))
    }

    /// The row at screen height `y`; one past the last row when below them.
    fn row_at_y(&self, lanes: Rect, y: f32) -> usize {
        let (y, rows) = ((y - lanes.top() + self.scroll_y).max(0.0), self.track_rows());
        rows.iter().position(|r| y < r.top + r.total()).unwrap_or(rows.len())
    }

    /// The track whose header's lower edge is under `p`: the grip that sets its height.
    pub(crate) fn grip_at(&self, lanes: Rect, p: Pos2) -> Option<TrackId> {
        if p.x >= lanes.left() || p.x < lanes.left() - HEADER_W || p.y < lanes.top() {
            return None;
        }
        let y = p.y - lanes.top() + self.scroll_y;
        let spot = self.spot(y).filter(|spot| spot.lane.is_none())?;
        let row = &self.track_rows()[spot.row];
        (y >= row.top + row.h - GRIP).then_some(row.track)
    }

    /// The tracks a height set on `track` is given to: all the selected ones when it is
    /// one of them, else only it.
    fn height_targets(&self, track: TrackId) -> Vec<TrackId> {
        let selected = &self.session.view().selection.tracks;
        match selected.contains(&track) {
            true => self.track_rows().into_iter().map(|r| r.track).filter(|id| selected.contains(id)).collect(),
            false => vec![track],
        }
    }

    /// A press on a header's lower edge: a second one soon after puts the height of the
    /// track, or of all the selected, back to the default; else it begins a drag.
    fn press_grip(&mut self, track: TrackId, p: Pos2, now: f64) {
        let tracks = self.height_targets(track);
        match self.grip_click.take() {
            Some((last, at)) if last == track && now - at < 0.5 => {
                for id in &tracks {
                    self.track_scale.remove(id);
                }
            }
            _ => {
                self.grip_click = Some((track, now));
                let (at, base, before) = (p.y, self.height_of(track), self.track_scale.clone());
                self.press = Press::Grip { at, base, tracks, before };
            }
        }
    }

    /// Follows a drag of the lower edge: all its tracks get the height the pointer is at.
    fn drag_grip(&mut self, p: Pos2) {
        let Press::Grip { at, base, tracks, .. } = &self.press else { return };
        let h = (base + p.y - at).clamp(MIN_TRACK_H, MAX_TRACK_H);
        let tracks = tracks.clone();
        // Near the default it lands on it, and the tracks have no height of their own.
        let default = (h - self.track_h).abs() < 2.0;
        for id in tracks {
            match default {
                true => self.track_scale.remove(&id),
                false => self.track_scale.insert(id, h / self.track_h),
            };
        }
    }

    /// The folder whose triangle is under `p`, if any.
    fn disclosure_at(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)]) -> Option<TrackId> {
        if p.x >= lanes.left() || p.y < lanes.top() {
            return None;
        }
        let row = self.row_at_y(lanes, p.y);
        let &(id, _) = rows.get(row)?;
        let folder = !self.session.project().track(id)?.children.is_empty();
        (folder && self.header_at(lanes, row)?.triangle.contains(p)).then_some(id)
    }

    /// The tracks a drag of the header of `track` moves: all the selected ones when it is
    /// one of them, each with the tracks inside it, and only it otherwise. In display order.
    fn dragged_tracks(&self, track: TrackId) -> Vec<TrackId> {
        let project = self.session.project();
        let Some(composition) = project.composition(self.session.view().composition) else { return vec![track] };
        let selected = &self.session.view().selection.tracks;
        if !selected.contains(&track) {
            return vec![track];
        }
        let inside_selected = |id: TrackId| {
            let mut up = project.slot_of(id).and_then(|s| if let Parent::Track(p) = s.parent { Some(p) } else { None });
            while let Some(parent) = up {
                if selected.contains(&parent) {
                    return true;
                }
                up = project.slot_of(parent).and_then(|s| if let Parent::Track(p) = s.parent { Some(p) } else { None });
            }
            false
        };
        let found = composition.tracks_flat().into_iter().map(|(t, _)| t.id);
        found.filter(|id| selected.contains(id) && !inside_selected(*id)).collect()
    }

    /// Where letting go of the headers of `dragged` at `p` would put them: into the track
    /// under the middle of `p`, or between rows near their edges. None where they would
    /// not move, or would put a track inside itself.
    fn header_drop(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)], dragged: &[TrackId]) -> Option<HeaderDrop> {
        let project = self.session.project();
        let composition = project.composition(self.session.view().composition)?;
        let within = |id: TrackId| {
            let mut at = Some(id);
            while let Some(id) = at {
                if dragged.contains(&id) {
                    return true;
                }
                at = match project.slot_of(id) {
                    Some(TrackSlot { parent: Parent::Track(up), .. }) => Some(up),
                    _ => None,
                };
            }
            false
        };
        let siblings = |parent: Parent| match parent {
            Parent::Composition(_) => composition.tracks.as_slice(),
            Parent::Track(id) => project.track(id).map_or(&[][..], |t| t.children.as_slice()),
        };
        // The tracks go in at `at` among the siblings of `parent`, counted with them in.
        let place = |parent: Parent, at: usize, shown: DropShown| {
            let list = siblings(parent);
            let index = at - list[..at.min(list.len())].iter().filter(|t| dragged.contains(&t.id)).count();
            // Where they are already, one after the other, is not a move.
            let slots: Option<Vec<TrackSlot>> = dragged.iter().map(|id| project.slot_of(*id)).collect();
            let in_place =
                slots.is_some_and(|slots| slots.iter().enumerate().all(|(n, s)| s.parent == parent && s.index == index + n));
            if in_place {
                return None;
            }
            let parent = match parent {
                Parent::Composition(_) => None,
                Parent::Track(id) => Some(id),
            };
            Some(HeaderDrop { parent, index, shown })
        };
        let root = Parent::Composition(composition.id);
        let row = self.row_at_y(lanes, p.y);
        let Some(&(target, depth)) = rows.get(row) else {
            let last = rows.len().checked_sub(1)?;
            return place(root, composition.tracks.len(), DropShown::Line { row: last, below: true, depth: 0 });
        };
        if within(target) {
            return None;
        }
        let (y0, y1) = self.row_span(lanes, row);
        let part = (p.y - y0) / (y1 - y0);
        let slot = project.slot_of(target)?;
        if (0.25..=0.75).contains(&part) {
            return place(Parent::Track(target), siblings(Parent::Track(target)).len(), DropShown::Onto(target));
        }
        if part < 0.25 {
            return place(slot.parent, slot.index, DropShown::Line { row, below: false, depth });
        }
        // Under an open folder is where its first child would go.
        let open = !self.session.view().folded.contains(&target) && !siblings(Parent::Track(target)).is_empty();
        match open {
            true => place(Parent::Track(target), 0, DropShown::Line { row, below: true, depth: depth + 1 }),
            false => place(slot.parent, slot.index + 1, DropShown::Line { row, below: true, depth }),
        }
    }

    /// Follows a header drag: once it has moved, the drop is worked out afresh.
    fn drag_header(&mut self, p: Pos2, lanes: Rect, rows: &[(TrackId, usize)]) {
        let Press::Header { track, at, moved, .. } = &self.press else { return };
        if !*moved && (p - *at).length() < 4.0 {
            return;
        }
        let track = *track;
        let found = self.header_drop(lanes, p, rows, &self.dragged_tracks(track));
        if let Press::Header { moved, drop, .. } = &mut self.press {
            (*moved, *drop) = (true, found);
        }
    }

    /// The line or the lit header of the drop being aimed at.
    fn draw_header_drop(&self, painter: &egui::Painter, lanes: Rect) {
        let Press::Header { drop: Some(drop), .. } = &self.press else { return };
        let left = lanes.left() - HEADER_W;
        let painter = painter.with_clip_rect(Rect::from_min_max(pos2(left, lanes.top()), pos2(lanes.left(), lanes.bottom())));
        match drop.shown {
            DropShown::Onto(id) => {
                let Some(row) = self.rows().iter().position(|r| r.0 == id) else { return };
                let (y0, y1) = self.row_span(lanes, row);
                let r = Rect::from_min_max(pos2(left, y0), pos2(lanes.left() - 1.0, y1 - 1.0));
                painter.rect_filled(r, 0.0, self.theme.accent.gamma_multiply(0.25));
                painter.rect_stroke(r, 0.0, Stroke::new(2.0, self.theme.accent), egui::StrokeKind::Inside);
            }
            DropShown::Line { row, below, depth } => {
                let (y0, y1) = self.row_span(lanes, row);
                let y = if below { y1 - 1.0 } else { y0 };
                let from = left + 8.0 + depth as f32 * 12.0;
                painter.line_segment([pos2(from, y), pos2(lanes.left() - 1.0, y)], Stroke::new(2.0, self.theme.accent));
            }
        }
    }

    /// Zoom time around a fixed screen x so the content under it does not move.
    pub(crate) fn zoom_time(&mut self, factor: f64, anchor_px: f32) {
        let t = self.scroll_t + anchor_px as f64 / self.pps;
        self.pps = (self.pps * factor).clamp(self.min_pps, 20_000.0);
        self.scroll_t = (t - anchor_px as f64 / self.pps).max(0.0);
    }

    /// Screen y (within the lanes) of the centre of the selected track, or of the track of
    /// the selected item.
    pub(crate) fn selection_y(&self) -> Option<f32> {
        let selection = &self.session.view().selection;
        let track = selection.tracks.first().copied().or_else(|| {
            let item = selection.items.first()?;
            Some(self.session.project().item(*item)?.track.id)
        })?;
        let row = self.track_rows().into_iter().find(|r| r.track == track)?;
        Some(row.top + 0.5 * row.h - self.scroll_y)
    }

    /// Track-height zoom keeps the selection in place when it is on screen.
    fn track_zoom_anchor(&self, fallback: f32) -> f32 {
        self.selection_y().filter(|y| *y >= 0.0 && *y <= self.view_h).unwrap_or(fallback)
    }

    pub(crate) fn zoom_tracks(&mut self, factor: f32, anchor_px: f32) {
        let y = (self.scroll_y + anchor_px) / self.track_h;
        self.track_h = (self.track_h * factor).clamp(16.0, 260.0);
        self.scroll_y = (y * self.track_h - anchor_px).max(0.0);
    }

    /// One scroll step, already in points. Returns false when it was swallowed.
    fn apply_wheel(&mut self, d: egui::Vec2, modifiers: egui::Modifiers, ax: f32, ay: f32) -> bool {
        if modifiers.command {
            self.cmd_gesture = true;
            // Scroll up / away = zoom out.
            let f = (-(d.x + d.y) / 200.0).exp();
            if modifiers.alt {
                self.zoom_tracks(f, self.track_zoom_anchor(ay));
            } else {
                self.zoom_time(f as f64, ax);
            }
        } else if self.cmd_gesture {
            // Tail of a zoom gesture after ⌘ was released: swallow it.
            return false;
        } else if modifiers.alt && modifiers.shift {
            self.wave_zoom = (self.wave_zoom * (1.0 + (d.x + d.y) * 0.004)).clamp(0.25, 8.0);
        } else {
            // A plain mouse wheel has no x axis: ⇧ turns it sideways.
            let d = if modifiers.shift && d.x == 0.0 { egui::vec2(d.y, 0.0) } else { d };
            self.scroll_t -= d.x as f64 / self.pps;
            self.scroll_y -= d.y;
        }
        true
    }

    /// Snap grid follows zoom: the finest power-of-two division of the beat (down to a
    /// sixteenth of it) whose lines are still at least 12 points apart, at the tempo where
    /// the view starts. In quarter-note beats.
    pub(crate) fn snap_grid(&self) -> f64 {
        let tempo = self.tempo();
        let at = tempo.beat_at(self.scroll_t.max(0.0));
        let beat_secs = 60.0 / tempo.bpm_at(at);
        let mut grid = 4.0 / tempo.signature_at_bar(tempo.bar_at(at).0).beat_unit as f64 / 16.0;
        while grid * beat_secs * self.pps < 12.0 {
            grid *= 2.0;
        }
        grid
    }

    /// `t` on the snap grid, or as it is with snap suspended. The grid starts again at
    /// every bar line; coarser than a bar, it is whole groups of bars.
    pub(crate) fn place(&self, t: f64, snap: bool) -> f64 {
        if !snap {
            return t.max(0.0);
        }
        let (tempo, grid) = (self.tempo(), self.snap_grid());
        let (bar, within) = tempo.bar_at(tempo.beat_at(t));
        let len = tempo.signature_at_bar(bar).bar_beats();
        let beat = if grid < len {
            tempo.beat_of_bar(bar) + ((within / grid).round() * grid).min(len)
        } else {
            let bars = (grid / len).round();
            tempo.beat_of_bar((((bar as f64 + within / len) / bars).round() * bars).max(0.0) as u32)
        };
        tempo.secs_at(beat).max(0.0)
    }

    /// What a drag or a click is drawn to besides the grid: the edges of items, and the
    /// playhead when `cursor` says so and it is standing still. With `moving`, the
    /// selected items and the takes of the selected comps are left out, since they are what
    /// is being dragged.
    pub(crate) fn snap_points(&self, moving: bool, cursor: bool) -> Vec<f64> {
        let selection = &self.session.view().selection;
        // During a drag, the project as it was before it (`App::rest`).
        let project = self.rest.as_ref().filter(|_| self.session.previewing()).unwrap_or(self.session.project());
        let composition = project.composition(self.session.view().composition);
        let tracks = composition.map(|c| c.tracks_flat()).unwrap_or_default();
        let comps = tracks.iter().flat_map(|(track, _)| &track.comps).filter(|c| selection.comps.contains(&c.id));
        let members: Vec<ItemId> = comps.flat_map(|c| c.items.iter().copied()).collect();
        let selected = |id: &ItemId| selection.items.contains(id) || members.contains(id);
        let items = tracks.iter().flat_map(|(track, _)| track.items()).filter(|item| !(moving && selected(&item.id)));
        let mut points: Vec<f64> = items.flat_map(|item| [item.start, item.end()]).collect();
        if cursor && !self.playing {
            points.push(self.cursor());
        }
        points
    }

    /// The point nearest to `t` that is within reach of it on screen (the snap distance setting).
    pub(crate) fn magnet(&self, t: f64, points: &[f64]) -> Option<f64> {
        let near = points.iter().copied().filter(|p| (p - t).abs() * self.pps <= self.settings.num("snap_distance"));
        near.min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs()))
    }

    /// `t` on the nearest of `points` when one is within reach, else on the snap grid; as
    /// it is with snap suspended.
    pub(crate) fn place_near(&self, t: f64, snap: bool, points: &[f64]) -> f64 {
        match self.magnet(t, points).filter(|_| snap) {
            Some(point) => point,
            None => self.place(t, snap),
        }
    }

    /// Where the parts of the header of the track on `row` are on screen.
    pub(crate) fn header_layout(&self, lanes: Rect, row: &Row) -> HeaderLayout {
        let y0 = lanes.top() + row.top - self.scroll_y;
        let track = self.session.project().track(row.track);
        let (takes, records) = track.map_or((false, true), |t| (t.has_takes(), !t.is_click()));
        header_layout(row.track, lanes.left() - 1.0, y0, row.h, row.depth, takes, records)
    }

    /// As `header_layout`, for the row at `row` in the track list.
    fn header_at(&self, lanes: Rect, row: usize) -> Option<HeaderLayout> {
        self.track_rows().get(row).map(|r| self.header_layout(lanes, r))
    }

    /// Where the name of the track on `row` is drawn in its header, and clicked to edit.
    fn name_rect(&self, lanes: Rect, row: usize) -> Rect {
        self.header_at(lanes, row).map_or(Rect::NOTHING, |h| h.name)
    }

    /// The item of a track's own row under `p`, with any tool.
    pub(crate) fn item_hit(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)]) -> Option<ItemId> {
        self.hit(lanes, p, rows).map(|hit| hit.item)
    }

    fn hit(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)]) -> Option<Hit> {
        if !lanes.contains(p) {
            return None;
        }
        let y = p.y - lanes.top() + self.scroll_y;
        // Items are worked on in a track's own row. With takes, that row shows what the
        // comp plays, and a comp is worked on as a whole over all of its length
        // (`comp_hit`), also where the main lane is heard through it. Outside the comps
        // an item of the main lane is still an ordinary item where it is heard.
        let row = self.spot(y).filter(|spot| spot.lane.is_none())?.row;
        let track = self.session.project().track(rows.get(row)?.0)?;
        let (top, h) = self.track_rows().get(row).map(|r| (r.top, r.h))?;
        let t = self.scroll_t + (p.x - lanes.left()) as f64 / self.pps;
        let main = track.lanes[0].id;
        let in_comp = track.comps.iter().any(|c| t >= c.start && t < c.end);
        if track.has_takes() && (in_comp || !track.regions().iter().any(|r| r.lane == main && t >= r.start && t < r.end)) {
            return None;
        }
        // The last one drawn is on top.
        let item = track.lanes[0].items.iter().rfind(|it| t >= it.start && t < it.end())?;
        let x = ((t - item.start) * self.pps) as f32;
        let (fade_in, fade_out) = ((item.fade_in.len * self.pps) as f32, (item.fade_out.len * self.pps) as f32);
        let zone = zone_with_fades(x, y - top - 2.0, (item.len * self.pps) as f32, h - 5.0, fade_in, fade_out);
        Some(Hit { item: item.id, zone })
    }

    /// The comp under `p` in the own row of a track with takes, and its zone there: its
    /// edges trim the takes at that edge (`comp.trim`).
    pub(crate) fn comp_hit(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)]) -> Option<CompHit> {
        if !lanes.contains(p) {
            return None;
        }
        let y = p.y - lanes.top() + self.scroll_y;
        let row = self.spot(y).filter(|spot| spot.lane.is_none())?.row;
        let track = self.session.project().track(rows.get(row)?.0).filter(|track| track.has_takes())?;
        let (top, h) = self.track_rows().get(row).map(|r| (r.top, r.h))?;
        let t = self.scroll_t + (p.x - lanes.left()) as f64 / self.pps;
        let comp = track.comps.iter().rfind(|c| t >= c.start && t < c.end)?.clone();
        let x = ((t - comp.start) * self.pps) as f32;
        let (fade_in, fade_out) = ((comp.fade_in.len * self.pps) as f32, (comp.fade_out.len * self.pps) as f32);
        let zone = zone_with_fades(x, y - top - 2.0, (comp.len() * self.pps) as f32, h - 5.0, fade_in, fade_out);
        Some(CompHit { comp, zone })
    }

    /// The crossfade under `p`, and where on it: the overlap of two items on the main lane
    /// of a track without takes. It takes precedence over the items' own zones.
    pub(crate) fn crossfade_at(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)]) -> Option<(Crossfade, XZone)> {
        if !lanes.contains(p) {
            return None;
        }
        let row = self.spot(p.y - lanes.top() + self.scroll_y).filter(|spot| spot.lane.is_none())?.row;
        let track = self.session.project().track(rows.get(row)?.0).filter(|track| !track.has_takes())?;
        let x = |t: f64| lanes.left() + ((t - self.scroll_t) * self.pps) as f32;
        track.main_lane().crossfades().into_iter().find_map(|c| {
            let (x0, x1) = (x(c.start), x(c.end).max(x(c.start) + 2.0));
            if p.x < x0 - 3.0 || p.x > x1 + 3.0 {
                return None;
            }
            let (near0, near1) = ((p.x - x0).abs(), (p.x - x1).abs());
            let zone = match (near0 <= 3.0 && near0 <= near1, near1 <= 3.0) {
                (true, _) => XZone::EdgeL,
                (_, true) => XZone::EdgeR,
                _ => XZone::Body,
            };
            Some((c, zone))
        })
    }

    /// The fades of an item or comp drawn in `r`, each only while the pointer (`hover`) is
    /// over the stretch it covers, to keep the lanes quiet: a thin curve of the shape over
    /// the fade's length. Where `lit` says the pointer is on the handle of the fade in or of
    /// the fade out, or holds it, that handle too: at the top where the fade ends, which is
    /// what a drag there sets.
    fn draw_fades(
        &self,
        painter: &egui::Painter,
        r: Rect,
        fades: [Fade; 2],
        lit: [bool; 2],
        hover: Option<Pos2>,
        visible: (f32, f32),
    ) {
        let shown = self.fades_shown(r, fades, lit, hover);
        self.draw_fade_curves(painter, r, fades, shown, lit, visible, 0.7);
    }

    /// Which of the fades of what is drawn in `r` show: those whose stretch the pointer is
    /// over, a little past where it ends so that the handle there does not flicker, and
    /// those `lit`.
    pub(crate) fn fades_shown(&self, r: Rect, fades: [Fade; 2], lit: [bool; 2], hover: Option<Pos2>) -> [bool; 2] {
        [0, 1].map(|n| {
            let len = (fades[n].len * self.pps) as f32;
            let (from, to) = if n == 0 { (r.left(), r.left() + len) } else { (r.right() - len, r.right()) };
            len > 0.0
                && (lit[n]
                    || hover
                        .is_some_and(|p| p.y >= r.top() && p.y <= r.bottom() && p.x >= from - HANDLE_R && p.x <= to + HANDLE_R))
        })
    }

    /// The curves of the `shown` fades drawn in `r`, at `strength` of the text colour, and
    /// the handle of a `lit` one.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_fade_curves(
        &self,
        painter: &egui::Painter,
        r: Rect,
        fades: [Fade; 2],
        shown: [bool; 2],
        lit: [bool; 2],
        visible: (f32, f32),
        strength: f32,
    ) {
        let ink = self.theme.text.gamma_multiply(strength);
        for (n, fade) in fades.into_iter().enumerate() {
            let inward = n == 0;
            let len = (fade.len * self.pps) as f32;
            if len <= 0.0 || !shown[n] {
                continue;
            }
            let (from, to) = if inward { (r.left(), r.left() + len) } else { (r.right() - len, r.right()) };
            let (lo, hi) = (from.max(visible.0), to.min(visible.1));
            let at = |x: f32| {
                let u = ((x - from) / len) as f64;
                let gain = fade.gain(if inward { u } else { 1.0 - u }) as f32;
                pos2(x, r.bottom() - 1.0 - gain * (r.height() - 2.0))
            };
            if hi > lo {
                let mut points = vec![at(lo)];
                let mut x = lo + 4.0;
                while x < hi {
                    points.push(at(x));
                    x += 4.0;
                }
                points.push(at(hi));
                painter.add(Shape::line(points, Stroke::new(1.0, ink)));
            }
            let handle = pos2(if inward { to } else { from }, r.top() + 3.5);
            if handle.x >= visible.0 && handle.x <= visible.1 && r.height() >= FADES_MIN_H && lit[n] {
                painter.circle_filled(handle, 4.5, self.theme.accent);
            }
        }
    }

    /// A crossfade drawn on top of both items: a tinted region over the overlap, with
    /// the two fade curves crossing in it, and handles at its edges.
    #[allow(clippy::too_many_arguments)]
    fn draw_crossfade(
        &self,
        clip: &egui::Painter,
        track: &moody_model::Track,
        x: &Crossfade,
        (x0, x1): (f32, f32),
        (y0, y1): (f32, f32),
        hover: Option<Pos2>,
        lanes: Rect,
        rows: &[(TrackId, usize)],
    ) {
        let x1 = x1.max(x0 + 2.0);
        let shapes = |id| track.main_lane().items.iter().find(|i| i.id == id).map(|i| (i.fade_in, i.fade_out));
        let (Some((_, out)), Some((into, _))) = (shapes(x.earlier), shapes(x.later)) else { return };
        let held = matches!(&self.press, Press::Crossfade { x: pressed, .. } if pressed.earlier == x.earlier);
        let over = hover.and_then(|p| self.crossfade_at(lanes, p, rows)).filter(|(c, _)| c.earlier == x.earlier);
        let hot = held || over.is_some();
        // Faint until the pointer is on it, like the fades of items.
        let ink = self.theme.crossfade.gamma_multiply(if hot { 1.0 } else { 0.45 });
        let fill = self.theme.crossfade.gamma_multiply(if hot { 0.34 } else { 0.10 });
        clip.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x1, y1)), 0.0, fill);
        if x1 - x0 >= 6.0 {
            let steps = (((x1 - x0) / 4.0) as usize).clamp(8, 48);
            let curve_points = |shape: &Fade, falling: bool| -> Vec<Pos2> {
                (0..=steps)
                    .map(|n| {
                        let u = n as f64 / steps as f64;
                        let level = curve(shape, if falling { 1.0 - u } else { u });
                        pos2(x0 + (x1 - x0) * u as f32, y1 - (y1 - y0 - 2.0) * level)
                    })
                    .collect()
            };
            for points in [curve_points(&out, true), curve_points(&into, false)] {
                clip.add(Shape::line(points, Stroke::new(if hot { 1.5 } else { 1.0 }, ink)));
            }
        }
        let zone = over.map(|(_, zone)| zone).or(match &self.press {
            Press::Crossfade { zone, x: pressed, .. } if pressed.earlier == x.earlier => Some(*zone),
            _ => None,
        });
        for (edge, lit) in [(x0, zone == Some(XZone::EdgeL)), (x1, zone == Some(XZone::EdgeR))] {
            let stroke = Stroke::new(if lit { 2.5 } else { 1.0 }, if lit { self.theme.accent } else { ink });
            clip.line_segment([pos2(edge, y0), pos2(edge, y1)], stroke);
        }
    }

    /// A drag on a crossfade as the action that sets it: the edges trim one item each,
    /// the body moves both together and no audio moves.
    fn drag_crossfade(&mut self, p: Pos2, snap: bool) {
        let pps = self.pps;
        let Press::Crossfade { x, zone, at, moved } = &mut self.press else { return };
        if !*moved && (p - *at).length() < 3.0 {
            return;
        }
        *moved = true;
        let (x, zone, dt) = (*x, *zone, (p.x - at.x) as f64 / pps);
        let points = self.snap_points(true, true);
        let (start, end) = match zone {
            XZone::EdgeL => (self.place_near(x.start + dt, snap, &points).min(x.end), x.end),
            XZone::EdgeR => (x.start, self.place_near(x.end + dt, snap, &points).max(x.start)),
            XZone::Body => {
                let by = self.place_near(x.start + dt, snap, &points) - x.start;
                (x.start + by, x.end + by)
            }
        };
        self.preview("crossfade.set", json!({ "earlier": x.earlier.to_string(), "start": start, "end": end }));
    }

    /// Where the markers of the range's start and end are in the ruler: on their edge, in
    /// the lower half of the ruler.
    pub(crate) fn range_markers(&self, lanes: Rect) -> Option<(Pos2, Pos2)> {
        let (start, end) = self.session.view().range?;
        let y = self.ruler_rect(lanes).top() + RULER_H * 0.75;
        let x = |t: f64| lanes.left() + ((t - self.scroll_t) * self.pps) as f32;
        Some((pos2(x(start), y), pos2(x(end), y)))
    }

    /// Where the range's band is in the ruler, left and right: the range, or the one that
    /// was turned off.
    pub(crate) fn ruler_band(&self, lanes: Rect) -> Option<(f32, f32)> {
        let view = self.session.view();
        let (start, end) = view.range.or(view.range_off)?;
        let x = |t: f64| lanes.left() + ((t - self.scroll_t) * self.pps) as f32;
        Some((x(start), x(end)))
    }

    /// The range over the lanes as a quiet band, and in the ruler as a band between two
    /// markers that point inward, in the accent colour so they are not taken for the
    /// playhead. Each marker has its position, bars.beats, when there is room; when there
    /// is not, one label with the length takes their place.
    fn draw_range(&self, painter: &egui::Painter, lane_clip: &egui::Painter, rect: Rect, lanes: Rect) {
        let Some((start, end)) = self.session.view().range else {
            // A range that is off leaves an outline in the ruler, to click it on again.
            if let Some((x0, x1)) = self.ruler_band(lanes) {
                let band =
                    Rect::from_min_max(pos2(x0, rect.top() + RULER_H - 12.0), pos2(x1.max(x0 + 1.0), rect.top() + RULER_H - 1.0));
                let ruler = painter
                    .with_clip_rect(Rect::from_min_max(pos2(lanes.left(), rect.top()), pos2(rect.right(), rect.top() + RULER_H)));
                ruler.rect_filled(band, 0.0, self.theme.faint.gamma_multiply(0.25));
                ruler.rect_stroke(band, 0.0, Stroke::new(1.0, self.theme.faint), egui::StrokeKind::Inside);
            }
            return;
        };
        let Some((a, b)) = self.range_markers(lanes) else { return };
        let (x0, x1) = (a.x, b.x);
        lane_clip.rect_filled(
            Rect::from_min_max(pos2(x0, lanes.top()), pos2(x1, lanes.bottom())),
            0.0,
            self.theme.accent.gamma_multiply(0.12),
        );
        for x in [x0, x1] {
            lane_clip.line_segment([pos2(x, lanes.top()), pos2(x, lanes.bottom())], Stroke::new(1.0, self.theme.accent));
        }
        let ruler = painter.with_clip_rect(Rect::from_min_max(
            pos2(lanes.left(), rect.top() + RULER_H * 0.5),
            pos2(rect.right(), rect.top() + RULER_H),
        ));
        let (top, bottom) = (rect.top() + RULER_H - 12.0, rect.top() + RULER_H - 1.0);
        // A looping range is the stronger band.
        let fill = if self.looping() { 0.5 } else { 0.3 };
        ruler.rect_filled(
            Rect::from_min_max(pos2(x0, top), pos2(x1.max(x0 + 1.0), bottom)),
            0.0,
            self.theme.accent.gamma_multiply(fill),
        );
        for (x, dir) in [(x0, 1.0), (x1, -1.0)] {
            ruler.line_segment([pos2(x, top - 2.0), pos2(x, bottom)], Stroke::new(2.0, self.theme.accent));
            let flag = vec![pos2(x, top - 2.0), pos2(x + dir * 7.0, top + 2.5), pos2(x, top + 7.0)];
            ruler.add(Shape::convex_polygon(flag, self.theme.accent, Stroke::NONE));
        }
        let font = FontId::monospace(9.0);
        let width = |text: &str| text.chars().count() as f32 * 5.4;
        let (first, last) = (self.ruler_position(start), self.ruler_position(end));
        let (bars, beats) = self.range_len(start, end);
        let len = format!("{bars}.{beats}");
        let y = (top + bottom) * 0.5;
        let room = x1 - x0 - 2.0 * 9.0;
        if room >= width(&first) + width(&last) + 6.0 {
            let left = x0.max(lanes.left());
            ruler.text(pos2(left + 9.0, y), Align2::LEFT_CENTER, first, font.clone(), self.theme.text);
            ruler.text(pos2(x1 - 9.0, y), Align2::RIGHT_CENTER, last, font, self.theme.text);
        } else if x1 - x0 >= width(&len) + 6.0 {
            ruler.text(pos2((x0 + x1) * 0.5, y), Align2::CENTER_CENTER, len, font, self.theme.text);
        } else {
            // Too narrow to hold it: the length goes beside the end marker.
            ruler.text(pos2(x1 + 5.0, y), Align2::LEFT_CENTER, len, font, self.theme.text);
        }
    }

    /// The far end of the range when `p` is on one of its markers in the ruler, which a
    /// drag then moves, with any tool.
    fn marker_at(&self, p: Pos2, lanes: Rect) -> Option<f64> {
        let (start, end) = self.session.view().range?;
        let (a, b) = self.range_markers(lanes)?;
        let ruler = self.ruler_rect(lanes);
        let near = |m: Pos2| (m.x - p.x).abs() <= 6.0 && p.y >= ruler.top() + RULER_H * 0.5 && p.y < ruler.bottom();
        match (near(a), near(b)) {
            (true, true) => Some(if (a.x - p.x).abs() <= (b.x - p.x).abs() { end } else { start }),
            (true, false) => Some(end),
            (false, true) => Some(start),
            _ => None,
        }
    }

    /// The time a press on the range starts from: the far end when `p` is on an edge of
    /// the range and the Range tool is in hand, else the snapped time under `p`.
    fn range_anchor(&self, p: Pos2, lanes: Rect, snap: bool) -> (f64, bool) {
        let at = |app: &Self| {
            app.place_near(app.scroll_t + (p.x - lanes.left()) as f64 / app.pps, snap, &app.snap_points(false, false))
        };
        let x = |t: f64| lanes.left() + ((t - self.scroll_t) * self.pps) as f32;
        let edge =
            self.session.view().range.filter(|_| self.tool == RANGE).and_then(|(a, b)| {
                [(a, b), (b, a)].into_iter().find(|(near, _)| (x(*near) - p.x).abs() <= 5.0).map(|(_, far)| far)
            });
        match edge {
            Some(far) => (far, true),
            None => (at(self), false),
        }
    }

    /// Draws the range from its anchor to the pointer, as the action that sets it.
    fn drag_range(&mut self, p: Pos2, lanes: Rect, snap: bool) {
        let Press::Range { anchor, at, moved, .. } = &mut self.press else { return };
        if !*moved && (p - *at).length() < 3.0 {
            return;
        }
        *moved = true;
        let anchor = *anchor;
        let t = self.place_near(self.scroll_t + (p.x - lanes.left()) as f64 / self.pps, snap, &self.snap_points(false, false));
        if (t - anchor).abs() > 1e-6 {
            self.act("range.set", json!({ "start": t.min(anchor), "end": t.max(anchor) }));
        }
    }

    /// Turns the drag so far into the action it stands for, and previews that.
    fn apply_drag(&mut self, p: Pos2, snap: bool, slip: bool) {
        let (pps, lanes) = (self.pps, self.lanes);
        let Press::Item { zone, at, orig, moved, copy, bent, .. } = &mut self.press else { return };
        if !*moved && (p - *at).length() < 3.0 {
            return;
        }
        *moved = true;
        let (zone, orig, copy) = (*zone, orig.clone(), *copy);
        let dt = (p.x - at.x) as f64 / pps;
        let dy = p.y - at.y;
        let press_y = at.y;
        let bend = fade_bend(bent, dy, if zone == Zone::FadeIn { orig.fade_in.bend } else { orig.fade_out.bend });
        match zone {
            Zone::Body if slip => self.preview("item.slip_by", json!({ "seconds": dt })),
            Zone::Body => {
                let start = self.moved_start(&orig, dt, snap);
                // Rows are of different heights: the row the pointer is in, from the one it was
                // pressed in.
                let tracks = self.row_at_y(lanes, p.y) as f32 - self.row_at_y(lanes, press_y) as f32;
                let id = if copy { "item.duplicate_to" } else { "item.move_by" };
                self.preview(id, json!({ "seconds": start - orig.start, "tracks": tracks }));
            }
            Zone::TrimL => {
                let start = self.place_near(orig.start + dt, snap, &self.snap_points(true, true));
                self.preview("item.trim_by", json!({ "start": start - orig.start }));
            }
            Zone::TrimR => {
                let end = self.place_near(orig.end() + dt, snap, &self.snap_points(true, true));
                self.preview("item.trim_by", json!({ "end": end - orig.end() }));
            }
            Zone::FadeIn => self.preview("item.set_fade_in", fade_args(None, (orig.fade_in.len + dt).max(0.0), bend)),
            Zone::FadeOut => self.preview("item.set_fade_out", fade_args(None, (orig.fade_out.len - dt).max(0.0), bend)),
            // A tenth of a decibel per point.
            Zone::Gain => self.preview("item.set_gain", json!({ "db": (orig.gain_db - dy as f64 * 0.1).clamp(-60.0, 24.0) })),
        }
    }

    /// Where an item that starts at `orig.start` goes when dragged by `dt`: either end of
    /// it may be drawn to a point, the nearer one winning, else the start to the grid.
    pub(crate) fn moved_start(&self, orig: &Item, dt: f64, snap: bool) -> f64 {
        let points = self.snap_points(true, true);
        let raw = orig.start + dt;
        let pulls = [raw, raw + orig.len].map(|edge| self.magnet(edge, &points).map(|point| point - edge));
        let pull = pulls.into_iter().flatten().min_by(|a, b| a.abs().total_cmp(&b.abs())).filter(|_| snap);
        pull.map_or_else(|| self.place(raw, snap), |pull| (raw + pull).max(0.0))
    }

    /// What the rubber band `band` touches, in lanes at `lanes`: items of tracks' own rows,
    /// the comps of those with takes, and the items of the lane rows shown under them.
    fn touched(&self, band: Rect, lanes: Rect) -> (BTreeSet<ItemId>, BTreeSet<CompId>) {
        let time = |x: f32| self.scroll_t + (x - lanes.left()) as f64 / self.pps;
        let (t0, t1) = (time(band.left()), time(band.right()));
        let (y0, y1) = (band.top() - lanes.top() + self.scroll_y, band.bottom() - lanes.top() + self.scroll_y);
        let over = |a: f32, len: f32| a < y1 && a + len > y0;
        let across = |i: &Item| i.start < t1 && i.end() > t0;
        let (mut items, mut comps) = (BTreeSet::new(), BTreeSet::new());
        for row in self.track_rows() {
            let Some(track) = self.session.project().track(row.track) else { continue };
            if over(row.top, row.h) {
                if track.has_takes() {
                    comps.extend(track.comps.iter().filter(|c| c.start < t1 && c.end > t0).map(|c| c.id));
                    // What the main lane plays outside the comps is an item of its own.
                    let loose = |i: &&Item| {
                        let (a, b) = (i.start.max(t0), i.end().min(t1));
                        !track.comps.iter().any(|c| c.start <= a && c.end >= b)
                    };
                    items.extend(track.lanes[0].items.iter().filter(|i| across(i)).filter(loose).map(|i| i.id));
                } else {
                    items.extend(track.lanes[0].items.iter().filter(|i| across(i)).map(|i| i.id));
                }
            }
            for (n, id) in row.lanes.iter().enumerate() {
                let Some(lane) = track.lane(*id) else { continue };
                if over(row.lane_top(n), row.sub) {
                    items.extend(lane.items.iter().filter(|i| across(i)).map(|i| i.id));
                }
            }
        }
        (items, comps)
    }

    /// Follows a drag from empty space with the Select tool: the band grows with the
    /// pointer and what it touches is selected, in addition to what was selected at the
    /// press when `add`.
    fn drag_band(&mut self, p: Pos2, lanes: Rect, add: bool) {
        let Press::Empty { at, moved, base } = &mut self.press else { return };
        if self.tool != SELECT || (!*moved && (p - *at).length() < 3.0) {
            return;
        }
        *moved = true;
        let (band, base) = (Rect::from_two_pos(*at, p).intersect(lanes), base.clone());
        let (mut items, mut comps) = self.touched(band, lanes);
        if add {
            items.extend(base.0);
            comps.extend(base.1);
        }
        let selection = &mut self.session.view_mut().selection;
        (selection.items, selection.comps) = (items, comps);
    }

    /// A drag on a comp, as a preview: its body moves its takes in time (the segments ride
    /// along), its edges trim it, its corners set its fades and its top middle its level,
    /// as on an item.
    fn drag_comp(&mut self, p: Pos2, snap: bool) {
        let pps = self.pps;
        let Press::Comp { comp, zone, at, orig, rows, moved, bent, .. } = &mut self.press else { return };
        if !*moved && (p - *at).length() < 3.0 {
            return;
        }
        *moved = true;
        let (comp, zone, orig, dt, dy) = (comp.to_string(), *zone, orig.clone(), (p.x - at.x) as f64 / pps, p.y - at.y);
        // The tracks it goes down, in the rows of the press.
        let row_at = |y: f32| {
            let y = (y - self.lanes.top() + self.scroll_y).max(0.0);
            rows.iter().position(|r| y < r.top + r.total()).unwrap_or(rows.len()) as f32
        };
        let tracks = row_at(p.y) - row_at(at.y);
        let bend = fade_bend(bent, dy, if zone == Zone::FadeIn { orig.fade_in.bend } else { orig.fade_out.bend });
        match zone {
            Zone::FadeIn => {
                let seconds = (orig.fade_in.len + dt).max(0.0);
                self.preview("comp.set_fade_in", fade_args(Some(&comp), seconds, bend));
            }
            Zone::FadeOut => {
                let seconds = (orig.fade_out.len - dt).max(0.0);
                self.preview("comp.set_fade_out", fade_args(Some(&comp), seconds, bend));
            }
            Zone::Gain => {
                let db = (orig.gain_db - dy as f64 * 0.1).clamp(-60.0, 24.0);
                self.preview("comp.set_gain", json!({ "comp": comp, "db": db }));
            }
            Zone::TrimL | Zone::TrimR => {
                let points = self.snap_points(true, true);
                let (edge, from) = if zone == Zone::TrimL { ("start", orig.start) } else { ("end", orig.end()) };
                let to = self.place_near(from + dt, snap, &points);
                self.preview("comp.trim", json!({ "comp": comp, "edge": edge, "to": to }));
            }
            // To the track of the row it is let go in, with its takes.
            Zone::Body => {
                let start = self.moved_start(&orig, dt, snap);
                self.preview("item.move_by", json!({ "seconds": start - orig.start, "tracks": tracks }));
            }
        }
    }

    /// The waveform of an audio item drawn in `r`, between the screen columns `span`: one
    /// min/max column per point, emitted as a triangle strip into the frame's one mesh.
    /// A source with several channels gets a band of its own for each, one above the other.
    /// `outer` is the fades of the comp the item is in, when it shows a piece of one.
    pub(crate) fn draw_wave(
        &self,
        mesh: &mut Mesh,
        item: &Item,
        outer: Option<&Envelope>,
        r: Rect,
        span: (f32, f32),
        wave: Color32,
    ) {
        let Content::Audio { source, offset } = &item.content else { return };
        let (Some(audio), Some(peaks)) = (self.media.get(*source), self.peaks.get(source)) else { return };
        let (pps, x0, offset) = (self.pps, r.left(), *offset);
        let (bands, band_h) = bands(r.height(), peaks.channel_count());
        let gain = self.wave_zoom * db_to_gain(item.gain_db);
        let amp = (band_h * 0.5 - 1.0) * gain;
        let limit = band_h * 0.5;
        let col = 1.0 / pps;
        for band in 0..bands {
            let cy = r.top() + band_h * (band as f32 + 0.5);
            let base = mesh.vertices.len() as u32;
            let mut n = 0u32;
            let mut x = span.0;
            while x <= span.1 {
                let local = ((x - x0) as f64 / pps).max(0.0);
                let (t0, t1) = (offset + local, offset + local + col);
                let (lo, hi) = if bands > 1 {
                    peaks.range_channel(band, audio.rate, &audio.channels, t0, t1)
                } else {
                    peaks.range(audio.rate, &audio.channels, t0, t1)
                };
                let mut fade = 1.0;
                if local < item.fade_in.len {
                    fade *= curve(&item.fade_in, local / item.fade_in.len);
                }
                if item.len - local < item.fade_out.len {
                    fade *= curve(&item.fade_out, (item.len - local) / item.fade_out.len);
                }
                if let Some(outer) = outer {
                    fade *= outer.level(item.start + local) as f32;
                }
                let top = (hi * amp * fade).clamp(0.5, limit);
                let bottom = (-lo * amp * fade).clamp(0.5, limit);
                mesh.colored_vertex(pos2(x, cy - top), wave);
                mesh.colored_vertex(pos2(x, cy + bottom), wave);
                if n > 0 {
                    let i = base + n * 2;
                    mesh.add_triangle(i - 2, i - 1, i);
                    mesh.add_triangle(i - 1, i + 1, i);
                }
                n += 1;
                x += 1.0;
            }
        }
    }

    /// The waveform of a recording so far in `r`, which begins at `from` seconds, one
    /// column a point and one band a channel as `draw_wave` does; stops where the bins do.
    pub(crate) fn draw_live_wave(&self, mesh: &mut Mesh, wave: &LiveWave, r: Rect, span: (f32, f32), ink: Color32, from: f64) {
        let x0 = r.left();
        let (bands, band_h) = bands(r.height(), wave.channels.len());
        let amp = (band_h * 0.5 - 1.0) * self.wave_zoom;
        let limit = band_h * 0.5;
        let col = 1.0 / self.pps;
        for band in 0..bands {
            let cy = r.top() + band_h * (band as f32 + 0.5);
            let base = mesh.vertices.len() as u32;
            let mut n = 0u32;
            let mut x = span.0;
            while x <= span.1 {
                let local = ((x - x0) as f64 / self.pps).max(0.0);
                let (t0, t1) = (from + local, from + local + col);
                let Some((lo, hi)) = wave.range((bands > 1).then_some(band), t0, t1) else { break };
                mesh.colored_vertex(pos2(x, cy - (hi * amp).clamp(0.5, limit)), ink);
                mesh.colored_vertex(pos2(x, cy + (-lo * amp).clamp(0.5, limit)), ink);
                if n > 0 {
                    let i = base + n * 2;
                    mesh.add_triangle(i - 2, i - 1, i);
                    mesh.add_triangle(i - 1, i + 1, i);
                }
                n += 1;
                x += 1.0;
            }
        }
    }

    pub(crate) fn timeline(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        let rect = resp.rect;
        let lanes = Rect::from_min_max(pos2(rect.left() + HEADER_W, rect.top() + RULER_H + self.global_h()), rect.max);
        let (mods, hover, pressed, down, released) = ui.input(|i| {
            (
                i.modifiers,
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
            )
        });
        // The palette lies over the timeline and takes the pointer while it is open.
        let (hover, pressed, released) = match (&self.palette, &self.context) {
            (None, None) => (hover, pressed, released),
            _ => (None, false, false),
        };
        // A right click opens the context menu. A `⌃`-click does, once let go without
        // having moved: `⌃`-drag slips an item's content, so the press is its own until then.
        let secondary = hover.is_some() && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary));
        let ctrl_only = mods.ctrl && !mods.mac_cmd && !mods.shift && !mods.alt;
        let ctrl_click = released
            && self.ctrl_press.take().zip(hover).is_some_and(|(at, p)| (at - p).length() < 3.0)
            && !self.session.previewing();
        if pressed {
            self.ctrl_press = ctrl_only.then(|| hover.unwrap_or_default());
        }
        // With a tool that acts at the press, a `⌃`-click would act: it only opens the menu.
        let pressed = pressed && !(ctrl_only && self.tool != SELECT);
        let over = hover.filter(|p| rect.contains(*p));
        self.window = rect;
        // A press with the input menu open belongs to the menu, wherever it lands.
        let pressed = match (pressed && self.input_menu.is_some(), hover) {
            (true, Some(p)) => {
                self.press_input_menu(p, rect);
                false
            }
            _ => pressed,
        };
        let rows = self.rows();
        self.lanes = lanes;

        // ---- camera ---------------------------------------------------------------
        // Raw wheel / pinch events, not egui's smoothed values: a ⌘-scroll zoom must stop
        // dead when ⌘ is released, instead of its momentum tail turning into something else.
        let content_end = self.session.project().composition(self.session.view().composition).map_or(0.0, |c| c.end());
        let end = content_end.max(self.cursor()).max(MIN_EXTENT);
        let view_w = lanes.width() as f64;
        self.min_pps = (view_w * 0.7 / end).min(20_000.0);
        self.pps = self.pps.max(self.min_pps);
        let (events, now) = ui.input(|i| (i.events.clone(), i.time));
        if now - self.last_wheel > 0.15 {
            self.cmd_gesture = false;
        }
        let mut user_moved = false;
        let (mid_down, pointer_delta) = ui.input(|i| (i.pointer.middle_down(), i.pointer.delta()));
        if let Some(p) = over {
            let ax = (p.x - lanes.left()).max(0.0);
            let ay = (p.y - lanes.top()).max(0.0);
            for ev in &events {
                match ev {
                    egui::Event::Zoom(f) => {
                        if mods.alt {
                            self.zoom_tracks(*f, self.track_zoom_anchor(ay));
                        } else {
                            self.zoom_time(*f as f64, ax);
                        }
                        user_moved = true;
                    }
                    egui::Event::MouseWheel { unit, delta, modifiers, phase, source } => {
                        if mid_down {
                            // Pressing the wheel tends to nudge it; a drag owns the view.
                            continue;
                        }
                        self.last_wheel = now;
                        // The swallow after a ⌘-zoom covers only the rest of that gesture
                        // (fingers still down, then momentum). Fingers touching down again,
                        // or a physical wheel, which has no tail, are new input.
                        let fresh_touch = *phase == egui::TouchPhase::Start && *source != egui::MouseWheelSource::Momentum;
                        if !modifiers.command && (fresh_touch || *source == egui::MouseWheelSource::Wheel) {
                            self.cmd_gesture = false;
                        }
                        let mut d = match unit {
                            egui::MouseWheelUnit::Point => *delta,
                            egui::MouseWheelUnit::Line => *delta * 40.0,
                            egui::MouseWheelUnit::Page => *delta * 400.0,
                        };
                        // A physical wheel often turns a notch while it is being pressed
                        // or released as the middle button. Hold back the first notch of a
                        // burst briefly; a middle press inside that window discards it.
                        let physical = *source == egui::MouseWheelSource::Wheel
                            || (*source == egui::MouseWheelSource::Unknown && *unit == egui::MouseWheelUnit::Line);
                        if physical {
                            if now - self.mid_released_at < WHEEL_GUARD {
                                continue;
                            }
                            let burst_start = now - self.last_phys_wheel > 0.15;
                            self.last_phys_wheel = now;
                            if let Some((_, held, _, _, _)) = self.wheel_pending.take() {
                                d += held; // second notch: it is a real scroll, release both
                            } else if burst_start {
                                self.wheel_pending = Some((now, d, *modifiers, ax, ay));
                                continue;
                            }
                        }
                        user_moved |= self.apply_wheel(d, *modifiers, ax, ay);
                    }
                    _ => {}
                }
            }
        }
        if mid_down {
            self.wheel_pending = None;
            self.mid_released_at = now;
        } else if let Some((t, d, m, ax, ay)) = self.wheel_pending {
            if now - t >= WHEEL_GUARD {
                self.wheel_pending = None;
                user_moved |= self.apply_wheel(d, m, ax, ay);
            } else {
                ui.ctx().request_repaint();
            }
        }
        // Middle-button drag grabs the view and moves it with the pointer.
        self.mid_pan = mid_down && (self.mid_pan || over.is_some());
        if self.mid_pan {
            self.scroll_t -= pointer_delta.x as f64 / self.pps;
            self.scroll_y -= pointer_delta.y;
            user_moved = true;
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        self.view_h = lanes.height();
        let total_h = self.rows_height();
        self.view_dur = view_w / self.pps;
        // Never more than 30% of the view empty past the content, in either axis.
        let max_t = (end - 0.7 * self.view_dur).max(0.0);
        self.scroll_t = self.scroll_t.clamp(0.0, max_t);
        self.scroll_y = self.scroll_y.clamp(0.0, (total_h - lanes.height() * 0.7).max(0.0));

        // Follow: page (never glide) when the playhead nears the right edge. A user
        // scroll or zoom that leaves the playhead off screen, or past the paging line,
        // switches following off (otherwise scrolling back to earlier material would be
        // yanked forward the moment the playhead crossed that line); one that keeps or
        // brings it inside keeps following.
        let playhead_x = (self.cursor() - self.scroll_t) * self.pps;
        if user_moved {
            self.follow = playhead_x >= 0.0 && playhead_x <= view_w * 0.95;
        }
        if self.reveal {
            self.follow = true;
        }
        if (self.playing || self.reveal) && self.follow && !self.mid_pan && (playhead_x > view_w * 0.95 || playhead_x < 0.0) {
            // Leaving to the right the playhead comes in near the left edge; leaving to the
            // left, near the right one, and never before time zero.
            self.scroll_t = match playhead_x < 0.0 {
                true => (self.cursor() - 0.95 * self.view_dur).max(0.0),
                false => (self.cursor() - 0.05 * self.view_dur).clamp(0.0, max_t.max(self.cursor() - 0.9 * self.view_dur)),
            };
        }
        self.reveal = false;

        // ---- pointer --------------------------------------------------------------
        let time_at = |app: &App, p: Pos2| app.scroll_t + (p.x - lanes.left()) as f64 / app.pps;
        let row_at =
            |app: &App, p: Pos2| app.spot(p.y - lanes.top() + app.scroll_y).and_then(|spot| rows.get(spot.row)).map(|r| r.0);
        let snap = !mods.command;

        for file in ui.input(|i| i.raw.dropped_files.clone()) {
            let path = file.path().to_path_buf();
            let (at, track) = match over.filter(|p| lanes.contains(*p)) {
                Some(p) => (self.place_near(time_at(self, p), snap, &self.snap_points(false, true)), row_at(self, p)),
                None => (self.cursor(), None),
            };
            self.import(&path, at, track);
        }

        // A press outside the name being edited commits it; one inside belongs to the text.
        let in_name = |app: &App, p: Pos2| {
            let rename = app.rename.as_ref()?;
            if let Some(lane) = rename.lane {
                return app.take_name_rect(lanes, lane).map(|r| r.contains(p));
            }
            let row = rows.iter().position(|r| r.0 == rename.track)?;
            Some(app.name_rect(lanes, row).contains(p))
        };
        let pressed = match (pressed && self.rename.is_some(), over) {
            (true, Some(p)) if in_name(self, p) == Some(true) => false,
            (true, _) => {
                self.finish_rename(true);
                pressed
            }
            _ => pressed,
        };
        let xhit = over.and_then(|p| self.crossfade_at(lanes, p, &rows));
        // A comp boundary's handle wins over the item and the comp it is on.
        let on_boundary = |app: &App, p: &Pos2| app.tool == SELECT && app.boundary_at(*p, lanes).is_some();
        let hit = over
            .filter(|p| !on_boundary(self, p))
            .and_then(|p| self.hit(lanes, p, &rows))
            .filter(|_| xhit.is_none() || self.tool != SELECT);
        let comp_hit = over
            .filter(|p| self.tool == SELECT && self.boundary_at(*p, lanes).is_none())
            .and_then(|p| self.comp_hit(lanes, p, &rows));
        // The other tools work on what is under them in a lane row as on any item, and on
        // the comp in the top row as a whole.
        let tooled = [SPLIT, GLUE, ERASE, MUTE].contains(&self.tool);
        let hit = hit.or_else(|| {
            let (item, _) = over.filter(|_| tooled).and_then(|p| self.lane_hit(p, lanes))?;
            Some(Hit { item, zone: Zone::Body })
        });
        let comp_tooled = over.filter(|_| tooled && hit.is_none()).and_then(|p| self.comp_hit(lanes, p, &rows));
        if let (true, Some(p)) = (pressed, over) {
            if p.y < rect.top() + RULER_H && p.x >= lanes.left() && self.marker_at(p, lanes).is_some() {
                // A marker of the range moves that edge and leaves the playhead alone.
                let before = self.session.view().range;
                let anchor = self.marker_at(p, lanes).unwrap_or_default();
                self.press = Press::Range { anchor, at: p, moved: false, before, click_clears: false, click_toggles: false };
            } else if p.y < rect.top() + RULER_H && p.x >= lanes.left() {
                // A click on the range's band turns it off, or on again; the playhead stays.
                let on_band =
                    p.y > rect.top() + RULER_H * 0.5 && self.ruler_band(lanes).is_some_and(|(x0, x1)| p.x >= x0 && p.x <= x1);
                if !on_band {
                    let at = self.place_near(time_at(self, p), snap, &self.snap_points(false, false));
                    self.act("cursor.set", json!({ "seconds": at }));
                }
                // The lower half of the ruler draws the range with any tool; its upper
                // half only places the playhead.
                if self.tool == RANGE || p.y > rect.top() + RULER_H * 0.5 {
                    let (anchor, edge) = self.range_anchor(p, lanes, snap);
                    let before = self.session.view().range;
                    let click_clears = self.tool == RANGE && !edge && !on_band;
                    self.press = Press::Range { anchor, at: p, moved: false, before, click_clears, click_toggles: on_band };
                }
            } else if self.tempo_grip_at(lanes, p) && self.rename.is_none() {
                self.press_tempo_grip(p, now);
            } else if let Some(track) = self.grip_at(lanes, p).filter(|_| self.rename.is_none()) {
                self.press_grip(track, p, now);
            } else if let Some(folder) = self.disclosure_at(lanes, p, &rows) {
                self.act("track.toggle_folded", json!({ "track": folder.to_string() }));
            } else if p.x < lanes.left() && p.y >= lanes.top() && self.press_take_header(p, lanes, now) {
            } else if p.x < lanes.left() && p.y >= lanes.top() {
                let row = row_at(self, p).and_then(|track| rows.iter().position(|r| r.0 == track));
                if let Some((row, head)) = row.and_then(|row| Some((row, self.header_at(lanes, row)?))) {
                    let track = head.track;
                    // The buttons, by the action each runs.
                    let [mute, solo] = head.buttons.map_or([None; 2], |b| b.map(Some));
                    let buttons = [
                        (head.freeze, "track.toggle_freeze"),
                        (mute, "track.toggle_mute"),
                        (solo, "track.toggle_solo"),
                        (head.arm, "track.toggle_arm"),
                        (head.format, "track.set_format"),
                    ];
                    let button = buttons.iter().find(|(r, _)| r.is_some_and(|r| r.contains(p))).map(|(_, action)| *action);
                    let on_input = head.input.is_some_and(|r| r.contains(p));
                    let selected = self.session.view().selection.tracks.contains(&track);
                    // A plain press on a header that is not a button grabs it for a drag.
                    let grab = !mods.command && !mods.shift && button.is_none() && !on_input;
                    if mods.command {
                        let tracks = &mut self.session.view_mut().selection.tracks;
                        if !tracks.remove(&track) {
                            tracks.insert(track);
                        }
                        self.track_anchor = Some(track);
                    } else if mods.shift {
                        // From the track last clicked to this one, added to what is selected.
                        let from = self.track_anchor.and_then(|a| rows.iter().position(|r| r.0 == a)).unwrap_or(row);
                        let range = rows[from.min(row)..=from.max(row)].iter().map(|r| r.0);
                        self.session.view_mut().selection.tracks.extend(range);
                    } else if !selected || (button.is_none() && !grab) {
                        // A button works on all selected tracks when its track is one of them.
                        self.session.view_mut().selection.tracks = [track].into();
                        self.track_anchor = Some(track);
                    }
                    let plain = !mods.command && !mods.shift;
                    match button {
                        // Freezing is a command: it renders before it acts.
                        Some("track.toggle_freeze") if plain => self.run_command("track.toggle_freeze", Value::Null),
                        Some("track.set_format") if plain => {
                            let mono = self.session.project().track(track).is_some_and(|t| t.props.format == ChannelFormat::Mono);
                            self.act("track.set_format", json!({ "format": if mono { "stereo" } else { "mono" } }));
                        }
                        Some(action) if plain => self.act(action, Value::Null),
                        None if plain && on_input => {
                            let input = head.input.unwrap_or(Rect::NOTHING);
                            self.open_input_menu(track, pos2(input.left(), input.bottom() + 1.0));
                        }
                        _ => {}
                    }
                    if grab {
                        let name = plain && button.is_none() && head.name.contains(p);
                        self.press = Press::Header { track, at: p, moved: false, drop: None, name };
                    }
                }
            } else if self.tool == RANGE && lanes.contains(p) {
                let (anchor, edge) = self.range_anchor(p, lanes, snap);
                let before = self.session.view().range;
                self.press = Press::Range { anchor, at: p, moved: false, before, click_clears: !edge, click_toggles: false };
            } else if self.press_takes(p, lanes, snap, mods) {
            } else if let Some((x, zone)) = xhit.filter(|_| self.tool == SELECT) {
                // Both items are selected, which keeps them out of the snap points and
                // is what the crossfade actions work on.
                self.session.view_mut().selection.items = [x.earlier, x.later].into();
                self.session.view_mut().selection.comps.clear();
                self.press = Press::Crossfade { x, zone, at: p, moved: false };
            } else if let Some(hit) = &hit {
                let selected = self.session.view().selection.items.contains(&hit.item);
                let only = |app: &mut App| {
                    let selection = &mut app.session.view_mut().selection;
                    (selection.items, selection.comps) = ([hit.item].into(), BTreeSet::new());
                };
                match self.tool {
                    SELECT if mods.shift => {
                        let items = &mut self.session.view_mut().selection.items;
                        if !items.remove(&hit.item) {
                            items.insert(hit.item);
                        }
                    }
                    SELECT => {
                        let release = match (mods.command, selected) {
                            (true, true) => Release::Remove,
                            (true, false) => {
                                self.session.view_mut().selection.items.insert(hit.item);
                                Release::Keep
                            }
                            (false, selected) => {
                                if !selected {
                                    only(self);
                                }
                                Release::Only
                            }
                        };
                        if let Some(found) = self.session.project().item(hit.item) {
                            self.press = Press::Item {
                                id: hit.item,
                                zone: hit.zone,
                                at: p,
                                orig: Box::new(found.item.clone()),
                                moved: false,
                                copy: mods.alt && hit.zone == Zone::Body,
                                bent: false,
                                release,
                            };
                        }
                    }
                    SPLIT => {
                        only(self);
                        let at = self.place_near(time_at(self, p), snap, &self.snap_points(true, true));
                        self.act("item.split_at", json!({ "seconds": at }));
                    }
                    GLUE => {
                        only(self);
                        self.act("item.glue", Value::Null);
                    }
                    ERASE => {
                        only(self);
                        self.act("item.delete", Value::Null);
                    }
                    MUTE => {
                        only(self);
                        self.act("item.toggle_mute", Value::Null);
                    }
                    _ => {}
                }
            } else if let Some(CompHit { comp, .. }) = &comp_tooled {
                let selection = &mut self.session.view_mut().selection;
                (selection.comps, selection.items) = ([comp.id].into(), BTreeSet::new());
                match self.tool {
                    SPLIT => {
                        let at = self.place_near(time_at(self, p), snap, &self.snap_points(true, true));
                        self.act("item.split_at", json!({ "seconds": at }));
                    }
                    GLUE => self.act("item.glue", Value::Null),
                    ERASE => self.act("item.delete", Value::Null),
                    _ => self.act("item.toggle_mute", Value::Null),
                }
            } else if let Some(CompHit { comp, zone }) = &comp_hit {
                // A comp is selected as itself, not as its takes.
                let selection = &mut self.session.view_mut().selection;
                if mods.shift {
                    if !selection.comps.remove(&comp.id) {
                        selection.comps.insert(comp.id);
                    }
                } else {
                    let selected = selection.comps.contains(&comp.id);
                    let release = match (mods.command, selected) {
                        (true, true) => Release::Remove,
                        (true, false) => {
                            selection.comps.insert(comp.id);
                            Release::Keep
                        }
                        (false, selected) => {
                            if !selected {
                                (selection.comps, selection.items) = ([comp.id].into(), BTreeSet::new());
                            }
                            Release::Only
                        }
                    };
                    let orig = Box::new(comp_item(comp));
                    let rows = self.track_rows();
                    self.press =
                        Press::Comp { comp: comp.id, zone: *zone, at: p, orig, rows, moved: false, bent: false, release };
                }
            } else if lanes.contains(p) {
                let selection = &self.session.view().selection;
                let base = (selection.items.clone(), selection.comps.clone());
                self.press = Press::Empty { at: p, moved: false, base };
            }
        }
        if let (true, Some(p)) = (down, hover) {
            self.apply_drag(p, snap, mods.ctrl);
            self.drag_comp(p, snap);
            self.drag_crossfade(p, snap);
            self.drag_range(p, lanes, snap);
            self.drag_header(p, lanes, &rows);
            self.drag_grip(p);
            self.drag_tempo_grip(p);
            self.drag_takes(p, lanes, snap);
            self.drag_band(p, lanes, mods.shift || mods.command);
        }
        if ctrl_click {
            // Not a click of any other kind: nothing is placed, selected or edited by it
            // but what the menu does when it opens.
            self.press = Press::None;
            self.lane.forget_click();
        }
        if released {
            // A second click soon after the first on a fade's handle, or on the corner of
            // something that has a fade there, cycles the shape of that fade.
            let fade_click = match &self.press {
                Press::Item { id, zone: zone @ (Zone::FadeIn | Zone::FadeOut), moved: false, orig, .. } => {
                    let inward = *zone == Zone::FadeIn;
                    Some((FadeTarget::Item(*id), inward, if inward { orig.fade_in } else { orig.fade_out }))
                }
                Press::Comp { comp, zone: zone @ (Zone::FadeIn | Zone::FadeOut), moved: false, orig, .. } => {
                    let inward = *zone == Zone::FadeIn;
                    Some((FadeTarget::Comp(*comp), inward, if inward { orig.fade_in } else { orig.fade_out }))
                }
                _ => None,
            };
            let cycle = match (fade_click.filter(|(_, _, fade)| fade.len > 0.0), self.fade_click.take()) {
                (Some(click), Some((target, inward, at))) if (target, inward) == (click.0, click.1) && now - at < 0.5 => {
                    Some(click)
                }
                (Some((target, inward, _)), _) => {
                    self.fade_click = Some((target, inward, now));
                    None
                }
                (None, _) => None,
            };
            match std::mem::replace(&mut self.press, Press::None) {
                // A rubber band has selected what it touched as it went.
                Press::Empty { moved: true, .. } => {}
                Press::Empty { at, .. } => {
                    let at = self.place_near(time_at(self, at), snap, &self.snap_points(false, false));
                    self.act("select.none", Value::Null);
                    self.act("cursor.set", json!({ "seconds": at }));
                }
                Press::Range { moved: false, click_clears: true, .. } => self.act("range.clear", Value::Null),
                Press::Range { moved: false, click_toggles: true, .. } => self.act("range.toggle", Value::Null),
                // A click on one of several selected headers selects just that one; a drag
                // takes them all, the pressed one being one of them.
                Press::Header { track, moved: false, name, .. } => {
                    self.session.view_mut().selection.tracks = [track].into();
                    self.track_anchor = Some(track);
                    // A second click on the name soon after the first edits it. Clicks are
                    // counted at the release, so that a click and then a drag is no rename.
                    match self.header_click.take() {
                        Some((last, at)) if name && last == track && now - at < 0.5 => {
                            let text = self.session.project().track(track).map(|t| t.props.name.clone());
                            self.rename = text.map(|text| Rename { track, text: TextField::selected(text), lane: None });
                        }
                        _ if name => self.header_click = Some((track, now)),
                        _ => {}
                    }
                }
                Press::Header { moved: true, drop: None, .. } => self.header_click = None,
                Press::Header { drop: Some(drop), .. } => {
                    self.header_click = None;
                    let parent = drop.parent.map(|id| id.to_string()).unwrap_or_default();
                    self.act("track.move_to", json!({ "parent": parent, "index": drop.index }));
                }
                // A click on a take's row places the playhead, as on empty space.
                Press::Swipe { moved: false, from, .. } => self.act("cursor.set", json!({ "seconds": from })),
                // A second click on a crossfade soon after the first cycles its shape.
                Press::Crossfade { x, moved: false, .. } => match self.crossfade_click.take() {
                    Some((last, at)) if last == x.earlier && now - at < 0.5 => {
                        let shape = self.session.project().item(x.earlier).map(|found| found.item.fade_out.shape);
                        // Two shapes for a crossfade; one that came from an item's fade goes to equal-power.
                        let next = if shape == Some(FadeShape::EqualPower) { "linear" } else { "equal_power" };
                        self.act("crossfade.set_shape", json!({ "shape": next }));
                    }
                    _ => self.crossfade_click = Some((x.earlier, now)),
                },
                // A plain click on one of several selected items selects just that one.
                Press::Item { id, moved: false, release, .. } | Press::TakeMove { id, moved: false, release, .. } => {
                    let selection = &mut self.session.view_mut().selection;
                    match release {
                        Release::Only => (selection.items, selection.comps) = ([id].into(), BTreeSet::new()),
                        Release::Remove => _ = selection.items.remove(&id),
                        Release::Keep => {}
                    }
                }
                // And on a comp among other selected things, just that comp.
                Press::Comp { comp, moved: false, release, .. } => {
                    let selection = &mut self.session.view_mut().selection;
                    match release {
                        Release::Only => (selection.comps, selection.items) = ([comp].into(), BTreeSet::new()),
                        Release::Remove => _ = selection.comps.remove(&comp),
                        Release::Keep => {}
                    }
                }
                _ => {}
            }
            if let Some((target, inward, fade)) = cycle {
                let (len, shape) = (fade.len, fade.shape.next().name());
                let which = if inward { "set_fade_in" } else { "set_fade_out" };
                match target {
                    FadeTarget::Item(id) => {
                        self.session.view_mut().selection.items = [id].into();
                        self.act(&format!("item.{which}"), json!({ "seconds": len, "shape": shape }));
                    }
                    FadeTarget::Comp(comp) => {
                        self.act(&format!("comp.{which}"), json!({ "comp": comp.to_string(), "seconds": len, "shape": shape }));
                    }
                }
            }
            self.session.commit_preview();
        }
        self.lanes_pointer(ui.ctx(), lanes, over, pressed, down, released, snap, mods.alt, now);
        if let Some(p) = hover.filter(|p| (secondary || ctrl_click) && rect.contains(*p)) {
            self.open_context_menu(p, snap);
        }
        let x_zone = match &self.press {
            Press::Crossfade { zone, .. } => Some(*zone),
            _ => xhit.filter(|_| self.tool == SELECT).map(|(_, zone)| zone),
        };
        let dragged_zone = match &self.press {
            Press::Item { zone, .. } | Press::Comp { zone, .. } => Some(*zone),
            _ => None,
        };
        let lane_zone = over.filter(|_| self.tool == SELECT).and_then(|p| self.lane_zone_at(p, lanes));
        let lane_edge = lane_zone.map(|(_, zone)| zone);
        // Over the body of an item in a lane row a drag would move it.
        let take_grab = matches!(self.press, Press::TakeMove { .. })
            || (self.tool == SELECT
                && matches!(self.press, Press::None)
                && over.and_then(|p| self.lane_hit(p, lanes)).is_some_and(|(_, zone)| zone == Zone::Body));
        let active_zone = dragged_zone
            .or(hit.as_ref().filter(|_| self.tool == SELECT).map(|h| h.zone))
            .or(comp_hit.as_ref().map(|h| h.zone))
            .or(lane_edge);
        let grip = matches!(self.press, Press::Grip { .. } | Press::TempoGrip { .. })
            || (matches!(self.press, Press::None)
                && over.is_some_and(|p| self.grip_at(lanes, p).is_some() || self.tempo_grip_at(lanes, p)));
        if grip {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        } else if let Some(zone) = x_zone {
            ui.ctx().set_cursor_icon(if zone == XZone::Body { CursorIcon::Grab } else { CursorIcon::ResizeHorizontal });
        } else if take_grab {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        } else if matches!(self.press, Press::Swipe { .. })
            || (self.tool == DRAW && over.is_some_and(|p| lanes.contains(p) && self.lane_row_at(p, lanes)))
        {
            // The hand of the Draw tool, wherever a swipe can begin.
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        } else if let Some(zone) = active_zone {
            ui.ctx().set_cursor_icon(match zone {
                Zone::Body => CursorIcon::Grab,
                Zone::TrimL | Zone::TrimR => CursorIcon::ResizeHorizontal,
                Zone::FadeIn | Zone::FadeOut => CursorIcon::Crosshair,
                Zone::Gain => CursorIcon::ResizeVertical,
            });
        } else if matches!(self.press, Press::Boundary { .. })
            || ((self.tool == SELECT || self.tool == DRAW) && over.is_some_and(|p| self.boundary_at(p, lanes).is_some()))
        {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        } else if hit.is_some() && self.tool == SPLIT {
            ui.ctx().set_cursor_icon(CursorIcon::VerticalText);
        } else if over.is_some_and(|p| self.marker_at(p, lanes).is_some())
            || (matches!(self.press, Press::Range { click_clears: false, .. }) && over.is_some_and(|p| p.y < lanes.top()))
        {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        } else if self.tool == RANGE && over.is_some_and(|p| lanes.contains(p) || (p.y < lanes.top() && p.x >= lanes.left())) {
            let on_edge = over.is_some_and(|p| self.range_anchor(p, lanes, snap).1);
            let grabbing = matches!(self.press, Press::Range { click_clears: false, .. });
            ui.ctx().set_cursor_icon(if on_edge || grabbing { CursorIcon::ResizeHorizontal } else { CursorIcon::Crosshair });
        }

        // ---- drawing: nothing below changes any state -----------------------------
        let app = &*self;
        let project = app.session.project();
        let selection = &app.session.view().selection;
        let (pps, scroll_t) = (app.pps, app.scroll_t);
        let to_x = |t: f64| lanes.left() + ((t - scroll_t) * pps) as f32;
        let t_left = scroll_t;
        let t_right = scroll_t + lanes.width() as f64 / pps;
        let tempo = app.tempo();
        let first_bar = tempo.bar_at_secs(t_left.max(0.0)) as u32;
        let bar = tempo.bar_start_secs(first_bar + 1) - tempo.bar_start_secs(first_bar);

        painter.rect_filled(rect, 0.0, app.theme.bg);
        painter.rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), lanes.top())), 0.0, app.theme.panel);
        // Bars per numbered line.
        let mut step = 1;
        while step as f64 * bar * pps < 70.0 {
            step *= 2;
        }
        let lane_clip = painter.with_clip_rect(lanes);
        let ruler_clip =
            painter.with_clip_rect(Rect::from_min_max(pos2(lanes.left(), rect.top()), pos2(rect.right(), lanes.top())));
        let head_clip =
            painter.with_clip_rect(Rect::from_min_max(pos2(rect.left(), lanes.top()), pos2(lanes.left(), rect.bottom())));
        // The rows' backgrounds go down before the grid, which would otherwise be hidden by
        // them. The empty row under a track's takes keeps the plain background.
        let geometry = app.track_rows();
        for place in &geometry {
            let top = lanes.top() + place.top - app.scroll_y;
            let fill = |y0: f32, y1: f32| {
                if y1 >= lanes.top() && y0 <= lanes.bottom() {
                    let r = Rect::from_min_max(pos2(lanes.left(), y0), pos2(lanes.right(), y1 - 1.0));
                    lane_clip.rect_filled(r, 0.0, app.theme.lane);
                }
            };
            fill(top, top + place.h);
            for n in 0..place.lanes.len() {
                let y = top + place.h + n as f32 * place.sub;
                fill(y, y + place.sub);
            }
        }
        let font = FontId::monospace(10.0);
        let mut n = first_bar / step * step;
        let mut t = tempo.bar_start_secs(n);
        while t < t_right {
            let x = to_x(t).round();
            lane_clip.line_segment([pos2(x, lanes.top()), pos2(x, lanes.bottom())], Stroke::new(1.0, app.theme.bar_line));
            ruler_clip.text(pos2(x + 4.0, rect.top() + 8.0), Align2::LEFT_TOP, format!("{}", n + 1), font.clone(), app.theme.dim);
            n += step;
            t = tempo.bar_start_secs(n);
        }
        // The grid starts again at every bar line, as `place` does.
        let grid = app.snap_grid();
        if grid < tempo.signature_at_bar(first_bar).bar_beats() * step as f64 {
            let mut n = first_bar;
            'bars: loop {
                let (start, len) = (tempo.beat_of_bar(n), tempo.signature_at_bar(n).bar_beats());
                let mut k = 0.0;
                while k < len - 1e-9 {
                    let t = tempo.secs_at(start + k);
                    if t >= t_right {
                        break 'bars;
                    }
                    let x = to_x(t).round();
                    lane_clip
                        .line_segment([pos2(x, lanes.top()), pos2(x, lanes.bottom())], Stroke::new(1.0, app.theme.beat_line));
                    k += grid;
                }
                n += 1;
            }
        }

        let mut mesh = Mesh::default();
        let mut hot: Option<(Rect, Item)> = None;
        // The fades to draw over the waveforms: where, what, and which handle is lit.
        let mut fades: Vec<(Rect, [Fade; 2], [bool; 2])> = Vec::new();
        // The comps' fades as they show over their takes' rows, faintly: where the one in
        // the top row shows. The rectangle is of a take row, the flags those shown there.
        let mut take_fades: Vec<(Rect, [Fade; 2], [bool; 2])> = Vec::new();
        // The names of items, drawn after the waveforms so that no waveform covers them:
        // the item's rect to clip to, where the text starts, the text, its colour and the
        // item's own colour to put behind it.
        let mut names: Vec<(Rect, Pos2, String, Color32, Color32)> = Vec::new();
        let canvas = Canvas { lanes, lane_clip: &lane_clip, head_clip: &head_clip };
        for (row, ((track_id, depth), place)) in rows.iter().zip(&geometry).enumerate() {
            let Some(track) = project.track(*track_id) else { continue };
            let props = &track.props;
            let colour = props.colour.map_or(app.theme.tracks[row % app.theme.tracks.len()], |c| [c.0, c.1, c.2]);
            let y0 = lanes.top() + place.top - app.scroll_y;
            let track_h = place.h;
            let y1 = y0 + track_h;
            if y0 + place.total() < lanes.top() || y0 > lanes.bottom() {
                continue;
            }
            let track_selected = selection.tracks.contains(track_id);
            let head = if track_selected { app.theme.selected } else { app.theme.panel };
            // What an unlit button is filled with: the line colour is the selected header's own.
            let quiet = if track_selected { app.theme.bg } else { app.theme.line };
            head_clip.rect_filled(Rect::from_min_max(pos2(rect.left(), y0), pos2(lanes.left() - 1.0, y1 - 1.0)), 0.0, head);
            let indent = rect.left() + 8.0 + *depth as f32 * 12.0;
            head_clip.rect_filled(
                Rect::from_min_max(pos2(indent, y0 + 4.0), pos2(indent + 4.0, y1 - 5.0)),
                2.0,
                tint(colour, 1.0, app.theme.bg),
            );
            let layout = app.header_layout(lanes, place);
            if !track.children.is_empty() {
                // Right when folded, down when open.
                let c = layout.triangle.center();
                let points = match app.session.view().folded.contains(track_id) {
                    true => vec![pos2(c.x - 2.5, c.y - 4.0), pos2(c.x - 2.5, c.y + 4.0), pos2(c.x + 3.5, c.y)],
                    false => vec![pos2(c.x - 4.0, c.y - 2.5), pos2(c.x + 4.0, c.y - 2.5), pos2(c.x, c.y + 3.5)],
                };
                head_clip.add(Shape::convex_polygon(points, app.theme.dim, Stroke::NONE));
            }
            let name = layout.name;
            match app.rename.as_ref().filter(|r| r.track == *track_id && r.lane.is_none()) {
                Some(rename) => {
                    let field = Rect::from_center_size(name.center(), egui::vec2(name.width(), (name.height() - 8.0).min(18.0)));
                    head_clip.rect_filled(field, 3.0, app.theme.bg);
                    head_clip.rect_stroke(field, 3.0, Stroke::new(1.0, app.theme.accent), egui::StrokeKind::Inside);
                    rename.text.paint(
                        &head_clip.with_clip_rect(field),
                        pos2(field.left() + 4.0, field.center().y),
                        FontId::proportional(12.0),
                        app.theme.text,
                        app.theme.accent,
                        app.theme.selection(),
                    );
                }
                None => {
                    // A name too long for the room before the buttons ends in "…".
                    let colour = if props.mute { app.theme.dim } else { app.theme.text };
                    let mut job =
                        egui::text::LayoutJob::simple_singleline(props.name.clone(), FontId::proportional(12.0), colour);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(name.width());
                    let galley = head_clip.layout_job(job);
                    let at = pos2(name.left(), name.center().y - galley.size().y * 0.5);
                    head_clip.galley(at, galley, colour);
                }
            }
            let small = FontId::proportional(10.0);
            if let Some(buttons) = layout.buttons {
                let states = [("M", props.mute, app.theme.muted), ("S", props.solo, app.theme.solo)];
                let arm = layout.arm.map(|r| (r, ("R", props.armed, app.theme.armed)));
                for (button, (label, on, lit)) in buttons.into_iter().zip(states).chain(arm) {
                    head_clip.rect_filled(button, 3.0, if on { lit } else { quiet });
                    let ink = if on { app.theme.bg } else { app.theme.dim };
                    head_clip.text(button.center(), Align2::CENTER_CENTER, label, small.clone(), ink);
                }
                if let (Some(reading), true) = (app.meter(*track_id), layout.meter.height() > 14.0) {
                    draw_meter(&head_clip, layout.meter, &reading, &app.theme);
                }
            }
            // Line 2. The input the track records from; a click on it opens the menu of inputs.
            if let Some(label) = layout.input {
                let open = app.input_menu.as_ref().is_some_and(|m| m.track == *track_id);
                let colour = if open {
                    app.theme.accent
                } else if props.armed {
                    app.theme.text
                } else {
                    app.theme.dim
                };
                head_clip.rect_stroke(label, 3.0, Stroke::new(1.0, quiet), egui::StrokeKind::Inside);
                let text = input_name(props.input.unwrap_or(DEFAULT_INPUT));
                head_clip.text(label.center(), Align2::CENTER_CENTER, text, small.clone(), colour);
            }
            if let Some(button) = layout.freeze {
                app.draw_freeze_button(&head_clip, button, *track_id, quiet);
            }
            // As on the mixer strip: mono in the text's colour; stereo, what most tracks are, quiet.
            if let Some(format) = layout.format {
                let mono = props.format == ChannelFormat::Mono;
                let (word, ink) = if mono { ("mono", app.theme.text) } else { ("stereo", app.theme.faint) };
                head_clip.text(pos2(format.left() + 1.0, format.center().y), Align2::LEFT_CENTER, word, small.clone(), ink);
            }

            app.draw_disclosure(&canvas, track, place, layout.takes);
            // With takes, the row shows what plays: the pieces the engine plays, over the
            // comps they are cut from, each drawn as one item.
            let main = track.lanes[0].id;
            let shown: Vec<(Item, Option<Envelope>, bool)> = match track.has_takes() {
                true => track.pieces(None).into_iter().map(|piece| (piece.item, piece.outer, piece.lane == main)).collect(),
                false => track.items().map(|item| (item.clone(), None, false)).collect(),
            };
            let mut outlines = Vec::new();
            for comp in if track.has_takes() { &track.comps[..] } else { &[] } {
                if comp.end <= t_left || comp.start >= t_right {
                    continue;
                }
                let r = Rect::from_min_max(pos2(to_x(comp.start), y0 + 2.0), pos2(to_x(comp.end) - 1.0, y1 - 3.0));
                let selected = selection.comps.contains(&comp.id);
                let strength = if props.mute { 0.4 } else { 1.0 };
                lane_clip.rect_filled(r, 4.0, tint(colour, if selected { 0.30 } else { 0.12 } * strength, app.theme.lane));
                if selected {
                    outlines.push(r);
                }
                let pointed = comp_hit.as_ref().is_some_and(|h| h.comp.id == comp.id);
                let held = matches!(&app.press, Press::Comp { comp: held, .. } if *held == comp.id);
                if pointed || held {
                    hot = Some((r, comp_item(comp)));
                }
                let zone = match &app.press {
                    Press::Comp { zone, .. } if held => Some(*zone),
                    _ => comp_hit.as_ref().filter(|_| pointed).map(|h| h.zone),
                };
                let lit = [zone == Some(Zone::FadeIn), zone == Some(Zone::FadeOut)];
                let pair = [comp.fade_in, comp.fade_out];
                fades.push((r, pair, lit));
                let shown = app.fades_shown(r, pair, lit, hover);
                if shown.iter().any(|s| *s) {
                    for n in 1..place.lanes.len() {
                        let top = y0 + place.h + n as f32 * place.sub;
                        let row = Rect::from_min_max(pos2(r.left(), top + 2.0), pos2(r.right(), top + place.sub - 3.0));
                        take_fades.push((row, pair, shown));
                    }
                }
            }
            let frozen = props.freeze.is_some() && !app.freezes.live.contains_key(track_id);
            for (item, outer, loose) in &shown {
                if item.end() <= t_left || item.start >= t_right {
                    continue;
                }
                let quiet = props.mute || item.mute;
                let strength = if quiet { 0.4 } else { 1.0 };
                // A take is shown selected in its lane row; here only its comp is.
                let selected = selection.items.contains(&item.id) && (*loose || !track.has_takes());
                let x0 = to_x(item.start);
                let x1 = to_x(item.end());
                let r = Rect::from_min_max(pos2(x0, y0 + 2.0), pos2(x1 - 1.0, y1 - 3.0));
                let body = tint(colour, if selected { 0.42 } else { 0.24 } * strength, app.theme.lane);
                lane_clip.rect_filled(r, 4.0, body);
                // Offline (S-7): hatched, so it never reads as an edit that left silence.
                let offline = item.source().is_some_and(|s| app.is_offline(s));
                if offline {
                    let warn = app.theme.clip.gamma_multiply(0.55 * strength);
                    crate::mediapanel::hatch(&lane_clip, r.shrink(1.0), warn);
                    lane_clip.rect_stroke(
                        r,
                        4.0,
                        Stroke::new(1.0, app.theme.clip.gamma_multiply(strength)),
                        egui::StrokeKind::Inside,
                    );
                }
                // Frozen (T-7): edged in frost; what plays is the file, and edits are refused.
                if frozen {
                    let frost = app.theme.frozen.gamma_multiply(strength);
                    lane_clip.rect_stroke(r, 4.0, Stroke::new(1.5, frost), egui::StrokeKind::Inside);
                }
                if hit.as_ref().is_some_and(|h| h.item == item.id)
                    || matches!(&app.press, Press::Item { id, .. } if *id == item.id)
                {
                    // An item of the main lane among takes is shown where it is heard, but
                    // its handles are those of the whole item.
                    let whole = track.lanes[0].items.iter().find(|i| i.id == item.id).filter(|_| *loose);
                    hot = Some(match whole {
                        Some(whole) => (
                            Rect::from_min_max(pos2(to_x(whole.start), r.top()), pos2(to_x(whole.end()) - 1.0, r.bottom())),
                            whole.clone(),
                        ),
                        None => (r, item.clone()),
                    });
                }
                if !track.has_takes() || *loose {
                    // Fades are the whole item's, also where a comp's takes cover part of it.
                    let whole = track.lanes[0].items.iter().find(|i| i.id == item.id).unwrap_or(item);
                    let wr = Rect::from_min_max(pos2(to_x(whole.start), r.top()), pos2(to_x(whole.end()) - 1.0, r.bottom()));
                    let zone = match &app.press {
                        Press::Item { id, zone, .. } if *id == item.id => Some(*zone),
                        _ => hit.as_ref().filter(|h| h.item == item.id && app.tool == SELECT).map(|h| h.zone),
                    };
                    if !(track.has_takes() && fades.iter().any(|(fr, ..)| *fr == wr)) {
                        fades.push((
                            wr,
                            [whole.fade_in, whole.fade_out],
                            [zone == Some(Zone::FadeIn), zone == Some(Zone::FadeOut)],
                        ));
                    }
                }

                // Waveform: one min/max column per point, emitted as a triangle strip
                // into a single mesh for the whole frame.
                let audio = match &item.content {
                    Content::Audio { source, offset } => app.media.get(*source).zip(app.peaks.get(source)).map(|a| (a, *offset)),
                    // A tick per click, tall for accents, where the clicks are heard.
                    Content::Click(pattern) => {
                        let (from, to) = (item.start.max(t_left), item.end().min(t_right));
                        let room = ((to - from) * pps / 3.0) as usize;
                        let (ticks, tall) = thin_clicks(pattern.clicks(&tempo, from, to), room);
                        let wave = app.theme.wave(tint(colour, strength, app.theme.lane));
                        let (cy, half) = (r.center().y, r.height() * 0.5 - 2.0);
                        // A silent click (M-5) is a gap, as it is heard.
                        for tick in ticks.into_iter().filter(|t| t.level > 0.0) {
                            let x = to_x(tick.secs);
                            let h = half * if tick.accent || tall { 1.0 } else { 0.25 + 0.5 * tick.level as f32 };
                            lane_clip.line_segment([pos2(x, cy - h), pos2(x, cy + h)], Stroke::new(1.0, wave));
                        }
                        None
                    }
                };
                if audio.is_some() {
                    let wave = app.theme.wave(tint(colour, strength, app.theme.lane));
                    let span = (x0.max(lanes.left()).floor(), (x1 - 1.0).min(lanes.right()));
                    app.draw_wave(&mut mesh, item, outer.as_ref(), r, span, wave);
                }

                if r.width() > 48.0 && track_h > 30.0 {
                    let stem = || {
                        item.source()
                            .and_then(|id| project.source(id))
                            .and_then(|s| Path::new(&s.path).file_stem().map(|n| n.to_string_lossy().to_string()))
                    };
                    let label = item.name.clone().or_else(stem).unwrap_or_default();
                    let label = if offline { format!("{label} · offline") } else { label };
                    let label = if frozen { format!("{label} · frozen") } else { label };
                    let at = pos2(x0.max(lanes.left()) + 5.0, r.top() + 2.0);
                    names.push((r, at, label, if quiet { app.theme.dim } else { app.theme.text }, body));
                }
                if selected && *loose {
                    // Outlined all round, so that it reads as an item of its own beside the comps.
                    lane_clip.rect_stroke(r, 4.0, Stroke::new(1.0, app.theme.accent), egui::StrokeKind::Inside);
                } else if selected {
                    for y in [r.top(), r.bottom()] {
                        lane_clip.line_segment([pos2(r.left(), y), pos2(r.right(), y)], Stroke::new(1.0, app.theme.accent));
                    }
                }
            }
            for r in outlines {
                lane_clip.rect_stroke(r, 4.0, Stroke::new(1.0, app.theme.accent), egui::StrokeKind::Inside);
            }
            if !track.has_takes() {
                for x in track.main_lane().crossfades() {
                    app.draw_crossfade(
                        &lane_clip,
                        track,
                        &x,
                        (to_x(x.start), to_x(x.end)),
                        (y0 + 2.0, y1 - 3.0),
                        hover,
                        lanes,
                        &rows,
                    );
                }
            }
            // What is being recorded on this track, growing with the playhead.
            if let Some((from, until)) = app.recording_span(*track_id) {
                let x0 = to_x(from);
                let r = Rect::from_min_max(pos2(x0, y0 + 2.0), pos2(to_x(until).max(x0 + 1.0), y1 - 3.0));
                lane_clip.rect_filled(
                    r,
                    4.0,
                    tint([app.theme.armed.r(), app.theme.armed.g(), app.theme.armed.b()], 0.5, app.theme.lane),
                );
            }
            // Its waveform so far, in the style of an item's; kept over the new item's place
            // until the item has peaks of its own.
            for wave in app.live.iter().filter(|w| w.track == *track_id) {
                let span = wave.ended().or_else(|| app.recording_span(*track_id));
                let Some((from, until)) = span else { continue };
                let x0 = to_x(from);
                let r = Rect::from_min_max(pos2(x0, y0 + 2.0), pos2(to_x(until).max(x0 + 1.0), y1 - 3.0));
                let ink = app.theme.wave(tint(colour, 1.0, app.theme.lane));
                app.draw_live_wave(&mut mesh, wave, r, (x0.max(lanes.left()).floor(), r.right().min(lanes.right())), ink, from);
            }
            if track.has_takes() {
                app.draw_boundaries(&canvas, track, y0, hover);
            }
            app.draw_take_rows(&canvas, &mut mesh, &mut hot, lane_zone.map(|(id, _)| id), track, place, y0, colour);
        }
        lane_clip.add(Shape::mesh(mesh));
        for (r, at, label, colour, body) in names {
            // On a backing of the item's colour, so the name reads over a loud waveform.
            let clip = lane_clip.with_clip_rect(r);
            let galley = clip.layout_no_wrap(label, FontId::proportional(10.0), colour);
            let backing = Rect::from_min_size(at, galley.size()).expand2(egui::vec2(3.0, 1.0));
            clip.rect_filled(backing, 2.0, body.gamma_multiply(0.85));
            clip.galley(at, galley, colour);
        }
        for (r, pair, lit) in fades {
            app.draw_fades(&lane_clip, r, pair, lit, hover, (lanes.left(), lanes.right()));
        }
        // Over the take rows the curves are fainter and have no handle: they are the comp's.
        for (r, pair, shown) in take_fades {
            app.draw_fade_curves(&lane_clip, r, pair, shown, [false; 2], (lanes.left(), lanes.right()), 0.4);
        }
        // The range: a quiet band over the lanes, and in the ruler a band between two
        // markers that point inward, each with its position when there is room.
        app.draw_range(&painter, &lane_clip, rect, lanes);
        if rows.is_empty() {
            painter.text(
                lanes.center(),
                Align2::CENTER_CENTER,
                "Drop audio files here",
                FontId::proportional(15.0),
                app.theme.faint,
            );
        }

        // The smart zone under the pointer lights up before the click; during a gain
        // drag the level is shown.
        if let (Some((r, item)), Some(zone), true) = (&hot, active_zone, app.tool == SELECT) {
            let y0 = r.top();
            if let Some(lit) = zone_rect(zone, *r) {
                lane_clip.rect_filled(lit, 2.0, app.theme.lit);
            }
            if dragged_zone == Some(Zone::Gain) {
                lane_clip.text(
                    pos2(r.center().x, y0 + 12.0),
                    Align2::CENTER_TOP,
                    format!("{:+.1} dB", item.gain_db),
                    FontId::monospace(11.0),
                    app.theme.text,
                );
            }
        }

        // The rubber band, in the accent with a faint fill.
        if let (Press::Empty { at, moved: true, .. }, Some(p), true) = (&app.press, hover, app.tool == SELECT) {
            let band = Rect::from_two_pos(*at, p).intersect(lanes);
            lane_clip.rect_filled(band, 0.0, app.theme.accent.gamma_multiply(0.12));
            lane_clip.rect_stroke(band, 0.0, Stroke::new(1.0, app.theme.accent), egui::StrokeKind::Inside);
        }

        app.draw_lanes(&painter, rect, lanes);
        app.draw_header_drop(&painter, lanes);

        let px = to_x(app.cursor()).round();
        if px >= lanes.left() {
            painter.line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(1.0, app.theme.accent));
            painter.add(Shape::convex_polygon(
                vec![pos2(px - 5.0, rect.top()), pos2(px + 6.0, rect.top()), pos2(px + 0.5, rect.top() + 9.0)],
                app.theme.accent,
                Stroke::NONE,
            ));
        }
        painter.line_segment(
            [pos2(lanes.left() - 1.0, rect.top()), pos2(lanes.left() - 1.0, rect.bottom())],
            Stroke::new(1.0, app.theme.line),
        );
        painter.line_segment([pos2(rect.left(), lanes.top()), pos2(rect.right(), lanes.top())], Stroke::new(1.0, app.theme.line));

        // The menu of inputs, over everything else.
        let menu = app.input_menu_rows(rect);
        if let (Some(open), Some((first, _)), Some((last, _))) = (&app.input_menu, menu.first(), menu.last()) {
            let current = project.track(open.track).map(|t| t.props.input.unwrap_or(DEFAULT_INPUT));
            let frame = Rect::from_min_max(first.min, last.max).expand(3.0);
            painter.rect_filled(frame, 5.0, app.theme.panel);
            painter.rect_stroke(frame, 5.0, Stroke::new(1.0, app.theme.line), egui::StrokeKind::Outside);
            for (row, input) in &menu {
                if hover.is_some_and(|p| row.contains(p)) {
                    painter.rect_filled(*row, 3.0, app.theme.line);
                }
                let name = match input.count {
                    1 => format!("Input {}", input.first),
                    n => format!("Inputs {}–{} (stereo)", input.first, input.first + n - 1),
                };
                let colour = if current == Some(*input) { app.theme.accent } else { app.theme.text };
                painter.text(
                    pos2(row.left() + 8.0, row.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::proportional(11.0),
                    colour,
                );
            }
        }
    }
}

/// Below this height a band of a multi-channel waveform is not readable.
const MIN_BAND_H: f32 = 12.0;

/// How many bands a waveform of `channels` channels is drawn in within a row `height` high,
/// and how high each is: one per channel, or one merged waveform over the full height for
/// a mono source or a row too low for readable bands.
fn bands(height: f32, channels: usize) -> (usize, f32) {
    if channels >= 2 && height / channels as f32 >= MIN_BAND_H { (channels, height / channels as f32) } else { (1, height) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use moody_model::ClickPattern;

    fn ticks(subdivision: u32, seconds: f64) -> Vec<moody_model::Click> {
        ClickPattern { subdivision, ..Default::default() }.clicks(&TempoMap::default(), 0.0, seconds)
    }

    #[test]
    fn dense_clicks_are_thinned_to_beats_then_bar_starts_then_every_nth_bar() {
        // 120 bpm in 4/4: a beat is half a second, a bar two.
        let all = ticks(4, 64.0);
        assert_eq!(all.len(), 512);
        assert_eq!(thin_clicks(all.clone(), 512).0.len(), 512, "all of them when they fit");
        let (beats, tall) = thin_clicks(all.clone(), 130);
        assert_eq!((beats.len(), tall, beats.iter().all(|t| t.beat)), (128, false, true), "the subdivisions go first");
        let (bars, tall) = thin_clicks(all.clone(), 40);
        assert_eq!((bars.len(), tall, bars.iter().all(|t| t.downbeat)), (32, false, true), "then only the bar starts");
        let (some, tall) = thin_clicks(all.clone(), 8);
        let numbers: Vec<u32> = some.iter().map(|t| t.bar).collect();
        assert_eq!((numbers, tall), ([0, 4, 8, 12, 16, 20, 24, 28].to_vec(), true), "then every 4th bar");
        // However little room there is, something shows.
        assert_eq!(thin_clicks(all, 1).0.iter().map(|t| t.bar).collect::<Vec<_>>(), [0]);
    }
}
