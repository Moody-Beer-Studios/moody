//! A built-in's window (the design page's `plugins`): the panel the detail column draws,
//! under a host bar with a bypass switch, the track it is on and a cross. It is drawn inside
//! the main window, so it is never lost behind it, stays open until it is closed, and does
//! not follow the selection. A pedal board's is a window of the system's instead, as a
//! plug-in's editor is (`panelwindow.rs` runs it), where the system gives them. A double click on a built-in in the mixer opens one, and so
//! do an fx's menu and V; the column stays for going through the mix strip by strip.
//!
//! It is the same panel in two places: the rows, the picture and the presses on them are
//! `detail.rs`'s, handed the window's rect and its own scroll.

use super::*;
use crate::gestures::Kind;
use crate::gestures::mixer as places;
use crate::kit::{button, tag, twosettings};
use crate::pointer::Part;
use crate::versionlist::At;
use eframe::egui::Vec2;
use moody_draw::fxview::window as fxwindow;

pub(crate) const OPEN_WINDOW: &str = "fx.open_window";
pub(crate) const TOGGLE_WINDOWS: &str = "fx.toggle_windows";
const HOST_H: f32 = fxwindow::BAR_H;
/// The tallest a window is: an EQ's rows scroll under its picture.
const MOST_H: f32 = fxwindow::MOST_H;
/// The least a window with *A | B* in its bar is wide.
const SETTINGS_W: f32 = 248.0;
/// Room at the left of a window of its own's bar for the system's lights.
const OWN_LIGHTS_W: f32 = 76.0;

struct FxWindow {
    fx: FxId,
    pos: Pos2,
    /// How far its rows are scrolled.
    scroll: f32,
    /// A pedal board's is a window of the system's, as a plug-in's editor is: the rect its
    /// panel had there in the last frame, in that window's own points.
    own: Option<Rect>,
    /// How wide its name and the arrow after it were drawn: the button that asks what
    /// replaces it.
    name_w: f32,
    /// Where the chip of its track begins: the button that learns MIDI is before it.
    chip_x: f32,
}

/// The windows open, the last on top.
#[derive(Default)]
pub(crate) struct FxWindows {
    open: Vec<FxWindow>,
    /// The window held by its bar, and where in it.
    held: Option<(FxId, Vec2)>,
    /// Where the pointer was last, for the cross under it.
    hover: Option<Pos2>,
    /// The window the pointer is over, the topmost, and where.
    pub(super) over: Option<(FxId, Pos2)>,
}

/// Where a window is.
#[derive(Clone, Debug)]
pub struct FxWindowLayout {
    pub fx: FxId,
    pub rect: Rect,
    pub bar: Rect,
    pub bypass: Rect,
    /// *A | B* after it, on what has settings to compare.
    pub settings: Option<Rect>,
    pub close: Rect,
    /// The fx's name and its arrow, which ask what replaces it.
    pub name: Rect,
    /// The version it plays, after its name, where it has more than one.
    pub version: Option<Rect>,
    /// The button that learns MIDI, before the track's chip; none on the monitor's fx.
    pub midi: Option<Rect>,
    pub params: ParamsLayout,
}

impl App {
    /// The built-ins that have a window open, the one on top last.
    pub fn fx_windows(&self) -> Vec<FxId> {
        self.mixer.windows.open.iter().map(|w| w.fx).collect()
    }

    /// Where the window of `fx` is, while it is open.
    pub fn fx_window(&self, fx: FxId) -> Option<FxWindowLayout> {
        let n = self.mixer.windows.open.iter().position(|w| w.fx == fx)?;
        self.fx_window_layout(n)
    }

