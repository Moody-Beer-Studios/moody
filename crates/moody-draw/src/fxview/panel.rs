//! A built-in's panel as Moody draws it, in the mixer's detail column, in a window of its own
//! and on a page on the web: its picture on top, then a row for each value under the
//! headings of its groups. The app adds around this what only it has: a pedal board, a Drum
//! machine's pads, a Piano's keys, a value being typed, what MIDI plays a value with.

use super::pair::{self, End, Pair};
use super::*;
use crate::kit::span::Shows;
use crate::kit::tag::{self, Tag};
use crate::kit::{self, State};
use egui::Color32;
use moody_dsp::fx::{ParamDesc, Unit};

/// The room over the picture: the window's bar says the name.
const TOP: f32 = 4.0;
pub const ROW_H: f32 = kit::param::HEIGHT;
pub const HEADING_H: f32 = 20.0;
/// The room above the first line.
const LEAD: f32 = 2.0;
/// How far a row stands in from the list's left and the panel's right.
pub const ROW_IN: f32 = 7.0;
pub const ROW_OUT: f32 = 8.0;
/// The picture's margin in the panel, and the room under it.
const VIEW_IN: f32 = 8.0;
const VIEW_TOP: f32 = 2.0;
const VIEW_GAP: f32 = 4.0;
/// A switch's button in its row.
const SWITCH_W: f32 = 40.0;

/// A line of the list: a value's row, by the name it is stored under, or a heading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line {
    Row(&'static str),
    Heading(&'static str),
}

impl Line {
    pub fn height(self) -> f32 {
        match self {
            Line::Row(_) => ROW_H,
            Line::Heading(_) => HEADING_H,
        }
    }
}

/// The lines for `descs` in order, with a heading wherever the group changes (`group` says a
/// value's). A value set in the picture (a multi-tap's steps) is not a row.
pub fn lines<'a>(descs: impl IntoIterator<Item = &'a ParamDesc>, group: impl Fn(&ParamDesc) -> &'static str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut last = "";
    for desc in descs.into_iter().filter(|d| !d.in_picture) {
        let heading = group(desc);
        if heading != last {
            lines.push(Line::Heading(heading));
            last = heading;
        }
        lines.push(Line::Row(desc.name));
    }
    lines
}

/// Where the lines stand in a list.
#[derive(Clone, Debug, Default)]
pub struct Placed {
    pub rows: Vec<(&'static str, Rect)>,
    pub headings: Vec<(String, Rect)>,
    /// How tall they all are together, for the list to scroll.
    pub total: f32,
}

/// `lines` down `list`, scrolled by `scroll`, each from `ROW_IN` inside its left to `right`:
/// only those in sight.
pub fn place(lines: &[Line], list: Rect, right: f32, scroll: f32) -> Placed {
    let spans = crate::scroll::Spans::stacked(lines.iter().map(|l| l.height()), LEAD, 0.0);
    let mut placed = Placed { total: spans.total, ..Placed::default() };
    for (line, at) in lines.iter().zip(spans.place(list.height(), scroll)) {
        let Some(at) = at else { continue };
        let rect = Rect::from_min_max(pos2(list.left() + ROW_IN, list.top() + at), pos2(right, list.top() + at + line.height()));
        match line {
            Line::Row(name) => placed.rows.push((name, rect)),
            Line::Heading(heading) => placed.headings.push((heading.to_string(), rect)),
        }
    }
    placed
}

/// The big button of a panel in `rect`, under its picture, which ends at `top`.
pub fn big_rect(rect: Rect, top: f32) -> Rect {
    Rect::from_min_max(pos2(rect.left() + VIEW_IN, top + 2.0), pos2(rect.right() - VIEW_IN, top + 2.0 + rows::BIG_H))
}

pub fn draw_big(painter: &Painter, t: &Theme, rect: Rect, name: &str, on: bool, hover: Option<Pos2>) {
    kit::button::text(painter, t, rect, rows::big_word(name, on), State::hovered(rect, hover), on);
}

/// The switch beside the bar in `row`.
pub fn draw_beside(painter: &Painter, t: &Theme, row: Rect, s: &rows::Switches, lit: &[bool], hover: Option<Pos2>) {
    for ((rect, name), on) in s.rects(row).iter().zip(s.names).zip(lit) {
        kit::button::text(painter, t, *rect, name, State::hovered(*rect, hover), *on);
    }
}

/// A group's heading in `row`, its words from `x` and a rule after them in `rule`.
pub fn heading(painter: &Painter, t: &Theme, row: Rect, x: f32, text: &str, rule: Color32) {
    let y = row.bottom() - 6.0;
    let words = painter.text(pos2(x, y), Align2::LEFT_BOTTOM, text, FontId::proportional(10.0), t.faint);
    painter.line_segment([pos2(words.right() + 6.0, y - 5.0), pos2(row.right(), y - 5.0)], Stroke::new(1.0, rule));
}

/// A value's row: a bar to drag, a button for a switch, a choice's buttons or its list's.
pub struct Row<'a> {
    pub builtin: &'a str,
    /// What it is called there (a Drum machine names a pad's own).
    pub title: &'a str,
    pub desc: &'a ParamDesc,
    pub value: f64,
    pub state: State,
    /// Leaves the value out, for the field that is typed in (`kit::param::value_rect`).
    pub typing: bool,
    /// Where the pointer is, for the one of a choice's buttons under it.
    pub hover: Option<Pos2>,
    /// Whether its list is open.
    pub open: bool,
    /// The switch beside its bar, if it has one.
    pub beside: Option<rows::Switches>,
    /// Said in the place of its value: that it is listened to.
    pub says: Option<&'a str>,
    /// What plays it by MIDI.
    pub tags: &'a [Tag],
}

