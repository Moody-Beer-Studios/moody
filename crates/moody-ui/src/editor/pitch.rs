//! The Pitch view of an audio item (16a, step 3): the notes of a voice, found in the item's
//! own sound, on the piano roll's rows.
//!
//! Its pitch is found the first time the view is shown on a file, on the analyser's thread
//! (`Analyser::find_pitch`), and kept in the cache with the file's other analysis; until
//! then the view says how far it has got. The notes are cut from it with the file's
//! transients (`moody_analysis::notes`). Each is a bar on the row of its centre, as thick
//! as it is loud, placed where it is heard (through the item's warp), with the pitch as
//! sung drawn through it; what has sound and no pitch is a faint stroke between them.
//! Notes are looked at and selected here; changing them is to come (step 4 on).

use super::draw::text_in;
use super::wave::{AudioView, WaveLayout, source_of, time_of};
use super::{EditorLayout, EditorRow, Target, is_black, pitch_name};
use crate::app::App;
use crate::gestures::{Kind, editor as places};
use eframe::egui::{Align2, CornerRadius, FontId, Modifiers, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};
use moody_analysis::{Note, Pitch, midi_of, notes as find_notes, sung_share, unpitched};
use moody_model::{Item, SourceId};
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::Arc;

/// What the Pitch view shows of a source: its pitch, the notes found in it and the
/// stretches with sound and no pitch.
#[derive(Debug)]
pub struct Found {
    pub pitch: Arc<Pitch>,
    pub notes: Vec<Note>,
    pub unpitched: Vec<(f64, f64)>,
}

/// The Pitch view's own parts.
#[derive(Clone, Debug, Default)]
pub struct PitchLayout {
    /// The notes found that the item plays and that are in sight, by their place among the
    /// source's notes, each with its bar.
    pub notes: Vec<(usize, Rect)>,
    /// The notes selected, by their place among the source's notes.
    pub selected: BTreeSet<usize>,
    /// How far finding the pitch has got, 0 to 1, while it is being found.
    pub finding: Option<f64>,
    /// Less than a third of the item is sung: what was found is drawn faint.
    pub no_single_pitch: bool,
}

/// Under this share of the item sung, it has no single pitch.
const LEAST_SUNG: f64 = 1.0 / 3.0;
/// A note's bar is this thick, points, at these levels and quieter or louder.
const THIN: f32 = 3.0;
const THICK: f32 = 8.0;
const QUIET_DB: f32 = -40.0;
const LOUD_DB: f32 = -6.0;
/// The pitch line takes a point at most this often, points across.
const LINE_STEP: f32 = 1.5;
/// A centre at least this many cents from its semitone lies between two.
const BETWEEN: f64 = 30.0;
/// A press this near a note's bar, up or down, takes it: a thin one is hard to hit.
const NOTE_REACH: f32 = 2.0;

/// What is written beside a note: "A3 −23 ct", "A3 +45 ct · between A3 and A#3", with its
/// vibrato after: "± 35 ct · 5.5 Hz".
pub fn note_label(note: &Note) -> String {
    let near = note.centre.round().clamp(0.0, 127.0);
    let cents = ((note.centre - near) * 100.0).round();
    let sign = if cents < 0.0 {
        "−"
    } else if cents > 0.0 {
        "+"
    } else {
        ""
    };
    let name = pitch_name(near as u8);
    let mut text = format!("{name} {sign}{} ct", cents.abs());
    if cents.abs() >= BETWEEN {
        let other = if cents > 0.0 { near + 1.0 } else { near - 1.0 }.clamp(0.0, 127.0) as u8;
        let (lo, hi) = if cents > 0.0 { (name, pitch_name(other)) } else { (pitch_name(other), name) };
        text += &format!(" · between {lo} and {hi}");
    }
    if let Some(v) = note.vibrato {
        text += &format!(" · ±{:.0} ct · {:.1} Hz", v.cents, v.hz);
    }
    text
}