    fn fx_window_layout(&self, n: usize) -> Option<FxWindowLayout> {
        let window = self.mixer.windows.open.get(n)?;
        let (fx, pos) = (window.fx, window.pos);
        if let Some(room) = window.own {
            // As big as the window of its own is. Its bar is the window's title bar, as a
            // plug-in's editor has it: the system's lights, the switch, the name and the
            // track. The panel's own head, which would say the same, lies under it.
            let (bar_h, lights) = match self.title_bar {
                true => (crate::titlebar::HEIGHT, OWN_LIGHTS_W),
                false => (HOST_H, 4.0),
            };
            let panel = Rect::from_min_max(room.min + vec2(0.0, bar_h - PARAMS_HEAD), room.max);
            let params = self.params_layout_at(fx, panel, window.scroll, true);
            let bar = Rect::from_min_size(room.min, vec2(room.width(), bar_h));
            let bypass = Rect::from_center_size(pos2(room.left() + lights + 9.0, bar.center().y), vec2(18.0, 18.0));
            // The system's frame closes it: no cross of its own.
            let close = Rect::from_min_size(pos2(bar.right() - 4.0, bar.top()), Vec2::ZERO);
            let settings = self.settings_of(fx).map(|_| fxwindow::settings_rect(bar, bypass));
            let name = name_of(bar, bypass, settings, window.name_w);
            let version = self.version_after(fx, name);
            let midi = self.learn_button(fx, bar, window.chip_x);
            return Some(FxWindowLayout { fx, rect: room, bar, bypass, settings, close, name, version, midi, params });
        }
        let board = self.find_fx(fx).is_some_and(|(_, slot)| moody_core::board::is_board(&slot));
        let (w, most) = match board {
            true => (board::BOARD_W, board::BOARD_MOST_H),
            false => (self.fx_window_w(fx), MOST_H),
        };
        let panel = |h: f32| Rect::from_min_size(pos + vec2(0.0, HOST_H), vec2(w, h));
        // As tall as its picture and rows are, up to the most; its rows scrolled by its own
        // scroll, not the column's.
        let whole = self.params_layout_at(fx, panel(most - HOST_H), window.scroll, true);
        let above = whole.list.top() - whole.rect.top();
        // A picture beside the rows (a Drum machine's pads) is seen whole.
        let beside = whole.view.filter(|v| v.right() < whole.list.left()).map_or(0.0, |v| v.bottom() + 8.0 - whole.rect.top());
        let foot = if whole.foot.is_some() { twosettings::FOOT_H } else { 0.0 };
        let h = (above + whole.list_h + 4.0 + foot).max(beside).min(most - HOST_H);
        let params = if h < most - HOST_H { self.params_layout_at(fx, panel(h), window.scroll, true) } else { whole };
        let rect = Rect::from_min_max(pos, params.rect.max);
        let bar = Rect::from_min_size(pos, vec2(w, HOST_H));
        let (bypass, close) = fxwindow::bar_buttons(bar, self.closes_left());
        let settings = self.settings_of(fx).map(|_| fxwindow::settings_rect(bar, bypass));
        let name = name_of(bar, bypass, settings, window.name_w);
        let version = self.version_after(fx, name);
        let midi = self.learn_button(fx, bar, window.chip_x);
        Some(FxWindowLayout { fx, rect, bar, bypass, settings, close, name, version, midi, params })
    }

    /// The button that learns MIDI in `bar`, before the chip at `chip` from its left.
    fn learn_button(&self, fx: FxId, bar: Rect, chip: f32) -> Option<Rect> {
        (chip > 0.0 && self.monitor_slot(fx).is_none()).then(|| fxwindow::learn_rect(bar, bar.left() + chip))
    }

    /// The button of the version `fx` plays, after its `name` in a window's bar; none where
    /// there is no choice.
    fn version_after(&self, fx: FxId, name: Rect) -> Option<Rect> {
        let (now, _) = self.version_of(fx, At::Window)?;
        let size = vec2(button::version_width(now), button::VERSION_H);
        Some(Rect::from_min_size(pos2(name.right() + 2.0, name.center().y - size.y * 0.5), size))
    }

    /// How wide the window of `fx` is: a pedal board's and a Drum machine's are wide.
    pub(super) fn fx_window_w(&self, fx: FxId) -> f32 {
        match self.find_fx(fx).and_then(|(_, slot)| builtin_name(&slot)) {
            Some(moody_model::board::BOARD) => board::BOARD_W,
            Some(moody_dsp::fx::drums::NAME) => DRUMS_WINDOW_W,
            Some(moody_core::drums::PIANO) => PIANO_WINDOW_W,
            // Room for *A | B* beside the name.
            _ if self.settings_of(fx).is_some() => self.panel_w(fx).max(SETTINGS_W),
            _ => self.panel_w(fx),
        }
    }

    /// Scrolls the rows of the window of `fx` to `scroll`.
    pub(super) fn scroll_fx_window(&mut self, fx: FxId, scroll: f32) {
        if let Some(window) = self.mixer.windows.open.iter_mut().find(|w| w.fx == fx) {
            window.scroll = scroll;
        }
    }

