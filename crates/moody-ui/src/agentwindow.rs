//! The window one talks to Moody in (`agent.window`, `⌘6`; the design page's `agent`): the
//! conversation, the newest at the foot, and a field under it. It is a window of its own
//! where the system gives one, else inside the main window at the right of the lanes.
//!
//! - The field has the keys once the window is opened or pressed, until Escape or a press
//!   elsewhere. Keys with `⌘` that a field has no use for stay the song's, so `⌘Z` after a
//!   sentence takes back what it did.
//! - Over the conversation are the jobs at work (`jobs.rs`), each with *Stop*; what one made is
//!   a card in the conversation, with *Listen*, *Keep it* and *Drop it*.
//! - Over the field is said what "this" and "here" mean now (`App::agent_this`).

use crate::agent::Line;
use crate::app::App;
use crate::gestures::{Kind, overlays as places};
use crate::jobs::JobIs;
use crate::keymap::Chord;
use crate::kit::icon::Icon;
use crate::kit::{self, State};
use crate::panelwindow::{AGENT_SIZE, COMMENTS_SIZE, Out};
use crate::pointer::Part;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Galley, Key, Painter, Pos2, Rect, Stroke, pos2, vec2};
use std::sync::Arc;

/// The narrowest and the shortest the window gets.
pub(crate) const MIN_W: f32 = 280.0;
pub(crate) const MIN_H: f32 = 260.0;
const PAD: f32 = 10.0;
const FONT: f32 = 12.0;
const SMALL: f32 = 11.0;
const ON_FONT: f32 = 10.5;
const FIELD_H: f32 = 30.0;
const ON_H: f32 = 16.0;
const BUTTON_H: f32 = 24.0;
const GAP: f32 = 10.0;
/// The room round the words of what one said oneself, and how much of the width it takes.
const SAID_PAD: egui::Vec2 = vec2(9.0, 6.0);
const SAID_MOST: f32 = 0.84;
const DID_H: f32 = 18.0;
/// A job at work: its line over the conversation.
const JOB_H: f32 = 38.0;
/// The room round what is in a card.
const CARD_PAD: f32 = 8.0;

/// What an empty conversation offers to say.
const TRY: [&str; 3] = ["What is this song made of?", "Loop this", "Make this 2 dB quieter"];

/// What the window keeps of how it was drawn.
#[derive(Default)]
pub(crate) struct Shown {
    /// How far the conversation is scrolled back from the newest, in points.
    pub back: f32,
    /// It was drawn last in this rect, of the window it is in.
    rect: Option<Rect>,
    hover: Option<Pos2>,
    buttons: Vec<(AgentButton, Rect)>,
}

/// A button in the conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentButton {
    /// Takes back what a line did.
    Undo(usize),
    /// What a line asked first: which of them, and the answer.
    Answer(usize, usize, bool),
    /// The question before a hosted connection is first sent anything.
    Send,
    NotNow,
    /// Lets go of the answer on its way.
    Stop,
    /// Settings › Assistant.
    Connect,
    /// Says one of the sentences an empty conversation offers.
    Try(usize),
    /// What a job made, by the job's number: heard with it and without in turn, kept, dropped.
    Listen(usize),
    Keep(usize),
    Drop(usize),
    /// One of its versions, heard.
    Hear(usize, usize),
    /// Stops a job at work.
    StopJob(usize),
}

/// Where the window's parts are.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentLayout {
    pub rect: Rect,
    /// The jobs at work, over the conversation: no height while there are none.
    pub jobs: Rect,
    pub messages: Rect,
    /// What "this" is, over the field.
    pub on: Rect,
    pub field: Rect,
    /// The buttons in sight, as last drawn.
    pub buttons: Vec<(AgentButton, Rect)>,
}

/// A line as it is drawn: words, what was done, buttons.
#[derive(Default)]
struct Block {
    mine: bool,
    /// Something to hear: in a frame, lit when it is the one that the words are about.
    card: Option<bool>,
    words: Option<Arc<Galley>>,
    did: Vec<Arc<Galley>>,
    /// After the last thing done: *Undo*, or that it was taken back.
    undo: Option<AgentButton>,
    back: bool,
    /// Rows of buttons: each, its word, and whether it is the lit one.
    buttons: Vec<Vec<(AgentButton, String, bool)>>,
}

