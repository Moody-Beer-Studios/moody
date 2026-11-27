//! The lane under the notes shows velocity or one of the item's controllers (the design
//! page's `editor`, "the lane shows velocity or a controller", steps 1 and 2): a recording
//! keeps the mod wheel, the pedal and the bend that were played, a .mid brings its own, and
//! here they are seen and changed. An event is a dot whose value holds until the next, so
//! the lane fills under each held value: a pedal reads as blocks, a wheel as a staircase.
//! The pitch bend is drawn from its centre line.
//!
//! The lane's name is a menu (`editor.lane`): Velocity, the controllers the item has events
//! of, those the track's device map names, Pitch bend and Pressure, and Other controller…,
//! which asks in the palette. What it shows is kept per track while the app runs.
//!
//! Select takes an event (`⇧` or `⌘` adds it or takes it out) and drags the selected in time
//! and value (`⇧` finer in value, `⌘` off the grid); a band from empty space selects; `⌥`
//! draws. Draw writes an event at every grid step it passes, at the pointer's height, over
//! what was there; Erase deletes what it passes. Every other tool works as Select. Each is
//! one of the core's `control.*` actions, previewed while it is dragged.

use super::EditorLayout;
use super::press::EdPress;
use crate::app::{App, DRAW, ERASE};
use crate::context::Target;
use crate::finer::{FINE, Finer};
use crate::gestures::{CMD, Kind, editor as places};
use crate::menu::MenuItem;
use crate::palette::Choice;
use eframe::egui::{Modifiers, Pos2, Rect, Stroke, pos2, vec2};
use moody_model::{Control, ControlKind, Item, ItemId, PPQ};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The action that chooses what the lane shows.
pub(crate) const LANE: &str = "editor.lane";

/// How far a dot takes a press, points.
const REACH: f32 = 6.0;
/// The room over the highest value, so that its dot is whole.
const TOP_ROOM: f32 = 6.0;

/// What the lane under the notes shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LaneShows {
    #[default]
    Velocity,
    Control(ControlKind),
}

impl LaneShows {
    /// As the action takes it: "velocity", "cc74", "bend", "pressure".
    pub fn arg(self) -> String {
        match self {
            LaneShows::Velocity => "velocity".into(),
            LaneShows::Control(ControlKind::Cc(n)) => format!("cc{n}"),
            LaneShows::Control(ControlKind::PitchBend) => "bend".into(),
            LaneShows::Control(ControlKind::Pressure) => "pressure".into(),
            LaneShows::Control(ControlKind::Program { .. }) => "program".into(),
        }
    }

    /// What `arg` wrote, or a name: "cc74", "74", "bend", "Mod wheel".
    pub fn read(text: &str) -> Option<LaneShows> {
        let text = text.trim().to_lowercase();
        let number = text.strip_prefix("cc").unwrap_or(&text).trim();
        Some(match text.as_str() {
            "velocity" => LaneShows::Velocity,
            "bend" | "pitch bend" => LaneShows::Control(ControlKind::PitchBend),
            "pressure" | "aftertouch" => LaneShows::Control(ControlKind::Pressure),
            _ => match number.parse::<u8>() {
                Ok(n) if n <= 127 => LaneShows::Control(ControlKind::Cc(n)),
                _ => {
                    let (n, _) = CC_NAMES.iter().find(|(_, name)| name.to_lowercase() == text)?;
                    LaneShows::Control(ControlKind::Cc(*n))
                }
            },
        })
    }
}

/// The names of the controllers most instruments agree on (General MIDI's).
const CC_NAMES: [(u8, &str); 17] = [
    (0, "Bank select"),
    (1, "Mod wheel"),
    (2, "Breath"),
    (4, "Foot controller"),
    (5, "Portamento time"),
    (7, "Volume"),
    (10, "Pan"),
    (11, "Expression"),
    (64, "Sustain"),
    (65, "Portamento"),
    (66, "Sostenuto"),
    (67, "Soft pedal"),
    (71, "Resonance"),
    (72, "Release"),
    (73, "Attack"),
    (74, "Brightness"),
    (91, "Reverb send"),
];

