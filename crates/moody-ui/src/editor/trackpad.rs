//! The Trackpad view (the design page's `trackpad`): in the Drum grid, the trackpad drawn as
//! the pads it is cut into, their settings, and the grid beside them, narrower. While Fingers
//! play is on the trackpad is the pads (`crate::trackpad`): the Editor's track hears it
//! whether or not it is armed, records it while recording, and step input writes it. Set
//! pads gives the trackpad back: a click on a pad chooses it and the settings give it a drum.
//! The pads are kept with the drum map (`drummap.rs`), the feel in Settings › Trackpad.

use super::{EditorLayout, Target};
use crate::app::App;
use crate::drummap::DrumMap;
use crate::gestures::Kind;
use crate::gestures::editor as places;
use crate::kit::{self, State, trackpad as picture};
use crate::trackpad::{Hit, Layout};
use eframe::egui::{Align2, FontId, Painter, Pos2, Rect, pos2, vec2};
use moody_model::{ItemId, TrackId};
use serde_json::{Value, json};

pub(crate) const VIEW: &str = "trackpad.view";
pub(crate) const PLAY: &str = "trackpad.play";
pub(crate) const SET_PADS: &str = "trackpad.set_pads";
pub(crate) const LAYOUT: &str = "trackpad.layout";
pub(crate) const SET_PAD: &str = "trackpad.set_pad";

/// The picture's width at most, the settings' column, and the gaps around them: what the
/// view takes from the left of the Drum grid.
const PICTURE_W: f32 = 300.0;
const SIDE_W: f32 = 200.0;
const GAP: f32 = 14.0;
pub(crate) const COLUMN: f32 = PICTURE_W + GAP + SIDE_W + GAP;
/// The settings' rows.
const LABEL_H: f32 = 14.0;
const CHIP_H: f32 = 18.0;
/// The head's buttons: Trackpad, and with the view on Fingers play and Set pads.
pub(crate) const BUTTON_W: f32 = 70.0;
pub(crate) const PLAY_W: f32 = 84.0;
pub(crate) const SET_W: f32 = 66.0;

/// The view as it stands.
#[derive(Default)]
pub(crate) struct TrackpadView {
    /// Shown in the Drum grid.
    pub on: bool,
    /// Set pads: the trackpad is given back; else Fingers play.
    pub setting: bool,
    /// The pad chosen in Set pads.
    pub chosen: usize,
    /// The hits still lit: pad, velocity, when (the window's time).
    flashes: Vec<(usize, u8, f64)>,
    /// The last hit, which the settings say.
    last: Option<Hit>,
    /// The track the engine was told the trackpad plays.
    playing: Option<TrackId>,
}

/// Where the view's parts are.
#[derive(Clone, Debug)]
pub struct TrackpadLayout {
    /// The trackpad, in its own shape; its pads, nearest row first.
    pub picture: Rect,
    pub cols: usize,
    pub pads: Vec<Rect>,
    pub side: Rect,
    pub layouts: Vec<(Layout, Rect)>,
    /// Step input: Off and On.
    pub step: [Rect; 2],
    /// In Set pads: what the chosen pad can play, the map's rows and Nothing (None).
    pub drums: Vec<(Option<u8>, Rect)>,
    /// What the view says under the settings.
    pub words: Rect,
}

impl TrackpadLayout {
    pub fn layout(&self, layout: Layout) -> Rect {
        self.layouts.iter().find(|(l, _)| *l == layout).map(|(_, r)| *r).expect("every layout has its chip")
    }

    pub fn drum(&self, pitch: Option<u8>) -> Option<Rect> {
        self.drums.iter().find(|(p, _)| *p == pitch).map(|(_, r)| *r)
    }
}

fn chip_w(text: &str) -> f32 {
    (text.chars().count() as f32 * 5.9 + 14.0).ceil()
}

