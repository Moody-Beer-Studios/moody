//! The window *Apply groove* (the design page's `#groove`): puts the groove last copied on the
//! items or notes selected when it was opened, by its two strengths. What it does is on the part
//! while it is open, to see and to hear, as a trial (`Session::stand`): *Apply* keeps it as one
//! undo step, *Cancel* takes it back, and whatever else is done meanwhile is done to the part as
//! it was. A window of its own, as the tasks have; where the system gives none it is drawn inside
//! the main one.

use crate::app::App;
use crate::finer::{FINE, Finer};
use crate::gestures::overlays as places;
use crate::gestures::{Kind, SHIFT};
use crate::kit::{self, State, param};
use crate::panel::DoubleClick;
use crate::pointer::{Part, Pointer};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use moody_core::Selection;
use moody_core::groove::{Asked, Copied, Groove};
use moody_model::{Item, ItemId, Note};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(crate) const OPEN: &str = "groove.open";
const APPLY: &str = "groove.apply";
pub(crate) const TITLE: &str = "Apply groove";

const WIDTH: f32 = 360.0;
/// The title line where it is drawn inside the main window.
const TITLE_H: f32 = 24.0;
const PAD: f32 = 12.0;
const GAP: f32 = 7.0;
const FROM_H: f32 = 18.0;
const PICTURE_H: f32 = 118.0;
const ROW_H: f32 = 22.0;
const PUSH_H: f32 = 24.0;
/// Where a row's choices start, past its label.
const CHOICES_X: f32 = 78.0;
const CHOICE_GAP: f32 = 3.0;
const FONT: f32 = 11.0;
/// In the picture: the size of its words, the room at its sides, and the height of the hardest hit.
const SMALL: f32 = 9.0;
const SIDE: f32 = 6.0;
const HIT_H: f32 = 34.0;
/// Where the hits of the groove and of the part stand, from the picture's top.
const FEET: [f32; 2] = [57.0, 114.0];

/// What can be pressed in the window besides its two strengths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrooveButton {
    /// The accents on recordings too.
    Audio,
    /// After how many bars the groove repeats.
    Bars(usize),
    /// Its grid, as a note value.
    Grid(u8),
    Was,
    Cancel,
    Apply,
}

impl GrooveButton {
    fn label(self) -> String {
        match self {
            GrooveButton::Audio => "Accents on the recording too".into(),
            GrooveButton::Bars(1) => "Every bar".into(),
            GrooveButton::Bars(n) => format!("Every {n} bars"),
            GrooveButton::Grid(n) => format!("1/{n}"),
            GrooveButton::Was => "Hear it as it was".into(),
            GrooveButton::Cancel => "Cancel".into(),
            GrooveButton::Apply => "Apply".into(),
        }
    }

    fn width(self) -> f32 {
        match self {
            GrooveButton::Audio => WIDTH - 2.0 * PAD - CHOICES_X,
            GrooveButton::Bars(1) => 62.0,
            GrooveButton::Bars(_) => 80.0,
            GrooveButton::Grid(_) => 44.0,
            GrooveButton::Was => 112.0,
            GrooveButton::Cancel => 64.0,
            GrooveButton::Apply => 64.0,
        }
    }

    fn tip(self) -> &'static str {
        match self {
            GrooveButton::Audio => "Each hit louder or softer through the item's gain line, which you can still draw in",
            GrooveButton::Bars(_) => "After how many bars the groove starts again: a shorter one is the average of the rounds",
            GrooveButton::Grid(_) => "The lines the hits are read against",
            GrooveButton::Was => "Switches between before and after, also while it plays",
            GrooveButton::Cancel | GrooveButton::Apply => "",
        }
    }
}

/// A strength being dragged: whether it is the timing, where it was pressed and what it was.
struct Held {
    timing: bool,
    at: Pos2,
    orig: f64,
    finer: Finer,
}

