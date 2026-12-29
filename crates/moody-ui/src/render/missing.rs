//! What the ticked files would be without, listed over their names before any is written,
//! and the question a render with something missing waits for (design page
//! `#rendermissing`, issue #418). `Job::missing` says what is missing; this shows it, helps
//! with each, and holds the render back until it is answered.

use super::{LINE_H, Range, RenderLayout, RenderPanel, Source};
use crate::app::App;
use crate::gestures::Kind;
use crate::gestures::panels as places;
use crate::kit;
use crate::panel::{BUTTON_H, Lower};
use crate::scroll::{self, Spans};
use crate::theme::tint;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use moody_engine::render::{Job, Lacking, Missing, Settings, WhenMissing};
use moody_model::SourceId;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

const PAD: f32 = 8.0;
const TITLE_H: f32 = 22.0;
/// A thing that is missing: its name, what becomes of it, and where it is heard.
const THING_H: f32 = 48.0;
const HELP_W: f32 = 52.0;
const ASK_H: f32 = 30.0;

/// What a job's files would be without, and how many files with sound it has.
#[derive(Clone, Debug, Default)]
pub(super) struct Lost {
    pub things: Vec<Missing>,
    files: usize,
}

impl Lost {
    pub fn of(app: &App, job: &Job) -> Lost {
        Lost { things: app.plugins.missing_in(job), files: job.files.iter().filter(|f| !f.is_midi()).count() }
    }

    /// "in the file", "in both files", "in 2 of 4 files".
    fn heard(&self, thing: &Missing) -> String {
        match (thing.files.len(), self.files) {
            (_, 1) => "in the file".into(),
            (2, 2) => "in both files".into(),
            (n, all) if n == all => format!("in all {all} files"),
            (n, all) => format!("in {n} of {all} files"),
        }
    }
}

/// A render that something is missing for: asked about, or refused by its settings.
pub(super) struct Asking {
    label: String,
    cells: Vec<(Source, Range)>,
    settings: Settings,
    /// Whether it is what is ticked, and then follows the ticks and the settings.
    ticked: bool,
    lost: Lost,
    /// The ticks and settings when it was asked: another command's question goes when they change.
    of: (BTreeSet<(Source, Range)>, Settings),
}

/// What the list was made from: it is made again when one of these changes.
#[derive(Clone, PartialEq)]
pub(super) struct Of {
    ticks: BTreeSet<(Source, Range)>,
    settings: Settings,
    revision: u64,
    selection: Option<(f64, f64)>,
    offline: Vec<SourceId>,
    live: usize,
    /// Audio files still read; plug-ins still loaded or looked for.
    loading: (usize, bool, bool),
}

/// Where the list is, for drawing, the pointer and tests.
#[derive(Clone, Debug)]
pub struct MissingLayout {
    pub rect: Rect,
    /// The things in sight, by their place in the list, each with its button.
    pub things: Vec<(usize, Rect, Rect)>,
    /// Where they scroll, and how tall they are together.
    pub list: Rect,
    pub list_h: f32,
    /// "Render without them" and "Don't render", while it asks.
    pub ask: Option<(Rect, Rect)>,
    /// The line that says why nothing is written, where the settings refuse.
    pub refused: Option<Rect>,
}

impl RenderPanel {
    /// What the box shows: the render asked about, else what is ticked.
    fn shown_lost(&self) -> &Lost {
        self.asking.as_ref().map_or(&self.lost, |a| &a.lost)
    }

    /// Whether what is ticked is held back by its settings.
    pub(super) fn refuses(&self) -> bool {
        self.settings.missing == WhenMissing::Stop && !self.lost.things.is_empty()
    }
}

impl App {
    /// What the ticked files would be without, as the panel lists it: the names.
    pub fn render_missing(&self) -> Vec<String> {
        self.render.shown_lost().things.iter().map(|m| self.missing_name(m)).collect()
    }