    /// What a window's bar names as where `fx` is: its track, the master or the monitor.
    pub(crate) fn fx_place_name(&self, chain: Option<TrackId>, fx: FxId) -> String {
        match chain {
            Some(id) => self.session.project().track(id).map_or(String::new(), |t| t.props.name.clone()),
            None if self.monitor_slot(fx).is_some() => "Monitor".into(),
            None => "Master".into(),
        }
    }

    /// The colour of the track an fx is on, for the dot of its window's track chip: none for
    /// the master and the monitor.
    pub(crate) fn fx_place_colour(&self, chain: Option<TrackId>) -> Option<egui::Color32> {
        let project = self.session.project();
        let track = project.track(chain?)?;
        let [r, g, b] = self.track_colour(&project.tracks_flat(), track);
        Some(egui::Color32::from_rgb(r, g, b))
    }

    /// Runs `f` with the rows of the panel scrolled as window `n`'s are: the panel's code
    /// knows one scroll, the column's.
    fn in_fx_window<R>(&mut self, n: usize, f: impl FnOnce(&mut Self) -> R) -> R {
        let own = self.mixer.windows.open.get(n).map_or(0.0, |w| w.scroll);
        let column = std::mem::replace(&mut self.mixer.param_scroll, own);
        let out = f(self);
        let own = std::mem::replace(&mut self.mixer.param_scroll, column);
        if let Some(window) = self.mixer.windows.open.get_mut(n) {
            window.scroll = own;
        }
        out
    }

    /// `fx.open_window`: the window of a built-in, opened or brought to the front; a
    /// plug-in's own editor.
    pub(crate) fn open_fx_window(&mut self, fx: FxId) {
        let Some((_, slot)) = self.find_fx(fx) else {
            self.message = "that fx is not in the project".into();
            return;
        };
        if is_plugin(&slot) {
            return self.open_editor_of(fx);
        }
        let windows = &mut self.mixer.windows.open;
        match windows.iter().position(|w| w.fx == fx) {
            Some(n) => {
                let window = windows.remove(n);
                windows.push(window);
                self.out.raise_board = Some(fx);
            }
            None => {
                // Each new one a step down and right of the last, from the lanes' corner.
                let lanes = self.layout().lanes;
                let step = 28.0 * (self.mixer.windows.open.len() % 8) as f32;
                let mut pos = lanes.left_top() + vec2(40.0 + step, 24.0 + step);
                // A wide one (a pedal board's) is kept within the lanes where it can be.
                let w = self.fx_window_w(fx);
                pos.x = pos.x.min(lanes.right() - w).max(8.0);
                self.mixer.windows.open.push(FxWindow { fx, pos, scroll: 0.0, own: None, name_w: 0.0, chip_x: 0.0 });
                self.out.raise_board = Some(fx);
            }
        }
    }

    /// The built-ins' windows open, bottom first, and where: for the view file.
    pub(crate) fn kept_fx_windows(&self) -> Vec<crate::viewfile::FxPlace> {
        let own = |fx: FxId| {
            let (pos, size) = self.out.board_places.get(&fx)?;
            Some((pos.map(|p| (p.x as f64, p.y as f64)), (size.x as f64, size.y as f64)))
        };
        let place =
            |w: &FxWindow| crate::viewfile::FxPlace { fx: w.fx, pos: Some((w.pos.x as f64, w.pos.y as f64)), own: own(w.fx) };
        self.mixer.windows.open.iter().map(place).collect()
    }

    /// The fx windows the view kept, as a project opens: the built-ins' where they were,
    /// the plug-ins' editors once their plug-in has loaded.
    pub(crate) fn restore_fx_windows(&mut self, built_ins: &[crate::viewfile::FxPlace], editors: &[crate::viewfile::FxPlace]) {
        self.mixer.windows.open.clear();
        for kept in built_ins {
            if self.find_fx(kept.fx).is_some_and(|(_, slot)| !is_plugin(&slot)) {
                let pos = kept.pos.map_or(pos2(200.0, 160.0), |(x, y)| pos2(x as f32, y as f32));
                self.mixer.windows.open.push(FxWindow { fx: kept.fx, pos, scroll: 0.0, own: None, name_w: 0.0, chip_x: 0.0 });
                if let Some((pos, size)) = kept.own {
                    let pos = pos.map(|(x, y)| pos2(x as f32, y as f32));
                    self.out.board_places.insert(kept.fx, (pos, vec2(size.0 as f32, size.1 as f32)));
                }
            }
        }
        self.editors_due = editors.iter().map(|kept| (kept.fx, kept.pos)).collect();
    }