/// The window while it is open.
pub(crate) struct Sheet {
    /// What the groove goes on, as it was selected when the window was opened.
    on: Selection,
    /// The notes of the clips whose notes are chosen: those are named by their places in it.
    clips: BTreeMap<ItemId, Vec<Note>>,
    copied: Arc<Copied>,
    /// The bars and the grid found in what was copied.
    found: (usize, f64),
    /// Percent.
    timing: f64,
    accents: f64,
    audio: bool,
    bars: usize,
    step: f64,
    /// The part is heard as it was.
    was: bool,
    /// Something was changed that the trial does not have yet.
    stale: bool,
    /// The document and the analyses there were when it was last tried, and why it was refused.
    tried: Option<(u64, usize)>,
    refused: Option<String>,
    /// What the part plays now, at a revision of the document.
    part: Option<(u64, Option<Copied>)>,
    held: Option<Held>,
    click: DoubleClick<bool>,
    /// Where it was drawn, without its title line.
    rect: Option<Rect>,
    hover: Option<Pos2>,
}

/// The bars and the grid a performance is read by when none are asked.
fn found(copied: &Copied) -> (usize, f64) {
    copied.groove(Asked::default()).map_or((1, 0.25), |g| (g.bars.len(), g.step))
}

impl Sheet {
    fn args(&self) -> Value {
        let (bars, grid) = (self.bars, 4.0 / self.step);
        json!({ "timing": self.timing, "accents": self.accents, "audio": self.audio, "bars": bars, "grid": grid })
    }

    fn strength(&mut self, timing: bool) -> &mut f64 {
        if timing { &mut self.timing } else { &mut self.accents }
    }

    fn set(&mut self, timing: bool, to: f64) {
        let to = to.clamp(0.0, 100.0).round();
        let was = std::mem::replace(self.strength(timing), to) != to;
        // Whoever turns it wants to hear what it does.
        self.stale |= was || self.was;
        self.was = false;
    }
}

/// Where the window's parts are.
#[derive(Clone, Debug)]
pub struct GrooveLayout {
    pub rect: Rect,
    from: Rect,
    pub picture: Rect,
    pub timing: Rect,
    pub accents: Rect,
    /// The rows of choices, each with its label.
    rows: Vec<(&'static str, Rect)>,
    pub buttons: Vec<(GrooveButton, Rect)>,
}

/// The rows of choices: with `audio` when the part has a recording in it, and the lengths that
/// go into the `most` bars that were copied.
fn choices(audio: bool, most: usize) -> Vec<(&'static str, Vec<GrooveButton>)> {
    let lengths = (1..=most).filter(|n| most.is_multiple_of(*n)).map(GrooveButton::Bars).collect();
    let mut rows = vec![("Repeats", lengths), ("Grid", vec![GrooveButton::Grid(8), GrooveButton::Grid(16)])];
    if audio {
        rows.insert(0, ("", vec![GrooveButton::Audio]));
    }
    rows
}

fn size(audio: bool) -> Vec2 {
    let rows = choices(audio, 1).len() as f32;
    let h = FROM_H + PICTURE_H + 2.0 * param::HEIGHT + rows * ROW_H + PUSH_H + (4.0 + rows) * GAP;
    vec2(WIDTH, h + 2.0 * PAD)
}

fn layout(rect: Rect, audio: bool, most: usize) -> GrooveLayout {
    let inner = rect.shrink(PAD);
    let mut y = inner.top();
    let mut line = |h: f32| {
        let r = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), h));
        y += h + GAP;
        r
    };
    let (from, picture, timing, accents) = (line(FROM_H), line(PICTURE_H), line(param::HEIGHT), line(param::HEIGHT));
    let (mut rows, mut buttons) = (Vec::new(), Vec::new());
    for (label, options) in choices(audio, most) {
        let row = line(ROW_H);
        rows.push((label, row));
        let mut x = row.left() + CHOICES_X;
        for option in options {
            buttons.push((option, Rect::from_min_size(pos2(x, row.top()), vec2(option.width(), ROW_H))));
            x += option.width() + CHOICE_GAP;
        }
    }
    let foot = line(PUSH_H);
    let was = Rect::from_min_size(foot.min, vec2(GrooveButton::Was.width(), foot.height()));
    buttons.push((GrooveButton::Was, was));
    let mut right = foot.right();
    for push in [GrooveButton::Apply, GrooveButton::Cancel] {
        buttons.push((push, Rect::from_min_max(pos2(right - push.width(), foot.top()), pos2(right, foot.bottom()))));
        right -= push.width() + GAP;
    }
    GrooveLayout { rect, from, picture, timing, accents, rows, buttons }
}

