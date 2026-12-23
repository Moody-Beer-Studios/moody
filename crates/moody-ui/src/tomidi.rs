//! The sheet of *Notes to MIDI…* (the design page's `#tomidi`): it listens to the audio items
//! selected when it was opened, shows the notes it found, asks how they are to be taken and
//! makes a MIDI item of them (`item.make_notes_midi`). The notes shown are those the action
//! writes (`moody_core::tomidi`). A window of its own, as the tasks have; where the system
//! gives none it is drawn inside the main one.

use crate::app::App;
use crate::editor::pitch_name;
use crate::gestures::Kind;
use crate::gestures::overlays as places;
use crate::kit::{self, State};
use crate::pointer::Part;
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use moody_analysis::Keep;
use moody_core::tomidi::{Asked, Heard};
use moody_model::{Item, ItemId, SourceId};
use serde_json::json;
use std::collections::BTreeSet;

pub(crate) const OPEN: &str = "item.notes_to_midi";
const MAKE: &str = "item.make_notes_midi";
pub(crate) const TITLE: &str = "Notes to MIDI";
pub(crate) const SIZE: Vec2 = vec2(360.0, 300.0);

/// The title line where the sheet is drawn inside the main window.
const TITLE_H: f32 = 24.0;
const PAD: f32 = 12.0;
const GAP: f32 = 7.0;
const SOURCE_H: f32 = 18.0;
const PICTURE_H: f32 = 96.0;
const ROW_H: f32 = 22.0;
const WORDS_H: f32 = 30.0;
const PUSH_H: f32 = 24.0;
/// Where a row's choices start, past its label.
const CHOICES_X: f32 = 78.0;
const CHOICE_GAP: f32 = 3.0;
const FONT: f32 = 11.0;
const SMALL: f32 = 10.0;
/// In the picture: the room for the words over and under the notes, and at the sides.
const WORDS_IN: f32 = 14.0;
const SIDE: f32 = 4.0;
/// The picture shows at least this many semitones.
const LEAST_ROWS: f32 = 12.0;

/// What can be pressed in the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetButton {
    One,
    Several,
    Keep(Keep),
    Bends(bool),
    Even(bool),
    Cancel,
    Make,
}

impl SheetButton {
    pub fn label(self) -> &'static str {
        match self {
            SheetButton::One => "One note at a time",
            SheetButton::Several => "Several at once",
            SheetButton::Keep(Keep::Fewer) => "Fewer",
            SheetButton::Keep(Keep::Normal) => "Normal",
            SheetButton::Keep(Keep::More) => "More",
            SheetButton::Bends(false) => "Off",
            SheetButton::Bends(true) => "As pitch bend",
            SheetButton::Even(false) => "As played",
            SheetButton::Even(true) => "All the same",
            SheetButton::Cancel => "Cancel",
            SheetButton::Make => "Make the MIDI item",
        }
    }

    fn width(self) -> f32 {
        match self {
            SheetButton::One => 104.0,
            SheetButton::Several => 88.0,
            SheetButton::Keep(_) => 52.0,
            SheetButton::Bends(false) => 40.0,
            SheetButton::Bends(true) => 82.0,
            SheetButton::Even(_) => 70.0,
            SheetButton::Cancel => 64.0,
            SheetButton::Make => 126.0,
        }
    }

    fn tip(self) -> &'static str {
        match self {
            SheetButton::One => "A voice, a lead, a bass: the notes the Pitch view shows",
            SheetButton::Several => "Chords and picking: a guitar, a piano",
            SheetButton::Keep(Keep::Fewer) => "Only the notes heard most surely",
            SheetButton::Keep(Keep::Normal) => "What is right most often",
            SheetButton::Keep(Keep::More) => "Faint notes too: more to delete, less to add",
            SheetButton::Bends(false) => "Each note on its row, nothing between",
            SheetButton::Bends(true) => "Scoops, slides and vibrato as pitch bend, 2 semitones either way",
            SheetButton::Even(false) => "Loud notes stay loud and soft notes soft: each velocity follows the recording",
            SheetButton::Even(true) => "Every note equally strong: velocity 96",
            SheetButton::Cancel | SheetButton::Make => "",
        }
    }
}