/// What a controller is called where it has no name of its own, and its number under it
/// when the name is not the number: ("Mod wheel", "CC 1"), ("CC 20", "").
fn kind_names(kind: ControlKind) -> (String, String) {
    match kind {
        ControlKind::Cc(n) => match CC_NAMES.iter().find(|(m, _)| *m == n) {
            Some((_, name)) => (name.to_string(), format!("CC {n}")),
            None => (format!("CC {n}"), String::new()),
        },
        ControlKind::PitchBend => ("Pitch bend".into(), String::new()),
        ControlKind::Pressure => ("Pressure".into(), String::new()),
        ControlKind::Program { .. } => ("Program".into(), String::new()),
    }
}

/// The lane's parts as laid out: what it shows and its events, for drawing, the pointer
/// and tests.
#[derive(Clone, Debug, Default)]
pub struct ControlLane {
    pub kind: Option<ControlKind>,
    /// Its name and the controller's number under it, as the lane's name shows them.
    pub name: String,
    pub number: String,
    /// The events of that kind heard in the item, by their place among its events, where
    /// each dot is and its value, in time order; some may be out of sight.
    pub events: Vec<(usize, Pos2, u16)>,
    /// Where the item ends: the last value holds to there.
    pub end_x: f32,
}

impl EditorLayout {
    /// The height in the lane of `value` of a controller whose values go to `most`.
    pub fn control_y(&self, value: u16, most: u16) -> f32 {
        let lane = self.velocity;
        lane.bottom() - (lane.height() - TOP_ROOM) * value as f32 / most.max(1) as f32
    }

    /// The dot of event `n` of the item, when the lane shows its kind.
    pub fn event(&self, n: usize) -> Option<Pos2> {
        self.control.events.iter().find(|(i, ..)| *i == n).map(|(_, p, _)| *p)
    }
}

fn value_at(layout: &EditorLayout, y: f32, most: u16) -> u16 {
    let lane = layout.velocity;
    let v = (lane.bottom() - y) / (lane.height() - TOP_ROOM) * most as f32;
    v.round().clamp(0.0, most as f32) as u16
}

