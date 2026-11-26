//! Comments in the window (O-1; the design page's section `comments`, step 3): a pin on an
//! item and after a track's name, and the conversation that opens at a pin, over the
//! window. The conversations are the session's (`moody_core`, `comments.jsonl`); here is
//! what the window adds: who writes, the lines not yet in the file, the field and where
//! the conversation hangs.
//!
//! - A click on a pin opens its conversation, with any tool; it selects and moves nothing.
//! - `⌥C` (*Add comment*) opens an empty one on what is selected (`Session::comment_target`).
//!   Nothing exists until its first message is sent with Enter; Escape leaves nothing.
//! - Escape, the cross or a press beside it close it. What was typed in an existing
//!   conversation and not sent is kept for it until the project closes.
//! - *Resolve* closes it and takes its pin away; *Reopen* or a reply opens it again.
//!
//! The conversation open is the session's `View::conversation`, so that *Next comment* and
//! *Previous comment* open theirs too. A new one before its first message is the window's
//! alone.

use crate::app::App;
use crate::field::TextField;
use crate::gestures::{Kind, headers, lanes, overlays as places};
use crate::kit::{self, State, comment};
use crate::pointer::Part;
use eframe::egui::{self, Align2, FontId, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};
use moody_model::{AuthorId, Conversation, ConversationId, Event, Item, ItemId, Target, TrackId};
use serde_json::json;
use std::collections::HashMap;

/// The conversation's width, its title line, the room round its messages and field, the
/// field's height, and how tall its messages grow before the oldest go out of sight.
pub(crate) const WIDTH: f32 = 300.0;
const HEAD_H: f32 = 40.0;
const PAD: f32 = 10.0;
const FIELD_H: f32 = 26.0;
const MESSAGES_MOST: f32 = 230.0;
const GAP: f32 = 8.0;
const NAME_FONT: f32 = 10.5;
const TEXT_FONT: f32 = 12.0;
const RESOLVE_W: f32 = 58.0;
const BUTTON_H: f32 = 22.0;

/// What the window keeps of the comments.
#[derive(Default)]
pub(crate) struct Comments {
    /// A new conversation before its first message: what it will be on.
    draft: Option<Target>,
    field: TextField,
    /// Whose the field is: a conversation's, or none for the draft.
    field_of: Option<Option<ConversationId>>,
    /// What was typed in a conversation and not sent, kept until the project closes.
    typed: HashMap<ConversationId, String>,
    /// Where it hangs from, as last found: under its pin.
    at: Option<Pos2>,
    /// How tall its messages were when last drawn.
    measured: Option<f32>,
    hover: Option<Pos2>,
    /// Lines written that are not in the file yet: an untitled project's, until it has a
    /// folder.
    unwritten: Vec<Event>,
    author: Option<AuthorId>,
}

impl Comments {
    /// What a project closing leaves: nothing open, nothing typed. The author stays.
    pub(crate) fn forget(&mut self) {
        *self = Comments { author: self.author, ..Comments::default() };
    }
}

/// A pin on screen: on an item, or after a track's name in its header.
#[derive(Clone, Debug, PartialEq)]
pub struct CommentPin {
    pub conversation: ConversationId,
    /// The room it takes and is pressed in.
    pub rect: Rect,
    pub header: bool,
}

/// Where the parts of the open conversation are.
#[derive(Clone, Debug, PartialEq)]
pub struct ConversationLayout {
    /// None while it is a new one, before its first message.
    pub conversation: Option<ConversationId>,
    pub rect: Rect,
    pub head: Rect,
    /// Resolve, or Reopen on a resolved one; none on a new one.
    pub resolve: Option<Rect>,
    pub close: Rect,
    pub messages: Rect,
    pub field: Rect,
}

/// The name of who writes on this computer when the settings name none: the account's.
fn account_name() -> String {
    let name = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default();
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "Me".into(),
    }
}

