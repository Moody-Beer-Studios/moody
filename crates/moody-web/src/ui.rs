//! The page's half: the effect's window, drawn by moody-draw as the app draws one over the song
//! (its bar, then its panel), into meshes for the page's WebGL. The page hands in the pointer;
//! a drag on a row moves its value as in the app (sideways across the row, ⇧ finer, a double
//! click back to the default), the bar's switch bypasses it, and what changed is handed back
//! for the worklet (`ui_changes`, `ui_bypass_changed`).

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use moody_draw::fxview::pair::{self, End, Pair};
use moody_draw::fxview::{self, eqface, grips, panel, rows, window};
use moody_draw::kit::{State, pick, span};
use moody_draw::theme::Theme;
use moody_dsp::fx::{Builtin, ParamDesc, Readout, Unit, analyser, eq, tuner};
use moody_dsp::spectrum::Spectrum;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A press that opened a list, held this long and let go on a line, takes it, as in the app.
const SLIDE_SECS: f64 = 0.22;

/// The list a choice opened: of which value, from where, and what it was.
#[derive(Clone, Copy)]
struct Open {
    name: &'static str,
    names: &'static [&'static str],
    /// The EQ's band whose type it is.
    band: Option<usize>,
    anchor: Rect,
    was: usize,
    since: f64,
    /// The press that opened it is still held, and has been over a line.
    held: bool,
    slid: bool,
}

impl Open {
    fn with<T>(&self, works: bool, f: impl FnOnce(&pick::Items) -> T) -> T {
        match self.band {
            Some(b) => f(&eqface::items(&format!("Band {}", b + 1), works, false)),
            // A time's Off has a button of its own.
            None => f(&pick::Items { names: self.names, skip: (self.names[0] == "Off") as usize, ..pick::Items::default() }),
        }
    }
}

/// How much finer a drag moves with ⇧ held, as in the app (`crate::finer` there).
const FINER: f64 = 0.1;