impl App {
    /// `groove.open`: the window, on the notes selected, else on the items.
    pub(crate) fn open_groove(&mut self) {
        self.close_groove();
        if self.recording() {
            return self.message = "a groove is put on once the recording is done".into();
        }
        let Some(copied) = self.session.groove_clip().cloned() else {
            return self.message = "copy the groove of a played part first: Copy groove, in its right-click menu".into();
        };
        let selection = &self.session.view().selection;
        let on = Selection { items: selection.items.clone(), notes: selection.notes.clone(), ..Default::default() };
        if on.items.is_empty() && on.notes.is_empty() {
            return self.message = "select the part to put the groove on".into();
        }
        let clip = |id: ItemId| Some((id, self.session.project().item(id)?.item.midi()?.clip.notes.clone()));
        let clips = on.notes.iter().filter_map(|(id, _)| clip(*id)).collect();
        let found = found(&copied);
        self.groove = Some(Sheet {
            on,
            clips,
            copied,
            found,
            timing: 100.0,
            accents: 100.0,
            audio: false,
            bars: found.0,
            step: found.1,
            was: false,
            stale: true,
            tried: None,
            refused: None,
            part: None,
            held: None,
            click: DoubleClick::default(),
            rect: None,
            hover: None,
        });
        self.out.raise_groove = true;
        self.tick_groove();
    }

    /// Closes the window with the part as it was.
    pub(crate) fn close_groove(&mut self) {
        if self.groove.take().is_some() {
            self.session.take_down();
        }
    }

    /// Escape: a strength being dragged goes back, else the window closes.
    pub(crate) fn groove_escape(&mut self) -> bool {
        let holding = self.hand.holding();
        let Some(sheet) = &mut self.groove else { return false };
        if let Some(held) = sheet.held.take() {
            sheet.set(held.timing, held.orig);
            sheet.click.forget();
            return true;
        }
        if !holding {
            self.close_groove();
        }
        !holding
    }

    /// Each frame while the window is open: puts the groove on the part where it is not, because
    /// something in the window changed or something else was done meanwhile. Not in the middle of a
    /// drag elsewhere, nor while recording.
    pub(crate) fn tick_groove(&mut self) {
        if self.session.previewing() || self.recording() {
            return;
        }
        let Some(mut sheet) = self.groove.take() else { return };
        if let Some(copied) = self.session.groove_clip().filter(|c| !Arc::ptr_eq(c, &sheet.copied)) {
            sheet.copied = copied.clone();
            sheet.found = found(copied);
            (sheet.bars, sheet.step, sheet.stale) = (sheet.found.0, sheet.found.1, true);
        }
        let now = (self.session.revision(), self.session.analyses().len());
        if sheet.stale || !self.session.standing() && !sheet.was && sheet.tried != Some(now) {
            self.session.take_down();
            let project = self.session.project();
            sheet.on.items.retain(|id| project.item(*id).is_some());
            let clip = |id: &ItemId| project.item(*id).and_then(|p| Some(&p.item.midi()?.clip.notes));
            if sheet.clips.iter().any(|(id, notes)| clip(id) != Some(notes)) {
                // Its places would be other notes'.
                self.message = "the notes changed: choose Apply groove… again".into();
                return;
            }
            if sheet.on.items.is_empty() && sheet.on.notes.is_empty() {
                return;
            }
            sheet.refused = None;
            if !sheet.was
                && let Err(e) = self.session.stand(APPLY, sheet.args(), &sheet.on)
            {
                sheet.refused = Some(e.to_string());
            }
            sheet.stale = false;
            sheet.tried = Some((self.session.revision(), now.1));
        }
        let revision = self.session.revision();
        if sheet.part.as_ref().is_none_or(|(at, _)| *at != revision) {
            sheet.part = Some((revision, self.session.plays(&sheet.on).ok()));
        }
        self.groove = Some(sheet);
    }

