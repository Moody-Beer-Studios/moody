//! The versions of a built-in (the design page's `soundversions`): a button, `v1`, after its
//! name in its window's bar, in the head of the mixer's detail column and by the selected
//! node of a pedal board, only where there is more than one; and the list it opens, newest
//! first, each with what is different to hear. A choice is heard at once and the list stays,
//! so that versions are compared while the song plays; ↑↓ choose too. Enter, Escape or a
//! press beside it closes it, and all that was chosen meanwhile is one undo step.

use crate::app::App;
use crate::gestures::Kind;
use crate::gestures::overlays as places;
use crate::kit::menu;
use crate::panelwindow::Second;
use crate::pointer::Part;
use eframe::egui::{self, Key, Pos2, Rect, pos2, vec2};
use moody_dsp::fx::Version;
use moody_model::FxId;
use serde_json::json;

const WIDTH: f32 = 264.0;
const PAD: f32 = 6.0;

/// Which of the buttons that show a version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum At {
    /// In the bar of the fx's window.
    Window,
    /// In the mixer's detail column.
    Column,
    /// By the selected node of a pedal board's window, the node's id.
    Node(u32),
}

/// The list open: the versions of what, and under which button.
pub(crate) struct VersionList {
    pub fx: FxId,
    pub at: At,
    /// The window of the system it is drawn in; none for the main one.
    pub window: Option<Second>,
    hover: Option<Pos2>,
    /// The room of that window, which the list stays within.
    screen: Rect,
}

/// Where the list is: a line per version, the newest first, then the words under them.
#[derive(Clone, Debug, PartialEq)]
pub struct VersionListLayout {
    pub rect: Rect,
    pub lines: Vec<(u32, Rect)>,
    pub foot: Rect,
}

impl App {
    /// Opens the list under the button `at`, or closes it when it is open there.
    pub(crate) fn toggle_version_list(&mut self, fx: FxId, at: At) {
        let open = self.version_list.as_ref().is_some_and(|l| (l.fx, l.at) == (fx, at));
        self.close_version_list();
        if !open {
            self.version_list = Some(VersionList { fx, at, window: None, hover: None, screen: Rect::EVERYTHING });
        }
    }

    /// Closes the list: what was chosen in it is one undo step.
    pub(crate) fn close_version_list(&mut self) {
        if self.version_list.take().is_some() {
            self.session.commit_preview();
        }
    }

    /// Whether the list hangs from the button `at` of `fx`, which is lit then.
    pub(crate) fn version_list_at(&self, fx: FxId, at: At) -> bool {
        self.version_list.as_ref().is_some_and(|l| (l.fx, l.at) == (fx, at))
    }

    /// The version `fx`, or the board's node `at` names, plays, and all it has; none where
    /// there is no choice.
    pub(crate) fn version_of(&self, fx: FxId, at: At) -> Option<(u32, &'static [Version])> {
        let (_, slot) = self.find_fx(fx)?;
        let kind = match at {
            At::Node(id) => slot.board().node(id)?.kind.clone(),
            _ => slot.kind,
        };
        let all = moody_dsp::fx::versions(kind.name());
        kind.version().filter(|_| all.len() > 1).map(|v| (v, all))
    }

    /// The button the list hangs from, while it is shown.
    fn version_button(&self, fx: FxId, at: At) -> Option<Rect> {
        match at {
            At::Window => self.fx_window(fx)?.version,
            At::Column => self.mixer_layout()?.params.filter(|p| p.fx == fx)?.version,
            At::Node(_) => self.fx_window(fx).map(|w| w.params).filter(|p| p.version_at() == at)?.version,
        }
    }

    /// Where the list is, while it is open.
    pub fn version_list_layout(&self) -> Option<VersionListLayout> {
        let list = self.version_list.as_ref()?;
        let button = self.version_button(list.fx, list.at)?;
        let (_, all) = self.version_of(list.fx, list.at)?;
        let size = vec2(WIDTH, 2.0 * PAD + all.len() as f32 * menu::VERSION_H + menu::FOOT_H);
        // Under its button, or over it where there is no room.
        let below = button.bottom() + 4.0;
        let top = if below + size.y <= list.screen.bottom() { below } else { button.top() - 4.0 - size.y };
        let left = (button.left() - 4.0).min(list.screen.right() - size.x - 4.0);
        let rect = Rect::from_min_size(pos2(left, top.max(list.screen.top())), size);
        let line =
            |n: usize| Rect::from_min_size(rect.min + vec2(0.0, PAD + n as f32 * menu::VERSION_H), vec2(WIDTH, menu::VERSION_H));
        let lines = all.iter().enumerate().map(|(n, v)| (v.number, line(n))).collect();
        let foot = Rect::from_min_max(line(all.len()).min, rect.max - vec2(0.0, PAD));
        Some(VersionListLayout { rect, lines, foot })
    }

