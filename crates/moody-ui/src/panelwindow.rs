//! The mixer and the Editor in windows of their own (the design page's `lower`). Either
//! can leave the lower zone for a window of the system's: the same panel, drawn by the
//! same code in another rect, with a pointer of its own.
//!
//! - Where a panel lives is `Outs::panels`: none while it is docked. A panel that is out
//!   is never the one the lower zone shows, and its key shows and hides its window.
//! - Each window has a `Hand`: while its frame runs it stands in for the main window's, so
//!   the panel's code takes the pointer as it does in the dock (`pointer.rs`).
//! - The keys typed in a panel's window are kept for the main window's next frame, which
//!   answers them as its own: Space, undo and the tools work whichever window is in front.
//! - A press in one window is told to the others, so that what ends on a press elsewhere
//!   (a field being typed in, a menu, the Editor's hold on the keys) ends.
//! - The Comments window (`commentlist.rs`) is a third window of its own, run the same way.
//!   It is never docked: where the system gives no windows it is drawn inside the main one.

use crate::app::App;
use crate::mixer::MIN_LOWER_H;
use crate::panel::Lower;
use crate::pointer::Hand;
use eframe::egui::{self, Pos2, Vec2, vec2};

pub(crate) const UNDOCK: &str = "view.undock_panel";
pub(crate) const DOCK: &str = "view.dock_panel";

/// The narrowest a panel's window gets.
const MIN_W: f32 = 480.0;

/// A panel that lives in a window of its own: whether the window is shown, and where it
/// was and how big, for the next time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Out {
    pub open: bool,
    pub pos: Option<Pos2>,
    pub size: Vec2,
}

/// A window of the app's besides the main one: a panel's, or the Comments window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Second {
    Panel(Lower),
    Comments,
}

impl Second {
    /// Its hand and what it was told: the two panels', then the comments'.
    fn slot(self) -> usize {
        match self {
            Second::Panel(lower) => lower.slot().unwrap_or_default(),
            Second::Comments => 2,
        }
    }
}

/// The Comments window's size the first time it opens.
pub(crate) const COMMENTS_SIZE: Vec2 = vec2(340.0, 560.0);

/// The keys typed in a panel's window, for the main window's next frame.
pub(crate) struct Away {
    pub events: Vec<egui::Event>,
    pub modifiers: egui::Modifiers,
}

#[derive(Default)]
pub(crate) struct Outs {
    panels: [Option<Out>; 2],
    /// The Comments window, once it was opened.
    pub(crate) comments: Option<Out>,
    /// It is to come to the front.
    pub(crate) raise_comments: bool,
    hands: [Hand; 3],
    /// Where and how big each window was asked to be when it was opened: the system moves
    /// it from there, and is not asked again while it is shown.
    built: [Option<(Option<Pos2>, Vec2)>; 3],
    pub(crate) keys: Option<Away>,
    /// The window a menu was opened in, which draws it: none is the main window.
    pub(crate) menu_in: Option<Second>,
    /// The presses so far, the window of the last (none is the main one), and how many
    /// each window has been told of: the main one, then the two panels', the comments'.
    presses: u64,
    press_in: Option<Second>,
    told: [u64; 4],
    /// Whether the system gives windows; a panel's window has the keys; the palette or the
    /// settings were open last frame.
    pub(crate) windows: bool,
    pub(crate) focused: bool,
    was_over: bool,
}

impl Outs {
    pub(crate) fn of(&self, lower: Lower) -> Option<&Out> {
        self.panels[lower.slot()?].as_ref()
    }

    pub(crate) fn of_mut(&mut self, lower: Lower) -> Option<&mut Out> {
        self.panels[lower.slot()?].as_mut()
    }

    /// Gestures that are not in the table fail in the panels' windows too: the tests'.
    pub(crate) fn strict(&mut self) {
        self.hands.iter_mut().for_each(|hand| hand.strict = true);
    }

    /// As the view file keeps them: the panel's name, whether its window is shown, where
    /// it is and how big.
    pub(crate) fn kept(&self) -> Vec<crate::viewfile::PanelWindow> {
        let panels = [Lower::Mixer, Lower::Editor].into_iter();
        let panels = panels.filter_map(|lower| self.of(lower).map(|out| (lower.name().to_string(), *out).into()));
        panels.chain(self.comments.map(|out| (COMMENTS.to_string(), out).into())).collect()
    }