    /// Whether the part has a recording in it, whose accents are asked for apart.
    fn groove_on_audio(&self, sheet: &Sheet) -> bool {
        let project = self.session.project();
        sheet.on.notes.is_empty() && sheet.on.items.iter().any(|id| project.item(*id).is_some_and(|p| p.item.source().is_some()))
    }

    /// Whether the window is open.
    pub fn groove_shown(&self) -> bool {
        self.groove.is_some()
    }

    /// Where the window's parts are, once it was drawn.
    pub fn groove_layout(&self) -> Option<GrooveLayout> {
        let sheet = self.groove.as_ref()?;
        Some(layout(sheet.rect?, self.groove_on_audio(sheet), sheet.found.0))
    }

    pub(crate) fn groove_size(&self) -> Option<Vec2> {
        self.groove.as_ref().map(|sheet| size(self.groove_on_audio(sheet)))
    }

    /// Where it stands inside the main window, title line and all, when it is drawn there: at the
    /// right, so that the part is seen beside it.
    fn groove_inside(&self) -> Option<Rect> {
        let size = self.groove_size().filter(|_| !self.out.windows)? + vec2(0.0, TITLE_H);
        let lanes = self.layout().lanes;
        let left = (lanes.right() - size.x - 24.0).max(8.0);
        Some(Rect::from_min_size(pos2(left, lanes.top() + 24.0), size))
    }

    /// Takes the pointer in the window drawn inside the main one, before the parts under it.
    pub(crate) fn groove_pointer(&mut self) {
        let Some(frame) = self.groove_inside() else { return };
        let pointer = self.pointer_in(Part::Groove, frame);
        let rect = Rect::from_min_max(pos2(frame.left(), frame.top() + TITLE_H), frame.max);
        let cross = self.title_cross(frame.with_max_y(rect.top()));
        if pointer.press().is_some_and(|p| cross.contains(p)) {
            self.did(places::GROOVE_PUSH, Kind::Click);
            return self.close_groove();
        }
        self.groove_press(&pointer, rect);
    }