/// The sheet while it is open.
pub(crate) struct Sheet {
    items: Vec<ItemId>,
    /// One at a time or several at once, as the user chose; none is what fits.
    several: Option<bool>,
    keep: Keep,
    bends: bool,
    even: bool,
    /// The notes of each item, and what they were made from: the document's revision and what
    /// was asked.
    heard: Option<(u64, Asked, Vec<Heard>)>,
    /// Where it was drawn, without its title line.
    rect: Option<Rect>,
    hover: Option<Pos2>,
}

/// Where the sheet's parts are.
#[derive(Clone, Debug)]
pub struct SheetLayout {
    pub rect: Rect,
    source: Rect,
    pub picture: Rect,
    /// The rows of choices, each with its label.
    rows: Vec<(&'static str, Rect)>,
    words: Rect,
    pub buttons: Vec<(SheetButton, Rect)>,
}

fn layout(rect: Rect, several: bool) -> SheetLayout {
    let inner = rect.shrink(PAD);
    let mut y = inner.top();
    let mut line = |h: f32| {
        let r = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), h));
        y += h + GAP;
        r
    };
    let (source, picture) = (line(SOURCE_H), line(PICTURE_H));
    let second = match several {
        true => ("Keep", Keep::ALL.map(SheetButton::Keep).to_vec()),
        false => ("Bends", vec![SheetButton::Bends(false), SheetButton::Bends(true)]),
    };
    let choices = [
        ("It plays", vec![SheetButton::One, SheetButton::Several]),
        second,
        ("Loudness", vec![SheetButton::Even(false), SheetButton::Even(true)]),
    ];
    let (mut rows, mut buttons) = (Vec::new(), Vec::new());
    for (label, options) in choices {
        let row = line(ROW_H);
        rows.push((label, row));
        let mut x = row.left() + CHOICES_X;
        for option in options {
            buttons.push((option, Rect::from_min_size(pos2(x, row.top()), vec2(option.width(), ROW_H))));
            x += option.width() + CHOICE_GAP;
        }
    }
    let (words, foot) = (line(WORDS_H), line(PUSH_H));
    let mut right = foot.right();
    for push in [SheetButton::Make, SheetButton::Cancel] {
        buttons.push((push, Rect::from_min_max(pos2(right - push.width(), foot.top()), pos2(right, foot.bottom()))));
        right -= push.width() + GAP;
    }
    SheetLayout { rect, source, picture, rows, words, buttons }
}

impl App {
    /// `item.notes_to_midi`: the sheet, on the audio items selected.
    pub(crate) fn open_notes_to_midi(&mut self) {
        let project = self.session.project();
        let selected = self.session.view().selection.items.iter().filter_map(|id| project.item(*id));
        let audio: Vec<(ItemId, SourceId)> = selected.filter_map(|p| Some((p.item.id, p.item.source()?))).collect();
        if audio.is_empty() {
            return self.message = "select an audio item to take the notes of".into();
        }
        if audio.iter().any(|(_, source)| self.is_offline(*source)) {
            return self.message = "the file is offline: Find… looks for it".into();
        }
        let items = audio.into_iter().map(|(id, _)| id).collect();
        let sheet =
            Sheet { items, several: None, keep: Keep::Normal, bends: false, even: false, heard: None, rect: None, hover: None };
        self.to_midi = Some(sheet);
        self.out.raise_to_midi = true;
    }

    pub(crate) fn close_notes_to_midi(&mut self) {
        self.to_midi = None;
    }

    /// Each frame while the sheet is open: asks for what its notes are made from, and makes them
    /// once it is there. An item that is gone is let go, and the sheet with the last of them.
    pub(crate) fn tick_to_midi(&mut self) {
        for (id, played) in self.analyser.take_played() {
            self.session.set_played(id, played);
        }
        let Some(mut sheet) = self.to_midi.take() else { return };
        let items: Vec<Item> = sheet.items.iter().filter_map(|id| Some(self.session.project().item(*id)?.item.clone())).collect();
        if items.is_empty() {
            return;
        }
        for source in items.iter().filter_map(Item::source).collect::<BTreeSet<_>>() {
            if sheet.several != Some(false) && self.session.played(source).is_none() {
                self.ask_played(source);
            }
            // Asked for at once: what plays one note at a time then has not to wait again.
            if sheet.several != Some(true) && self.session.sung(source).is_none() {
                self.ask_pitch(source);
            }
        }
        let revision = self.session.revision();
        if let Some(asked) = self.sheet_asks(&sheet, &items)
            && !sheet.heard.as_ref().is_some_and(|(at, was, _)| *at == revision && *was == asked)
        {
            let heard: Option<Vec<Heard>> = items.iter().map(|item| self.session.notes_heard(item, asked)).collect();
            sheet.heard = heard.map(|heard| (revision, asked, heard));
        }
        self.to_midi = Some(sheet);
    }

