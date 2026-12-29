//! Where the main window was, kept once for the app in `window.json` beside `settings.json`:
//! Moody opens every project in the same window, so its place is not a project's (the other
//! windows' are, `viewfile.rs`). A file of its own, because it is written each time the window
//! was moved, and `settings.json` holds what a second Moody may have written meanwhile.
//!
//! The screens are looked at here too, for every window: one kept where no screen is any
//! more would open where nobody can reach it (`reachable`).
//!
//! On Wayland an app neither knows nor sets where its windows are: there only the size,
//! maximised and full screen come back.

use crate::app::App;
use eframe::egui::{self, Pos2, Rect, Vec2, pos2, vec2};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The main window's size the first time it opens.
const FIRST_SIZE: Vec2 = vec2(1440.0, 900.0);
/// How high the strip at a window's top is that it is moved by, and how much of that strip a
/// screen has to show.
const GRAB_H: f32 = 28.0;
const GRAB_LEAST: Vec2 = vec2(100.0, 14.0);
/// The window stays where it is this long before it is written down: while it goes to full
/// screen or is maximised it may already have the size and not yet say so.
const SETTLE: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MainPlace {
    /// Where and how big it is when neither maximised nor in full screen, in points.
    pos: Option<Pos2>,
    size: Vec2,
    /// Pixels per point there: X11 and Windows place windows in pixels.
    scale: f32,
    maximised: bool,
    full_screen: bool,
}

impl Default for MainPlace {
    fn default() -> Self {
        Self { pos: None, size: FIRST_SIZE, scale: 1.0, maximised: false, full_screen: false }
    }
}

impl MainPlace {
    /// What the file at `path` says; what cannot be read is as for a first start.
    fn read(path: &Path) -> Self {
        let read = std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let read = read.unwrap_or(Value::Null);
        let pair = |key: &str| {
            let list = read.get(key)?.as_array()?;
            Some((list.first()?.as_f64()? as f32, list.get(1)?.as_f64()? as f32))
        };
        let flag = |key: &str| read.get(key).and_then(Value::as_bool).unwrap_or(false);
        let first = Self::default();
        let sane = |v: &f32| (100.0..=20_000.0).contains(v);
        let scale = read.get("scale").and_then(Value::as_f64).map(|s| s as f32).filter(|s| (0.25..=16.0).contains(s));
        Self {
            pos: pair("pos").filter(|(x, y)| x.abs() <= 1e6 && y.abs() <= 1e6).map(|(x, y)| pos2(x, y)),
            size: pair("size").filter(|(w, h)| sane(w) && sane(h)).map_or(first.size, |(w, h)| vec2(w, h)),
            scale: scale.unwrap_or(first.scale),
            maximised: flag("maximised"),
            full_screen: flag("full_screen"),
        }
    }

    /// Best effort, as the view file: a place that cannot be kept is not worth a message.
    fn write(&self, path: &Path) {
        let text = json!({
            "pos": self.pos.map(|p| [p.x, p.y]), "size": [self.size.x, self.size.y], "scale": self.scale,
            "maximised": self.maximised, "full_screen": self.full_screen,
        });
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, serde_json::to_string_pretty(&text).unwrap_or_default() + "\n");
    }

    /// The window as it is now; while it is maximised or in full screen its own place and
    /// size stay what they were. None while it is minimised.
    fn now(self, ctx: &egui::Context, screens: &[Rect]) -> Option<Self> {
        ctx.input(|i| {
            let info = i.viewport();
            // Without a place it is minimised, or on Wayland.
            if info.minimized == Some(true) || (info.outer_rect.is_none() && !cfg!(target_os = "linux")) {
                return None;
            }
            let full_screen = match info.outer_rect.filter(|_| cfg!(target_os = "linux")) {
                // On X11 winit only knows what Moody asked for, not what the window manager
                // did: in full screen is a window without a frame that is a whole screen.
                Some(outer) => info.inner_rect == Some(outer) && screens.iter().any(|screen| same(*screen, outer)),
                None => info.fullscreen.unwrap_or(false),
            };
            // macOS is not asked after the start (egui: it can hang there); a zoomed window
            // is then one of that size, which comes back the same.
            let maximised = !cfg!(target_os = "macos") && info.maximized.unwrap_or(false);
            if full_screen || maximised {
                return Some(Self { full_screen, maximised: if full_screen { self.maximised } else { true }, ..self });
            }
            Some(Self {
                // Wayland does not say: what X11 said last is kept.
                pos: info.outer_rect.map(|r| r.min).or(self.pos),
                size: info.inner_rect.map_or(i.viewport_rect().size(), |r| r.size()),
                scale: info.native_pixels_per_point.unwrap_or(self.scale),
                maximised,
                full_screen,
            })
        })
    }
}

/// Whether two rects are one but for the rounding of pixels to points.
fn same(a: Rect, b: Rect) -> bool {
    (a.min - b.min).abs().max_elem() < 1.0 && (a.max - b.max).abs().max_elem() < 1.0
}

