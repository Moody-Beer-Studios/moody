//! An fx found by typing, where it is asked. What takes an fx's place (the design page's
//! `replace`): in the header's fx list the fx's line becomes the field, *Replace EQ with…*, and
//! what it finds hangs under it; under a built-in window's name the same field and results
//! hang from its bar. Effects for an effect and instruments for an instrument, as
//! `fx.replace` takes them, the one in place noted. What is added to a chain: in the
//! fx list "Add fx" becomes the field, *Find a plug-in*. ↑↓ choose, Enter or a click takes
//! it, Escape or a press beside it lets it go; it has the keys while it is open.

use crate::app::App;
use crate::field::{TextField, Typed};
use crate::gestures::Kind;
use crate::gestures::overlays as places;
use crate::kit::menu;
use crate::palette::Choice;
use crate::pointer::Part;
use eframe::egui::{self, Align2, FontId, Key, Painter, Pos2, Rect, pos2, vec2};
use moody_model::{FxId, TrackId};
use serde_json::json;

/// The most results shown under the field.
pub(crate) const MOST: usize = 8;
/// How wide the list under a window's name is.
const WIDTH: f32 = 230.0;
/// How far in what replaces an fx stands under its field, and the rule beside it.
const INSET: f32 = 22.0;
const RULE: f32 = 10.0;
/// The field's corner.
const FIELD_R: f32 = 5.0;
/// What the current one's note says.
pub(crate) const IN_PLACE: &str = "in its place now";

/// Where the field is asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Under {
    /// The fx's line in the header's fx list.
    List,
    /// A built-in window's name.
    Window,
}

/// What the field asks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Asks {
    /// What stands where this fx is.
    Replace(FxId),
    /// What goes at the end of this track's chain, none the master's.
    Add(Option<TrackId>),
}

/// The field open, and what it chooses from.
pub(crate) struct ReplaceList {
    pub asks: Asks,
    pub under: Under,
    pub query: TextField,
    /// Of what is found, the one Enter takes.
    pub selected: usize,
    choices: Vec<Choice>,
    /// The plug-ins were still being looked for when the choices were made.
    scanning: bool,
    /// What the empty field says.
    hint: String,
    pub hover: Option<Pos2>,
}

impl ReplaceList {
    /// The fx it replaces, if that is what it asks.
    pub(crate) fn fx(&self) -> Option<FxId> {
        match self.asks {
            Asks::Replace(fx) => Some(fx),
            Asks::Add(_) => None,
        }
    }

    /// What the query finds, best first, as places in the choices: the first `MOST`.
    pub(crate) fn found(&self) -> Vec<usize> {
        let mut found = App::chosen(self.query.text(), &self.choices);
        found.truncate(MOST);
        found
    }
}

/// Where the field and its results are.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplaceListLayout {
    /// All of it: under a window, the frame; in the fx list, the lines it takes.
    pub rect: Rect,
    pub field: Rect,
    /// A line per result, the first under the field.
    pub results: Vec<Rect>,
}

/// The field at `field` and `n` results under it, a line each.
pub(crate) fn rows(rect: Rect, field: Rect, n: usize) -> ReplaceListLayout {
    let results = (0..n).map(|k| field.translate(vec2(0.0, (k + 1) as f32 * menu::LIST_LINE_H))).collect();
    ReplaceListLayout { rect, field, results }
}

impl App {
    /// Opens the field for `fx`, under its line or its window's name. Nothing for an fx
    /// that is gone.
    pub(crate) fn open_replace_list(&mut self, fx: FxId, under: Under) {
        let Some(choices) = self.choices("fx.replace", "kind", &json!({ "fx": fx.to_string() })) else { return };
        let name = crate::mixer::fx_title(self, fx).unwrap_or_default();
        // The first one that is not the one in place.
        let selected = usize::from(choices.first().is_some_and(|c| c.note == IN_PLACE));
        let (asks, hint) = (Asks::Replace(fx), format!("Replace {name} with…"));
        let query = TextField::default();
        self.replace_list = Some(ReplaceList { asks, under, query, selected, choices, scanning: false, hint, hover: None });
    }

