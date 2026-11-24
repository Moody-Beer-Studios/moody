//! The Properties window (the design page's `info`): what the selected item is made of.
//! There is one, a small window of its own that follows the selection and stays open while
//! the main window is worked in. It holds nothing: every frame it says what the project
//! says. Read only so far, and of the file only its name.

use crate::app::App;
use crate::mixer::db_text;
use eframe::egui::{self, Align2, FontId, Rect, pos2, vec2};
use moody_model::{Fade, Item, ItemRef};
use std::path::Path;

pub(crate) const PROPERTIES: &str = "item.properties";
const WIDTH: f32 = 300.0;
const ROW_H: f32 = 20.0;
const PAD: f32 = 12.0;
/// Where a line's value starts, past its label.
const VALUE_X: f32 = 74.0;

/// A line of the window.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Line {
    /// The name of a block.
    Heading(&'static str),
    Value(&'static str, String),
    /// The part of its file an item plays, as shares of the file's length.
    Part(f32, f32),
    /// Said alone: that nothing is selected.
    Note(String),
}

/// Minutes, seconds and milliseconds.
fn clock(t: f64) -> String {
    let t = t.max(0.0);
    format!("{}:{:06.3}", (t / 60.0) as u64, t % 60.0)
}

fn fade(fade: &Fade) -> String {
    if fade.len > 0.0 { format!("{:.0} ms", fade.len * 1000.0) } else { "none".to_string() }
}

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

impl App {
    /// `item.properties`: ⌘I shows the window and closes it again; the item's menu shows it.
    pub(crate) fn properties_command(&mut self, open: bool) {
        self.properties = open || !self.properties;
    }

    /// Where the window was drawn, while it is drawn inside the main window (as it is
    /// where there cannot be a second one, and in the tests).
    pub fn properties_rect(&self) -> Option<Rect> {
        self.properties.then_some(self.properties_rect).filter(|rect| rect.is_positive())
    }

    pub fn properties_shown(&self) -> bool {
        self.properties
    }

    /// A place and a length, in bars and in time.
    fn at_text(&self, t: f64) -> String {
        format!("{} · {}", self.ruler_position(t), clock(t))
    }

    fn length_text(&self, start: f64, end: f64) -> String {
        let (bars, beats) = self.range_len(start, end);
        let musical = match (bars, beats) {
            (0, beats) => count(beats as usize, "beat"),
            (bars, 0) => count(bars as usize, "bar"),
            (bars, beats) => format!("{} {}", count(bars as usize, "bar"), count(beats as usize, "beat")),
        };
        format!("{musical} · {}", clock(end - start))
    }

    /// The name an item goes by: its own, else its file's, as the timeline labels it.
    fn item_name(&self, item: &Item) -> String {
        let source = item.source().and_then(|id| self.session.project().source(id));
        let stem = || source.and_then(|s| Path::new(&s.path).file_stem().map(|n| n.to_string_lossy().to_string()));
        item.name.clone().or_else(stem).unwrap_or_else(|| if item.is_midi() { "MIDI" } else { "Click" }.to_string())
    }

    fn one_item(&self, found: ItemRef) -> Vec<Line> {
        let item = found.item;
        let mut lines = vec![
            Line::Heading(if item.is_midi() { "Item, MIDI" } else { "Item" }),
            Line::Value("Name", self.item_name(item)),
            Line::Value("Track", found.track.props.name.clone()),
            Line::Value("Start", self.at_text(item.start)),
            Line::Value("End", self.at_text(item.end())),
            Line::Value("Length", self.length_text(item.start, item.end())),
        ];
        if found.track.lanes.len() > 1 {
            lines.push(Line::Value("Take lane", found.lane.name.clone()));
        }
        if let Some(midi) = item.midi() {
            let notes = &midi.clip.notes;
            let pitches = notes.iter().map(|n| n.pitch);
            let range = match (pitches.clone().min(), pitches.max()) {
                (Some(low), Some(high)) if low != high => {
                    format!(", {} to {}", crate::editor::pitch_name(low), crate::editor::pitch_name(high))
                }
                (Some(only), _) => format!(", {}", crate::editor::pitch_name(only)),
                _ => String::new(),
            };
            lines.push(Line::Value("Notes", format!("{}{range}", notes.len())));
            let channels: std::collections::BTreeSet<u8> =
                notes.iter().map(|n| n.ch).chain(midi.clip.controls.iter().map(|c| c.ch)).collect();
            let channels: Vec<String> = channels.iter().map(|ch| (ch + 1).to_string()).collect();
            lines.push(Line::Value("Channels", if channels.is_empty() { "none".into() } else { channels.join(", ") }));
        }
        if let Some(source) = item.source().and_then(|id| self.session.project().source(id)) {
            let secs = source.frames as f64 / source.rate.max(1) as f64;
            // Where in the file it starts and ends: by its warp when it has one.
            let from = item.source_at(item.start).or(item.offset()).unwrap_or(0.0);
            let to = item.source_at(item.end() - 1e-9).unwrap_or(from + item.len);
            let (from, to) = (from.min(to), from.max(to));
            let name = Path::new(&source.path).file_name().map_or(source.path.clone(), |n| n.to_string_lossy().to_string());
            let offline = if self.is_offline(source.id) { " · offline" } else { "" };
            lines.push(Line::Value("File", format!("{name}{offline}")));
            lines.push(Line::Value("Plays", format!("{} to {} of {}", clock(from), clock(to), clock(secs))));
            if secs > 0.0 {
                lines.push(Line::Part((from / secs).clamp(0.0, 1.0) as f32, (to / secs).clamp(0.0, 1.0) as f32));
            }
        }
        if !item.is_midi() {
            lines.push(Line::Value("Gain", format!("{} dB", db_text(item.gain_db))));
            lines.push(Line::Value("Fades", format!("in {} · out {}", fade(&item.fade_in), fade(&item.fade_out))));
        }
        let done =
            [(item.mute, "muted"), (item.reversed, "reversed"), (item.rendered, "rendered"), (item.varispeed, "varispeed")];
        let done: Vec<&str> = done.into_iter().filter(|(is, _)| *is).map(|(_, what)| what).collect();
        if !done.is_empty() {
            lines.push(Line::Value("Done to it", done.join(", ")));
        }
        lines
    }

    /// What the window says now: about the one item selected, about several, or that
    /// there is none.
    pub(crate) fn properties_lines(&self) -> Vec<Line> {
        let project = self.session.project();
        let items: Vec<ItemRef> = self.session.view().selection.items.iter().filter_map(|id| project.item(*id)).collect();
        match items.as_slice() {
            [] => vec![Line::Note("No item is selected.".to_string())],
            [one] => self.one_item(ItemRef { track: one.track, lane: one.lane, item: one.item }),
            many => {
                let start = many.iter().map(|i| i.item.start).fold(f64::INFINITY, f64::min);
                let end = many.iter().map(|i| i.item.end()).fold(0.0, f64::max);
                let together: f64 = many.iter().map(|i| i.item.len).sum();
                let files: std::collections::BTreeSet<_> = many.iter().filter_map(|i| i.item.source()).collect();
                let offline = files.iter().filter(|id| self.is_offline(**id)).count();
                let files = match offline {
                    0 => count(files.len(), "file"),
                    n => format!("{}, {n} offline", count(files.len(), "file")),
                };
                vec![
                    Line::Heading("Items"),
                    Line::Value("Selected", count(many.len(), "item")),
                    Line::Value("From", self.at_text(start)),
                    Line::Value("To", self.at_text(end)),
                    Line::Value("Together", clock(together)),
                    Line::Value("They play", files),
                ]
            }
        }
    }

    /// Shows the window while it is open: a window of the system's where there can be one,
    /// else one inside the main window.
    pub(crate) fn properties_ui(&mut self, ctx: &egui::Context) {
        if !self.properties {
            return;
        }
        let lines = self.properties_lines();
        let height = 2.0 * PAD + lines.len() as f32 * ROW_H;
        let theme = self.theme.clone();
        let embedded = ctx.embed_viewports();
        let draw = |ui: &mut egui::Ui| -> Rect {
            let (rect, _) = ui.allocate_exact_size(vec2(WIDTH, height), egui::Sense::hover());
            let painter = ui.painter();
            if !embedded {
                painter.rect_filled(ui.ctx().content_rect(), 0.0, theme.panel);
            }
            let (body, small) = (FontId::proportional(11.5), FontId::proportional(10.0));
            let mut y = rect.top() + PAD;
            for line in &lines {
                let mid = y + ROW_H * 0.5;
                let left = rect.left() + PAD;
                match line {
                    Line::Heading(name) => {
                        painter.text(pos2(left, mid), Align2::LEFT_CENTER, name.to_uppercase(), small.clone(), theme.dim);
                    }
                    Line::Value(label, value) => {
                        painter.text(pos2(left, mid), Align2::LEFT_CENTER, *label, body.clone(), theme.dim);
                        let room = rect.right() - PAD - (left + VALUE_X);
                        // One too long ends in an ellipsis.
                        let mut job = egui::text::LayoutJob::simple_singleline(value.clone(), body.clone(), theme.text);
                        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
                        let galley = painter.layout_job(job);
                        painter.galley(pos2(left + VALUE_X, mid - galley.size().y * 0.5), galley, theme.text);
                    }
                    Line::Part(from, to) => {
                        let whole = Rect::from_min_max(pos2(left + VALUE_X, mid - 3.0), pos2(rect.right() - PAD, mid + 3.0));
                        painter.rect_filled(whole, 2.0, theme.line);
                        let x = |share: f32| whole.left() + whole.width() * share;
                        let part =
                            Rect::from_min_max(pos2(x(*from), whole.top()), pos2(x(*to).max(x(*from) + 2.0), whole.bottom()));
                        painter.rect_filled(part, 2.0, theme.accent);
                    }
                    Line::Note(words) => {
                        painter.text(pos2(left, mid), Align2::LEFT_CENTER, words, body.clone(), theme.dim);
                    }
                }
                y += ROW_H;
            }
            rect
        };
        let (mut close, mut drawn) = (false, Rect::NOTHING);
        if embedded {
            // Inside the main window it starts at the right of the lanes, clear of the headers.
            let lanes = self.layout().lanes;
            let mut open = true;
            let window = egui::Window::new("Properties")
                .default_pos(pos2(lanes.right() - WIDTH - 40.0, lanes.top() + 24.0))
                .resizable(false)
                .collapsible(false)
                .fade_in(false)
                .open(&mut open);
            drawn = window.show(ctx, draw).and_then(|shown| shown.inner).unwrap_or(Rect::NOTHING);
            close = !open;
        } else {
            let builder = egui::ViewportBuilder::default()
                .with_title("Properties")
                .with_inner_size([WIDTH, height.max(120.0)])
                .with_resizable(false);
            let mut draw = Some(draw);
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("properties"), builder, |ui, _| {
                drawn = draw.take().map_or(Rect::NOTHING, |draw| draw(ui));
                // Its own close button, and the key that opened it while it has the keys.
                close = ui.input(|i| i.viewport().close_requested() || (i.modifiers.command && i.key_pressed(egui::Key::I)));
            });
        }
        self.properties_rect = drawn;
        if close {
            self.properties = false;
        }
    }
}
