//! The track headers: where their parts are (`HeaderLayout`), what a press on them does,
//! dragging them to move tracks and their lower edge to set a track's height, and drawing
//! them.

use super::draw::{Paint, TrackRow};
use super::{Frame, GRIP, HEADER_W, Press};
use crate::app::{App, DEFAULT_INPUT, MAX_TRACK_H, MIN_TRACK_H, Rename};
use crate::field::TextField;
use crate::gestures::SHIFT;
use crate::gestures::{Kind, Place, headers};
use crate::kit::button::Chip;
use crate::kit::{self, State};
use crate::pointer::Pointer;
use crate::takes::Row;
use crate::theme::tint;
use eframe::egui::{self, FontId, Pos2, Rect, Stroke, pos2};
use moody_model::{AutoMode, AutoOwner, AutoTarget, ChannelFormat, Input, Parent, TrackId, TrackSlot};
use serde_json::{Value, json};

/// How far a header's colour bar steps in for each level of folders: a track inside a
/// folder has its bar 10 points in from the folder's, which stands at the header's edge.
const BAR_STEP: f32 = 10.0;

/// The colour bar's width.
const BAR_W: f32 = 4.0;

/// The x of the colour bar of a header that begins at `left`, for a track `depth` down.
fn bar_x(left: f32, depth: usize) -> f32 {
    left + depth as f32 * BAR_STEP
}

/// What the meter at the right edge of a header takes: two bars of 3 points, a point
/// between, and some air before the buttons and the edge.
const METER_ROOM: f32 = 5.0;

/// The meter strip of a header whose row spans `y0..y1` and ends at `right`: clear of the
/// grip at the lower edge, with the clip mark in its top three points.
fn meter_strip(right: f32, y0: f32, y1: f32) -> Rect {
    Rect::from_min_max(pos2(right - 10.0, y0 + 4.0), pos2(right - 3.0, y1 - GRIP - 3.0))
}

/// Where the parts of a track's header are. Line 1 holds the fold triangle, the name, on a
/// folder the switch that has its tracks edited as one, the mute, solo and record-arm
/// buttons and, at the right edge over the whole row, the meter.
/// In a row of `TWO_LINES` or more a second line under the name holds the input, the freeze
/// button, the pan and the channel format, laid left to right, and the takes control under
/// the buttons; what does not fit before the meter is left out. A click track records nothing,
/// so it has no record-arm button and no input; the rest stay where they are on any track.
/// Drawing, pressing and the tests all go by this, so they cannot drift apart.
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
    /// On a folder, left of mute: whether the tracks inside it are edited as one (D-7).
    pub as_one: Option<Rect>,
    /// Mute and solo, when the row is tall enough for buttons.
    pub buttons: Option<[Rect; 2]>,
    /// Record-arm, right of solo, on a track that can record.
    pub arm: Option<Rect>,
    pub meter: Rect,
    /// Line 2: the input the track records from, which opens the menu of inputs.
    pub input: Option<Rect>,
    pub freeze: Option<Rect>,
    /// On a track with an instrument plug-in: opens the instrument's window.
    pub instrument: Option<Rect>,
    /// The chip that counts the track's fx and opens their list (`fxlist.rs`); none on a
    /// click track.
    pub fx: Option<Rect>,
    /// The pan, as on the mixer strip in small: dragged sideways, a double click centres it.
    pub pan: Option<Rect>,
    /// The channel format as a sign, one circle or two; a click switches it.
    pub format: Option<Rect>,
    /// Mix's volume: the strip's fader on its side, dragged sideways; a double click puts it
    /// back to 0 dB.
    pub volume: Option<Rect>,
    /// Mix's sends: a chip that counts them; a click shows the track's path in the mixer.
    pub sends: Option<Rect>,
    /// Mix's output, on a track at the top of the tree: where it goes, the master or
    /// outputs of its own; a click asks in the palette.
    pub output: Option<Rect>,
    /// How the track plays its automation (off, read, touch, latch), when it has lanes; a
    /// click steps on to the next (X-7).
    pub automation: Option<Rect>,
    /// The control that shows and hides a track's take lanes, when it has takes.
    pub takes: Option<Rect>,
    /// After the name, the pins of the conversations on the track (`comments.rs`), when
    /// it has any: the name gives way to them.
    pub comments: Option<Rect>,
}

impl HeaderLayout {
    /// The place of the table of gestures at `p` in this header, in the order a press is
    /// given out: the takes control, which is not in this list, is asked before.
    fn place_at(&self, p: Pos2) -> Place {
        let on = |r: Option<Rect>| r.is_some_and(|r| r.contains(p));
        let [mute, solo] = self.buttons.map_or([None; 2], |b| b.map(Some));
        let parts = [
            (self.pan, headers::PAN),
            (self.volume, headers::VOLUME),
            (self.sends, headers::SENDS),
            (self.output, headers::OUTPUT),
            (self.freeze, headers::FREEZE),
            (self.instrument, headers::INSTRUMENT),
            (self.fx, headers::FX_CHIP),
            (self.as_one, headers::AS_ONE),
            (mute, headers::MUTE),
            (solo, headers::SOLO),
            (self.arm, headers::ARM),
            (self.format, headers::FORMAT),
            (self.automation, headers::AUTO_MODE),
            (self.input, headers::INPUT),
            (Some(self.name), headers::NAME),
        ];
        parts.into_iter().find(|(r, _)| on(*r)).map_or(headers::BACKGROUND, |(_, place)| place)
    }
}

/// The height from which a track's header has its second line: two lines of 16 points, 4
/// apart, 3 clear of the top and of the grip at the lower edge.
pub(crate) const TWO_LINES: f32 = 46.0;
const BUTTON: egui::Vec2 = egui::vec2(18.0, 16.0);
const INPUT_W: f32 = 44.0;
/// The pan's knob with its position beside it, and its ring alone where the line is short.
const PAN_W: f32 = kit::knob::Knob::Header.width();
const PAN_RING_W: f32 = kit::knob::Knob::Header.ring() + 2.0;
/// Not an action: the chip's press opens the list of the track's fx.
const FX_LIST: &str = "the fx list";
/// The fx chip: "fx" and how many. As wide as leaves the pan and the format their room
/// after it in a header of a track at the top of the tree.
const FX_W: f32 = 20.0;
/// How far the pointer goes from hard left to hard right: the length of the groove on a
/// mixer strip, so that the pan moves under the hand as it does there.
/// Room for the format's sign: one circle for mono, two through each other for stereo.
const FORMAT_W: f32 = 16.0;
const TAKES_W: f32 = 30.0;
/// Room for "touch" and "latch", in the 10-point type they are drawn in.
const AUTO_W: f32 = 30.0;
/// Mix's sends chip, as the fx chip: the path icon and "2", or "+" while there are none.
const SENDS_W: f32 = 24.0;
/// Mix's output: "→ Master", or the outputs of its own.
const OUTPUT_W: f32 = 44.0;
/// How much wider the output grows where the line has room.
const OUTPUT_GROWS: f32 = 32.0;

