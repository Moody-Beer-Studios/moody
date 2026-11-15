//! Context menus (A-11): a right click, or a `⌃`-click that did not move, lists the actions
//! that apply to what is under the pointer. What is under it is made the target first, as
//! a plain click would; then the menu is a hand-written list of actions for that kind of
//! thing, run through the same path as the palette (`App::run_menu_with`).

use crate::app::App;
use crate::menu::MenuItem;
use eframe::egui::{self, Align2, Color32, FontId, Key, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use moody_model::{AutoId, CompId, FxId, ItemId, LaneId, SectionId, SendId};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const ROW_H: f32 = 24.0;
const SEPARATOR_H: f32 = 9.0;
const PAD: f32 = 4.0;
const MIN_WIDTH: f32 = 200.0;
/// The room kept between the menu and the window's edge.
const MARGIN: f32 = 4.0;

/// What the pointer was over when the menu was opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Target {
    Item,
    Crossfade,
    Comp(CompId),
    /// An item in a lane row of a track with takes.
    TakeItem,
    /// The header of a take lane; whether it is the main lane.
    TakeLane(LaneId, bool),
    TrackHeader,
    Ruler,
    Section(SectionId),
    Marker(SectionId),
    /// A tempo point or a signature, by the bar it is at counted from 1.
    Tempo(u32),
    Signature(u32),
    /// A key change, by the bar it is at counted from 1.
    Key(u32),
    /// The part of the Sections, Signature or Tempo lane that holds nothing.
    SectionsLane,
    SignatureLane,
    KeyLane,
    TempoLane,
    /// The part of a track lane that holds nothing.
    EmptyLane,
    /// A mixer strip of a track, which is selected first, as a header is.
    Strip,
    /// The master's strip.
    Master,
    /// An fx and a send on a strip; a plug-in's fx offers its editor too.
    Fx(FxId),
    Plugin(FxId),
    Send(SendId),
    /// An automation row, header or lane.
    Automation(AutoId),
    /// The foot of the track list (T-10).
    Foot,
}

const ITEM: &[&str] = &[
    "item.split_at_cursor",
    "item.glue",
    "item.duplicate",
    "-",
    "item.toggle_mute",
    "item.toggle_reverse",
    "item.render_in_place",
    "item.set_gain",
    "item.even_out_levels",
    "item.set_fade_in",
    "item.set_fade_out",
    "-",
    "item.split_at_transients",
    "item.quantize_transients",
    "item.align_to_track",
    "item.set_transient_sensitivity",
    "transients.toggle",
    "-",
    "item.set_stretch",
    "item.toggle_varispeed",
    "item.clear_warp",
    "-",
    "item.rename",
    "-",
    "item.delete",
];
const CROSSFADE: &[&str] =
    &["crossfade.set_length", "crossfade.set_shape", "-", "item.split_at_cursor", "item.toggle_mute", "-", "item.delete"];