/// Whether a window at `pos`, `width` wide, can be taken by its top on one of `screens`.
/// Without screens to ask it is left where it was.
pub(crate) fn reachable(pos: Pos2, width: f32, screens: &[Rect]) -> bool {
    let top = Rect::from_min_size(pos, vec2(width, GRAB_H));
    screens.is_empty()
        || screens.iter().any(|screen| {
            let seen = screen.intersect(top).size();
            seen.x >= GRAB_LEAST.x.min(width) && seen.y >= GRAB_LEAST.y
        })
}

/// A second window's place and size as they are asked of the system: where no screen shows
/// it the system says where, and it is no bigger than the biggest screen.
pub(crate) fn fit(pos: Option<Pos2>, size: Vec2, screens: &[Rect]) -> (Option<Pos2>, Vec2) {
    if pos.is_none_or(|pos| reachable(pos, size.x, screens)) {
        return (pos, size);
    }
    let most = screens.iter().map(|s| s.size()).max_by(|a, b| (a.x * a.y).total_cmp(&(b.x * b.y)));
    (None, most.map_or(size, |most| size.min(most)))
}

/// The main window's place as it is followed; idle until the real window is there.
#[derive(Default)]
pub(crate) struct MainWindow {
    /// `window.json`, once the window is followed.
    file: Option<PathBuf>,
    /// What the file says.
    kept: MainPlace,
    /// The last seen, and since when.
    seen: MainPlace,
    since: f64,
    /// Maximised or full screen is still to be asked for, in the frame after this one (by
    /// egui's count): a window not shown yet does not take it on X11 and macOS.
    due: bool,
    first: Option<u64>,
}

/// The window's file, beside the one that holds what Moody remembers of this machine.
fn file_beside(machine: &Path) -> PathBuf {
    machine.with_file_name("window.json")
}

/// The main window as it is asked of the system before there is one.
pub(crate) fn ask(builder: egui::ViewportBuilder, machine: &Path) -> egui::ViewportBuilder {
    let kept = MainPlace::read(&file_beside(machine));
    // Elsewhere a maximised window that is then moved is no longer maximised.
    let builder = builder.with_inner_size(kept.size).with_maximized(kept.maximised && cfg!(target_os = "linux"));
    match kept.pos {
        Some(pos) => builder.with_position(pos),
        None => builder,
    }
}

/// The screens of the system, in points as a window on each has them. A macro, because the
/// window's type is winit's, which Moody does not name.
#[cfg(not(target_family = "wasm"))]
macro_rules! screens_of {
    ($window:expr) => {
        $window
            .available_monitors()
            .map(|m| {
                let (at, size, scale) = (m.position(), m.size(), m.scale_factor() as f32);
                Rect::from_min_size(pos2(at.x as f32, at.y as f32) / scale, vec2(size.width as f32, size.height as f32) / scale)
            })
            .collect::<Vec<Rect>>()
    };
}

impl App {
    /// The real window is there and not shown yet: it goes where it was, or to the middle
    /// of the first screen when no screen is there any more, and is followed from here on.
    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn place_main_window(&mut self, cc: &eframe::CreationContext<'_>) {
        self.follow_main_window();
        // Not right over the windows of the other songs.
        let others = self.window_count() % 8;
        let main = &mut self.main_window;
        if others > 0 {
            main.kept.pos = main.kept.pos.map(|pos| pos + vec2(1.0, 1.0) * GRAB_H * others as f32);
            (main.kept.full_screen, main.due) = (false, main.kept.maximised);
            main.seen = main.kept;
        }
        let Some(window) = cc.winit_window() else { return };
        self.screens = screens_of!(window);
        // Asked again: Windows takes the pixels of the screen the window was made on for a
        // first place, and macOS may leave it off the second screen. An error is Wayland.
        let (Some(pos), Ok(mut at)) = (self.main_window.kept.pos, window.outer_position()) else { return };
        let size = self.main_window.kept.size;
        if reachable(pos, size.x, &self.screens) {
            // winit takes points on macOS, and turns these pixels into them by this scale.
            let scale = if cfg!(target_os = "macos") { window.scale_factor() as f32 } else { self.main_window.kept.scale };
            (at.x, at.y) = ((pos.x * scale).round() as i32, (pos.y * scale).round() as i32);
        } else if let Some(screen) = window.primary_monitor().or_else(|| window.available_monitors().next()) {
            let (corner, room, scale) = (screen.position(), screen.size(), screen.scale_factor() as f32);
            let least = crate::topbar::LEAST_WINDOW;
            let size = size.min(vec2(room.width as f32, room.height as f32) / scale).max(least.into());
            let mut asked = window.inner_size();
            // The window has the scale of the screen it was made on until it is moved.
            let own = window.scale_factor() as f32;
            (asked.width, asked.height) = ((size.x * own).round() as u32, (size.y * own).round() as u32);
            let _ = window.request_inner_size(asked);
            let gap = |room: u32, size: f32| ((room as f32 - size * scale) / 2.0).max(0.0) as i32;
            (at.x, at.y) = (corner.x + gap(room.width, size.x), corner.y + gap(room.height, size.y));
            if cfg!(target_os = "macos") {
                let points = |v: i32| (v as f32 / scale * own).round() as i32;
                (at.x, at.y) = (points(at.x), points(at.y));
            }
        }
        window.set_outer_position(at);
    }