    /// Opens the field that adds an fx to `track`'s chain, none the master's, in the fx list.
    pub(crate) fn open_add_list(&mut self, track: Option<TrackId>) {
        let choices = self.choices("fx.add", "kind", &json!({})).unwrap_or_default();
        self.replace_list = Some(ReplaceList {
            asks: Asks::Add(track),
            under: Under::List,
            query: TextField::default(),
            selected: 0,
            choices,
            scanning: self.plugins.is_scanning(),
            hint: "Find a plug-in".into(),
            hover: None,
        });
    }

    /// What is typed in the field, while it is open in the fx list or under a window.
    pub fn replace_list_open(&self) -> Option<&str> {
        self.replace_list.as_ref().map(|list| list.query.text())
    }

    /// The titles of what the field finds, as shown, and the one Enter takes.
    pub fn replace_list_found(&self) -> Option<(Vec<String>, usize)> {
        let list = self.replace_list.as_ref()?;
        Some((list.found().into_iter().map(|n| list.choices[n].title.clone()).collect(), list.selected))
    }

    /// Lets the field go when what it was on is: the fx, its list or its window.
    pub(crate) fn keep_replace_list(&mut self) {
        if self.replace_list.as_ref().is_some_and(|list| list.scanning) && !self.plugins.is_scanning() {
            let choices = self.choices("fx.add", "kind", &json!({})).unwrap_or_default();
            if let Some(list) = &mut self.replace_list {
                (list.choices, list.scanning) = (choices, false);
            }
        }
        let Some(list) = &self.replace_list else { return };
        let there = match (list.asks, list.under) {
            (Asks::Replace(fx), Under::List) => {
                self.find_fx(fx).is_some()
                    && self.fx_list_layout().is_some_and(|l| l.rows.iter().any(|r| r.fx == fx) || l.field.is_some())
            }
            (Asks::Replace(fx), Under::Window) => self.find_fx(fx).is_some() && self.fx_window(fx).is_some(),
            (Asks::Add(track), _) => self.fx_list_layout().is_some_and(|l| l.track == track && l.field.is_some()),
        };
        if !there {
            self.replace_list = None;
        }
    }

    /// The keys, while the field is open: all typing goes to it.
    pub(crate) fn replace_list_input(&mut self, events: &[egui::Event]) {
        for event in events {
            let Some(list) = self.replace_list.as_mut() else { return };
            let found = list.found().len();
            if let egui::Event::Key { key, pressed: true, .. } = event
                && matches!(key, Key::ArrowDown | Key::ArrowUp)
            {
                if found > 0 {
                    list.selected = match key {
                        Key::ArrowDown => (list.selected + 1).min(found - 1),
                        _ => list.selected.saturating_sub(1),
                    };
                }
                continue;
            }
            match list.query.feed(event) {
                Typed::Edited => list.selected = 0,
                Typed::Enter => {
                    let n = list.selected;
                    self.choose_found(n);
                }
                Typed::Escape => self.replace_list = None,
                Typed::Nothing => {}
            }
        }
    }

    /// Takes the `n`th of what is found, in the place of the fx or at the end of the chain,
    /// and lets the field go.
    pub(crate) fn choose_found(&mut self, n: usize) {
        let Some(list) = self.replace_list.take() else { return };
        let Some(&k) = list.found().get(n) else { return };
        let kind = list.choices[k].value.clone();
        match list.asks {
            Asks::Replace(fx) => self.act("fx.replace", json!({ "fx": fx.to_string(), "kind": kind })),
            Asks::Add(track) => {
                let chain = track.map_or_else(|| "master".to_string(), |id| id.to_string());
                self.act("fx.add", json!({ "track": chain, "kind": kind }));
            }
        }
    }

    /// Where the list under a window's name is, while it is open.
    pub fn replace_window_layout(&self) -> Option<ReplaceListLayout> {
        let list = self.replace_list.as_ref().filter(|list| list.under == Under::Window)?;
        let name = self.fx_window(list.fx()?)?.name;
        let n = list.found().len();
        let size = vec2(WIDTH, 2.0 * menu::LIST_PAD + (n + 1) as f32 * menu::LIST_LINE_H);
        let rect = Rect::from_min_size(name.left_bottom() + vec2(0.0, 2.0), size);
        let inside = rect.shrink(menu::LIST_PAD);
        Some(rows(rect, inside.with_max_y(inside.top() + menu::LIST_LINE_H), n))
    }