    /// Holds back a render whose files would miss something: true while it must wait.
    pub(super) fn ask_missing(&mut self, label: &str, cells: &[(Source, Range)], settings: &Settings, job: &Job) -> bool {
        self.render.asking = None;
        let lost = Lost::of(self, job);
        if lost.things.is_empty() {
            return false;
        }
        let names = lost.things.iter().map(|m| self.missing_name(m)).collect::<Vec<_>>().join(", ");
        self.message = match settings.missing {
            WhenMissing::Ask => format!("nothing is written yet, {names} missing: render without, or not"),
            WhenMissing::Stop => format!("not rendered, {names} missing"),
        };
        self.render.asking = Some(Asking {
            label: label.to_string(),
            cells: cells.to_vec(),
            settings: settings.clone(),
            ticked: *settings == self.render.settings && cells == self.ticked(),
            lost,
            of: (self.render.ticks.clone(), self.render.settings.clone()),
        });
        self.render.missing_scroll = 0.0;
        self.open_task(Lower::Render);
        true
    }

    /// "Render without them": the render that waits goes on as it was asked for.
    pub(super) fn render_anyway(&mut self) {
        match self.render.asking.take() {
            Some(a) if a.settings.missing == WhenMissing::Ask => self.render_now(a.label, a.cells, a.settings, true),
            asking => {
                self.render.asking = asking;
                self.message = "no render waits to be told to go on".into();
            }
        }
    }

    /// "Don't render".
    pub(super) fn render_not(&mut self) {
        self.message = match self.render.asking.take() {
            Some(a) => format!("{}: not rendered", a.label),
            None => "no render waits to be told to go on".into(),
        };
    }

    /// Each frame: the list follows what it was made from, while the panel is shown or a
    /// render waits.
    pub(super) fn follow_missing(&mut self) {
        if !self.render_shown() && self.render.asking.is_none() {
            return;
        }
        let of = Of {
            ticks: self.render.ticks.clone(),
            settings: self.render.settings.clone(),
            revision: self.session.revision(),
            selection: self.session.view().range,
            offline: self.offline(),
            live: self.freezes.live.len(),
            loading: (self.loading(), self.plugins.loading().is_some(), self.plugins.is_scanning()),
        };
        if self.render.lost_of.as_ref() == Some(&of) {
            return;
        }
        // Audio not read yet is not missing.
        self.render.lost =
            if of.loading.0 > 0 { Lost::default() } else { self.lost_in(&self.ticked(), self.render.settings.clone()) };
        if of.loading.0 == 0
            && let Some(mut asking) = self.render.asking.take()
        {
            let same = asking.of == (of.ticks.clone(), of.settings.clone());
            if asking.ticked {
                asking.settings = of.settings.clone();
                asking.cells = self.ticked();
                asking.lost = self.render.lost.clone();
            } else if same {
                asking.lost = self.lost_in(&asking.cells, asking.settings.clone());
            }
            // Once refused by the settings, they were changed: the ticks' own list says the rest.
            let settled = asking.lost.things.is_empty() || !(asking.ticked || same);
            if !settled {
                self.render.asking = Some(asking);
            }
        }
        self.render.lost_of = Some(of);
    }

    fn lost_in(&self, cells: &[(Source, Range)], settings: Settings) -> Lost {
        // Most often nothing is ticked that could miss anything: a look at a job costs a copy
        // of the project.
        if cells.is_empty() {
            return Lost::default();
        }
        let (name, date) = (self.project_name(), super::today());
        let folder = self.render_folder();
        let (job, _) = self.render_job(&self.render_scope(&name, &date), settings, cells, &folder);
        Lost::of(self, &job)
    }

    fn missing_name(&self, thing: &Missing) -> String {
        match &thing.what {
            Lacking::Audio(id) => {
                self.session.project().source(*id).map_or_else(|| "a recording".into(), |s| crate::relink::file_name(&s.path))
            }
            Lacking::File(path) => file_name(path),
            Lacking::Plugin(kind) => kind.name().to_string(),
        }
    }

    /// What it is and what is heard in its place.
    fn missing_why(&self, thing: &Missing) -> String {
        match &thing.what {
            Lacking::Audio(_) => "Audio that cannot be read: silent".into(),
            Lacking::File(path) => match self.fx_playing(&path.to_string_lossy()).first() {
                Some(fx) => format!("The file of {fx}: it plays without"),
                None => "The file of an effect: it plays without".into(),
            },
            // "“Verb” is not installed" under its name: the name once.
            Lacking::Plugin(_) => match thing.why.split_once("” ") {
                Some((_, why)) => format!("A plug-in that {why}: left out"),
                None => format!("{}: left out", thing.why),
            },
        }
    }