/// How long ago a line was written, in a few characters: *now*, *5 min*, *3 h*, *26 Nov*.
pub(crate) fn ago(then_ms: u64, now_ms: u64) -> String {
    let secs = now_ms.saturating_sub(then_ms) / 1000;
    match secs {
        0..60 => "now".into(),
        60..3600 => format!("{} min", secs / 60),
        3600..86_400 => format!("{} h", secs / 3600),
        _ => {
            // The civil date from a day count (Howard Hinnant's algorithm), in UTC.
            let z = (then_ms / 86_400_000) as i64 + 719_468;
            let doe = z.rem_euclid(146_097);
            let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let day = doy - (153 * mp + 2) / 5 + 1;
            let month = if mp < 10 { mp + 3 } else { mp - 9 };
            const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            format!("{day} {}", MONTHS[(month - 1) as usize])
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

impl App {
    /// Tells the session who writes: the id kept on this computer and the name in the
    /// settings, else the account's.
    pub(crate) fn share_author(&mut self) {
        let id = *self.comments.author.get_or_insert_with(|| self.machine.author());
        let set = self.settings.text("comment_name").trim();
        let name = if set.is_empty() { account_name() } else { set.to_string() };
        let author = self.session.author();
        if author.id != id || author.name != name {
            self.session.set_author(moody_core::Author { id, name });
        }
    }

    /// Adds what was written to the project's `comments.jsonl` at once, not with the next
    /// save; an untitled project keeps it until it has a folder.
    pub(crate) fn write_comments(&mut self) {
        let lines = self.session.take_comment_lines();
        self.comments.unwritten.extend(lines);
        if self.comments.unwritten.is_empty() {
            return;
        }
        let Some(store) = self.store() else { return };
        match store.append_comments(&self.comments.unwritten) {
            Ok(()) => self.comments.unwritten.clear(),
            Err(e) => self.message = format!("comments not written: {e}"),
        }
    }

    /// The conversations that have a pin: the open ones, and the one open at its pin.
    fn pinned(&self) -> impl Iterator<Item = &Conversation> {
        let open = self.session.view().conversation;
        self.session.comments().conversations().iter().filter(move |c| c.is_open() || open == Some(c.id))
    }

    /// The conversations with a pin after the name of `track`.
    pub(crate) fn header_pins(&self, track: TrackId) -> usize {
        self.pinned().filter(|c| c.on == Target::Track { track }).count()
    }

    /// Where `id` is drawn: the first row it is in, a track's own (where it plays) before
    /// its lane rows.
    fn item_box(&self, lanes: Rect, id: ItemId) -> Option<Rect> {
        let project = self.session.project();
        let span = |item: &Item, top: f32, h: f32| {
            let (x0, x1) = (self.x_of(lanes, item.start), self.x_of(lanes, item.end()));
            Rect::from_min_max(pos2(x0, top + 1.0), pos2(x1.max(x0 + 1.0), top + h - 3.0))
        };
        for row in self.track_rows() {
            let Some(track) = project.track(row.track) else { continue };
            let top = lanes.top() + row.top - self.scroll_y;
            let drop = crate::timeline::own_drop(track);
            let own = match track.has_takes() {
                true => track.played(self.alone_on(track)).into_iter().rfind(|p| p.item.id == id).map(|p| p.item),
                false => track.lanes[0].items.iter().find(|i| i.id == id).cloned(),
            };
            if let Some(item) = own {
                return Some(span(&item, top + drop, row.h - drop));
            }
            for (n, lane) in row.lanes.iter().enumerate() {
                if let Some(item) = track.lane(*lane).and_then(|l| l.items.iter().find(|i| i.id == id)) {
                    return Some(span(item, lanes.top() + row.lane_top(n) - self.scroll_y, row.sub));
                }
            }
        }
        None
    }

    /// The `n`th pin on an item drawn in `host`: in its lower right corner, as the upper
    /// corners are the fades and the top the gain, further pins to the left.
    fn item_pin(host: Rect, n: usize) -> Rect {
        let x = (host.right() - 22.0 - n as f32 * comment::STEP).max(host.left() + 2.0);
        let y = (host.bottom() - 18.0).max(host.top() + 1.0);
        Rect::from_min_size(pos2(x - 2.0, y - 2.0), comment::ROOM)
    }

    /// Every pin in sight: on the items in the lanes, and in the headers.
    pub fn comment_pins(&self) -> Vec<CommentPin> {
        self.comment_pins_in(self.lanes)
    }

    pub(crate) fn comment_pins_in(&self, lanes: Rect) -> Vec<CommentPin> {
        let project = self.session.project();
        let mut pins = Vec::new();
        let mut on_item: HashMap<ItemId, usize> = HashMap::new();
        let mut on_track: HashMap<TrackId, usize> = HashMap::new();
        let heads: Vec<_> = self.track_rows().iter().map(|r| self.header_layout(lanes, r)).collect();
        for c in self.pinned() {
            match &c.on {
                Target::Items { items } => {
                    let Some(host) = items.iter().copied().find(|id| project.item(*id).is_some()) else { continue };
                    let Some(rect) = self.item_box(lanes, host) else { continue };
                    let n = on_item.entry(host).or_default();
                    let rect = Self::item_pin(rect, *n);
                    *n += 1;
                    if lanes.intersects(rect) {
                        pins.push(CommentPin { conversation: c.id, rect, header: false });
                    }
                }
                Target::Track { track } => {
                    let Some(room) = heads.iter().find(|h| h.track == *track).and_then(|h| h.comments) else { continue };
                    let n = on_track.entry(*track).or_default();
                    let rect = Rect::from_min_size(pos2(room.left() + *n as f32 * comment::STEP, room.top()), comment::ROOM);
                    *n += 1;
                    if rect.bottom() > lanes.top() {
                        pins.push(CommentPin { conversation: c.id, rect, header: true });
                    }
                }
                _ => {}
            }
        }
        pins
    }

    /// What is open at its pin: a conversation, or a new one (`None`).
    fn opened(&self) -> Option<Option<ConversationId>> {
        if self.comments.draft.is_some() {
            return Some(None);
        }
        let id = self.session.view().conversation?;
        self.session.comments().conversation(id).map(|_| Some(id))
    }

    /// Where the open conversation hangs from: under its pin, or where the pin of a new
    /// one will be; else where it was last.
    fn conversation_anchor(&self, lanes: Rect) -> Option<Pos2> {
        let under = |r: Rect| r.left_bottom() + vec2(2.0, 1.0);
        let on = match self.opened()? {
            Some(id) => {
                if let Some(pin) = self.comment_pins_in(lanes).into_iter().find(|p| p.conversation == id) {
                    return Some(under(pin.rect));
                }
                self.session.comments().conversation(id)?.on.clone()
            }
            None => self.comments.draft.clone()?,
        };
        let project = self.session.project();
        match &on {
            Target::Items { items } => {
                let host = items.iter().copied().find(|id| project.item(*id).is_some())?;
                let n =
                    self.pinned().filter(|c| matches!(&c.on, Target::Items { items } if items.first() == Some(&host))).count();
                self.item_box(lanes, host).map(|b| under(Self::item_pin(b, n)))
            }
            Target::Track { track } => {
                let row = self.track_rows().into_iter().find(|r| r.track == *track)?;
                let head = self.header_layout(lanes, &row);
                Some(pos2(head.name.right() + 2.0, head.name.bottom()))
            }
            _ => self.session.comment_secs(&on).map(|t| pos2(self.x_of(lanes, t), lanes.top() + 4.0)),
        }
        .or(self.comments.at)
    }

    /// Where the open conversation's parts are; none while none is open.
    pub fn conversation_layout(&self) -> Option<ConversationLayout> {
        let conversation = self.opened()?;
        let at = self.conversation_anchor(self.lanes).unwrap_or(self.lanes.center_top());
        let empty = conversation.is_none();
        let messages_h = if empty { 16.0 } else { self.comments.measured.unwrap_or(40.0).clamp(16.0, MESSAGES_MOST) };
        let height = HEAD_H + PAD + messages_h + PAD + FIELD_H + 8.0;
        let window = self.window;
        let x = at.x.min(window.right() - 6.0 - WIDTH).max(window.left() + 6.0);
        let y = match at.y + height > window.bottom() - 6.0 {
            // Above the pin where it would run out of the window below it.
            true => (at.y - 24.0 - height).max(window.top() + 6.0),
            false => at.y,
        };
        let rect = Rect::from_min_size(pos2(x, y), vec2(WIDTH, height));
        let head = Rect::from_min_size(rect.min, vec2(WIDTH, HEAD_H));
        let close = Rect::from_center_size(pos2(rect.right() - 6.0 - BUTTON_H * 0.5, head.center().y), vec2(BUTTON_H, BUTTON_H));
        let resolve = (!empty).then(|| {
            Rect::from_center_size(pos2(close.left() - 4.0 - RESOLVE_W * 0.5, head.center().y), vec2(RESOLVE_W, BUTTON_H))
        });
        let messages = Rect::from_min_size(pos2(rect.left() + PAD, head.bottom() + PAD), vec2(WIDTH - 2.0 * PAD, messages_h));
        let field = Rect::from_min_size(pos2(rect.left() + 8.0, messages.bottom() + PAD), vec2(WIDTH - 16.0, FIELD_H));
        Some(ConversationLayout { conversation, rect, head, resolve, close, messages, field })
    }

    /// Opens a new conversation on what is selected (`comment.add` with no words): the
    /// field opens at once where its pin will be, and nothing is kept until it is sent.
    pub(crate) fn new_comment(&mut self, args: &serde_json::Value) {
        let text = |key: &str| args.get(key).and_then(|v| v.as_str()).unwrap_or_default().to_string();
        let at = args.get("seconds").and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
        match self.session.comment_target(&text("on"), &text("id"), at) {
            Ok(target) => {
                self.session.view_mut().conversation = None;
                self.comments.draft = Some(target);
                self.comments.at = None;
            }
            Err(e) => self.message = e.to_string(),
        }
    }

    /// Opens `id` at its pin.
    fn open_conversation(&mut self, id: ConversationId) {
        self.comments.draft = None;
        self.comments.at = None;
        self.session.view_mut().conversation = Some(id);
    }

    /// Closes what is open; what was typed in an existing one is kept for it.
    pub(crate) fn close_conversation(&mut self) -> bool {
        let open = self.opened().is_some();
        self.keep_typed();
        self.comments.draft = None;
        self.comments.field_of = None;
        self.session.view_mut().conversation = None;
        open
    }

    fn keep_typed(&mut self) {
        if let Some(Some(id)) = self.comments.field_of {
            let typed = self.comments.field.text().to_string();
            match typed.is_empty() {
                true => self.comments.typed.remove(&id),
                false => self.comments.typed.insert(id, typed),
            };
        }
    }

    /// Whether the field of a conversation has the keys.
    pub(crate) fn conversation_typing(&self) -> bool {
        self.opened().is_some()
    }

    /// The field follows what is open: what was typed for it comes back.
    fn conversation_field(&mut self) {
        let now = self.opened();
        if now != self.comments.field_of {
            self.keep_typed();
            let typed = now.flatten().and_then(|id| self.comments.typed.get(&id).cloned()).unwrap_or_default();
            (self.comments.field, self.comments.field_of, self.comments.measured) = (TextField::new(typed), now, None);
        }
    }

    /// Takes the pointer in the open conversation, before the parts under it: its buttons
    /// act; a press beside it closes it and goes on to what it lands on.
    pub(crate) fn conversation_pointer(&mut self) {
        self.conversation_field();
        let Some(layout) = self.conversation_layout() else {
            self.comments.hover = None;
            return;
        };
        self.comments.at = Some(layout.rect.left_top());
        let pointer = self.pointer_in(Part::Conversation, layout.rect);
        self.comments.hover = pointer.over;
        let Some(p) = pointer.press() else {
            if pointer.pressed {
                self.close_conversation();
            }
            return;
        };
        let id = layout.conversation;
        if let Some((resolve, id)) = layout.resolve.zip(id).filter(|(r, _)| r.contains(p)) {
            let _ = resolve;
            self.press_on(places::CONVERSATION_RESOLVE);
            self.does(Kind::Click);
            let open = self.session.comments().conversation(id).is_some_and(|c| c.is_open());
            self.keep_typed();
            self.act(if open { "comment.resolve" } else { "comment.reopen" }, json!({ "conversation": id.to_string() }));
            if open {
                self.close_conversation();
            }
        } else if layout.close.contains(p) {
            self.press_on(places::CONVERSATION_CLOSE);
            self.does(Kind::Click);
            self.close_conversation();
        } else {
            self.press_on(places::CONVERSATION_REST);
        }
    }

    /// A press on a pin opens its conversation, with any tool: it selects nothing and
    /// moves nothing.
    pub(crate) fn press_comment_pin(&mut self, p: Pos2, lanes: Rect, mods: egui::Modifiers) -> bool {
        // A `⌃`-press alone is a right click: on an item it opens the item's menu.
        if mods.ctrl && !mods.command {
            return false;
        }
        let Some(pin) = self.comment_pins_in(lanes).into_iter().rfind(|pin| pin.rect.contains(p)) else { return false };
        self.press_on(if pin.header { headers::COMMENT_PIN } else { lanes::COMMENT_PIN });
        self.does(Kind::Click);
        self.open_conversation(pin.conversation);
        true
    }

    /// The keys while a conversation is open: they go to its field. Enter sends, Escape
    /// closes.
    pub(crate) fn conversation_input(&mut self, events: &[egui::Event]) {
        self.conversation_field();
        for event in events {
            match event {
                egui::Event::Text(text) | egui::Event::Paste(text) => self.comments.field.insert(text),
                egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => match physical_key.unwrap_or(*key) {
                    egui::Key::Enter => self.send_comment(),
                    egui::Key::Escape => {
                        self.close_conversation();
                        return;
                    }
                    key => {
                        self.comments.field.key(key, *modifiers);
                    }
                },
                _ => {}
            }
        }
    }

    /// Sends what is typed: the first message of a new conversation, or a reply.
    fn send_comment(&mut self) {
        let text = self.comments.field.text().trim().to_string();
        if text.is_empty() {
            return;
        }
        let sent = match (self.comments.draft.clone(), self.opened()) {
            (Some(on), _) => self.session.start_conversation(on, &text).map(|id| {
                self.comments.draft = None;
                // The field is the conversation's now, and empty.
                self.comments.field_of = Some(Some(id));
                self.session.view_mut().conversation = Some(id);
                format!("Comment on {}", self.on_words(id).0)
            }),
            (None, Some(Some(id))) => {
                let was_open = self.session.comments().conversation(id).is_some_and(|c| c.is_open());
                self.session.reply(id, &text).map(|_| match was_open {
                    true => format!("Replied on {}", self.on_words(id).0),
                    false => format!("Replied on {}: it is open again", self.on_words(id).0),
                })
            }
            _ => return,
        };
        match sent {
            Ok(said) => {
                self.comments.field = TextField::default();
                self.message = said;
            }
            Err(e) => self.message = e.to_string(),
        }
    }

    /// What a conversation is on and where, in words: the title line's two lines.
    fn on_words(&self, id: ConversationId) -> (String, String) {
        match self.session.comments().conversation(id) {
            Some(c) => self.target_words(&c.on),
            None => ("A comment".into(), String::new()),
        }
    }

    fn target_words(&self, on: &Target) -> (String, String) {
        let project = self.session.project();
        let tempo = &project.props.tempo;
        let bar = |secs: f64| tempo.bar_at_secs(secs).floor() as u32 + 1;
        let bars = |a: f64, b: f64| match (bar(a), bar((b - 1e-6).max(a))) {
            (p, q) if q > p => format!("bars {p}–{q}"),
            (p, _) => format!("bar {p}"),
        };
        match on {
            Target::Song => ("The song".into(), "as a whole".into()),
            Target::Track { track } => match project.track(*track) {
                Some(t) => (t.props.name.clone(), if t.children.is_empty() { "Track" } else { "Folder" }.into()),
                None => ("A track".into(), "the track was deleted".into()),
            },
            Target::Section { section } => match project.props.sections.iter().find(|s| s.id == *section) {
                Some(s) if s.is_marker() => (s.name.clone(), format!("Marker · {}", bars(s.start, s.start))),
                Some(s) => (s.name.clone(), format!("Section · {}", bars(s.start, s.end()))),
                None => ("A section".into(), "the section was removed".into()),
            },
            Target::Bar { at } => {
                let secs = moody_core::secs_at(tempo, *at);
                let (b, within) = tempo.bar_at(tempo.beat_at(secs));
                let beat = within.floor() as u32 + 1;
                let what = if within > 1e-6 { format!("Bar {}.{beat}", b + 1) } else { format!("Bar {}", b + 1) };
                (what, "A place in the song".into())
            }
            Target::Stretch { start, end } => {
                let (a, b) = (moody_core::secs_at(tempo, *start), moody_core::secs_at(tempo, *end));
                let mut what = bars(a, b);
                what[..1].make_ascii_uppercase();
                (what, "A stretch of the song".into())
            }
            Target::Items { items } => {
                let live: Vec<_> = items.iter().filter_map(|id| project.item(*id)).collect();
                let name = match (items.len(), live.first()) {
                    (1, Some(r)) => self.item_name(r.item),
                    (1, None) => "An item".into(),
                    (n, _) => format!("{n} items"),
                };
                if live.is_empty() {
                    let gone = if items.len() > 1 { "the items were deleted" } else { "the item was deleted" };
                    return (name, gone.into());
                }
                let mut tracks: Vec<&str> = Vec::new();
                for r in &live {
                    if !tracks.contains(&r.track.props.name.as_str()) {
                        tracks.push(&r.track.props.name);
                    }
                }
                let a = live.iter().map(|r| r.item.start).fold(f64::INFINITY, f64::min);
                let b = live.iter().map(|r| r.item.end()).fold(0.0, f64::max);
                let lead = if items.len() > 1 { "" } else { "Item · " };
                (name, format!("{lead}{} · {}", tracks.join(", "), bars(a, b)))
            }
        }
    }

    /// Draws the pins over the items and in the headers, and, for the open conversation,
    /// its place: a dashed edge round its items, a line down the lanes at its bar, a wash
    /// over its stretch.
    pub(crate) fn draw_comment_pins(&self, lane_clip: &Painter, head_clip: &Painter, lanes: Rect, hover: Option<Pos2>) {
        let t = &self.theme;
        let open = self.session.view().conversation;
        if let Some(c) = open.and_then(|id| self.session.comments().conversation(id)) {
            match &c.on {
                Target::Items { items } => {
                    for host in items.iter().filter_map(|id| self.item_box(lanes, *id)) {
                        dashed(lane_clip, host.shrink(1.0), t.text);
                    }
                }
                Target::Bar { at } => {
                    let x = self.x_of(lanes, moody_core::secs_at(&self.session.project().props.tempo, *at)).round();
                    lane_clip.vline(x, lanes.y_range(), Stroke::new(1.0, t.accent.gamma_multiply(0.7)));
                }
                Target::Stretch { start, end } => {
                    let tempo = &self.session.project().props.tempo;
                    let (x0, x1) = (
                        self.x_of(lanes, moody_core::secs_at(tempo, *start)),
                        self.x_of(lanes, moody_core::secs_at(tempo, *end)),
                    );
                    let wash = Rect::from_x_y_ranges(x0..=x1, lanes.y_range());
                    lane_clip.rect_filled(wash, 0.0, t.accent.gamma_multiply(0.07));
                    for x in [x0, x1] {
                        lane_clip.vline(x, lanes.y_range(), Stroke::new(1.0, t.accent.gamma_multiply(0.5)));
                    }
                }
                _ => {}
            }
        }
        for pin in self.comment_pins_in(lanes) {
            let Some(c) = self.session.comments().conversation(pin.conversation) else { continue };
            let shown = comment::Pin { messages: c.messages.len(), resolved: !c.is_open(), lit: open == Some(c.id), new: false };
            let painter = if pin.header { head_clip } else { lane_clip };
            comment::pin(painter, t, pin.rect, shown, State::hovered(pin.rect, hover));
        }
    }

    /// Draws the open conversation over the window.
    pub(crate) fn conversation_ui(&mut self, ctx: &egui::Context) {
        let Some(layout) = self.conversation_layout() else { return };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("conversation")));
        let t = &self.theme;
        let hover = self.comments.hover;
        kit::menu::frame(&painter, t, layout.rect);
        let conversation = layout.conversation.and_then(|id| self.session.comments().conversation(id));
        let on = match (conversation, &self.comments.draft) {
            (Some(c), _) => c.on.clone(),
            (None, Some(on)) => on.clone(),
            (None, None) => return,
        };
        // The title line: what it is on and where, Resolve and the cross.
        let (what, sub) = self.target_words(&on);
        let text_right = layout.resolve.unwrap_or(layout.close).left() - 6.0;
        let left = layout.rect.left() + PAD;
        let room = text_right - left;
        let galley = crate::scroll::fitted(&painter, &what, FontId::proportional(12.5), t.text, room);
        painter.galley(pos2(left, layout.head.center().y - galley.size().y), galley, t.text);
        let galley = crate::scroll::fitted(&painter, &sub, FontId::proportional(NAME_FONT), t.dim, room);
        painter.galley(pos2(left, layout.head.center().y + 1.0), galley, t.dim);
        if let Some(resolve) = layout.resolve {
            let word = if conversation.is_some_and(|c| !c.is_open()) { "Reopen" } else { "Resolve" };
            kit::button::text(&painter, t, resolve, word, State::hovered(resolve, hover), false);
        }
        kit::button::close(&painter, t, layout.close, State::hovered(layout.close, hover));
        let y = layout.head.bottom();
        painter.hline(layout.rect.x_range(), y, Stroke::new(1.0, t.line));

        // The messages, the newest at the foot; the oldest go out of sight at the top.
        let clip = painter.with_clip_rect(layout.messages);
        let width = layout.messages.width();
        let mut blocks: Vec<(String, String, egui::Color32, std::sync::Arc<egui::Galley>)> = Vec::new();
        let me = self.session.author().id;
        let now = now_ms();
        match conversation {
            None => {
                let hint = "Nothing is kept until the first message is sent.".to_string();
                let galley = painter.layout(hint, FontId::proportional(NAME_FONT), t.dim, width);
                blocks.push((String::new(), String::new(), t.dim, galley));
            }
            Some(c) => {
                for m in &c.messages {
                    let who = self.session.comments().name(m.by).unwrap_or("Someone").to_string();
                    let when = ago(m.id.unix_ms(), now) + if m.edited { " · edited" } else { "" };
                    let colour = if m.by == me { t.accent } else { t.text };
                    let galley = painter.layout(m.text.clone(), FontId::proportional(TEXT_FONT), t.text, width);
                    blocks.push((who, when, colour, galley));
                }
                if let Some((by, at)) = c.resolved {
                    let who = self.session.comments().name(by).unwrap_or("someone");
                    let line = format!("Resolved by {who} · {}", ago(at.unix_ms(), now));
                    let galley = painter.layout(line, FontId::proportional(NAME_FONT), t.dim, width);
                    blocks.push((String::new(), String::new(), t.dim, galley));
                }
            }
        }
        let name_h = NAME_FONT + 4.0;
        let block_h = |b: &(String, String, egui::Color32, std::sync::Arc<egui::Galley>)| {
            if b.0.is_empty() { b.3.size().y } else { name_h + b.3.size().y }
        };
        let total = blocks.iter().map(block_h).sum::<f32>() + GAP * blocks.len().saturating_sub(1) as f32;
        let mut y = layout.messages.top() - (total - layout.messages.height()).max(0.0);
        for block in &blocks {
            let (who, when, colour, galley) = block;
            let mut at = y;
            if !who.is_empty() {
                let name = clip.text(pos2(left, at), Align2::LEFT_TOP, who, FontId::proportional(NAME_FONT), *colour);
                clip.text(pos2(name.right() + 6.0, at), Align2::LEFT_TOP, when, FontId::proportional(NAME_FONT), t.dim);
                at += name_h;
            }
            clip.galley(pos2(left, at), galley.clone(), t.text);
            y += block_h(block) + GAP;
        }
        if self.comments.measured.is_none_or(|m| (m - total).abs() > 0.5) {
            self.comments.measured = Some(total);
            ctx.request_repaint();
        }

        // The field, which has the keys while the conversation is open.
        let field = layout.field;
        let at = pos2(field.left() + 8.0, field.center().y);
        let placeholder = match conversation {
            None => "Comment, then Enter",
            Some(c) if !c.is_open() => "Reply, and it is open again",
            Some(_) => "Reply, then Enter",
        };
        let font = FontId::proportional(TEXT_FONT);
        kit::value::filter(&painter, t, field, 5.0, (&self.comments.field, true), placeholder, (at, font.clone()));
        if self.comments.field.is_empty() {
            painter.text(at + vec2(2.0, 0.0), Align2::LEFT_CENTER, placeholder, font, t.faint);
        }
    }
}

/// A dashed edge round `rect`: an item a conversation is on, while it is open.
fn dashed(painter: &Painter, rect: Rect, colour: egui::Color32) {
    let corners = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()];
    painter.extend(Shape::dashed_line(&corners, Stroke::new(1.5, colour), 4.0, 3.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_long_ago_is_said_in_a_few_characters() {
        let now = 1_795_000_000_000;
        assert_eq!(ago(now - 20_000, now), "now");
        assert_eq!(ago(now - 5 * 60_000, now), "5 min");
        assert_eq!(ago(now - 3 * 3_600_000, now), "3 h");
        // 2026-11-24, in UTC.
        assert_eq!(ago(1_795_478_400_000, 1_796_256_000_000), "24 Nov");
    }
}