impl App {
    /// The item the Trackpad view is on, its track and its map, while the Editor shows it.
    fn trackpad_shown(&self) -> Option<(ItemId, TrackId, DrumMap)> {
        if !self.editor.trackpad.on || !self.editor_shown() || self.follow_part().is_some() {
            return None;
        }
        let Target::Midi(item) = self.editor_target() else { return None };
        let map = self.drum_map_of(item)?.clone();
        Some((item, self.session.project().item(item)?.track.id, map))
    }

    /// Whether the trackpad is the pads now: the view is shown at Fingers play.
    pub fn trackpad_plays(&self) -> bool {
        !self.editor.trackpad.setting && self.trackpad_shown().is_some()
    }

    /// Fingers on the trackpad now.
    pub fn trackpad_fingers(&self) -> usize {
        self.trackpad.pads().down()
    }

    /// For the tests: a frame of fingers on the trackpad at `secs`, as the framework would
    /// give it: (id, x, y, size), x and y 0 to 1 from the near left corner.
    pub fn touch_trackpad(&mut self, secs: f64, fingers: &[(u64, f32, f32, f32)]) {
        let contacts: Vec<crate::trackpad::Contact> =
            fingers.iter().map(|(id, x, y, size)| crate::trackpad::Contact { id: *id, x: *x, y: *y, size: *size }).collect();
        self.trackpad.pads().frame(secs, None, &contacts);
    }

    /// Each frame, before the pointer is read: the trackpad plays while the view is at
    /// Fingers play and the window is in front, and the pads follow the map. Whether a
    /// click or a scroll now is the trackpad's.
    pub(crate) fn trackpad_frame(&mut self, focused: bool, now: f64) -> bool {
        let shown = self.trackpad_shown();
        // Moody leaving the front gives the trackpad back.
        if shown.is_some() && !focused && !self.editor.trackpad.setting {
            self.editor.trackpad.setting = true;
        }
        let plays = shown.as_ref().filter(|_| !self.editor.trackpad.setting);
        let track = plays.map(|(_, track, _)| *track);
        if self.editor.trackpad.playing != track {
            self.editor.trackpad.playing = track;
            if track.is_some() {
                self.midi_open = true;
                self.trackpad.connect(self.engine.trackpad_in());
                self.trackpad.start();
            }
            self.engine.set_trackpad(track);
        }
        let hold = track.is_some() && self.settings.text("trackpad_hold_pointer") == "on";
        self.trackpad.hold_pointer(hold);
        let channel = plays.map_or(0, |(item, _, _)| self.writing_channel(*item).saturating_sub(1));
        let listen = self.settings.num("trackpad_listen_ms") / 1000.0;
        let (busy, hits) = {
            let mut pads = self.trackpad.pads();
            pads.playing = track.is_some();
            if !pads.playing {
                pads.frame(now, None, &[]);
            }
            if let Some((_, _, map)) = plays {
                pads.layout = map.pad_layout();
                pads.pitches = map.pad_pitches(pads.layout);
            }
            (pads.channel, pads.listen) = (channel, listen);
            (pads.busy(), pads.take_hits())
        };
        let view = &mut self.editor.trackpad;
        view.flashes.retain(|(_, _, at)| now - at < 0.25);
        for hit in hits {
            view.flashes.push((hit.pad, hit.vel, now));
            view.last = Some(hit);
        }
        busy
    }

