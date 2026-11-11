use crate::model::*;
use eframe::egui::{
    self, pos2, Align2, Color32, CursorIcon, FontId, Key, Mesh, Pos2, Rect, Shape, Stroke,
};
use std::time::Instant;

const HEADER_W: f32 = 180.0;
const RULER_H: f32 = 28.0;

const BG: Color32 = Color32::from_rgb(0x13, 0x14, 0x1a);
const PANEL: Color32 = Color32::from_rgb(0x1b, 0x1d, 0x25);
const LANE: Color32 = Color32::from_rgb(0x18, 0x1a, 0x21);
const LINE: Color32 = Color32::from_rgb(0x2d, 0x30, 0x3c);
const TEXT: Color32 = Color32::from_rgb(0xe9, 0xea, 0xf1);
const DIM: Color32 = Color32::from_rgb(0xa3, 0xa7, 0xb9);
const ACCENT: Color32 = Color32::from_rgb(0xf4, 0xb6, 0x3f);

const TOOLS: [&str; 9] = ["Select", "Range", "Split", "Glue", "Erase", "Mute", "Draw", "Stretch", "Listen"];
const TOOL_KEYS: [Key; 9] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Zone {
    Body,
    TrimL,
    TrimR,
    FadeIn,
    FadeOut,
    Gain,
}

fn zone_at(x: f32, y: f32, w: f32) -> Zone {
    if w < 24.0 {
        return Zone::Body;
    }
    if y < 12.0 && x < 14.0 {
        Zone::FadeIn
    } else if y < 12.0 && x > w - 14.0 {
        Zone::FadeOut
    } else if x < 6.0 {
        Zone::TrimL
    } else if x > w - 6.0 {
        Zone::TrimR
    } else if w > 60.0 && y < 9.0 && (x - w * 0.5).abs() < w * 0.2 {
        Zone::Gain
    } else {
        Zone::Body
    }
}

enum Press {
    None,
    Item { track: usize, idx: usize, zone: Zone, at: Pos2, orig: Item, moved: bool },
    Empty { at: Pos2 },
}

struct Bench {
    frame: usize,
    cpu_ms: Vec<f32>,
    interval_ms: Vec<f32>,
    max_verts: usize,
}

const BENCH_FRAMES: usize = 600;
/// How long the first notch of a wheel burst waits for a possible middle press, and how
/// long after a middle release wheel notches are ignored. Seconds.
const WHEEL_GUARD: f64 = 0.06;

pub struct App {
    proj: Project,
    pps: f64,
    scroll_t: f64,
    track_h: f32,
    scroll_y: f32,
    wave_zoom: f32,
    tool: usize,
    prev_tool: usize,
    tool_down: Option<(usize, Instant)>,
    playhead: f64,
    playing: bool,
    selected: Option<(usize, usize)>,
    press: Press,
    start: Instant,
    startup_ms: Option<f32>,
    last_frame: Instant,
    follow: bool,
    reveal: bool,
    shuttle: f64,
    glide_back: bool,
    glide_fwd: bool,
    view_dur: f64,
    view_h: f32,
    mid_pan: bool,
    wheel_pending: Option<(f64, egui::Vec2, egui::Modifiers, f32, f32)>,
    last_phys_wheel: f64,
    mid_released_at: f64,
    min_pps: f64,
    cmd_gesture: bool,
    last_wheel: f64,
    cpu_ms: f32,
    interval_ms: f32,
    verts: usize,
    drawn: usize,
    bench: Option<Bench>,
}