impl EditorLayout {
    /// The height of `midi` (a pitch with cents) in the Pitch view: a semitone a row, each
    /// whole pitch in the middle of its row.
    pub fn pitch_y(&self, midi: f64) -> f32 {
        self.notes.top() + (127.0 - midi as f32 - self.top + 0.5) * self.row_h
    }

    /// The Pitch view's parts, when it is the view shown.
    pub fn pitch(&self) -> Option<&PitchLayout> {
        self.audio.as_ref().filter(|w| w.view == AudioView::Pitch).and_then(|w| w.pitch.as_ref())
    }

    /// The bar of note `n` of the source, when it is in sight.
    pub fn found_note(&self, n: usize) -> Option<Rect> {
        self.pitch()?.notes.iter().find(|(i, _)| *i == n).map(|(_, r)| *r)
    }
}

/// The stretch of its source an item plays, seconds of the source, in order.
fn source_span(item: &Item) -> (f64, f64) {
    let (a, b) = (source_of(item, item.start), source_of(item, (item.end() - 1e-6).max(item.start)));
    (a.min(b), a.max(b))
}

impl App {
    /// Takes in the pitches found, finds their notes once the file's transients are in too,
    /// and asks for the pitch of the item the Pitch view shows when it has none yet.
    pub(crate) fn tick_pitch(&mut self) {
        for (id, pitch) in self.analyser.take_pitch() {
            self.editor.pitches.insert(id, pitch);
        }
        let ready: Vec<SourceId> = (self.editor.pitches.keys())
            .filter(|id| !self.editor.found.contains_key(id) && self.session.analysis(**id).is_some())
            .copied()
            .collect();
        for id in ready {
            let pitch = Arc::clone(&self.editor.pitches[&id]);
            let notes = find_notes(&pitch, self.session.analysis(id).map(|a| a.as_ref()));
            let unpitched = unpitched(&pitch);
            self.editor.found.insert(id, Arc::new(Found { pitch, notes, unpitched }));
        }
        if !self.editor_shown() {
            return;
        }
        let Target::Audio(id) = self.editor_target() else { return };
        let Some(placed) = self.session.project().item(id) else { return };
        let Some(source) = placed.item.source().filter(|_| self.editor.pitch.contains(&placed.track.id)) else { return };
        if self.analyser.pitch_asked(source) {
            return;
        }
        let hash = self.session.project().source(source).map(|s| s.hash.clone());
        if let (Some(audio), Some(hash)) = (self.media.get(source).cloned(), hash) {
            self.analyser.find_pitch(source, hash, audio);
        }
    }

    /// The rows, the notes and what the Pitch view says, for `item`.
    pub(super) fn pitch_layout(&self, out: &mut EditorLayout, item: &Item) {
        out.key_changes = self.editor_keys();
        out.key = out.key_at(self.cursor());
        out.row_h = self.editor.piano_row;
        out.total_rows = 128;
        out.top = self.editor.top.clamp(0.0, out.most_top());
        let (keys, notes) = (out.keys, out.notes);
        for n in (out.top.floor() as usize)..128 {
            let y = notes.top() + (n as f32 - out.top) * out.row_h;
            if y >= notes.bottom() - 0.01 {
                break;
            }
            let pitch = 127 - n as u8;
            out.rows.push(EditorRow {
                pitch,
                name: pitch_name(pitch),
                black: is_black(pitch),
                key: Rect::from_min_max(pos2(keys.left(), y), pos2(keys.right(), y + out.row_h)),
                lane: Rect::from_min_max(pos2(notes.left(), y), pos2(notes.right(), y + out.row_h)),
            });
        }
        let mut layout = PitchLayout::default();
        let source = item.source();
        match source.and_then(|s| self.editor.found.get(&s)) {
            Some(found) => {
                let (a, b) = source_span(item);
                layout.no_single_pitch = sung_share(&found.notes, a, b) < LEAST_SUNG;
                for (i, note) in found.notes.iter().enumerate().filter(|(_, n)| n.to > a && n.from < b) {
                    let (x0, x1) = (out.x_of(time_of(item, note.from.max(a))), out.x_of(time_of(item, note.to.min(b))));
                    let loud = ((note.level_db - QUIET_DB) / (LOUD_DB - QUIET_DB)).clamp(0.0, 1.0);
                    let h = THIN + (THICK - THIN) * loud;
                    let y = out.pitch_y(note.centre.round());
                    let bar =
                        Rect::from_min_max(pos2(x0.min(x1), y - h * 0.5), pos2(x0.max(x1).max(x0.min(x1) + 1.0), y + h * 0.5));
                    if bar.intersects(notes) {
                        layout.notes.push((i, bar));
                    }
                }
            }
            None => layout.finding = Some(source.and_then(|s| self.analyser.pitch_progress(s)).unwrap_or(0.0)),
        }
        if let Some((id, selected)) = &self.editor.pitch_sel
            && *id == item.id
        {
            layout.selected = selected.clone();
        }
        if let Some(w) = &mut out.audio {
            w.pitch = Some(layout);
        }
    }