struct Ui {
    ctx: Context,
    theme: Theme,
    builtin: &'static Builtin,
    /// The track it is on, named in the bar and the panel's head.
    owner: String,
    /// Whether it works (the switch green), and whether the page has yet to hear it changed.
    works: bool,
    works_changed: bool,
    /// The cross, pressed since the page last asked.
    closed: bool,
    values: BTreeMap<u32, f64>,
    readout: Option<Arc<Readout>>,
    /// The canvas, in points, and how many pixels a point is.
    size: [f32; 2],
    scale: f32,
    events: Vec<Event>,
    pointer: Option<Pos2>,
    modifiers: Modifiers,
    /// The row held, where the drag began and where its value stood along it then.
    held: Option<(&'static str, f32, f64)>,
    /// The end held of a bar with two, where the drag began and where both ends were.
    end_held: Option<(Pair, End, f32, (f64, f64))>,
    /// An EQ's band shown, its handle held (where it was pressed and the band then), and its
    /// layout as last drawn.
    band: usize,
    band_held: Option<(Pos2, eq::BandSettings)>,
    face: Option<eqface::EqFace>,
    view: Option<Rect>,
    open: Option<Open>,
    scroll: f32,
    rows: Vec<(&'static str, Rect)>,
    list: Rect,
    total: f32,
    /// The value dragged in the picture, from where, and what it was.
    grip: Option<(ParamDesc, Pos2, f64)>,
    /// Freeze or Hold, under the picture.
    big: Option<(&'static str, Rect)>,
    /// Values moved since the page last asked: id and value, in pairs.
    changes: Vec<f64>,
    /// The frame's meshes and textures, for the page.
    meshes: Vec<u8>,
    textures: Vec<u8>,
    freed: Vec<u32>,
    /// What an EQ or the analyser shows of the sound, and what the tuner heard, followed in
    /// the page's time as the app follows them in the window's.
    spectrum: Spectrum,
    tuner: fxview::TunerWatch,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Ui) -> T) -> Option<T> {
    UI.with_borrow_mut(|u| u.as_mut().map(f))
}

/// The two faces a panel is drawn in, egui's Light and Hack, without the emoji, symbol, bold
/// and italic faces the app has: they would be most of what a page downloads. The bold and
/// italic families fall back on the Light. `every_text_a_panel_draws_has_its_letters` holds
/// that nothing a panel says is missing.
fn fonts() -> egui::FontDefinitions {
    use egui::{FontData, FontFamily};
    use moody_draw::kit::font::{BOLD, ITALIC};
    let mut defs = egui::FontDefinitions::empty();
    defs.font_data.insert("light".into(), FontData::from_static(epaint_default_fonts::UBUNTU_LIGHT).into());
    defs.font_data.insert("hack".into(), FontData::from_static(epaint_default_fonts::HACK_REGULAR).into());
    // Hack has the arrows Ubuntu lacks (the multi-tap's L ↑ R ↓).
    let light = vec!["light".to_string(), "hack".into()];
    defs.families.insert(FontFamily::Proportional, light.clone());
    defs.families.insert(FontFamily::Monospace, vec!["hack".into(), "light".into()]);
    defs.families.insert(FontFamily::Name(BOLD.into()), light.clone());
    defs.families.insert(FontFamily::Name(ITALIC.into()), light);
    defs
}

/// Sets up the panel of the `n`th effect for a canvas `width` × `height` points of `scale`
/// pixels each, in the light theme or the dark.
#[unsafe(no_mangle)]
pub extern "C" fn ui_init(n: u32, width: f32, height: f32, scale: f32, light: bool) -> bool {
    let Some(builtin) = crate::effect(n) else { return false };
    let ctx = Context::default();
    ctx.set_fonts(fonts());
    let theme = moody_draw::theme::builtin(if light { "light" } else { "dark" }).expect("the built-in themes ship");
    // The page's copy of what the effect measures, as large as the worklet's.
    let readout = builtin.make().readout().map(|r| Arc::new(Readout::new(r.len(), r.ring_len())));
    UI.with_borrow_mut(|u| {
        *u = Some(Ui {
            ctx,
            theme,
            builtin,
            owner: "Drums".into(),
            works: true,
            works_changed: false,
            closed: false,
            values: builtin.params.iter().map(|d| (d.id, d.default)).collect(),
            readout,
            size: [width, height],
            scale,
            events: Vec::new(),
            pointer: None,
            modifiers: Modifiers::NONE,
            held: None,
            band: 0,
            end_held: None,
            band_held: None,
            face: None,
            view: None,
            open: None,
            scroll: 0.0,
            rows: Vec::new(),
            list: Rect::NOTHING,
            total: 0.0,
            big: None,
            grip: None,
            changes: Vec::new(),
            meshes: Vec::new(),
            textures: Vec::new(),
            spectrum: Spectrum::default(),
            tuner: fxview::TunerWatch::default(),
            freed: Vec::new(),
        })
    });
    true
}

/// How wide the effect's panel is in the app, in points.
#[unsafe(no_mangle)]
pub extern "C" fn panel_width(n: u32) -> f32 {
    crate::effect(n).map_or(236.0, |b| fxview::panel_width(b.name))
}

/// How tall the window is, as the last frame laid it out: as tall as its picture and rows,
/// up to the most a window over the song is, as the app sizes one. The page sizes its
/// canvas to it.
#[unsafe(no_mangle)]
pub extern "C" fn ui_fit_height() -> f32 {
    with(|u| (u.list.top() + u.total + 4.0).min(window::MOST_H).ceil()).unwrap_or(0.0)
}

/// Names the track it is on: `len` bytes of text the page put at `ui_text_ptr(len)`.
#[unsafe(no_mangle)]
pub extern "C" fn ui_owner(len: u32) {
    let owner = TEXT_IN.with_borrow(|b| String::from_utf8_lossy(&b[..(len as usize).min(b.len())]).into_owned());
    with(|u| u.owner = owner);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_text_ptr(len: u32) -> *mut u8 {
    TEXT_IN.with_borrow_mut(|b| {
        b.resize(len as usize, 0);
        b.as_mut_ptr()
    })
}

thread_local! {
    static TEXT_IN: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Sets the switch from the page, without saying it back.
#[unsafe(no_mangle)]
pub extern "C" fn ui_works(on: bool) {
    with(|u| u.works = on);
}

/// 1 where the switch was pressed to working since the last call, 0 to bypassed, -1 where
/// it was not pressed.
#[unsafe(no_mangle)]
pub extern "C" fn ui_bypass_changed() -> i32 {
    with(|u| match std::mem::take(&mut u.works_changed) {
        true => u.works as i32,
        false => -1,
    })
    .unwrap_or(-1)
}

/// Whether the cross was pressed since the last call.
#[unsafe(no_mangle)]
pub extern "C" fn ui_closed() -> bool {
    with(|u| std::mem::take(&mut u.closed)).unwrap_or(false)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_resize(width: f32, height: f32, scale: f32) {
    with(|u| {
        u.size = [width, height];
        u.scale = scale;
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_pointer_move(x: f32, y: f32) {
    with(|u| {
        u.pointer = Some(pos2(x, y));
        u.events.push(Event::PointerMoved(pos2(x, y)));
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_pointer_gone() {
    with(|u| {
        u.pointer = None;
        u.events.push(Event::PointerGone);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_pointer_button(x: f32, y: f32, pressed: bool, shift: bool) {
    with(|u| {
        u.modifiers = Modifiers { shift, ..Modifiers::NONE };
        u.events.push(Event::PointerButton { pos: pos2(x, y), button: PointerButton::Primary, pressed, modifiers: u.modifiers });
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_keys(shift: bool) {
    with(|u| u.modifiers.shift = shift);
}

/// The wheel, in points: the rows scroll.
#[unsafe(no_mangle)]
pub extern "C" fn ui_wheel(dy: f32) {
    with(|u| u.scroll = (u.scroll + dy).clamp(0.0, (u.total - u.list.height()).max(0.0)));
}

/// Sets a value from the page (a preset), as a drag would.
#[unsafe(no_mangle)]
pub extern "C" fn ui_set(id: u32, value: f64) {
    with(|u| {
        u.values.insert(id, value);
    });
}

/// Hands what the worklet measured to the panel: `values` numbers, then `ring` samples, at
/// `ui_readout_ptr(values + ring)`.
#[unsafe(no_mangle)]
pub extern "C" fn ui_readout_ptr(len: u32) -> *mut f32 {
    INBOX.with_borrow_mut(|b| {
        b.resize(len as usize, 0.0);
        b.as_mut_ptr()
    })
}

thread_local! {
    static INBOX: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_readout_give(values: u32, ring: u32) {
    with(|u| {
        let Some(r) = &u.readout else { return };
        INBOX.with_borrow(|b| {
            for (at, v) in b.iter().take((values as usize).min(r.len())).enumerate() {
                r.set(at, *v);
            }
            let ring = &b[values as usize..(values + ring) as usize];
            if r.ring_len() > 0 {
                r.push(ring.iter().copied());
            }
        });
    });
}

/// The values moved since the last call, as id and value in pairs at `ui_changes_ptr`; how
/// many pairs.
#[unsafe(no_mangle)]
pub extern "C" fn ui_changes() -> u32 {
    with(|u| {
        let n = u.changes.len() / 2;
        CHANGES.with_borrow_mut(|c| {
            c.clear();
            c.append(&mut u.changes);
        });
        n as u32
    })
    .unwrap_or(0)
}

thread_local! {
    static CHANGES: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_changes_ptr() -> *const f64 {
    CHANGES.with_borrow(|c| c.as_ptr())
}

impl Ui {
    fn set(&mut self, name: &str, value: f64) {
        let Some(desc) = self.builtin.param(name) else { return };
        let value = value.clamp(desc.min, desc.max);
        if self.values.insert(desc.id, value) != Some(value) {
            self.changes.extend([desc.id as f64, value]);
        }
    }

    fn bar(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(self.size[0], window::BAR_H))
    }

    fn row_at(&self, p: Pos2) -> Option<(&'static str, Rect)> {
        self.list.contains(p).then(|| self.rows.iter().find(|(_, r)| r.contains(p)).copied()).flatten()
    }

    fn value(&self, id: u32) -> f64 {
        let default = || self.builtin.params.iter().find(|d| d.id == id).map_or(0.0, |d| d.default);
        self.values.get(&id).copied().unwrap_or_else(default)
    }

    fn named(&self, name: &str) -> f64 {
        self.builtin.param(name).map_or(0.0, |d| self.value(d.id))
    }

    fn bands(&self) -> [eq::BandSettings; eq::BANDS] {
        eq::settings(|id| self.value(id))
    }

    /// Where the open list is, and what it holds to `f`.
    fn listed<T>(&self, open: &Open, f: impl FnOnce(&pick::Items, &pick::List) -> T) -> T {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(self.size[0], self.size[1]));
        let works = open.band.is_none_or(|b| self.bands()[b].on);
        open.with(works, |items| f(items, &pick::list(items, open.anchor, screen)))
    }

    /// Opens the list of `name` under `anchor`.
    fn open(&mut self, name: &'static str, band: Option<usize>, anchor: Rect, since: f64) {
        let Some(desc) = self.builtin.param(name) else { return };
        let Unit::Choice(names) = desc.unit else { return };
        let was = self.value(desc.id).round().max(0.0) as usize;
        self.open = Some(Open { name, names, band, anchor, was, since, held: true, slid: false });
    }

    /// Keeps line `n` of the list, or what an EQ's does besides, and closes it.
    fn take(&mut self, open: Open, n: usize) {
        self.open = None;
        if n < open.names.len() {
            return self.set(open.name, n as f64);
        }
        self.set(open.name, open.was as f64);
        let Some(band) = open.band else { return };
        if n == open.names.len() {
            let works = self.bands()[band].on;
            return self.set(eqface::param(band, eq::ON), if works { 0.0 } else { 1.0 });
        }
        for (name, value) in eqface::flat(band, open.was) {
            self.set(name, value);
        }
    }

    /// The open list's part of the frame's input. Whether the press, if any, was its.
    fn answer_list(&mut self, input: &egui::InputState) -> bool {
        let (p, Some(mut open)) = (&input.pointer, self.open) else { return false };
        let at = p.interact_pos();
        let on = at.and_then(|at| self.listed(&open, |_, list| list.at(at)));
        if open.held {
            open.slid |= on.is_some();
            open.held = p.primary_down();
            let taken = !open.held && open.slid && input.time - open.since >= SLIDE_SECS;
            self.open = Some(open);
            match (taken, on) {
                (true, Some(n)) => self.take(open, n),
                (true, None) => self.close(open),
                (false, _) => self.hear(open, on.filter(|_| open.slid)),
            }
            return true;
        }
        if p.primary_pressed() {
            match on {
                Some(n) => self.take(open, n),
                None => {
                    let inside = at.is_some_and(|at| self.listed(&open, |_, list| list.rect.contains(at)));
                    if !inside {
                        self.close(open);
                        // Pressed again where it was opened, it stays closed.
                        let row = |at| match (self.row_at(at), Pair::of(self.builtin.params, open.name)) {
                            (Some((name, row)), Some(pair)) => {
                                name == pair.lead() && span::time_parts(row, pair.title()).rest.contains(at)
                            }
                            (Some((name, _)), None) => open.band.is_none() && name == open.name,
                            _ => false,
                        };
                        return at.is_some_and(|at| open.anchor.contains(at) || row(at));
                    }
                }
            }
            return true;
        }
        self.hear(open, on.filter(|_| self.pointer.is_some()));
        true
    }

    /// Plays line `on` of the list while the pointer is on it, else what was there.
    fn hear(&mut self, open: Open, on: Option<usize>) {
        self.set(open.name, on.filter(|n| *n < open.names.len()).unwrap_or(open.was) as f64);
    }

    fn close(&mut self, open: Open) {
        self.hear(open, None);
        self.open = None;
    }

    /// A press on an EQ's curve or what is under it. Whether it was on a part of it.
    fn press_eq(&mut self, at: Pos2, input: &egui::InputState) -> bool {
        let (Some(face), Some(view)) = (self.face.clone(), self.view) else { return false };
        let (bands, plot) = (self.bands(), fxview::eq_plot(view));
        let kind = eqface::param(face.held, eq::TYPE);
        if face.tag.contains(at) {
            self.open(kind, Some(face.held), face.tag, input.time);
        } else if let Some(band) = fxview::eq_band_at(&plot, &bands, at) {
            self.band = band;
            if input.pointer.button_double_clicked(PointerButton::Primary) {
                let of = band * eq::PER_BAND as usize;
                eq::PARAMS[of..of + eq::PER_BAND as usize].iter().for_each(|d| self.set(d.name, d.default));
            } else {
                self.band_held = Some((at, bands[band]));
            }
        } else if !self.list.contains(at) {
            return view.contains(at);
        } else if let Some(band) = face.bands.iter().position(|r| r.contains(at)) {
            self.band = band;
        } else if face.works.contains(at) {
            self.set(eqface::param(face.held, eq::ON), if bands[face.held].on { 0.0 } else { 1.0 });
        } else if face.kind.contains(at) {
            self.open(kind, Some(face.held), face.kind, input.time);
        } else {
            return false;
        }
        true
    }

    /// A press at `at` in the row of a time or of a bar with two ends.
    fn press_pair(&mut self, pair: Pair, row: Rect, at: Pos2, input: &egui::InputState) {
        let (first, second) = pair.members();
        let values = (self.value(first.id), second.map_or(0.0, |d| self.value(d.id)));
        match pair {
            Pair::Time { note, own } => {
                let parts = span::time_parts(row, pair.title());
                let synced = values.0 >= 0.5;
                if parts.own.contains(at) && synced {
                    self.set(own.name, pair::own_of_note(&own, values.0, pair::PICTURE_BPM));
                    self.set(note.name, 0.0);
                } else if parts.note.contains(at) && !synced {
                    self.set(note.name, pair::note_of_own(&own, values.1, pair::PICTURE_BPM));
                } else if parts.rest.contains(at) && synced {
                    let Unit::Choice(names) = note.unit else { return };
                    let chosen = names.get(values.0.round() as usize).copied().unwrap_or("?");
                    self.open(note.name, None, pick::drop_rect(row, chosen), input.time);
                } else if !synced && !parts.own.contains(at) {
                    if input.pointer.button_double_clicked(PointerButton::Primary) {
                        self.set(own.name, own.default);
                    } else {
                        self.held = Some((own.name, at.x, own.position(values.1)));
                    }
                }
            }
            Pair::Cuts { low, high } => {
                if input.pointer.button_double_clicked(PointerButton::Primary) {
                    self.set(low.name, low.default);
                    high.iter().for_each(|d| self.set(d.name, d.default));
                    return;
                }
                let now = pair::ends(high.as_ref(), values);
                let end = pair::end_at(row, &low, high.as_ref(), now, at.x);
                self.end_held = Some((pair, end, at.x, now));
            }
        }
    }

    /// The pointer's gestures on the rows, from the frame's input.
    fn answer(&mut self, input: &egui::InputState) {
        if self.answer_list(input) {
            return;
        }
        let p = &input.pointer;
        if p.primary_pressed()
            && let Some(at) = p.interact_pos()
            && self.press_eq(at, input)
        {
            return;
        }
        if p.primary_pressed()
            && let (Some(at), Some(view)) = (p.interact_pos(), self.view)
            && let Some(id) = grips::grip_at(self.builtin.name, view, &|id| self.value(id), at)
            && let Some(desc) = self.builtin.params.iter().find(|d| d.id == id)
        {
            if p.button_double_clicked(PointerButton::Primary) {
                self.set(desc.name, desc.default);
            } else {
                self.grip = Some((*desc, at, self.value(id)));
            }
        }
        if let (Some((desc, from, was)), Some(at), Some(view)) = (self.grip, p.interact_pos(), self.view) {
            let fine = if input.modifiers.shift { FINER as f32 } else { 1.0 };
            let to = grips::dragged(self.builtin.name, view, &desc, was, (at - from) * fine, &|id| self.value(id));
            self.set(desc.name, if at == from { was } else { to });
        }
        if let (Some((from, band)), Some(at), Some(view)) = (self.band_held, p.interact_pos(), self.view)
            && at != from
        {
            let plot = fxview::eq_plot(view);
            let fine = if input.modifiers.shift { FINER as f32 } else { 1.0 };
            let to = pos2(plot.x(band.freq), plot.y(eqface::handle_db(&band))) + (at - from) * fine;
            for (field, value) in eqface::dragged(&plot, &band, to) {
                self.set(eqface::param(self.band, field), value);
            }
        }
        if p.primary_pressed()
            && let Some(at) = p.interact_pos()
        {
            let (bypass, close) = window::bar_buttons(self.bar(), false);
            if bypass.contains(at) {
                self.works = !self.works;
                self.works_changed = true;
            } else if close.contains(at) {
                self.closed = true;
            } else if let Some((name, _)) = self.big.filter(|(_, r)| r.contains(at)) {
                self.set(name, if self.named(name) >= 0.5 { 0.0 } else { 1.0 });
            }
        }
        if p.primary_pressed()
            && let Some(at) = p.interact_pos()
            && let Some((name, row)) = self.row_at(at)
            && let Some(desc) = self.builtin.param(name)
        {
            let value = self.values.get(&desc.id).copied().unwrap_or(desc.default);
            let switches = rows::switches(self.builtin.name, desc);
            let on = switches.and_then(|s| s.rects(row).iter().position(|r| r.contains(at)));
            if let Some(n) = on {
                let set = rows::pressed(self.builtin.name, name, n, &|name| self.named(name));
                set.iter().for_each(|(name, value)| self.set(name, *value));
            } else if switches.is_some_and(|s| !s.beside) {
            } else if let Some(pair) = Pair::of(self.builtin.params, name) {
                self.press_pair(pair, row, at, input);
            } else if let Unit::Choice(names) = desc.unit {
                match pick::sides(row, desc.title, 0.0, names) {
                    Some(buttons) => {
                        if let Some(n) = buttons.iter().position(|r| r.contains(at)) {
                            self.set(name, n as f64);
                        }
                    }
                    None => {
                        let chosen = names.get(value.round() as usize).copied().unwrap_or("?");
                        self.open(name, None, pick::drop_rect(row, chosen), input.time);
                    }
                }
            } else if desc.unit.stepped() {
                self.set(name, if value >= 0.5 { 0.0 } else { 1.0 });
            } else if p.button_double_clicked(PointerButton::Primary) {
                self.set(name, desc.default);
            } else {
                self.held = Some((name, at.x, desc.position(value)));
            }
        }
        if let (Some((name, from, pos)), Some(at)) = (self.held, p.interact_pos())
            && p.primary_down()
            && let Some((_, row)) = self.rows.iter().find(|(n, _)| *n == name).copied()
            && let Some(desc) = self.builtin.param(name)
        {
            let fine = if input.modifiers.shift { FINER } else { 1.0 };
            let moved = (pos + fine * ((at.x - from) / row.width().max(1.0)) as f64).clamp(0.0, 1.0);
            self.set(name, desc.value_at(moved));
        }
        if let (Some((Pair::Cuts { low, high }, end, from, was)), Some(at)) = (self.end_held, p.interact_pos())
            && let Some((_, row)) = self.rows.iter().find(|(n, _)| *n == low.name).copied()
        {
            let fine = if input.modifiers.shift { FINER } else { 1.0 };
            let by = fine * ((at.x - from) / row.width().max(1.0)) as f64;
            let now = pair::dragged(&low, high.as_ref(), end, was, by);
            self.set(low.name, now.0);
            high.iter().for_each(|d| self.set(d.name, now.1));
        }
        if p.primary_released() {
            self.end_held = None;
            self.grip = None;
            self.held = None;
            self.band_held = None;
        }
    }
}

/// Draws a frame at `time` seconds: the meshes are then at `ui_meshes_ptr`, the textures to
/// set at `ui_textures_ptr` and those to free at `ui_freed_ptr`. How many meshes.
#[unsafe(no_mangle)]
pub extern "C" fn ui_frame(time: f64) -> u32 {
    with(|u| {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(u.size[0], u.size[1]));
        let mut input = RawInput {
            screen_rect: Some(screen),
            time: Some(time),
            events: std::mem::take(&mut u.events),
            ..RawInput::default()
        };
        if let Some(viewport) = input.viewports.get_mut(&input.viewport_id) {
            viewport.native_pixels_per_point = Some(u.scale);
        }
        let ctx = u.ctx.clone();
        let mut output = ctx.run_ui(input, |ui| {
            ctx.input(|i| u.answer(i));
            let painter = ui.painter().clone();
            let values = u.values.clone();
            let descs = u.builtin.params;
            let value = |id: u32| {
                values.get(&id).copied().unwrap_or_else(|| descs.iter().find(|d| d.id == id).map_or(0.0, |d| d.default))
            };
            let over = u.pointer.and_then(|p| u.row_at(p)).map(|(n, _)| n);
            let name = u.builtin.name;
            if let Some(r) = &u.readout {
                match name {
                    "eq" => _ = u.spectrum.update(r, analyser::average_secs(2.0), time),
                    "analyser" => _ = u.spectrum.update(r, analyser::average_secs(value(analyser::AVERAGING)), time),
                    "tuner" => u.tuner.hear(r, time),
                    _ => {}
                }
            }
            let (spectrum, heard, readout) = (&u.spectrum, u.tuner.heard(time), u.readout.as_deref());
            // Until the worklet first says its rate, the readout holds 0: the browser's usual rate.
            let rate = |at: usize| match readout.map_or(0.0, |r| r.get(at) as f64) {
                0.0 => 48_000.0,
                rate => rate.max(8000.0),
            };
            // The pictures that need what is followed here; the rest the panel draws itself.
            let own = |painter: &egui::Painter, t: &Theme, view: Rect| {
                match name {
                    "eq" => fxview::draw_eq(
                        painter,
                        t,
                        view,
                        &eq::settings(value),
                        rate(eq::RATE),
                        Some(spectrum),
                        Some(u.band),
                        false,
                    ),
                    "analyser" => fxview::draw_analyser(painter, t, view, Some(spectrum), rate(analyser::RATE), &value),
                    "tuner" => fxview::draw_tuner(painter, t, view, value(tuner::REFERENCE), heard),
                    "multi_tap" => fxview::draw_multi_tap(painter, t, view, &value, None),
                    _ => return false,
                }
                true
            };
            // The window's ground, then its panel under the bar, then the bar over the panel's top.
            painter.rect_filled(screen, 4.0, u.theme.panel);
            let bar = u.bar();
            let drawn = panel::Panel {
                name: u.builtin.name,
                descs,
                value: &value,
                readout: u.readout.as_deref(),
                over,
                held: u.held.map(|(n, ..)| n).or(u.grip.map(|(d, ..)| d.name)).or(u.end_held.map(|(pair, ..)| pair.lead())),
                end: u.end_held.map(|(_, end, ..)| end),
                hover: u.pointer.filter(|_| u.open.is_none()),
                open: u.open.map(|o| o.name),
                band: u.band,
                scroll: u.scroll,
                own: Some(&own),
            }
            .draw(&painter, &u.theme, Rect::from_min_max(pos2(0.0, bar.bottom()), screen.max));
            let colour = u.theme.palette(0);
            let title = window::Title {
                title: u.builtin.title,
                owner: &u.owner,
                colour: Some(egui::Color32::from_rgb(colour[0], colour[1], colour[2])),
                version_w: 0.0,
                learns: false,
                lit: false,
                open: false,
            };
            let close = window::bar_buttons(bar, false).1;
            window::draw_bar(&painter, &u.theme, bar, u.works, &title, Some(State::hovered(close, u.pointer)));
            u.rows = drawn.placed.rows;
            u.list = drawn.list;
            u.total = drawn.placed.total;
            u.big = drawn.big;
            (u.face, u.view) = (drawn.eq, drawn.view);
            if let Some(open) = u.open {
                let on = u.pointer.and_then(|p| u.listed(&open, |_, list| list.at(p)));
                let curve: Option<&dyn Fn(usize, f64) -> f32> =
                    if open.band.is_some() { Some(&eqface::curve_level) } else { None };
                u.listed(&open, |items, list| pick::draw(&painter, &u.theme, list, items, open.was, on, curve));
            }
        });
        #[cfg(test)]
        tests::note_missing(&ctx, &output.shapes);
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        u.textures.clear();
        for (id, delta) in output.textures_delta.set.iter().flat_map(|(id, deltas)| deltas.iter().map(move |d| (id, d))) {
            let egui::ImageData::Color(image) = &delta.image;
            let [x, y] = delta.pos.unwrap_or([0, 0]);
            for n in [texture_id(*id), x as u32, y as u32, image.size[0] as u32, image.size[1] as u32, delta.pos.is_none() as u32]
            {
                u.textures.extend_from_slice(&n.to_le_bytes());
            }
            for c in &image.pixels {
                u.textures.extend_from_slice(&c.to_array());
            }
        }
        u.freed = output.textures_delta.free.iter().map(|id| texture_id(*id)).collect();
        // Handed to the page above; egui asks that it be said.
        output.textures_delta.clear();
        u.meshes.clear();
        let mut count = 0;
        for p in primitives {
            let egui::epaint::Primitive::Mesh(mesh) = p.primitive else { continue };
            if mesh.indices.is_empty() {
                continue;
            }
            count += 1;
            let clip = p.clip_rect;
            for f in [clip.min.x, clip.min.y, clip.max.x, clip.max.y] {
                u.meshes.extend_from_slice(&f.to_le_bytes());
            }
            for n in [texture_id(mesh.texture_id), mesh.vertices.len() as u32, mesh.indices.len() as u32] {
                u.meshes.extend_from_slice(&n.to_le_bytes());
            }
            for v in &mesh.vertices {
                for f in [v.pos.x, v.pos.y, v.uv.x, v.uv.y] {
                    u.meshes.extend_from_slice(&f.to_le_bytes());
                }
                u.meshes.extend_from_slice(&v.color.to_array());
            }
            for i in &mesh.indices {
                u.meshes.extend_from_slice(&i.to_le_bytes());
            }
        }
        count
    })
    .unwrap_or(0)
}

/// A texture's number for the page: egui's own (`Managed`) as they are; the page has no
/// others.
fn texture_id(id: egui::TextureId) -> u32 {
    match id {
        egui::TextureId::Managed(n) => n as u32,
        egui::TextureId::User(n) => n as u32 | 0x8000_0000,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_meshes_ptr() -> *const u8 {
    with(|u| u.meshes.as_ptr()).unwrap_or(std::ptr::null())
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_meshes_len() -> u32 {
    with(|u| u.meshes.len() as u32).unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_textures_ptr() -> *const u8 {
    with(|u| u.textures.as_ptr()).unwrap_or(std::ptr::null())
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_textures_len() -> u32 {
    with(|u| u.textures.len() as u32).unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_freed_ptr() -> *const u32 {
    with(|u| u.freed.as_ptr()).unwrap_or(std::ptr::null())
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_freed_len() -> u32 {
    with(|u| u.freed.len() as u32).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_across_a_row_moves_its_value_and_says_so() {
        let plate = crate::effects().position(|b| b.name == "plate").unwrap() as u32;
        assert!(ui_init(plate, 300.0, 600.0, 1.0, false));
        assert!(ui_frame(0.0) > 0, "the panel draws");
        let (decay, row) = with(|u| u.rows.iter().find(|(n, _)| *n == "decay").copied().unwrap()).unwrap();
        assert_eq!(decay, "decay");
        let at = row.center();
        ui_pointer_move(at.x, at.y);
        ui_pointer_button(at.x, at.y, true, false);
        ui_frame(0.1);
        ui_pointer_move(at.x + row.width() * 0.25, at.y);
        ui_frame(0.2);
        ui_pointer_button(at.x + row.width() * 0.25, at.y, false, false);
        ui_frame(0.3);
        let n = ui_changes();
        assert!(n >= 1, "a value moved");
        let last = CHANGES.with_borrow(|c| c[c.len() - 1]);
        let desc = moody_dsp::fx::builtin("plate").unwrap().param("decay").unwrap();
        let moved = desc.position(last) - desc.position(desc.default);
        assert!((moved - 0.25).abs() < 0.02, "a quarter of the row is a quarter of the way: {moved}");
        assert!(ui_textures_len() == 0 || ui_meshes_len() > 0);
    }

    /// A press and a release at `at`, half a second after `time`.
    fn click(at: Pos2, time: &mut f64) {
        *time += 0.5;
        ui_pointer_move(at.x, at.y);
        ui_pointer_button(at.x, at.y, true, false);
        ui_frame(*time);
        ui_pointer_button(at.x, at.y, false, false);
        ui_frame(*time + 0.05);
    }

    fn value(name: &str) -> f64 {
        with(|u| u.value(u.builtin.param(name).unwrap().id)).unwrap()
    }

    fn row(name: &str) -> Rect {
        with(|u| u.rows.iter().find(|(n, _)| *n == name).unwrap().1).unwrap()
    }

    /// Line `n` of the list open.
    fn line(n: usize) -> Pos2 {
        with(|u| u.listed(&u.open.unwrap(), |_, list| list.lines.iter().find(|(k, _)| *k == n).unwrap().1.center())).unwrap()
    }

    #[test]
    fn a_choice_is_picked_from_its_list_and_heard_while_the_pointer_is_on_a_line() {
        let delay = crate::effects().position(|b| b.name == "pitch_delay").unwrap() as u32;
        assert!(ui_init(delay, 300.0, 600.0, 1.0, false));
        ui_frame(0.0);
        let (mut time, was, pitch) = (0.0, value("pitch"), row("pitch").center());
        click(pitch, &mut time);
        let to = line(0);
        ui_pointer_move(to.x, to.y);
        ui_frame(time + 0.1);
        assert_eq!(value("pitch"), 0.0, "heard");
        click(pitch, &mut time);
        assert!(with(|u| u.open.is_none()).unwrap(), "its row again closes it");
        assert_eq!(value("pitch"), was, "and gives back what was there");
        click(pitch, &mut time);
        click(line(2), &mut time);
        assert!(with(|u| u.open.is_none()).unwrap());
        assert_eq!(value("pitch"), 2.0);
    }

    #[test]
    fn a_time_is_a_note_or_its_own_and_both_cuts_move_from_between_them() {
        let n = crate::effects().position(|b| b.name == "delay").unwrap() as u32;
        assert!(ui_init(n, 240.0, 420.0, 1.0, false));
        ui_frame(0.0);
        let mut time = 0.0;
        let parts = span::time_parts(row("time"), "Time");
        click(parts.rest.center(), &mut time);
        // Off is not in the list: it is the button beside the note.
        assert!(with(|u| u.listed(&u.open.unwrap(), |_, list| list.lines.iter().all(|(n, _)| *n > 0))).unwrap());
        click(line(9), &mut time);
        assert_eq!((value("note"), value("time")), (9.0, 375.0));
        click(parts.own.center(), &mut time);
        assert_eq!((value("note"), value("time")), (0.0, 500.0), "it goes on as long as the note was");
        click(parts.note.center(), &mut time);
        assert_eq!(value("note"), 9.0);
        let (cuts, low, high) = (row("low_cut"), value("low_cut"), value("high_cut"));
        let from = pos2(cuts.left() + cuts.width() * 0.4, cuts.center().y);
        let by = cuts.width() * 0.1;
        ui_pointer_move(from.x, from.y);
        ui_pointer_button(from.x, from.y, true, false);
        ui_frame(time + 1.0);
        ui_pointer_move(from.x + by, from.y);
        ui_frame(time + 1.1);
        ui_pointer_button(from.x + by, from.y, false, false);
        ui_frame(time + 1.2);
        assert!((value("high_cut") / value("low_cut") - high / low).abs() < 0.01 * high / low, "as wide as they were");
        assert!(value("low_cut") > low * 1.9);
    }

    #[test]
    fn an_eq_shows_the_band_pressed_and_its_type_is_chosen_by_its_handle() {
        let n = crate::effects().position(|b| b.name == "eq").unwrap() as u32;
        assert!(ui_init(n, 360.0, 420.0, 1.0, false));
        ui_frame(0.0);
        let mut time = 0.0;
        let face = || with(|u| u.face.clone().unwrap()).unwrap();
        click(face().bands[3].center(), &mut time);
        assert_eq!(with(|u| u.rows.iter().map(|(n, _)| *n).collect::<Vec<_>>()).unwrap(), ["freq_4", "gain_4", "q_4"]);
        click(face().tag.center(), &mut time);
        click(line(1), &mut time);
        assert_eq!(value("type_4"), 1.0);
        ui_frame(time + 0.1);
        assert_eq!(with(|u| u.rows.len()).unwrap(), 2, "a cut has no gain");
        click(face().works.center(), &mut time);
        assert_eq!((value("on_4"), value("on_1")), (0.0, 1.0));
    }

    #[test]
    fn what_the_worklet_measured_draws_every_picture() {
        for (n, b) in crate::effects().enumerate() {
            assert!(ui_init(n as u32, 400.0, 600.0, 2.0, false));
            ui_frame(0.0);
            // The worklet's half, playing a tone, hands over what it measured as the page does.
            assert!(crate::audio::audio_init(n as u32, 48_000.0));
            let mut phase = 0.0f32;
            for k in 0..40 {
                for _ in 0..3 {
                    let (l, r) = (crate::audio::left(), crate::audio::right());
                    for i in 0..128 {
                        phase += 2.0 * std::f32::consts::PI * 220.0 / 48_000.0;
                        // SAFETY: the worklet's buffers are 128 frames long.
                        unsafe {
                            *l.add(i) = 0.5 * phase.sin();
                            *r.add(i) = 0.5 * phase.sin()
                        };
                    }
                    crate::audio::process(128, 1);
                }
                let values = crate::audio::readout_take();
                let ring = crate::audio::readout_ring();
                let (from, len) = (crate::audio::readout_ptr(), (values + ring) as usize);
                // SAFETY: readout_take left `values + ring` numbers there.
                let got = unsafe { std::slice::from_raw_parts(from, len) }.to_vec();
                let to = ui_readout_ptr(len as u32);
                // SAFETY: ui_readout_ptr made room for `len`.
                unsafe { std::ptr::copy_nonoverlapping(got.as_ptr(), to, len) };
                ui_readout_give(values, ring);
                ui_frame(0.01 * (k + 1) as f64);
            }
            assert!(ui_meshes_len() > 0, "{} draws", b.name);
        }
    }

    thread_local! {
        /// Text drawn with a letter its font lacks, which the page would show as a box.
        static MISSING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn note_missing(ctx: &Context, shapes: &[egui::epaint::ClippedShape]) {
        fn walk(ctx: &Context, shape: &egui::Shape) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(ctx, s)),
                egui::Shape::Text(text) => {
                    let job = &text.galley.job;
                    // The panel's texts are each in one font.
                    if let Some(section) = job.sections.first()
                        && !ctx.fonts_mut(|f| f.has_glyphs(&section.format.font_id, &job.text))
                    {
                        MISSING.with_borrow_mut(|m| m.push(job.text.clone()));
                    }
                }
                _ => {}
            }
        }
        shapes.iter().for_each(|s| walk(ctx, &s.shape));
    }

    #[test]
    fn every_text_a_panel_draws_has_its_letters() {
        for (n, b) in crate::effects().enumerate() {
            assert!(ui_init(n as u32, 400.0, 900.0, 1.0, false));
            ui_frame(0.0);
            // Every row's value at both ends and between, and every choice.
            for desc in b.params {
                let steps = if desc.unit.stepped() { (desc.max - desc.min) as usize } else { 4 };
                for k in 0..=steps {
                    ui_set(desc.id, desc.value_at(k as f64 / steps.max(1) as f64));
                    ui_frame(0.1);
                }
            }
        }
        let missing = MISSING.with_borrow(|m| m.clone());
        assert!(missing.is_empty(), "no letters for {missing:?}");
    }
}
