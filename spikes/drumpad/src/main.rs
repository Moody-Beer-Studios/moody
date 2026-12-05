//! Trackpad drums: a spike. Fingers on the Mac's trackpad play drums by where they land and
//! how hard; a loop records them live, or step input writes them a sixteenth at a time.
//! See README.md for what to try.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

mod audio;
mod kit;
#[cfg(target_os = "macos")]
mod mac;
mod pattern;
mod touch;

use audio::Seq;
use eframe::egui::{self, Align2, Color32, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use kit::{Drum, Layout};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;
use touch::{Metric, Source, Velocity, pads};

const BG: Color32 = Color32::from_rgb(24, 24, 27);
const PANEL: Color32 = Color32::from_rgb(32, 32, 36);
const TEXT: Color32 = Color32::from_rgb(220, 220, 225);
const DIM: Color32 = Color32::from_rgb(130, 130, 140);
const ACCENT: Color32 = Color32::from_rgb(240, 170, 60);
const RED: Color32 = Color32::from_rgb(230, 80, 70);

fn colour(drum: Drum) -> Color32 {
    match drum {
        Drum::Kick => Color32::from_rgb(230, 90, 80),
        Drum::Snare => Color32::from_rgb(240, 170, 60),
        Drum::ClosedHat => Color32::from_rgb(90, 190, 230),
        Drum::OpenHat => Color32::from_rgb(110, 150, 240),
        Drum::Clap => Color32::from_rgb(200, 120, 230),
        Drum::TomLow => Color32::from_rgb(120, 200, 120),
        Drum::TomHigh => Color32::from_rgb(170, 220, 100),
        Drum::Crash => Color32::from_rgb(230, 220, 120),
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    // For the life of the process, shared with the audio thread.
    let seq: &'static Mutex<Seq> = Box::leak(Box::new(Mutex::new(Seq::default())));
    let (audio, sender, audio_status) = if has("--mute") {
        (None, None, "muted (--mute)".to_string())
    } else {
        match audio::start(seq, !has("--big-buffers")) {
            Ok((a, tx)) => {
                let status = a.description.clone();
                (Some(a), Some(tx), status)
            }
            Err(e) => (None, None, format!("no sound: {e}")),
        }
    };
    let folder = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join("Desktop").join("Trackpad drums");
    let app = App {
        seq,
        _audio: audio,
        audio_status,
        step: false,
        cursor: 0,
        stepped: false,
        hold: false,
        held: false,
        flash: [None; 8],
        saved: String::new(),
        mouse: has("--mouse") || !cfg!(target_os = "macos"),
        folder,
        last_hit: None,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 860.0]).with_title("Trackpad drums (Moody spike)"),
        ..Default::default()
    };
    eframe::run_native(
        "moody-drumpad-spike",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
            touch::connect(sender, cc.egui_ctx.clone());
            #[cfg(target_os = "macos")]
            mac::install();
            Ok(Box::new(app))
        }),
    )
}

struct App {
    seq: &'static Mutex<Seq>,
    _audio: Option<audio::Audio>,
    audio_status: String,
    /// Step input: each touch (or chord) writes the step under the cursor; lifting every
    /// finger moves on.
    step: bool,
    cursor: usize,
    stepped: bool,
    hold: bool,
    held: bool,
    flash: [Option<(Instant, f32)>; 8],
    saved: String,
    mouse: bool,
    folder: PathBuf,
    last_hit: Option<Instant>,
}

impl App {
    fn seq(&self) -> std::sync::MutexGuard<'static, Seq> {
        self.seq.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        pads().focused = focused;
        #[cfg(target_os = "macos")]
        if self.held != (self.hold && focused) {
            self.held = self.hold && focused;
            mac::hold_pointer(self.held);
        }
        touch::tick();
        self.take_hits();
        self.keys(&ctx);
        ctx.request_repaint_after(std::time::Duration::from_millis(16));