impl Row<'_> {
    /// Where its tags are in `rect`.
    pub fn tags_in(&self, rect: Rect) -> Vec<tag::Placed> {
        let text = || self.desc.text(self.builtin, self.value);
        let end = match self.desc.unit {
            Unit::Choice(names) => match kit::pick::sides(rect, self.title, tag::room(self.tags), names) {
                Some(buttons) => buttons[0].left(),
                None => kit::pick::drop_rect(rect, &text()).left(),
            },
            Unit::Toggle => rect.right() - SWITCH_W,
            _ => rect.right() - figures_w(&text()),
        };
        let after = rect.left() + kit::pick::about_width(self.title, kit::param::NAME_FONT);
        let after = match self.beside {
            Some(s) => s.rects(rect)[0].right(),
            None => after,
        };
        tag::place(rect, after, end - 4.0, self.tags)
    }
}

/// How wide a value in figures is.
fn figures_w(text: &str) -> f32 {
    text.chars().count() as f32 * 6.4
}

fn draw_tags(painter: &Painter, t: &Theme, placed: &[tag::Placed], tags: &[Tag], hover: Option<Pos2>) {
    for (at, tag) in placed.iter().zip(tags) {
        tag::draw(painter, t, *at, tag, State::hovered(at.rect, hover));
    }
}

pub fn row(painter: &Painter, t: &Theme, rect: Rect, row: &Row) {
    let Row { desc, value, state, tags, .. } = *row;
    let text = desc.text(row.builtin, value);
    let placed = row.tags_in(rect);
    let title = tag::fitted_name(rect, row.title, &placed);
    let title = title.as_ref();
    bare_row(painter, t, rect, row, title, &text, value, state);
    draw_tags(painter, t, &placed, tags, row.hover);
}

/// The row without its tags.
#[allow(clippy::too_many_arguments)]
fn bare_row(painter: &Painter, t: &Theme, rect: Rect, row: &Row, title: &str, text: &str, value: f64, state: State) {
    let desc = row.desc;
    match desc.unit {
        Unit::Choice(names) => {
            let chosen = value.round().max(0.0) as usize;
            return kit::pick::row(painter, t, rect, (title, tag::room(row.tags)), names, chosen, row.hover, row.open);
        }
        Unit::Toggle => {
            let switch = kit::param::Choice { name: title, text, on: value >= 0.5, w: SWITCH_W };
            return kit::param::choice(painter, t, rect, &switch, state);
        }
        _ => {}
    }
    let param = kit::param::Param {
        name: title,
        value: (!row.typing && row.says.is_none()).then_some(text),
        at: desc.position(value) as f32,
        home: desc.position(desc.default) as f32,
        steps: None,
    };
    kit::param::row(painter, t, rect, &param, state);
    if let Some(says) = row.says {
        kit::twosettings::says(painter, t, rect, says);
    }
}