    /// Plays version `number` from now on; the list stays, and until it closes every choice
    /// takes the place of the one before in one undo step.
    fn choose_version(&mut self, number: u32) {
        let Some(list) = &self.version_list else { return };
        let (fx, at) = (list.fx, list.at);
        let node = if let At::Node(id) = at { id } else { 0 };
        self.preview("fx.set_version", json!({ "fx": fx.to_string(), "version": number, "node": node }));
        if self.version_of(fx, at).is_some_and(|(now, _)| now == number) {
            let name = crate::mixer::fx_title(self, fx).unwrap_or_default();
            self.message = match at {
                At::Node(_) => format!("version {number}, its settings kept"),
                _ => format!("{name}: version {number}, its settings kept"),
            };
        }
    }

    /// The keys that are the list's while it is open, taken out of `events`: ↑ and ↓ go
    /// from version to version, Enter and Escape close it. The others do what they do, so
    /// that Space plays.
    pub(crate) fn version_list_keys(&mut self, events: &mut Vec<egui::Event>) {
        if self.version_list.is_none() {
            return;
        }
        let mut keys = Vec::new();
        events.retain(|event| match event {
            egui::Event::Key { key, pressed: true, modifiers, .. }
                if modifiers.is_none() && matches!(key, Key::ArrowUp | Key::ArrowDown | Key::Enter | Key::Escape) =>
            {
                keys.push(*key);
                false
            }
            _ => true,
        });
        for key in keys {
            let Some(list) = &self.version_list else { return };
            if matches!(key, Key::Enter | Key::Escape) {
                self.close_version_list();
                continue;
            }
            let Some((now, all)) = self.version_of(list.fx, list.at) else { continue };
            let next = match (all.iter().position(|v| v.number == now), key) {
                (Some(n), Key::ArrowUp) => n.saturating_sub(1),
                (Some(n), _) => (n + 1).min(all.len() - 1),
                (None, _) => 0,
            };
            if all[next].number != now {
                self.choose_version(all[next].number);
            }
        }
    }

    /// Takes the pointer over the list, before the parts of `window` it lies over.
    pub(crate) fn version_list_pointer(&mut self, ctx: &egui::Context, window: Option<Second>) {
        let Some(list) = self.version_list.as_mut().filter(|l| l.window == window) else { return };
        list.screen = ctx.content_rect();
        let (fx, at) = (list.fx, list.at);
        // It goes with its button, and leaves the window to what opens over it.
        let over = self.palette.is_some() || self.context.is_some();
        let (Some(layout), Some(button), false) = (self.version_list_layout(), self.version_button(fx, at), over) else {
            return self.close_version_list();
        };
        let pointer = self.pointer_in(Part::VersionList, layout.rect);
        if let Some(list) = self.version_list.as_mut() {
            list.hover = pointer.over;
        }
        if pointer.over.is_some() && pointer.secondary {
            return self.did(places::VERSION_REST, Kind::Right);
        }
        let Some(p) = pointer.press() else {
            // A press beside it closes it and goes on to what it lands on; one on its
            // button leaves that to do.
            if pointer.pressed && !pointer.hover.is_some_and(|p| button.contains(p)) {
                self.close_version_list();
            }
            return;
        };
        match layout.lines.iter().find(|(_, r)| r.contains(p)) {
            Some((number, _)) => {
                self.did(places::VERSION_LINE, Kind::Click);
                self.choose_version(*number);
            }
            None => self.press_on(places::VERSION_REST),
        }
    }

    /// Draws the list over what is in `window`.
    pub(crate) fn version_list_ui(&self, ctx: &egui::Context, window: Option<Second>) {
        let Some(list) = self.version_list.as_ref().filter(|l| l.window == window) else { return };
        let (Some(layout), Some((now, all))) = (self.version_list_layout(), self.version_of(list.fx, list.at)) else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("version-list")));
        menu::raised(&painter, &self.theme, layout.rect);
        for (n, (version, (number, row))) in all.iter().zip(&layout.lines).enumerate() {
            let note = if n == 0 { format!("newest · Moody {}", version.moody) } else { format!("Moody {}", version.moody) };
            let title = format!("Version {number}");
            let line = menu::VersionLine { title: &title, note: &note, news: version.news, ticked: *number == now };
            let lit = *number == now || list.hover.is_some_and(|p| row.contains(p));
            menu::version(&painter, &self.theme, *row, line, lit);
        }
        menu::foot(&painter, &self.theme, layout.foot, "Heard at once: ↑ ↓ to compare while it plays");
    }
}

/// What the button's tooltip says.
pub(crate) fn tip_text(now: u32, all: &[Version]) -> String {
    match all.first() {
        Some(newest) if newest.number != now => format!("Plays version {now}; version {} is the newest", newest.number),
        _ => format!("Plays version {now}, the newest"),
    }
}