    /// The editors kept open over the last close, opened as their plug-ins come to run.
    /// One whose fx is gone, or whose plug-in has no editor, is let go.
    pub(crate) fn reopen_editors(&mut self) {
        if self.editors_due.is_empty() {
            return;
        }
        for (fx, pos) in std::mem::take(&mut self.editors_due) {
            if self.find_fx(fx).is_none() {
                continue;
            }
            if !self.plugins.is_running(fx) || self.plugins.is_loading(fx) {
                self.editors_due.push((fx, pos));
                continue;
            }
            if let Some(pos) = pos {
                self.plugins.set_editor_place(fx, pos);
            }
            self.open_plugin_editor(fx);
        }
    }

    /// Where `fx` stands, and whether its window or editor is open: what `follow_replaced`
    /// needs once `fx.replace` has put another in its place.
    pub(crate) fn replacing(&self, fx: FxId) -> Option<Replacing> {
        let (track, _) = self.find_fx(fx)?;
        let index = super::chain_of(self, track).iter().position(|s| s.id == fx)?;
        let editor = self.plugins.with_handle(fx, |h| h.editor_is_open()) == Some(true);
        let place = self.plugins.open_editors().into_iter().find(|(id, _)| *id == fx).and_then(|(_, place)| place);
        Some(Replacing { fx, track, index, editor, place })
    }

    /// After `fx.replace`: a built-in's window shows the new fx where the old one's was; an
    /// editor that was open opens the new one's, a plug-in's once it runs.
    pub(crate) fn follow_replaced(&mut self, was: Replacing) {
        let Some(new) = super::chain_of(self, was.track).get(was.index).map(|s| (s.id, is_plugin(s))) else { return };
        if new.0 == was.fx {
            return;
        }
        let window = self.mixer.windows.open.iter().position(|w| w.fx == was.fx);
        match (window, new.1) {
            (Some(n), false) => {
                self.mixer.windows.open[n].fx = new.0;
                self.mixer.windows.open[n].scroll = 0.0;
                self.out.raise_board = Some(new.0);
            }
            (Some(n), true) => {
                self.mixer.windows.open.remove(n);
                self.editors_due.push((new.0, None));
            }
            (None, false) if was.editor => self.open_fx_window(new.0),
            (None, true) if was.editor => self.editors_due.push((new.0, was.place)),
            (None, _) => {}
        }
    }

    pub(crate) fn close_fx_windows(&mut self) {
        self.mixer.windows.open.clear();
        self.mixer.windows.held = None;
    }

    /// `fx.toggle_windows` (V): the windows of the selected tracks' instruments and fx,
    /// built-ins and plug-ins alike; or none of them, when they are all open.
    pub(crate) fn toggle_fx_windows(&mut self) {
        let project = self.session.project();
        let selected = &self.session.view().selection.tracks;
        let slots: Vec<(FxId, bool)> = project
            .tracks_flat()
            .into_iter()
            .filter(|(track, _)| selected.contains(&track.id))
            .flat_map(|(track, _)| track.props.fx.iter().map(|slot| (slot.id, is_plugin(slot))))
            .collect();
        if slots.is_empty() {
            self.message = "select a track with an instrument or fx".into();
            return;
        }
        let is_open = |app: &App, (fx, plugin): (FxId, bool)| match plugin {
            true => app.plugins.with_handle(fx, |h| h.editor_is_open()) == Some(true),
            false => app.mixer.windows.open.iter().any(|w| w.fx == fx),
        };
        // A plug-in without an editor, or one not running, cannot be open: it does not count.
        let all = slots.iter().all(|slot| is_open(self, *slot) || (slot.1 && !self.plugins.is_running(slot.0)));
        if all {
            self.mixer.windows.open.retain(|w| !slots.iter().any(|(fx, _)| *fx == w.fx));
            for (fx, _) in slots.iter().filter(|(_, plugin)| *plugin) {
                self.plugins.with_handle(*fx, |h| h.close_editor());
            }
            return;
        }
        for (fx, plugin) in slots {
            match plugin {
                true if self.plugins.is_running(fx) || self.plugins.is_loading(fx) => {
                    self.open_plugin_editor(fx);
                }
                true => {}
                false if !is_open(self, (fx, false)) => self.open_fx_window(fx),
                false => {}
            }
        }
    }