    /// Keeps where the main window is from here on: the real window's, and a test's of this.
    pub fn follow_main_window(&mut self) {
        let file = file_beside(&self.machine_path);
        let kept = MainPlace::read(&file);
        let due = kept.maximised || kept.full_screen;
        self.main_window = MainWindow { file: Some(file), kept, seen: kept, since: 0.0, due, first: None };
    }

    /// The screens there are, in points: the real window's, and a test's.
    pub fn set_screens(&mut self, screens: Vec<Rect>) {
        self.screens = screens;
    }

    /// Asks the system for its screens again, once a second at most: one can come or go.
    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn watch_screens(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let now = ctx.input(|i| i.time);
        if now - self.screens_seen >= 1.0
            && let Some(window) = frame.winit_window()
        {
            self.screens_seen = now;
            self.screens = screens_of!(window);
        }
    }

    /// Once a frame: what is still to be asked of the window, and where it is by now.
    pub(crate) fn tick_main_window(&mut self, ctx: &egui::Context, now: f64) {
        let main = &mut self.main_window;
        if main.file.is_none() {
            return;
        }
        if main.due {
            let frame = ctx.cumulative_frame_nr();
            if frame > *main.first.get_or_insert(frame) {
                main.due = false;
                if main.kept.full_screen {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                }
                main.since = now;
            }
            return ctx.request_repaint();
        }
        let Some(place) = main.kept.now(ctx, &self.screens) else { return };
        if place != main.seen {
            (main.seen, main.since) = (place, now);
        }
        if main.seen != main.kept {
            let left = main.since + SETTLE - now;
            if left > 0.0 {
                ctx.request_repaint_after_secs(left as f32);
            } else {
                self.keep_main_window();
            }
        }
    }

    /// Writes where the main window is, if that changed.
    pub(crate) fn keep_main_window(&mut self) {
        let main = &mut self.main_window;
        if let Some(file) = main.file.as_ref().filter(|_| main.seen != main.kept) {
            main.seen.write(file);
            main.kept = main.seen;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_reachable_where_a_screen_shows_enough_of_its_top() {
        let laptop = Rect::from_min_size(Pos2::ZERO, vec2(1512.0, 982.0));
        let left = Rect::from_min_size(pos2(-2560.0, -200.0), vec2(2560.0, 1440.0));
        assert!(reachable(pos2(-2000.0, 100.0), 1440.0, &[laptop, left]));
        assert!(!reachable(pos2(-2000.0, 100.0), 1440.0, &[laptop]), "its screen is gone");
        assert!(reachable(pos2(-1300.0, 100.0), 1440.0, &[laptop]), "140 points of it show");
        assert!(!reachable(pos2(-1400.0, 100.0), 1440.0, &[laptop]));
        assert!(!reachable(pos2(100.0, -40.0), 1440.0, &[laptop]), "its bar is over the top");
        assert!(!reachable(pos2(100.0, 975.0), 1440.0, &[laptop]), "its bar is under the foot");
        assert!(reachable(pos2(9000.0, 0.0), 1440.0, &[]), "no screens to ask");
    }

    #[test]
    fn a_second_window_whose_screen_is_gone_is_the_systems_to_place_and_no_bigger_than_a_screen() {
        let laptop = Rect::from_min_size(Pos2::ZERO, vec2(1512.0, 982.0));
        let (there, gone) = (Some(pos2(20.0, 30.0)), Some(pos2(3000.0, 30.0)));
        assert_eq!(fit(there, vec2(2000.0, 700.0), &[laptop]), (there, vec2(2000.0, 700.0)));
        assert_eq!(fit(gone, vec2(2000.0, 700.0), &[laptop]), (None, vec2(1512.0, 700.0)));
        assert_eq!(fit(None, vec2(800.0, 700.0), &[laptop]), (None, vec2(800.0, 700.0)));
    }

    #[test]
    fn a_file_that_makes_no_sense_opens_the_window_as_the_first_time() {
        let dir = std::env::temp_dir().join(format!("moody-window-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("window.json");
        assert_eq!(MainPlace::read(&path), MainPlace::default());
        for bad in ["", "[]", r#"{"size": [0, 0], "pos": ["a"], "scale": 0}"#, r#"{"size": [1e9, 900], "pos": [1e9, 0]}"#] {
            std::fs::write(&path, bad).unwrap();
            assert_eq!(MainPlace::read(&path), MainPlace::default(), "{bad}");
        }
        let place = MainPlace {
            pos: Some(pos2(-900.0, 40.5)),
            size: vec2(1200.0, 800.0),
            scale: 2.0,
            maximised: false,
            full_screen: true,
        };
        place.write(&path);
        assert_eq!(MainPlace::read(&path), place);
        let _ = std::fs::remove_dir_all(dir);
    }
}