/// The pieces a header shows (the design page, section `headers`): one of three sets, the
/// setting `headers`, which a layout holds too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeaderSet {
    /// What a track is connected to: the input, freeze, the instrument, fx, pan, format.
    #[default]
    Record,
    /// How it sounds: the instrument, fx and pan, without the input, freeze or format.
    Mix,
    /// One line, M, S and R alone, for many low rows.
    Compact,
}

impl HeaderSet {
    pub const ALL: [HeaderSet; 3] = [HeaderSet::Record, HeaderSet::Mix, HeaderSet::Compact];

    /// As the setting and the layouts file write it.
    pub fn name(self) -> &'static str {
        match self {
            HeaderSet::Record => "record",
            HeaderSet::Mix => "mix",
            HeaderSet::Compact => "compact",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            HeaderSet::Record => "Record",
            HeaderSet::Mix => "Mix",
            HeaderSet::Compact => "Compact",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|set| set.name() == name)
    }
}

/// The layout of the header of a row spanning `y0..y0 + h` whose header ends at `right`,
/// at `depth` in the tree. `folder` says whether it has tracks inside, `takes` whether the
/// track has takes, `records` whether it can record (it is not a click track), `autos`
/// whether it has automation lanes, `instrument` whether its chain has an instrument
/// plug-in.
#[allow(clippy::too_many_arguments)]
fn header_layout(
    track: TrackId,
    right: f32,
    y0: f32,
    h: f32,
    depth: usize,
    folder: bool,
    takes: bool,
    records: bool,
    autos: bool,
    instrument: bool,
    set: HeaderSet,
) -> HeaderLayout {
    let left = right + 1.0 - HEADER_W;
    let y1 = y0 + h - 1.0;
    // Compact keeps to one line however tall the row is: a set never changes a height.
    let two_lines = h >= TWO_LINES && set != HeaderSet::Compact;
    // The two lines sit together in the middle of the row above the grip.
    let middle = y0 + (h - GRIP) * 0.5;
    let cy = if two_lines { middle - 10.0 } else { (y0 + y1) * 0.5 };
    let indent = left + 8.0 + depth as f32 * 12.0;
    let triangle = Rect::from_center_size(pos2(indent + 11.0, cy), egui::vec2(14.0, 20.0));
    let at = |x: f32, cy: f32| Rect::from_center_size(pos2(right - METER_ROOM - 18.0 - x, cy), BUTTON);
    let buttons = (h >= 20.0).then(|| [at(44.0, cy), at(22.0, cy)]);
    let arm = buttons.filter(|_| records).map(|_| at(0.0, cy));
    let as_one = buttons.filter(|_| folder && set != HeaderSet::Compact).map(|_| at(66.0, cy));
    let name_left = indent + 18.0;
    let name_right = as_one.or(buttons.map(|b| b[0])).map_or(right - 7.0, |b| b.left() - 4.0);
    let (top, bottom) = if two_lines { (cy - 11.0, cy + 11.0) } else { (y0, y1) };
    let name = Rect::from_min_max(pos2(name_left, top), pos2(name_right.max(name_left), bottom));
    let meter = meter_strip(right, y0, y1);
    let mut layout = HeaderLayout {
        track,
        rect: Rect::from_min_max(pos2(left, y0), pos2(right, y1)),
        two_lines,
        triangle,
        name,
        as_one,
        buttons,
        arm,
        meter,
        input: None,
        freeze: None,
        instrument: None,
        fx: None,
        pan: None,
        format: None,
        volume: None,
        sends: None,
        output: None,
        automation: None,
        takes: None,
        comments: None,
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
    let x = std::cell::Cell::new(name_left);
    let place = |w: f32| {
        let r = Rect::from_min_max(pos2(x.get(), cy - BUTTON.y * 0.5), pos2(x.get() + w, cy + BUTTON.y * 0.5));
        x.set(r.right() + 4.0);
        (r.right() <= end).then_some(r)
    };
    // A click track keeps the input's room empty, so that F and the pan line up.
    // Mix leaves out what a track is connected to; it starts with what it sounds through.
    let record = set == HeaderSet::Record;
    if record {
        layout.input = place(INPUT_W).filter(|_| records);
        layout.freeze = place(BUTTON.x);
    }
    if instrument {
        layout.instrument = place(BUTTON.x);
    }
    if set == HeaderSet::Mix {
        mix_line(&mut layout, &place, x.get(), end, records, autos, depth == 0);
        return layout;
    }
    // Then the fx chip, the pan, the format and the automation mode. Where they do not all
    // fit, the format, which is set once (and is in the Track menu), goes first; then the
    // chip, whose list the mixer has too; then the pan's text, its ring staying; then the
    // pan; the mode, used while playing, stays longest.
    let fits = |widths: &[f32]| x.get() + widths.iter().map(|w| w + 4.0).sum::<f32>() - 4.0 <= end;
    let mode: &[f32] = if autos { &[AUTO_W] } else { &[] };
    let all = |first: &[f32]| fits(&[first, mode].concat());
    // The chip goes before the pan does; where not even the ring has room, the chip takes
    // what is left before the mode.
    // A click track keeps its room empty, as the input's.
    if all(&[FX_W, PAN_W]) || (!all(&[PAN_RING_W]) && all(&[FX_W])) {
        layout.fx = place(FX_W).filter(|_| records);
    }
    let pan_w = [PAN_W, PAN_RING_W].into_iter().find(|w| all(&[*w]));
    let format = record && pan_w == Some(PAN_W) && all(&[PAN_W, FORMAT_W]);
    layout.pan = pan_w.and_then(&place);
    layout.format = format.then(|| place(FORMAT_W)).flatten();
    layout.automation = autos.then(|| place(AUTO_W)).flatten();
    layout
}

/// Mix's second line from `x`, after the instrument: the fx chip, the volume, the pan, the
/// sends, the automation mode and, on a track at the top of the tree (`top`), the output.
/// What does not fit before `end` gives way: the sends, then the output, the volume, the
/// pan's text, the pan and the fx chip; the mode stays longest. A click track keeps the
/// room of the chip and the sends empty, as Record keeps the input's.
fn mix_line(
    layout: &mut HeaderLayout,
    place: &dyn Fn(f32) -> Option<Rect>,
    x: f32,
    end: f32,
    records: bool,
    autos: bool,
    top: bool,
) {
    let (mut fx, mut volume, mut sends, mut output) = (true, true, true, top);
    let mut pan_w = Some(PAN_W);
    let widths = |fx: bool, volume: bool, pan_w: Option<f32>, sends: bool, output: bool| {
        let all = [
            fx.then_some(FX_W),
            volume.then_some(kit::fader::HEADER_W),
            pan_w,
            sends.then_some(SENDS_W),
            autos.then_some(AUTO_W),
            output.then_some(OUTPUT_W),
        ];
        all.into_iter().flatten().map(|w| w + 4.0).sum::<f32>() - 4.0
    };
    while x + widths(fx, volume, pan_w, sends, output) > end {
        if sends {
            sends = false;
        } else if output {
            output = false;
        } else if volume {
            volume = false;
        } else if pan_w == Some(PAN_W) {
            pan_w = Some(PAN_RING_W);
        } else if pan_w.is_some() {
            pan_w = None;
        } else if fx {
            fx = false;
        } else {
            break;
        }
    }
    // The output takes what room is left, up to a name the length of "Bus 12".
    let output_w = OUTPUT_W + (end - x - widths(fx, volume, pan_w, sends, output)).clamp(0.0, OUTPUT_GROWS);
    layout.fx = fx.then(|| place(FX_W)).flatten().filter(|_| records);
    layout.volume = volume.then(|| place(kit::fader::HEADER_W)).flatten();
    layout.pan = pan_w.and_then(place);
    layout.sends = sends.then(|| place(SENDS_W)).flatten().filter(|_| records);
    layout.automation = autos.then(|| place(AUTO_W)).flatten();
    layout.output = output.then(|| place(output_w)).flatten();
}

/// A MIDI input as the header has room for it: "MIDI", "MIDI 2" for a channel, or the port.
pub(crate) fn midi_label(midi: &moody_model::MidiIn) -> String {
    match (&midi.port, midi.channel) {
        (None, None) => "MIDI".into(),
        (None, Some(c)) => format!("MIDI {}", c + 1),
        (Some(port), None) => port.clone(),
        (Some(port), Some(c)) => format!("{port} {}", c + 1),
    }
}

pub(crate) fn input_name(input: Input) -> String {
    match input.count {
        1 => format!("in {}", input.first),
        n => format!("in {}–{}", input.first, input.first + n - 1),
    }
}

/// Where a dragged track header would land.
pub(crate) struct HeaderDrop {
    /// The folder it goes into; none is the top level.
    pub(crate) parent: Option<TrackId>,
    /// Its place among the tracks of the folder that stay.
    pub(crate) index: usize,
    pub(crate) shown: DropShown,
}

pub(crate) enum DropShown {
    /// Into the folder: its header is lit.
    Onto(TrackId),
    /// Between rows: a line at the top or bottom edge of `row`, indented to `depth`.
    Line { row: usize, below: bool, depth: usize },
}

impl App {
    /// Where the parts of the header of the track on `row` are on screen.
    pub(crate) fn header_layout(&self, lanes: Rect, row: &Row) -> HeaderLayout {
        let y0 = lanes.top() + row.top - self.scroll_y;
        let track = self.session.project().track(row.track);
        let (takes, records) = track.map_or((false, true), |t| (t.has_takes(), !t.is_click()));
        let folder = track.is_some_and(|t| !t.children.is_empty());
        let autos = track.is_some_and(|t| !t.automation.lanes.is_empty());
        let instrument = self.instrument_of(row.track).is_some();
        let mut layout = header_layout(
            row.track,
            lanes.left() - 1.0,
            y0,
            row.h,
            row.depth,
            folder,
            takes,
            records,
            autos,
            instrument,
            self.header_set(),
        );
        let pins = self.header_pins(row.track);
        if pins > 0 {
            let room = pins as f32 * kit::comment::STEP + 1.0;
            let name = layout.name;
            let left = (name.right() - room).max(name.left());
            layout.name = Rect::from_min_max(name.min, pos2(left - 2.0, name.bottom()));
            let top = name.center().y - kit::comment::ROOM.y * 0.5;
            layout.comments = Some(Rect::from_min_size(pos2(left, top), egui::vec2(room, kit::comment::ROOM.y)));
        }
        layout
    }

    /// The set of pieces the headers show: the setting `headers`.
    pub fn header_set(&self) -> HeaderSet {
        HeaderSet::named(self.settings.text("headers")).unwrap_or_default()
    }

    /// As `header_layout`, for the row at `row` in the track list.
    fn header_at(&self, lanes: Rect, row: usize) -> Option<HeaderLayout> {
        self.track_rows().get(row).map(|r| self.header_layout(lanes, r))
    }

    /// Where the name of the track on `row` is drawn in its header, and clicked to edit.
    fn name_rect(&self, lanes: Rect, row: usize) -> Rect {
        self.header_at(lanes, row).map_or(Rect::NOTHING, |h| h.name)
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
        self.press_on(headers::GRIP);
        match self.grip_click.take() {
            Some((last, at)) if last == track && now - at < 0.5 => {
                self.does(Kind::Double);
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
    pub(super) fn drag_grip(&mut self, p: Pos2) {
        let Press::Grip { at, base, tracks, .. } = &self.press else { return };
        let h = (base + p.y - at).clamp(MIN_TRACK_H, MAX_TRACK_H);
        let tracks = tracks.clone();
        // It holds from the press: there is no distance to start it.
        self.does(Kind::Drag);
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
    pub(crate) fn dragged_tracks(&self, track: TrackId) -> Vec<TrackId> {
        let project = self.session.project();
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
        let found = project.tracks_flat().into_iter().map(|(t, _)| t.id);
        found.filter(|id| selected.contains(id) && !inside_selected(*id)).collect()
    }

    /// Where letting go of the headers of `dragged` at `p` would put them: into the track
    /// under the middle of `p`, or between rows near their edges. None where they would
    /// not move, or would put a track inside itself.
    fn header_drop(&self, lanes: Rect, p: Pos2, rows: &[(TrackId, usize)], dragged: &[TrackId]) -> Option<HeaderDrop> {
        let row = self.row_at_y(lanes, p.y);
        let at = rows.get(row).map(|_| {
            let (y0, y1) = self.row_span(lanes, row);
            (row, (p.y - y0) / (y1 - y0))
        });
        let open = |id: TrackId| !self.session.view().folded.contains(&id);
        self.track_drop(rows, at, dragged, &open)
    }

    /// Where `dragged` would go when let go `at` a row of `rows` (the row and how far down it,
    /// 0 to 1), or after the last row: onto the middle half of a row, into that folder;
    /// above or below it, beside it. `open` says whether a folder's tracks follow its row.
    pub(crate) fn track_drop(
        &self,
        rows: &[(TrackId, usize)],
        at: Option<(usize, f32)>,
        dragged: &[TrackId],
        open: &dyn Fn(TrackId) -> bool,
    ) -> Option<HeaderDrop> {
        let project = self.session.project();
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
            Parent::Root => project.tracks.as_slice(),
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
                Parent::Root => None,
                Parent::Track(id) => Some(id),
            };
            Some(HeaderDrop { parent, index, shown })
        };
        let root = Parent::Root;
        let Some((row, part, (target, depth))) = at.and_then(|(row, part)| rows.get(row).map(|r| (row, part, *r))) else {
            let last = rows.len().checked_sub(1)?;
            return place(root, project.tracks.len(), DropShown::Line { row: last, below: true, depth: 0 });
        };
        if within(target) {
            return None;
        }
        let slot = project.slot_of(target)?;
        if (0.25..=0.75).contains(&part) {
            return place(Parent::Track(target), siblings(Parent::Track(target)).len(), DropShown::Onto(target));
        }
        if part < 0.25 {
            return place(slot.parent, slot.index, DropShown::Line { row, below: false, depth });
        }
        // Under an open folder is where its first child would go.
        match open(target) && !siblings(Parent::Track(target)).is_empty() {
            true => place(Parent::Track(target), 0, DropShown::Line { row, below: true, depth: depth + 1 }),
            false => place(slot.parent, slot.index + 1, DropShown::Line { row, below: true, depth }),
        }
    }

    /// Follows a header drag: once it has moved, the drop is worked out afresh.
    pub(super) fn drag_header(&mut self, p: Pos2, lanes: Rect, rows: &[(TrackId, usize)]) {
        let Press::Header { track, at, moved, .. } = &self.press else { return };
        if !*moved && (p - *at).length() < 4.0 {
            return;
        }
        let track = *track;
        self.does(Kind::Drag);
        let found = self.header_drop(lanes, p, rows, &self.dragged_tracks(track));
        if let Press::Header { moved, drop, .. } = &mut self.press {
            (*moved, *drop) = (true, found);
        }
    }

    /// Whether `p` is in the name being edited; none when no name is.
    fn in_rename(&self, f: &Frame, p: Pos2) -> Option<bool> {
        let rename = self.rename.as_ref()?;
        if rename.control.is_some() || rename.drum.is_some() {
            return Some(false);
        }
        if let Some(lane) = rename.lane {
            return self.take_name_rect(f.lanes, lane).map(|r| r.contains(p));
        }
        let row = f.rows.iter().position(|r| r.0 == rename.track)?;
        Some(self.name_rect(f.lanes, row).contains(p))
    }

    /// A press outside the name being edited commits it; one inside belongs to the text.
    /// Whether the press is still the timeline's.
    pub(super) fn press_rename(&mut self, f: &Frame) -> bool {
        match (f.pressed && self.rename.is_some(), f.over) {
            (true, Some(p)) if self.in_rename(f, p) == Some(true) => {
                self.press_on(headers::NAME_FIELD);
                false
            }
            (true, _) => {
                self.finish_rename(true);
                f.pressed
            }
            _ => f.pressed,
        }
    }

    /// A press on the lower edge of a track's header, unless a name is being edited.
    pub(super) fn press_track_grip(&mut self, f: &Frame, p: Pos2) -> bool {
        let Some(track) = self.grip_at(f.lanes, p).filter(|_| self.rename.is_none()) else { return false };
        self.press_grip(track, p, f.now);
        true
    }

    /// A press on a folder's triangle folds or unfolds it.
    pub(super) fn press_folder(&mut self, f: &Frame, p: Pos2) -> bool {
        let Some(folder) = self.disclosure_at(f.lanes, p, &f.rows) else { return false };
        self.did(headers::TRIANGLE, Kind::Click);
        self.act("track.toggle_folded", json!({ "track": folder.to_string() }));
        true
    }

    /// A press left of the lanes: on a take's row header, or on a track's.
    pub(super) fn press_headers(&mut self, f: &Frame, p: Pos2) -> bool {
        if !(p.x < f.lanes.left() && p.y >= f.lanes.top()) {
            return false;
        }
        if !self.press_take_header(p, f.lanes, f.now) {
            self.press_track_header(f, p);
        }
        true
    }

    /// A press on a track's header: its buttons, its input, and the selection of tracks;
    /// a plain press elsewhere on it grabs it for a drag.
    fn press_track_header(&mut self, f: &Frame, p: Pos2) {
        let (lanes, rows, mods) = (f.lanes, &f.rows, f.mods);
        let row = f.track_at(self, p).and_then(|track| rows.iter().position(|r| r.0 == track));
        let Some((row, head)) = row.and_then(|row| Some((row, self.header_at(lanes, row)?))) else {
            if self.row_at_y(lanes, p.y) >= rows.len() {
                self.press_on(headers::BELOW);
            }
            return self.click_below(f, p);
        };
        let track = head.track;
        self.press_on(head.place_at(p));
        // The pan and the volume are their own whatever is held: ⇧ makes a drag finer, as on
        // the strip.
        if head.pan.is_some_and(|r| r.contains(p)) {
            return self.press_pan(track, p, f.now, false);
        }
        if head.volume.is_some_and(|r| r.contains(p)) {
            return self.press_pan(track, p, f.now, true);
        }
        // M, S and R switch at the press, and a swipe carries the state over others of their
        // kind. ⌘ on S solos the track alone; on M and R it is a plain press (⇧ selects).
        let [mute, solo] = head.buttons.map_or([None; 2], |b| b.map(Some));
        let on = |r: Option<Rect>| r.is_some_and(|r| r.contains(p));
        if on(solo) && mods.command && !mods.shift {
            self.does(Kind::Click);
            return self.act("track.solo_alone", json!({ "track": track.to_string() }));
        }
        if !mods.shift {
            let switch = [mute, solo, head.arm].into_iter().zip(SWITCHES.iter().copied());
            if let Some((_, action)) = switch.into_iter().find(|(r, _)| on(*r)) {
                self.does(Kind::Click);
                return self.press_switch(track, action, p);
            }
        }
        // The buttons, by the action each runs.
        let buttons = [
            (head.freeze, "track.toggle_freeze"),
            (head.instrument, "track.open_instrument"),
            (head.fx, FX_LIST),
            (head.as_one, "track.toggle_edit_as_one"),
            (mute, "track.toggle_mute"),
            (solo, "track.toggle_solo"),
            (head.arm, "track.toggle_arm"),
            (head.format, "track.set_format"),
            (head.automation, "automation.set_mode"),
            (head.sends, crate::commands::SHOW_PATH),
            (head.output, "track.set_output"),
        ];
        let button = buttons.iter().find(|(r, _)| r.is_some_and(|r| r.contains(p))).map(|(_, action)| *action);
        let on_input = head.input.is_some_and(|r| r.contains(p));
        let selected = self.session.view().selection.tracks.contains(&track);
        // A plain press on a header that is not a button grabs it for a drag.
        let grab = !mods.command && !mods.shift && button.is_none() && !on_input;
        // What is not grabbed acts here, at the press; what is, when it is let go.
        if !grab {
            self.does(Kind::Click);
        }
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
            // Its own track's, whatever else is selected: one window opens.
            Some("track.open_instrument") if plain => {
                self.run_command("track.open_instrument", json!({ "track": track.to_string() }))
            }
            Some(FX_LIST) if plain => self.toggle_fx_list(track, head.fx.unwrap_or(Rect::NOTHING)),
            // Commands of the window, or asked in the palette.
            Some(command @ (crate::commands::SHOW_PATH | "track.set_output")) if plain => {
                self.run_menu_with(command, Value::Null)
            }
            Some("automation.set_mode") if plain => {
                let mode = self.session.project().track(track).map_or(AutoMode::Read, |t| t.automation.mode.next());
                self.act("automation.set_mode", json!({ "mode": mode.name() }));
            }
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

    /// A press on M, S or R of `track`: M and S work on the selected tracks when it is one
    /// of them (else it is selected alone first), R on its own track and selects nothing.
    /// All of them get the opposite of what they all have, as a toggle does.
    fn press_switch(&mut self, track: TrackId, action: &'static str, at: Pos2) {
        let swipe = self.switch_pressed(track, action, at);
        self.preview_swipe(&swipe);
        self.press = Press::Switch(swipe);
    }

    /// What a press on M, S or R of `track` (by the action that sets it) switches, and to
    /// what; a header's and a strip's alike.
    pub(crate) fn switch_pressed(&mut self, track: TrackId, action: &'static str, at: Pos2) -> Swipe {
        let selection = &self.session.view().selection.tracks;
        let tracks: Vec<TrackId> = match action {
            "track.set_arm" => vec![track],
            _ if selection.contains(&track) => selection.iter().copied().collect(),
            _ => {
                self.session.view_mut().selection.tracks = [track].into();
                self.track_anchor = Some(track);
                vec![track]
            }
        };
        let all_on = tracks.iter().filter_map(|id| self.session.project().track(*id)).all(|t| switch_of(t, action));
        Swipe { action, on: !all_on, tracks, last: at }
    }

    /// The swipe as it stands, as a preview: one undo step when let go.
    pub(crate) fn preview_swipe(&mut self, swipe: &Swipe) {
        let ids: Vec<String> = swipe.tracks.iter().map(TrackId::to_string).collect();
        self.preview(swipe.action, json!({ "on": swipe.on, "tracks": ids.join(" ") }));
    }

    /// A swipe from M, S or R over the same button of other headers: each it passes takes
    /// the state of the first.
    pub(super) fn drag_switch(&mut self, f: &Frame, p: Pos2) {
        let Press::Switch(swipe) = &mut self.press else { return };
        let (action, path) = (swipe.action, swipe.path_to(p));
        // Every point of the way since the last frame: a quick swipe skips no row.
        let passed: Vec<TrackId> = path.into_iter().filter_map(|p| self.switch_at(f, p, action)).collect();
        let Press::Switch(swipe) = &mut self.press else { return };
        if passed.into_iter().fold(false, |new, track| swipe.passes(track) | new) {
            let swipe = swipe.clone();
            self.does(Kind::Drag);
            self.preview_swipe(&swipe);
        }
    }

    /// The track whose button for `action` is under `p`; a click track has no R.
    fn switch_at(&self, f: &Frame, p: Pos2, action: &str) -> Option<TrackId> {
        if p.x >= f.lanes.left() || p.y < f.lanes.top() {
            return None;
        }
        let row = f.track_at(self, p).and_then(|track| f.rows.iter().position(|r| r.0 == track))?;
        let head = self.header_at(f.lanes, row)?;
        let [mute, solo] = head.buttons.map_or([None; 2], |b| b.map(Some));
        let button = match action {
            "track.set_mute" => mute,
            "track.set_solo" => solo,
            _ => head.arm,
        };
        let click = self.session.project().track(head.track).is_some_and(|t| t.is_click());
        (button.is_some_and(|r| r.contains(p)) && !(action == "track.set_arm" && click)).then_some(head.track)
    }

    /// The track whose header's pan is under `p`.
    pub(super) fn pan_at(&self, f: &Frame, p: Pos2) -> Option<TrackId> {
        if p.x >= f.lanes.left() || p.y < f.lanes.top() {
            return None;
        }
        let row = f.track_at(self, p).and_then(|track| f.rows.iter().position(|r| r.0 == track))?;
        self.header_at(f.lanes, row).filter(|h| h.pan.is_some_and(|r| r.contains(p))).map(|h| h.track)
    }

    /// Whether `p` is on a header's volume (the Mix headers).
    pub(super) fn volume_at(&self, f: &Frame, p: Pos2) -> bool {
        if p.x >= f.lanes.left() || p.y < f.lanes.top() {
            return false;
        }
        let row = f.track_at(self, p).and_then(|track| f.rows.iter().position(|r| r.0 == track));
        row.and_then(|row| self.header_at(f.lanes, row)).is_some_and(|h| h.volume.is_some_and(|r| r.contains(p)))
    }

    /// The pan works on `track` alone, as the mixer's does: several tracks dragged to one
    /// place would undo what they were panned apart for.
    fn pan_only(&mut self, track: TrackId) {
        self.session.view_mut().selection.tracks = [track].into();
        self.track_anchor = Some(track);
    }

    /// A press on a header's pan, or with `gain` its volume: a second one soon after the
    /// first centres it or puts it back to 0 dB, as on the mixer strip; else a drag begins
    /// from where it stands, or where its automation has it.
    fn press_pan(&mut self, track: TrackId, p: Pos2, now: f64, gain: bool) {
        let (owner, target) = (AutoOwner::Track(track), if gain { AutoTarget::Gain } else { AutoTarget::Pan });
        if self.pan_click.second((track, gain), now) {
            self.does(Kind::Double);
            self.pan_only(track);
            if !self.automate_once(owner, &target, 0.0) {
                match gain {
                    true => self.act("track.set_gain", json!({ "db": 0.0 })),
                    false => self.act("track.set_pan", json!({ "pan": 0.0 })),
                }
            }
        } else {
            let orig = self.shown_value(owner, &target).unwrap_or(0.0);
            self.press = Press::Pan { track, at: p, orig, gain };
        }
    }

    /// Follows a drag of a header's pan or volume: one undo step, finer while ⇧ is held,
    /// written to its lane in a pass or kept where its automation has it (X-7).
    pub(super) fn drag_pan(&mut self, p: Pos2, fine: bool) {
        let Press::Pan { track, at, orig, gain } = self.press else { return };
        let d = self.finer.moved(p, fine, crate::finer::FINE);
        if (p - at).length() > 2.0 {
            // A press that has become a drag is not the first of a double click.
            self.pan_click.forget();
        }
        // Back where it was pressed is no edit: a click leaves no undo step.
        if d == eframe::egui::Vec2::ZERO && !self.session.previewing() {
            return;
        }
        self.does_live(Kind::Drag, SHIFT);
        self.pan_only(track);
        let owner = AutoOwner::Track(track);
        if gain {
            // Right is louder, on the fader's law.
            let db = kit::fader::header_dragged(orig, d.x);
            if !self.automate(owner, &AutoTarget::Gain, db) {
                self.preview("track.set_gain", json!({ "db": db }));
            }
            return;
        }
        // Up or right turns it right, as a knob does in Logic and Cubase.
        let pan = kit::knob::dragged(orig, d);
        if !self.automate(owner, &AutoTarget::Pan, pan) {
            self.preview("track.set_pan", json!({ "pan": pan }));
        }
    }

    /// The pan's knob, lit from the top to where the track stands, or where its automation
    /// has it, with the position beside it in the strip's words. Centred, it is faint on a
    /// row that is neither under the pointer nor selected: a row says what is unusual.
    fn draw_pan(&self, d: &Paint, pan: Rect, row: Rect, track: &moody_model::Track) {
        let held = matches!(self.press, Press::Pan { track: id, gain: false, .. } if id == track.id);
        let pointed = matches!(self.press, Press::None) && d.f.over.is_some_and(|p| pan.contains(p));
        let state = match (held, pointed) {
            (true, _) => kit::State::Press,
            (false, true) => kit::State::Hover,
            _ => kit::State::Rest,
        };
        let selected = self.session.view().selection.tracks.contains(&track.id);
        let quiet = !selected && !d.f.over.is_some_and(|p| row.contains(p));
        let at = self.shown_value(AutoOwner::Track(track.id), &AutoTarget::Pan).unwrap_or(track.props.pan);
        kit::knob::pan(&d.head_clip, &self.theme, pan, kit::knob::Knob::Header, at as f32, state, quiet);
    }

    /// Mix's volume: where the track's fader stands, or where its automation has it.
    fn draw_volume(&self, d: &Paint, volume: Rect, row: Rect, track: &moody_model::Track) {
        let held = matches!(self.press, Press::Pan { track: id, gain: true, .. } if id == track.id);
        let pointed = matches!(self.press, Press::None) && d.f.over.is_some_and(|p| volume.contains(p));
        let state = match (held, pointed) {
            (true, _) => kit::State::Press,
            (false, true) => kit::State::Hover,
            _ => kit::State::Rest,
        };
        let selected = self.session.view().selection.tracks.contains(&track.id);
        let quiet = !selected && !d.f.over.is_some_and(|p| row.contains(p));
        let db = self.shown_value(AutoOwner::Track(track.id), &AutoTarget::Gain).unwrap_or(track.props.gain_db);
        kit::fader::header(&d.head_clip, &self.theme, volume, db, state, quiet);
    }

    /// A click on a header, let go without a drag: it selects just that track, and a
    /// second click on the name soon after the first edits it.
    pub(super) fn click_header(&mut self, track: TrackId, name: bool, now: f64) {
        self.does(Kind::Click);
        self.session.view_mut().selection.tracks = [track].into();
        self.track_anchor = Some(track);
        // A second click on the name soon after the first edits it. Clicks are
        // counted at the release, so that a click and then a drag is no rename.
        match self.header_click.take() {
            Some((last, at)) if name && last == track && now - at < 0.5 => {
                self.does(Kind::Double);
                let text = self.session.project().track(track).map(|t| t.props.name.clone());
                self.rename =
                    text.map(|text| Rename { track, text: TextField::selected(text), lane: None, control: None, drum: None });
            }
            _ if name => self.header_click = Some((track, now)),
            _ => {}
        }
    }

    /// Lets go of dragged headers where `drop` says.
    pub(super) fn drop_headers(&mut self, drop: HeaderDrop) {
        self.header_click = None;
        let parent = drop.parent.map(|id| id.to_string()).unwrap_or_default();
        self.act("track.move_to", json!({ "parent": parent, "index": drop.index }));
    }

    /// A track's header: its background, colour, fold triangle, name, buttons, meter and
    /// line 2.
    pub(super) fn draw_header(&self, d: &Paint, t: &TrackRow, layout: &HeaderLayout) {
        let (head_clip, rect, lanes) = (&d.head_clip, d.f.rect, d.f.lanes);
        let (track, props, (y0, y1)) = (t.track, &t.track.props, (t.y0, t.y1));
        let track_selected = self.session.view().selection.tracks.contains(&track.id);
        let head = if track_selected { self.theme.selected } else { self.theme.panel };
        // What an unlit button is filled with: the line colour is the selected header's own.
        let quiet = self.theme.quiet_on(track_selected);
        head_clip.rect_filled(Rect::from_min_max(pos2(rect.left(), y0), pos2(lanes.left() - 1.0, y1 - 1.0)), 0.0, head);
        // A line of the History window under the pointer lights the tracks it touched.
        if self.history_shown() && self.history.lit.contains(&track.id) {
            let ring = Rect::from_min_max(pos2(rect.left(), y0), pos2(lanes.left() - 1.0, y1 - 1.0));
            head_clip.rect_stroke(ring, 0.0, egui::Stroke::new(1.5, self.theme.accent), egui::StrokeKind::Inside);
        }
        // At the header's edge, square and the row's full height, as the header's background.
        let x = bar_x(rect.left(), t.depth);
        head_clip.rect_filled(
            Rect::from_min_max(pos2(x, y0), pos2(x + BAR_W, y1 - 1.0)),
            0.0,
            tint(t.colour, 1.0, self.theme.bg),
        );
        self.draw_group_mark(head_clip, rect.left(), t);
        if !track.children.is_empty() {
            let open = !self.session.view().folded.contains(&track.id);
            kit::button::disclosure(head_clip, layout.triangle.center(), open, self.theme.dim);
        }
        self.draw_header_name(head_clip, t, layout.name);
        if let Some(buttons) = layout.buttons {
            let states = [("M", props.mute, self.theme.muted), ("S", props.solo, self.theme.solo)];
            let arm = layout.arm.map(|r| (r, ("R", props.armed, self.theme.armed)));
            // The pointer lifts a button only while nothing is held: not in passing with a drag.
            let pointer = d.f.hover.filter(|_| matches!(self.press, Press::None));
            for (button, (label, on, lit)) in buttons.into_iter().zip(states).chain(arm) {
                let look = self.theme.letter_button(State::at(button, pointer, d.f.down), on.then_some(lit));
                kit::button::letter(head_clip, button, label, look);
            }
            if let Some(button) = layout.as_one {
                self.draw_as_one(head_clip, button, track, quiet);
            }
            if let (Some(reading), true) = (self.meter(track.id), layout.meter.height() > 14.0) {
                crate::kit::meter::draw(head_clip, layout.meter, &reading, &self.theme);
            }
        }
        // Line 2. The input the track records from; a click on it opens the menu of inputs.
        if let Some(label) = layout.input {
            let open = self.input_menu.as_ref().is_some_and(|m| m.track == track.id);
            let colour = if open {
                self.theme.accent
            } else if props.armed {
                self.theme.text
            } else {
                self.theme.dim
            };
            // A track that takes MIDI says what it hears, cut to the room with "…".
            let text = match &props.midi_in {
                Some(midi) => self.midi_in_label(midi),
                None => input_name(props.input.unwrap_or(DEFAULT_INPUT)),
            };
            kit::button::chip(head_clip, label, Chip::Edged, &text, colour, quiet);
        }
        if let Some(button) = layout.freeze {
            let pointer = d.f.hover.filter(|_| matches!(self.press, Press::None));
            self.draw_freeze_button(head_clip, button, track.id, quiet, State::at(button, pointer, d.f.down));
        }
        if let Some(button) = layout.instrument {
            self.draw_instrument_button(head_clip, button, track.id, quiet);
        }
        if let Some(chip) = layout.fx {
            // The instrument has its own button: the chip counts what comes after it.
            let instrument = self.instrument_of(track.id);
            let count = props.fx.iter().filter(|slot| Some(slot.id) != instrument).count();
            let ink = match (self.fx_list_of() == Some(track.id), count) {
                (true, _) => self.theme.accent,
                (false, 0) => self.theme.faint,
                (false, _) => self.theme.dim,
            };
            let text = if count == 0 { "fx+".to_string() } else { format!("fx{count}") };
            kit::button::chip(head_clip, chip, Chip::Filled, &text, ink, quiet);
        }
        if let Some(volume) = layout.volume {
            self.draw_volume(d, volume, layout.rect, track);
        }
        if let Some(pan) = layout.pan {
            self.draw_pan(d, pan, layout.rect, track);
        }
        // What it sends to and where it goes, faint while there is nothing out of the usual.
        if let Some(chip) = layout.sends {
            let n = props.sends.len();
            let ink = if n == 0 { self.theme.faint } else { self.theme.dim };
            let text = if n == 0 { "+".to_string() } else { n.to_string() };
            kit::button::icon_chip(head_clip, chip, kit::Icon::Path, &text, ink, quiet);
        }
        if let Some(chip) = layout.output {
            let (text, ink) = match props.output {
                None => ("→ Master".to_string(), self.theme.faint),
                Some(out) => (format!("→ {}", out.label()), self.theme.dim),
            };
            kit::button::chip(head_clip, chip, Chip::Edged, &text, ink, quiet);
        }
        // As on the mixer strip: mono in the text's colour; stereo, what most tracks are, quiet.
        if let Some(format) = layout.format {
            kit::button::format(head_clip, &self.theme, format, props.format == ChannelFormat::Mono);
        }
        // How it plays its automation: quiet while it reads, lit while it may write.
        if let Some(mode) = layout.automation {
            let now = track.automation.mode;
            let ink = match now {
                AutoMode::Off => self.theme.faint,
                AutoMode::Read => self.theme.dim,
                AutoMode::Touch | AutoMode::Latch => self.theme.accent,
            };
            kit::button::chip(head_clip, mode, Chip::Edged, now.name(), ink, quiet);
        }
        if matches!(self.press, Press::None) {
            self.header_tips(&d.f.pointer, track, layout);
        }
    }

    /// Every button of the header names itself after a rest, with its key and action.
    fn header_tips(&self, pointer: &Pointer, track: &moody_model::Track, layout: &HeaderLayout) {
        let [mute, solo] = layout.buttons.map_or([None; 2], |b| b.map(Some));
        let named = [
            (mute, "track.toggle_mute"),
            (solo, "track.toggle_solo"),
            (layout.arm, "track.toggle_arm"),
            (layout.as_one, "track.toggle_edit_as_one"),
            (layout.freeze, "track.toggle_freeze"),
            (layout.sends, crate::commands::SHOW_PATH),
            (layout.output, "track.set_output"),
            (layout.takes, "lanes.toggle"),
        ];
        for (rect, action) in named {
            if let Some(rect) = rect {
                self.tip_of(pointer, rect, action);
            }
        }
        if let Some(rect) = layout.instrument {
            let name = self.instrument_of(track.id).and_then(|fx| crate::mixer::fx_title(self, fx));
            self.tip(pointer, rect, name.unwrap_or_else(|| "Instrument".into()), "track.open_instrument");
        }
        if let Some(rect) = layout.fx {
            self.tip(pointer, rect, "Fx: open the chain", "");
        }
        if let Some(rect) = layout.format {
            let mono = track.props.format == ChannelFormat::Mono;
            self.tip(pointer, rect, if mono { "Mono: make it stereo" } else { "Stereo: make it mono" }, "track.set_format");
        }
        if let Some(rect) = layout.automation {
            let next = track.automation.mode.next().name();
            self.tip(pointer, rect, format!("Automation {}: next {next}", track.automation.mode.name()), "automation.set_mode");
        }
    }

    /// A track's edit group (D-7), faint so that it does not read as a colour bar. In a
    /// folder edited as one, the folder's own bar runs on down the edge of its tracks, as the
    /// switch on its header is what made them one. A group made by hand is a line in the
    /// group's own colour just right of each track's bar. Either is unbroken from row to row,
    /// and hollow while groups are suspended.
    fn draw_group_mark(&self, head_clip: &egui::Painter, left: f32, t: &TrackRow) {
        let Some((group, n)) = self.session.group_of(t.track.id) else { return };
        let flat = self.session.project().tracks_flat();
        let folder = group.folder.and_then(|id| flat.iter().find(|(f, _)| f.id == id));
        let (x, w, colour) = match folder {
            Some((folder, depth)) => (bar_x(left, *depth), BAR_W, tint(self.track_colour(&flat, folder), 1.0, self.theme.bg)),
            None => (bar_x(left, t.depth) + BAR_W + 1.0, 3.0, self.group_colour(n)),
        };
        let faint = colour.gamma_multiply(0.4);
        // From the line above the row, so that it joins the bar or the line of the row above.
        let mark = Rect::from_min_max(pos2(x, t.y0 - 1.0), pos2(x + w, t.y1 - 1.0));
        if self.session.view().groups_suspended {
            head_clip.rect_stroke(mark.shrink2(egui::vec2(0.0, 2.0)), 1.0, Stroke::new(1.0, faint), egui::StrokeKind::Inside);
        } else {
            head_clip.rect_filled(mark, 0.0, faint);
        }
    }

    /// The colour of the `n`th edit group, of those made by hand: of its line.
    fn group_colour(&self, n: usize) -> egui::Color32 {
        let palette = &self.theme.tracks;
        tint(palette[(n * 3 + 1) % palette.len().max(1)], 1.0, self.theme.bg)
    }

    /// A folder's switch for editing its tracks as one: two items, one above the other,
    /// and a cut through both. Lit in the folder's colour, of the bar that runs on down its tracks, so
    /// the two are seen to belong together; hollow, as the bar is, while groups are
    /// suspended; quiet when off.
    fn draw_as_one(&self, head_clip: &egui::Painter, button: Rect, folder: &moody_model::Track, quiet: egui::Color32) {
        let on = folder.props.edit_as_one;
        let suspended = self.session.view().groups_suspended;
        let lit = tint(self.track_colour(&self.session.project().tracks_flat(), folder), 1.0, self.theme.bg);
        let ink = match (on, suspended) {
            (true, false) => {
                head_clip.rect_filled(button, 3.0, lit);
                self.theme.bg
            }
            (true, true) => {
                head_clip.rect_stroke(button, 3.0, Stroke::new(1.0, lit), egui::StrokeKind::Inside);
                lit
            }
            (false, _) => {
                head_clip.rect_filled(button, 3.0, quiet);
                self.theme.dim
            }
        };
        let c = button.center();
        for y in [c.y - 3.0, c.y + 3.0] {
            let item = Rect::from_center_size(pos2(c.x, y), egui::vec2(12.0, 3.0));
            // The cut is a gap, so that it shows on either fill.
            for half in [
                Rect::from_min_max(item.min, pos2(c.x - 1.5, item.bottom())),
                Rect::from_min_max(pos2(c.x + 1.5, item.top()), item.max),
            ] {
                head_clip.rect_filled(half, 0.5, ink);
            }
        }
        head_clip.line_segment([pos2(c.x, button.top() + 2.5), pos2(c.x, button.bottom() - 2.5)], Stroke::new(1.0, ink));
    }

    /// The track's name in `name`, or the field it is being edited in.
    fn draw_header_name(&self, head_clip: &egui::Painter, t: &TrackRow, name: Rect) {
        let props = &t.track.props;
        match self
            .rename
            .as_ref()
            .filter(|r| r.track == t.track.id && r.lane.is_none() && r.control.is_none() && r.drum.is_none())
        {
            Some(rename) => {
                let field = Rect::from_center_size(name.center(), egui::vec2(name.width(), (name.height() - 8.0).min(18.0)));
                let at = pos2(field.left() + 4.0, field.center().y);
                crate::kit::value::typing(head_clip, &self.theme, field, &rename.text, at, FontId::proportional(12.0));
            }
            None => {
                // A name too long for the room before the buttons ends in "…".
                let colour = if props.mute { self.theme.dim } else { self.theme.text };
                let mut job = egui::text::LayoutJob::simple_singleline(props.name.clone(), FontId::proportional(12.0), colour);
                job.wrap = egui::text::TextWrapping::truncate_at_width(name.width());
                let galley = head_clip.layout_job(job);
                let at = pos2(name.left(), name.center().y - galley.size().y * 0.5);
                head_clip.galley(at, galley, colour);
            }
        }
    }

    /// The line or the lit header of the drop being aimed at, among the frame's `rows`.
    pub(super) fn draw_header_drop(&self, painter: &egui::Painter, lanes: Rect, rows: &[(TrackId, usize)]) {
        let Press::Header { drop: Some(drop), .. } = &self.press else { return };
        let left = lanes.left() - HEADER_W;
        let painter = painter.with_clip_rect(Rect::from_min_max(pos2(left, lanes.top()), pos2(lanes.left(), lanes.bottom())));
        match drop.shown {
            DropShown::Onto(id) => {
                let Some(row) = rows.iter().position(|r| r.0 == id) else { return };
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
}

/// Whether `track` has the switch that `action` sets.
fn switch_of(track: &moody_model::Track, action: &str) -> bool {
    match action {
        "track.set_mute" => track.props.mute,
        "track.set_solo" => track.props.solo,
        _ => track.props.armed,
    }
}

/// What a press and a swipe over M, S and R run, on a header and a strip.
pub(crate) const SWITCHES: &[&str] = &["track.set_mute", "track.set_solo", "track.set_arm"];

/// A press on M, S or R and the swipe from it: `action` sets the switch, `on` is the state
/// every track passed gets, `tracks` what has it so far.
#[derive(Clone, Debug)]
pub(crate) struct Swipe {
    pub action: &'static str,
    pub on: bool,
    pub tracks: Vec<TrackId>,
    /// Where the pointer was in the frame before.
    pub last: Pos2,
}

impl Swipe {
    /// The way from the pointer's last place to `to`, a point every 2 points, and `to`
    /// made the last place.
    pub(crate) fn path_to(&mut self, to: Pos2) -> Vec<Pos2> {
        let from = std::mem::replace(&mut self.last, to);
        let steps = ((to - from).length() / 2.0).ceil().max(1.0) as usize;
        (1..=steps).map(|n| from + (to - from) * (n as f32 / steps as f32)).collect()
    }

    /// The swipe reaches `track`: whether that is news.
    pub(crate) fn passes(&mut self, track: TrackId) -> bool {
        let new = !self.tracks.contains(&track);
        if new {
            self.tracks.push(track);
        }
        new
    }
}