    /// Puts the notes found in the middle of the rows, once per item, when they are in.
    pub(super) fn fit_pitch_rows(&mut self, zone: Rect, item: &Item) {
        if self.editor.pitch_fitted == Some(item.id) {
            return;
        }
        let layout = self.editor_layout_in(zone);
        if layout.pitch().is_none() {
            return;
        }
        let Some(found) = item.source().and_then(|s| self.editor.found.get(&s)) else { return };
        let (a, b) = source_span(item);
        let centres = found.notes.iter().filter(|n| n.to > a && n.from < b).map(|n| n.centre.round());
        let (lo, hi) = centres.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), c| (lo.min(c), hi.max(c)));
        let (lo, hi) = if lo <= hi { (lo, hi) } else { (60.0, 72.0) };
        let shown = layout.rows_in_sight().floor().max(1.0);
        // Row n is pitch 127 − n.
        let top = (127.0 - (lo + hi) as f32 * 0.5 - shown * 0.5).round();
        self.editor.top = top.min(127.0 - hi as f32).clamp(0.0, layout.most_top());
        self.editor.pitch_fitted = Some(item.id);
    }

    /// A press in the Pitch view: a note is selected, elsewhere the playhead is placed.
    pub(super) fn pitch_press(&mut self, p: Pos2, layout: &EditorLayout, item: &Item, mods: Modifiers) {
        let Some(view) = layout.pitch().filter(|_| layout.notes.contains(p)) else {
            return self.did(places::REST, Kind::Click);
        };
        let hit = view.notes.iter().rev().find(|(_, r)| r.expand2(vec2(0.0, NOTE_REACH)).contains(p)).map(|(n, _)| *n);
        let Some(n) = hit else {
            self.press_on(places::PITCH_GROUND);
            self.does(Kind::Click);
            self.editor.pitch_sel = None;
            self.act("cursor.set", json!({ "seconds": self.editor_place(layout, p.x, !mods.command) }));
            return;
        };
        self.press_on(places::PITCH_NOTE);
        self.does(Kind::Click);
        let mut selected = view.selected.clone();
        if mods.shift || mods.command {
            if !selected.remove(&n) {
                selected.insert(n);
            }
        } else {
            selected = [n].into();
        }
        self.editor.pitch_sel = Some((item.id, selected));
    }

    /// The Pitch view: the rows, then what was found, or how far finding it has got.
    pub(super) fn draw_pitch_view(
        &self,
        painter: &Painter,
        layout: &EditorLayout,
        w: &WaveLayout,
        item: &Item,
        hover: Option<Pos2>,
    ) {
        let t = &self.theme;
        self.draw_editor_rows(painter, layout, item);
        let notes = layout.notes;
        let Some(view) = &w.pitch else { return };
        let say = |text: &str, at: Pos2, align: Align2| {
            let galley =
                crate::scroll::fitted(painter, text.to_string(), FontId::proportional(11.0), t.dim, notes.width() - 16.0);
            let rect = align.anchor_size(at, galley.size());
            painter.rect_filled(rect.expand(4.0), 3.0, t.panel.gamma_multiply(0.9));
            painter.galley(rect.min, galley, t.dim);
        };
        if let Some(done) = view.finding {
            let text = format!("Finding the pitch… {:.0}%", done * 100.0);
            return say(&text, notes.center(), Align2::CENTER_CENTER);
        }
        let Some(found) = item.source().and_then(|s| self.editor.found.get(&s)) else { return };
        let clip = painter.with_clip_rect(notes);
        let (a, b) = source_span(item);
        let fade = if view.no_single_pitch { 0.35 } else { 1.0 };
        // What has sound and no pitch: a faint stroke at the level of the note before it.
        for &(from, to) in found.unpitched.iter().filter(|(from, to)| *to > a && *from < b) {
            let level = found.notes.iter().rev().find(|n| n.to <= from + 1e-6).or_else(|| found.notes.first());
            let Some(level) = level else { continue };
            let y = layout.pitch_y(level.centre);
            let (x0, x1) = (layout.x_of(time_of(item, from.max(a))), layout.x_of(time_of(item, to.min(b))));
            clip.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(1.0, t.faint.gamma_multiply(fade)));
        }
        let track = &found.pitch.track;
        for &(n, bar) in &view.notes {
            let note = &found.notes[n];
            let in_key = layout.key_at(time_of(item, note.from)).is_none_or(|key| key.has(note.centre.round() as u8));
            let ink = if in_key { t.accent } else { t.armed };
            clip.rect_filled(bar, CornerRadius::same((bar.height() * 0.5) as u8), ink.gamma_multiply(0.8 * fade));
            if view.selected.contains(&n) {
                clip.rect_stroke(
                    bar.expand(1.0),
                    CornerRadius::same((bar.height() * 0.5 + 1.0) as u8),
                    Stroke::new(1.0, t.text),
                    StrokeKind::Inside,
                );
            }
            // The pitch as sung through it, broken where a frame has none.
            let hop = track.hop() as f64 / track.rate();
            let first = (note.from.max(a) / hop).floor().max(0.0) as usize;
            let last = ((note.to.min(b) / hop).ceil() as usize).min(track.len().saturating_sub(1));
            let mut line: Vec<Pos2> = Vec::new();
            let mut lines = Vec::new();
            for i in first..=last {
                let Some(hz) = track.hz(i) else {
                    lines.push(std::mem::take(&mut line));
                    continue;
                };
                let at = pos2(layout.x_of(time_of(item, track.time(i))), layout.pitch_y(midi_of(hz)));
                if line.last().is_none_or(|q: &Pos2| (at.x - q.x).abs() >= LINE_STEP) {
                    line.push(at);
                }
            }
            lines.push(line);
            for line in lines.into_iter().filter(|l| l.len() >= 2) {
                clip.add(Shape::line(line, Stroke::new(1.5, t.text.gamma_multiply(fade))));
            }
        }
        // Beside the note under the pointer and those selected: what it is.
        let hovered = hover
            .filter(|p| notes.contains(*p))
            .and_then(|p| view.notes.iter().rev().find(|(_, r)| r.expand2(vec2(0.0, NOTE_REACH)).contains(p)).map(|(n, _)| *n));
        for &(n, bar) in view.notes.iter().filter(|(n, _)| view.selected.contains(n) || Some(*n) == hovered) {
            let at = pos2(bar.left(), bar.top() - 3.0);
            text_in(&clip, notes, at, Align2::LEFT_BOTTOM, &note_label(&found.notes[n]), FontId::proportional(10.0), t.text);
        }
        if view.no_single_pitch {
            say(
                "No single pitch here: this view is for one voice or one line",
                pos2(notes.center().x, notes.top() + 14.0),
                Align2::CENTER_TOP,
            );
        }
    }
}