    /// What the sheet asks for; none while what fits is not known yet.
    fn sheet_asks(&self, sheet: &Sheet, items: &[Item]) -> Option<Asked> {
        let several = sheet.several.or_else(|| self.session.several_at_once(&items.iter().collect::<Vec<_>>()))?;
        Some(Asked { several, keep: sheet.keep, bends: sheet.bends && !several, even: sheet.even })
    }

    /// Finds the notes played together in `source` on the analyser's thread, once its sound is in.
    fn ask_played(&mut self, source: SourceId) {
        if self.analyser.played_asked(source) {
            return;
        }
        let hash = self.session.project().source(source).map(|s| s.hash.clone());
        if let (Some(audio), Some(hash)) = (self.media.get(source).cloned(), hash) {
            self.analyser.find_played(source, hash, audio);
        }
    }

    /// How far the listening has got, 0 to 1, over what the sheet waits for.
    fn listened(&self, sheet: &Sheet) -> f64 {
        let project = self.session.project();
        let sources: BTreeSet<SourceId> = sheet.items.iter().filter_map(|id| project.item(*id)?.item.source()).collect();
        let part = |source: &SourceId| {
            let one = match self.session.sung(*source) {
                Some(_) => 1.0,
                None => self.analyser.pitch_progress(*source).unwrap_or(0.0),
            };
            let several = match self.session.played(*source) {
                Some(_) => 1.0,
                None => self.analyser.played_progress(*source).unwrap_or(0.0),
            };
            match sheet.several {
                Some(false) => one,
                Some(true) => several,
                None => one.min(several),
            }
        };
        sources.iter().map(part).sum::<f64>() / sources.len().max(1) as f64
    }

    /// Whether the sheet is open.
    pub fn notes_to_midi_shown(&self) -> bool {
        self.to_midi.is_some()
    }

    /// Where the sheet's parts are, once it was drawn.
    pub fn notes_to_midi_layout(&self) -> Option<SheetLayout> {
        let sheet = self.to_midi.as_ref()?;
        Some(layout(sheet.rect?, self.sheet_several(sheet) == Some(true)))
    }

    /// The choice that is lit: the user's, else what fits, else none yet.
    fn sheet_several(&self, sheet: &Sheet) -> Option<bool> {
        let project = self.session.project();
        sheet.several.or_else(|| {
            let items: Vec<&Item> = sheet.items.iter().filter_map(|id| Some(project.item(*id)?.item)).collect();
            self.session.several_at_once(&items)
        })
    }

    /// Where the sheet stands inside the main window, title line and all, when it is drawn there.
    fn sheet_inside(&self) -> Option<Rect> {
        if self.out.windows || self.to_midi.is_none() {
            return None;
        }
        let lanes = self.layout().lanes;
        let size = SIZE + vec2(0.0, TITLE_H);
        let left = (lanes.center().x - size.x / 2.0).max(8.0);
        Some(Rect::from_min_size(pos2(left, lanes.top() + 24.0), size))
    }

    /// Takes the pointer in the sheet drawn inside the main window, before the parts under it.
    pub(crate) fn tomidi_pointer(&mut self) {
        let Some(frame) = self.sheet_inside() else { return };
        let pointer = self.pointer_in(Part::ToMidi, frame);
        let rect = Rect::from_min_max(pos2(frame.left(), frame.top() + TITLE_H), frame.max);
        if let Some(p) = pointer.press().filter(|p| cross(frame).contains(*p)) {
            debug_assert!(!rect.contains(p));
            self.did(places::TOMIDI_PUSH, Kind::Click);
            return self.close_notes_to_midi();
        }
        self.sheet_press(&pointer, rect);
    }