const COMP: &[&str] = &[
    "item.split_at_cursor",
    "comp.flatten",
    "-",
    "comp.set_gain",
    "comp.set_fade_in",
    "comp.set_fade_out",
    "-",
    "item.toggle_mute",
    "item.toggle_reverse",
    "item.render_in_place",
    "takes.toggle",
    "-",
    "item.delete",
];
const TAKE_ITEM: &[&str] = &[
    "item.split_at_cursor",
    "item.toggle_mute",
    "item.toggle_reverse",
    "item.render_in_place",
    "item.set_fade_in",
    "item.set_fade_out",
    "-",
    "item.rename",
    "-",
    "item.delete",
];
const TAKE_LANE: &[&str] = &[
    "take.audition",
    "take.toggle_mute",
    "take.rename",
    "take.move",
    "-",
    "take.remove",
    "-",
    "takes.toggle",
    "takes.toggle_all",
];
/// The main lane cannot be renamed, moved or removed.
const MAIN_LANE: &[&str] = &["take.audition", "take.toggle_mute", "-", "takes.toggle", "takes.toggle_all"];
const TRACK_HEADER: &[&str] = &[
    "track.rename",
    "track.set_colour",
    "-",
    "track.toggle_mute",
    "track.toggle_solo",
    "track.toggle_arm",
    "-",
    "track.open_instrument",
    "track.freeze",
    "track.unfreeze",
    "-",
    "track.add",
    "track.duplicate",
    "track.duplicate_empty",
    "-",
    "takes.toggle",
    "automation.add",
    "automation.set_mode",
    "-",
    "track.hide",
    "track.show_only",
    "set.save",
    "-",
    "group.toggle",
    "group.toggle_suspended",
    "-",
    "track.delete",
];
const RULER: &[&str] = &[
    "range.toggle",
    "range.clear",
    "range.from_selection",
    "-",
    "range.cut",
    "range.copy",
    "range.paste",
    "range.delete_time",
    "range.insert_silence",
    "range.duplicate",
    "-",
    "transport.toggle_loop",
    "cursor.to_range_start",
    "-",
    "marker.add",
    "section.add",
    "-",
    "tempo.set",
    "tempo.set_signature",
];
const SECTION: &[&str] = &[
    "section.rename",
    "section.set_colour",
    "-",
    "section.move_earlier",
    "section.move_later",
    "section.duplicate",
    "-",
    "section.add",
    "marker.add",
    "-",
    "section.remove",
    "section.delete_time",
];
const MARKER: &[&str] = &["section.rename", "section.set_colour", "-", "marker.add", "-", "section.remove"];
const TEMPO: &[&str] = &["tempo.set", "tempo.move_point", "tempo.remove_point", "-", "click.toggle"];
const SIGNATURE: &[&str] = &["tempo.set_signature", "tempo.move_signature", "tempo.remove_signature"];
const SECTIONS_LANE: &[&str] =
    &["section.add", "marker.add", "-", "cursor.previous_section", "cursor.next_section", "-", "range.from_selection"];
const SIGNATURE_LANE: &[&str] = &["tempo.set_signature"];
const KEY: &[&str] = &["key.set", "key.move", "key.remove"];
const KEY_LANE: &[&str] = &["key.set"];
const TEMPO_LANE: &[&str] = &["tempo.set", "-", "click.toggle", "click.add_region"];
const EMPTY_LANE: &[&str] = &[
    "select.all_items",
    "range.from_selection",
    "range.clear",
    "-",
    "range.cut",
    "range.copy",
    "range.paste",
    "range.delete_time",
    "range.insert_silence",
    "range.duplicate",
    "-",
    "marker.add",
    "section.add",
    "-",
    "track.add",
    "takes.toggle_all",
    "track.show_all",
    "-",
    "view.zoom_in",
    "view.zoom_out",
];
const STRIP: &[&str] = &[
    "track.toggle_mute",
    "track.toggle_solo",
    "track.toggle_arm",
    "track.toggle_phase",
    "-",
    "track.open_instrument",
    "track.freeze",
    "track.unfreeze",
    "-",
    "fx.add",
    "send.add",
    "track.set_output",
    "track.set_format",
    "-",
    "track.rename",
    "track.set_colour",
    "-",
    "track.hide",
    "track.show_only",
    "-",
    "track.delete",
];
/// The foot of the track list, while tracks are hidden or a set is shown.
const FOOT: &[&str] = &["track.show_all", "track.show", "-", "set.recall", "set.update", "set.save"];
const MASTER: &[&str] = &["master.set_gain", "fx.add", "track.set_output"];
const FX: &[&str] = &["fx.toggle_bypass", "-", "fx.remove"];
const PLUGIN: &[&str] = &[crate::commands::OPEN_EDITOR, "-", "fx.toggle_bypass", "-", "fx.remove"];
const SEND: &[&str] = &["send.toggle_pre", "send.toggle_mute", "-", "send.remove"];
const AUTOMATION: &[&str] = &[
    "automation.clear_range",
    "automation.move_range",
    "-",
    "automation.set_mode",
    "automation.add",
    "automation.toggle",
    "-",
    "automation.rename",
    "automation.remove",
];