/// A row of two values: a time, or a bar with two ends.
pub struct PairRow<'a> {
    pub builtin: &'a str,
    pub pair: Pair,
    /// The two values: the note and the time, or the low end and the high one.
    pub values: (f64, f64),
    /// The tempo a note is timed by.
    pub bpm: f64,
    pub state: State,
    pub typing: bool,
    pub hover: Option<Pos2>,
    /// The end held, and whether the list of notes is open.
    pub held: Option<End>,
    pub open: bool,
    /// What plays the two by MIDI, the low end's first.
    pub tags: &'a [Tag],
}

impl PairRow<'_> {
    /// Where its tags are in `rect`.
    pub fn tags_in(&self, rect: Rect) -> Vec<tag::Placed> {
        let title = self.pair.title();
        let after = rect.left() + kit::pick::about_width(title, kit::param::NAME_FONT);
        let (after, end) = match &self.pair {
            Pair::Time { note, own } => {
                let end = match self.values.0 >= 0.5 {
                    true => kit::pick::drop_rect(rect, &note.text(self.builtin, self.values.0)).left(),
                    false => rect.right() - figures_w(&own.text(self.builtin, self.values.1)),
                };
                (kit::span::time_parts(rect, title).own.right(), end)
            }
            Pair::Cuts { high, .. } => {
                (after, rect.right() - figures_w(&pair::cuts_text(pair::ends(high.as_ref(), self.values))))
            }
        };
        tag::place(rect, after, end - 4.0, self.tags)
    }
}

pub fn pair_row(painter: &Painter, t: &Theme, rect: Rect, row: &PairRow) {
    let placed = row.tags_in(rect);
    // A time's buttons stand after its whole name.
    let title = match row.pair {
        Pair::Time { .. } => row.pair.title().into(),
        Pair::Cuts { .. } => tag::fitted_name(rect, row.pair.title(), &placed),
    };
    bare_pair(painter, t, rect, row, &title, !placed.is_empty());
    draw_tags(painter, t, &placed, row.tags, row.hover);
}

fn bare_pair(painter: &Painter, t: &Theme, rect: Rect, row: &PairRow, title: &str, tagged: bool) {
    match &row.pair {
        Pair::Time { note, own } => {
            let is;
            let text = own.text(row.builtin, row.values.1);
            let shows = if row.values.0 >= 0.5 {
                is = own.text(row.builtin, pair::own_of_note(own, row.values.0, row.bpm));
                let Unit::Choice(names) = note.unit else { return };
                let name = names.get(row.values.0.round() as usize).copied().unwrap_or("?");
                // The tag stands where the note's length is said.
                Shows::Note { note: name, is: if tagged { "" } else { &is }, open: row.open }
            } else {
                Shows::Own {
                    value: (!row.typing).then_some(text.as_str()),
                    at: own.position(row.values.1) as f32,
                    home: own.position(own.default) as f32,
                }
            };
            let unit = if own.unit == Unit::Hz { "Hz" } else { "ms" };
            kit::span::time(painter, t, rect, &kit::span::Time { name: title, unit, shows }, row.state, row.hover);
        }
        Pair::Cuts { low, high } => {
            let now = pair::ends(high.as_ref(), row.values);
            let text = pair::cuts_text(now);
            let over = row.hover.filter(|p| rect.contains(*p));
            let end = row.held.or(over.map(|p| pair::end_at(rect, low, high.as_ref(), now, p.x)));
            let at = |hz: f64| pair::at(hz) as f32;
            let span = kit::span::Span {
                name: title,
                value: (!row.typing).then_some(text.as_str()),
                from: at(now.0),
                to: high.map(|_| at(now.1)),
                home: (at(low.default), high.map(|d| at(d.default))),
                lit: (matches!(end, Some(End::Low | End::Both)), matches!(end, Some(End::High | End::Both))),
            };
            kit::span::row(painter, t, rect, &span, row.state);
        }
    }
}