    /// The windows take the pointer before what lies under them asks for it.
    pub(crate) fn fx_windows_pointer(&mut self, ctx: &egui::Context) {
        self.read_open_fx(ctx);
        self.follow_ties(ctx);
        // A window whose fx left the project goes with it.
        let gone: Vec<FxId> = self.fx_windows().into_iter().filter(|fx| self.find_fx(*fx).is_none()).collect();
        self.mixer.windows.open.retain(|w| !gone.contains(&w.fx));
        // A pedal board's window is one of the system's where it gives them, else inside.
        let windows = self.out.windows;
        let boards: Vec<bool> = self
            .mixer
            .windows
            .open
            .iter()
            .map(|w| self.find_fx(w.fx).is_some_and(|(_, s)| moody_core::board::is_board(&s)))
            .collect();
        for (window, board) in self.mixer.windows.open.iter_mut().zip(boards) {
            match (board && windows, window.own) {
                (true, None) => window.own = Some(Rect::from_min_size(Pos2::ZERO, vec2(board::BOARD_W, board::BOARD_MOST_H))),
                (false, Some(_)) => window.own = None,
                _ => {}
            }
        }
        self.take_chosen();
        // A press anywhere but a board's graph gives Backspace and Delete back. A press in a
        // board's window of its own reaches this window as one elsewhere: that window has
        // said already whether it was on the graph.
        if self.hand.went_down() && !self.pressed_in_board_window() {
            self.mixer.board_keys = None;
            self.mixer.board_cable = None;
        }
        self.fx_windows_pointer_in(ctx, None);
    }