    /// Where the view's parts are, in the Editor's body left of the grid.
    pub(super) fn trackpad_layout_in(&self, body: Rect, map: &DrumMap) -> TrackpadLayout {
        let layout = map.pad_layout();
        let (cols, rows) = layout.grid();
        let w = PICTURE_W.min((body.height() - picture::WORDS_H - 8.0) * picture::ASPECT).max(80.0);
        let h = w / picture::ASPECT;
        let top = body.top() + ((body.height() - h - picture::WORDS_H) * 0.5).max(4.0);
        let pic = Rect::from_min_size(pos2(body.left() + 4.0 + (PICTURE_W - w) * 0.5, top), vec2(w, h));
        let pads = (0..cols * rows).map(|n| picture::cell(pic, cols, rows, n)).collect();
        let side =
            Rect::from_min_max(pos2(body.left() + PICTURE_W + GAP, body.top()), pos2(body.left() + COLUMN - GAP, body.bottom()));
        let mut y = side.top() + LABEL_H;
        let mut x = side.left();
        let mut layouts = Vec::new();
        for l in Layout::ALL {
            let w = chip_w(l.name());
            layouts.push((l, Rect::from_min_size(pos2(x, y), vec2(w, CHIP_H))));
            x += w + 3.0;
        }
        y += CHIP_H + 8.0 + LABEL_H;
        let step = [
            Rect::from_min_size(pos2(side.left(), y), vec2(36.0, CHIP_H)),
            Rect::from_min_size(pos2(side.left() + 39.0, y), vec2(36.0, CHIP_H)),
        ];
        y += CHIP_H + 8.0 + LABEL_H;
        let mut drums = Vec::new();
        if self.editor.trackpad.setting {
            let (mut x, mut row_y) = (side.left(), y);
            let choices = map.notes.iter().map(|(p, n)| (Some(*p), n.as_str())).chain([(None, "Nothing")]);
            for (pitch, name) in choices {
                let w = chip_w(name).min(side.width());
                if x + w > side.right() {
                    x = side.left();
                    row_y += CHIP_H + 4.0;
                }
                if row_y + CHIP_H > side.bottom() {
                    break;
                }
                drums.push((pitch, Rect::from_min_size(pos2(x, row_y), vec2(w, CHIP_H))));
                x += w + 4.0;
            }
            y = row_y + CHIP_H + 8.0;
        }
        let words = Rect::from_min_max(pos2(side.left(), y), pos2(side.right(), side.bottom()));
        TrackpadLayout { picture: pic, cols, pads, side, layouts, step, drums, words }
    }

    /// A press in the view or on its buttons. Whether it was one.
    pub(super) fn trackpad_press(&mut self, p: Pos2, layout: &EditorLayout) -> bool {
        let Some(item) = layout.item else { return false };
        if layout.trackpad_button.is_some_and(|r| r.contains(p)) {
            self.did(places::TRACKPAD_BUTTON, Kind::Click);
            self.trackpad_command(VIEW, &Value::Null);
            return true;
        }
        if layout.trackpad_play.is_some_and(|r| r.contains(p)) {
            self.did(places::TRACKPAD_MODE, Kind::Click);
            self.trackpad_command(PLAY, &Value::Null);
            return true;
        }
        if layout.trackpad_set.is_some_and(|r| r.contains(p)) {
            self.did(places::TRACKPAD_MODE, Kind::Click);
            self.trackpad_command(SET_PADS, &Value::Null);
            return true;
        }
        let Some(tp) = &layout.trackpad else { return false };
        if p.x >= layout.keys.left() || p.y < tp.side.top() {
            return false;
        }
        if let Some(n) = tp.pads.iter().position(|r| r.contains(p)) {
            self.did(places::TRACKPAD_PAD, Kind::Click);
            self.editor.trackpad.chosen = n;
            let map = self.drum_map_of(item).cloned();
            if let Some(pitch) = map.and_then(|m| m.pad_pitches(m.pad_layout()).get(n).copied().flatten()) {
                let ch = self.writing_channel(item).saturating_sub(1);
                self.hear_note(item, pitch, 100, ch, 0.25);
            }
            return true;
        }
        if let Some((l, _)) = tp.layouts.iter().find(|(_, r)| r.contains(p)) {
            self.did(places::TRACKPAD_CHOICE, Kind::Click);
            self.trackpad_command(LAYOUT, &json!({ "layout": l.key() }));
            return true;
        }
        if let Some(on) = tp.step.iter().position(|r| r.contains(p)) {
            self.did(places::TRACKPAD_CHOICE, Kind::Click);
            if self.stepping() != (on == 1) {
                self.toggle_step();
            }
            return true;
        }
        if let Some((pitch, _)) = tp.drums.iter().find(|(_, r)| r.contains(p)) {
            self.did(places::TRACKPAD_CHOICE, Kind::Click);
            let drum = pitch.map_or(String::new(), |p| p.to_string());
            self.trackpad_command(SET_PAD, &json!({ "pad": self.editor.trackpad.chosen + 1, "drum": drum }));
            return true;
        }
        self.did(places::TRACKPAD_REST, Kind::Click);
        true
    }