/// Every list above, for the test that all their ids exist.
#[cfg(test)]
pub(crate) const LISTS: &[&[&str]] = &[
    ITEM,
    CROSSFADE,
    COMP,
    TAKE_ITEM,
    TAKE_LANE,
    MAIN_LANE,
    TRACK_HEADER,
    RULER,
    SECTION,
    MARKER,
    TEMPO,
    SIGNATURE,
    SECTIONS_LANE,
    SIGNATURE_LANE,
    KEY,
    KEY_LANE,
    TEMPO_LANE,
    EMPTY_LANE,
    STRIP,
    MASTER,
    FX,
    PLUGIN,
    SEND,
    AUTOMATION,
    FOOT,
];

impl Target {
    fn list(self) -> &'static [&'static str] {
        match self {
            Target::Item => ITEM,
            Target::Crossfade => CROSSFADE,
            Target::Comp(_) => COMP,
            Target::TakeItem => TAKE_ITEM,
            Target::TakeLane(_, false) => TAKE_LANE,
            Target::TakeLane(_, true) => MAIN_LANE,
            Target::TrackHeader => TRACK_HEADER,
            Target::Ruler => RULER,
            Target::Section(_) => SECTION,
            Target::Marker(_) => MARKER,
            Target::Tempo(_) => TEMPO,
            Target::Signature(_) => SIGNATURE,
            Target::SectionsLane => SECTIONS_LANE,
            Target::SignatureLane => SIGNATURE_LANE,
            Target::Key(_) => KEY,
            Target::KeyLane => KEY_LANE,
            Target::TempoLane => TEMPO_LANE,
            Target::EmptyLane => EMPTY_LANE,
            Target::Strip => STRIP,
            Target::Master => MASTER,
            Target::Fx(_) => FX,
            Target::Plugin(_) => PLUGIN,
            Target::Send(_) => SEND,
            Target::Automation(_) => AUTOMATION,
            Target::Foot => FOOT,
        }
    }

    /// What the target already says about the actions it is offered: an entry takes those
    /// of these arguments that it has, and then needs no asking for them.
    fn given(self) -> Value {
        match self {
            Target::Comp(id) => json!({ "comp": id.to_string() }),
            Target::TakeLane(id, _) => json!({ "lane": id.to_string() }),
            Target::Section(id) | Target::Marker(id) => json!({ "id": id.to_string() }),
            Target::Tempo(bar) | Target::Signature(bar) | Target::Key(bar) => json!({ "at_bar": bar, "from_bar": bar }),
            Target::Master => json!({ "track": "master" }),
            Target::Fx(id) | Target::Plugin(id) => json!({ "fx": id.to_string() }),
            Target::Send(id) => json!({ "send": id.to_string() }),
            Target::Automation(id) => json!({ "lane": id.to_string() }),
            _ => Value::Null,
        }
    }
}

/// An open context menu.
pub(crate) struct ContextMenu {
    at: Pos2,
    target: Target,
    /// The highlighted line: under the pointer when it last moved, or reached by keys.
    selected: Option<usize>,
    /// Opened this frame: the press that opened it is not for its lines.
    fresh: bool,
    /// Where it was drawn last frame.
    frame: Rect,
}

impl App {
    /// What the open menu lists, with the arguments each line is run with.
    fn context_lines(&self, menu: &ContextMenu) -> Vec<(MenuItem, Value)> {
        let given = menu.target.given();
        let entries = self.entries();
        let mut lines: Vec<(MenuItem, Value)> = Vec::new();
        for id in menu.target.list() {
            if *id == "-" {
                // Never first, and never two in a row.
                if lines.last().is_some_and(|(item, _)| *item != MenuItem::Separator) {
                    lines.push((MenuItem::Separator, Value::Null));
                }
                continue;
            }
            // A command only menus reach is found too: the plug-in's editor.
            let Some(entry) = entries.iter().copied().find(|e| e.id == *id).or_else(|| self.entry_of(id)) else { continue };
            // Only the arguments the action has: the others are not for it.
            let own: serde_json::Map<String, Value> = match &given {
                Value::Object(map) => map
                    .iter()
                    .filter(|(k, _)| entry.params.iter().any(|p| p.name == k.as_str()))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
                _ => Default::default(),
            };
            let args = if own.is_empty() { Value::Null } else { Value::Object(own) };
            lines.push((self.menu_item(&entry, &args), args));
        }
        while lines.last().is_some_and(|(item, _)| *item == MenuItem::Separator) {
            lines.pop();
        }
        lines
    }