    /// The built-ins' windows inside the main one (`own` none), or the window of its own of
    /// the board `own`, take the pointer of the window they are in.
    pub(crate) fn fx_windows_pointer_in(&mut self, ctx: &egui::Context, own: Option<FxId>) {
        let count = self.mixer.windows.open.len();
        let screen = ctx.content_rect();
        let (mut press, mut over, mut last, mut right) = (None, None, None, None);
        for n in (0..count).rev() {
            let window = &self.mixer.windows.open[n];
            if window.own.map(|_| window.fx) != own {
                continue;
            }
            let Some(layout) = self.fx_window_layout(n) else { continue };
            let pointer = self.pointer_in(Part::FxWindows, layout.rect);
            if let Some(p) = pointer.over.filter(|_| pointer.secondary) {
                right = Some((p, layout.clone()));
            }
            if let Some(p) = pointer.press() {
                press = Some((n, p, layout.clone()));
            }
            if over.is_none()
                && let Some(p) = pointer.over
            {
                over = Some((n, p, layout));
            }
            last = Some(pointer);
        }
        self.mixer.windows.over = over.as_ref().map(|(_, p, layout)| (layout.fx, *p));
        let Some(pointer) = last else { return };
        // A file dropped on a convolution's, a cab's or an amp's picture is what it plays.
        if let Some((fx, pad)) = over.as_ref().and_then(|(_, p, layout)| self.pad_in(&layout.params, *p))
            && self.files_dropped()
        {
            let dropped = self.take_dropped(Part::FxWindows);
            self.drop_on_pad(fx, pad, dropped.iter().map(|f| f.path().to_path_buf()).collect());
        }
        if let Some((fx, node, place)) = over.as_ref().and_then(|(_, p, layout)| self.file_taker_in(&layout.params, *p))
            && self.files_dropped()
        {
            let dropped = self.take_dropped(Part::FxWindows);
            if let Some(path) = dropped.first().map(|f| f.path().to_path_buf()) {
                self.did(place, Kind::Drop);
                let args = json!({ "fx": fx.to_string(), "path": path.to_string_lossy(), "node": node });
                self.run_command("fx.set_file", args);
            }
        }
        self.mixer.windows.hover = pointer.hover;
        // A tooltip is drawn by the main window only.
        if let Some((_, _, layout)) = over.as_ref().filter(|_| own.is_none() && press.is_none()) {
            let buttons = layout
                .version
                .map(|r| (At::Window, r))
                .into_iter()
                .chain(layout.params.version.map(|r| (layout.params.version_at(), r)));
            for (at, rect) in buttons {
                self.version_tip(&pointer, layout.fx, at, rect);
            }
            self.settings_tips(&pointer, layout);
            if let Some(rect) = layout.midi {
                let says = "Control by MIDI: press a value, then turn a knob for it";
                self.tip(&pointer, rect, says.to_string(), crate::mixer::LEARN);
            }
        }
        // A press anywhere but in the value being typed sets it.
        let typing = self.mixer.edit.as_ref().and_then(|e| e.param).filter(|(fx, _)| self.fx_window(*fx).is_some());
        if let Some((fx, desc)) = typing.filter(|_| pointer.pressed || press.is_some()) {
            let field = self.fx_window(fx).and_then(|l| l.params.value_field(&desc));
            if !pointer.hover.is_some_and(|p| field.is_some_and(|f| f.contains(p))) {
                self.finish_level_edit(true);
            }
        }
        if let Some((p, layout)) = right {
            match layout.settings.is_some_and(|r| r.contains(p)) {
                true => {
                    self.did(places::WINDOW_SETTINGS, Kind::Right);
                    self.open_context_on(p, crate::context::Target::Settings(layout.fx));
                }
                false => self.right_in_panel(&layout.params, p, pointer.now),
            }
        }
        if let Some((n, p, layout)) = press {
            self.mixer.board_keys = None;
            self.mixer.board_cable = None;
            self.fx_window_press(n, p, &layout, pointer.now);
            // A window of its own is moved by the system, as by its title bar.
            if own.is_some() && self.mixer.windows.held.take().is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                self.hand.hand_over();
            }
            self.mixer.finer = crate::finer::Finer::new(p, pointer.mods.shift);
        }
        if let (true, Some(p)) = (pointer.down, pointer.hover) {
            match self.mixer.windows.held {
                Some((fx, at)) => {
                    if let Some(window) = self.mixer.windows.open.iter_mut().find(|w| w.fx == fx) {
                        // Its bar stays within the window, where it can be reached.
                        let to = p - at;
                        let to = pos2(
                            to.x.clamp(screen.left() - 200.0, screen.right() - 60.0),
                            to.y.clamp(screen.top(), screen.bottom() - HOST_H),
                        );
                        if to != window.pos {
                            window.pos = to;
                            self.does(Kind::Drag);
                        }
                    }
                }
                None => self.mixer_drag(p, None, pointer.mods),
            }
        }
        if pointer.released {
            match self.mixer.windows.held.take() {
                Some(_) => {}
                None => self.mixer_release(pointer.hover, pointer.now),
            }
        }
        // The wheel sets the Q of the band under it, or scrolls the rows.
        let Some((n, p, layout)) = over else { return };
        for event in self.turned(&pointer) {
            // Over a board's graph the wheel and a pinch move and zoom it.
            if let Some(board) = layout.params.board.as_ref().filter(|b| b.canvas.contains(p)) {
                self.turn_board(board, p, &event);
                continue;
            }
            if !matches!(event, egui::Event::MouseWheel { .. }) {
                continue;
            }
            let d = crate::scroll::wheel(std::slice::from_ref(&event));
            if let Some((fx, band)) = self.eq_handle_in(&layout.params, p) {
                self.did(places::EQ_POINT, Kind::Wheel);
                self.wheel_q(fx, band, d.y, pointer.now);
                continue;
            }
            let most = (layout.params.list_h - layout.params.list.height()).max(0.0);
            if layout.params.list.contains(p) && most > 0.0 {
                self.did(self.detail_place(&layout.params, p), Kind::Wheel);
                if let Some(window) = self.mixer.windows.open.get_mut(n) {
                    window.scroll = (window.scroll - d.y).clamp(0.0, most);
                }
            }
        }
    }

    fn fx_window_press(&mut self, n: usize, p: Pos2, layout: &FxWindowLayout, now: f64) {
        // Pressed, it comes to the front.
        let window = self.mixer.windows.open.remove(n);
        self.mixer.windows.open.push(window);
        let top = self.mixer.windows.open.len() - 1;
        self.mixer.press = MixPress::None;
        if self.mixer.wheel_q.take().is_some() {
            self.session.commit_preview();
        }
        if layout.close.contains(p) {
            self.did(places::WINDOW_CLOSE, Kind::Click);
            self.mixer.windows.open.pop();
        } else if layout.bypass.contains(p) {
            self.did(places::WINDOW_BYPASS, Kind::Click);
            self.act("fx.toggle_bypass", json!({ "fx": layout.fx.to_string() }));
        } else if let Some(cells) = layout.settings.filter(|r| r.contains(p)).map(twosettings::cells) {
            self.did(places::WINDOW_SETTINGS, Kind::Click);
            self.press_setting(layout.fx, p.x >= cells[1].left());
        } else if layout.name.contains(p) {
            self.did(places::WINDOW_NAME, Kind::Click);
            let open = self
                .replace_list
                .as_ref()
                .is_some_and(|l| l.fx() == Some(layout.fx) && l.under == crate::replacelist::Under::Window);
            match (open, self.mixer.windows.open[top].own.is_some()) {
                (true, _) => self.replace_list = None,
                // A window of its own has no room over it for the list: the palette asks.
                (false, true) => self.run_menu_with("fx.replace", json!({ "fx": layout.fx.to_string() })),
                (false, false) => self.open_replace_list(layout.fx, crate::replacelist::Under::Window),
            }
        } else if layout.version.is_some_and(|r| r.contains(p)) {
            self.did(places::VERSION, Kind::Click);
            self.toggle_version_list(layout.fx, At::Window);
        } else if layout.midi.is_some_and(|r| r.contains(p)) {
            self.did(places::WINDOW_MIDI, Kind::Click);
            self.toggle_learning(layout.fx);
        } else if layout.bar.contains(p) {
            self.press_on(places::WINDOW_BAR);
            self.mixer.windows.held = Some((layout.fx, p - layout.rect.min));
        } else {
            self.press_on(self.detail_place(&layout.params, p));
            self.in_fx_window(top, |app| app.press_param(p, &layout.params, now));
        }
    }

    /// Draws the windows over the main window's parts, the last on top.
    pub(crate) fn fx_windows_ui(&mut self, ctx: &egui::Context) {
        let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique("fx-windows"));
        // Under the tasks' windows drawn inside the main one (`tasks_inside`): of one order, egui
        // draws the layers it was told of first.
        ctx.move_to_top(layer);
        let painter = ctx.layer_painter(layer);
        for n in 0..self.mixer.windows.open.len() {
            if self.mixer.windows.open[n].own.is_none() {
                self.draw_fx_window(&painter, n);
            }
        }
    }

    /// Draws window `n`: inside the main window, or filling one of its own.
    pub(crate) fn draw_fx_window(&mut self, painter: &Painter, n: usize) {
        let hover = self.mixer.windows.hover;
        let Some(layout) = self.fx_window_layout(n) else { return };
        let Some((chain, slot)) = self.find_fx(layout.fx) else { return };
        let t = self.theme.clone();
        if self.mixer.windows.open[n].own.is_none() {
            // A shade under it sets it off from what it lies on.
            painter.rect_filled(layout.rect.translate(vec2(0.0, 3.0)).expand(3.0), 7.0, t.scrim);
        }
        let own = self.mixer.windows.open[n].own.is_some();
        painter.rect_filled(layout.rect, if own { 0.0 } else { 4.0 }, t.panel);
        self.in_fx_window(n, |app| app.draw_params(painter, &layout.params));
        if own {
            // The window's title bar, in the bar's colours as every window of Moody's.
            painter.rect_filled(layout.bar, 0.0, t.panel);
            painter.hline(layout.bar.x_range(), layout.bar.bottom() - 0.5, Stroke::new(1.0, t.line));
        } else {
            fxwindow::draw_bar_ground(painter, &t, layout.bar);
        }
        // The switch: green while the fx works, a yellow ring while it is bypassed.
        let dot = layout.bypass.center();
        crate::kit::button::bypass(painter, &t, dot, crate::kit::button::Bypass::Window, !slot.bypass);
        if let (Some(rect), Some(settings)) = (layout.settings, self.settings_of(layout.fx)) {
            let state = twosettings::cells(rect).map(|r| crate::kit::State::hovered(r, hover));
            twosettings::letters(painter, &t, rect, settings.on_b, settings.two, state);
        }
        // The fx's name after it, and the track it is on as a chip at the end, before a cross there.
        let (owner, colour) = (self.fx_place_name(chain, layout.fx), self.fx_place_colour(chain));
        let end = if self.closes_left() { layout.bar.right() } else { layout.close.left() } - 4.0;
        let version = self.version_of(layout.fx, At::Window).zip(layout.version);
        let title = super::fx_title(self, layout.fx).unwrap_or_else(|| slot.kind.name().to_string());
        let open =
            self.replace_list.as_ref().is_some_and(|l| l.fx() == Some(layout.fx) && l.under == crate::replacelist::Under::Window);
        let title = fxwindow::Title {
            title: &title,
            owner: &owner,
            colour,
            narrow: layout.settings.is_some() && !own,
            version_w: version.map_or(0.0, |(_, r)| r.width() + 2.0),
            learns: self.monitor_slot(layout.fx).is_none(),
            lit: hover.is_some_and(|p| layout.name.contains(p)),
            open,
        };
        let (name_w, chip) =
            fxwindow::draw_title(painter, &t, layout.bar, fxwindow::name_left(layout.bypass, layout.settings), end, &title);
        self.mixer.windows.open[n].name_w = name_w;
        self.mixer.windows.open[n].chip_x = chip - layout.bar.left();
        if let Some(rect) = self.learn_button(layout.fx, layout.bar, chip - layout.bar.left()) {
            tag::button(painter, &t, rect, self.fx_learns(layout.fx), crate::kit::State::hovered(rect, hover));
        }
        if let Some(((now, all), rect)) = version {
            let older = all.first().is_some_and(|v| v.number != now);
            let open = self.version_list_at(layout.fx, At::Window);
            button::version(painter, &t, rect, now, older, open, crate::kit::State::hovered(rect, hover));
        }
        if self.mixer.windows.open[n].own.is_none() {
            crate::kit::button::close(painter, &t, layout.close, crate::kit::State::hovered(layout.close, hover));
        }
    }
}

