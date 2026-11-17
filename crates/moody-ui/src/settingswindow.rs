//! The settings window (A-13): the settings and the keys, searched and changed in place.
//! It lies over the window as the palette does and holds no values of its own: every
//! frame it shows what the settings and keymap files gave, and a change is written to the
//! file and read back from it. The files stay the truth.

use crate::app::App;
use crate::commands::{Entry, fuzzy, words};
use crate::field::TextField;
use crate::keymap::{self, Chord, is_modifier};
use crate::scroll::{self, Spans};
use crate::settings::{self, SETTINGS, SettingDef, Shape};
use crate::timeline::Press;
use crate::visibility::SET_LINE;
use eframe::egui::{self, Align2, FontId, Key, Modifiers, Rect, Stroke, pos2, vec2};
use moody_core::Context;
use serde_json::{Value, json};

const WIDTH: f32 = 780.0;
const HEIGHT: f32 = 620.0;
const HEAD_H: f32 = 46.0;
/// A line of the keys; a setting's is as tall as its explanation needs.
const ROW_H: f32 = 28.0;
const FOOT_H: f32 = 26.0;
const PROBLEM_H: f32 = 18.0;
/// How many problems of the files are shown before "and n more".
const PROBLEMS: usize = 3;
const PAD: f32 = 16.0;
/// The room at the right of a line for its value and what puts it back.
const CONTROLS_W: f32 = 250.0;

/// Where the settings window was drawn last frame, and what it listed.
#[derive(Clone, Debug)]
pub struct SettingsLayout {
    pub frame: Rect,
    /// The tabs: the settings, then the keys.
    pub tabs: [Rect; 2],
    /// Whether the keys are shown rather than the settings.
    pub keys: bool,
    /// Everything the search finds, best first: the keys of settings, or the ids of actions.
    pub found: Vec<&'static str>,
    /// The lines in sight.
    pub rows: Vec<SettingsRow>,
    /// The problems of the files, as shown.
    pub problems: Vec<String>,
}

/// A line of the settings window: a setting, or an action with its key.
#[derive(Clone, Debug)]
pub struct SettingsRow {
    pub id: &'static str,
    /// Its place in what was found.
    pub index: usize,
    pub rect: Rect,
    /// A setting's value, or an action's key ("" when it has none), as shown.
    pub value: String,
    /// Where the value is: a field to type in, or the key, pressed to give another.
    pub control: Rect,
    /// What a setting of a few values can be, each to click.
    pub choices: Vec<(Rect, &'static str)>,
    /// Whether it differs from the default.
    pub changed: bool,
    /// Puts the default back: there when it differs.
    pub reset: Option<Rect>,
    /// Takes the key away: there when the action has one.
    pub remove: Option<Rect>,
}

pub(crate) struct SettingsWindow {
    keys: bool,
    query: TextField,
    /// The highlighted line, as its place in what is found.
    selected: usize,
    scroll: f32,
    /// The highlight moved: the list scrolls to show it.
    reveal: bool,
    mode: Mode,
    /// What the window has to say about the last thing done in it.
    note: String,
    layout: SettingsLayout,
}

enum Mode {
    Browse,
    /// Typing a setting's value.
    Edit {
        key: &'static str,
        field: TextField,
    },
    /// Waiting for the key to bind an action to. `taken` is a key that was pressed and
    /// already does something else: pressing it again moves it.
    Bind {
        entry: Entry,
        taken: Option<Chord>,
    },
}

/// A line as it is drawn, whichever tab it is of.
struct Line {
    id: &'static str,
    title: &'static str,
    doc: &'static str,
    value: String,
    default: String,
    changed: bool,
    choices: &'static [&'static str],
    /// A setting whose value is typed as text, not a number: its field is wider.
    wide: bool,
    /// The key only works in the editor.
    editor: bool,
}

impl SettingsWindow {
    /// Shows the settings or the keys, from the top.
    fn show(&mut self, keys: bool) {
        if self.keys != keys {
            (self.keys, self.selected, self.scroll) = (keys, 0, 0.0);
            self.note.clear();
        }
    }
}