impl Block {
    fn height(&self) -> f32 {
        let pad = if self.mine { 2.0 * SAID_PAD.y } else { 0.0 };
        let words = self.words.as_ref().map_or(0.0, |g| g.size().y + pad);
        let did: f32 = self.did.iter().map(|g| g.size().y.max(DID_H)).sum();
        let gap = if words > 0.0 && did > 0.0 { 3.0 } else { 0.0 };
        words + gap + did + self.buttons.len() as f32 * (BUTTON_H + 6.0) + 2.0 * self.pad()
    }

    fn pad(&self) -> f32 {
        if self.card.is_some() { CARD_PAD } else { 0.0 }
    }
}

impl App {
    /// `agent.window` (`⌘6`): shows the window with the field ready to type in; while the
    /// field has the keys, hides it.
    pub(crate) fn toggle_agent_window(&mut self) {
        if self.out.agent_open() && self.agent.typing {
            if let Some(out) = &mut self.out.agent {
                out.open = false;
            }
            self.agent.typing = false;
        } else {
            self.open_agent_window();
        }
    }

    /// Shows the window, brings it to the front and gives its field the keys.
    pub(crate) fn open_agent_window(&mut self) {
        let out = self.out.agent.get_or_insert(Out { open: false, pos: None, size: AGENT_SIZE });
        out.open = true;
        self.out.raise_agent = true;
        (self.agent.typing, self.agent.unseen) = (true, 0);
    }

    /// Where it is drawn inside the main window, when the system gives no window of its own:
    /// at the right of the lanes, beside the comments when those are there too.
    fn agent_inside(&self) -> Option<Rect> {
        if self.out.windows || !self.out.agent_open() {
            return None;
        }
        let lanes = self.lanes;
        let h = (lanes.height() - 16.0).clamp(MIN_H.min(lanes.height()), AGENT_SIZE.y);
        let beside = if self.out.comments_open() { COMMENTS_SIZE.x + 8.0 } else { 0.0 };
        let left = (lanes.right() - AGENT_SIZE.x - 14.0 - beside).max(lanes.left());
        Some(Rect::from_min_size(pos2(left, lanes.top() + 8.0), vec2(AGENT_SIZE.x, h)))
    }

    /// Where the parts were drawn last, in the window they are in; none while it is not shown.
    pub fn agent_layout(&self) -> Option<AgentLayout> {
        let rect = self.agent.shown.rect.filter(|_| self.out.agent_open())?;
        Some(self.agent_layout_in(rect))
    }

    fn agent_layout_in(&self, rect: Rect) -> AgentLayout {
        let inner = rect.shrink(PAD);
        let field = Rect::from_min_max(pos2(inner.left(), inner.bottom() - FIELD_H), inner.max);
        let on = Rect::from_min_max(pos2(inner.left(), field.top() - ON_H - 4.0), pos2(inner.right(), field.top() - 4.0));
        // Room for the conversation comes first in a low window.
        let jobs = (self.agent.at_work_jobs() as f32 * JOB_H).min((on.top() - rect.top()) * 0.5);
        let jobs = Rect::from_min_size(rect.min, vec2(rect.width(), jobs));
        let top = if jobs.height() > 0.0 { jobs.bottom() + PAD } else { inner.top() };
        let messages = Rect::from_min_max(pos2(inner.left(), top), pos2(inner.right(), on.top() - 2.0 * PAD + 4.0));
        AgentLayout { rect, jobs, messages, on, field, buttons: self.agent.shown.buttons.clone() }
    }

    /// Takes the pointer in the window drawn inside the main one, before the parts under it.
    pub(crate) fn agent_pointer(&mut self) {
        if let Some(rect) = self.agent_inside() {
            self.agent_press(rect);
        }
    }