/// The picture of the built-in called `name` that needs nothing but its values, what it
/// measured and the file it holds. False for those that need more of the app (an EQ's
/// spectrum, a Drum machine's pads, a Piano's keys, a sampler's, a multi-tap's held step,
/// a tuner's pitch), which it draws itself.
pub fn picture(
    painter: &Painter,
    t: &Theme,
    view: Rect,
    name: &str,
    value: &dyn Fn(u32) -> f64,
    readout: Option<&Readout>,
    file: Option<&str>,
) -> bool {
    use moody_dsp::fx::drive::Kind as DriveKind;
    match name {
        "compressor" => draw_compressor(painter, t, view, value, readout),
        "limiter" => draw_limiter(painter, t, view, readout),
        "reverb" => draw_reverb(painter, t, view, value),
        "shimmer" => draw_shimmer(painter, t, view, value),
        "plate" => draw_plate(painter, t, view, value),
        "spring" => draw_spring(painter, t, view, value),
        "gated" => draw_gated(painter, t, view, value, readout),
        "reverse" => draw_reverse(painter, t, view, value, readout),
        "convolution" => draw_convolution(painter, t, view, value, readout, file),
        "cloud" => draw_cloud(painter, t, view, value, readout),
        "loudness" => draw_loudness(painter, t, view, readout),
        "gate" => draw_gate(painter, t, view, value, readout),
        "delay" => draw_delay(painter, t, view, value, readout),
        "tape" => draw_tape(painter, t, view, value, readout),
        "pitch_delay" => draw_pitch_delay(painter, t, view, value, readout),
        "reverse_delay" => draw_reverse_delay(painter, t, view, value, readout),
        "stutter" => draw_stutter(painter, t, view, value, readout),
        "overdrive" => draw_drive(painter, t, view, DriveKind::Overdrive, value, readout),
        "distortion" => draw_drive(painter, t, view, DriveKind::Distortion, value, readout),
        "fuzz" => draw_drive(painter, t, view, DriveKind::Fuzz, value, readout),
        "amp" => draw_amp(painter, t, view, value, readout, file),
        "cab" => draw_cab(painter, t, view, value, readout, file),
        "wah" => draw_wah(painter, t, view, value, readout),
        "octaver" => draw_octaver(painter, t, view, value),
        "synth" => draw_synth(painter, t, view, value, readout),
        "chorus" => draw_chorus(painter, t, view, value),
        "flanger" => draw_flanger(painter, t, view, value),
        "phaser" => draw_phaser(painter, t, view, value),
        "vibrato" => draw_vibrato(painter, t, view, value),
        "tremolo" => draw_tremolo(painter, t, view, value),
        "granular_delay" => draw_granular_delay(painter, t, view, value, readout),
        "saturator" => draw_saturator(painter, t, view, value, readout),
        "multi_tap" => draw_multi_tap(painter, t, view, value, None),
        _ => return false,
    }
    true
}

/// A picture the host of a `Panel` draws itself, in the view's rect; whether it drew one.
pub type OwnPicture<'a> = dyn Fn(&Painter, &Theme, Rect) -> bool + 'a;

/// A built-in's panel with nothing of the app around it, as a page on the web shows one.
pub struct Panel<'a> {
    /// The built-in's name (`Builtin::name`).
    pub name: &'a str,
    pub descs: &'a [ParamDesc],
    pub value: &'a dyn Fn(u32) -> f64,
    pub readout: Option<&'a Readout>,
    /// The row the pointer is over, and the one held.
    pub over: Option<&'a str>,
    pub held: Option<&'a str>,
    /// Where the pointer is, and the value whose list is open.
    pub hover: Option<Pos2>,
    pub open: Option<&'a str>,
    /// The end held of a bar with two.
    pub end: Option<End>,
    /// An EQ's band whose values are shown.
    pub band: usize,
    pub scroll: f32,
    /// The picture of a built-in that `picture` does not draw (an EQ's or the analyser's
    /// spectrum, the tuner's note, the multi-tap's steps): they need state of the host's.
    /// Says whether it drew one.
    pub own: Option<&'a OwnPicture<'a>>,
}