impl App {
    pub(crate) fn open_settings(&mut self) {
        if self.settings_window.is_some() {
            return;
        }
        self.session.commit_preview();
        self.press = Press::None;
        self.input_menu = None;
        self.context = None;
        self.palette = None;
        self.settings_window = Some(SettingsWindow {
            keys: false,
            query: TextField::default(),
            selected: 0,
            scroll: 0.0,
            reveal: false,
            mode: Mode::Browse,
            note: String::new(),
            layout: SettingsLayout {
                frame: Rect::NOTHING,
                tabs: [Rect::NOTHING; 2],
                keys: false,
                found: Vec::new(),
                rows: Vec::new(),
                problems: Vec::new(),
            },
        });
    }

    /// The settings `query` finds by name, key or a word of their explanation, best
    /// first; all of them in the order of the registry when nothing is typed.
    fn settings_found(&self, query: &str) -> Vec<&'static SettingDef> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return SETTINGS.iter().collect();
        }
        let score = |def: &SettingDef| {
            let named = fuzzy(&query, def.title()).max(fuzzy(&query, def.key).map(|score| score - 5));
            named.max(words(&query, def.doc).map(|score| score - 3))
        };
        let mut found: Vec<(i32, usize, &SettingDef)> =
            SETTINGS.iter().enumerate().filter_map(|(n, def)| Some((score(def)?, n, def))).collect();
        found.sort_by_key(|(score, n, _)| (-score, *n));
        found.into_iter().map(|(_, _, def)| def).collect()
    }

    /// The actions, commands and macros `query` finds by title, id, another name or their
    /// key ("cmd+s"), best first.
    fn keys_found(&self, query: &str) -> Vec<Entry> {
        let query = query.trim().to_lowercase();
        let listed = self.entries().into_iter().filter(|e| settings::by_id(e.id).is_none() && !e.id.starts_with(SET_LINE));
        let entries: Vec<Entry> = listed.chain(self.entry_of("palette.open")).collect();
        if query.is_empty() {
            return entries;
        }
        let score = |entry: &Entry| {
            let named = fuzzy(&query, entry.title).max(fuzzy(&query, entry.id).map(|score| score - 5));
            let others = entry.also.split(',').map(str::trim).filter(|other| !other.is_empty());
            let other = others.filter_map(|other| Some(fuzzy(&query, other)? - 3)).max();
            let key = self.keymap.shown(entry.id).map(|(chord, _)| chord.spec());
            let keyed = key.and_then(|key| match key == query {
                true => Some(200),
                false => (query.len() >= 3 && key.contains(&query)).then_some(60),
            });
            named.max(other).max(keyed)
        };
        let mut found: Vec<(i32, usize, Entry)> =
            entries.into_iter().enumerate().filter_map(|(n, entry)| Some((score(&entry)?, n, entry))).collect();
        found.sort_by_key(|(score, n, _)| (-score, *n));
        found.into_iter().map(|(_, _, entry)| entry).collect()
    }

    /// What the window lists now.
    fn settings_lines(&self, window: &SettingsWindow) -> Vec<Line> {
        if window.keys {
            let defaults = self.keymap.defaults();
            let shown = |key: Option<(Chord, Option<Context>)>| key.map(|(chord, _)| chord.to_string());
            let line = |entry: Entry| {
                let (now, default) = (self.keymap.shown(entry.id), defaults.shown(entry.id));
                Line {
                    id: entry.id,
                    title: entry.title,
                    doc: "",
                    value: shown(now).unwrap_or_default(),
                    default: shown(default).unwrap_or_else(|| "no key".into()),
                    changed: now != default,
                    choices: &[],
                    wide: false,
                    editor: now.is_some_and(|(_, context)| context == Some(Context::MidiEditor)),
                }
            };
            return self.keys_found(window.query.text()).into_iter().map(line).collect();
        }
        let line = |def: &'static SettingDef| {
            let value = self.settings.get(def.key).map_or_else(String::new, |value| value.show());
            let default = settings::Value::of(def.default).show();
            Line {
                id: def.key,
                title: def.title(),
                doc: def.doc,
                changed: value != default,
                value,
                default,
                choices: match def.shape {
                    Shape::Choice(choices) => choices,
                    _ => &[],
                },
                wide: matches!(def.shape, Shape::Text),
                editor: false,
            }
        };
        self.settings_found(window.query.text()).into_iter().map(line).collect()
    }

    /// The ids of what the window lists now.
    fn settings_ids(&self, window: &SettingsWindow) -> Vec<&'static str> {
        match window.keys {
            true => self.keys_found(window.query.text()).iter().map(|entry| entry.id).collect(),
            false => self.settings_found(window.query.text()).iter().map(|def| def.key).collect(),
        }
    }

    /// What an action is called, for a note.
    fn title_of(&self, id: &str) -> String {
        self.entry_of(id).map_or_else(|| id.to_string(), |entry| entry.title.trim_end_matches('…').to_string())
    }

    /// Enter or a click on a line's value: a setting of a few values takes the next, any
    /// other opens its field, and an action waits for its key.
    fn settings_change(&mut self, window: &mut SettingsWindow, id: &'static str) {
        if window.keys {
            let Some(entry) = self.entry_of(id) else { return };
            match entry.params.iter().any(|p| p.default.is_none()) {
                true => window.note = format!("{} needs arguments: bind it in the keymap file", self.title_of(id)),
                false => {
                    window.note.clear();
                    window.mode = Mode::Bind { entry, taken: None };
                }
            }
            return;
        }
        let Some(def) = settings::def(id) else { return };
        let current = self.settings.get(def.key).map_or_else(String::new, |value| value.show());
        match def.shape {
            Shape::Choice(choices) => {
                let next = choices.iter().position(|choice| *choice == current).map_or(0, |at| (at + 1) % choices.len());
                self.settings_set(window, def.key, &json!(choices[next]));
            }
            _ => {
                window.note.clear();
                window.mode = Mode::Edit { key: def.key, field: TextField::selected(current) };
            }
        }
    }

    /// Writes a setting to the file. Returns whether it could.
    fn settings_set(&mut self, window: &mut SettingsWindow, key: &str, value: &Value) -> bool {
        let done = self.set_setting(key, value);
        let ok = done.is_ok();
        window.note = match done {
            Ok(said) | Err(said) => said,
        };
        ok
    }

    /// Puts a line back to its default: a setting's value, or an action's key.
    fn settings_reset(&mut self, window: &mut SettingsWindow, id: &'static str) {
        if !window.keys {
            self.settings_set(window, id, &Value::Null);
            return;
        }
        let keys = self.keymap.default_keys(id);
        window.note = match keymap::reset_binds(&self.keymap_path, id, &keys) {
            Ok(()) => {
                self.load_keymap();
                match self.keymap.shown(id) {
                    Some((chord, _)) => format!("{} is {chord} again", self.title_of(id)),
                    None => format!("{} has no key again", self.title_of(id)),
                }
            }
            Err(why) => why,
        };
    }

    /// Takes the key an action shows away from it.
    fn settings_unbind(&mut self, window: &mut SettingsWindow, id: &'static str) {
        let Some((chord, context)) = self.keymap.shown(id) else {
            window.note = format!("{} has no key", self.title_of(id));
            return;
        };
        // A key of the file goes with its line; a built-in one is turned off in the file.
        let off = !self.keymap.in_file(chord, context);
        window.note = match keymap::remove_bind(&self.keymap_path, chord, context, off) {
            Ok(()) => {
                self.load_keymap();
                match self.keymap.shown(id) {
                    Some((left, _)) => format!("{chord} no longer runs {}; {left} still does", self.title_of(id)),
                    None => format!("{chord} no longer runs {}", self.title_of(id)),
                }
            }
            Err(why) => why,
        };
    }

    /// While the settings window is open, all typing goes to it.
    pub(crate) fn settings_input(&mut self, events: &[egui::Event]) {
        let Some(mut window) = self.settings_window.take() else { return };
        // A key pressed to be bound also arrives as the letter it types: not for the search.
        let binding = matches!(window.mode, Mode::Bind { .. });
        for event in events {
            let open = match event {
                egui::Event::Text(_) if binding => true,
                egui::Event::Text(text) | egui::Event::Paste(text) => {
                    let text = text.replace(['\n', '\r'], " ");
                    match &mut window.mode {
                        Mode::Browse => {
                            window.query.insert(&text);
                            (window.selected, window.scroll) = (0, 0.0);
                        }
                        Mode::Edit { field, .. } => field.insert(&text),
                        Mode::Bind { .. } => {}
                    }
                    window.note.clear();
                    true
                }
                egui::Event::Key { key, physical_key, pressed: true, repeat, modifiers } => {
                    self.settings_key(&mut window, physical_key.unwrap_or(*key), *modifiers, *repeat)
                }
                _ => true,
            };
            if !open {
                return;
            }
        }
        self.settings_window = Some(window);
    }

    /// A key pressed in the settings window. Returns whether it stays open.
    fn settings_key(&mut self, window: &mut SettingsWindow, key: Key, modifiers: Modifiers, repeat: bool) -> bool {
        match &mut window.mode {
            Mode::Browse => {
                let found = self.settings_ids(window);
                let id = found.get(window.selected).copied();
                match (key, id) {
                    (Key::R, Some(id)) if modifiers.command => self.settings_reset(window, id),
                    (Key::U, Some(id)) if modifiers.command && window.keys => self.settings_unbind(window, id),
                    _ => {
                        let typed = window.query.text().len();
                        if window.query.key(key, modifiers) {
                            if window.query.text().len() != typed {
                                (window.selected, window.scroll) = (0, 0.0);
                            }
                            return true;
                        }
                        match (key, id) {
                            (Key::Escape, _) => return false,
                            (Key::ArrowDown, _) => {
                                window.selected = (window.selected + 1).min(found.len().saturating_sub(1));
                                window.reveal = true;
                            }
                            (Key::ArrowUp, _) => {
                                window.selected = window.selected.saturating_sub(1);
                                window.reveal = true;
                            }
                            (Key::Tab, _) => window.show(!window.keys),
                            (Key::Enter, Some(id)) => self.settings_change(window, id),
                            _ => {}
                        }
                    }
                }
            }
            Mode::Edit { key: setting, field } => {
                if field.key(key, modifiers) {
                    return true;
                }
                match key {
                    Key::Escape => window.mode = Mode::Browse,
                    Key::Enter => {
                        let (setting, typed) = (*setting, json!(field.text()));
                        if self.settings_set(window, setting, &typed) {
                            window.mode = Mode::Browse;
                        }
                    }
                    _ => {}
                }
            }
            Mode::Bind { entry, taken } => {
                if key == Key::Escape {
                    window.note.clear();
                    window.mode = Mode::Browse;
                } else if !repeat && !is_modifier(key) {
                    let chord = Chord::of(modifiers, key);
                    let does = |context| {
                        let bind = self.keymap.lookup(chord, context).filter(|bind| bind.action != entry.id);
                        bind.map(|bind| self.title_of(&bind.action))
                    };
                    // A binding of the file is the key's everywhere: what it does in the
                    // editor is lost with what it does in the timeline, and said with it.
                    let other = does(Context::Timeline);
                    let editor = does(Context::MidiEditor).filter(|title| Some(title) != other.as_ref());
                    let does = match (other, editor) {
                        (Some(other), Some(editor)) => Some(format!("{other} and, in the editor, {editor}")),
                        (Some(other), None) => Some(other),
                        (None, Some(editor)) => Some(format!("{editor} in the editor")),
                        (None, None) => None,
                    };
                    match does {
                        // The key does something else: say so, and take it only when it is
                        // pressed a second time.
                        Some(does) if *taken != Some(chord) => {
                            *taken = Some(chord);
                            window.note = format!("{chord} is {does}. Press it again to move it here, or another key");
                        }
                        _ => {
                            let entry = *entry;
                            let done = keymap::write_bind(&self.keymap_path, chord, entry.id);
                            self.load_keymap();
                            // A binding the file limits to the editor is still above it there.
                            let kept = self.keymap.lookup(chord, Context::MidiEditor).filter(|bind| bind.action != entry.id);
                            window.note = match (done, kept.map(|bind| self.title_of(&bind.action))) {
                                (Ok(()), Some(kept)) => {
                                    format!("{chord} is now {}; in the editor it stays {kept}", self.title_of(entry.id))
                                }
                                (Ok(()), None) => format!("{chord} is now {}", self.title_of(entry.id)),
                                (Err(why), _) => why,
                            };
                            window.mode = Mode::Browse;
                        }
                    }
                }
            }
        }
        true
    }

    /// A press in the window, on what the last frame drew.
    fn settings_press(&mut self, window: &mut SettingsWindow, p: egui::Pos2) {
        // What was being typed is kept, as far as it can be, by a press elsewhere; a key
        // being waited for is not waited for any longer.
        match std::mem::replace(&mut window.mode, Mode::Browse) {
            Mode::Edit { key, field } => {
                if window.layout.rows.iter().any(|row| row.id == key && row.control.contains(p)) {
                    window.mode = Mode::Edit { key, field };
                    return;
                }
                self.settings_set(window, key, &json!(field.text()));
            }
            Mode::Bind { .. } => window.note.clear(),
            Mode::Browse => {}
        }
        if let Some(tab) = window.layout.tabs.iter().position(|tab| tab.contains(p)) {
            window.show(tab == 1);
            return;
        }
        let Some(row) = window.layout.rows.iter().find(|row| row.rect.contains(p)).cloned() else { return };
        window.selected = row.index;
        if row.reset.is_some_and(|reset| reset.contains(p)) {
            self.settings_reset(window, row.id);
        } else if row.remove.is_some_and(|remove| remove.contains(p)) {
            self.settings_unbind(window, row.id);
        } else if let Some((_, choice)) = row.choices.iter().find(|(rect, _)| rect.contains(p)) {
            self.settings_set(window, row.id, &json!(choice));
        } else if row.control.contains(p) {
            self.settings_change(window, row.id);
        }
    }

    /// Draws the settings window over the window and takes the clicks on it. A click
    /// anywhere else closes it.
    pub(crate) fn settings_ui(&mut self, ctx: &egui::Context) {
        let Some(mut window) = self.settings_window.take() else { return };
        let (pressed, pointer, wheel) =
            ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.interact_pos(), scroll::wheel(&i.events)));
        if pressed
            && let Some(p) = pointer
            && window.layout.frame.is_positive()
        {
            if !window.layout.frame.contains(p) {
                return;
            }
            self.settings_press(&mut window, p);
        }

        let t = self.theme.clone();
        let screen = ctx.content_rect();
        let frame =
            Rect::from_center_size(screen.center(), vec2(WIDTH.min(screen.width() - 32.0), HEIGHT.min(screen.height() - 64.0)));
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("settings-window")));
        painter.rect_filled(screen, 0.0, t.scrim);
        painter.rect_filled(frame, 8.0, t.panel);
        painter.rect_stroke(frame, 8.0, Stroke::new(1.0, t.line), egui::StrokeKind::Outside);
        let painter = painter.with_clip_rect(frame);
        let (body, small, mono) = (FontId::proportional(13.0), FontId::proportional(11.0), FontId::monospace(10.0));
        let width_of = |text: &str, font: &FontId| painter.layout_no_wrap(text.to_string(), font.clone(), t.text).size().x;
        let (left, right) = (frame.left() + PAD, frame.right() - PAD);

        // The head: the tabs, then the search.
        let head_y = frame.top() + HEAD_H * 0.5;
        let mut x = left;
        let mut tabs = [Rect::NOTHING; 2];
        for (n, name) in ["Settings", "Keys"].into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(x, frame.top()), vec2(width_of(name, &body) + 20.0, HEAD_H));
            let current = (n == 1) == window.keys;
            painter.text(rect.center(), Align2::CENTER_CENTER, name, body.clone(), if current { t.text } else { t.dim });
            if current {
                let under =
                    Rect::from_min_max(pos2(rect.left() + 6.0, rect.bottom() - 2.0), pos2(rect.right() - 6.0, rect.bottom()));
                painter.rect_filled(under, 1.0, t.accent);
            }
            tabs[n] = rect;
            x = rect.right();
        }
        let search = Rect::from_min_max(pos2(x + 12.0, head_y - 13.0), pos2(right, head_y + 13.0));
        painter.rect_filled(search, 5.0, t.bg);
        painter.rect_stroke(search, 5.0, Stroke::new(1.0, t.line), egui::StrokeKind::Inside);
        let at = pos2(search.left() + 10.0, head_y);
        let browsing = matches!(window.mode, Mode::Browse);
        if window.query.is_empty() {
            let ask = if window.keys { "Search actions and keys" } else { "Search settings" };
            painter.text(at, Align2::LEFT_CENTER, ask, body.clone(), t.faint);
            if browsing {
                painter
                    .line_segment([pos2(at.x - 2.0, head_y - 8.0), pos2(at.x - 2.0, head_y + 8.0)], Stroke::new(1.0, t.accent));
            }
        } else if browsing {
            window.query.paint(&painter, at, body.clone(), t.text, t.accent, t.selection());
        } else {
            painter.text(at, Align2::LEFT_CENTER, window.query.text(), body.clone(), t.text);
        }
        painter.line_segment(
            [pos2(frame.left(), frame.top() + HEAD_H), pos2(frame.right(), frame.top() + HEAD_H)],
            Stroke::new(1.0, t.line),
        );

        // The problems of the files stand above the foot, whichever tab is shown.
        let mut problems = self.config_problems();
        if problems.len() > PROBLEMS {
            let more = problems.len() - (PROBLEMS - 1);
            problems.truncate(PROBLEMS - 1);
            problems.push(format!("and {more} more in the files"));
        }
        let band_h = if problems.is_empty() { 0.0 } else { problems.len() as f32 * PROBLEM_H + 8.0 };
        let foot = frame.bottom() - FOOT_H;
        let list = Rect::from_min_max(pos2(frame.left(), frame.top() + HEAD_H + 1.0), pos2(frame.right(), foot - band_h));

        // The lines, each as tall as it needs, scrolled a whole line at a time.
        let lines = self.settings_lines(&window);
        window.selected = window.selected.min(lines.len().saturating_sub(1));
        let text_w = frame.width() - 2.0 * PAD - CONTROLS_W - 12.0;
        let docs: Vec<Option<std::sync::Arc<egui::Galley>>> = lines
            .iter()
            .map(|line| (!line.doc.is_empty()).then(|| painter.layout(line.doc.to_string(), small.clone(), t.dim, text_w)))
            .collect();
        let heights = docs.iter().map(|doc| doc.as_ref().map_or(ROW_H, |doc| 10.0 + 18.0 + doc.size().y + 10.0));
        let spans = Spans::stacked(heights, 0.0, 0.0);
        let room = list.height();
        window.scroll = (window.scroll - wheel.y).clamp(0.0, spans.most(room));
        if std::mem::take(&mut window.reveal)
            && let Some((start, end)) = spans.spans.get(window.selected).copied()
        {
            let offset = spans.offset(room, window.scroll);
            if start < offset {
                window.scroll = start;
            } else if end > offset + room {
                // The first line from which the highlighted one is whole at the foot.
                window.scroll = spans.spans.iter().map(|span| span.0).find(|from| end - from <= room).unwrap_or(start);
            }
        }
        let binding = match &window.mode {
            Mode::Bind { entry, .. } => Some(entry.id),
            _ => None,
        };
        let mut rows = Vec::new();
        for (n, place) in spans.place(room, window.scroll).into_iter().enumerate() {
            let Some(y) = place else { continue };
            let line = &lines[n];
            let rect =
                Rect::from_min_size(pos2(frame.left(), list.top() + y), vec2(frame.width(), spans.spans[n].1 - spans.spans[n].0));
            if n == window.selected {
                painter.rect_filled(rect.shrink2(vec2(6.0, 1.0)), 5.0, t.line);
            }
            // The value and what puts it back, from the right edge leftwards.
            let mid = if line.doc.is_empty() { rect.center().y } else { rect.top() + 20.0 };
            let edge = right - 6.0;
            let mut choices = Vec::new();
            let boxed = |control: Rect, lit: bool| {
                painter.rect_filled(control, 5.0, t.bg);
                painter.rect_stroke(
                    control,
                    5.0,
                    Stroke::new(1.0, if lit { t.accent } else { t.line }),
                    egui::StrokeKind::Inside,
                );
            };
            let control = if !line.choices.is_empty() {
                let widths: Vec<f32> = line.choices.iter().map(|choice| width_of(choice, &small) + 18.0).collect();
                let control = Rect::from_min_max(pos2(edge - widths.iter().sum::<f32>(), mid - 12.0), pos2(edge, mid + 12.0));
                boxed(control, false);
                let mut x = control.left();
                for (choice, width) in line.choices.iter().zip(widths) {
                    let part = Rect::from_min_max(pos2(x, control.top()), pos2(x + width, control.bottom()));
                    let current = *choice == line.value;
                    if current {
                        painter.rect_filled(part.shrink(2.0), 4.0, t.selection());
                    }
                    painter.text(
                        part.center(),
                        Align2::CENTER_CENTER,
                        *choice,
                        small.clone(),
                        if current { t.text } else { t.dim },
                    );
                    choices.push((part, *choice));
                    x += width;
                }
                control
            } else if window.keys {
                let waiting = binding == Some(line.id);
                let (label, ink) = match (waiting, line.value.is_empty()) {
                    (true, _) => ("press a key", t.text),
                    (false, true) => ("no key", t.faint),
                    (false, false) => (line.value.as_str(), t.text),
                };
                let control = Rect::from_min_max(
                    pos2(edge - (width_of(label, &small) + 18.0).max(40.0), mid - 11.0),
                    pos2(edge, mid + 11.0),
                );
                boxed(control, waiting);
                painter.text(control.center(), Align2::CENTER_CENTER, label, small.clone(), ink);
                control
            } else {
                let control =
                    Rect::from_min_max(pos2(edge - if line.wide { 170.0 } else { 110.0 }, mid - 12.0), pos2(edge, mid + 12.0));
                let at = pos2(control.left() + 9.0, mid);
                match &window.mode {
                    Mode::Edit { key, field } if *key == line.id => {
                        boxed(control, true);
                        field.paint(
                            &painter.with_clip_rect(control.shrink(2.0)),
                            at,
                            body.clone(),
                            t.text,
                            t.accent,
                            t.selection(),
                        );
                    }
                    _ => {
                        boxed(control, false);
                        painter.galley(
                            at - vec2(0.0, 8.0),
                            scroll::fitted(&painter, &line.value, body.clone(), t.text, control.width() - 18.0),
                            t.text,
                        );
                    }
                }
                control
            };
            let mut x = control.left() - 8.0;
            // A small button left of the value: what it says, where it is.
            let mut button = |label: &str| {
                let rect = Rect::from_min_max(pos2(x - width_of(label, &small) - 14.0, mid - 10.0), pos2(x, mid + 10.0));
                painter.rect_filled(rect, 4.0, t.panel);
                painter.rect_stroke(rect, 4.0, Stroke::new(1.0, t.line), egui::StrokeKind::Inside);
                painter.text(rect.center(), Align2::CENTER_CENTER, label, small.clone(), t.dim);
                x = rect.left() - 6.0;
                rect
            };
            let remove = (window.keys && !line.value.is_empty()).then(|| button("Remove"));
            let reset = line.changed.then(|| button("Reset"));
            if line.editor {
                let said = painter.text(pos2(x - 2.0, mid), Align2::RIGHT_CENTER, "in the editor", small.clone(), t.faint);
                x = said.left() - 6.0;
            }

            // The name, its id and its explanation, never under what is at the right.
            let names = painter.with_clip_rect(Rect::from_min_max(rect.min, pos2(x - 4.0, rect.bottom())).intersect(frame));
            let at = pos2(left + 6.0, mid);
            if line.changed {
                painter.circle_filled(pos2(left - 3.0, mid), 2.5, t.accent);
            }
            let title = names.text(at, Align2::LEFT_CENTER, line.title, body.clone(), t.text);
            let id = names.text(pos2(title.right() + 10.0, mid + 1.0), Align2::LEFT_CENTER, line.id, mono.clone(), t.faint);
            if line.changed {
                let default = format!("default: {}", line.default);
                names.text(pos2(id.right() + 10.0, mid), Align2::LEFT_CENTER, default, small.clone(), t.dim);
            }
            if let Some(doc) = &docs[n] {
                painter.galley(pos2(at.x, rect.top() + 31.0), doc.clone(), t.dim);
            }
            rows.push(SettingsRow {
                id: line.id,
                index: n,
                rect,
                value: line.value.clone(),
                control,
                choices,
                changed: line.changed,
                reset,
                remove,
            });
        }
        if lines.is_empty() {
            painter.text(list.center(), Align2::CENTER_CENTER, "Nothing matches", body.clone(), t.faint);
        }
        let track =
            Rect::from_min_max(pos2(frame.right() - 6.0, list.top() + 3.0), pos2(frame.right() - 3.0, list.bottom() - 3.0));
        scroll::draw_bar(&painter, &t, track, room, spans.total, spans.offset(room, window.scroll));

        if !problems.is_empty() {
            let top = foot - band_h;
            painter.line_segment([pos2(frame.left(), top), pos2(frame.right(), top)], Stroke::new(1.0, t.line));
            for (n, problem) in problems.iter().enumerate() {
                let line = scroll::fitted(&painter, problem, small.clone(), t.muted, frame.width() - 2.0 * PAD);
                painter.galley(pos2(left, top + 5.0 + n as f32 * PROBLEM_H), line, t.muted);
            }
        }

        // The foot: what was just done, else what the keys do here.
        painter.line_segment([pos2(frame.left(), foot), pos2(frame.right(), foot)], Stroke::new(1.0, t.line));
        let cmd = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
        let hint = match &window.mode {
            Mode::Browse if window.keys => {
                format!(
                    "Enter binds a key · {cmd}U takes it away · {cmd}R puts back the default · Tab shows the settings · Esc closes"
                )
            }
            Mode::Browse => format!("Enter changes · {cmd}R puts back the default · Tab shows the keys · Esc closes"),
            Mode::Edit { .. } => "Enter keeps · Esc goes back".to_string(),
            Mode::Bind { entry, .. } => format!("Press the key for {} · Esc goes back", self.title_of(entry.id)),
        };
        let (said, ink) = match window.note.is_empty() {
            true => (hint, t.faint),
            false if binding.is_some() => (format!("{} · Esc goes back", window.note), t.text),
            false => (window.note.clone(), t.text),
        };
        let count = match window.query.is_empty() {
            true => String::new(),
            false => format!("{} found", lines.len()),
        };
        let count = painter.text(pos2(right, foot + FOOT_H * 0.5), Align2::RIGHT_CENTER, count, small.clone(), t.faint);
        let said = scroll::fitted(&painter, said, small.clone(), ink, count.left() - 12.0 - left);
        painter.galley(pos2(left, foot + FOOT_H * 0.5 - said.size().y * 0.5), said, ink);

        window.layout =
            SettingsLayout { frame, tabs, keys: window.keys, found: lines.iter().map(|line| line.id).collect(), rows, problems };
        self.settings_window = Some(window);
    }

    /// Where the open settings window was drawn, and what it lists.
    pub fn settings_layout(&self) -> Option<&SettingsLayout> {
        self.settings_window.as_ref().map(|window| &window.layout)
    }

    /// What the open settings window last had to say.
    pub fn settings_note(&self) -> &str {
        self.settings_window.as_ref().map_or("", |window| &window.note)
    }

    /// What is typed in the open settings window: in the field of the setting being
    /// changed, else in its search; with whether all of it is selected.
    pub fn settings_field(&self) -> Option<(&str, bool)> {
        let window = self.settings_window.as_ref()?;
        let field = match &window.mode {
            Mode::Edit { field, .. } => field,
            _ => &window.query,
        };
        Some((field.text(), field.is_selected()))
    }
}