    fn missing_where(&self, thing: &Missing, lost: &Lost) -> String {
        let project = self.session.project();
        let tracks = thing.tracks.iter().filter_map(|id| project.track(*id)).map(|t| t.props.name.clone());
        let on: Vec<String> = tracks.chain(thing.master.then(|| "Master".to_string())).collect();
        format!("{} · {}", on.join(", "), lost.heard(thing))
    }

    /// The button of a thing: Media files' look for a file, or the track of a plug-in.
    pub(super) fn help_missing(&mut self, n: usize) {
        let Some(thing) = self.render.shown_lost().things.get(n).cloned() else { return };
        let source = match &thing.what {
            Lacking::Audio(id) => Some(*id),
            Lacking::File(path) => self.lost_file(path),
            Lacking::Plugin(_) => None,
        };
        if let Some(source) = source {
            self.run_command(crate::mediapanel::FIND_FILE, json!({ "source": source.to_string() }));
            return;
        }
        let name = self.missing_name(&thing);
        let on = match thing.tracks.first() {
            Some(&id) => {
                self.session.view_mut().selection.tracks = [id].into();
                if let Some(row) = self.track_rows().into_iter().find(|row| row.track == id) {
                    self.reveal_row(row.top, row.total());
                }
                self.session.project().track(id).map(|t| t.props.name.clone()).unwrap_or_default()
            }
            None => "the master".into(),
        };
        self.message = format!("{name}, on {on}: install it, or replace it with one you have");
    }

    /// The box in `room`, under the Render button; nothing while nothing is missing.
    pub(super) fn missing_layout(&self, room: Rect) -> Option<MissingLayout> {
        let lost = self.render.shown_lost();
        if lost.things.is_empty() {
            return None;
        }
        let asking = self.render.asking.as_ref();
        let refused = asking.map_or(self.render.refuses(), |a| a.settings.missing == WhenMissing::Stop);
        // The Render button says it of what is ticked.
        let told = refused && asking.is_some_and(|a| !a.ticked);
        let foot = match (told, asking.filter(|_| !refused)) {
            (true, _) => LINE_H + 4.0,
            (false, Some(_)) => ASK_H,
            _ => 4.0,
        };
        let spans = Spans::stacked(std::iter::repeat_n(THING_H, lost.things.len()), 0.0, 0.0);
        // At most over half the column, so that the names stay in sight, and always one whole.
        let most = (room.height() * 0.6 - TITLE_H - foot).max(THING_H);
        let list_h = spans.total.min(most);
        let rect = Rect::from_min_size(room.min, vec2(room.width(), TITLE_H + list_h + foot));
        let list = Rect::from_min_size(pos2(rect.left(), rect.top() + TITLE_H), vec2(rect.width(), list_h));
        let things = spans.place(list_h, self.render.missing_scroll).into_iter().enumerate().filter_map(|(n, at)| {
            let row = Rect::from_min_size(pos2(list.left() + PAD, list.top() + at?), vec2(list.width() - 2.0 * PAD, THING_H));
            let help = Rect::from_center_size(pos2(row.right() - HELP_W * 0.5, row.center().y), vec2(HELP_W, BUTTON_H));
            Some((n, row, help))
        });
        let at = pos2(rect.left() + PAD, list.bottom());
        let ask = (!refused && asking.is_some()).then(|| {
            let go = Rect::from_min_size(at + vec2(0.0, 5.0), vec2(132.0, BUTTON_H));
            (go, Rect::from_min_size(pos2(go.right() + 6.0, go.top()), vec2(92.0, BUTTON_H)))
        });
        let refused = told.then(|| Rect::from_min_size(at, vec2(rect.width() - 2.0 * PAD, LINE_H + 2.0)));
        Some(MissingLayout { rect, things: things.collect(), list, list_h: spans.total, ask, refused })
    }

