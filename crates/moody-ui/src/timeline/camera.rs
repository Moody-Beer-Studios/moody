//! The camera: zoom in time and in track height, scrolling, the middle-button pan and
//! following the playhead.

use super::Frame;
use crate::app::App;
use eframe::egui::{self, CursorIcon};

/// The timeline never ends before this, so there is room to record into.
const MIN_EXTENT: f64 = 30.0;

/// How long the first notch of a wheel burst waits for a possible middle press, and how
/// long after a middle release wheel notches are ignored. Seconds.
const WHEEL_GUARD: f64 = 0.06;

impl App {
    /// Zoom time around a fixed screen x so the content under it does not move.
    pub(crate) fn zoom_time(&mut self, factor: f64, anchor_px: f32) {
        let t = self.scroll_t + anchor_px as f64 / self.pps;
        self.pps = (self.pps * factor).clamp(self.min_pps, 20_000.0);
        self.scroll_t = (t - anchor_px as f64 / self.pps).max(0.0);
    }

    /// Screen y (within the lanes) of the centre of the selected track, or of the track of
    /// the selected item.
    pub(crate) fn selection_y(&self) -> Option<f32> {
        let selection = &self.session.view().selection;
        let track = selection.tracks.first().copied().or_else(|| {
            let item = selection.items.first()?;
            Some(self.session.project().item(*item)?.track.id)
        })?;
        let row = self.track_rows().into_iter().find(|r| r.track == track)?;
        Some(row.top + 0.5 * row.h - self.scroll_y)
    }

    /// Track-height zoom keeps the selection in place when it is on screen.
    fn track_zoom_anchor(&self, fallback: f32) -> f32 {
        self.selection_y().filter(|y| *y >= 0.0 && *y <= self.view_h).unwrap_or(fallback)
    }

    pub(crate) fn zoom_tracks(&mut self, factor: f32, anchor_px: f32) {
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

    /// Moves the view by the frame's pinches, wheels and middle-button drag, then keeps it
    /// on the content and, when it follows, on the playhead.
    pub(super) fn camera(&mut self, ui: &egui::Ui, f: &Frame) {
        let content_end = self.session.project().composition(self.session.view().composition).map_or(0.0, |c| c.end());
        let end = content_end.max(self.cursor()).max(MIN_EXTENT);
        let view_w = f.lanes.width() as f64;
        self.min_pps = (view_w * 0.7 / end).min(20_000.0);
        self.pps = self.pps.max(self.min_pps);
        let user_moved = self.steer(ui, f);
        self.keep_in_view(f, end, user_moved);
    }

    /// The user's own moves of the view this frame; whether there were any.
    fn steer(&mut self, ui: &egui::Ui, f: &Frame) -> bool {
        // Raw wheel / pinch events, not egui's smoothed values: a ⌘-scroll zoom must stop
        // dead when ⌘ is released, instead of its momentum tail turning into something else.
        let (events, now) = (ui.input(|i| i.events.clone()), f.now);
        if now - self.last_wheel > 0.15 {
            self.cmd_gesture = false;
        }
        let mut user_moved = false;
        let (mid_down, pointer_delta) = ui.input(|i| (i.pointer.middle_down(), i.pointer.delta()));
        if let Some(p) = f.over {
            let ax = (p.x - f.lanes.left()).max(0.0);
            let ay = (p.y - f.lanes.top()).max(0.0);
            for ev in &events {
                match ev {
                    egui::Event::Zoom(z) => {
                        if f.mods.alt {
                            self.zoom_tracks(*z, self.track_zoom_anchor(ay));
                        } else {
                            self.zoom_time(*z as f64, ax);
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
                        let mut d = match unit {
                            egui::MouseWheelUnit::Point => *delta,
                            egui::MouseWheelUnit::Line => *delta * 40.0,
                            egui::MouseWheelUnit::Page => *delta * 400.0,
                        };
                        // A physical wheel often turns a notch while it is being pressed
                        // or released as the middle button. Hold back the first notch of a
                        // burst briefly; a middle press inside that window discards it.
                        let physical = *source == egui::MouseWheelSource::Wheel
                            || (*source == egui::MouseWheelSource::Unknown && *unit == egui::MouseWheelUnit::Line);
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
        self.mid_pan = mid_down && (self.mid_pan || f.over.is_some());
        if self.mid_pan {
            self.scroll_t -= pointer_delta.x as f64 / self.pps;
            self.scroll_y -= pointer_delta.y;
            user_moved = true;
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        user_moved
    }

    /// Keeps the view on the content, which ends at `end`, and pages to the playhead.
    fn keep_in_view(&mut self, f: &Frame, end: f64, user_moved: bool) {
        let view_w = f.lanes.width() as f64;
        self.view_h = f.lanes.height();
        let total_h = self.rows_height();
        self.view_dur = view_w / self.pps;
        // Never more than 30% of the view empty past the content, in either axis.
        let max_t = (end - 0.7 * self.view_dur).max(0.0);
        self.scroll_t = self.scroll_t.clamp(0.0, max_t);
        self.scroll_y = self.scroll_y.clamp(0.0, (total_h - f.lanes.height() * 0.7).max(0.0));

        // Follow: page (never glide) when the playhead nears the right edge. A user
        // scroll or zoom that leaves the playhead off screen, or past the paging line,
        // switches following off (otherwise scrolling back to earlier material would be
        // yanked forward the moment the playhead crossed that line); one that keeps or
        // brings it inside keeps following.
        let playhead_x = (self.cursor() - self.scroll_t) * self.pps;
        if user_moved {
            self.follow = playhead_x >= 0.0 && playhead_x <= view_w * 0.95;
        }
        if self.reveal {
            self.follow = true;
        }
        if (self.playing || self.reveal) && self.follow && !self.mid_pan && (playhead_x > view_w * 0.95 || playhead_x < 0.0) {
            // Leaving to the right the playhead comes in near the left edge; leaving to the
            // left, near the right one, and never before time zero.
            self.scroll_t = match playhead_x < 0.0 {
                true => (self.cursor() - 0.95 * self.view_dur).max(0.0),
                false => (self.cursor() - 0.05 * self.view_dur).clamp(0.0, max_t.max(self.cursor() - 0.9 * self.view_dur)),
            };
        }
        self.reveal = false;
    }
}
