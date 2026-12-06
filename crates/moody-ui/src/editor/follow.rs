//! The Follow view (16b, `#follow`): the Editor on a drum part that follows a track. The
//! pad at the left, a dot for each section the part spans (`kit/pad.rs`); the chosen
//! section's settings beside it; and at the right what the part plays there, the source's
//! hits over the drums' rows, its first two bars and its last two. Every change is one of
//! the core's `follow.*` actions, previewed while it is dragged; the core makes the notes.

use super::Target;
use crate::app::App;
use crate::gestures::Kind;
use crate::gestures::editor as places;
use crate::kit::{self, State, pad};
use crate::panel::{self, Lower};
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use moody_core::follow::{self as rule, gm};
use moody_model::{Fills, Follow, Item, ItemId, PadPoint, SectionId};
use serde_json::json;

/// The pad's column, the settings' and the gap before the hits.
const PAD_COL: f32 = 260.0;
const SIDE_W: f32 = 230.0;
const GAP: f32 = 12.0;
/// The settings' rows.
const LABEL_H: f32 = 14.0;
const CHIP_H: f32 = 18.0;
/// The hits: the drums' names, the ruler, the source's row and most a row may be.
const NAMES_W: f32 = 64.0;
const RULER_H: f32 = 16.0;
const SOURCE_H: f32 = 30.0;
const MOST_ROW: f32 = 22.0;
const SPLIT_GAP: f32 = 14.0;

/// The drums' rows, top to bottom, with the pitches each shows; a row's pitches after the
/// first are its other sounds (open hat, ride, side stick), outlined.
pub(crate) const ROWS: [(&str, &[u8]); 5] = [
    ("Cymbals", &[gm::CRASH, gm::RIDE]),
    ("Hats", &[gm::CLOSED_HAT, gm::OPEN_HAT]),
    ("Toms", &[gm::HIGH_TOM, gm::MID_TOM, gm::LOW_TOM]),
    ("Snare", &[gm::SNARE, gm::SIDE_STICK]),
    ("Kick", &[gm::KICK]),
];
const PIECES: [(&str, &str); 5] =
    [("kick", "Kick"), ("snare", "Snare"), ("hats", "Hats"), ("toms", "Toms"), ("cymbals", "Cymbals")];
const FILLS: [(Fills, &str, &str); 3] =
    [(Fills::Ends, "ends", "Ends of sections"), (Fills::EveryFour, "four", "Every 4 bars"), (Fills::None, "none", "None")];

/// A drag in the view.
#[derive(Clone, Copy, Debug)]
pub(crate) enum FollowDrag {
    /// The chosen section's point, or with `all` every section's, from where it was pressed.
    Pad { from: Pos2, all: bool },
    /// The Follow groove, from its value at the press.
    Tight { from: f32, was: f64 },
}

/// A section's dot on the pad.
#[derive(Clone, Debug)]
pub struct Dot {
    pub section: Option<SectionId>,
    pub name: String,
    pub at: Pos2,
    pub colour: [u8; 3],
    pub point: PadPoint,
}

