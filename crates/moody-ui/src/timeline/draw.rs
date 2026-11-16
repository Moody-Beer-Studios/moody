//! Drawing the timeline, one layer at a time and bottom to top: `App::draw` is the order.
//! Nothing here changes any state.

use super::wave::thin_clicks;
use super::zones::comp_item;
use super::{Frame, Pointed, Press, Zone, zone_rect};
use crate::app::{App, DEFAULT_INPUT, SELECT};
use crate::takes::{Canvas, Row};
use crate::theme::tint;
use eframe::egui::{self, Align2, Color32, FontId, Mesh, Pos2, Rect, Shape, Stroke, pos2};
use moody_model::{Content, Envelope, Fade, Item, TempoMap, Track, TrackId};
use std::path::Path;

/// What the layers of a frame draw with.
pub(super) struct Paint<'a> {
    pub(super) f: &'a Frame,
    z: &'a Pointed,
    painter: &'a egui::Painter,
    pub(super) lane_clip: egui::Painter,
    ruler_clip: egui::Painter,
    pub(super) head_clip: egui::Painter,
    /// The tracks' rows, as `App::track_rows` has them.
    geometry: Vec<Row>,
    tempo: TempoMap,
    pps: f64,
    scroll_t: f64,
    /// The times at the left and right edges of the lanes.
    t_left: f64,
    t_right: f64,
    /// What is selected, with what the edit groups reach (D-7).
    selected: moody_core::Selection,
}

impl Paint<'_> {
    /// The screen x of the time `t`.
    fn to_x(&self, t: f64) -> f32 {
        self.f.lanes.left() + ((t - self.scroll_t) * self.pps) as f32
    }

    fn canvas(&self) -> Canvas<'_> {
        Canvas { lanes: self.f.lanes, lane_clip: &self.lane_clip, head_clip: &self.head_clip }
    }
}

/// A track's row as it is drawn: `y0..y1` is its own row on screen, take rows left out.
pub(super) struct TrackRow<'a> {
    pub(super) track: &'a Track,
    pub(super) place: &'a Row,
    pub(super) depth: usize,
    pub(super) colour: [u8; 3],
    pub(super) y0: f32,
    pub(super) y1: f32,
}

/// What the rows leave to be drawn over all of them.
#[derive(Default)]
struct Later {
    /// The frame's one mesh of waveforms.
    mesh: Mesh,
    /// The item or comp under the pointer or being dragged, whose zone lights up.
    hot: Option<(Rect, Item)>,
    /// The fades to draw over the waveforms: where, what, and which handle is lit.
    fades: Vec<(Rect, [Fade; 2], [bool; 2])>,
    /// The comps' fades as they show over their takes' rows, faintly: where the one in
    /// the top row shows. The rectangle is of a take row, the flags those shown there.
    take_fades: Vec<(Rect, [Fade; 2], [bool; 2])>,
    /// The names of items, drawn after the waveforms so that no waveform covers them:
    /// the item's rect to clip to, where the text starts, the text, its colour and the
    /// item's own colour to put behind it.
    names: Vec<(Rect, Pos2, String, Color32, Color32)>,
    /// The selected items, comps and takes, outlined over the waveforms: the rect and
    /// the rounding of its corners.
    outlines: Vec<(Rect, f32)>,
}