    /// The window's own frame.
    pub(crate) fn agent_window(&mut self, ui: &mut egui::Ui) {
        let rect = ui.available_rect_before_wrap();
        self.agent_press(rect);
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, self.theme.panel);
        self.draw_agent(&painter, rect);
    }

    /// Draws it inside the main window, when it is drawn there.
    pub(crate) fn agent_ui(&mut self, ctx: &egui::Context) {
        if !self.out.agent_open() {
            (self.agent.shown.rect, self.agent.typing) = (None, false);
        }
        let Some(rect) = self.agent_inside() else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("talk to moody")));
        kit::menu::frame(&painter, &self.theme, rect);
        painter.rect_filled(rect.shrink(1.0), 5.0, self.theme.panel);
        self.draw_agent(&painter, rect);
    }

    fn agent_press(&mut self, rect: Rect) {
        self.agent.shown.rect = Some(rect);
        self.agent.unseen = 0;
        let pointer = self.pointer_in(Part::Agent, rect);
        self.agent.shown.hover = pointer.over;
        let layout = self.agent_layout_in(rect);
        let d = crate::scroll::wheel(&self.turned(&pointer)).y;
        if d != 0.0 && pointer.over.is_some_and(|p| layout.messages.contains(p)) {
            self.did(places::AGENT_MESSAGES, Kind::Wheel);
            // Drawing keeps it within the conversation.
            self.agent.shown.back += d;
        }
        let Some(p) = pointer.press() else {
            if pointer.pressed {
                self.agent.typing = false;
            }
            return;
        };
        self.agent.typing = true;
        match layout.buttons.iter().find(|(_, r)| r.contains(p)).map(|(b, _)| *b) {
            Some(button) => {
                self.press_on(places::AGENT_BUTTON);
                self.does(Kind::Click);
                self.agent_button(button);
            }
            None if layout.field.contains(p) => {
                self.press_on(places::AGENT_FIELD);
                self.does(Kind::Click);
            }
            None => self.press_on(places::AGENT_REST),
        }
    }

    fn agent_button(&mut self, button: AgentButton) {
        match button {
            AgentButton::Undo(line) => self.undo_sentence(line),
            AgentButton::Answer(line, which, yes) => self.answer_wish(line, which, yes),
            AgentButton::Send => self.agree_agent(true),
            AgentButton::NotNow => self.agree_agent(false),
            AgentButton::Stop => self.stop_agent(),
            AgentButton::Connect => self.open_settings_at(crate::settingswindow::Place::Assistant),
            AgentButton::Listen(job) => self.listen(job),
            AgentButton::Keep(job) => self.keep_job(job),
            AgentButton::Drop(job) => self.drop_job(job),
            AgentButton::Hear(job, version) => self.hear_version(job, version),
            AgentButton::StopJob(job) => self.stop_job(job),
            AgentButton::Try(n) => self.ask_agent(TRY[n.min(TRY.len() - 1)]),
        }
    }

    /// Whether `chord` is the window's own key, which works from its field whatever it is.
    fn hides_agent(&self, chord: Chord) -> bool {
        self.keymap.lookup(chord, moody_core::Context::Timeline).is_some_and(|bind| bind.action == crate::agent::WINDOW)
    }

    /// The frame's keys while the field has them: it takes the typing, and leaves what is a
    /// command of the song's (`⌘Z`, `⌘S`) to the rest.
    pub(crate) fn agent_keys(&mut self, events: &mut Vec<egui::Event>) {
        if !self.agent.typing || !self.out.agent_open() {
            return;
        }
        let mut left = Vec::new();
        for event in events.drain(..) {
            // Escape or ⌘6 before it in the same frame gave the keys back.
            if !self.agent.typing {
                left.push(event);
                continue;
            }
            let egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } = &event else {
                match &event {
                    egui::Event::Text(text) | egui::Event::Paste(text) => self.agent.field.insert(text),
                    egui::Event::Key { .. } => left.push(event),
                    _ => {}
                }
                continue;
            };
            let key = physical_key.unwrap_or(*key);
            match key {
                Key::Enter => {
                    let text = std::mem::take(&mut self.agent.field);
                    self.ask_agent(text.text());
                }
                Key::Escape => self.agent.typing = false,
                _ if self.agent.field.key(key, *modifiers) => {}
                _ if modifiers.command || self.hides_agent(Chord::of(*modifiers, key)) => left.push(event),
                _ => {}
            }
        }
        *events = left;
    }

    /// The conversation as blocks to draw, oldest first.
    fn agent_blocks(&self, painter: &Painter, width: f32) -> Vec<Block> {
        let t = &self.theme;
        let words = |text: &str, ink: Color32, width: f32| {
            (!text.is_empty()).then(|| painter.layout(text.to_string(), FontId::proportional(FONT), ink, width))
        };
        let did = |line: &Line| -> Vec<Arc<Galley>> {
            let lay = |did: &String| painter.layout(did.clone(), FontId::proportional(SMALL), t.dim, width - 80.0);
            line.did.iter().map(lay).collect()
        };
        let mut blocks: Vec<Block> = Vec::new();
        for (n, line) in self.agent.lines.iter().enumerate() {
            if line.mine {
                let words = words(&line.text, t.text, width * SAID_MOST - 2.0 * SAID_PAD.x);
                blocks.push(Block { mine: true, words, ..Block::default() });
                continue;
            }
            let ink = if line.note { t.dim } else { t.text };
            let mut block = Block { words: words(&line.text, ink, width), did: did(line), ..Block::default() };
            if let Some(job) = line.job.and_then(|id| self.agent.jobs.iter().find(|j| j.id == id && j.is == JobIs::Ready)) {
                block.words = words(&line.text, ink, width - 2.0 * CARD_PAD);
                block.card = Some(self.job_meant(0) == Some(job.id));
                if job.versions().len() > 1 {
                    let row = |(n, says): (usize, &str)| {
                        vec![(AgentButton::Hear(job.id, n), format!("{}  {says}", n + 1), n == job.chosen)]
                    };
                    block.buttons.extend(job.versions().enumerate().map(row));
                }
                let heard = self.agent.hearing.as_ref().filter(|h| h.job == job.id);
                let listen = heard.map_or("Listen", |h| if h.without { "With it" } else { "Without it" });
                block.buttons.push(vec![
                    (AgentButton::Listen(job.id), listen.into(), heard.is_some()),
                    (AgentButton::Keep(job.id), "Keep it".into(), false),
                    (AgentButton::Drop(job.id), "Drop it".into(), false),
                ]);
            }
            block.undo = self.agent_can_undo(line).then_some(AgentButton::Undo(n));
            block.back = self.agent_took_back(line);
            for (which, wish) in line.wishes.iter().enumerate() {
                block.buttons.push(vec![
                    (AgentButton::Answer(n, which, true), wish.says.clone(), false),
                    (AgentButton::Answer(n, which, false), "Leave it".into(), false),
                ]);
            }
            if line.note && n + 1 == self.agent.lines.len() && self.assistant.connections.used().is_none() {
                block.buttons.push(vec![(AgentButton::Connect, "Settings › Assistant".into(), false)]);
            }
            blocks.push(block);
        }
        if blocks.is_empty() {
            let hint = "Say what you want in your own words. Small things happen at once, and Undo takes them back. \
                        Bigger ones are worked out beside you, and you hear them before they go in.";
            let buttons = TRY.iter().enumerate().map(|(n, s)| vec![(AgentButton::Try(n), s.to_string(), false)]).collect();
            blocks.push(Block { words: words(hint, t.dim, width), buttons, ..Block::default() });
        }
        if let Some(id) = &self.agent.question {
            let host = self.assistant.connections.get(id).map_or_else(String::new, |c| c.host());
            let text = format!(
                "This sends what you say and a description of the song, as text and no audio, to {host}. From then on so does \
                 naming @Moody in a comment."
            );
            let buttons = vec![vec![(AgentButton::Send, "Send".into(), true), (AgentButton::NotNow, "Not now".into(), false)]];
            blocks.push(Block { words: words(&text, t.dim, width), buttons, ..Block::default() });
        } else if self.recording() && self.agent.waiting() {
            blocks.push(Block { words: words("Answered after this take.", t.dim, width), ..Block::default() });
        } else if let Some((looking, line)) = self.agent.at_work() {
            let stop = vec![vec![(AgentButton::Stop, "Stop".into(), false)]];
            blocks.push(Block {
                words: words(&format!("Moody {looking}"), t.dim, width),
                did: did(line),
                buttons: stop,
                ..Block::default()
            });
        }
        blocks
    }

    fn draw_agent(&mut self, painter: &Painter, rect: Rect) {
        let layout = self.agent_layout_in(rect);
        let hover = self.agent.shown.hover;
        let t = &self.theme;
        let clip = crate::scroll::view(painter, layout.messages, crate::scroll::Axis::Down);
        let blocks = self.agent_blocks(painter, layout.messages.width() - 6.0);
        let total = blocks.iter().map(Block::height).sum::<f32>() + GAP * blocks.len().saturating_sub(1) as f32;
        let hidden = (total - layout.messages.height()).max(0.0);
        self.agent.shown.back = self.agent.shown.back.clamp(0.0, hidden);
        let top = hidden - self.agent.shown.back;
        let mut y = layout.messages.top() - top;
        let mut buttons = Vec::new();
        let over = hover.filter(|p| layout.messages.contains(*p));
        for block in &blocks {
            let (left, right) = (layout.messages.left() + block.pad(), layout.messages.right() - 6.0 - block.pad());
            let mut at = y + block.pad();
            y += block.height() + GAP;
            if let Some(lit) = block.card {
                let card = Rect::from_min_max(
                    pos2(layout.messages.left(), y - GAP - block.height()),
                    pos2(right + block.pad(), y - GAP),
                );
                clip.rect_filled(card, 7.0, t.lane);
                let ink = if lit { t.accent } else { t.line };
                clip.rect_stroke(card, 7.0, Stroke::new(1.0, ink), egui::StrokeKind::Inside);
            }
            if y < layout.messages.top() || at > layout.messages.bottom() {
                continue;
            }
            if let Some(words) = &block.words {
                let mut place = pos2(left, at);
                if block.mine {
                    let size = words.size() + 2.0 * SAID_PAD;
                    let ground = Rect::from_min_size(pos2(right - size.x, at), size);
                    clip.rect_filled(ground, CornerRadius { nw: 9, ne: 9, sw: 9, se: 2 }, t.button);
                    place = ground.min + SAID_PAD;
                    at = ground.bottom();
                } else {
                    at += words.size().y;
                }
                clip.galley(place, words.clone(), t.text);
            }
            if !block.did.is_empty() && block.words.is_some() {
                at += 3.0;
            }
            for (n, did) in block.did.iter().enumerate() {
                let h = did.size().y.max(DID_H);
                Icon::Tick.draw(&clip, pos2(left + 6.0, at + DID_H * 0.5), 11.0, t.accent);
                clip.galley(pos2(left + 18.0, at + (h - did.size().y) * 0.5), did.clone(), t.dim);
                if n + 1 == block.did.len() {
                    // After the last of its lines, where that ends.
                    let end = did.rows.last().map_or(Rect::ZERO, |row| row.rect());
                    let middle = at + (h - did.size().y) * 0.5 + end.center().y;
                    let row = Rect::from_min_size(pos2(left + 28.0 + end.right(), middle - DID_H * 0.5), vec2(0.0, DID_H));
                    if let Some(button) = block.undo {
                        let room = row.with_max_x(row.left() + kit::button::words_width(painter, "Undo"));
                        kit::button::words(&clip, t, room, "Undo", State::Hover);
                        buttons.push((button, room.expand2(vec2(4.0, 0.0)).intersect(layout.messages)));
                    } else if block.back {
                        clip.text(row.left_center(), Align2::LEFT_CENTER, "taken back", FontId::proportional(SMALL), t.faint);
                    }
                }
                at += h;
            }
            for row in &block.buttons {
                let mut x = left;
                // The last of a row keeps its width; the first gives way where the row is full.
                let after: f32 = row.iter().skip(1).map(|(_, word, _)| button_w(painter, word) + 6.0).sum();
                for (n, (button, word, lit)) in row.iter().enumerate() {
                    let most = if n == 0 { right - left - after } else { f32::INFINITY };
                    let r = Rect::from_min_size(pos2(x, at + 6.0), vec2(button_w(painter, word).min(most), BUTTON_H));
                    let font = FontId::proportional(kit::button::TEXT_BUTTON_FONT);
                    let shown = crate::scroll::fitted(painter, word, font, t.text, r.width() - 12.0);
                    kit::button::text(&clip, t, r, shown.text(), State::hovered(r, over), *lit);
                    if layout.messages.intersects(r) {
                        buttons.push((*button, r.intersect(layout.messages)));
                    }
                    x = r.right() + 6.0;
                }
                at += BUTTON_H + 6.0;
            }
        }
        let bar = Rect::from_min_size(layout.messages.right_top() + vec2(1.0, 0.0), vec2(3.0, layout.messages.height()));
        crate::scroll::draw_bar(painter, t, bar, layout.messages.height(), total, top);

        self.draw_jobs(painter, &layout, &mut buttons);

        // What "this" is, and the field.
        let line = layout.on.top() - PAD + 2.0;
        painter.hline(rect.x_range(), line, Stroke::new(1.0, t.line));
        let (what, sub) = self.target_words(&self.agent_this());
        let mut job = egui::text::LayoutJob::default();
        for (text, ink) in [("“This” is ", t.dim), (what.as_str(), t.text), (" · ", t.dim), (sub.as_str(), t.dim)] {
            job.append(text, 0.0, egui::TextFormat { font_id: FontId::proportional(ON_FONT), color: ink, ..Default::default() });
        }
        job.wrap = egui::text::TextWrapping::truncate_at_width(layout.on.width());
        let galley = painter.layout_job(job);
        painter.galley(pos2(layout.on.left(), layout.on.center().y - galley.size().y * 0.5), galley, t.dim);
        let (font, at) = (FontId::proportional(FONT), pos2(layout.field.left() + 9.0, layout.field.center().y));
        let state = State::hovered(layout.field, hover);
        let typing = self.agent.typing;
        const HINT: &str = "Ask Moody, then Enter";
        kit::value::filter_at(painter, t, layout.field, 6.0, (&self.agent.field, typing), state, HINT, (at, font.clone()));
        if typing && self.agent.field.is_empty() {
            painter.text(at + vec2(3.0, 0.0), Align2::LEFT_CENTER, HINT, font, t.faint);
        }
        if hover.is_some_and(|p| buttons.iter().any(|(_, r)| r.contains(p))) {
            painter.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        } else if hover.is_some_and(|p| layout.field.contains(p)) {
            painter.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        self.agent.shown.buttons = buttons;
    }
}

