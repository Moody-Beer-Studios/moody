//! The track list in the left zone (the design page's `hiding`): the whole tree of tracks,
//! hidden ones included, a place to see what is hidden and click it back. Each row has one
//! eye, the existing hide; the visibility sets are chips at its top. The state and the
//! actions are moody-core's (`visibility.rs`), so the timeline, the mixer and the foot under
//! the headers show the same tracks. `⌃T` and the second button at the top bar's left edge
//! show it in place of the inspector, or close the zone.

use crate::app::App;
use crate::gestures::Kind;
use crate::gestures::tracklist as places;
use crate::pointer::Part;
use crate::scroll::Axis;
use crate::widgets::Icon;
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Stroke, pos2, vec2};
use moody_model::{SetId, TrackId};
use serde_json::json;
use std::collections::BTreeSet;

pub(crate) const COMMAND: &str = "view.toggle_track_list";

const TITLE_H: f32 = 36.0;
const CHIP_H: f32 = 22.0;
const CHIP_GAP: f32 = 4.0;
const HEAD_H: f32 = 24.0;
const ROW_H: f32 = 24.0;
/// Room left and right of the chips and rows.
const PAD: f32 = 8.0;
/// How far a track inside a folder is set in, a step a level.
const INDENT: f32 = 14.0;
const EYE: egui::Vec2 = vec2(22.0, 20.0);
const CHIP_FONT: f32 = 11.0;

pub(crate) struct TrackList {
    /// Where the zone was drawn last frame.
    rect: Rect,
    scroll: f32,
    hover: Option<Pos2>,
    /// How wide each chip's text was drawn, by its text: the layout has no fonts to ask.
    widths: Vec<(String, f32)>,
}

impl Default for TrackList {
    fn default() -> Self {
        TrackList { rect: Rect::NOTHING, scroll: 0.0, hover: None, widths: Vec::new() }
    }
}

/// A chip at the top of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackListChip {
    /// Shows all tracks.
    All,
    /// Shows a visibility set.
    Set(SetId),
    /// Saves a set of the selected tracks.
    Save,
}

/// A track's row: its colour, its name set in by its depth, and its eye.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackListRow {
    pub track: TrackId,
    pub rect: Rect,
    pub eye: Rect,
    pub depth: usize,
    /// Whether the track is in sight: neither it nor a folder above it is hidden.
    pub shown: bool,
}

/// Where the parts of the track list are, scrolled as drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackListLayout {
    /// The whole zone.
    pub rect: Rect,
    /// "Tracks" and how many there are and are hidden.
    pub title: Rect,
    /// The chips with the text each says.
    pub chips: Vec<(TrackListChip, String, Rect)>,
    /// The line over the rows: "Track", and the eye's column.
    pub heading: Rect,
    /// A row for every track of the project, in the order of the tree.
    pub rows: Vec<TrackListRow>,
    /// Where what it shows ends, unscrolled: more than the zone's height when it scrolls.
    pub height: f32,
}

impl App {
    /// The chips and what each says: All, a chip per set (the one last shown says when what
    /// is shown has changed since), and + to save one.
    fn track_list_chips(&self) -> Vec<(TrackListChip, String)> {
        let project = self.session.project();
        let status = self.session.view().set_status(project);
        let mut chips = vec![(TrackListChip::All, "All".to_string())];
        for set in &project.props.sets {
            let changed = status.is_some_and(|(shown, same)| shown.id == set.id && !same);
            let text = if changed { format!("{} · changed", set.name) } else { set.name.clone() };
            chips.push((TrackListChip::Set(set.id), text));
        }
        chips.push((TrackListChip::Save, "+".to_string()));
        chips
    }

    /// Whether a chip is lit: All while no set is chosen and nothing is hidden, a set while
    /// it is the one last shown.
    fn chip_lit(&self, chip: TrackListChip) -> bool {
        let project = self.session.project();
        let view = self.session.view();
        match chip {
            TrackListChip::All => view.set_status(project).is_none() && view.hidden_tracks(project).is_empty(),
            TrackListChip::Set(id) => view.set_status(project).is_some_and(|(set, _)| set.id == id),
            TrackListChip::Save => false,
        }
    }