/// Where the parts of a drawn `Panel` are, for whoever hosts it to take the pointer.
#[derive(Clone, Debug)]
pub struct PanelLayout {
    /// Freeze or Hold, under the picture.
    pub big: Option<(&'static str, Rect)>,
    pub view: Option<Rect>,
    pub list: Rect,
    pub placed: Placed,
    /// An EQ's, under its curve.
    pub eq: Option<eqface::EqFace>,
}

impl Panel<'_> {
    /// Lays it out in `rect` and draws it: its ground, its picture and its rows.
    pub fn draw(&self, painter: &Painter, t: &Theme, rect: Rect) -> PanelLayout {
        painter.rect_filled(rect, 4.0, t.panel);
        painter.rect_stroke(rect, 4.0, Stroke::new(1.0, t.line), egui::StrokeKind::Inside);
        let mut top = rect.top() + TOP;
        let view_h = view_height(self.name, rect.bottom() - top);
        let mut view = None;
        if view_h > 0.0 {
            let at = Rect::from_min_max(
                pos2(rect.left() + VIEW_IN, top + VIEW_TOP),
                pos2(rect.right() - VIEW_IN, top + VIEW_TOP + view_h),
            );
            let drawn = picture(painter, t, at, self.name, self.value, self.readout, None)
                || self.own.is_some_and(|own| own(painter, t, at));
            if drawn {
                view = Some(at);
                top = at.bottom() + VIEW_GAP;
            }
        }
        let named = |name: &str| self.descs.iter().find(|d| d.name == name).map_or(0.0, |d| (self.value)(d.id));
        let big = rows::big(self.name).map(|name| (name, big_rect(rect, top)));
        if let Some((name, at)) = big {
            top += rows::BIG_ROOM;
            draw_big(painter, t, at, name, named(name) >= 0.5, self.hover);
        }
        let list = Rect::from_min_max(pos2(rect.left() + 1.0, top), pos2(rect.right() - 1.0, rect.bottom() - 4.0));
        let clipped = painter.with_clip_rect(list);
        let mut face = None;
        let placed = match view.filter(|_| self.name == "eq") {
            Some(view) => {
                let bands = eq::settings(self.value);
                let mut at = eqface::EqFace::new(view, &bands, self.band);
                let total = at.bottom + 4.0 - list.top();
                at.scroll(self.scroll);
                let open = self.open == Some(eqface::param(at.held, eq::TYPE));
                eqface::draw_face(&clipped, painter, t, &at, &bands, self.hover, open);
                let rows = at.rows.clone();
                face = Some(at);
                Placed { rows, headings: Vec::new(), total }
            }
            None => {
                let lines = rows::arranged(self.name, self.descs, lines(self.descs, |d| d.group), &named);
                place(&lines, list, rect.right() - ROW_OUT, self.scroll)
            }
        };
        for (text, at) in &placed.headings {
            heading(&clipped, t, *at, at.left(), text, t.line);
        }
        for (name, at) in &placed.rows {
            let Some(desc) = self.descs.iter().find(|d| d.name == *name) else { continue };
            let state = match (self.held == Some(*name), self.over == Some(*name)) {
                (true, _) => State::Press,
                (_, true) => State::Hover,
                _ => State::Rest,
            };
            if let Some(pair) = Pair::of(self.descs, name) {
                let (first, second) = pair.members();
                let value = |d: ParamDesc| (self.value)(d.id);
                let look = PairRow {
                    builtin: self.name,
                    pair,
                    values: (value(first), second.map_or(0.0, value)),
                    bpm: pair::PICTURE_BPM,
                    state,
                    typing: false,
                    hover: self.hover,
                    held: self.end.filter(|_| state == State::Press),
                    open: self.open == Some(first.name),
                    tags: &[],
                };
                pair_row(&clipped, t, *at, &look);
                continue;
            }
            let switches = rows::switches(self.name, desc);
            if let Some(s) = switches.filter(|s| !s.beside) {
                kit::pick::several(&clipped, t, *at, s.title, s.names, &rows::lit(self.name, name, &named), self.hover);
                continue;
            }
            let look = Row {
                builtin: self.name,
                title: desc.title,
                desc,
                value: (self.value)(desc.id),
                state,
                typing: false,
                hover: self.hover,
                open: self.open == Some(*name),
                beside: switches,
                says: None,
                tags: &[],
            };
            row(&clipped, t, *at, &look);
            if let Some(s) = switches {
                draw_beside(&clipped, t, *at, &s, &rows::lit(self.name, name, &named), self.hover);
            }
        }
        // How far the rows are scrolled, where they do not all fit.
        let track = Rect::from_min_max(pos2(rect.right() - 4.0, list.top() + 2.0), pos2(rect.right() - 2.5, list.bottom() - 2.0));
        crate::scroll::draw_bar(painter, t, track, list.height(), placed.total, self.scroll);
        PanelLayout { big, view, list, placed, eq: face }
    }
}