    /// Escape while the trackpad plays gives it back. Whether it did.
    pub(super) fn trackpad_escape(&mut self) -> bool {
        if !self.trackpad_plays() {
            return false;
        }
        self.editor.trackpad.setting = true;
        true
    }

    /// The `trackpad.*` actions.
    pub(crate) fn trackpad_command(&mut self, id: &str, args: &Value) {
        let shows_grid = self.editor_item().and_then(|item| self.drum_map_of(item)).is_some();
        if !shows_grid {
            self.message = "the trackpad plays the drums of the Drum grid: show a drum track's item in the Editor".into();
            return;
        }
        let view = &mut self.editor.trackpad;
        match id {
            VIEW => {
                view.on = !view.on;
                view.setting = false;
            }
            PLAY => (view.on, view.setting) = (true, false),
            SET_PADS => (view.on, view.setting) = (true, true),
            LAYOUT => {
                let key = args.get("layout").and_then(Value::as_str).unwrap_or("");
                let Some(layout) = Layout::from_key(key) else {
                    self.message = format!("“{key}” is no layout of the pads: 3c, 2x3, 2x4 or 3x4");
                    return;
                };
                view.chosen = view.chosen.min(layout.pads() - 1);
                _ = self.change_map("Choose the pads", |map| {
                    map.pads.layout = Some(layout);
                    Ok(())
                });
            }
            SET_PAD => {
                let pad = args.get("pad").and_then(Value::as_f64).unwrap_or(0.0);
                let drum = match args.get("drum") {
                    Some(Value::String(s)) => s.trim().to_string(),
                    Some(Value::Number(n)) => n.to_string(),
                    _ => String::new(),
                };
                _ = self.change_map("Set a pad", |map| {
                    let layout = map.pad_layout();
                    if pad < 1.0 || pad.fract() != 0.0 || pad as usize > layout.pads() {
                        return Err(format!("a pad of {} is 1 to {}", layout.name(), layout.pads()));
                    }
                    let pitch = if drum.is_empty() || drum.eq_ignore_ascii_case("nothing") {
                        None
                    } else {
                        let by_pitch = super::maps::parse_pitch(&drum).filter(|p| map.name_of(*p).is_some());
                        let by_name = map.notes.iter().find(|(_, n)| n.eq_ignore_ascii_case(&drum)).map(|(p, _)| *p);
                        Some(by_pitch.or(by_name).ok_or_else(|| format!("the drum map has no row “{drum}”"))?)
                    };
                    map.set_pad(layout, pad as usize - 1, pitch);
                    Ok(())
                });
            }
            _ => {}
        }
    }