impl App {
    /// The layers of the timeline, bottom to top.
    pub(super) fn draw(&self, painter: &egui::Painter, f: &Frame, z: &Pointed) {
        let (rect, lanes) = (f.rect, f.lanes);
        let d = Paint {
            f,
            z,
            painter,
            lane_clip: painter.with_clip_rect(lanes),
            ruler_clip: painter
                .with_clip_rect(Rect::from_min_max(pos2(lanes.left(), rect.top()), pos2(rect.right(), lanes.top()))),
            head_clip: painter
                .with_clip_rect(Rect::from_min_max(pos2(rect.left(), lanes.top()), pos2(lanes.left(), rect.bottom()))),
            geometry: self.track_rows(),
            tempo: self.tempo(),
            pps: self.pps,
            scroll_t: self.scroll_t,
            t_left: self.scroll_t,
            t_right: self.scroll_t + lanes.width() as f64 / self.pps,
            selected: self.session.group_selection(),
        };
        self.draw_backdrop(&d);
        self.draw_row_backs(&d);
        self.draw_grid(&d);
        let mut later = Later::default();
        self.draw_tracks(&d, &mut later);
        d.lane_clip.add(Shape::mesh(later.mesh));
        for (r, round) in later.outlines {
            d.lane_clip.rect_stroke(r, round, Stroke::new(1.0, self.theme.accent), egui::StrokeKind::Inside);
        }
        self.draw_names(&d, later.names);
        self.draw_item_fades(&d, later.fades, later.take_fades);
        // The range: a quiet band over the lanes, and in the ruler a band between two
        // markers that point inward, each with its position when there is room.
        self.draw_range(painter, &d.lane_clip, rect, lanes);
        self.draw_drop_hint(&d);
        self.draw_import_ghosts(painter, f);
        self.draw_hot_zone(&d, later.hot.as_ref());
        self.draw_band(&d);
        self.draw_stretch_ratio(&d);
        self.draw_lanes(painter, rect, lanes);
        self.draw_header_drop(painter, lanes, &f.rows);
        self.draw_playhead(&d);
        self.draw_borders(&d);
        self.draw_foot(painter, f.hover);
        self.draw_input_menu(&d);
    }