    /// The window's own frame: it fills it.
    pub(crate) fn groove_window(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let pointer = self.pointer_in(Part::Groove, rect);
        self.groove_press(&pointer, rect);
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, self.theme.panel);
        self.draw_groove(&painter, rect);
        self.show_tip(ui);
    }

    /// Draws it inside the main window, when it is drawn there.
    pub(crate) fn groove_ui(&mut self, ctx: &egui::Context) {
        let Some(frame) = self.groove_inside() else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("apply groove")));
        kit::menu::frame(&painter, &self.theme, frame);
        let title = pos2(frame.center().x, frame.top() + TITLE_H / 2.0);
        painter.text(title, Align2::CENTER_CENTER, TITLE, FontId::proportional(12.0), self.theme.text);
        let hover = self.groove.as_ref().and_then(|s| s.hover);
        let cross = self.title_cross(frame.with_max_y(frame.top() + TITLE_H));
        kit::button::close(&painter, &self.theme, cross, State::hovered(cross, hover));
        self.draw_groove(&painter, Rect::from_min_max(pos2(frame.left(), frame.top() + TITLE_H), frame.max));
    }

    fn groove_press(&mut self, pointer: &Pointer, rect: Rect) {
        let Some(sheet) = &mut self.groove else { return };
        (sheet.rect, sheet.hover) = (Some(rect), pointer.over);
        let Some(layout) = self.groove_layout() else { return };
        if self.groove.as_ref().is_some_and(|s| s.held.is_some()) {
            return self.hold_groove(pointer, layout.timing.width());
        }
        for (button, r) in layout.buttons.iter().filter(|(b, _)| !b.tip().is_empty()) {
            self.tip(pointer, *r, button.tip(), "");
        }
        self.tip(pointer, layout.timing, "How far each hit goes to where the groove played it", "");
        self.tip(pointer, layout.accents, "How much louder and softer hits follow the groove", "");
        let Some(p) = pointer.press() else { return };
        if let Some((button, _)) = layout.buttons.iter().find(|(_, r)| r.contains(p)).copied() {
            let push = matches!(button, GrooveButton::Cancel | GrooveButton::Apply);
            self.did(if push { places::GROOVE_PUSH } else { places::GROOVE_CHOICE }, Kind::Click);
            return self.groove_does(button);
        }
        let Some(timing) = [(true, layout.timing), (false, layout.accents)].iter().find(|(_, r)| r.contains(p)).map(|s| s.0)
        else {
            return self.press_on(places::GROOVE_REST);
        };
        self.press_on(places::GROOVE_STRENGTH);
        let second = self.groove.as_mut().is_some_and(|sheet| sheet.click.second(timing, pointer.now));
        if second {
            self.does(Kind::Double);
        }
        let Some(sheet) = &mut self.groove else { return };
        if second {
            return sheet.set(timing, 100.0);
        }
        let orig = *sheet.strength(timing);
        sheet.held = Some(Held { timing, at: p, orig, finer: Finer::new(p, pointer.mods.shift) });
    }

    /// Follows a held strength over a row `width` wide.
    fn hold_groove(&mut self, pointer: &Pointer, width: f32) {
        let Some(sheet) = &mut self.groove else { return };
        let Some(held) = &mut sheet.held else { return };
        let p = pointer.hover.unwrap_or(held.at);
        let d = held.finer.moved(p, pointer.mods.shift, FINE).x;
        let (timing, to) = (held.timing, held.orig + (d / width) as f64 * 100.0);
        let moved = (p - held.at).length() > 2.0 || *sheet.strength(timing) != to.clamp(0.0, 100.0).round();
        if !(pointer.down || pointer.released) || pointer.released {
            sheet.held = None;
        }
        if (pointer.down || pointer.released) && moved {
            sheet.click.forget();
            sheet.set(timing, to);
            self.does_live(Kind::Drag, SHIFT);
        }
    }

    pub(crate) fn groove_does(&mut self, button: GrooveButton) {
        let Some(sheet) = &mut self.groove else { return };
        match button {
            GrooveButton::Audio => sheet.audio = !sheet.audio,
            GrooveButton::Bars(n) => sheet.bars = n,
            GrooveButton::Grid(n) => sheet.step = 4.0 / n as f64,
            GrooveButton::Was => sheet.was = !sheet.was,
            GrooveButton::Cancel => return self.close_groove(),
            GrooveButton::Apply => return self.apply_groove(),
        }
        // A choice is heard; only the switch goes back to how it was.
        sheet.was &= button == GrooveButton::Was;
        sheet.stale = true;
    }

    /// Keeps the groove on the part and closes the window; where it does nothing, says why.
    fn apply_groove(&mut self) {
        let Some(sheet) = &mut self.groove else { return };
        if sheet.was {
            (sheet.was, sheet.stale) = (false, true);
        }
        self.tick_groove();
        let Some(sheet) = &self.groove else { return };
        if !self.session.standing() {
            self.message = sheet.refused.clone().unwrap_or_else(|| "a groove is put on once the recording is done".into());
            return;
        }
        let (from, to) = (sheet.copied.name.clone(), self.groove_part(sheet));
        self.session.keep_standing();
        self.groove = None;
        self.message = format!("The groove of {from} is on {to}");
    }

    /// The part in words.
    fn groove_part(&self, sheet: &Sheet) -> String {
        let project = self.session.project();
        let mut ids: Vec<ItemId> = sheet.on.notes.iter().map(|(id, _)| *id).collect();
        ids.dedup();
        let notes = !ids.is_empty();
        if !notes {
            ids = sheet.on.items.iter().copied().collect();
        }
        let items: Vec<&Item> = ids.iter().filter_map(|id| Some(project.item(*id)?.item)).collect();
        match items.as_slice() {
            [one] if notes => format!("notes of {}", self.item_name(one)),
            [one] => self.item_name(one),
            many => format!("{} items", many.len()),
        }
    }

    fn draw_groove(&self, painter: &Painter, rect: Rect) {
        let Some(sheet) = &self.groove else { return };
        let t = &self.theme;
        let layout = layout(rect, self.groove_on_audio(sheet), sheet.found.0);
        let font = FontId::proportional(FONT);
        // The names share the room the two words leave.
        let mid = layout.from.center().y;
        let mut x = painter.text(layout.from.left_center(), Align2::LEFT_CENTER, "From ", font.clone(), t.dim).right();
        let part = self.groove_part(sheet);
        let to = painter.layout_no_wrap(" to ".into(), font.clone(), t.dim);
        let room = layout.from.right() - x - to.size().x;
        let wide = |text: &str| painter.layout_no_wrap(text.into(), font.clone(), t.text).size().x;
        let first = (room - wide(&part)).max(room / 2.0);
        let from = crate::scroll::fitted(painter, sheet.copied.name.clone(), font.clone(), t.text, first);
        let part = crate::scroll::fitted(painter, part, font.clone(), t.text, room - from.size().x);
        for (words, ink) in [(from, t.text), (to, t.dim), (part, t.text)] {
            let w = words.size().x;
            painter.galley(pos2(x, mid - words.size().y / 2.0), words, ink);
            x += w;
        }

        self.draw_groove_picture(painter, layout.picture, sheet);

        for (timing, name, r) in [(true, "Timing", layout.timing), (false, "Accents", layout.accents)] {
            let at = if timing { sheet.timing } else { sheet.accents };
            let state = match &sheet.held {
                Some(held) if held.timing == timing => State::Press,
                Some(_) => State::Rest,
                None => State::hovered(r, sheet.hover),
            };
            let value = format!("{at:.0}%");
            let row = param::Param { name, value: Some(&value), at: at as f32 / 100.0, home: 1.0, steps: None };
            param::row(painter, t, r, &row, state);
        }
        for (label, row) in &layout.rows {
            painter.text(row.left_center(), Align2::LEFT_CENTER, *label, font.clone(), t.dim);
        }
        for (button, r) in &layout.buttons {
            let state = State::hovered(*r, sheet.hover);
            let on = match *button {
                GrooveButton::Audio => {
                    let sign =
                        Rect::from_min_size(pos2(r.left(), r.center().y - kit::form::CHECK / 2.0), Vec2::splat(kit::form::CHECK));
                    kit::form::check(painter, t, sign, sheet.audio, state);
                    let ink = if sheet.audio || state == State::Hover { t.text } else { t.dim };
                    let at = pos2(sign.right() + 7.0, r.center().y);
                    painter.text(at, Align2::LEFT_CENTER, button.label(), font.clone(), ink);
                    continue;
                }
                GrooveButton::Bars(n) => sheet.bars == n,
                GrooveButton::Grid(n) => sheet.step == 4.0 / n as f64,
                GrooveButton::Was => sheet.was,
                GrooveButton::Cancel => {
                    kit::form::quiet_push(painter, t, *r, &button.label(), state);
                    continue;
                }
                GrooveButton::Apply => {
                    kit::form::primary(painter, t, *r, &button.label(), sheet.was || self.session.standing());
                    continue;
                }
            };
            kit::button::grouped(painter, t, *r, &button.label(), state, on);
        }
    }

    /// The picture: the groove as it is read, a round of it, and under it the same bars of the part
    /// as it is heard now, each hit as high as it is hard, against the lines of the grid.
    fn draw_groove_picture(&self, painter: &Painter, rect: Rect, sheet: &Sheet) {
        let t = &self.theme;
        painter.rect_filled(rect, 4.0, t.groove);
        let painter = painter.with_clip_rect(rect);
        let asked = Asked { bars: Some(sheet.bars), step: Some(sheet.step) };
        let Some(Groove { step, bars }) = sheet.copied.groove(asked) else { return };
        let lines: usize = bars.iter().map(Vec::len).sum();
        let beats = (lines as f64 * step).max(step);
        let x = |beat: f64| rect.left() + SIDE + (beat / beats) as f32 * (rect.width() - 2.0 * SIDE);
        let mut starts = Vec::new();
        let mut n = 0;
        for bar in &bars {
            starts.push(n);
            n += bar.len();
        }
        for n in 0..=lines {
            let beat = (n as f64 * step).fract() == 0.0;
            let ink = match (n == lines || starts.contains(&n), beat) {
                (true, _) => t.dim,
                (_, true) => t.bar_line,
                _ => t.bar_line.gamma_multiply(0.45),
            };
            for foot in FEET {
                let foot = rect.top() + foot;
                painter.vline(x(n as f64 * step), foot - HIT_H - 6.0..=foot, Stroke::new(1.0, ink));
            }
        }
        painter.hline(rect.x_range(), rect.top() + 61.0, Stroke::new(1.0, t.line));
        let w = if beats > 4.0 { 2.5 } else { 4.0 };
        let hit = |beat: f64, vel: f64, foot: f32, ink: Color32| {
            let h = (vel.clamp(8.0, 127.0) / 127.0) as f32 * HIT_H;
            let foot = rect.top() + foot;
            painter.rect_filled(Rect::from_min_max(pos2(x(beat), foot - h), pos2(x(beat) + w, foot)), 1.0, ink);
        };
        let hits = &sheet.copied.hits;
        let usual = hits.iter().map(|h| h.vel).sum::<f64>() / hits.len().max(1) as f64;
        for (start, bar) in starts.iter().zip(&bars) {
            for (n, played) in bar.iter().enumerate().filter_map(|(n, p)| Some((n, (*p)?))) {
                hit((start + n) as f64 * step + played.push, usual + played.accent, FEET[0], t.accent);
            }
        }
        let small = FontId::proportional(SMALL);
        let words = |text: String, top: f32, ink: Color32| {
            let text = crate::scroll::fitted(&painter, text, small.clone(), ink, rect.width() - 2.0 * SIDE);
            painter.galley(pos2(rect.left() + SIDE, rect.top() + top), text, ink);
        };
        words(format!("{}, as played", sheet.copied.name), 2.0, t.dim);
        if let Some((_, Some(part))) = &sheet.part {
            let first = part.tempo.beat_of_bar(part.from);
            let ids = sheet.on.notes.iter().map(|(id, _)| id).chain(&sheet.on.items);
            let track = ids.filter_map(|id| Some(self.session.project().item(*id)?.track.id)).next();
            let [r, g, b] = track.map_or([128; 3], |id| t.track_colour_of(&self.session.project().tracks_flat(), id));
            for h in part.hits.iter().filter(|h| h.beat - first < beats - 0.01) {
                hit(h.beat - first, h.vel, FEET[1], Color32::from_rgb(r, g, b));
            }
        }
        let part = self.groove_part(sheet);
        let under = match &sheet.refused {
            Some(why) => why.clone(),
            None if sheet.was => format!("{part}, as it was"),
            None => format!("{part}, with the groove"),
        };
        words(under, 63.0, t.dim);
    }
}