fn csv<T: ToString>(values: impl IntoIterator<Item = T>) -> String {
    values.into_iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

impl App {
    /// What the lane under the notes shows for the track of `item`.
    pub(crate) fn lane_shows(&self, item: ItemId) -> LaneShows {
        let track = self.session.project().item(item).map(|p| p.track.id);
        track.and_then(|t| self.editor.lanes.get(&t).copied()).unwrap_or_default()
    }

    /// What the lane is called: the track's device map's name for the controller, else
    /// its usual one; and the number under it.
    fn control_names(&self, item: ItemId, kind: ControlKind) -> (String, String) {
        let (name, number) = kind_names(kind);
        let map = self.session.project().item(item).and_then(|p| p.track.props.device_map.clone());
        let named = map
            .and_then(|id| self.device_maps.list.iter().find(|m| m.id == id))
            .and_then(|m| m.controllers.iter().find(|c| c.control == kind))
            .map(|c| c.name.clone());
        match named {
            Some(named) if number.is_empty() => (named, name),
            Some(named) => (named, number),
            None => (name, number),
        }
    }

    /// The lane's parts for `item`, as it lies (before a drag, when `rest`).
    pub(super) fn control_lane(&self, layout: &EditorLayout, item: &Item) -> ControlLane {
        let LaneShows::Control(kind) = self.lane_shows(item.id) else { return ControlLane::default() };
        let (name, number) = self.control_names(item.id, kind);
        let mut out = ControlLane { kind: Some(kind), name, number, events: Vec::new(), end_x: layout.x_of(item.end()) };
        let Some(midi) = item.midi() else { return out };
        let tempo = self.tempo();
        let window = midi.window(item.start, item.end(), &tempo);
        let most = Control::max(kind);
        for (n, c) in midi.clip.controls.iter().enumerate() {
            if c.kind == kind && moody_model::Midi::starts_in(c.at, window) {
                let x = layout.x_of(midi.secs_of(item.start, c.at as f64, &tempo));
                out.events.push((n, pos2(x, layout.control_y(c.value, most)), c.value));
            }
        }
        out
    }

    /// The beats from the start of `item` to `secs`.
    fn beat_in(&self, item: &Item, secs: f64) -> f64 {
        let tempo = self.tempo();
        let Some(midi) = item.midi() else { return 0.0 };
        (midi.tick_at(item.start, secs, &tempo) - midi.tick_at(item.start, item.start, &tempo)) / PPQ as f64
    }

    fn selected_events(&self, item: ItemId) -> BTreeSet<usize> {
        self.session.view().selection.controls.iter().filter(|(i, _)| *i == item).map(|(_, n)| *n).collect()
    }

    /// Selects `events` of `item`, and no notes.
    fn select_events(&mut self, item: ItemId, events: impl IntoIterator<Item = usize>) {
        let selection = &mut self.session.view_mut().selection;
        selection.controls = events.into_iter().map(|n| (item, n)).collect();
        selection.notes.clear();
    }

    /// The press on the lane's name: its menu, on the press.
    pub(super) fn press_lane_name(&mut self, layout: &EditorLayout) {
        self.did(places::LANE_NAME, Kind::Click);
        let r = layout.velocity_label;
        self.open_context_on(pos2(r.left(), r.top() + 18.0), Target::EditorLane);
    }

    /// A press in the lane while it shows a controller.
    pub(super) fn press_control(&mut self, p: Pos2, layout: &EditorLayout, item: &Item, mods: Modifiers) {
        let lane = &layout.control;
        let Some(kind) = lane.kind else { return };
        let near = lane.events.iter().filter(|(_, at, _)| (*at - p).length() <= REACH && layout.velocity.contains(*at));
        let hit = near.min_by(|a, b| (a.1 - p).length().total_cmp(&(b.1 - p).length())).copied();
        let place = if hit.is_some() { places::CONTROL_EVENT } else { places::CONTROL_LANE };
        let id = item.id;
        if self.tool == ERASE {
            self.did(place, Kind::Click);
            self.editor.press = EdPress::ControlErase { which: Vec::new(), last: None };
            return self.drag_control_erase(p, layout);
        }
        if self.tool == DRAW || (mods.alt && hit.is_none()) {
            self.did(place, Kind::Click);
            self.select_events(id, []);
            self.editor.press = EdPress::ControlDraw { drawn: BTreeMap::new(), last: None };
            return self.drag_control_draw(p, layout, item, kind);
        }
        self.press_on(place);
        let selected = self.selected_events(id);
        let Some((n, at, value)) = hit else {
            let add = mods.shift || mods.command;
            self.editor.press =
                EdPress::ControlBand { at: p, base: if add { selected } else { BTreeSet::new() }, add, moved: false };
            return;
        };
        if mods.shift || mods.command {
            self.does(Kind::Click);
            let mut events = selected;
            if !events.remove(&n) {
                events.insert(n);
            }
            return self.select_events(id, events);
        }
        let only = selected.contains(&n) && selected.len() > 1;
        if !selected.contains(&n) {
            self.select_events(id, [n]);
        }
        let which: Vec<usize> = if only { selected.into_iter().collect() } else { vec![n] };
        let secs = layout.time_at(at.x);
        self.editor.press = EdPress::ControlMove {
            at: p,
            grabbed: (n, secs, value),
            which,
            finer: Finer::new(p, mods.shift),
            moved: false,
            only,
        };
    }

    /// The drag of a press that `press_control` took.
    pub(super) fn drag_control(&mut self, p: Pos2, layout: &EditorLayout, mods: Modifiers) {
        let Some(id) = layout.item else { return };
        let Some(item) = self.editor_rest_item(id) else { return };
        let Some(kind) = layout.control.kind else { return };
        match &mut self.editor.press {
            EdPress::ControlDraw { .. } => self.drag_control_draw(p, layout, &item, kind),
            EdPress::ControlErase { .. } => self.drag_control_erase(p, layout),
            EdPress::ControlBand { at, base, add, moved } => {
                let started = !*moved && (p - *at).length() > 3.0;
                *moved |= started;
                if !*moved {
                    return;
                }
                let band = Rect::from_two_pos(*at, p);
                let mut events: BTreeSet<usize> = if *add { base.clone() } else { BTreeSet::new() };
                events.extend(layout.control.events.iter().filter(|(_, at, _)| band.contains(*at)).map(|(n, ..)| *n));
                if started {
                    self.does(Kind::Drag);
                }
                self.select_events(id, events);
            }
            EdPress::ControlMove { at, grabbed, which, finer, moved, .. } => {
                let started = !*moved && (p - *at).length() > 3.0;
                *moved |= started;
                if !*moved {
                    return;
                }
                let (at, (_, secs, value), which) = (*at, *grabbed, which.clone());
                let dy = finer.moved(p, mods.shift, FINE).y;
                if started {
                    self.does_live(Kind::Drag, CMD);
                }
                let most = Control::max(kind);
                let to = self.editor_place(layout, layout.x_of(secs) + p.x - at.x, !mods.command);
                let to = to.clamp(item.start, item.end() - 1e-6);
                let beats = self.beat_in(&item, to) - self.beat_in(&item, secs);
                let by = (-dy / (layout.velocity.height() - TOP_ROOM) * most as f32).round() as i64;
                let now = (value as i64 + by).clamp(0, most as i64);
                let (name, _) = self.control_names(id, kind);
                self.editor.label = Some(format!("{name} {now} · {}", self.editor_position(to)));
                let args = json!({ "item": id.to_string(), "events": csv(&which), "beats": beats, "by": by });
                self.editor_preview("control.move", args);
            }
            _ => {}
        }
    }

    /// Draw: an event at every grid step the pointer has passed, at its height there.
    fn drag_control_draw(&mut self, p: Pos2, layout: &EditorLayout, item: &Item, kind: ControlKind) {
        let tempo = self.tempo();
        let step = self.editor_grid();
        let EdPress::ControlDraw { drawn, last } = &mut self.editor.press else { return };
        let most = Control::max(kind);
        let x = p.x.clamp(layout.velocity.left(), layout.velocity.right());
        let beat = tempo.beat_at(layout.time_at(x));
        let k = (beat / step + 1e-9).floor() as i64;
        let value = value_at(layout, p.y, most);
        // A quick stroke skips steps: those between take the heights in between.
        let (from_k, from_v) = last.unwrap_or((k, value));
        let (lo, hi) = (from_k.min(k), from_k.max(k));
        for at in lo..=hi {
            let f = if hi == lo { 1.0 } else { (at - from_k) as f32 / (k - from_k) as f32 };
            drawn.insert(at, (from_v as f32 + (value as f32 - from_v as f32) * f).round() as u16);
        }
        *last = Some((k, value));
        let (first, last_beat) = (tempo.beat_at(item.start), tempo.beat_at(item.end()));
        let inside: Vec<(f64, u16)> = drawn
            .iter()
            .map(|(k, v)| (*k as f64 * step, *v))
            .filter(|(b, _)| *b >= first - 1e-9 && *b < last_beat - 1e-9)
            .map(|(b, v)| (b - first, v))
            .collect();
        if inside.len() > 1 {
            self.editor_drags();
        }
        let Some(&(_, now)) = inside.iter().find(|(b, _)| ((b + first) / step).round() as i64 == k).or(inside.last()) else {
            return;
        };
        let (name, _) = self.control_names(item.id, kind);
        self.editor.label = Some(format!("{name} {now}"));
        let args = json!({
            "item": item.id.to_string(),
            "kind": LaneShows::Control(kind).arg(),
            "beats": csv(inside.iter().map(|(b, _)| format!("{b}"))),
            "values": csv(inside.iter().map(|(_, v)| *v)),
        });
        self.editor_preview("control.draw", args);
    }

    /// Erase: every event the pointer passes within reach of.
    fn drag_control_erase(&mut self, p: Pos2, layout: &EditorLayout) {
        let Some(id) = layout.item else { return };
        // The events as before the press: their places are what the action names.
        let Some(item) = self.editor_rest_item(id) else { return };
        let lane = self.control_lane(layout, &item);
        let EdPress::ControlErase { which, last } = &mut self.editor.press else { return };
        // Along the way from where the pointer was last: a quick stroke passes dots between.
        let from = last.replace(p).unwrap_or(p);
        let off = |at: Pos2| {
            let d = p - from;
            let t = if d.length_sq() > 0.0 { ((at - from).dot(d) / d.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
            (from + d * t - at).length()
        };
        let near = lane.events.iter().filter(|(_, at, _)| off(*at) <= REACH || (at.x - p.x).abs() <= 2.0);
        let mut added = false;
        for (n, ..) in near {
            if !which.contains(n) {
                which.push(*n);
                added = true;
            }
        }
        if !added {
            return;
        }
        let events = csv(which.iter());
        if which.len() > 1 {
            self.editor_drags();
        }
        self.editor_preview("control.delete", json!({ "item": id.to_string(), "events": events }));
    }

    /// Letting go of a press that `press_control` took and that never moved.
    pub(super) fn release_control(&mut self, press: &EdPress, id: ItemId) {
        match press {
            EdPress::ControlMove { moved: false, grabbed: (n, ..), only, .. } => {
                self.does(Kind::Click);
                // A click on one of several selected selects it alone.
                if *only {
                    self.select_events(id, [*n]);
                }
            }
            EdPress::ControlBand { moved: false, add, .. } => {
                self.does(Kind::Click);
                if !add {
                    self.select_events(id, []);
                }
            }
            _ => {}
        }
    }

    /// The lines of the lane's menu, the one shown ticked, those the item has events of
    /// marked with a dot and how many.
    pub(crate) fn editor_lane_lines(&self) -> Vec<(MenuItem, Value)> {
        let Some(item) = self.editor_item().and_then(|id| self.session.project().item(id)).map(|p| p.item.clone()) else {
            return Vec::new();
        };
        let shown = self.lane_shows(item.id);
        let mut kinds: Vec<(ControlKind, usize)> = Vec::new();
        for c in item.midi().map(|m| m.clip.controls.as_slice()).unwrap_or_default() {
            if matches!(c.kind, ControlKind::Program { .. }) {
                continue;
            }
            match kinds.iter_mut().find(|(k, _)| *k == c.kind) {
                Some((_, n)) => *n += 1,
                None => kinds.push((c.kind, 1)),
            }
        }
        kinds.sort_by_key(|(k, _)| *k);
        let map = self.session.project().item(item.id).and_then(|p| p.track.props.device_map.clone());
        let named = map.and_then(|id| self.device_maps.list.iter().find(|m| m.id == id).cloned());
        for c in named.iter().flat_map(|m| m.controllers.iter()) {
            if !matches!(c.control, ControlKind::Program { .. }) && kinds.iter().all(|(k, _)| *k != c.control) {
                kinds.push((c.control, 0));
            }
        }
        for kind in [ControlKind::PitchBend, ControlKind::Pressure] {
            if kinds.iter().all(|(k, _)| *k != kind) {
                kinds.push((kind, 0));
            }
        }
        if let LaneShows::Control(kind) = shown
            && kinds.iter().all(|(k, _)| *k != kind)
        {
            kinds.insert(0, (kind, 0));
        }
        let tick = |on: bool, title: &str| if on { format!("✓ {title}") } else { title.to_string() };
        let line = |title: String, shortcut: Option<String>, args: Value| {
            (MenuItem::Action { id: LANE, title, shortcut, enabled: true }, args)
        };
        let mut lines = vec![line(tick(shown == LaneShows::Velocity, "Velocity"), None, json!({ "shows": "velocity" }))];
        for (kind, count) in kinds {
            let (name, number) = self.control_names(item.id, kind);
            let says = match count {
                0 => number,
                n => format!("{number} ● {n}").trim().to_string(),
            };
            let shows = LaneShows::Control(kind);
            lines.push(line(tick(shown == shows, &name), Some(says).filter(|s| !s.is_empty()), json!({ "shows": shows.arg() })));
        }
        lines.push((MenuItem::Separator, Value::Null));
        lines.push(line("Other controller…".into(), None, Value::Null));
        lines
    }

    /// `editor.lane`: what the lane shows for the Editor's track.
    pub(crate) fn lane_command(&mut self, args: &Value) {
        let Some(item) = self.editor_item() else {
            self.message = "the Editor has no MIDI item to show a lane of".into();
            return;
        };
        let text = args.get("shows").and_then(Value::as_str).unwrap_or_default();
        let Some(shows) = LaneShows::read(text) else {
            self.message = format!("“{text}” is not something the lane shows: velocity, cc0 to cc127, bend or pressure");
            return;
        };
        let Some(track) = self.session.project().item(item).map(|p| p.track.id) else { return };
        self.editor.lanes.insert(track, shows);
        self.message = match shows {
            LaneShows::Velocity => "The lane shows velocity".into(),
            LaneShows::Control(kind) => format!("The lane shows {}", self.control_names(item, kind).0),
        };
    }

    /// What the palette offers for `editor.lane`: velocity, the controllers the item has
    /// events of, then all 128 and the bend and the pressure.
    pub(crate) fn lane_choices(&self, id: &str, param: &str) -> Option<Vec<Choice>> {
        if (id, param) != (LANE, "shows") {
            return None;
        }
        let item = self.editor_item();
        let has: BTreeSet<ControlKind> = item
            .and_then(|id| self.session.project().item(id))
            .and_then(|p| p.item.midi().map(|m| m.clip.controls.iter().map(|c| c.kind).collect()))
            .unwrap_or_default();
        let mut kinds: Vec<ControlKind> = (0..=127).map(ControlKind::Cc).collect();
        kinds.extend([ControlKind::PitchBend, ControlKind::Pressure]);
        kinds.sort_by_key(|k| !has.contains(k));
        let mut out = vec![Choice::new("Velocity", "velocity")];
        for kind in kinds {
            let (name, number) = match item {
                Some(item) => self.control_names(item, kind),
                None => kind_names(kind),
            };
            let note = if has.contains(&kind) { format!("{number} ● in this item").trim().to_string() } else { number };
            out.push(Choice::new(name, LaneShows::Control(kind).arg()).noted(&note));
        }
        Some(out)
    }

    /// A key of the Editor while events, not notes, are selected: `⌫` deletes them and
    /// `⌥↑` `⌥↓` change their values. None when the key is the notes'.
    pub(crate) fn control_key(&self, id: &str, args: &Value) -> Option<(String, Value)> {
        let item = self.editor_item()?;
        let view = self.session.view();
        if view.selection.controls.iter().all(|(i, _)| *i != item) || view.selection.notes.iter().any(|(i, _)| *i == item) {
            return None;
        }
        let item = item.to_string();
        match id {
            "note.delete" => Some(("control.delete".into(), json!({ "item": item }))),
            "note.adjust_velocity" => {
                let by = args.get("by").and_then(Value::as_f64).unwrap_or(0.0);
                Some(("control.set_value".into(), json!({ "item": item, "by": by })))
            }
            _ => None,
        }
    }

    /// The lane while it shows a controller: a dot an event, its value held as a step to the
    /// next, filled to the foot (to the centre line for the bend).
    pub(super) fn draw_control_lane(&self, painter: &eframe::egui::Painter, layout: &EditorLayout, item: &Item) {
        let t = &self.theme;
        let lane = layout.velocity;
        let control = &layout.control;
        let Some(kind) = control.kind else { return };
        let most = Control::max(kind);
        let clip = painter.with_clip_rect(lane);
        let base = match kind {
            ControlKind::PitchBend => layout.control_y(8192, most),
            _ => lane.bottom(),
        };
        if kind == ControlKind::PitchBend {
            clip.line_segment([pos2(lane.left(), base), pos2(lane.right(), base)], Stroke::new(1.0, t.faint.gamma_multiply(0.5)));
        }
        let selected = self.selected_events(item.id);
        for (i, (_, at, _)) in control.events.iter().enumerate() {
            let next = control.events.get(i + 1).map_or(control.end_x, |(_, p, _)| p.x);
            let w = (next - at.x).max(1.0);
            let fill = Rect::from_min_max(pos2(at.x, at.y.min(base)), pos2(at.x + w, at.y.max(base)));
            clip.rect_filled(fill, 0.0, t.accent.gamma_multiply(0.22));
            clip.rect_filled(Rect::from_min_size(pos2(at.x, at.y - 1.0), vec2(w, 2.0)), 0.0, t.accent.gamma_multiply(0.9));
        }
        for (n, at, _) in &control.events {
            match selected.contains(n) {
                true => clip.circle_filled(*at, 3.5, t.text),
                false => clip.circle_filled(*at, 2.5, t.accent),
            };
        }
        if control.events.is_empty() {
            let says = format!("No {} in this item: the Draw tool or an ⌥-drag draws it", control.name.to_lowercase());
            let font = eframe::egui::FontId::proportional(10.0);
            let galley = crate::scroll::fitted(painter, says, font, t.faint, lane.width() - 20.0);
            clip.galley(pos2(lane.left() + 10.0, lane.center().y - galley.size().y / 2.0), galley, t.faint);
        }
    }
}
