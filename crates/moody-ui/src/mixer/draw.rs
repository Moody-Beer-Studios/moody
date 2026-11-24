//! Drawing the mixer: nothing here changes any state.

use super::*;

impl App {
    pub(super) fn draw_mixer(&self, painter: &Painter, layout: &MixerLayout) {
        let t = &self.theme;
        let zone = layout.zone;
        crate::panel::draw_ground(painter, t, zone, self.zone.grip.held());
        for (r, (shows, text)) in layout.shows.iter().zip([(Shows::Shown, "Shown"), (Shows::Path, "Path")]) {
            crate::panel::small_button(painter, t, *r, text, self.mixer.shows == shows);
        }
        // What the line says: whose path it is.
        if self.mixer.shows == Shows::Path {
            let project = self.session.project();
            let names: Vec<&str> = project
                .tracks_flat()
                .into_iter()
                .filter(|(track, _)| self.mixer.path.contains(&track.id))
                .map(|(track, _)| track.props.name.as_str())
                .collect();
            let says = match names.as_slice() {
                [] => "Select a track to see what its sound goes through".to_string(),
                [one] => format!("of {one}"),
                [one, more @ ..] => format!("of {one} and {} more", more.len()),
            };
            let from = layout.shows[1].right() + 10.0;
            let galley =
                crate::scroll::fitted(painter, &says, FontId::proportional(11.0), t.dim, layout.window.left() - 8.0 - from);
            painter.galley(pos2(from, layout.line.center().y - galley.size().y * 0.5), galley, t.dim);
        }
        let out = self.out.of(Lower::Mixer).is_some();
        crate::panel::draw_line_ends(painter, t, layout.close, self.mixer.pointed.map(|(p, _)| p), out);
        let area = crate::scroll::view(painter, layout.area.intersect(zone), crate::scroll::Axis::Across);
        let project = self.session.project();
        let flat: Vec<(&Track, usize)> = project.tracks_flat();
        let colour_of = |n: usize, track: &Track| track.props.colour.map_or(t.tracks[n % t.tracks.len()], |c| [c.0, c.1, c.2]);
        for (folder, rect) in &layout.groups {
            let Some(n) = flat.iter().position(|(track, _)| track.id == *folder) else { continue };
            let colour = colour_of(n, flat[n].0);
            area.rect_filled(*rect, 6.0, tint(colour, 0.12, t.bg));
            area.rect_stroke(*rect, 6.0, Stroke::new(1.0, tint(colour, 0.35, t.bg)), StrokeKind::Inside);
        }
        for strip in &layout.strips {
            match strip.track {
                // A strip at an edge is cut by it.
                Some(_) if !strip.shown => {}
                Some(id) => {
                    let Some(n) = flat.iter().position(|(track, _)| track.id == id) else { continue };
                    self.draw_strip(&area, strip, Some(flat[n].0), colour_of(n, flat[n].0));
                }
                None => {
                    // What scrolls ends at a line; the column and the master stand past it.
                    let edge = layout.area.right() + GAP * 1.5;
                    painter.line_segment(
                        [pos2(edge, zone.top() + GRIP_H + 4.0), pos2(edge, zone.bottom() - 6.0)],
                        Stroke::new(1.0, t.line),
                    );
                    let accent = [t.text.r(), t.text.g(), t.text.b()];
                    self.draw_strip(painter, strip, None, accent);
                }
            }
        }
        if self.mixer.shows == Shows::Path && layout.strips.len() == 1 {
            let words = "Path shows the strips a selected track goes through. Select a track.";
            area.text(layout.area.center(), Align2::CENTER_CENTER, words, FontId::proportional(11.0), t.dim);
        }
        self.draw_monitor(painter, &layout.monitor, matches!(self.mixer.press, MixPress::Monitor { .. }));
        if let Some(params) = &layout.params {
            self.draw_params(painter, params);
        }
        if let MixPress::Fx { moved: true, drop: Some(drop), .. } = &self.mixer.press
            && let Some(strip) = layout.strip(drop.chain)
        {
            // The end of a chain with more than fit is marked under the last row in sight.
            let y = strip.fx_area.top() + drop.place.saturating_sub(strip.fx_first).min(strip.fx.len()) as f32 * ROW_H;
            let line = [pos2(strip.fx_area.left(), y), pos2(strip.fx_area.right(), y)];
            let target = if strip.track.is_some() { &area } else { painter };
            target.line_segment(line, Stroke::new(2.0, t.accent));
        }
        // A copy says so by the pointer: "+" and the name, as a section's copy does.
        if let MixPress::Fx { fx, moved: true, copy: true, now, .. } = &self.mixer.press
            && let Some(name) = fx_title(self, *fx)
        {
            let galley = painter.layout_no_wrap(format!("+ {name}"), FontId::proportional(10.0), t.bg);
            let size = vec2(galley.size().x + 10.0, 16.0);
            // Below and right of the pointer, clear of the marker; left of it at the zone's edge.
            let left = if now.x + 12.0 + size.x <= zone.right() { now.x + 12.0 } else { now.x - 12.0 - size.x };
            let tag = Rect::from_min_size(pos2(left, (now.y + 8.0).min(zone.bottom() - size.y)), size);
            painter.rect_filled(tag, 3.0, t.accent);
            painter.galley(pos2(tag.left() + 5.0, tag.center().y - galley.size().y * 0.5), galley, t.bg);
        }
        // How far along the strips are, when they do not all fit.
        let bar = Rect::from_min_max(
            pos2(layout.area.left() + 4.0, zone.bottom() - 4.0),
            pos2(layout.area.right() - 4.0, zone.bottom() - 2.0),
        );
        crate::scroll::draw_bar(painter, t, bar, layout.area.width(), layout.content_w, layout.scroll_x);
    }