    /// The view: the picture of the pads and the settings beside it.
    pub(super) fn draw_trackpad(&self, painter: &Painter, layout: &EditorLayout, hover: Option<Pos2>) {
        let (Some(tp), Some(item)) = (&layout.trackpad, layout.item) else { return };
        let Some(map) = self.drum_map_of(item) else { return };
        let Some(placed) = self.session.project().item(item) else { return };
        let t = &self.theme;
        let view = &self.editor.trackpad;
        let now = painter.ctx().input(|i| i.time);
        let n = self.session.project().tracks.iter().position(|x| x.id == placed.track.id).unwrap_or(0);
        let [r, g, b] = t.own_or_palette(placed.track.props.colour, n);
        let accent = eframe::egui::Color32::from_rgb(r, g, b);
        let pitches = map.pad_pitches(map.pad_layout());
        let pads: Vec<picture::Pad> = pitches
            .iter()
            .enumerate()
            .map(|(k, p)| picture::Pad {
                name: p.and_then(|p| map.name_of(p)),
                lit: view
                    .flashes
                    .iter()
                    .filter(|(pad, _, _)| *pad == k)
                    .map(|(_, v, at)| picture::flash(*v, now - at))
                    .fold(0.0, f32::max),
                chosen: view.setting && view.chosen == k,
            })
            .collect();
        let words = if view.setting {
            "Set pads: click a pad, then choose its drum"
        } else {
            "The edge nearest you · Esc gives the trackpad back"
        };
        picture::pads(painter, t, tp.picture, tp.cols, &pads, accent, words);
        if !view.flashes.is_empty() {
            painter.ctx().request_repaint();
        }

        let side = tp.side;
        let label = |r: Rect, text: &str| {
            painter.text(
                pos2(side.left(), r.top() - 3.0),
                Align2::LEFT_BOTTOM,
                text.to_uppercase(),
                FontId::proportional(9.0),
                t.faint,
            )
        };
        let state = |r: Rect| State::at(r, hover, false);
        let chips = |rects: &[Rect], names: &[&str], on: &dyn Fn(usize) -> bool| {
            if let (Some(first), Some(last)) = (rects.first(), rects.last()) {
                kit::button::group(painter, t, *first, *last);
            }
            for (k, (r, name)) in rects.iter().zip(names).enumerate() {
                kit::button::grouped(painter, t, *r, name, state(*r), on(k));
            }
        };
        let chosen_layout = map.pad_layout();
        label(tp.layouts[0].1, "Pads");
        let rects: Vec<Rect> = tp.layouts.iter().map(|(_, r)| *r).collect();
        let names: Vec<&str> = tp.layouts.iter().map(|(l, _)| l.name()).collect();
        chips(&rects, &names, &|k| tp.layouts[k].0 == chosen_layout);
        label(tp.step[0], "Step input");
        chips(&tp.step, &["Off", "On"], &|k| self.stepping() == (k == 1));
        let small = FontId::proportional(10.0);
        let mut y = tp.words.top();
        if view.setting {
            let chosen = pitches.get(view.chosen).copied().flatten();
            if let Some((_, first)) = tp.drums.first() {
                label(*first, &format!("Pad {} plays", view.chosen + 1));
            }
            for (pitch, r) in &tp.drums {
                let name = pitch.and_then(|p| map.name_of(p)).unwrap_or("Nothing");
                kit::button::text(painter, t, *r, name, state(*r), *pitch == chosen);
            }
        } else {
            let says = match view.last {
                Some(hit) => format!(
                    "{}, {}. Put a finger down: the pad under it plays, as loud as the finger lands.",
                    hit.pitch.and_then(|p| map.name_of(p)).unwrap_or("Nothing"),
                    hit.vel
                ),
                None => "Put a finger down: the pad under it plays, as loud as the finger lands.".into(),
            };
            let galley = painter.layout(says, small.clone(), t.dim, side.width() - 4.0);
            let h = galley.size().y;
            painter.galley(pos2(side.left(), y), galley, t.dim);
            y += h + 8.0;
        }
        let trouble = self.trackpad.pads().trouble.clone();
        let note = trouble.unwrap_or_else(|| {
            format!("Kept with the drum map “{}”: the same kit has the same pads in every project. Soft to loud: Settings › Trackpad.", map.name)
        });
        let galley = painter.layout(note, FontId::proportional(9.5), t.faint, side.width() - 4.0);
        if y + galley.size().y <= side.bottom() && !view.setting {
            painter.galley(pos2(side.left(), y), galley, t.faint);
        }
    }

    /// The status line's words while the trackpad plays.
    pub(crate) fn trackpad_status(&self) -> Option<String> {
        let (item, _, _) = self.trackpad_shown().filter(|_| !self.editor.trackpad.setting)?;
        let name = self.session.project().item(item)?.track.props.name.clone();
        Some(format!("The trackpad plays {name} · Esc gives it back"))
    }
}