impl FxWindows {
    /// Whether it is a window of the system's, not drawn in the main one.
    pub(super) fn is_out(&self, fx: FxId) -> bool {
        self.open.iter().any(|w| w.fx == fx && w.own.is_some())
    }

    pub(super) fn is_open(&self, fx: FxId) -> bool {
        self.open.iter().any(|w| w.fx == fx)
    }
}

impl Mixer {
    /// The pedal boards whose windows are windows of their own.
    pub(crate) fn own_windows(&self) -> Vec<FxId> {
        self.windows.open.iter().filter(|w| w.own.is_some()).map(|w| w.fx).collect()
    }

    pub(crate) fn close_fx_window(&mut self, fx: FxId) {
        self.windows.open.retain(|w| w.fx != fx);
    }
}

impl App {
    /// Whether `params` is the panel of a window of its own, whose bar names it.
    pub(crate) fn own_window_panel(&self, params: &ParamsLayout) -> bool {
        self.mixer.own_windows().contains(&params.fx) && self.fx_window(params.fx).is_some_and(|w| w.params.rect == params.rect)
    }

    /// The frame of a pedal board's window of its own: the board's window fills it, and
    /// takes that window's pointer.
    pub(crate) fn board_window(&mut self, ui: &mut egui::Ui, fx: FxId) {
        let room = ui.available_rect_before_wrap();
        ui.painter().rect_filled(ui.ctx().content_rect(), 0.0, self.theme.panel);
        let Some(n) = self.mixer.windows.open.iter().position(|w| w.fx == fx) else { return };
        self.mixer.windows.open[n].own = Some(room);
        let ctx = ui.ctx().clone();
        self.fx_windows_pointer_in(&ctx, Some(fx));
        // The press may have closed it or moved it in the list.
        let Some(n) = self.mixer.windows.open.iter().position(|w| w.fx == fx) else { return };
        let painter = ui.painter().clone();
        self.draw_fx_window(&painter, n);
    }
}

/// An fx about to be replaced: where it stands and whether its editor is open.
pub(crate) struct Replacing {
    fx: FxId,
    track: Option<TrackId>,
    index: usize,
    editor: bool,
    /// Where its editor's window was: the new one's opens there.
    place: Option<moody_plugins::Place>,
}

/// The button of a window's name in `bar`, after its switch, `w` wide as it was drawn.
fn name_of(bar: Rect, bypass: Rect, settings: Option<Rect>, w: f32) -> Rect {
    fxwindow::name_rect(bar, fxwindow::name_left(bypass, settings), w)
}