    fn draw_strip(&self, painter: &Painter, strip: &StripLayout, track: Option<&Track>, colour: [u8; 3]) {
        let t = &self.theme;
        let small = FontId::proportional(10.0);
        let body = FontId::proportional(11.0);
        let selected = track.is_some_and(|tr| self.session.view().selection.tracks.contains(&tr.id));
        // Marked by an outline: the header's fill would hide the buttons, drawn in `line`.
        painter.rect_filled(strip.rect, 4.0, t.strip);
        if selected {
            painter.rect_stroke(strip.rect, 4.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
        }
        // The thumbnail of its first EQ, outlined while that EQ is open.
        let first_eq = chain_of(self, strip.track).iter().find(|s| builtin_name(s) == Some("eq"));
        let bands = first_eq.and_then(|s| eq_bands(s).map(|b| (b, s.bypass)));
        if strip.eq.is_positive() {
            fxview::draw_eq_thumbnail(painter, t, strip.eq, bands.as_ref().map(|(b, bypass)| (&b[..], *bypass)));
        }
        if strip.eq.is_positive() && first_eq.is_some_and(|s| self.mixer.open_fx == Some(s.id)) {
            painter.rect_stroke(strip.eq, 3.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
        }
        let text_in = |r: Rect, x: f32, text: &str, font: &FontId, colour: Color32, align: Align2| {
            let galley = crate::scroll::fitted(painter, text, font.clone(), colour, r.right() - x - 2.0);
            let at = match align {
                Align2::CENTER_CENTER => pos2(r.center().x - galley.size().x * 0.5, r.center().y - galley.size().y * 0.5),
                _ => pos2(x, r.center().y - galley.size().y * 0.5),
            };
            painter.galley(at, galley, colour);
        };

        // The fx list: a switch that bypasses, and the name, dimmed when bypassed.
        let chain = chain_of(self, strip.track);
        for (id, row) in &strip.fx {
            let Some(slot) = chain.iter().find(|s| s.id == *id) else { continue };
            let open = self.mixer.open_fx == Some(*id);
            let dragged = matches!(&self.mixer.press, MixPress::Fx { fx, moved: true, .. } if fx == id);
            if open || dragged {
                painter.rect_filled(*row, 3.0, t.line);
            }
            let dot = pos2(row.left() + 6.0, row.center().y);
            match slot.bypass {
                true => painter.circle_stroke(dot, 2.5, Stroke::new(1.0, t.faint)),
                false => painter.circle_filled(dot, 3.0, t.meter),
            };
            // A slot whose fx is missing passes the sound through: marked, calmly, at the end;
            // so does one whose plug-in is still loading, with a mark that turns.
            let missing = self.why_missing(slot).is_some();
            let loading = !missing && self.plugins.is_loading(slot.id);
            let ink = if slot.bypass {
                t.faint
            } else if open {
                t.accent
            } else if missing || loading {
                t.dim
            } else {
                t.text
            };
            let name = if missing || loading { row.with_max_x(row.right() - 10.0) } else { *row };
            text_in(name, row.left() + 14.0, &slot_title(slot), &body, ink, Align2::LEFT_CENTER);
            if loading {
                let mark = pos2(row.right() - 4.0, row.center().y);
                // The missing mark's ring, faint, with a quarter of it in the name's ink going
                // round, slowly.
                painter.circle_stroke(mark, 4.0, Stroke::new(1.0, t.faint));
                let turn = painter.ctx().input(|i| i.time) * std::f64::consts::TAU * 0.8;
                let arc = (0..=8).map(|k| {
                    let a = (turn + k as f64 * 0.2) as f32;
                    mark + vec2(a.cos(), a.sin()) * 4.0
                });
                painter.add(egui::Shape::line(arc.collect(), Stroke::new(1.2, t.dim)));
            }
            if missing {
                let mark = pos2(row.right() - 4.0, row.center().y);
                // In the meters' warning colour: worth seeing, not an alarm.
                painter.circle_stroke(mark, 4.0, Stroke::new(1.0, t.meter_hot));
                painter.line_segment([mark - vec2(0.0, 2.0), mark + vec2(0.0, 0.5)], Stroke::new(1.2, t.meter_hot));
                painter.circle_filled(mark + vec2(0.0, 2.0), 0.6, t.meter_hot);
            }
        }
        text_in(strip.fx_add, strip.fx_add.left(), "+", &body, t.faint, Align2::CENTER_CENTER);
        // More slots than fit: how many are out of sight, and where the list is scrolled.
        if strip.fx_hidden > 0 {
            let more = format!("{} more", strip.fx_hidden);
            painter.text(
                pos2(strip.fx_add.right() - 1.0, strip.fx_add.center().y),
                Align2::RIGHT_CENTER,
                more,
                small.clone(),
                t.faint,
            );
            let (shown, all) = (strip.fx.len() as f32, (strip.fx.len() + strip.fx_hidden) as f32);
            let track = Rect::from_min_max(
                pos2(strip.fx_area.right() + 1.0, strip.fx_area.top()),
                pos2(strip.fx_area.right() + 2.5, strip.fx_add.top()),
            );
            let from = track.top() + track.height() * strip.fx_first as f32 / all;
            let thumb = Rect::from_min_max(pos2(track.left(), from), pos2(track.right(), from + track.height() * shown / all));
            painter.rect_filled(thumb, 1.0, t.faint);
        }
        let rule = strip.fx_area.bottom() + 2.0;
        painter.line_segment([pos2(strip.fx_area.left(), rule), pos2(strip.fx_area.right(), rule)], Stroke::new(1.0, t.line));

        // The sends: where to, and how loud, with a line for the level.
        let project = self.session.project();
        for (id, row) in &strip.sends {
            let Some(send) = track.and_then(|tr| tr.props.sends.iter().find(|s| s.id == *id)) else { continue };
            let to = project.track(send.to).map_or("?".to_string(), |tr| tr.props.name.clone());
            let ink = if send.mute { t.faint } else { t.text };
            let owner = track.map(|t| AutoOwner::Track(t.id));
            let automated = owner.and_then(|o| self.automated_value(o, &AutoTarget::Send { send: send.id }));
            let gain_db = automated.unwrap_or(send.gain_db);
            let level = db_text(gain_db);
            let level_w = painter.layout_no_wrap(level.clone(), small.clone(), ink).size().x;
            let name_room = Rect::from_min_max(row.min, pos2(row.right() - level_w - 4.0, row.bottom()));
            text_in(name_room, row.left() + 2.0, &to, &small, ink, Align2::LEFT_CENTER);
            // A send taken before the fader says so in the accent.
            let level_ink = if send.mute {
                t.faint
            } else if send.pre {
                t.accent
            } else {
                t.dim
            };
            let bar_ink = if send.pre && !send.mute { t.accent } else { t.faint };
            painter.text(pos2(row.right() - 1.0, row.center().y), Align2::RIGHT_CENTER, level, small.clone(), level_ink);
            let y = row.bottom() - 1.5;
            let until = row.left() + row.width() * fader_pos(gain_db) as f32;
            painter.line_segment([pos2(row.left(), y), pos2(row.right(), y)], Stroke::new(1.0, t.meter_back));
            painter.line_segment([pos2(row.left(), y), pos2(until, y)], Stroke::new(1.0, bar_ink));
        }
        // Folded in a short zone: how many there are, dimmed when they are all muted.
        if let (Some(line), Some(track)) = (strip.sends_summary, track) {
            let n = track.props.sends.len();
            let ink = if track.props.sends.iter().all(|s| s.mute) { t.faint } else { t.dim };
            let text = format!("{n} send{}", if n == 1 { "" } else { "s" });
            text_in(line, line.left() + 2.0, &text, &small, ink, Align2::LEFT_CENTER);
        }
        if let Some(add) = strip.send_add {
            text_in(add, add.left(), "+", &body, t.faint, Align2::CENTER_CENTER);
        }

        // Where it goes: in the record colour when the device does not have those outputs.
        let (to, missing) = self.output_label(track);
        let routed = track.is_some_and(|tr| tr.props.output.is_some());
        let ink = if missing {
            t.armed
        } else if routed {
            t.accent
        } else {
            t.dim
        };
        text_in(strip.output, strip.output.left() + 2.0, &to, &small, ink, Align2::LEFT_CENTER);
        // Mono is drawn in the text's colour; stereo, what most tracks are, stays quiet.
        if let (Some(format), Some(track)) = (strip.format, track) {
            let mono = track.props.format == ChannelFormat::Mono;
            // As on a header: one circle, or two through each other.
            let (apart, ink) = if mono { (0.0, t.text) } else { (2.5, t.faint) };
            for side in [-apart, apart] {
                painter.circle_stroke(format.center() + egui::vec2(side, 0.0), 4.0, Stroke::new(1.0, ink));
            }
        }

        if let (Some(pan), Some(track)) = (strip.pan, track) {
            // The groove, lit from the middle to where the track stands, and the position
            // as text beside it, where no line crosses it.
            let groove = Rect::from_min_max(pan.min, pos2(pan.right() - 28.0, pan.bottom()));
            painter.rect_filled(groove, 2.0, t.groove);
            let mid = groove.center().x;
            let pan_at = self.shown_value(AutoOwner::Track(track.id), &AutoTarget::Pan).unwrap_or(track.props.pan);
            let at = mid + (groove.width() * 0.5 - 2.0) * pan_at as f32;
            let lit = Rect::from_min_max(pos2(mid.min(at), groove.top() + 3.0), pos2(mid.max(at), groove.bottom() - 3.0));
            painter.rect_filled(lit, 0.0, t.faint);
            painter.line_segment([pos2(mid, groove.top() + 1.0), pos2(mid, groove.bottom() - 1.0)], Stroke::new(1.0, t.line));
            painter.line_segment([pos2(at, groove.top()), pos2(at, groove.bottom())], Stroke::new(2.0, t.dim));
            let ink = if pan_at == 0.0 { t.dim } else { t.text };
            painter.text(pos2(pan.right(), pan.center().y), Align2::RIGHT_CENTER, pan_text(pan_at), small.clone(), ink);
        }

        if let (Some(buttons), Some(track)) = (strip.buttons, track) {
            let p = &track.props;
            let states = [("ø", p.phase, t.accent), ("M", p.mute, t.muted), ("S", p.solo, t.solo), ("R", p.armed, t.armed)];
            // A click track records nothing: its arm button's place stays empty.
            let shown = if track.is_click() { 3 } else { 4 };
            // As in a track's header: lifted by the pointer while nothing is held.
            let (pointer, down) = self.mixer.pointed.filter(|_| matches!(self.mixer.press, MixPress::None)).unzip();
            for (button, (label, on, lit)) in buttons.into_iter().zip(states).take(shown) {
                let look = t.letter_button(State::at(button, pointer, down == Some(true)), on.then_some(lit));
                painter.rect_filled(button, 3.0, look.fill);
                painter.text(button.center(), Align2::CENTER_CENTER, label, small.clone(), look.ink);
            }
        }

        self.draw_fader(painter, strip);
        let reading = match strip.track {
            Some(id) => self.meter(id),
            None => Some(self.master_meter()),
        };
        if let Some(reading) = reading {
            // Read off the fader's scale beside it.
            draw_meter_on(painter, strip.meter, &reading, t, &crate::timeline::meter_part);
        }

        // The level, or the field it is typed into.
        let level = self.level_of(strip.track);
        match self.mixer.edit.as_ref().filter(|e| e.track == strip.track && e.param.is_none()) {
            Some(edit) => {
                painter.rect_filled(strip.level, 3.0, t.bg);
                painter.rect_stroke(strip.level, 3.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
                let font = FontId::monospace(11.0);
                edit.text.paint(
                    &painter.with_clip_rect(strip.level),
                    pos2(strip.level.left() + 4.0, strip.level.center().y),
                    font,
                    t.text,
                    t.accent,
                    t.selection(),
                );
            }
            None => {
                let text = format!("{} dB", db_text(level));
                painter.text(strip.level.center(), Align2::CENTER_CENTER, text, FontId::monospace(11.0), t.text);
            }
        }

        // The name at the foot, in the track's colour over a band of it.
        let ink = Color32::from_rgb(colour[0], colour[1], colour[2]);
        let band = Rect::from_min_max(pos2(strip.name.left(), strip.name.bottom() - 3.0), strip.name.max);
        painter.rect_filled(band, egui::CornerRadius { nw: 0, ne: 0, sw: 4, se: 4 }, ink);
        let (name, muted) = match track {
            Some(track) => (track.props.name.as_str(), track.props.mute),
            None => ("Master", false),
        };
        let words = Rect::from_min_max(strip.name.min + vec2(4.0, 0.0), pos2(strip.name.right() - 4.0, band.top()));
        text_in(words, words.left(), name, &body, if muted { t.dim } else { ink }, Align2::CENTER_CENTER);
        // In Path, why a strip that was not selected is there, in its top right corner.
        if let Some(why) = strip.why {
            let galley = painter.layout_no_wrap(why.to_uppercase(), FontId::proportional(8.5), t.accent);
            let tag = Rect::from_min_max(
                strip.rect.right_top() - vec2(galley.size().x + 8.0, 0.0),
                strip.rect.right_top() + vec2(0.0, 11.0),
            );
            painter.rect_filled(
                tag,
                egui::CornerRadius { nw: 0, ne: 4, sw: 3, se: 0 },
                tint([t.accent.r(), t.accent.g(), t.accent.b()], 0.2, t.strip),
            );
            painter.galley(pos2(tag.left() + 4.0, tag.center().y - galley.size().y * 0.5), galley, t.accent);
        }
    }

    fn draw_fader(&self, painter: &Painter, strip: &StripLayout) {
        let t = &self.theme;
        let (foot, top) = strip.travel();
        let y_of = |db: f64| foot - (foot - top) * fader_pos(db) as f32;
        let x = strip.groove_x();
        // The scale: a line per mark, and its number where there is room for it.
        // The numbers most worth reading first; one that would crowd those already there
        // gives way, so that a short fader still shows −∞, 0 and −24.
        let mut labelled: Vec<f32> = Vec::new();
        for (db, label) in [
            (FLOOR_DB, "∞"),
            (0.0, "0"),
            (-24.0, "24"),
            (-12.0, "12"),
            (6.0, "6"),
            (-6.0, "6"),
            (-18.0, "18"),
            (-40.0, "40"),
            (12.0, "12"),
            (-60.0, "60"),
        ] {
            let y = y_of(db);
            let long = if db == 0.0 { 8.0 } else { 4.0 };
            painter.line_segment([pos2(x - 13.0 - long, y), pos2(x - 13.0, y)], Stroke::new(1.0, t.faint));
            if labelled.iter().all(|other| (y - other).abs() >= 11.0) {
                painter.text(pos2(x - 22.0, y), Align2::RIGHT_CENTER, label, FontId::proportional(9.0), t.faint);
                labelled.push(y);
            }
        }
        let groove = Rect::from_min_max(pos2(x - 2.0, top), pos2(x + 2.0, foot));
        painter.rect_filled(groove, 2.0, t.groove);
        let held = matches!(self.mixer.press, MixPress::Fader { track, .. } if track == strip.track);
        let y = y_of(self.level_of(strip.track));
        let cap = Rect::from_center_size(pos2(x, y), vec2(26.0, CAP_H));
        painter.rect_filled(cap, 2.0, if held { t.accent } else { t.cap });
        painter.line_segment([pos2(cap.left() + 3.0, y), pos2(cap.right() - 3.0, y)], Stroke::new(1.0, t.groove));
    }
}