    pub(crate) fn restore(&mut self, kept: &[crate::viewfile::PanelWindow]) {
        (self.panels, self.comments) = ([None; 2], None);
        for window in kept {
            if window.panel == COMMENTS {
                self.comments = Some(window.out());
            } else if let Some(slot) = Lower::named(&window.panel).and_then(Lower::slot) {
                self.panels[slot] = Some(window.out());
            }
        }
    }

    /// Whether the Comments window is shown: a window of its own, or inside the main one.
    pub(crate) fn comments_open(&self) -> bool {
        self.comments.is_some_and(|out| out.open)
    }
}

/// The Comments window as the view file names it.
const COMMENTS: &str = "comments";

fn title(lower: Lower) -> &'static str {
    if lower == Lower::Mixer { "Mixer" } else { "Editor" }
}

fn named(args: &serde_json::Value) -> Result<Lower, String> {
    let name = args["panel"].as_str().unwrap_or_default();
    Lower::named(name)
        .filter(|lower| lower.slot().is_some())
        .ok_or(format!("the panels are \"mixer\" and \"editor\", not \"{name}\""))
}

impl App {
    /// `view.undock_panel`: the panel leaves the lower zone for a window of its own, which
    /// is shown, and the zone shows the other of the two when it showed this one.
    pub(crate) fn undock_panel(&mut self, lower: Lower) {
        let Some(slot) = lower.slot() else { return };
        if !self.out.windows {
            self.message = format!("No second window here: the {} stays in the main one", title(lower).to_lowercase());
            return;
        }
        if let Some(out) = &mut self.out.panels[slot] {
            out.open = true;
            return;
        }
        let size = if lower == Lower::Mixer { vec2(1100.0, 600.0) } else { vec2(1000.0, 520.0) };
        self.out.panels[slot] = Some(Out { open: true, pos: None, size });
        if self.lower == Some(lower) {
            self.lower = lower.other().filter(|other| self.out.of(*other).is_none());
        }
        self.left_the_dock(lower);
        self.message = format!("The {} is in a window of its own", title(lower).to_lowercase());
    }

    /// `view.dock_panel`: the panel is shown in the lower zone again, in place of what was
    /// there, and its window is gone.
    pub(crate) fn dock_panel(&mut self, lower: Lower) {
        let Some(slot) = lower.slot() else { return };
        if self.out.panels[slot].take().is_none() {
            return;
        }
        (self.zone.out[slot], self.out.built[slot]) = (None, None);
        self.lower = Some(lower);
        self.left_the_dock(lower);
    }

    /// What a panel held where it was drawn does not come along to where it is drawn next.
    fn left_the_dock(&mut self, lower: Lower) {
        self.finish_level_edit(true);
        self.mixer.filtering = false;
        self.zone.grip = crate::panel::Grip::default();
        if lower == Lower::Mixer {
            self.mixer.press = crate::mixer::MixPress::None;
        } else {
            self.editor_lets_go();
        }
        if let Some(slot) = lower.slot() {
            self.out.hands[slot] = Hand::default();
            self.out.hands[slot].strict = self.hand.strict;
        }
    }

    pub(crate) fn panel_command(&mut self, id: &str, args: &serde_json::Value) {
        match (named(args), id) {
            (Ok(lower), UNDOCK) => self.undock_panel(lower),
            (Ok(lower), _) => self.dock_panel(lower),
            (Err(why), _) => self.message = why,
        }
    }

    /// At the start of the main window's frame: a press in a panel's window since the last
    /// one counts as a press elsewhere, and a menu or the palette opened from a panel's
    /// window brings the main window forward when it is drawn here.
    pub(crate) fn panel_windows_begin(&mut self, ctx: &egui::Context) {
        self.out.windows = !ctx.embed_viewports();
        if !self.out.windows {
            // Kept from where there were windows: back into the main one.
            for lower in [Lower::Mixer, Lower::Editor] {
                if let Some(out) = self.out.of(lower).copied() {
                    self.out.panels[lower.slot().unwrap_or_default()] = None;
                    if out.open && self.lower.is_none() {
                        self.lower = Some(lower);
                    }
                }
            }
        }
        if self.context.is_none() {
            self.out.menu_in = None;
        }
        self.told_of_presses(None);
    }

    /// The palette, the settings and the About window open over the main window: it comes
    /// forward for them.
    pub(crate) fn panel_windows_after_keys(&mut self, ctx: &egui::Context) {
        let over = self.palette.is_some() || self.settings_window.is_some() || self.about.is_some();
        if over && !self.out.was_over && self.out.focused {
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
        }
        self.out.was_over = over;
    }