    /// A press in the box; false when it landed beside it.
    pub(super) fn press_missing(&mut self, p: Pos2, layout: &RenderLayout) -> bool {
        let Some(at) = layout.missing.as_ref().filter(|m| m.rect.contains(p)) else { return false };
        if let Some((n, ..)) = at.things.iter().find(|(_, _, help)| at.list.contains(p) && help.contains(p)) {
            self.did(places::RENDER_HELP, Kind::Click);
            self.help_missing(*n);
        } else if at.ask.is_some_and(|(go, _)| go.contains(p)) {
            self.did(places::RENDER_ASK, Kind::Click);
            self.run_command("render.anyway", Value::Null);
        } else if at.ask.is_some_and(|(_, no)| no.contains(p)) {
            self.did(places::RENDER_ASK, Kind::Click);
            self.run_command("render.not", Value::Null);
        } else {
            self.press_on(places::RENDER_REST);
        }
        true
    }

    pub(super) fn draw_missing(&self, painter: &Painter, at: &MissingLayout) {
        let t = &self.theme;
        let lost = self.render.shown_lost();
        let armed = |amount: f32, over: Color32| tint([t.armed.r(), t.armed.g(), t.armed.b()], amount, over);
        let line = Stroke::new(1.0, armed(0.2, t.line));
        painter.rect_filled(at.rect, 6.0, armed(0.07, t.strip));
        painter.rect_stroke(at.rect, 6.0, Stroke::new(1.0, armed(0.45, t.line)), StrokeKind::Inside);
        let count = match lost.things.len() {
            1 => "One thing is missing".to_string(),
            n => format!("{n} things are missing"),
        };
        // A render that is not what is ticked says which it is.
        let title = match self.render.asking.as_ref().filter(|a| !a.ticked) {
            Some(a) => format!("{}: {}", a.label, count.to_lowercase()),
            None => count,
        };
        let room = at.rect.width() - 2.0 * PAD;
        let galley = scroll::fitted(painter, title, FontId::proportional(12.0), t.text, room);
        painter.galley(pos2(at.rect.left() + PAD, at.rect.top() + (TITLE_H - galley.size().y) * 0.5), galley, t.text);
        let view = scroll::view(painter, at.list, scroll::Axis::Down);
        for (n, row, help) in &at.things {
            let Some(thing) = lost.things.get(*n) else { continue };
            view.line_segment([row.left_top(), row.right_top()], line);
            let texts = [
                (self.missing_name(thing), 11.0, t.text, 11.0),
                (self.missing_why(thing), 10.0, t.dim, 25.0),
                (self.missing_where(thing, lost), 10.0, t.dim, 38.0),
            ];
            for (text, size, ink, y) in texts {
                let galley = scroll::fitted(painter, text, FontId::proportional(size), ink, help.left() - row.left() - 8.0);
                view.galley(pos2(row.left(), row.top() + y - galley.size().y * 0.5), galley, ink);
            }
            let word = if matches!(thing.what, Lacking::Plugin(_)) { "Show" } else { "Find…" };
            kit::button::text(&view, t, *help, word, kit::State::Rest, false);
        }
        let bar = Rect::from_min_max(pos2(at.rect.right() - 4.0, at.list.top()), pos2(at.rect.right() - 2.0, at.list.bottom()));
        scroll::draw_bar(painter, t, bar, at.list.height(), at.list_h, self.render.missing_scroll);
        let foot = [pos2(at.rect.left() + PAD, at.list.bottom()), pos2(at.rect.right() - PAD, at.list.bottom())];
        if let Some((go, no)) = at.ask {
            painter.line_segment(foot, line);
            let it = if lost.things.len() == 1 { "it" } else { "them" };
            kit::button::text(painter, t, go, &format!("Render without {it}"), kit::State::Rest, true);
            kit::button::text(painter, t, no, "Don’t render", kit::State::Rest, false);
        }
        if let Some(r) = at.refused {
            painter.line_segment(foot, line);
            let why = "Not rendered while something is missing";
            painter.text(r.left_center(), Align2::LEFT_CENTER, why, FontId::proportional(10.0), t.armed);
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}