    /// What the open context menu lists, as the menu bar's lines are.
    pub fn context_menu(&self) -> Option<Vec<MenuItem>> {
        let menu = self.context.as_ref()?;
        Some(self.context_lines(menu).into_iter().map(|(item, _)| item).collect())
    }

    /// Where the open context menu was drawn.
    pub fn context_menu_rect(&self) -> Option<Rect> {
        self.context.as_ref().map(|menu| menu.frame)
    }

    /// Opens the menu at `p`, after making what is there the target as a click would:
    /// an unselected item, comp, take or header becomes the selection, one that is
    /// selected keeps it with all that goes with it, and on empty space the playhead goes
    /// there and the selection ends.
    pub(crate) fn open_context_menu(&mut self, p: Pos2, snap: bool) {
        self.finish_rename(true);
        self.finish_lane_edit(true);
        let Some(target) = self.target_at(p, snap) else { return };
        self.press = crate::timeline::Press::None;
        self.input_menu = None;
        self.context = Some(ContextMenu { at: p, target, selected: None, fresh: true, frame: Rect::NOTHING });
    }

    /// Opens the menu of `target` at `p`, which the caller has already made the target.
    pub(crate) fn open_context_on(&mut self, p: Pos2, target: Target) {
        self.finish_rename(true);
        self.finish_lane_edit(true);
        self.press = crate::timeline::Press::None;
        self.input_menu = None;
        self.context = Some(ContextMenu { at: p, target, selected: None, fresh: true, frame: Rect::NOTHING });
    }

    fn target_at(&mut self, p: Pos2, snap: bool) -> Option<Target> {
        let (lanes, window) = (self.lanes, self.window);
        if !window.contains(p) {
            return None;
        }
        let at = |app: &App| app.time_of(lanes, p.x);
        let place = |app: &mut App| {
            let secs = app.place_near(at(app), snap, &app.snap_points(false, false));
            app.act("cursor.set", json!({ "seconds": secs }));
        };
        if self.ruler_rect(lanes).contains(p) {
            place(self);
            return Some(Target::Ruler);
        }
        // Over the headers it is drawn over, and selecting nothing.
        if self.foot_rect().is_some_and(|r| r.contains(p)) {
            return Some(Target::Foot);
        }
        if let Some(target) = self.lane_target(lanes, p, snap) {
            return Some(target);
        }
        let rows = self.rows();
        if let Some(row) = self.auto_row_at(lanes, p) {
            // Its track is what `automation.add` and the mode work on.
            self.session.view_mut().selection.tracks = [row.track].into();
            self.track_anchor = Some(row.track);
            return Some(Target::Automation(row.lane));
        }
        if p.x < lanes.left() && p.y >= lanes.top() {
            let spot = self.spot(p.y - lanes.top() + self.scroll_y)?;
            let row = self.track_rows().into_iter().nth(spot.row)?;
            if let Some(&lane) = spot.lane.and_then(|n| row.lanes.get(n)) {
                return Some(Target::TakeLane(lane, row.lanes.first() == Some(&lane)));
            }
            if !self.session.view().selection.tracks.contains(&row.track) {
                self.session.view_mut().selection.tracks = [row.track].into();
                self.track_anchor = Some(row.track);
            }
            return Some(Target::TrackHeader);
        }
        if !lanes.contains(p) {
            return None;
        }
        // What a press would find, with any tool: a selected one keeps the selection.
        let selected = |app: &App, id: ItemId| app.session.view().selection.items.contains(&id);
        if let Some((x, _)) = self.crossfade_at(lanes, p, &rows) {
            if !selected(self, x.earlier) && !selected(self, x.later) {
                let selection = &mut self.session.view_mut().selection;
                (selection.items, selection.comps) = ([x.earlier, x.later].into(), BTreeSet::new());
            }
            return Some(Target::Crossfade);
        }
        let item = self.item_hit(lanes, p, &rows).map(|id| (id, Target::Item));
        let item = item.or_else(|| self.lane_hit(p, lanes).map(|(id, _)| (id, Target::TakeItem)));
        if let Some((id, target)) = item {
            if !selected(self, id) {
                let selection = &mut self.session.view_mut().selection;
                (selection.items, selection.comps) = ([id].into(), BTreeSet::new());
            }
            return Some(target);
        }
        if let Some(hit) = self.comp_hit(lanes, p, &rows) {
            let id = hit.comp.id;
            if !self.session.view().selection.comps.contains(&id) {
                let selection = &mut self.session.view_mut().selection;
                (selection.comps, selection.items) = ([id].into(), BTreeSet::new());
            }
            return Some(Target::Comp(id));
        }
        self.act("select.none", Value::Null);
        place(self);
        Some(Target::EmptyLane)
    }

