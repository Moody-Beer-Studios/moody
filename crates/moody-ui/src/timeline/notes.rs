//! The notes of a MIDI item as a small piano roll inside it (I-1): the pitches it plays
//! fill its height, low at the foot, each note a bar as long as it is heard, darker the
//! harder it is played.

use crate::app::App;
use eframe::egui::{Color32, Mesh, Rect, pos2};
use moody_model::{Item, Note};

/// The fewest pitches the height is shared among, so that a part of one or two notes is
/// not drawn as blocks the height of the item.
const MIN_ROWS: f32 = 12.0;
/// How tall a note's bar is at most and at least, points.
const MAX_BAR: f32 = 6.0;
const MIN_BAR: f32 = 1.5;

/// Where the notes of a part go in a rect `height` high: the lowest pitch drawn, and the
/// height of a pitch's row. Pitches are fitted to `notes`, centred when they take fewer
/// rows than `MIN_ROWS`.
pub(crate) fn rows(notes: &[Note], height: f32) -> Option<(f32, f32)> {
    let lo = notes.iter().map(|n| n.pitch).min()? as f32;
    let hi = notes.iter().map(|n| n.pitch).max()? as f32;
    let span = hi - lo + 1.0;
    let rows = span.max(MIN_ROWS);
    Some((lo - (rows - span) * 0.5, (height / rows).min(MAX_BAR * 1.5)))
}

impl App {
    /// The notes of a MIDI item drawn in `r` (the item's rect), between the screen columns
    /// `span`, into the frame's mesh.
    pub(crate) fn draw_notes(&self, mesh: &mut Mesh, item: &Item, r: Rect, span: (f32, f32), ink: Color32) {
        let Some(midi) = item.midi() else { return };
        let project = self.session.project();
        let heard = midi.heard(item.start, item.end(), &project.props.tempo);
        self.draw_note_bars(mesh, item, r, span, ink, heard.into_iter());
    }

    /// `notes` (on, off, the note) drawn as bars in `r`, the rect of `item`, whose notes
    /// say how the height is shared. A track with takes gives the notes it plays
    /// (`Track::played_midi`): cut where a cut between takes ended them, and from the cut
    /// where it picked them up.
    pub(crate) fn draw_note_bars(
        &self,
        mesh: &mut Mesh,
        item: &Item,
        r: Rect,
        span: (f32, f32),
        ink: Color32,
        notes: impl Iterator<Item = (f64, f64, Note)>,
    ) {
        let Some(midi) = item.midi() else { return };
        // Fitted to all the item's notes, hidden ones too, so that a note keeps its height
        // in every piece of it and through a trim.
        let inner = r.shrink2(eframe::egui::vec2(0.0, 2.0));
        let Some((low, row)) = rows(&midi.clip.notes, inner.height()) else { return };
        let rows_used = (inner.height() / row).max(1.0);
        let bar = row.clamp(MIN_BAR, MAX_BAR).min(inner.height());
        let to_x = |t: f64| r.left() + ((t - item.start) * self.pps) as f32;
        for (on, off, note) in notes {
            let (a, b) = (to_x(on).max(span.0), to_x(off).max(to_x(on) + 1.5).min(span.1 + 1.0));
            if b <= a {
                continue;
            }
            let place = (note.pitch as f32 - low + 0.5) / rows_used;
            let cy = inner.bottom() - place * inner.height();
            let y0 = (cy - bar * 0.5).clamp(inner.top(), inner.bottom() - bar);
            let shade = ink.gamma_multiply(0.35 + 0.65 * note.vel as f32 / 127.0);
            mesh.add_colored_rect(Rect::from_min_max(pos2(a, y0), pos2(b, y0 + bar)), shade);
        }
    }

    /// What a track plays of its MIDI, for drawing, where that may differ from what each
    /// item holds (takes, or pieces that may carry on from each other); `None` when its
    /// items are drawn as they are.
    /// With `alone` a lane of the track that is heard alone: what that lane plays.
    pub(crate) fn played_for_drawing(
        &self,
        track: &moody_model::Track,
        alone: Option<moody_model::LaneId>,
    ) -> Option<moody_model::Played> {
        if !track.has_takes() && track.items().filter(|i| i.is_midi()).count() < 2 {
            return None;
        }
        let project = self.session.project();
        Some(track.played_midi(alone, &project.props.tempo)).filter(|p| !p.pieces.is_empty())
    }

    /// The lane of `track` that is heard alone (`S` in its header), if one of its lanes is.
    pub(crate) fn alone_on(&self, track: &moody_model::Track) -> Option<moody_model::LaneId> {
        self.session.view().audition.filter(|lane| track.lane(*lane).is_some())
    }
}

/// The notes of `played` that sound on into `item`, a piece that plays, from a piece it
/// carries on from: drawn in it too, so that a note held across such a cut is whole.
pub(crate) fn held_into<'a>(played: &'a moody_model::Played, item: &'a Item) -> impl Iterator<Item = (f64, f64, Note)> + 'a {
    const NEAR: f64 = 1e-6;
    let held = move |n: &&moody_model::PlayedNote| n.item != item.id && n.on < item.start - NEAR && n.off > item.start + NEAR;
    played.notes.iter().filter(held).map(|n| (n.on, n.off, n.note))
}

impl App {
    /// With the Draw tool, a press on empty space in the row of a track that takes MIDI
    /// makes an empty MIDI item there, a bar long, from the snapped time (DESIGN §5).
    pub(super) fn press_draw_midi(&mut self, f: &super::Frame, p: eframe::egui::Pos2) -> bool {
        if self.tool != crate::app::DRAW || !f.lanes.contains(p) || f.hits.item.is_some() {
            return false;
        }
        let Some(spot) = self.spot(p.y - f.lanes.top() + self.scroll_y) else { return false };
        if spot.lane.is_some() {
            return false;
        }
        let Some(track) = f.track_at(self, p) else { return false };
        if !self.session.project().track(track).is_some_and(moody_model::Track::takes_midi) {
            return false;
        }
        self.did(crate::gestures::lanes::EMPTY, crate::gestures::Kind::Click);
        let at = self.place_near(self.time_of(f.lanes, p.x), f.snap, &self.snap_points(false, false));
        self.act("item.add_midi", serde_json::json!({ "track": track.to_string(), "start": at.max(0.0) }));
        true
    }
}