/// Where the Follow view's parts are, for drawing, the pointer and tests.
#[derive(Clone, Debug)]
pub struct FollowLayout {
    pub zone: Rect,
    pub grip: Rect,
    pub window: Rect,
    pub close: Rect,
    pub item: ItemId,
    /// The line's buttons.
    pub follow_view: Rect,
    pub grid_view: Rect,
    pub source: Rect,
    pub take: Rect,
    pub keep: Rect,
    /// The pad, and a dot for each section the part spans, in the song's order.
    pub pad: Rect,
    pub dots: Vec<Dot>,
    /// The section chosen (none: outside every section).
    pub chosen: Option<SectionId>,
    /// The settings: the chosen section's line and its words, the Follow groove, the chips.
    pub side: Rect,
    pub tight: Rect,
    pub pieces: Vec<(&'static str, Rect)>,
    pub fills: Vec<(Fills, Rect)>,
    pub feel: [(bool, Rect); 2],
    /// What the part plays in the chosen section.
    pub hits: Rect,
}

impl FollowLayout {
    pub fn dot(&self, section: Option<SectionId>) -> Option<&Dot> {
        self.dots.iter().find(|d| d.section == section)
    }
}

/// What a point makes, in words.
fn words(p: PadPoint) -> String {
    let few = match p.x {
        x if x < 0.22 => "quarter hats, the backbeat alone",
        x if x < 0.62 => "eighth hats, a kick that answers",
        _ => "sixteenths, ghost notes, a busy kick",
    };
    let hard = match p.y {
        y if y < 0.3 => "side stick, soft",
        y if y <= 0.72 => "full snare",
        _ => "on the ride, hit hard",
    };
    format!("{few}; {hard}")
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

impl App {
    /// The part that follows that the Editor is on, while it shows the Follow view.
    pub(crate) fn follow_part(&self) -> Option<Item> {
        let Target::Midi(id) = self.editor_target() else { return None };
        let placed = self.session.project().item(id)?;
        let shows_grid = self.editor.grid_parts.contains(&placed.track.id);
        (placed.item.follow.is_some() && !shows_grid).then(|| placed.item.clone())
    }

    /// Where the Follow view's parts are, while the Editor shows it.
    pub fn follow_layout(&self) -> Option<FollowLayout> {
        let zone = self.shown_zone(Lower::Editor)?;
        self.follow_part().map(|item| self.follow_layout_in(zone, &item))
    }

    /// The sections `item` spans, in its order, each with its name and colour.
    fn follow_sections(&self, item: &Item, follow: &Follow) -> Vec<(Option<SectionId>, String, [u8; 3])> {
        let sections = self.session.project().props.sections.clone();
        let mut out: Vec<(Option<SectionId>, String, [u8; 3])> = Vec::new();
        for (_, id) in rule::bars(self.session.project(), follow, item.start, item.end()) {
            if out.iter().any(|(s, _, _)| *s == id) {
                continue;
            }
            let found = id.and_then(|id| sections.iter().enumerate().find(|(_, s)| s.id == id));
            let (name, colour) = match found {
                Some((n, s)) => (s.name.clone(), self.section_colour(n, s)),
                None => ("All of it".to_string(), self.theme.own_or_palette(None, 4)),
            };
            out.push((id, name, colour));
        }
        out
    }

    /// The section chosen on the pad: the one picked, while the part spans it; else the one at
    /// the playhead; else the first.
    fn follow_chosen(&self, item: &Item, spanned: &[(Option<SectionId>, String, [u8; 3])]) -> Option<SectionId> {
        if let Some((id, s)) = self.editor.follow_section
            && id == item.id
            && spanned.iter().any(|(x, _, _)| *x == s)
        {
            return s;
        }
        let at = self.cursor();
        let here = moody_model::region_at(&self.session.project().props.sections, at).map(|s| s.id);
        if item.start <= at && at < item.end() && spanned.iter().any(|(x, _, _)| *x == here) {
            return here;
        }
        spanned.first().and_then(|(s, _, _)| *s)
    }

    fn follow_layout_in(&self, zone: Rect, item: &Item) -> FollowLayout {
        let follow = item.follow.clone().expect("a part follows");
        let inner = panel::inner(zone);
        let line = panel::line(zone);
        let top = line.top() + 1.0;
        let button = |x: f32, w: f32| Rect::from_min_size(pos2(x, top), vec2(w, panel::BUTTON_H));
        let mut x = line.left() + 200.0;
        let follow_view = button(x, 56.0);
        let grid_view = button(x + 59.0, 66.0);
        x += 59.0 + 66.0 + 10.0;
        let says = self.follow_source_text(&follow).chars().count() as f32;
        let source = button(x, (says * kit::button::TEXT_BUTTON_FONT * 0.58 + 26.0).ceil());
        let take = button(source.right() + 10.0, 80.0);
        let keep = button(take.right() + 10.0, 84.0);

        let body = Rect::from_min_max(pos2(inner.left(), panel::bar_bottom(line) + 8.0), inner.max);
        let side_n = (PAD_COL - pad::WORDS_ROOM - 16.0).min(body.height() - pad::WORDS_ROOM - 8.0).max(60.0);
        let pad_rect = Rect::from_min_size(
            pos2(body.left() + pad::WORDS_ROOM + 6.0, body.top() + ((body.height() - pad::WORDS_ROOM - side_n) * 0.5).max(0.0)),
            vec2(side_n, side_n),
        );
        let spanned = self.follow_sections(item, &follow);
        let chosen = self.follow_chosen(item, &spanned);
        let dots = spanned
            .iter()
            .map(|(id, name, colour)| {
                let point = follow.point_of(*id);
                Dot { section: *id, name: name.clone(), at: pad::place(pad_rect, point.x, point.y), colour: *colour, point }
            })
            .collect();

        let side =
            Rect::from_min_max(pos2(body.left() + PAD_COL, body.top()), pos2(body.left() + PAD_COL + SIDE_W, body.bottom()));
        // The section's line and its words take the first 50; then a label over each control.
        let mut y = side.top() + 50.0 + LABEL_H;
        let tight = Rect::from_min_size(pos2(side.left(), y), vec2(side.width() - 8.0, kit::param::HEIGHT));
        y = tight.bottom() + 6.0 + LABEL_H;
        let mut pieces = Vec::new();
        let mut cx = side.left();
        for (key, name) in PIECES {
            let w = name.len() as f32 * 6.2 + 14.0;
            if cx + w > side.right() - 4.0 {
                cx = side.left();
                y += CHIP_H + 4.0;
            }
            pieces.push((key, Rect::from_min_size(pos2(cx, y), vec2(w, CHIP_H))));
            cx += w + 4.0;
        }
        y += CHIP_H + 8.0 + LABEL_H;
        let mut fills = Vec::new();
        let mut fx = side.left();
        for (fill, _, name) in FILLS {
            let w = name.len() as f32 * 5.6 + 12.0;
            fills.push((fill, Rect::from_min_size(pos2(fx, y), vec2(w, CHIP_H))));
            fx += w + 3.0;
        }
        y += CHIP_H + 8.0 + LABEL_H;
        let feel = [
            (false, Rect::from_min_size(pos2(side.left(), y), vec2(58.0, CHIP_H))),
            (true, Rect::from_min_size(pos2(side.left() + 61.0, y), vec2(52.0, CHIP_H))),
        ];
        let hits = Rect::from_min_max(pos2(side.right() + GAP, body.top()), body.max);
        FollowLayout {
            zone,
            grip: self.grip_of(Lower::Editor, zone),
            window: panel::window_rect(line),
            close: panel::close_rect(line),
            item: item.id,
            follow_view,
            grid_view,
            source,
            take,
            keep,
            pad: pad_rect,
            dots,
            chosen,
            side,
            tight,
            pieces,
            fills,
            feel,
            hits,
        }
    }

    fn follow_source_text(&self, follow: &Follow) -> String {
        let name = follow.source.and_then(|s| self.session.project().track(s)).map(|t| t.props.name.clone());
        format!("Follows: {}", name.unwrap_or_else(|| "nothing".into()))
    }

    /// The Editor, when it shows a part that follows: takes the pointer, then draws.
    pub(crate) fn follow_view(&mut self, ui: &mut egui::Ui, painter: &Painter, zone: Rect, item: &Item) {
        let over = self.follow_pointer(ui, zone, item);
        let Some(item) = self.follow_part() else { return };
        let layout = self.follow_layout_in(zone, &item);
        self.draw_follow(painter, &layout, &item, over);
        let pointer = self.pointer_in(crate::pointer::Part::Lower, zone);
        self.line_end_tips(&pointer, Lower::Editor, layout.close);
    }

    fn follow_pointer(&mut self, ui: &mut egui::Ui, zone: Rect, item: &Item) -> Option<Pos2> {
        let pointer = self.pointer_in(crate::pointer::Part::Lower, zone);
        let (hover, over, down, released, now) = (pointer.hover, pointer.over, pointer.down, pointer.released, pointer.now);
        if pointer.pressed {
            self.editor.focused = over.is_some();
        }
        // A drag that Escape took back is over.
        if self.editor.follow_live && !self.session.previewing() {
            self.editor.follow_drag = None;
            self.editor.follow_live = false;
        }
        let layout = self.follow_layout_in(zone, item);
        if let Some(p) = pointer.press()
            && !self.press_zone_grip(layout.grip, p, now)
            && !self.press_panel_close(Lower::Editor, layout.close, p)
        {
            self.follow_press(p, &layout, item, pointer.mods.shift, now);
        }
        self.follow_zone_grip(pointer);
        if let (true, Some(p), Some(drag)) = (down, hover, self.editor.follow_drag) {
            if pointer.press().is_none() && pointer.delta != egui::Vec2::ZERO {
                self.does(Kind::Drag);
                self.follow_dragged(p, &layout, drag);
            }
        }
        if released && self.editor.follow_drag.take().is_some() {
            self.editor.follow_live = false;
            if self.session.previewing() {
                self.session.commit_preview();
            }
        }
        let icon = if self.zone.grip.held() || over.is_some_and(|p| layout.grip.contains(p)) {
            Some(CursorIcon::ResizeVertical)
        } else if self.editor.follow_drag.is_some() || over.is_some_and(|p| layout.pad.contains(p)) {
            Some(CursorIcon::Crosshair)
        } else if over.is_some_and(|p| layout.tight.contains(p)) {
            Some(CursorIcon::ResizeHorizontal)
        } else {
            None
        };
        if let Some(icon) = icon {
            ui.ctx().set_cursor_icon(icon);
        }
        over
    }

    fn follow_press(&mut self, p: Pos2, layout: &FollowLayout, item: &Item, shift: bool, now: f64) {
        let Some(follow) = item.follow.clone() else { return };
        let track = self.session.project().item(item.id).map(|p| p.track.id);
        if layout.follow_view.contains(p) {
            return self.press_on(places::FOLLOW_VIEW);
        }
        if layout.grid_view.contains(p) {
            self.did(places::FOLLOW_VIEW, Kind::Click);
            if let Some(track) = track {
                self.editor.grid_parts.insert(track);
                self.editor.fitted = None;
            }
            return;
        }
        if layout.source.contains(p) {
            self.did(places::FOLLOW_SOURCE, Kind::Click);
            return self
                .open_context_on(pos2(layout.source.left(), layout.source.bottom() + 2.0), crate::context::Target::FollowSource);
        }
        if layout.take.contains(p) {
            self.did(places::FOLLOW_BUTTON, Kind::Click);
            return self.act("follow.another_take", json!({}));
        }
        if layout.keep.contains(p) {
            self.did(places::FOLLOW_BUTTON, Kind::Click);
            return self.act("follow.keep_notes", json!({}));
        }
        if let Some((key, _)) = layout.pieces.iter().find(|(_, r)| r.contains(p)) {
            let on = match *key {
                "kick" => follow.pieces.kick,
                "snare" => follow.pieces.snare,
                "hats" => follow.pieces.hats,
                "toms" => follow.pieces.toms,
                _ => follow.pieces.cymbals,
            };
            self.did(places::FOLLOW_CHOICE, Kind::Click);
            return self.act("follow.set_piece", json!({ "piece": key, "on": !on }));
        }
        if let Some((fill, _)) = layout.fills.iter().find(|(_, r)| r.contains(p)) {
            let word = FILLS.iter().find(|(f, _, _)| f == fill).map_or("ends", |(_, w, _)| *w);
            self.did(places::FOLLOW_CHOICE, Kind::Click);
            return self.act("follow.set_fills", json!({ "fills": word }));
        }
        if let Some((swung, _)) = layout.feel.iter().find(|(_, r)| r.contains(p)) {
            self.did(places::FOLLOW_CHOICE, Kind::Click);
            return self.act("follow.set_swing", json!({ "on": swung }));
        }
        if layout.tight.contains(p) {
            self.press_on(places::FOLLOW_TIGHT);
            if follow.source.is_none() {
                return;
            }
            if self.editor.tight_click.second((), now) {
                self.does(Kind::Double);
                return self.act("follow.set_tightness", json!({ "percent": Follow::TIGHT * 100.0 }));
            }
            self.does(Kind::Click);
            self.editor.follow_drag = Some(FollowDrag::Tight { from: p.x, was: follow.tight });
            return;
        }
        if layout.pad.expand(pad::REACH).contains(p) {
            let near = layout
                .dots
                .iter()
                // The dot drawn on top wins among dots at one point.
                .map(|d| (d, d.at.distance(p) - if d.section == layout.chosen { 0.5 } else { 0.0 }))
                .filter(|(_, far)| *far < pad::REACH)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(d, _)| d.section);
            self.press_on(if near.is_some() { places::FOLLOW_DOT } else { places::FOLLOW_PAD });
            if let Some(section) = near {
                self.editor.follow_section = Some((item.id, section));
            }
            let chosen = near.unwrap_or(layout.chosen);
            let section = chosen.map(|s| s.to_string()).unwrap_or_default();
            if near.is_none() && self.editor.pad_click.second(item.id, now) {
                self.does(Kind::Double);
                return self.act("follow.set_point", json!({ "section": section, "x": 0.5, "y": 0.5 }));
            }
            self.does(Kind::Click);
            if near.is_none() && !shift && layout.pad.contains(p) {
                let (x, y) = pad::value_at(layout.pad, p);
                if let Err(e) = self.session.preview("follow.set_point", json!({ "section": section, "x": x, "y": y })) {
                    self.message = e.to_string();
                    self.session.cancel_preview();
                    return;
                }
                self.editor.follow_live = true;
            }
            self.editor.follow_drag = Some(FollowDrag::Pad { from: p, all: shift });
            return;
        }
        self.press_on(places::FOLLOW_REST);
    }

    fn follow_dragged(&mut self, p: Pos2, layout: &FollowLayout, drag: FollowDrag) {
        let (id, args) = match drag {
            FollowDrag::Tight { from, was } => {
                let percent = ((was + ((p.x - from) / layout.tight.width().max(1.0)) as f64) * 100.0).clamp(0.0, 100.0);
                ("follow.set_tightness", json!({ "percent": percent.round() }))
            }
            FollowDrag::Pad { from, all: true } => {
                let (dx, dy) = ((p.x - from.x) / layout.pad.width(), (from.y - p.y) / layout.pad.height());
                ("follow.shift_points", json!({ "dx": dx, "dy": dy }))
            }
            FollowDrag::Pad { all: false, .. } => {
                let (x, y) = pad::value_at(layout.pad, p);
                let section = layout.chosen.map(|s| s.to_string()).unwrap_or_default();
                ("follow.set_point", json!({ "section": section, "x": x, "y": y }))
            }
        };
        if let Err(e) = self.session.preview(id, args) {
            self.message = e.to_string();
            self.session.cancel_preview();
            self.editor.follow_drag = None;
            self.editor.follow_live = false;
        } else {
            self.editor.follow_live = true;
        }
    }

    /// The source button's menu: every other track, the one followed ticked, and nothing.
    pub(crate) fn follow_source_lines(&self) -> Vec<(crate::menu::MenuItem, serde_json::Value)> {
        use crate::menu::MenuItem;
        let Some(item) = self.follow_part() else { return Vec::new() };
        let follow = item.follow.as_ref().expect("a part follows");
        let own = self.session.project().item(item.id).map(|p| p.track.id);
        let line = |title: String, track: String| {
            (MenuItem::Action { id: "follow.set_source", title, shortcut: None, enabled: true }, json!({ "track": track }))
        };
        let tick = |on: bool, title: String| if on { format!("✓ {title}") } else { title };
        let mut lines: Vec<_> = self
            .session
            .project()
            .tracks_flat()
            .into_iter()
            .filter(|(t, _)| Some(t.id) != own && !t.is_click() && t.children.is_empty())
            .map(|(t, _)| line(tick(follow.source == Some(t.id), t.props.name.clone()), t.id.to_string()))
            .collect();
        lines.push((MenuItem::Separator, serde_json::Value::Null));
        lines.push(line(tick(follow.source.is_none(), "Nothing: its own groove".into()), String::new()));
        lines
    }

    fn draw_follow(&self, painter: &Painter, layout: &FollowLayout, item: &Item, hover: Option<Pos2>) {
        let t = &self.theme;
        let zone = layout.zone;
        panel::draw_ground(painter, t, zone, self.zone.grip.held());
        let line = panel::line(zone);
        panel::draw_line_ground(painter, t, zone, line);
        panel::draw_line_ends(painter, t, layout.close, hover, self.out.of(Lower::Editor).is_some());
        let follow = item.follow.as_ref().expect("a part follows");
        let state = |r: Rect| State::at(r, hover, false);
        let small = FontId::proportional(10.0);
        let body = FontId::proportional(11.0);
        // The line: what it is, then its buttons.
        let name = item.name.clone().unwrap_or_else(|| "Drums".into());
        let galley = crate::scroll::fitted(painter, &format!("{name} · follow"), body.clone(), t.text, 190.0);
        painter.galley(pos2(line.left(), line.center().y - galley.size().y * 0.5), galley, t.text);
        kit::button::group(painter, t, layout.follow_view, layout.grid_view);
        kit::button::grouped(painter, t, layout.follow_view, "Follow", state(layout.follow_view), true);
        kit::button::grouped(painter, t, layout.grid_view, "Drum grid", state(layout.grid_view), false);
        let source = self.follow_source_text(follow);
        kit::button::text(painter, t, layout.source, &source, state(layout.source), follow.source.is_some());
        kit::button::menu_mark(painter, layout.source, if follow.source.is_some() { t.accent } else { t.dim });
        kit::button::text(painter, t, layout.take, "Another take", state(layout.take), false);
        kit::button::text(painter, t, layout.keep, "Keep as notes", state(layout.keep), false);

        // The pad and its dots.
        let held = matches!(self.editor.follow_drag, Some(FollowDrag::Pad { .. }));
        let pad_state = if held { State::Press } else { State::at(layout.pad, hover, false) };
        pad::pad(painter, t, layout.pad, pad_state);
        pad::path(painter, t, &layout.dots.iter().map(|d| d.at).collect::<Vec<_>>());
        // The chosen dot last, over the others.
        let mut dots: Vec<&Dot> = layout.dots.iter().collect();
        dots.sort_by_key(|d| d.section == layout.chosen);
        // Sections at one point share one label, on the dot drawn last, so names never overlap.
        let together = |a: &Dot, b: &Dot| a.at.distance(b.at) < pad::DOT_R * 1.5;
        for (n, d) in dots.iter().enumerate() {
            let near = hover.is_some_and(|p| p.distance(d.at) < pad::REACH);
            let state = if near { State::Hover } else { State::Rest };
            let name = if dots[n + 1..].iter().any(|e| together(d, e)) {
                String::new()
            } else {
                layout.dots.iter().filter(|e| together(d, e)).map(|e| e.name.as_str()).collect::<Vec<_>>().join(", ")
            };
            pad::dot(painter, t, d.at, rgb(d.colour), &name, d.section == layout.chosen, state, layout.pad);
        }

        // The settings of the chosen section.
        let side = layout.side;
        let chosen = layout.dot(layout.chosen);
        if let Some(d) = chosen {
            let y = side.top() + 8.0;
            painter.circle_filled(pos2(side.left() + 4.5, y), 4.5, rgb(d.colour));
            painter.text(pos2(side.left() + 14.0, y), Align2::LEFT_CENTER, &d.name, FontId::proportional(12.0), t.text);
            if let Some((from, to)) = self.follow_bars_of(item, d.section) {
                let bars = format!("bars {}–{}", from + 1, to);
                painter.text(pos2(side.right() - 8.0, y), Align2::RIGHT_CENTER, bars, FontId::monospace(10.0), t.faint);
            }
            let says = words(d.point);
            let galley = painter.layout(says, small.clone(), t.dim, side.width() - 8.0);
            painter.galley(pos2(side.left(), y + 12.0), galley, t.dim);
        }
        let label = |r: Rect, text: &str| {
            painter.text(
                pos2(side.left(), r.top() - 3.0),
                Align2::LEFT_BOTTOM,
                text.to_uppercase(),
                FontId::proportional(9.0),
                t.faint,
            )
        };
        let source_name = follow.source.and_then(|s| self.session.project().track(s)).map(|t| t.props.name.to_lowercase());
        label(layout.tight, &source_name.as_ref().map_or("Follow".into(), |n| format!("Follow the {n}")));
        let percent = format!("{} %", (follow.tight * 100.0).round());
        let param = kit::param::Param {
            name: if follow.source.is_some() { "how closely" } else { "nothing to follow" },
            value: Some(if follow.source.is_some() { &percent } else { "—" }),
            at: follow.tight as f32,
            home: Follow::TIGHT as f32,
            steps: None,
        };
        let tight_state = match (follow.source, self.editor.follow_drag) {
            (None, _) => State::NotNow,
            (_, Some(FollowDrag::Tight { .. })) => State::Press,
            _ => state(layout.tight),
        };
        kit::param::row(painter, t, layout.tight, &param, tight_state);
        if let Some((_, r)) = layout.pieces.first() {
            label(*r, "Plays");
        }
        for (key, r) in &layout.pieces {
            let (on, name) = match *key {
                "kick" => (follow.pieces.kick, "Kick"),
                "snare" => (follow.pieces.snare, "Snare"),
                "hats" => (follow.pieces.hats, "Hats"),
                "toms" => (follow.pieces.toms, "Toms"),
                _ => (follow.pieces.cymbals, "Cymbals"),
            };
            kit::button::text(painter, t, *r, name, state(*r), on);
        }
        if let (Some((_, first)), Some((_, last))) = (layout.fills.first(), layout.fills.last()) {
            label(*first, "Fills");
            kit::button::group(painter, t, *first, *last);
        }
        for (fill, r) in &layout.fills {
            let name = FILLS.iter().find(|(f, _, _)| f == fill).map_or("", |(_, _, n)| *n);
            kit::button::grouped(painter, t, *r, name, state(*r), follow.fills == *fill);
        }
        label(layout.feel[0].1, "Feel");
        kit::button::group(painter, t, layout.feel[0].1, layout.feel[1].1);
        for (swung, r) in &layout.feel {
            let name = if *swung { "Swung" } else { "Straight" };
            kit::button::grouped(painter, t, *r, name, state(*r), follow.swing == *swung);
        }

        self.draw_follow_hits(painter, layout, item, follow);
    }

    /// The bars of the part in section `section`: from, counted from 0, and to.
    fn follow_bars_of(&self, item: &Item, section: Option<SectionId>) -> Option<(u32, u32)> {
        let follow = item.follow.as_ref()?;
        let tempo = &self.session.project().props.tempo;
        let bars: Vec<u32> = rule::bars(self.session.project(), follow, item.start, item.end())
            .into_iter()
            .filter(|(_, s)| *s == section)
            .map(|(b, _)| tempo.bar_at(b.beat).0)
            .collect();
        Some((*bars.first()?, *bars.last()? + 1))
    }

    /// What the part plays in the chosen section: the source's hits over the drums' rows,
    /// the section's first two bars and its last two.
    fn draw_follow_hits(&self, painter: &Painter, layout: &FollowLayout, item: &Item, follow: &Follow) {
        let t = &self.theme;
        let project = self.session.project();
        let tempo = &project.props.tempo;
        let r = layout.hits;
        painter.line_segment(
            [pos2(r.left() - GAP * 0.5, r.top()), pos2(r.left() - GAP * 0.5, r.bottom())],
            Stroke::new(1.0, t.line),
        );
        let bars: Vec<rule::Bar> = rule::bars(project, follow, item.start, item.end())
            .into_iter()
            .filter(|(_, s)| *s == layout.chosen)
            .map(|(b, _)| b)
            .collect();
        if bars.is_empty() {
            return;
        }
        let shown: Vec<Option<&rule::Bar>> = match bars.len() {
            0..=4 => bars.iter().map(Some).collect(),
            n => vec![Some(&bars[0]), Some(&bars[1]), None, Some(&bars[n - 2]), Some(&bars[n - 1])],
        };
        let small = FontId::proportional(10.0);
        let rows_top = r.top() + RULER_H + SOURCE_H + 4.0;
        let row_h = ((r.bottom() - rows_top - 4.0) / ROWS.len() as f32).clamp(10.0, MOST_ROW);
        let split = shown.iter().any(Option::is_none);
        let count = shown.iter().flatten().count() as f32;
        let bar_w = (r.width() - NAMES_W - 8.0 - if split { SPLIT_GAP } else { 0.0 }) / count;
        // The rows' names and grounds.
        let source_track = follow.source.and_then(|s| project.track(s));
        let source_name = source_track.map_or("No source".to_string(), |t| t.props.name.clone());
        let name_at = |y: f32| pos2(r.left() + 4.0, y);
        let galley = crate::scroll::fitted(painter, &source_name, small.clone(), t.dim, NAMES_W - 8.0);
        painter.galley(name_at(r.top() + RULER_H + SOURCE_H * 0.5 - galley.size().y * 0.5), galley, t.dim);
        for (n, (name, pitches)) in ROWS.iter().enumerate() {
            let y = rows_top + n as f32 * row_h;
            if n % 2 == 1 {
                painter.rect_filled(
                    Rect::from_min_size(pos2(r.left() + NAMES_W, y), vec2(r.width() - NAMES_W, row_h)),
                    0.0,
                    t.lane,
                );
            }
            let plays = pitches.iter().any(|p| match *p {
                gm::KICK => follow.pieces.kick,
                gm::SNARE | gm::SIDE_STICK => follow.pieces.snare,
                gm::CLOSED_HAT | gm::OPEN_HAT => follow.pieces.hats,
                gm::HIGH_TOM | gm::MID_TOM | gm::LOW_TOM => follow.pieces.toms,
                _ => follow.pieces.cymbals,
            });
            painter.text(
                name_at(y + row_h * 0.5),
                Align2::LEFT_CENTER,
                *name,
                small.clone(),
                if plays { t.text } else { t.faint },
            );
        }
        let flat = project.tracks_flat();
        let source_ink = source_track.map_or(t.faint, |s| rgb(self.track_colour(&flat, s)));
        let part_ink = project.item(item.id).map_or(t.accent, |p| rgb(self.track_colour(&flat, p.track)));
        let hits = follow
            .source
            .map(|s| rule::heard_hits(project, self.session.analyses(), s, item.start, item.end()))
            .unwrap_or_default();
        let heard = item.midi().map(|m| m.heard(item.start, item.end(), tempo)).unwrap_or_default();
        let mut x = r.left() + NAMES_W;
        for bar in &shown {
            let Some(bar) = bar else {
                let at = pos2(x + SPLIT_GAP * 0.5, rows_top + row_h * ROWS.len() as f32 * 0.5);
                painter.text(at, Align2::CENTER_CENTER, "⋯", small.clone(), t.faint);
                x += SPLIT_GAP;
                continue;
            };
            let step_w = bar_w / bar.steps as f32;
            for s in 0..=bar.steps {
                let ink = match s {
                    _ if s == 0 || s == bar.steps => t.bar_line,
                    _ if s % 4 == 0 => t.beat_line,
                    _ => t.line.gamma_multiply(0.5),
                };
                let lx = (x + s as f32 * step_w).round() + 0.5;
                painter.line_segment([pos2(lx, r.top() + RULER_H), pos2(lx, r.bottom())], Stroke::new(1.0, ink));
            }
            let number = tempo.bar_at(bar.beat).0 + 1;
            painter.text(
                pos2(x + 4.0, r.top() + RULER_H * 0.5),
                Align2::LEFT_CENTER,
                number.to_string(),
                FontId::proportional(9.5),
                t.dim,
            );
            let end_beat = bar.beat + bar.steps as f64 / 4.0;
            let x_of = |beat: f64| x + ((beat - bar.beat) * 4.0) as f32 * step_w;
            // The source's hits: a stroke as tall as each is strong.
            for (at, how) in &hits {
                let beat = tempo.beat_at(*at);
                if beat < bar.beat - 1e-6 || beat >= end_beat - 1e-6 {
                    continue;
                }
                let h = (SOURCE_H - 8.0) * how;
                let left = x_of(beat);
                let stroke = Rect::from_min_max(
                    pos2(left, r.top() + RULER_H + SOURCE_H - 4.0 - h),
                    pos2(left + (step_w - 2.0).max(2.0), r.top() + RULER_H + SOURCE_H - 4.0),
                );
                painter.rect_filled(stroke, 1.0, source_ink.gamma_multiply(0.45 + 0.55 * how));
            }
            // The hits made, as the Drum grid's diamonds; a row's other sounds outlined.
            for (on, _, note) in &heard {
                let beat = tempo.beat_at(*on);
                if beat < bar.beat - 1e-6 || beat >= end_beat - 1e-6 {
                    continue;
                }
                let Some(row) = ROWS.iter().position(|(_, ps)| ps.contains(&note.pitch)) else { continue };
                let other = row != 2 && ROWS[row].1.first() != Some(&note.pitch);
                let c = pos2(x_of(beat) + 3.0, rows_top + row as f32 * row_h + row_h * 0.5);
                let hh = 3.0 + (row_h * 0.5 - 4.0).max(0.0) * note.vel as f32 / 127.0;
                let ink = part_ink.gamma_multiply(0.35 + 0.65 * note.vel as f32 / 127.0);
                let points = vec![pos2(c.x, c.y - hh), pos2(c.x + 4.5, c.y), pos2(c.x, c.y + hh), pos2(c.x - 4.5, c.y)];
                if other {
                    painter.add(Shape::closed_line(points, Stroke::new(1.4, ink)));
                } else {
                    painter.add(Shape::convex_polygon(points, ink, Stroke::NONE));
                }
            }
            x += bar_w;
        }
        // The playhead, where it falls in a bar shown.
        let cursor_beat = tempo.beat_at(self.cursor());
        let mut px = r.left() + NAMES_W;
        for bar in &shown {
            let Some(bar) = bar else {
                px += SPLIT_GAP;
                continue;
            };
            let end_beat = bar.beat + bar.steps as f64 / 4.0;
            if cursor_beat >= bar.beat && cursor_beat < end_beat {
                let at = px + ((cursor_beat - bar.beat) / (end_beat - bar.beat)) as f32 * bar_w;
                painter.line_segment([pos2(at, r.top()), pos2(at, r.bottom())], Stroke::new(1.0, t.accent));
            }
            px += bar_w;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_said_in_words() {
        assert_eq!(words(PadPoint { x: 0.1, y: 0.1 }), "quarter hats, the backbeat alone; side stick, soft");
        assert_eq!(words(PadPoint { x: 0.9, y: 0.9 }), "sixteenths, ghost notes, a busy kick; on the ride, hit hard");
    }
}