    /// Keys while the menu is open: they move in it, and nothing else reacts.
    pub(crate) fn context_input(&mut self, events: &[egui::Event]) {
        for event in events {
            let egui::Event::Key { key, physical_key, pressed: true, .. } = event else { continue };
            let Some(menu) = &self.context else { return };
            let lines = self.context_lines(menu);
            let usable = |n: usize| matches!(&lines[n].0, MenuItem::Action { enabled: true, .. });
            let current = menu.selected;
            let step = |forward: bool| {
                let order: Vec<usize> = (0..lines.len()).collect();
                let order: Vec<usize> = match (forward, current) {
                    (true, Some(at)) => order.into_iter().filter(|n| *n > at).collect(),
                    (true, None) => order,
                    (false, Some(at)) => order.into_iter().filter(|n| *n < at).rev().collect(),
                    (false, None) => order.into_iter().rev().collect(),
                };
                order.into_iter().find(|n| usable(*n)).or(current)
            };
            match physical_key.unwrap_or(*key) {
                Key::Escape => self.context = None,
                Key::ArrowDown => self.context.as_mut().unwrap().selected = step(true),
                Key::ArrowUp => self.context.as_mut().unwrap().selected = step(false),
                Key::Enter => {
                    if let Some(n) = current.filter(|n| usable(*n)) {
                        self.choose_context(&lines[n]);
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    fn choose_context(&mut self, (item, args): &(MenuItem, Value)) {
        self.context = None;
        if let MenuItem::Action { id, .. } = item {
            self.run_menu_with(id, args.clone());
        }
    }

    /// Draws the open menu over the window and takes the clicks on it. A click anywhere
    /// else closes it, and goes no further.
    pub(crate) fn context_ui(&mut self, ctx: &egui::Context) {
        let Some(mut menu) = self.context.take() else { return };
        let t = self.theme.clone();
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("context")));
        let lines = self.context_lines(&menu);
        let (body, small) = (FontId::proportional(13.0), FontId::proportional(11.0));
        let width_of =
            |text: &str, font: &FontId| painter.layout_no_wrap(text.to_string(), font.clone(), Color32::WHITE).size().x;
        let (mut title_w, mut key_w) = (0.0f32, 0.0f32);
        for (item, _) in &lines {
            if let MenuItem::Action { title, shortcut, .. } = item {
                title_w = title_w.max(width_of(title, &body));
                key_w = key_w.max(shortcut.as_deref().map_or(0.0, |key| width_of(key, &small)));
            }
        }
        let width = (title_w + if key_w > 0.0 { 28.0 + key_w } else { 0.0 } + 28.0 + 2.0 * PAD).max(MIN_WIDTH);
        let height =
            2.0 * PAD + lines.iter().map(|(item, _)| if *item == MenuItem::Separator { SEPARATOR_H } else { ROW_H }).sum::<f32>();
        // Hanging from the pointer; where it would run out of the window it goes to the
        // other side of the pointer, and then no further than the window's edge.
        let (mut x, mut y) = (menu.at.x, menu.at.y);
        if x + width > screen.right() - MARGIN {
            x = menu.at.x - width;
        }
        if y + height > screen.bottom() - MARGIN {
            y = menu.at.y - height;
        }
        x = x.min(screen.right() - MARGIN - width).max(screen.left() + MARGIN);
        y = y.min(screen.bottom() - MARGIN - height).max(screen.top() + MARGIN);
        let frame = Rect::from_min_size(pos2(x, y), vec2(width, height));
        menu.frame = frame;
        let mut top = frame.top() + PAD;
        let rows: Vec<Rect> = lines
            .iter()
            .map(|(item, _)| {
                let h = if *item == MenuItem::Separator { SEPARATOR_H } else { ROW_H };
                top += h;
                Rect::from_min_size(pos2(frame.left(), top - h), vec2(width, h))
            })
            .collect();
        let usable = |n: usize| matches!(&lines[n].0, MenuItem::Action { enabled: true, .. });

        let (hover, moved, pressed) = ctx.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.delta() != vec2(0.0, 0.0),
                i.pointer.primary_pressed() || i.pointer.secondary_pressed(),
            )
        });
        let over = hover.and_then(|p| rows.iter().position(|row| row.contains(p)));
        if moved {
            menu.selected = over.filter(|n| usable(*n));
        }
        if std::mem::take(&mut menu.fresh) {
            // The press that opened it is over.
        } else if pressed && let Some(p) = hover {
            if !frame.contains(p) {
                return;
            }
            if let Some(n) = over.filter(|n| usable(*n)) {
                self.choose_context(&lines[n]);
                return;
            }
        }

        painter
            .add(egui::Shadow { offset: [0, 3], blur: 10, spread: 0, color: Color32::from_black_alpha(70) }.as_shape(frame, 6.0));
        painter.rect_filled(frame, 6.0, t.panel);
        painter.rect_stroke(frame, 6.0, Stroke::new(1.0, t.line), StrokeKind::Outside);
        for (n, ((item, _), row)) in lines.iter().zip(&rows).enumerate() {
            match item {
                MenuItem::Separator => {
                    let y = row.center().y;
                    painter.line_segment([pos2(row.left() + 8.0, y), pos2(row.right() - 8.0, y)], Stroke::new(1.0, t.line));
                }
                MenuItem::Action { title, shortcut, enabled, .. } => {
                    if menu.selected == Some(n) && *enabled {
                        painter.rect_filled(row.shrink2(vec2(PAD, 1.0)), 4.0, t.line);
                    }
                    let (text, dim) = if *enabled { (t.text, t.dim) } else { (t.faint, t.faint) };
                    painter.text(pos2(row.left() + 14.0, row.center().y), Align2::LEFT_CENTER, title, body.clone(), text);
                    if let Some(key) = shortcut {
                        painter.text(pos2(row.right() - 14.0, row.center().y), Align2::RIGHT_CENTER, key, small.clone(), dim);
                    }
                }
            }
        }
        self.context = Some(menu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::COMMANDS;
    use moody_core::Session;
    use moody_model::Project;

    #[test]
    fn every_id_in_the_lists_of_the_context_menus_exists() {
        let session = Session::new(Project::new());
        for list in LISTS {
            for id in list.iter().filter(|id| **id != "-") {
                assert!(session.action(id).is_some() || COMMANDS.iter().any(|c| c.id == *id), "{id} is no action or command");
            }
            assert!(list.first() != Some(&"-") && list.last() != Some(&"-"), "{list:?}");
        }
    }

    #[test]
    fn what_is_not_in_the_menu_bar_is_reached_from_a_context_menu_or_a_gesture_of_the_mixer() {
        for id in crate::menu::IN_PLACE {
            let listed = LISTS.iter().any(|list| list.contains(id));
            let gesture = crate::mixer::GESTURES.contains(id) || crate::timeline::AUTO_GESTURES.contains(id);
            assert!(listed || gesture, "{id} cannot be reached from where it works");
        }
    }
}