    /// The hand just read is that of `window` (none: the main one): its own press is told
    /// to the others, and one of another window since it last looked is a press elsewhere.
    fn told_of_presses(&mut self, window: Option<Second>) {
        let me = window.map_or(0, |window| window.slot() + 1);
        if self.hand.went_down() {
            self.out.presses += 1;
            self.out.press_in = window;
        } else if self.out.told[me] < self.out.presses && self.out.press_in != window {
            self.hand.pressed_elsewhere();
            // A menu is drawn in one window: a press in another closes it.
            if self.out.menu_in == window {
                self.context = None;
            }
        }
        self.out.told[me] = self.out.presses;
    }

    /// The windows of the panels that live in one and are shown, after the main window's
    /// parts: each runs the panel's frame with its own pointer.
    pub(crate) fn panel_windows_ui(&mut self, ctx: &egui::Context) {
        self.out.focused = false;
        for lower in [Lower::Mixer, Lower::Editor] {
            let Some(slot) = lower.slot() else { continue };
            let Some(out) = self.out.panels[slot].filter(|out| out.open && self.out.windows) else {
                (self.zone.out[slot], self.out.built[slot]) = (None, None);
                continue;
            };
            let (pos, size) = *self.out.built[slot].get_or_insert((out.pos, out.size));
            let mut builder = egui::ViewportBuilder::default()
                .with_title(title(lower))
                .with_inner_size(size)
                .with_min_inner_size([MIN_W, MIN_LOWER_H]);
            if let Some(pos) = pos {
                builder = builder.with_position(pos);
            }
            let id = egui::ViewportId::from_hash_of(("panel", lower.name()));
            ctx.show_viewport_immediate(id, builder, |ui, _| self.second_window(ui, Second::Panel(lower)));
        }
        let slot = Second::Comments.slot();
        match self.out.comments.filter(|out| out.open && self.out.windows) {
            None => self.out.built[slot] = None,
            Some(out) => {
                let (pos, size) = *self.out.built[slot].get_or_insert((out.pos, out.size));
                let mut builder = egui::ViewportBuilder::default()
                    .with_title("Comments")
                    .with_inner_size(size)
                    .with_min_inner_size([crate::commentlist::MIN_W, crate::commentlist::MIN_H]);
                if let Some(pos) = pos {
                    builder = builder.with_position(pos);
                }
                let id = egui::ViewportId::from_hash_of("comments");
                if std::mem::take(&mut self.out.raise_comments) {
                    ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
                }
                ctx.show_viewport_immediate(id, builder, |ui, _| self.second_window(ui, Second::Comments));
            }
        }
    }

    /// The frame of a window of its own: a panel's, or the Comments window.
    fn second_window(&mut self, ui: &mut egui::Ui, window: Second) {
        let slot = window.slot();
        let ctx = ui.ctx().clone();
        std::mem::swap(&mut self.hand, &mut self.out.hands[slot]);
        self.hand.read(&ctx);
        self.told_of_presses(Some(window));
        let typed = |event: &&egui::Event| {
            use egui::Event::*;
            matches!(event, Key { .. } | Text(_) | Paste(_) | Copy | Cut | PasteImage(_))
        };
        let (events, modifiers, focused, close, place) = ctx.input(|i| {
            let events: Vec<egui::Event> = i.events.iter().filter(typed).cloned().collect();
            let viewport = i.viewport();
            let place = (viewport.outer_rect.map(|r| r.min), viewport.inner_rect.map(|r| r.size()));
            (events, i.modifiers, i.focused, viewport.close_requested(), place)
        });
        if focused {
            self.out.focused = true;
            if !events.is_empty() {
                // The main window answers them, in its next frame.
                ctx.request_repaint_of(egui::ViewportId::ROOT);
            }
            match &mut self.out.keys {
                Some(away) => away.events.extend(events),
                None => self.out.keys = Some(Away { events, modifiers }),
            }
        }
        let had_menu = self.context.is_some();
        match window {
            Second::Panel(lower) => self.lower_panel(ui, lower),
            Second::Comments => self.comment_window(ui),
        }
        if self.context.is_some() && !had_menu {
            self.out.menu_in = Some(window);
        }
        if self.out.menu_in == Some(window) {
            self.context_ui(&ctx);
        }
        self.press_is_placed();
        std::mem::swap(&mut self.hand, &mut self.out.hands[slot]);
        let out = match window {
            Second::Panel(_) => &mut self.out.panels[slot],
            Second::Comments => &mut self.out.comments,
        };
        if let Some(out) = out {
            out.pos = place.0.or(out.pos);
            out.size = place.1.unwrap_or(out.size);
            // The window's own close button hides the panel: it stays a window.
            if close {
                out.open = false;
            }
        }
    }
}