        egui::Panel::top("settings").frame(egui::Frame::new().fill(PANEL).inner_margin(8.0)).show(ui, |ui| self.settings(ui));
        egui::Panel::bottom("loop").frame(egui::Frame::new().fill(PANEL).inner_margin(8.0)).show(ui, |ui| self.loop_panel(ui));
        egui::Panel::right("seen")
            .exact_size(360.0)
            .frame(egui::Frame::new().fill(PANEL).inner_margin(8.0))
            .show(ui, |ui| egui::ScrollArea::vertical().show(ui, |ui| self.seen(ui)));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(16.0)).show(ui, |ui| self.trackpad(ui));
    }

    fn take_hits(&mut self) {
        let (hits, touching) = {
            let mut p = pads();
            (std::mem::take(&mut p.fresh), p.touching())
        };
        for hit in &hits {
            self.flash[hit.drum.index()] = Some((Instant::now(), hit.velocity));
            self.last_hit = Some(Instant::now());
        }
        if self.step {
            if !hits.is_empty() {
                let cursor = self.cursor;
                let mut seq = self.seq();
                for hit in &hits {
                    seq.pattern.set(cursor, hit.drum, hit.velocity);
                }
                self.stepped = true;
            }
            if self.stepped && touching == 0 {
                self.stepped = false;
                self.advance(1);
            }
        }
    }

    fn advance(&mut self, by: isize) {
        let len = self.seq().pattern.len() as isize;
        self.cursor = (self.cursor as isize + by).rem_euclid(len) as usize;
    }

    fn keys(&mut self, ctx: &egui::Context) {
        let (keys, mods): (Vec<Key>, egui::Modifiers) = ctx.input(|i| {
            let keys = i
                .events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key { key, pressed: true, repeat: false, .. } => Some(*key),
                    _ => None,
                })
                .collect();
            (keys, i.modifiers)
        });
        for key in keys {
            match key {
                Key::Space => self.play(),
                Key::R => self.record(),
                Key::T => self.toggle_step(),
                Key::ArrowRight => self.advance(1),
                Key::ArrowLeft => self.advance(-1),
                Key::Backspace | Key::Delete if self.step => {
                    let cursor = self.cursor;
                    self.seq().pattern.clear_step(cursor);
                }
                Key::C if !mods.command => self.seq().pattern.notes.clear(),
                Key::S if mods.command => self.save(),
                Key::H => self.hold = !self.hold,
                Key::Escape => self.hold = false,
                Key::F => {
                    let mut p = pads();
                    p.settings.flip_y = !p.settings.flip_y;
                }
                Key::Num1 => pads().settings.source = Source::Private,
                Key::Num2 => pads().settings.source = Source::AppKit,
                Key::M => {
                    let mut seq = self.seq();
                    seq.metronome = !seq.metronome;
                }
                Key::Q => {
                    let mut seq = self.seq();
                    seq.quantize = !seq.quantize;
                }
                _ => {}
            }
        }
    }

    fn play(&mut self) {
        let mut seq = self.seq();
        seq.playing = !seq.playing;
        if seq.playing {
            seq.rewind = true;
        } else {
            seq.recording = false;
        }
    }

    fn record(&mut self) {
        self.step = false;
        let mut seq = self.seq();
        seq.recording = !seq.recording;
        if seq.recording && !seq.playing {
            (seq.playing, seq.rewind) = (true, true);
        }
    }

    fn toggle_step(&mut self) {
        self.step = !self.step;
        self.stepped = false;
        self.seq().recording = false;
    }

    fn save(&mut self) {
        let (pattern, bpm) = {
            let seq = self.seq();
            (seq.pattern.clone(), seq.bpm)
        };
        self.saved = match pattern.save(bpm, &self.folder) {
            Ok(path) => format!("saved {}", path.display()),
            Err(e) => format!("could not save: {e}"),
        };
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        let mut s = pads().settings.clone();
        let before = format!("{s:?}");
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Touches from").color(DIM));
            ui.selectable_value(&mut s.source, Source::Private, "1 private framework");
            ui.selectable_value(&mut s.source, Source::AppKit, "2 AppKit (public)");
            ui.separator();
            ui.label(egui::RichText::new("Loudness from").color(DIM));
            let name = |v: Velocity| match v {
                Velocity::Fixed => "fixed".to_string(),
                Velocity::Contact(m) => format!("contact {}", m.name()),
                Velocity::Click => "click pressure".to_string(),
            };
            egui::ComboBox::from_id_salt("velocity").selected_text(name(s.velocity)).show_ui(ui, |ui| {
                ui.selectable_value(&mut s.velocity, Velocity::Fixed, name(Velocity::Fixed));
                for m in Metric::ALL {
                    ui.selectable_value(&mut s.velocity, Velocity::Contact(m), name(Velocity::Contact(m)));
                }
                ui.selectable_value(&mut s.velocity, Velocity::Click, name(Velocity::Click));
            });
            if s.velocity != Velocity::Fixed {
                ui.add(egui::Slider::new(&mut s.window_ms, 0.0..=40.0).text("ms watched").max_decimals(0));
            }
            if s.velocity == Velocity::Fixed {
                ui.add(egui::Slider::new(&mut s.fixed, 0.1..=1.0).text("loudness"));
            }
            if matches!(s.velocity, Velocity::Contact(_)) {
                ui.add(egui::Slider::new(&mut s.curve, 0.3..=3.0).text("curve"));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Pads (the edge nearest you at the bottom)").color(DIM));
            ui.selectable_value(&mut s.layout, Layout::Eight, Layout::Eight.name());
            ui.selectable_value(&mut s.layout, Layout::Three, Layout::Three.name());
            ui.separator();
            ui.checkbox(&mut s.flip_y, "F flip near/far");
            ui.checkbox(&mut self.hold, "H hold the pointer still (Esc lets go)");
            if self.mouse {
                ui.label(egui::RichText::new("mouse clicks play pads").color(DIM));
            }
        });
        if format!("{s:?}") != before {
            let mut p = pads();
            if s.velocity != p.settings.velocity {
                p.peaks.clear();
            }
            p.settings = s;
        }
    }

    fn seen(&mut self, ui: &mut egui::Ui) {
        let p = pads();
        let h = |ui: &mut egui::Ui, t: &str| ui.label(egui::RichText::new(t).color(ACCENT).strong());
        h(ui, "What macOS reports");
        let frames = |s| p.frames.get(&s).copied().unwrap_or(0);
        ui.label(format!("private framework: {} frames", frames(Source::Private)));
        #[cfg(target_os = "macos")]
        {
            use std::sync::atomic::Ordering;
            ui.label(format!(
                "AppKit: {} gesture events ({} with touches), {} pressure events",
                mac::GESTURE_EVENTS.load(Ordering::Relaxed),
                frames(Source::AppKit),
                mac::PRESSURE_EVENTS.load(Ordering::Relaxed)
            ));
        }
        ui.label(format!("pressure now: stage {}, {:.2}   clicks: {}", p.pressure.0, p.pressure.1, p.clicks));
        ui.label(format!("sound: {}", self.audio_status));
        if !p.focused {
            ui.label(egui::RichText::new("the window is not in front: touches are ignored").color(RED));
        }
        for n in &p.notes {
            ui.label(egui::RichText::new(n).color(DIM));
        }
        ui.add_space(8.0);
        h(ui, "Fingers down");
        let mut fingers: Vec<_> = p.fingers.values().collect();
        fingers.sort_by_key(|f| f.began);
        if fingers.is_empty() {
            ui.label(egui::RichText::new("none").color(DIM));
        }
        for f in fingers {
            let mut line = format!("{:<8} x {:.2} y {:.2}", f.drum.name(), f.x, f.y);
            if let Some(m) = f.metrics {
                line += &format!(
                    "\nsize {:.3}  pressure {:.3}  density {:.3}\nmajor {:.2}  minor {:.2}",
                    m.size, m.pressure, m.density, m.major, m.minor
                );
            }
            ui.label(egui::RichText::new(line).monospace().size(11.0));
        }
        if let Velocity::Contact(m) = p.settings.velocity {
            ui.add_space(8.0);
            h(ui, &format!("Range of {} (soft .. loud)", m.name()));
            ui.label(format!(
                "{:.3} .. {:.3}  {}",
                p.settings.lo,
                p.settings.hi,
                if p.settings.auto { "learnt from the last 32 hits" } else { "set by hand" }
            ));
            drop(p);
            let mut p = pads();
            ui.checkbox(&mut p.settings.auto, "learn from the hits");
            if !p.settings.auto {
                let top = (p.settings.hi * 2.0).max(1.0);
                ui.add(egui::Slider::new(&mut p.settings.lo, 0.0..=top).text("soft"));
                ui.add(egui::Slider::new(&mut p.settings.hi, 0.0..=top).text("loud"));
            }
            drop(p);
            return self.hits(ui);
        }
        drop(p);
        self.hits(ui);
    }

    fn hits(&self, ui: &mut egui::Ui) {
        let p = pads();
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Last hits").color(ACCENT).strong());
        for l in p.log.iter().rev().take(16) {
            let raw = l.raw.map(|r| format!("  raw {r:.3}")).unwrap_or_default();
            let text = format!("{:<8} {:>3}{raw}  {}", l.drum.name(), (l.velocity * 127.0).round(), l.how);
            ui.label(egui::RichText::new(text).monospace().size(11.0).color(colour(l.drum)));
        }
    }

    /// The trackpad as the fingers see it: the pads, lit when hit, and the fingers on it.
    fn trackpad(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_rect_before_wrap();
        let aspect = 1.6;
        let w = avail.width().min(avail.height() * aspect);
        let rect = Rect::from_center_size(avail.center(), vec2(w, w / aspect));
        let resp = ui.allocate_rect(rect, Sense::click());
        let painter = ui.painter_at(rect.expand(4.0));
        let layout = pads().settings.layout;
        painter.rect_filled(rect, 18.0, Color32::from_rgb(40, 40, 46));
        let (cols, rows) = layout.grid();
        let cell = vec2(rect.width() / cols as f32, rect.height() / rows as f32);
        let to_screen = |x: f32, y: f32| pos2(rect.left() + x * rect.width(), rect.bottom() - y * rect.height());
        for col in 0..cols {
            for row in 0..rows {
                let drum = layout.drum(col, row);
                let min = pos2(rect.left() + col as f32 * cell.x, rect.bottom() - (row + 1) as f32 * cell.y);
                let r = Rect::from_min_size(min, cell).shrink(6.0);
                let lit = self.flash[drum.index()]
                    .map(|(at, v)| (1.0 - at.elapsed().as_secs_f32() / 0.25).max(0.0) * (0.3 + 0.7 * v))
                    .unwrap_or(0.0);
                let base = colour(drum);
                let fill = base.gamma_multiply(0.18 + 0.8 * lit);
                painter.rect_filled(r, 12.0, fill);
                painter.rect_stroke(r, 12.0, Stroke::new(1.0, base.gamma_multiply(0.6)), StrokeKind::Inside);
                painter.text(r.center(), Align2::CENTER_CENTER, drum.name(), FontId::proportional(22.0), TEXT);
            }
        }
        let fingers: Vec<_> = pads().fingers.values().copied().collect();
        for f in fingers {
            let r = f.metrics.map(|m| (10.0 + m.size * 12.0).clamp(8.0, 60.0)).unwrap_or(14.0);
            let c = if f.source == Source::Private { Color32::WHITE } else { ACCENT };
            painter.circle(to_screen(f.x, f.y), r, c.gamma_multiply(0.35), Stroke::new(2.0, c));
        }
        if self.mouse
            && resp.clicked()
            && let Some(p) = resp.interact_pointer_pos()
        {
            let (x, y) = ((p.x - rect.left()) / rect.width(), (rect.bottom() - p.y) / rect.height());
            touch::tap(layout.at(x, y));
        }
    }

    fn loop_panel(&mut self, ui: &mut egui::Ui) {
        let step = self.step;
        let cursor = self.cursor;
        let mut seq = self.seq();
        let mut save = false;
        ui.horizontal(|ui| {
            let label = if seq.playing { "Space stop" } else { "Space play" };
            if ui.button(label).clicked() {
                seq.playing = !seq.playing;
                seq.rewind |= seq.playing;
                seq.recording &= seq.playing;
            }
            let rec = egui::RichText::new("R record").color(if seq.recording { RED } else { TEXT });
            if ui.button(rec).clicked() {
                seq.recording = !seq.recording;
                if seq.recording && !seq.playing {
                    (seq.playing, seq.rewind) = (true, true);
                }
                self.step = false;
            }
            let st = egui::RichText::new("T step input").color(if step { ACCENT } else { TEXT });
            if ui.button(st).clicked() {
                self.step = !self.step;
                self.stepped = false;
                seq.recording = false;
            }
            ui.checkbox(&mut seq.metronome, "M metronome");
            ui.checkbox(&mut seq.quantize, "Q quantise");
            ui.add(egui::DragValue::new(&mut seq.bpm).range(40.0..=240.0).suffix(" bpm"));
            for bars in [1, 2, 4] {
                if ui
                    .selectable_label(seq.pattern.bars == bars, format!("{bars} bar{}", if bars > 1 { "s" } else { "" }))
                    .clicked()
                {
                    seq.pattern.bars = bars;
                    let len = seq.pattern.len() as f64;
                    seq.pattern.notes.retain(|n| n.pos < len);
                    self.cursor = self.cursor.min(len as usize - 1);
                }
            }
            if ui.button("C clear").clicked() {
                seq.pattern.notes.clear();
            }
            save = ui.button("Cmd-S save .mid").clicked();
            ui.label(egui::RichText::new(&self.saved).color(DIM));
        });
        ui.add_space(6.0);
        // The grid: a row per drum, a column per sixteenth.
        let len = seq.pattern.len();
        let label_w = 70.0;
        let row_h = 18.0;
        let width = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(width, row_h * Drum::ROWS.len() as f32), Sense::click());
        let painter = ui.painter_at(rect);
        let col_w = (width - label_w) / len as f32;
        let cell = |row: usize, col: f64| Pos2::new(rect.left() + label_w + col as f32 * col_w, rect.top() + row as f32 * row_h);
        for (row, drum) in Drum::ROWS.iter().enumerate() {
            painter.text(
                pos2(rect.left(), cell(row, 0.0).y + row_h / 2.0),
                Align2::LEFT_CENTER,
                drum.name(),
                FontId::proportional(11.0),
                DIM,
            );
            for col in 0..len {
                let shade = if (col / 4) % 2 == 0 { 38 } else { 46 };
                let r = Rect::from_min_size(cell(row, col as f64), vec2(col_w, row_h)).shrink(1.0);
                painter.rect_filled(r, 2.0, Color32::from_gray(shade));
            }
        }
        for n in &seq.pattern.notes {
            let row = Drum::ROWS.iter().position(|d| *d == n.drum).unwrap();
            let r = Rect::from_min_size(cell(row, n.pos), vec2(col_w, row_h)).shrink(2.0);
            painter.rect_filled(r, 2.0, colour(n.drum).gamma_multiply(0.25 + 0.75 * n.velocity));
        }
        if step {
            let r = Rect::from_min_size(cell(0, cursor as f64), vec2(col_w, row_h * Drum::ROWS.len() as f32));
            painter.rect_stroke(r, 2.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
        }
        if seq.playing {
            let x = cell(0, seq.pos).x;
            painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(2.0, Color32::WHITE));
        }
        // A real click toggles a cell; a tap-to-click while drumming would too, so not just
        // after a hit.
        let quiet = self.last_hit.is_none_or(|t| t.elapsed().as_millis() > 400);
        if resp.clicked()
            && quiet
            && let Some(p) = resp.interact_pointer_pos()
        {
            let col = ((p.x - rect.left() - label_w) / col_w).floor();
            let row = ((p.y - rect.top()) / row_h) as usize;
            if col >= 0.0 && (col as usize) < len && row < Drum::ROWS.len() {
                let (col, drum) = (col as usize, Drum::ROWS[row]);
                let had = seq.pattern.notes.iter().any(|n| n.drum == drum && (n.pos - col as f64).abs() < 0.5);
                if had {
                    seq.pattern.notes.retain(|n| !(n.drum == drum && (n.pos - col as f64).abs() < 0.5));
                } else {
                    seq.pattern.set(col, drum, 0.8);
                }
                if step {
                    self.cursor = col;
                }
            }
        }
        drop(seq);
        if save {
            self.save();
        }
        let help = if step {
            "Step input: touch a pad (or several at once) to fill the step; lift every finger to move on. Left and Right arrows move, Backspace clears the step."
        } else {
            "R records into the loop while it plays (overdub). T switches to step input. Click a cell to toggle it. Cmd-S saves the loop as a MIDI file to drop on a Moody track."
        };
        ui.label(egui::RichText::new(help).color(DIM).size(11.5));
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }
}