    /// Takes the pointer over the list under a window's name, before the windows.
    pub(crate) fn replace_window_pointer(&mut self) {
        self.keep_replace_list();
        let Some(layout) = self.replace_window_layout() else { return };
        let pointer = self.pointer_in(Part::ReplaceList, layout.rect);
        if let Some(list) = self.replace_list.as_mut() {
            list.hover = pointer.over;
        }
        if pointer.over.is_some() && pointer.secondary {
            return self.did(places::REPLACE_REST, Kind::Right);
        }
        let Some(p) = pointer.press() else {
            // A press beside it lets it go, and goes on to what it lands on; one on the
            // window's name leaves that to say.
            let window = self.replace_list.as_ref().and_then(|list| self.fx_window(list.fx()?));
            let on_name = pointer.hover.is_some_and(|p| window.is_some_and(|w| w.name.contains(p)));
            if pointer.pressed && !on_name {
                self.replace_list = None;
            }
            return;
        };
        self.press_replace_rows(&layout, p, (places::REPLACE_RESULT, places::REPLACE_FIELD, places::REPLACE_REST));
    }

    /// A press on the field's rows, in the fx list or under a window: a result is taken.
    pub(crate) fn press_replace_rows(
        &mut self,
        layout: &ReplaceListLayout,
        p: Pos2,
        (result, field, rest): (crate::gestures::Place, crate::gestures::Place, crate::gestures::Place),
    ) {
        if let Some(n) = layout.results.iter().position(|r| r.contains(p)) {
            self.did(result, Kind::Click);
            self.choose_found(n);
        } else if layout.field.contains(p) {
            self.press_on(field);
        } else {
            self.press_on(rest);
        }
    }

    /// Draws the list under a window's name, over the windows.
    pub(crate) fn replace_window_ui(&self, ctx: &egui::Context) {
        let Some(layout) = self.replace_window_layout() else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("replace-list")));
        crate::kit::menu::frame(&painter, &self.theme, layout.rect);
        self.draw_replace_rows(&painter, &layout);
    }

    /// The field and its results.
    pub(crate) fn draw_replace_rows(&self, painter: &Painter, layout: &ReplaceListLayout) {
        let Some(list) = &self.replace_list else { return };
        let t = &self.theme;
        let font = FontId::proportional(menu::TITLE_FONT);
        let at = pos2(layout.field.left() + 8.0, layout.field.center().y);
        crate::kit::value::filter(painter, t, layout.field, FIELD_R, (&list.query, true), "", (at, font.clone()));
        if list.query.is_empty() {
            painter.text(at + vec2(4.0, 0.0), Align2::LEFT_CENTER, &list.hint, font.clone(), t.faint);
        }
        let inset = if list.fx().is_some() { INSET } else { menu::LIST_SIDE };
        for (k, (row, n)) in layout.results.iter().zip(list.found()).enumerate() {
            let c = &list.choices[n];
            let row = row.with_min_x(row.left() + inset - menu::LIST_SIDE);
            if k == list.selected || list.hover.is_some_and(|p| row.contains(p)) {
                menu::choice(painter, t, row);
            }
            let in_place = c.note == IN_PLACE;
            let (title, note, ink) = match in_place {
                true => (format!("{} · {IN_PLACE}", c.title), "", t.dim),
                false => (c.title.clone(), c.note.as_str(), t.text),
            };
            let end = pos2(row.right() - menu::LIST_SIDE, row.center().y);
            let note = painter.text(end, Align2::RIGHT_CENTER, note, FontId::proportional(10.0), t.faint);
            let left = row.left() + menu::LIST_SIDE;
            let title = crate::scroll::fitted(painter, title, font.clone(), ink, (note.left() - 8.0 - left).max(20.0));
            painter.galley(pos2(left, row.center().y - title.size().y * 0.5), title, ink);
        }
        // A rule down the left of what replaces an fx, so it reads as under its line.
        if let (Some(_), Some(first), Some(last)) = (list.fx(), layout.results.first(), layout.results.last()) {
            painter.vline(first.left() + RULE, first.top() + 3.0..=last.bottom() - 3.0, egui::Stroke::new(1.0, t.line));
        }
    }
}