    /// The sheet's own window's frame: the sheet fills it.
    pub(crate) fn tomidi_window(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        let pointer = self.pointer_in(Part::ToMidi, rect);
        self.sheet_press(&pointer, rect);
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, self.theme.panel);
        self.draw_sheet(&painter, rect);
        self.show_tip(ui);
    }

    /// Draws the sheet inside the main window, when it is drawn there.
    pub(crate) fn tomidi_ui(&mut self, ctx: &egui::Context) {
        let Some(frame) = self.sheet_inside() else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("notes to midi")));
        kit::menu::frame(&painter, &self.theme, frame);
        let title = pos2(frame.center().x, frame.top() + TITLE_H / 2.0);
        painter.text(title, Align2::CENTER_CENTER, TITLE, FontId::proportional(12.0), self.theme.text);
        let hover = self.to_midi.as_ref().and_then(|s| s.hover);
        kit::button::close(&painter, &self.theme, cross(frame), State::hovered(cross(frame), hover));
        self.draw_sheet(&painter, Rect::from_min_max(pos2(frame.left(), frame.top() + TITLE_H), frame.max));
    }

    fn sheet_press(&mut self, pointer: &crate::pointer::Pointer, rect: Rect) {
        let Some(sheet) = &mut self.to_midi else { return };
        (sheet.rect, sheet.hover) = (Some(rect), pointer.over);
        let Some(layout) = self.notes_to_midi_layout() else { return };
        for (button, r) in layout.buttons.iter().filter(|(b, _)| !b.tip().is_empty()) {
            self.tip(pointer, *r, button.tip(), "");
        }
        let Some(p) = pointer.press() else { return };
        let Some((button, _)) = layout.buttons.iter().find(|(_, r)| r.contains(p)).copied() else {
            return self.press_on(places::TOMIDI_REST);
        };
        let push = matches!(button, SheetButton::Cancel | SheetButton::Make);
        self.did(if push { places::TOMIDI_PUSH } else { places::TOMIDI_CHOICE }, Kind::Click);
        self.sheet_does(button);
    }

    pub(crate) fn sheet_does(&mut self, button: SheetButton) {
        let Some(sheet) = &mut self.to_midi else { return };
        match button {
            SheetButton::One => sheet.several = Some(false),
            SheetButton::Several => sheet.several = Some(true),
            SheetButton::Keep(keep) => sheet.keep = keep,
            SheetButton::Bends(on) => sheet.bends = on,
            SheetButton::Even(on) => sheet.even = on,
            SheetButton::Cancel => self.close_notes_to_midi(),
            SheetButton::Make => self.make_sheet_notes(),
        }
    }

    /// Makes the MIDI item as the sheet shows it, and closes the sheet.
    fn make_sheet_notes(&mut self) {
        let Some((sheet, asked)) = self.to_midi.as_ref().and_then(|s| Some((s, s.heard.as_ref()?.1))) else { return };
        let ids: Vec<String> = sheet.items.iter().map(ItemId::to_string).collect();
        let keep = ["fewer", "normal", "more"][asked.keep as usize];
        let mut args = json!({
            "items": ids.join(","), "plays": if asked.several { "several" } else { "one" },
            "keep": keep, "bends": asked.bends, "even": asked.even,
        });
        // The colour the track is seen in, which may be its folder's or the palette's.
        if let Some(track) = self.sheet_track(sheet) {
            let [r, g, b] = self.theme.track_colour_of(&self.session.project().tracks_flat(), track);
            args["colour"] = json!(format!("#{r:02x}{g:02x}{b:02x}"));
        }
        let before = self.session.revision();
        self.act(MAKE, args);
        if self.session.revision() != before {
            self.close_notes_to_midi();
        }
    }

    /// The one track the sheet's items are on.
    fn sheet_track(&self, sheet: &Sheet) -> Option<moody_model::TrackId> {
        let project = self.session.project();
        let tracks: BTreeSet<_> = sheet.items.iter().filter_map(|id| Some(project.item(*id)?.track.id)).collect();
        if tracks.len() == 1 { tracks.first().copied() } else { None }
    }

    fn draw_sheet(&self, painter: &Painter, rect: Rect) {
        let Some(sheet) = &self.to_midi else { return };
        let t = &self.theme;
        let several = self.sheet_several(sheet);
        let layout = layout(rect, several == Some(true));
        let font = FontId::proportional(FONT);
        let project = self.session.project();
        let items: Vec<_> = sheet.items.iter().filter_map(|id| project.item(*id)).collect();
        let name = match items.as_slice() {
            [one] => self.item_name(one.item),
            many => format!("{} items", many.len()),
        };
        let heard = sheet.heard.as_ref().map(|(_, _, heard)| heard.as_slice());
        let pitches: Vec<u8> = heard.iter().flat_map(|h| h.iter()).flat_map(|h| h.notes.iter().map(|n| n.2.pitch)).collect();
        let range = pitches.iter().min().zip(pitches.iter().max()).map(|(lo, hi)| (pitch_name(*lo), pitch_name(*hi)));
        let said = match (&range, heard) {
            (Some((lo, hi)), _) if pitches.len() > 1 => format!(" · {} notes, {lo} to {hi}", pitches.len()),
            (Some((lo, _)), _) => format!(" · 1 note, {lo}"),
            (None, Some(_)) => " · no notes found".to_string(),
            (None, None) => format!(" · listening, {:.0}%", self.listened(sheet) * 100.0),
        };
        // The name gives way to what is said of it.
        let left = painter.text(layout.source.left_center(), Align2::LEFT_CENTER, "From ", font.clone(), t.dim).right();
        let said = painter.layout_no_wrap(said, font.clone(), t.dim);
        let room = layout.source.right() - left - said.size().x;
        let name = crate::scroll::fitted(painter, name, font.clone(), t.text, room);
        let y = layout.source.center().y;
        let after = left + name.size().x;
        painter.galley(pos2(left, y - name.size().y / 2.0), name, t.text);
        painter.galley(pos2(after, y - said.size().y / 2.0), said, t.dim);

        self.draw_sheet_notes(painter, layout.picture, sheet, heard, range);

        for (label, row) in &layout.rows {
            painter.text(row.left_center(), Align2::LEFT_CENTER, *label, font.clone(), t.dim);
        }
        for (button, r) in &layout.buttons {
            let state = State::hovered(*r, sheet.hover);
            let on = match *button {
                SheetButton::One => several == Some(false),
                SheetButton::Several => several == Some(true),
                SheetButton::Keep(keep) => sheet.keep == keep,
                SheetButton::Bends(on) => sheet.bends == on,
                SheetButton::Even(on) => sheet.even == on,
                SheetButton::Cancel => {
                    kit::form::quiet_push(painter, t, *r, button.label(), state);
                    continue;
                }
                SheetButton::Make => {
                    kit::form::primary(painter, t, *r, button.label(), !pitches.is_empty());
                    continue;
                }
            };
            kit::button::grouped(painter, t, *r, button.label(), state, on);
        }
        let words = match several {
            None => "Listening to whether it plays one note at a time or several at once.",
            Some(true) => {
                "Found by listening for every key at once: expect a few wrong notes to fix in the Editor. Outlined notes were heard and are left out."
            }
            Some(false) => {
                "The notes the Pitch view shows, with its cuts and corrections: fix one there first and it comes out fixed."
            }
        };
        let words = painter.layout(words.into(), FontId::proportional(SMALL), t.faint, layout.words.width());
        painter.galley(layout.words.min, words, t.faint);
    }

    /// The picture: the notes over the bars, the louder the stronger, those left out as
    /// outlines, and under a line's notes the pitch as it was sung.
    fn draw_sheet_notes(
        &self,
        painter: &Painter,
        rect: Rect,
        sheet: &Sheet,
        heard: Option<&[Heard]>,
        range: Option<(String, String)>,
    ) {
        let t = &self.theme;
        painter.rect_filled(rect, 4.0, t.groove);
        let painter = painter.with_clip_rect(rect);
        let project = self.session.project();
        let items: Vec<&Item> = sheet.items.iter().filter_map(|id| Some(project.item(*id)?.item)).collect();
        let from = items.iter().map(|i| i.start).fold(f64::INFINITY, f64::min);
        let to = items.iter().map(|i| i.end()).fold(from + 1e-3, f64::max);
        let x = |at: f64| rect.left() + SIDE + ((at - from) / (to - from)) as f32 * (rect.width() - 2.0 * SIDE);
        // The bars, fewer lines where there are many.
        let tempo = &project.props.tempo;
        let bars =
            (tempo.bar_at_secs(from) + 1e-6).floor().max(0.0) as u32..(tempo.bar_at_secs(to) - 1e-6).ceil().max(1.0) as u32;
        let every = (bars.len() / 24 + 1).next_power_of_two() as u32;
        for bar in bars.clone().filter(|b| b % every == 0) {
            let at = x(tempo.bar_start_secs(bar));
            painter.vline(at, rect.top()..=rect.bottom() - WORDS_IN, Stroke::new(1.0, t.bar_line));
        }
        let small = FontId::proportional(9.0);
        let foot = rect.bottom() - 2.0;
        let ends =
            [(rect.left() + SIDE, Align2::LEFT_BOTTOM, bars.start + 1), (rect.right() - SIDE, Align2::RIGHT_BOTTOM, bars.end)];
        for (at, align, bar) in ends {
            painter.text(pos2(at, foot), align, format!("bar {bar}"), small.clone(), t.dim);
        }
        let Some(heard) = heard else {
            let done = Rect::from_min_size(rect.center() - vec2(60.0, 2.0), vec2(120.0, 4.0));
            painter.rect_filled(done, 2.0, t.line);
            let part = self.listened(sheet) as f32;
            painter.rect_filled(Rect::from_min_size(done.min, vec2(done.width() * part, done.height())), 2.0, t.accent);
            return;
        };
        if let Some((lo, hi)) = range {
            painter.text(pos2(rect.right() - SIDE, rect.top() + 2.0), Align2::RIGHT_TOP, format!("{lo} – {hi}"), small, t.dim);
        }
        let all = heard.iter().flat_map(|h| h.notes.iter().map(|n| n.2.pitch).chain(h.left_out.iter().map(|n| n.2)));
        let (lo, hi) = all.fold((127, 0), |(lo, hi), p| (p.min(lo), p.max(hi)));
        if lo > hi {
            return;
        }
        let rows = ((hi - lo) as f32 + 1.0).max(LEAST_ROWS);
        let middle = (hi as f32 + lo as f32) / 2.0;
        let room = Rect::from_min_max(pos2(rect.left(), rect.top() + WORDS_IN), pos2(rect.right(), rect.bottom() - WORDS_IN));
        let row_h = room.height() / rows;
        let y = |midi: f32| room.center().y - (midi - middle) * row_h;
        let bar = (row_h * 0.85).clamp(2.0, 6.0);
        let note = |on: f64, off: f64, pitch: u8| {
            let wide = (x(off) - x(on) - 1.0).max(2.0);
            Rect::from_min_size(pos2(x(on), y(pitch as f32) - bar / 2.0), vec2(wide, bar))
        };
        let track = |n: usize| project.item(items[n].id).map(|p| p.track.id);
        let flat = project.tracks_flat();
        for (n, heard) in heard.iter().enumerate().take(items.len()) {
            let [r, g, b] = track(n).map_or([128; 3], |id| t.track_colour_of(&flat, id));
            for (on, off, pitch) in &heard.left_out {
                painter.rect_stroke(note(*on, *off, *pitch), bar / 4.0, Stroke::new(0.7, t.dim), StrokeKind::Inside);
            }
            for (on, off, n) in &heard.notes {
                let strength = 0.35 + 0.65 * n.vel as f32 / 127.0;
                painter.rect_filled(note(*on, *off, n.pitch), bar / 4.0, Color32::from_rgb(r, g, b).gamma_multiply(strength));
            }
            for line in &heard.lines {
                let points: Vec<Pos2> = line.iter().map(|(at, midi)| pos2(x(*at), y(*midi as f32))).collect();
                painter.add(Shape::line(points, Stroke::new(0.8, if sheet.bends { t.text } else { t.faint })));
            }
        }
    }
}

/// The cross in the title line of the sheet drawn inside the main window.
fn cross(frame: Rect) -> Rect {
    let side = crate::panel::BUTTON_H;
    Rect::from_center_size(pos2(frame.right() - side / 2.0 - 4.0, frame.top() + TITLE_H / 2.0), vec2(side, side))
}