    /// The background, and the panel behind the ruler and the global tracks.
    fn draw_backdrop(&self, d: &Paint) {
        let (rect, lanes) = (d.f.rect, d.f.lanes);
        d.painter.rect_filled(rect, 0.0, self.theme.bg);
        d.painter.rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), lanes.top())), 0.0, self.theme.panel);
    }

    /// The rows' backgrounds go down before the grid, which would otherwise be hidden by
    /// them. The empty row under a track's takes keeps the plain background.
    fn draw_row_backs(&self, d: &Paint) {
        let lanes = d.f.lanes;
        for place in &d.geometry {
            let top = lanes.top() + place.top - self.scroll_y;
            let fill = |y0: f32, y1: f32| {
                if y1 >= lanes.top() && y0 <= lanes.bottom() {
                    let r = Rect::from_min_max(pos2(lanes.left(), y0), pos2(lanes.right(), y1 - 1.0));
                    d.lane_clip.rect_filled(r, 0.0, self.theme.lane);
                }
            };
            fill(top, top + place.h);
            for n in 0..place.lanes.len() {
                let y = top + place.h + n as f32 * place.sub;
                fill(y, y + place.sub);
            }
            for n in 0..place.autos.len() {
                let y = top + place.auto_top(n) - place.top;
                fill(y, y + place.sub);
            }
        }
    }

    /// The bar lines with their numbers in the ruler, and the snap grid's lines between.
    fn draw_grid(&self, d: &Paint) {
        let (rect, lanes, tempo, pps) = (d.f.rect, d.f.lanes, &d.tempo, d.pps);
        let first_bar = tempo.bar_at_secs(d.t_left.max(0.0)) as u32;
        let bar = tempo.bar_start_secs(first_bar + 1) - tempo.bar_start_secs(first_bar);
        // Bars per numbered line.
        let mut step = 1;
        while step as f64 * bar * pps < 70.0 {
            step *= 2;
        }
        let font = FontId::monospace(10.0);
        let mut n = first_bar / step * step;
        let mut t = tempo.bar_start_secs(n);
        while t < d.t_right {
            let x = d.to_x(t).round();
            d.lane_clip.line_segment([pos2(x, lanes.top()), pos2(x, lanes.bottom())], Stroke::new(1.0, self.theme.bar_line));
            d.ruler_clip.text(
                pos2(x + 4.0, rect.top() + 8.0),
                Align2::LEFT_TOP,
                format!("{}", n + 1),
                font.clone(),
                self.theme.dim,
            );
            n += step;
            t = tempo.bar_start_secs(n);
        }
        // The grid starts again at every bar line, as `place` does.
        let grid = self.snap_grid();
        if grid < tempo.signature_at_bar(first_bar).bar_beats() * step as f64 {
            let mut n = first_bar;
            'bars: loop {
                let (start, len) = (tempo.beat_of_bar(n), tempo.signature_at_bar(n).bar_beats());
                let mut k = 0.0;
                while k < len - 1e-9 {
                    let t = tempo.secs_at(start + k);
                    if t >= d.t_right {
                        break 'bars;
                    }
                    let x = d.to_x(t).round();
                    d.lane_clip
                        .line_segment([pos2(x, lanes.top()), pos2(x, lanes.bottom())], Stroke::new(1.0, self.theme.beat_line));
                    k += grid;
                }
                n += 1;
            }
        }
    }

    /// Each track on screen, top to bottom: its header, then what is in its rows.
    fn draw_tracks(&self, d: &Paint, later: &mut Later) {
        let (f, project) = (d.f, self.session.project());
        // A track's automatic colour goes by its place among all tracks, as in the mixer, so
        // that folding or hiding others does not change it.
        let flat = project.composition(self.session.view().composition).map(|c| c.tracks_flat()).unwrap_or_default();
        let place_of = |id: TrackId| flat.iter().position(|(t, _)| t.id == id).unwrap_or(0);
        for ((track_id, depth), place) in f.rows.iter().zip(&d.geometry) {
            let Some(track) = project.track(*track_id) else { continue };
            let n = place_of(*track_id);
            let colour = track.props.colour.map_or(self.theme.tracks[n % self.theme.tracks.len()], |c| [c.0, c.1, c.2]);
            let y0 = f.lanes.top() + place.top - self.scroll_y;
            let y1 = y0 + place.h;
            if y0 + place.total() < f.lanes.top() || y0 > f.lanes.bottom() {
                continue;
            }
            let t = TrackRow { track, place, depth: *depth, colour, y0, y1 };
            let layout = self.header_layout(f.lanes, place);
            self.draw_header(d, &t, &layout);
            self.draw_disclosure(&d.canvas(), track, place, layout.takes);
            self.draw_track_rows(d, &t, later);
        }
    }

    /// What is in a track's own row, over it, and in its take rows.
    fn draw_track_rows(&self, d: &Paint, t: &TrackRow, later: &mut Later) {
        let outlines = self.draw_comps(d, t, later);
        self.draw_items(d, t, later);
        // Comps after the items in them.
        later.outlines.extend(outlines.into_iter().map(|r| (r, 4.0)));
        if !t.track.has_takes() {
            for x in t.track.main_lane().crossfades() {
                self.draw_crossfade(
                    &d.lane_clip,
                    t.track,
                    &x,
                    (d.to_x(x.start), d.to_x(x.end)),
                    (t.y0 + 2.0, t.y1 - 3.0),
                    d.f.hover,
                    d.f.lanes,
                    &d.f.rows,
                );
            }
        }
        self.draw_recording(d, t, &mut later.mesh);
        if t.track.has_takes() {
            self.draw_boundaries(&d.canvas(), t.track, t.y0, d.f.hover);
        }
        let zoned = d.z.lane_zone.map(|(id, _)| id);
        let takes = self.draw_take_rows(&d.canvas(), &mut later.mesh, &mut later.hot, zoned, t.track, t.place, t.y0, t.colour);
        later.outlines.extend(takes);
        self.draw_auto_rows(d, t);
    }

    /// The comps of a track with takes, in its own row; returns the outlines of the
    /// selected ones, which go over the items.
    fn draw_comps(&self, d: &Paint, t: &TrackRow, later: &mut Later) -> Vec<Rect> {
        let (track, place, hits) = (t.track, t.place, &d.f.hits);
        let selection = &d.selected;
        let mut outlines = Vec::new();
        for comp in if track.has_takes() { &track.comps[..] } else { &[] } {
            if comp.end <= d.t_left || comp.start >= d.t_right {
                continue;
            }
            let r = Rect::from_min_max(pos2(d.to_x(comp.start), t.y0 + 2.0), pos2(d.to_x(comp.end) - 1.0, t.y1 - 3.0));
            let selected = selection.comps.contains(&comp.id);
            let strength = if track.props.mute { 0.4 } else { 1.0 };
            d.lane_clip.rect_filled(r, 4.0, tint(t.colour, if selected { 0.30 } else { 0.12 } * strength, self.theme.lane));
            if selected {
                outlines.push(r);
            }
            let pointed = hits.comp.as_ref().is_some_and(|h| h.comp.id == comp.id);
            let held = matches!(&self.press, Press::Comp { comp: held, .. } if *held == comp.id);
            if pointed || held {
                later.hot = Some((r, comp_item(comp)));
            }
            let zone = match &self.press {
                Press::Comp { zone, .. } if held => Some(*zone),
                _ => hits.comp.as_ref().filter(|_| pointed).map(|h| h.zone),
            };
            // A comp of MIDI takes has no fades (C-7): no handles, in its row or its takes'.
            if moody_core::midi_comp(track, comp) {
                continue;
            }
            let lit = [zone == Some(Zone::FadeIn), zone == Some(Zone::FadeOut)];
            let pair = [comp.fade_in, comp.fade_out];
            later.fades.push((r, pair, lit));
            let shown = self.fades_shown(r, pair, lit, d.f.hover);
            if shown.iter().any(|s| *s) {
                for n in 1..place.lanes.len() {
                    let top = t.y0 + place.h + n as f32 * place.sub;
                    let row = Rect::from_min_max(pos2(r.left(), top + 2.0), pos2(r.right(), top + place.sub - 3.0));
                    later.take_fades.push((row, pair, shown));
                }
            }
        }
        outlines
    }

    /// The items of a track's own row. With takes, the row shows what plays: the pieces
    /// the engine plays, over the comps they are cut from, each drawn as one item.
    fn draw_items(&self, d: &Paint, t: &TrackRow, later: &mut Later) {
        let track = t.track;
        let main = track.lanes[0].id;
        let shown: Vec<(Item, Option<Envelope>, bool)> = match track.has_takes() {
            true => track.pieces(None).into_iter().map(|piece| (piece.item, piece.outer, piece.lane == main)).collect(),
            false => track.items().map(|item| (item.clone(), None, false)).collect(),
        };
        let frozen = track.props.freeze.is_some() && !self.freezes.live.contains_key(&track.id);
        // MIDI in a comp is drawn as it plays: a note a boundary cut is drawn cut (C-7).
        let played = self.played_for_drawing(track);
        for (item, outer, loose) in &shown {
            if item.end() <= d.t_left || item.start >= d.t_right {
                continue;
            }
            self.draw_item(d, t, item, outer.as_ref(), *loose, frozen, played.as_ref().filter(|_| !item.mute), later);
        }
    }

    /// One item in a track's own row: its body, marks for offline and frozen, its
    /// waveform or clicks, its name and its selection. `loose` is an item of the main lane
    /// shown among takes.
    #[allow(clippy::too_many_arguments)]
    fn draw_item(
        &self,
        d: &Paint,
        t: &TrackRow,
        item: &Item,
        outer: Option<&Envelope>,
        loose: bool,
        frozen: bool,
        played: Option<&moody_model::Played>,
        later: &mut Later,
    ) {
        let (track, props, lanes, lane_clip) = (t.track, &t.track.props, d.f.lanes, &d.lane_clip);
        let (colour, y0, y1) = (t.colour, t.y0, t.y1);
        let hit = &d.f.hits.item;
        let quiet = props.mute || item.mute;
        let strength = if quiet { 0.4 } else { 1.0 };
        // A take is shown selected in its lane row; here only its comp is.
        let selected = d.selected.items.contains(&item.id) && (loose || !track.has_takes());
        let x0 = d.to_x(item.start);
        let x1 = d.to_x(item.end());
        let r = Rect::from_min_max(pos2(x0, y0 + 2.0), pos2(x1 - 1.0, y1 - 3.0));
        let body = tint(colour, if selected { 0.42 } else { 0.24 } * strength, self.theme.lane);
        lane_clip.rect_filled(r, 4.0, body);
        // Offline (S-7): hatched, so it never reads as an edit that left silence.
        let offline = item.source().is_some_and(|s| self.is_offline(s));
        if offline {
            let warn = self.theme.clip.gamma_multiply(0.55 * strength);
            crate::mediapanel::hatch(lane_clip, r.shrink(1.0), warn);
            lane_clip.rect_stroke(r, 4.0, Stroke::new(1.0, self.theme.clip.gamma_multiply(strength)), egui::StrokeKind::Inside);
        }
        // Frozen (T-7): edged in frost; what plays is the file, and edits are refused.
        if frozen {
            let frost = self.theme.frozen.gamma_multiply(strength);
            lane_clip.rect_stroke(r, 4.0, Stroke::new(1.5, frost), egui::StrokeKind::Inside);
        }
        if hit.as_ref().is_some_and(|h| h.item == item.id) || matches!(&self.press, Press::Item { id, .. } if *id == item.id) {
            // An item of the main lane among takes is shown where it is heard, but
            // its handles are those of the whole item.
            let whole = track.lanes[0].items.iter().find(|i| i.id == item.id).filter(|_| loose);
            later.hot = Some(match whole {
                Some(whole) => (
                    Rect::from_min_max(pos2(d.to_x(whole.start), r.top()), pos2(d.to_x(whole.end()) - 1.0, r.bottom())),
                    whole.clone(),
                ),
                None => (r, item.clone()),
            });
        }
        if !track.has_takes() || loose {
            // Fades are the whole item's, also where a comp's takes cover part of it.
            let whole = track.lanes[0].items.iter().find(|i| i.id == item.id).unwrap_or(item);
            let wr = Rect::from_min_max(pos2(d.to_x(whole.start), r.top()), pos2(d.to_x(whole.end()) - 1.0, r.bottom()));
            let zone = match &self.press {
                Press::Item { id, zone, .. } if *id == item.id => Some(*zone),
                _ => hit.as_ref().filter(|h| h.item == item.id && self.tool == SELECT).map(|h| h.zone),
            };
            if !(track.has_takes() && later.fades.iter().any(|(fr, ..)| *fr == wr)) {
                later.fades.push((
                    wr,
                    [whole.fade_in, whole.fade_out],
                    [zone == Some(Zone::FadeIn), zone == Some(Zone::FadeOut)],
                ));
            }
        }

        // Waveform: one min/max column per point, emitted as a triangle strip
        // into a single mesh for the whole frame.
        let audio = match &item.content {
            Content::Audio { source, .. } => self.media.get(*source).zip(self.peaks.get(source)).map(|_| ()),
            // A tick per click, tall for accents, where the clicks are heard.
            Content::Click(pattern) => {
                let (from, to) = (item.start.max(d.t_left), item.end().min(d.t_right));
                let room = ((to - from) * d.pps / 3.0) as usize;
                let (ticks, tall) = thin_clicks(pattern.clicks(&d.tempo, from, to), room);
                let wave = self.theme.wave(tint(colour, strength, self.theme.lane));
                let (cy, half) = (r.center().y, r.height() * 0.5 - 2.0);
                // A silent click (M-5) is a gap, as it is heard.
                for tick in ticks.into_iter().filter(|t| t.level > 0.0) {
                    let x = d.to_x(tick.secs);
                    let h = half * if tick.accent || tall { 1.0 } else { 0.25 + 0.5 * tick.level as f32 };
                    lane_clip.line_segment([pos2(x, cy - h), pos2(x, cy + h)], Stroke::new(1.0, wave));
                }
                None
            }
            // Its notes, drawn where the waveform would be (`notes.rs`).
            Content::Midi(_) => Some(()),
        };
        if audio.is_some() {
            let wave = self.theme.wave(tint(colour, strength, self.theme.lane));
            let span = (x0.max(lanes.left()).floor(), (x1 - 1.0).min(lanes.right()));
            match played.filter(|_| item.is_midi()) {
                // The notes of the played pieces that lie in this piece of the item.
                Some(played) => {
                    let here = |n: &&moody_model::PlayedNote| {
                        let piece = &played.pieces[n.piece];
                        let mid = (piece.start + piece.end) * 0.5;
                        n.item == item.id && mid >= item.start && mid < item.end()
                    };
                    let notes = played.notes.iter().filter(here).map(|n| (n.on, n.off, n.note));
                    self.draw_note_bars(&mut later.mesh, item, r, span, wave, notes);
                }
                None => self.draw_wave(&mut later.mesh, item, outer, r, span, wave),
            }
            self.draw_transients(&mut later.mesh, item, r, span);
            self.draw_warp_markers(&mut later.mesh, item, r, span, self.theme.accent.gamma_multiply(strength));
        }

        if r.width() > 48.0 && t.place.h > 30.0 {
            let stem = || {
                item.source()
                    .and_then(|id| self.session.project().source(id))
                    .and_then(|s| Path::new(&s.path).file_stem().map(|n| n.to_string_lossy().to_string()))
            };
            let midi = item.is_midi().then(|| "MIDI".to_string());
            let label = item.name.clone().or_else(stem).or(midi).unwrap_or_default();
            let label = if offline { format!("{label} · offline") } else { label };
            let label = if frozen { format!("{label} · frozen") } else { label };
            // Reversed (D-13): said in words, as offline and frozen are.
            let label = if item.reversed { format!("{label} · reversed") } else { label };
            let label = if item.rendered { format!("{label} · rendered") } else { label };
            // Warped (D-10): its ratio when stretched as a whole, else that it is.
            let label = match (item.warp.is_empty(), moody_core::warp::stretch_of(item)) {
                (true, _) => label,
                (false, ratio) if (ratio - 1.0).abs() > 0.005 => format!("{label} · ×{ratio:.2}"),
                (false, _) => format!("{label} · warped"),
            };
            // The pitch goes with the speed: said, as it cannot be seen.
            let label = if item.varispeed { format!("{label} · varispeed") } else { label };
            let at = pos2(x0.max(lanes.left()) + 5.0, r.top() + 2.0);
            later.names.push((r, at, label, if quiet { self.theme.dim } else { self.theme.text }, body));
        }
        if selected {
            // Outlined all round, along its rounded corners, over its waveform.
            later.outlines.push((r, 4.0));
        }
    }

    /// What is being recorded on a track, growing with the playhead, and its waveform so far.
    fn draw_recording(&self, d: &Paint, t: &TrackRow, mesh: &mut Mesh) {
        let (lanes, id, (y0, y1)) = (d.f.lanes, t.track.id, (t.y0, t.y1));
        if let Some((from, until)) = self.recording_span(id) {
            let x0 = d.to_x(from);
            let r = Rect::from_min_max(pos2(x0, y0 + 2.0), pos2(d.to_x(until).max(x0 + 1.0), y1 - 3.0));
            d.lane_clip.rect_filled(
                r,
                4.0,
                tint([self.theme.armed.r(), self.theme.armed.g(), self.theme.armed.b()], 0.5, self.theme.lane),
            );
        }
        // Its waveform so far, in the style of an item's; kept over the new item's place
        // until the item has peaks of its own.
        for wave in self.live.iter().filter(|w| w.track == id) {
            let span = wave.ended().or_else(|| self.recording_span(id));
            let Some((from, until)) = span else { continue };
            let x0 = d.to_x(from);
            let r = Rect::from_min_max(pos2(x0, y0 + 2.0), pos2(d.to_x(until).max(x0 + 1.0), y1 - 3.0));
            let ink = self.theme.wave(tint(t.colour, 1.0, self.theme.lane));
            self.draw_live_wave(mesh, wave, r, (x0.max(lanes.left()).floor(), r.right().min(lanes.right())), ink, from);
        }
    }

    /// The names of items, over the waveforms.
    fn draw_names(&self, d: &Paint, names: Vec<(Rect, Pos2, String, Color32, Color32)>) {
        for (r, at, label, colour, body) in names {
            // On a backing of the item's colour, so the name reads over a loud waveform.
            let clip = d.lane_clip.with_clip_rect(r);
            let galley = clip.layout_no_wrap(label, FontId::proportional(10.0), colour);
            let backing = Rect::from_min_size(at, galley.size()).expand2(egui::vec2(3.0, 1.0));
            clip.rect_filled(backing, 2.0, body.gamma_multiply(0.85));
            clip.galley(at, galley, colour);
        }
    }

    /// The fades of items and comps, then the comps' over their take rows.
    #[allow(clippy::type_complexity)]
    fn draw_item_fades(
        &self,
        d: &Paint,
        fades: Vec<(Rect, [Fade; 2], [bool; 2])>,
        take_fades: Vec<(Rect, [Fade; 2], [bool; 2])>,
    ) {
        let lanes = d.f.lanes;
        for (r, pair, lit) in fades {
            self.draw_fades(&d.lane_clip, r, pair, lit, d.f.hover, (lanes.left(), lanes.right()));
        }
        // Over the take rows the curves are fainter and have no handle: they are the comp's.
        for (r, pair, shown) in take_fades {
            self.draw_fade_curves(&d.lane_clip, r, pair, shown, [false; 2], (lanes.left(), lanes.right()), 0.4);
        }
    }

    /// What an empty project says.
    fn draw_drop_hint(&self, d: &Paint) {
        if d.f.rows.is_empty() {
            d.painter.text(
                d.f.lanes.center(),
                Align2::CENTER_CENTER,
                "Drop audio files here",
                FontId::proportional(15.0),
                self.theme.faint,
            );
        }
    }

    /// The smart zone under the pointer lights up before the click; during a gain
    /// drag the level is shown.
    fn draw_hot_zone(&self, d: &Paint, hot: Option<&(Rect, Item)>) {
        if let (Some((r, item)), Some(zone), true) = (hot, d.z.active_zone, self.tool == SELECT) {
            let y0 = r.top();
            if let Some(lit) = zone_rect(zone, *r) {
                d.lane_clip.rect_filled(lit, 2.0, self.theme.lit);
            }
            if d.z.dragged_zone == Some(Zone::Gain) {
                d.lane_clip.text(
                    pos2(r.center().x, y0 + 12.0),
                    Align2::CENTER_TOP,
                    format!("{:+.1} dB", item.gain_db),
                    FontId::monospace(11.0),
                    self.theme.text,
                );
            }
        }
    }

    /// The rubber band, in the accent with a faint fill.
    fn draw_band(&self, d: &Paint) {
        if let (Press::Empty { at, moved: true, .. }, Some(p), true) = (&self.press, d.f.hover, self.tool == SELECT) {
            let band = Rect::from_two_pos(*at, p).intersect(d.f.lanes);
            d.lane_clip.rect_filled(band, 0.0, self.theme.accent.gamma_multiply(0.12));
            d.lane_clip.rect_stroke(band, 0.0, Stroke::new(1.0, self.theme.accent), egui::StrokeKind::Inside);
        }
    }

    fn draw_playhead(&self, d: &Paint) {
        let (rect, lanes, painter) = (d.f.rect, d.f.lanes, d.painter);
        let px = d.to_x(self.cursor()).round();
        if px >= lanes.left() {
            painter.line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(1.0, self.theme.accent));
            painter.add(Shape::convex_polygon(
                vec![pos2(px - 5.0, rect.top()), pos2(px + 6.0, rect.top()), pos2(px + 0.5, rect.top() + 9.0)],
                self.theme.accent,
                Stroke::NONE,
            ));
        }
    }

    /// The lines between the headers and the lanes, and under the ruler and global tracks.
    fn draw_borders(&self, d: &Paint) {
        let (rect, lanes, painter) = (d.f.rect, d.f.lanes, d.painter);
        painter.line_segment(
            [pos2(lanes.left() - 1.0, rect.top()), pos2(lanes.left() - 1.0, rect.bottom())],
            Stroke::new(1.0, self.theme.line),
        );
        painter
            .line_segment([pos2(rect.left(), lanes.top()), pos2(rect.right(), lanes.top())], Stroke::new(1.0, self.theme.line));
    }

    /// The menu of inputs, over everything else.
    fn draw_input_menu(&self, d: &Paint) {
        let painter = d.painter;
        let menu = self.input_menu_rows(d.f.rect);
        if let (Some(open), Some((first, _)), Some((last, _))) = (&self.input_menu, menu.first(), menu.last()) {
            let track = self.session.project().track(open.track);
            let current = track.map(|t| match &t.props.midi_in {
                Some(midi) => crate::app::InputChoice::Midi(midi.clone()),
                None => crate::app::InputChoice::Audio(t.props.input.unwrap_or(DEFAULT_INPUT)),
            });
            let frame = Rect::from_min_max(first.min, last.max).expand(3.0);
            painter.rect_filled(frame, 5.0, self.theme.panel);
            painter.rect_stroke(frame, 5.0, Stroke::new(1.0, self.theme.line), egui::StrokeKind::Outside);
            for (row, input) in &menu {
                if d.f.hover.is_some_and(|p| row.contains(p)) {
                    painter.rect_filled(*row, 3.0, self.theme.line);
                }
                let name = match input {
                    crate::app::InputChoice::Audio(input) if input.count == 1 => format!("Input {}", input.first),
                    crate::app::InputChoice::Audio(input) => {
                        format!("Inputs {}–{} (stereo)", input.first, input.first + input.count - 1)
                    }
                    crate::app::InputChoice::Midi(midi) => midi.label(),
                    other => self.midi_menu_text(other),
                };
                let now = current.as_ref() == Some(input) || track.is_some_and(|t| self.midi_menu_current(t, input));
                let colour = if now { self.theme.accent } else { self.theme.text };
                painter.text(
                    pos2(row.left() + 8.0, row.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::proportional(11.0),
                    colour,
                );
            }
        }
    }
}