impl App {
    /// The jobs at work: what each is, what it does now, and *Stop*.
    fn draw_jobs(&self, painter: &Painter, layout: &AgentLayout, buttons: &mut Vec<(AgentButton, Rect)>) {
        let (t, zone) = (&self.theme, layout.jobs);
        if zone.height() <= 0.0 {
            return;
        }
        let clip = painter.with_clip_rect(zone.intersect(painter.clip_rect()));
        clip.rect_filled(zone, 0.0, t.lane);
        painter.hline(zone.x_range(), zone.bottom(), Stroke::new(1.0, t.line));
        let at_work = self.agent.jobs.iter().filter(|j| matches!(j.is, JobIs::Waiting | JobIs::AtWork));
        for (n, job) in at_work.enumerate() {
            let row = Rect::from_min_size(zone.min + vec2(0.0, n as f32 * JOB_H), vec2(zone.width(), JOB_H));
            let stop = Rect::from_center_size(
                pos2(row.right() - PAD - 0.5 * button_w(painter, "Stop"), row.center().y),
                vec2(button_w(painter, "Stop"), BUTTON_H),
            );
            // The wheel turns while it is at work, a step each time the window comes round.
            let hub = pos2(row.left() + PAD + 6.0, row.center().y);
            clip.circle_stroke(hub, 5.0, Stroke::new(1.5, t.accent.gamma_multiply(0.35)));
            if job.is == JobIs::AtWork {
                let turn = painter.ctx().input(|i| i.time) as f32 * std::f32::consts::TAU;
                let arc = (0..=6).map(|k| hub + 5.0 * egui::Vec2::angled(turn + k as f32 * 0.25)).collect();
                clip.add(egui::Shape::line(arc, Stroke::new(1.5, t.accent)));
            }
            let (left, room) = (row.left() + PAD + 20.0, stop.left() - row.left() - PAD - 28.0);
            let doing = if job.is == JobIs::Waiting { "waits for its turn" } else { job.looking.as_str() };
            let doing = if self.recording() { "goes on after this take" } else { doing };
            for (text, size, ink, y) in [(job.name.as_str(), FONT, t.text, -8.0), (doing, ON_FONT, t.dim, 8.0)] {
                let galley = crate::scroll::fitted(painter, text, FontId::proportional(size), ink, room);
                clip.galley(pos2(left, row.center().y + y - galley.size().y * 0.5), galley, ink);
            }
            let state = State::hovered(stop, self.agent.shown.hover);
            kit::button::text(&clip, t, stop, "Stop", state, false);
            buttons.push((AgentButton::StopJob(job.id), stop));
        }
    }
}

fn button_w(painter: &Painter, word: &str) -> f32 {
    let font = FontId::proportional(kit::button::TEXT_BUTTON_FONT);
    (painter.layout_no_wrap(word.to_string(), font, Color32::WHITE).size().x + 20.0).max(58.0)
}