fn tint(c: [u8; 3], amount: f32, over: Color32) -> Color32 {
    let m = |a: u8, b: u8| (a as f32 * amount + b as f32 * (1.0 - amount)) as u8;
    Color32::from_rgb(m(c[0], over.r()), m(c[1], over.g()), m(c[2], over.b()))
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, start: Instant) -> Self {
        // ⌘= / ⌘- belong to the timeline, not to egui's whole-interface zoom.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        Self {
            proj: Project::fake(100, 20),
            pps: 12.0,
            scroll_t: 0.0,
            track_h: 44.0,
            scroll_y: 0.0,
            wave_zoom: 1.0,
            tool: 0,
            prev_tool: 0,
            tool_down: None,
            playhead: 4.0,
            playing: false,
            selected: None,
            press: Press::None,
            start,
            startup_ms: None,
            last_frame: Instant::now(),
            follow: true,
            reveal: false,
            shuttle: 0.0,
            glide_back: false,
            glide_fwd: false,
            view_dur: 100.0,
            view_h: 600.0,
            mid_pan: false,
            wheel_pending: None,
            last_phys_wheel: -1.0,
            mid_released_at: -1.0,
            min_pps: 1.0,
            cmd_gesture: false,
            last_wheel: -1.0,
            cpu_ms: 0.0,
            interval_ms: 0.0,
            verts: 0,
            drawn: 0,
            bench: std::env::var("MOODY_BENCH").ok().map(|_| Bench { frame: 0, cpu_ms: vec![], interval_ms: vec![], max_verts: 0 }),
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            for (n, key) in TOOL_KEYS.iter().enumerate() {
                if i.key_pressed(*key) && self.tool_down.is_none() {
                    self.prev_tool = self.tool;
                    self.tool = n;
                    self.tool_down = Some((n, Instant::now()));
                }
                if i.key_released(*key) {
                    if let Some((held, since)) = self.tool_down {
                        // Tap = switch tool. Hold = borrow the tool, then return.
                        if held == n && since.elapsed().as_millis() > 300 {
                            self.tool = self.prev_tool;
                        }
                        if held == n {
                            self.tool_down = None;
                        }
                    }
                }
            }
            if i.key_pressed(Key::Space) {
                self.playing = !self.playing;
                self.follow = true;
            }
            // ⌘ + bracket glides the playhead while held; plain bracket steps by bar.
            // Held state is tracked here from the physical key, not from egui's set of
            // keys that are down: with ⇧ the same key reports as `{` on press and `[` on
            // release (or the reverse), which left a phantom key down and made a bare ⌘
            // glide. Letting go of ⌘, or losing focus, always clears it.
            for ev in &i.events {
                if let egui::Event::Key { key, physical_key, pressed, .. } = ev {
                    match physical_key.unwrap_or(*key) {
                        Key::OpenBracket | Key::OpenCurlyBracket => self.glide_back = *pressed,
                        Key::CloseBracket | Key::CloseCurlyBracket => self.glide_fwd = *pressed,
                        _ => {}
                    }
                }
            }
            if !i.modifiers.command || !i.focused {
                self.glide_back = false;
                self.glide_fwd = false;
            }
            self.shuttle = 0.0;
            if i.modifiers.command {
                if self.glide_back {
                    self.shuttle -= 1.0;
                }
                if self.glide_fwd {
                    self.shuttle += 1.0;
                }
                // ⌘= / ⌘- zoom the timeline, not the interface; with ⌥ they zoom track height.
                let step = if i.key_pressed(Key::Equals) || i.key_pressed(Key::Plus) {
                    1.25
                } else if i.key_pressed(Key::Minus) {
                    0.8
                } else {
                    1.0
                };
                if step != 1.0 {
                    if i.modifiers.alt {
                        // Keep the selected track in place; bring it to the centre first
                        // if it is off screen. With no selection, zoom around the centre.
                        let mid = self.view_h * 0.5;
                        let anchor = match self.selection_y() {
                            Some(y) if y >= 0.0 && y <= self.view_h => y,
                            Some(y) => {
                                self.scroll_y = (self.scroll_y + y - mid).max(0.0);
                                mid
                            }
                            None => mid,
                        };
                        self.zoom_tracks(step as f32, anchor);
                    } else {
                        // Anchor at the playhead when it is on screen, else at the centre.
                        let view_w = self.view_dur * self.pps;
                        let x = (self.playhead - self.scroll_t) * self.pps;
                        let anchor = if x >= 0.0 && x <= view_w { x } else { view_w * 0.5 };
                        self.zoom_time(step, anchor as f32);
                    }
                }
            } else {
                let bars = if i.modifiers.shift { 4.0 } else { 1.0 };
                if i.key_pressed(Key::OpenBracket) || i.key_pressed(Key::OpenCurlyBracket) {
                    self.playhead = (((self.playhead / BAR).ceil() - bars) * BAR).max(0.0);
                    self.reveal = true;
                }
                if i.key_pressed(Key::CloseBracket) || i.key_pressed(Key::CloseCurlyBracket) {
                    self.playhead = ((self.playhead / BAR).floor() + bars) * BAR;
                    self.reveal = true;
                }
            }
            if self.shuttle != 0.0 {
                // A fraction of the screen per second, whatever the zoom; ⇧ is the fast gear.
                let speed = if i.modifiers.shift { 0.9 } else { 0.3 };
                self.playhead = (self.playhead + self.shuttle * speed * self.view_dur * i.stable_dt as f64).max(0.0);
                self.reveal = true;
            }
        });
    }

    /// Zoom time around a fixed screen x so the content under it does not move.
    fn zoom_time(&mut self, factor: f64, anchor_px: f32) {
        let t = self.scroll_t + anchor_px as f64 / self.pps;
        self.pps = (self.pps * factor).clamp(self.min_pps, 20_000.0);
        self.scroll_t = (t - anchor_px as f64 / self.pps).max(0.0);
    }

    /// Screen y (within the lanes) of the selected item's track centre.
    fn selection_y(&self) -> Option<f32> {
        self.selected.map(|(t, _)| (t as f32 + 0.5) * self.track_h - self.scroll_y)
    }

    /// Track-height zoom keeps the selection in place when it is on screen.
    fn track_zoom_anchor(&self, fallback: f32) -> f32 {
        self.selection_y().filter(|y| *y >= 0.0 && *y <= self.view_h).unwrap_or(fallback)
    }

    fn zoom_tracks(&mut self, factor: f32, anchor_px: f32) {
        let y = (self.scroll_y + anchor_px) / self.track_h;
        self.track_h = (self.track_h * factor).clamp(16.0, 260.0);
        self.scroll_y = (y * self.track_h - anchor_px).max(0.0);
    }

    /// One scroll step, already in points. Returns false when it was swallowed.
    fn apply_wheel(&mut self, d: egui::Vec2, modifiers: egui::Modifiers, ax: f32, ay: f32) -> bool {
        if modifiers.command {
            self.cmd_gesture = true;
            // Scroll up / away = zoom out.
            let f = (-(d.x + d.y) / 200.0).exp();
            if modifiers.alt {
                self.zoom_tracks(f, self.track_zoom_anchor(ay));
            } else {
                self.zoom_time(f as f64, ax);
            }
        } else if self.cmd_gesture {
            // Tail of a zoom gesture after ⌘ was released: swallow it.
            return false;
        } else if modifiers.alt && modifiers.shift {
            self.wave_zoom = (self.wave_zoom * (1.0 + (d.x + d.y) * 0.004)).clamp(0.25, 8.0);
        } else {
            // A plain mouse wheel has no x axis: ⇧ turns it sideways.
            let d = if modifiers.shift && d.x == 0.0 { egui::vec2(d.y, 0.0) } else { d };
            self.scroll_t -= d.x as f64 / self.pps;
            self.scroll_y -= d.y;
        }
        true
    }

    fn hit(&self, lanes: Rect, p: Pos2) -> Option<(usize, usize, Zone)> {
        if !lanes.contains(p) {
            return None;
        }
        let track = ((p.y - lanes.top() + self.scroll_y) / self.track_h) as usize;
        let tr = self.proj.tracks.get(track)?;
        let t = self.scroll_t + (p.x - lanes.left()) as f64 / self.pps;
        let idx = tr.items.iter().position(|it| t >= it.start && t < it.end())?;
        let it = &tr.items[idx];
        let x = ((t - it.start) * self.pps) as f32;
        let y = p.y - lanes.top() + self.scroll_y - track as f32 * self.track_h - 2.0;
        Some((track, idx, zone_at(x, y, (it.len * self.pps) as f32)))
    }

    /// Snap grid follows zoom: the finest power-of-two division (down to 1/64 note)
    /// whose lines are still at least 12 points apart.
    fn snap_grid(&self) -> f64 {
        let mut g = BEAT / 16.0;
        while g * self.pps < 12.0 {
            g *= 2.0;
        }
        g
    }

    /// Where a click puts the playhead: on the snap grid, or exactly with snap suspended.
    fn place(&self, t: f64, snap: bool) -> f64 {
        let g = self.snap_grid();
        (if snap { (t / g).round() * g } else { t }).max(0.0)
    }

    fn apply_drag(&mut self, p: Pos2, snap: bool, slip: bool) {
        let grid = self.snap_grid();
        let Press::Item { track, idx, zone, at, orig, moved } = &mut self.press else { return };
        if !*moved && (p - *at).length() < 3.0 {
            return;
        }
        *moved = true;
        let mut dt = (p.x - at.x) as f64 / self.pps;
        let dy = p.y - at.y;
        let src_len = SOURCE_LEN;
        let it = &mut self.proj.tracks[*track].items[*idx];
        match zone {
            Zone::Body if slip => it.offset = (orig.offset - dt).clamp(0.0, src_len - orig.len),
            Zone::Body => {
                let mut s = (orig.start + dt).max(0.0);
                if snap {
                    s = (s / grid).round() * grid;
                }
                it.start = s;
            }
            Zone::TrimL => {
                if snap {
                    dt = ((orig.start + dt) / grid).round() * grid - orig.start;
                }
                let d = dt.clamp(-orig.offset.min(orig.start), orig.len - 0.02);
                it.start = orig.start + d;
                it.offset = orig.offset + d;
                it.len = orig.len - d;
            }
            Zone::TrimR => {
                let mut e = orig.end() + dt;
                if snap {
                    e = (e / grid).round() * grid;
                }
                it.len = (e - orig.start).clamp(0.02, src_len - orig.offset);
            }
            Zone::FadeIn => it.fade_in = (orig.fade_in + dt).clamp(0.0, it.len - it.fade_out),
            Zone::FadeOut => it.fade_out = (orig.fade_out - dt).clamp(0.0, it.len - it.fade_in),
            Zone::Gain => it.gain = (orig.gain - dy * 0.012).clamp(0.05, 3.0),
        }
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
        let rect = resp.rect;
        let lanes = Rect::from_min_max(pos2(rect.left() + HEADER_W, rect.top() + RULER_H), rect.max);
        let (scroll, zoom, mods, hover, pressed, down, released) = ui.input(|i| {
            (
                i.smooth_scroll_delta,
                i.zoom_delta(),
                i.modifiers,
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
            )
        });
        let over = hover.filter(|p| rect.contains(*p));

        // ---- camera ---------------------------------------------------------------
        // Raw wheel / pinch events, not egui's smoothed values: a ⌘-scroll zoom must stop
        // dead when ⌘ is released, instead of its momentum tail turning into something else.
        let end = self.proj.end();
        let view_w = lanes.width() as f64;
        self.min_pps = (view_w * 0.7 / end.max(1.0)).min(20_000.0);
        let (events, now) = ui.input(|i| (i.events.clone(), i.time));
        if now - self.last_wheel > 0.15 {
            self.cmd_gesture = false;
        }
        let mut user_moved = false;
        let (mid_down, pointer_delta) = ui.input(|i| (i.pointer.middle_down(), i.pointer.delta()));
        if let Some(p) = over {
            let ax = (p.x - lanes.left()).max(0.0);
            let ay = (p.y - lanes.top()).max(0.0);
            for ev in &events {
                match ev {
                    egui::Event::Zoom(f) => {
                        if mods.alt {
                            self.zoom_tracks(*f, self.track_zoom_anchor(ay));
                        } else {
                            self.zoom_time(*f as f64, ax);
                        }
                        user_moved = true;
                    }
                    egui::Event::MouseWheel { unit, delta, modifiers, phase, source } => {
                        if mid_down {
                            // Pressing the wheel tends to nudge it; a drag owns the view.
                            continue;
                        }
                        self.last_wheel = now;
                        // The swallow after a ⌘-zoom covers only the rest of that gesture
                        // (fingers still down, then momentum). Fingers touching down again,
                        // or a physical wheel, which has no tail, are new input.
                        let fresh_touch = *phase == egui::TouchPhase::Start && *source != egui::MouseWheelSource::Momentum;
                        if !modifiers.command && (fresh_touch || *source == egui::MouseWheelSource::Wheel) {
                            self.cmd_gesture = false;
                        }
                        let d = match unit {
                            egui::MouseWheelUnit::Point => *delta,
                            egui::MouseWheelUnit::Line => *delta * 40.0,
                            egui::MouseWheelUnit::Page => *delta * 400.0,
                        };
                        // A physical wheel often turns a notch while it is being pressed
                        // or released as the middle button. Hold back the first notch of a
                        // burst briefly; a middle press inside that window discards it.
                        let physical = *source == egui::MouseWheelSource::Wheel
                            || (*source == egui::MouseWheelSource::Unknown && *unit == egui::MouseWheelUnit::Line);
                        let mut d = d;
                        if physical {
                            if now - self.mid_released_at < WHEEL_GUARD {
                                continue;
                            }
                            let burst_start = now - self.last_phys_wheel > 0.15;
                            self.last_phys_wheel = now;
                            if let Some((_, held, _, _, _)) = self.wheel_pending.take() {
                                d += held; // second notch: it is a real scroll, release both
                            } else if burst_start {
                                self.wheel_pending = Some((now, d, *modifiers, ax, ay));
                                continue;
                            }
                        }
                        user_moved |= self.apply_wheel(d, *modifiers, ax, ay);
                    }
                    _ => {}
                }
            }
        }
        let _ = (scroll, zoom);
        if mid_down {
            self.wheel_pending = None;
            self.mid_released_at = now;
        } else if let Some((t, d, m, ax, ay)) = self.wheel_pending {
            if now - t >= WHEEL_GUARD {
                self.wheel_pending = None;
                user_moved |= self.apply_wheel(d, m, ax, ay);
            } else {
                ui.ctx().request_repaint();
            }
        }
        // Middle-button drag grabs the view and moves it with the pointer.
        self.mid_pan = mid_down && (self.mid_pan || over.is_some());
        if self.mid_pan {
            self.scroll_t -= pointer_delta.x as f64 / self.pps;
            self.scroll_y -= pointer_delta.y;
            user_moved = true;
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        self.view_h = lanes.height();
        if let Some(b) = &self.bench {
            let ph = b.frame as f32 / BENCH_FRAMES as f32;
            let tau = std::f32::consts::TAU;
            self.pps = 6.0 * (1.0 + 120.0 * (0.5 - 0.5 * (tau * 2.0 * ph).cos()) as f64);
            self.scroll_t = 150.0 * ph as f64;
            self.track_h = 16.0 + 30.0 * (tau * ph).sin().abs();
            self.scroll_y = ph * 2000.0;
        }
        let total_h = self.proj.tracks.len() as f32 * self.track_h;
        self.view_dur = view_w / self.pps;
        // Never more than 30% of the view empty past the content, in either axis.
        let max_t = (end - 0.7 * self.view_dur).max(0.0);
        if self.bench.is_none() {
            self.scroll_t = self.scroll_t.clamp(0.0, max_t);
        }
        self.scroll_y = self.scroll_y.clamp(0.0, (total_h - lanes.height() * 0.7).max(0.0));

        // Follow: page (never glide) when the playhead nears the right edge. A user
        // scroll or zoom that leaves the playhead off screen, or past the paging line,
        // switches following off (otherwise scrolling back to earlier material would be
        // yanked forward the moment the playhead crossed that line); one that keeps or
        // brings it inside keeps following.
        let ph_x = (self.playhead - self.scroll_t) * self.pps;
        if user_moved {
            self.follow = ph_x >= 0.0 && ph_x <= view_w * 0.95;
        }
        if self.reveal {
            self.follow = true;
        }
        if (self.playing || self.reveal) && self.follow && !self.mid_pan && self.bench.is_none() && (ph_x > view_w * 0.95 || ph_x < 0.0) {
            self.scroll_t = (self.playhead - 0.05 * self.view_dur).clamp(0.0, max_t.max(self.playhead - 0.9 * self.view_dur));
        }
        self.reveal = false;

        let pps = self.pps;
        let scroll_t = self.scroll_t;
        let to_x = |t: f64| lanes.left() + ((t - scroll_t) * pps) as f32;
        let t_left = self.scroll_t;
        let t_right = self.scroll_t + lanes.width() as f64 / pps;

        // ---- pointer --------------------------------------------------------------
        let hit = over.and_then(|p| self.hit(lanes, p));
        if pressed {
            if let Some(p) = over {
                if p.y < lanes.top() && p.x >= lanes.left() {
                    self.playhead = self.place(self.scroll_t + (p.x - lanes.left()) as f64 / pps, !mods.command);
                    self.follow = true;
                } else if let Some((track, idx, zone)) = hit {
                    self.selected = Some((track, idx));
                    if self.tool == 2 {
                        // Split tool: cut at the pointer.
                        let t = self.scroll_t + (p.x - lanes.left()) as f64 / pps;
                        let tr = &mut self.proj.tracks[track];
                        let mut right = tr.items[idx];
                        let d = t - right.start;
                        tr.items[idx].len = d;
                        tr.items[idx].fade_out = 0.0;
                        right.start = t;
                        right.offset += d;
                        right.len -= d;
                        right.fade_in = 0.0;
                        tr.items.push(right);
                    } else if self.tool == 0 {
                        self.press = Press::Item { track, idx, zone, at: p, orig: self.proj.tracks[track].items[idx], moved: false };
                    }
                } else if lanes.contains(p) {
                    self.press = Press::Empty { at: p };
                }
            }
        }
        if down {
            if let Some(p) = hover {
                self.apply_drag(p, !mods.command, mods.ctrl);
            }
        }
        if released {
            if let Press::Empty { at } = self.press {
                self.playhead = self.place(self.scroll_t + (at.x - lanes.left()) as f64 / pps, !mods.command);
                self.follow = true;
                self.selected = None;
            }
            self.press = Press::None;
        }
        let active_zone = match &self.press {
            Press::Item { zone, .. } => Some(*zone),
            _ => hit.filter(|_| self.tool == 0).map(|h| h.2),
        };
        if let Some(z) = active_zone {
            ui.ctx().set_cursor_icon(match z {
                Zone::Body => CursorIcon::Grab,
                Zone::TrimL | Zone::TrimR => CursorIcon::ResizeHorizontal,
                Zone::FadeIn | Zone::FadeOut => CursorIcon::Crosshair,
                Zone::Gain => CursorIcon::ResizeVertical,
            });
        } else if hit.is_some() && self.tool == 2 {
            ui.ctx().set_cursor_icon(CursorIcon::VerticalText);
        }

        // ---- ruler and grid -------------------------------------------------------
        painter.rect_filled(rect, 0.0, BG);
        painter.rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), lanes.top())), 0.0, PANEL);
        let mut step = BAR;
        while step * pps < 70.0 {
            step *= 2.0;
        }
        let lane_clip = painter.with_clip_rect(lanes);
        let ruler_clip = painter.with_clip_rect(Rect::from_min_max(pos2(lanes.left(), rect.top()), pos2(rect.right(), lanes.top())));
        let font = FontId::monospace(10.0);
        let mut t = (t_left / step).floor() * step;
        while t < t_right {
            let x = to_x(t).round();
            lane_clip.line_segment([pos2(x, lanes.top()), pos2(x, lanes.bottom())], Stroke::new(1.0, Color32::from_white_alpha(16)));
            ruler_clip.text(pos2(x + 4.0, rect.top() + 8.0), Align2::LEFT_TOP, format!("{}", (t / BAR) as i64 + 1), font.clone(), DIM);
            t += step;
        }
        let grid = self.snap_grid();
        if grid < step {
            let mut t = (t_left / grid).floor() * grid;
            while t < t_right {
                let x = to_x(t).round();
                lane_clip.line_segment([pos2(x, lanes.top()), pos2(x, lanes.bottom())], Stroke::new(1.0, Color32::from_white_alpha(7)));
                t += grid;
            }
        }

        // ---- tracks, items, waveforms --------------------------------------------
        let first = (self.scroll_y / self.track_h) as usize;
        let last = (((self.scroll_y + lanes.height()) / self.track_h) as usize + 1).min(self.proj.tracks.len());
        let mut mesh = Mesh::default();
        let mut drawn = 0;
        let head_clip = painter.with_clip_rect(Rect::from_min_max(pos2(rect.left(), lanes.top()), pos2(lanes.left(), rect.bottom())));
        for ti in first..last {
            let tr = &self.proj.tracks[ti];
            let y0 = lanes.top() + ti as f32 * self.track_h - self.scroll_y;
            let y1 = y0 + self.track_h;
            lane_clip.rect_filled(Rect::from_min_max(pos2(lanes.left(), y0), pos2(lanes.right(), y1 - 1.0)), 0.0, LANE);
            head_clip.rect_filled(Rect::from_min_max(pos2(rect.left(), y0), pos2(lanes.left() - 1.0, y1 - 1.0)), 0.0, PANEL);
            head_clip.rect_filled(Rect::from_min_max(pos2(rect.left() + 8.0, y0 + 4.0), pos2(rect.left() + 12.0, y1 - 5.0)), 2.0, tint(tr.color, 1.0, BG));
            if self.track_h >= 16.0 {
                head_clip.text(pos2(rect.left() + 20.0, (y0 + y1) * 0.5), Align2::LEFT_CENTER, &tr.name, FontId::proportional(12.0), TEXT);
            }

            let fill = tint(tr.color, 0.24, LANE);
            let wave = tint(tr.color, 1.0, LANE);
            for (ii, it) in tr.items.iter().enumerate() {
                if it.end() <= t_left || it.start >= t_right {
                    continue;
                }
                drawn += 1;
                let x0 = to_x(it.start);
                let x1 = to_x(it.end());
                let r = Rect::from_min_max(pos2(x0, y0 + 2.0), pos2(x1 - 1.0, y1 - 3.0));
                let selected = self.selected == Some((ti, ii));
                lane_clip.rect_filled(r, 4.0, if selected { tint(tr.color, 0.42, LANE) } else { fill });

                // Waveform: one min/max column per point, emitted as a triangle strip
                // into a single mesh for the whole frame.
                let src = &self.proj.sources[it.source];
                let cy = r.center().y;
                let amp = (r.height() * 0.5 - 1.0) * self.wave_zoom * it.gain;
                let limit = r.height() * 0.5;
                let xa = x0.max(lanes.left()).floor();
                let xb = (x1 - 1.0).min(lanes.right());
                let col = 1.0 / pps;
                let base = mesh.vertices.len() as u32;
                let mut n = 0u32;
                let mut x = xa;
                while x <= xb {
                    let local = (x - x0) as f64 / pps;
                    let (lo, hi) = src.range(it.offset + local, it.offset + local + col);
                    let fade = if local < it.fade_in {
                        (local / it.fade_in) as f32
                    } else if it.len - local < it.fade_out {
                        ((it.len - local) / it.fade_out) as f32
                    } else {
                        1.0
                    };
                    let top = (hi * amp * fade).clamp(0.5, limit);
                    let bot = (-lo * amp * fade).clamp(0.5, limit);
                    mesh.colored_vertex(pos2(x, cy - top), wave);
                    mesh.colored_vertex(pos2(x, cy + bot), wave);
                    if n > 0 {
                        let i = base + n * 2;
                        mesh.add_triangle(i - 2, i - 1, i);
                        mesh.add_triangle(i - 1, i + 1, i);
                    }
                    n += 1;
                    x += 1.0;
                }

                if r.width() > 48.0 && self.track_h > 30.0 {
                    lane_clip.with_clip_rect(r).text(pos2(x0.max(lanes.left()) + 5.0, r.top() + 2.0), Align2::LEFT_TOP, &tr.name, FontId::proportional(10.0), TEXT);
                }
                if selected {
                    for y in [r.top(), r.bottom()] {
                        lane_clip.line_segment([pos2(r.left(), y), pos2(r.right(), y)], Stroke::new(1.0, ACCENT));
                    }
                }
            }
        }
        self.verts = mesh.vertices.len();
        self.drawn = drawn;
        lane_clip.add(Shape::mesh(mesh));

        // ---- smart-zone highlight -------------------------------------------------
        if let (Some((ti, ii, zone)), true) = (hit, self.tool == 0) {
            let it = &self.proj.tracks[ti].items[ii];
            let y0 = lanes.top() + ti as f32 * self.track_h - self.scroll_y + 2.0;
            let y1 = y0 + self.track_h - 5.0;
            let (x0, x1) = (to_x(it.start), to_x(it.end()) - 1.0);
            let w = x1 - x0;
            let zr = match zone {
                Zone::Body => None,
                Zone::TrimL => Some(Rect::from_min_max(pos2(x0, y0), pos2(x0 + 6.0, y1))),
                Zone::TrimR => Some(Rect::from_min_max(pos2(x1 - 6.0, y0), pos2(x1, y1))),
                Zone::FadeIn => Some(Rect::from_min_max(pos2(x0, y0), pos2(x0 + 14.0, y0 + 12.0))),
                Zone::FadeOut => Some(Rect::from_min_max(pos2(x1 - 14.0, y0), pos2(x1, y0 + 12.0))),
                Zone::Gain => Some(Rect::from_min_max(pos2(x0 + w * 0.3, y0), pos2(x0 + w * 0.7, y0 + 9.0))),
            };
            if let Some(zr) = zr {
                lane_clip.rect_filled(zr, 2.0, Color32::from_rgba_unmultiplied(0xf4, 0xb6, 0x3f, 150));
            }
        }

        // ---- playhead and chrome --------------------------------------------------
        let px = to_x(self.playhead).round();
        if px >= lanes.left() {
            painter.line_segment([pos2(px, rect.top()), pos2(px, rect.bottom())], Stroke::new(1.0, ACCENT));
            painter.add(Shape::convex_polygon(vec![pos2(px - 5.0, rect.top()), pos2(px + 6.0, rect.top()), pos2(px + 0.5, rect.top() + 9.0)], ACCENT, Stroke::NONE));
        }
        painter.line_segment([pos2(lanes.left() - 1.0, rect.top()), pos2(lanes.left() - 1.0, rect.bottom())], Stroke::new(1.0, LINE));
        painter.line_segment([pos2(rect.left(), lanes.top()), pos2(rect.right(), lanes.top())], Stroke::new(1.0, LINE));
    }

    fn bench_step(&mut self, ctx: &egui::Context, cpu_ms: f32, interval_ms: f32) {
        let Some(b) = &mut self.bench else { return };
        if b.frame > 30 {
            b.cpu_ms.push(cpu_ms);
            b.interval_ms.push(interval_ms);
            b.max_verts = b.max_verts.max(self.verts);
        }
        b.frame += 1;
        if b.frame >= BENCH_FRAMES {
            let summary = |v: &mut Vec<f32>| {
                v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                (v.iter().sum::<f32>() / v.len() as f32, v[v.len() * 95 / 100], *v.last().unwrap())
            };
            let c = summary(&mut b.cpu_ms);
            let i = summary(&mut b.interval_ms);
            println!("startup to first frame: {:.0} ms", self.startup_ms.unwrap_or(0.0));
            println!("ui build per frame:  avg {:.2} ms  p95 {:.2} ms  max {:.2} ms", c.0, c.1, c.2);
            println!("frame interval:      avg {:.2} ms  p95 {:.2} ms  max {:.2} ms", i.0, i.1, i.2);
            println!("peak waveform vertices in a frame: {}", b.max_verts);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            self.bench = None;
            return;
        }
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        let frame_start = Instant::now();
        let interval_ms = self.last_frame.elapsed().as_secs_f32() * 1000.0;
        self.last_frame = frame_start;
        if self.startup_ms.is_none() {
            self.startup_ms = Some(self.start.elapsed().as_secs_f32() * 1000.0);
        }
        if self.playing {
            self.playhead += ctx.input(|i| i.stable_dt) as f64;
            ctx.request_repaint();
        }
        self.keys(ctx);
        if self.shuttle != 0.0 {
            ctx.request_repaint();
        }

        let g = self.snap_grid();
        let grid_label = if g < BAR { format!("1/{:.0}", BAR / g) } else { format!("{:.0} bar", g / BAR) };
        egui::Panel::top("bar").frame(egui::Frame::new().fill(PANEL).inner_margin(8.0)).show(ui, |ui| {
            ui.horizontal(|ui| {
                for (n, name) in TOOLS.iter().enumerate() {
                    let on = n == self.tool;
                    let label = egui::RichText::new(format!("{} {}", n + 1, name)).color(if on { ACCENT } else { DIM }).size(12.0);
                    if ui.add(egui::Label::new(label).sense(egui::Sense::click())).clicked() {
                        self.tool = n;
                    }
                }
                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "start {:.0} ms · ui {:.2} ms · frame {:.1} ms · {} items · {}k verts · {:.0} px/s · snap {} · wave ×{:.1}",
                        self.startup_ms.unwrap_or(0.0), self.cpu_ms, self.interval_ms, self.drawn, self.verts / 1000, self.pps, grid_label, self.wave_zoom
                    ))
                    .color(DIM)
                    .monospace()
                    .size(11.0),
                );
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG)).show(ui, |ui| self.timeline(ui));

        let cpu_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
        self.cpu_ms = self.cpu_ms * 0.9 + cpu_ms * 0.1;
        self.interval_ms = self.interval_ms * 0.9 + interval_ms * 0.1;
        self.bench_step(ctx, cpu_ms, interval_ms);
    }
}