    /// Where the track list's parts are; none while it is not shown.
    pub fn track_list_layout(&self) -> Option<TrackListLayout> {
        if self.inspector.shows != Some(crate::inspector::Left::Tracks) {
            return None;
        }
        let rect = self.track_list.rect;
        let top = rect.top() - self.track_list.scroll;
        let title = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), TITLE_H));
        // The chips run on as words do, onto a new line where one would not fit.
        let width = |text: &str| {
            let drawn = self.track_list.widths.iter().find(|(t, _)| t == text).map(|(_, w)| *w);
            drawn.unwrap_or(text.chars().count() as f32 * 6.5) + 16.0
        };
        let (left, right) = (rect.left() + PAD, rect.right() - PAD);
        let (mut x, mut y) = (left, title.bottom());
        let mut chips = Vec::new();
        for (chip, text) in self.track_list_chips() {
            let w = width(&text).min(right - left);
            if x > left && x + w > right {
                (x, y) = (left, y + CHIP_H + CHIP_GAP);
            }
            chips.push((chip, text, Rect::from_min_size(pos2(x, y), vec2(w, CHIP_H))));
            x += w + CHIP_GAP;
        }
        let heading = Rect::from_min_size(pos2(rect.left(), y + CHIP_H + PAD), vec2(rect.width(), HEAD_H));
        let project = self.session.project();
        let out: BTreeSet<TrackId> = self.session.view().hidden_tracks(project).iter().map(|t| t.id).collect();
        let mut y = heading.bottom();
        let mut rows = Vec::new();
        for (track, depth) in project.tracks_flat() {
            let row = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), ROW_H));
            let eye = Rect::from_center_size(pos2(right - EYE.x * 0.5, row.center().y), EYE);
            rows.push(TrackListRow { track: track.id, rect: row, eye, depth, shown: !out.contains(&track.id) });
            y += ROW_H;
        }
        Some(TrackListLayout { rect, title, chips, heading, rows, height: y + PAD - top })
    }

    /// The left zone, while the track list is shown: takes its pointer and draws it.
    pub(crate) fn track_list_ui(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        self.track_list.rect = rect;
        let pointer = self.pointer_in(Part::Left, rect);
        self.track_list.hover = pointer.over;
        let painter = ui.painter();
        self.track_list.widths = (self.track_list_chips().into_iter())
            .map(|(_, text)| {
                let w = painter.layout_no_wrap(text.clone(), FontId::proportional(CHIP_FONT), self.theme.text).size().x;
                (text, w)
            })
            .collect();
        let wheel = crate::scroll::wheel(&self.turned(&pointer)).y;
        if wheel != 0.0 {
            self.did(places::ANYWHERE, Kind::Wheel);
            let most = self.track_list_layout().map_or(0.0, |l| (l.height - rect.height()).max(0.0));
            self.track_list.scroll = (self.track_list.scroll - wheel).clamp(0.0, most);
        }
        // What it shows may have shrunk under the scroll: tracks deleted, a set less.
        let most = self.track_list_layout().map_or(0.0, |l| (l.height - rect.height()).max(0.0));
        self.track_list.scroll = self.track_list.scroll.min(most);
        let Some(layout) = self.track_list_layout() else { return };
        if let Some(p) = pointer.press() {
            self.track_list_press(&layout, p, pointer.mods);
        }
        // Drawn as the press left it: a hidden track's row says so at once.
        let Some(layout) = self.track_list_layout() else { return };
        self.draw_track_list(ui, &layout);
    }

    fn track_list_press(&mut self, layout: &TrackListLayout, p: Pos2, mods: egui::Modifiers) {
        if let Some(row) = layout.rows.iter().find(|row| row.eye.contains(p)) {
            self.did(places::EYE, Kind::Click);
            self.act("track.toggle_hidden", json!({ "track": row.track.to_string(), "only": mods.alt }));
        } else if let Some((chip, _, _)) = layout.chips.iter().find(|(_, _, r)| r.contains(p)) {
            match chip {
                TrackListChip::All => {
                    self.did(places::ALL, Kind::Click);
                    // Already all: nothing to do, and nothing to say.
                    if self.session.enabled("track.show_all") {
                        self.act("track.show_all", json!({}));
                    }
                }
                TrackListChip::Set(id) => {
                    self.did(places::SET, Kind::Click);
                    self.act("set.recall", json!({ "set": id.to_string() }));
                }
                TrackListChip::Save => {
                    self.did(places::SAVE, Kind::Click);
                    match self.session.enabled("set.save") {
                        true => self.act("set.save", json!({})),
                        false => self.message = "select the tracks to save as a set".into(),
                    }
                }
            }
        } else if let Some(n) = layout.rows.iter().position(|row| row.rect.contains(p)) {
            self.press_row(layout, n, mods);
        } else {
            self.press_on(places::REST);
        }
    }

    /// A press on a row but its eye selects its track as a press on its header does: alone,
    /// toggled with `⌘`, or from the anchor with `⇧`. A hidden track is not selected: what is
    /// out of sight never is.
    fn press_row(&mut self, layout: &TrackListLayout, n: usize, mods: egui::Modifiers) {
        let row = &layout.rows[n];
        if !row.shown {
            return self.press_on(places::HIDDEN_ROW);
        }
        self.did(places::ROW, Kind::Click);
        let track = row.track;
        if mods.command {
            let tracks = &mut self.session.view_mut().selection.tracks;
            if !tracks.remove(&track) {
                tracks.insert(track);
            }
            self.track_anchor = Some(track);
        } else if mods.shift {
            // The shown rows from the anchor to this one, in the list's order.
            let shown: Vec<TrackId> = layout.rows.iter().filter(|r| r.shown).map(|r| r.track).collect();
            let at = shown.iter().position(|id| *id == track).unwrap_or(0);
            let from = self.track_anchor.and_then(|a| shown.iter().position(|id| *id == a)).unwrap_or(at);
            self.session.view_mut().selection.tracks.extend(&shown[from.min(at)..=from.max(at)]);
        } else {
            self.session.view_mut().selection.tracks = [track].into();
            self.track_anchor = Some(track);
        }
    }

    fn draw_track_list(&self, ui: &egui::Ui, layout: &TrackListLayout) {
        let t = &self.theme;
        let rect = layout.rect;
        ui.painter().rect_filled(rect, 0.0, t.panel);
        ui.painter().vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, t.line));
        let painter = crate::scroll::view(ui.painter(), rect.with_max_x(rect.right() - 1.0), Axis::Down);
        let over = |r: Rect| self.track_list.hover.is_some_and(|p| r.contains(p));
        // The title: what it is, and how many tracks there are and are hidden.
        let project = self.session.project();
        let mid = layout.title.center().y;
        painter.text(pos2(rect.left() + 10.0, mid), Align2::LEFT_CENTER, "Tracks", FontId::proportional(14.0), t.text);
        let hidden = layout.rows.iter().filter(|row| !row.shown).count();
        let count = match (layout.rows.len(), hidden) {
            (1, 0) => "1 track".to_string(),
            (n, 0) => format!("{n} tracks"),
            (n, h) => format!("{n} tracks · {h} hidden"),
        };
        painter.text(pos2(rect.right() - 10.0, mid), Align2::RIGHT_CENTER, count, FontId::proportional(11.0), t.faint);
        // The chips: lit as the foot is, the one last shown.
        for (chip, text, r) in &layout.chips {
            let lit = self.chip_lit(*chip);
            let fill = match (lit, over(*r)) {
                (true, _) => t.accent.gamma_multiply(0.22),
                (false, true) => t.button_hover,
                (false, false) => t.button,
            };
            painter.rect_filled(*r, CHIP_H * 0.5, fill);
            let ink = if lit { t.accent } else { t.dim };
            let room = r.width() - 12.0;
            let galley = crate::scroll::fitted(&painter, text, FontId::proportional(CHIP_FONT), ink, room);
            painter.galley(r.center() - galley.size() * 0.5, galley, ink);
        }
        // The heading over the rows, with the eye's column.
        let head = layout.heading;
        painter.hline(head.x_range(), head.top(), Stroke::new(1.0, t.line));
        let small = FontId::proportional(10.0);
        painter.text(pos2(head.left() + 10.0, head.center().y), Align2::LEFT_CENTER, "TRACK", small, t.faint);
        let eye_x = rect.right() - PAD - EYE.x * 0.5;
        Icon::Eye.draw(&painter, pos2(eye_x, head.center().y), 12.0, t.faint);
        // The rows: the colour, the name set in by its depth, faint when out of sight, the eye.
        let flat = project.tracks_flat();
        for row in &layout.rows {
            let Some((n, (track, _))) = flat.iter().enumerate().find(|(_, (tr, _))| tr.id == row.track) else { continue };
            // Lit as its header is while selected; only what is in sight can be.
            if self.session.view().selection.tracks.contains(&row.track) {
                painter.rect_filled(row.rect, 0.0, t.selected);
            } else if over(row.rect) {
                painter.rect_filled(row.rect, 0.0, t.button);
            }
            let colour = track.props.colour.map_or(t.tracks[n % t.tracks.len()], |c| [c.0, c.1, c.2]);
            let x = row.rect.left() + 10.0 + INDENT * row.depth as f32;
            let bar = Rect::from_center_size(pos2(x + 2.0, row.rect.center().y), vec2(4.0, 14.0));
            let colour = egui::Color32::from_rgb(colour[0], colour[1], colour[2]);
            painter.rect_filled(bar, 2.0, if row.shown { colour } else { colour.gamma_multiply(0.4) });
            let ink = if row.shown { t.text } else { t.faint };
            let room = row.eye.left() - 6.0 - (bar.right() + 8.0);
            let name = crate::scroll::fitted(&painter, &track.props.name, FontId::proportional(12.0), ink, room);
            painter.galley(pos2(bar.right() + 8.0, row.rect.center().y - name.size().y * 0.5), name, ink);
            if over(row.eye) {
                painter.rect_filled(row.eye, 4.0, t.button_hover);
            }
            let (icon, ink) = if row.shown { (Icon::Eye, t.dim) } else { (Icon::EyeOff, t.faint) };
            icon.draw(&painter, row.eye.center(), 14.0, ink);
        }
        let bottom = layout.title.top() + layout.height;
        painter.hline(rect.x_range(), bottom, Stroke::new(1.0, t.line));
    }
}