impl Drop for App {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        mac::hold_pointer(false);
    }
}

#[cfg(test)]
mod look {
    use super::*;
    use egui_kittest::TestRenderer;
    use touch::{Contact, Metrics};

    /// The window with three fingers down, two drums just hit and a few steps filled, written
    /// to target/tmp/look.png. Only to be looked at.
    #[test]
    fn the_window_shows_the_pads_the_fingers_and_the_loop() {
        let seq: &'static Mutex<Seq> = Box::leak(Box::new(Mutex::new(Seq::default())));
        let mut app = App {
            seq,
            _audio: None,
            audio_status: "muted".into(),
            step: true,
            cursor: 5,
            stepped: false,
            hold: false,
            held: false,
            flash: [None; 8],
            saved: String::new(),
            mouse: false,
            folder: PathBuf::new(),
            last_hit: None,
        };
        {
            let mut s = app.seq();
            for (step, drum) in [(0, Drum::Kick), (2, Drum::ClosedHat), (4, Drum::Snare), (4, Drum::ClosedHat)] {
                s.pattern.set(step, drum, 0.4 + step as f32 / 8.0);
            }
        }
        pads().settings.window_ms = 0.0;
        let m = |size| Some(Metrics { size, pressure: 0.0, density: size / 2.0, major: 9.0 * size, minor: 7.0 * size });
        let contacts = [
            Contact { id: 1, x: 0.12, y: 0.2, metrics: m(0.9) },
            Contact { id: 2, x: 0.4, y: 0.3, metrics: m(1.6) },
            Contact { id: 3, x: 0.6, y: 0.75, metrics: m(0.5) },
        ];
        touch::frame(Source::Private, Some(0), &contacts[..1]);
        touch::frame(Source::Private, Some(0), &contacts);
        let ctx = egui::Context::default();
        let mut renderer = egui_kittest::LazyRenderer::default();
        let mut output = Default::default();
        for n in 0..3 {
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 860.0))),
                time: Some(n as f64 / 60.0),
                focused: true,
                ..Default::default()
            };
            input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.0);
            output = ctx.run_ui(input, |ui| app.frame(ui));
            renderer.handle_delta(&mut output.textures_delta);
        }
        let image = renderer.render(&ctx, &output).expect("the frame could not be rendered");
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/tmp");
        std::fs::create_dir_all(&dir).unwrap();
        image.save(dir.join("look.png")).unwrap();
        // Step input wrote the three hits into the step under the cursor, at least.
        assert!(app.seq().pattern.notes.iter().filter(|n| n.pos == 5.0).count() >= 3);
    }
}
