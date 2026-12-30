//! A show's files in the Render panel (design page `#show`, issue #426): what the pedals
//! get, by bar, beside the names of the files; what would spoil the set, over them, each
//! with what helps; and the files read back once a render of more than one is over.
//! `moody_engine::render::{Job::cues, Job::notes, Job::check}` find these; this shows them.

use super::{JobView, LINE_H, RenderLayout, RenderPanel, Source};
use crate::app::App;
use crate::gestures::Kind;
use crate::gestures::panels as places;
use crate::kit;
use crate::panel::BUTTON_H;
use crate::scroll::{self, Spans};
use crate::theme::tint;
use eframe::egui::{self, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use moody_engine::render::{Checked, Cue, FileKind, Job, NoteKind, Outcome};
use moody_model::devicemap::program_text;
use moody_model::midi::program_value;
use moody_model::{AutoTarget, ControlKind, Track, TrackId};
use serde_json::json;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

const PAD: f32 = 8.0;
/// A note: two lines of text and what helps, and the room under it.
const NOTE_H: f32 = 34.0;
const NOTE_GAP: f32 = 4.0;
const HELP_W: f32 = 52.0;
pub(super) const TAB_H: f32 = BUTTON_H + 8.0;
/// The columns of a change: its bar, its time in the file, its track.
const BAR_W: f32 = 58.0;
const TIME_W: f32 = 48.0;
const TRACK_W: f32 = 78.0;
/// What the reading back found, under a job's head.
pub(super) const VERDICT_H: f32 = 32.0;

/// What is over the output's list: the files, or what the pedals get.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RenderTab {
    #[default]
    Files,
    Cues,
}

/// What helps with a note.
#[derive(Clone, Debug, PartialEq)]
enum Help {
    Unmute(TrackId),
    /// Ticks these for every range that is ticked.
    Tick(Vec<TrackId>),
    /// Takes this one's ticks away.
    Untick(TrackId),
    Show(TrackId),
}

impl Help {
    fn word(&self) -> &'static str {
        match self {
            Help::Unmute(_) => "Unmute",
            Help::Tick(_) => "Tick",
            Help::Untick(_) => "Untick",
            Help::Show(_) => "Show",
        }
    }
}

/// What of a show the ticked files say, before they are written.
#[derive(Clone, Debug, Default)]
pub(super) struct Show {
    notes: Vec<(String, Option<Help>)>,
    /// Whether a `.mid` is written: then there are tabs.
    midi: bool,
    /// A line per `.mid` where there are more, else only what they send.
    lines: Vec<CueLine>,
}

#[derive(Clone, Debug)]
enum CueLine {
    File(String),
    /// A change, and where a click on it goes in the song.
    Cue(Cue, f64),
}

impl Show {
    pub fn of(job: &Job) -> Show {
        let project = &job.project;
        let plays_out = |id: TrackId| project.track(id).is_some_and(|t| t.props.midi_out.is_some());
        let one = job.files.iter().any(|f| matches!(f.kind, FileKind::Devices { .. }));
        let device = |s: Source| matches!(s, Source::Track(id) if plays_out(id));
        let click = |s: Source| matches!(s, Source::Track(id) if project.track(id).is_some_and(Track::is_click));
        // Files meant to be played together. A stem or two for a mix leaves the rest out on purpose.
        let set = job.settings.count_in > 0
            || one
            || job.files.iter().any(|f| if f.is_midi() { device(f.source) } else { click(f.source) && job.files.len() > 1 });

        let ticked: Vec<TrackId> =
            job.files.iter().filter_map(|f| if let Source::Track(id) = f.source { Some(id) } else { None }).collect();
        let mut out = Show::default();
        let mut left: Vec<TrackId> = Vec::new();
        for note in job.notes() {
            let help = match (note.kind, note.track) {
                (NoteKind::Silent, Some(id)) if project.track(id).is_some_and(|t| t.props.mute) => Some(Help::Unmute(id)),
                (NoteKind::Silent, Some(id)) => Some(Help::Show(id)),
                (NoteKind::NoCount, _) => {
                    let clicks = project.tracks_flat().into_iter().filter(|(t, _)| t.is_click());
                    // One that is ticked and silent is told as that.
                    if clicks.clone().any(|(t, _)| ticked.contains(&t.id)) {
                        continue;
                    }
                    let clicks: Vec<TrackId> = clicks.map(|(t, _)| t.id).collect();
                    (!clicks.is_empty()).then_some(Help::Tick(clicks))
                }
                (NoteKind::LeftOut, Some(id)) => {
                    // A folder nothing is ticked of is told, and ticked, as one.
                    let top = project.tracks.iter().find(|t| holds(t, id));
                    let whole = top.filter(|t| !ticked.iter().any(|x| holds(t, *x)));
                    let id = whole.map_or(id, |t| t.id);
                    if set && !left.contains(&id) {
                        left.push(id);
                    }
                    continue;
                }
                (NoteKind::ClickInside | NoteKind::Twice, _) if !set => continue,
                (NoteKind::Twice, Some(id)) => Some(Help::Untick(id)),
                // An instrument's `.mid` is read by people and DAWs, not by a pedal.
                (NoteKind::NoFirstProgram, Some(id)) if !plays_out(id) => continue,
                (_, Some(id)) => Some(Help::Show(id)),
                (_, None) => None,
            };
            let mut text = note.text;
            if let Some(first) = text.get(..1).map(str::to_uppercase) {
                text.replace_range(..1, &first);
            }
            out.notes.push((text, help));
        }
        // A click left out is told once: as the count-in that nobody counts.
        let told = |id: &TrackId| out.notes.iter().any(|(_, h)| matches!(h, Some(Help::Tick(clicks)) if clicks.contains(id)));
        left.retain(|id| !told(id));
        if !left.is_empty() {
            let name = |id: &TrackId| project.track(*id).map_or(String::new(), |t| format!("“{}”", t.props.name));
            let names = match &left[..] {
                [a] => name(a),
                [a, b] => format!("{} and {}", name(a), name(b)),
                [a, b, rest @ ..] => format!("{}, {} and {} more", name(a), name(b), rest.len()),
                [] => String::new(),
            };
            let are = if left.len() == 1 { "is" } else { "are" };
            out.notes.push((format!("{names} {are} in none of the files"), Some(Help::Tick(left))));
        }

        out.midi = job.files.iter().any(|f| f.is_midi());
        // All that the devices get is in their one file, where there is one.
        let sends = job.files.iter().enumerate().filter(|(_, f)| match f.kind {
            FileKind::Audio => false,
            FileKind::Midi { .. } => !one,
            FileKind::Devices { .. } => true,
        });
        let sends: Vec<_> = sends.map(|(n, f)| (f, job.cues(n))).filter(|(_, cues)| !cues.is_empty()).collect();
        let heads = sends.len() > 1;
        for (file, cues) in sends {
            if heads {
                out.lines.push(CueLine::File(file.name.clone()));
            }
            out.lines.extend(cues.into_iter().map(|c| {
                let to = c.song.unwrap_or(file.from);
                CueLine::Cue(c, to)
            }));
        }
        out
    }

    fn cues(&self) -> usize {
        self.lines.iter().filter(|l| matches!(l, CueLine::Cue(..))).count()
    }
}

/// Whether `id` is `track` or under it.
fn holds(track: &Track, id: TrackId) -> bool {
    track.id == id || track.children.iter().any(|t| holds(t, id))
}

/// The files of a job, read back once they are written.
pub(super) enum Check {
    /// Of one file there is nothing to say.
    No,
    /// What it takes, while the job runs.
    Ready(Box<Job>),
    Reading(Receiver<Read>),
    Done(Read),
}

pub(super) struct Read {
    pub checked: Checked,
    text: String,
}

impl Check {
    pub fn of(job: &Job) -> Check {
        if job.files.len() > 1 { Check::Ready(Box::new(job.clone())) } else { Check::No }
    }

    /// Whether it has a line under its job.
    pub fn shown(&self) -> bool {
        matches!(self, Check::Reading(_) | Check::Done(_))
    }
}

impl JobView {
    /// Once the job is over, reads its files on a thread: a set of whole songs is no matter
    /// of a frame. True while it reads.
    pub(super) fn follow_check(&mut self) -> bool {
        if !self.task.is_done() {
            return false;
        }
        match std::mem::replace(&mut self.check, Check::No) {
            Check::Ready(job) => {
                let results = self.task.results().to_vec();
                let ended = |o: fn(&Outcome) -> bool| results.iter().flatten().filter(|r| o(&r.outcome)).count();
                let cancelled = ended(|o| *o == Outcome::Cancelled) > 0;
                if cancelled || ended(|o| *o == Outcome::Wrote) < 2 {
                    return false;
                }
                let (tell, told) = channel();
                let read = move || {
                    let checked = job.check(&results);
                    let _ = tell.send(Read { text: verdict(&job, &checked), checked });
                };
                if std::thread::Builder::new().name("moody-check".into()).spawn(read).is_ok() {
                    self.check = Check::Reading(told);
                }
            }
            Check::Reading(told) => match told.try_recv() {
                Ok(read) => self.check = Check::Done(read),
                Err(TryRecvError::Empty) => self.check = Check::Reading(told),
                Err(TryRecvError::Disconnected) => {}
            },
            check => self.check = check,
        }
        matches!(self.check, Check::Reading(_))
    }

    /// Why the file at `n` of its list is not right.
    pub(super) fn fault(&self, n: usize) -> Option<String> {
        let Check::Done(read) = &self.check else { return None };
        let n = n.checked_sub(self.early.len())?;
        let whys: Vec<&str> = read.checked.faults.iter().filter(|f| f.file == n).map(|f| f.why.as_str()).collect();
        (!whys.is_empty()).then(|| whys.join(", "))
    }

    /// How many of its files are not right.
    pub(super) fn faulty(&self) -> usize {
        let Check::Done(read) = &self.check else { return 0 };
        wrong(&read.checked)
    }
}

fn wrong(checked: &Checked) -> usize {
    let mut files: Vec<usize> = checked.faults.iter().map(|f| f.file).collect();
    files.dedup();
    files.len()
}

fn verdict(job: &Job, checked: &Checked) -> String {
    match wrong(checked) {
        0 => {
            let one = job.files.iter().all(|f| f.range == job.files[0].range);
            let mut out = format!("Checked: {}", if one { "all equally long" } else { "each as long as its range" });
            if checked.clicks > 0 {
                out += ", the click in place at every section";
            }
            if checked.marks > 0 {
                out += ", the sections and the first pedal change in time";
            }
            out
        }
        n => {
            let rest = if checked.files > n { ". The others are right" } else { "" };
            if n > 1 {
                return format!("Checked: {n} files are not right{rest}");
            }
            // The one is named here: its line may be out of sight.
            let file = &job.files[checked.faults[0].file];
            let of = match (&file.kind, file.source) {
                (FileKind::Devices { .. }, _) => "the pedals".to_string(),
                (_, Source::Master) => "the master".into(),
                (_, Source::Track(id)) => format!("“{}”", job.project.track(id).map_or("", |t| &t.props.name)),
            };
            let whys: Vec<&str> = checked.faults.iter().map(|f| f.why.as_str()).collect();
            format!("Checked: the file of {of} {}{rest}", whys.join(", "))
        }
    }
}

/// Where a show's notes and the tabs are, for drawing, the pointer and tests.
#[derive(Clone, Debug)]
pub struct ShowLayout {
    /// The notes in sight, by their place in the list, each with its button.
    pub notes: Vec<(usize, Rect, Option<Rect>)>,
    /// Where they scroll, and how tall they are together.
    pub list: Rect,
    pub list_h: f32,
    /// *Files* and *Pedal changes*, while a `.mid` is to be written.
    pub tabs: Option<[(RenderTab, Rect); 2]>,
    /// The changes in sight, by their place, where they scroll and how tall they are together.
    pub cues: Vec<(usize, Rect)>,
    pub cues_area: Rect,
    pub cues_h: f32,
}

impl RenderPanel {
    /// What is over the output's list now: the changes only while there is a `.mid`.
    pub(super) fn shown_tab(&self) -> RenderTab {
        if self.show.midi { self.tab } else { RenderTab::Files }
    }

    /// How wide `text` is drawn; a guess before the first frame has the fonts.
    pub(super) fn width_of(&self, text: &str, size: f32) -> f32 {
        match &self.ctx {
            Some(ctx) => {
                ctx.fonts_mut(|f| f.layout_no_wrap(text.to_string(), FontId::proportional(size), Color32::WHITE).size().x)
            }
            None => text.chars().count() as f32 * size * 0.55,
        }
    }
}

impl App {
    /// What of the routing would spoil the ticked files, as the panel says it.
    pub fn render_notes(&self) -> Vec<String> {
        self.render.show.notes.iter().map(|(text, _)| text.clone()).collect()
    }

    /// What reading each job's files back found, oldest job first: none while it reads, or
    /// where there was nothing to read.
    pub fn render_checks(&self) -> Vec<Option<Checked>> {
        let done = |j: &JobView| if let Check::Done(read) = &j.check { Some(read.checked.clone()) } else { None };
        self.render.jobs.iter().map(done).collect()
    }

    /// Whether the files of a render are being read back.
    pub fn checking_renders(&self) -> bool {
        self.render
            .jobs
            .iter()
            .any(|j| matches!(j.check, Check::Reading(_)) || (j.task.is_done() && matches!(j.check, Check::Ready(_))))
    }

    /// Each frame: the files of the renders that are over are read back. True while any are.
    pub(super) fn follow_checks(&mut self) -> bool {
        let mut reading = false;
        for job in &mut self.render.jobs {
            let was = job.check.shown() && !matches!(job.check, Check::Done(_));
            reading |= job.follow_check();
            if was && job.faulty() > 0 {
                let (n, s) = (job.faulty(), if job.faulty() == 1 { " is" } else { "s are" });
                self.message = format!("{}: rendered, and {n} file{s} not right", job.label);
            }
        }
        reading
    }

    /// The notes and the tabs, from the top of `room` down, and how far down they reach.
    pub(super) fn show_layout(&self, room: Rect) -> (ShowLayout, f32) {
        let show = &self.render.show;
        let mut top = room.top();
        let spans = Spans::stacked(std::iter::repeat_n(NOTE_H + NOTE_GAP, show.notes.len()), 0.0, 0.0);
        // Under half, so that the names stay in sight, and always one whole.
        let list_h = spans.total.min((room.height() * 0.4).max(NOTE_H + NOTE_GAP));
        let list = Rect::from_min_size(room.min, vec2(room.width(), list_h));
        let notes = spans.place(list_h, self.render.notes_scroll).into_iter().enumerate().filter_map(|(n, at)| {
            let row = Rect::from_min_size(pos2(list.left(), list.top() + at?), vec2(list.width(), NOTE_H));
            let at = pos2(row.right() - 6.0 - HELP_W * 0.5, row.center().y);
            let help = show.notes[n].1.as_ref().map(|_| Rect::from_center_size(at, vec2(HELP_W, BUTTON_H)));
            Some((n, row, help))
        });
        let notes = notes.collect();
        if !show.notes.is_empty() {
            top = list.bottom() + 2.0;
        }
        let tabs = show.midi.then(|| {
            let mut left = room.left();
            self.tab_words().map(|(tab, word)| {
                let r = Rect::from_min_size(pos2(left, top), vec2(self.render.width_of(&word, 10.0) + 16.0, BUTTON_H));
                left = r.right() + 4.0;
                (tab, r)
            })
        });
        if show.midi {
            top += TAB_H;
        }
        let mut out =
            ShowLayout { notes, list, list_h: spans.total, tabs, cues: Vec::new(), cues_area: Rect::NOTHING, cues_h: 0.0 };
        if self.render.shown_tab() == RenderTab::Cues {
            let area = Rect::from_min_max(pos2(room.left(), top), room.max);
            let what_w = area.width() - BAR_W - TIME_W - TRACK_W;
            let tall = |line: &CueLine| match line {
                CueLine::Cue(cue, _) => {
                    let (what, section) = self.cue_text(cue);
                    let w = self.render.width_of(&what, 11.0) + self.render.width_of(&section, 10.0) + 6.0;
                    if w > what_w { LINE_H * 2.0 } else { LINE_H + 4.0 }
                }
                CueLine::File(_) => LINE_H + 6.0,
            };
            let sizes: Vec<f32> = show.lines.iter().map(tall).collect();
            let spans = Spans::stacked(sizes.iter().copied(), 0.0, 0.0);
            for (n, at) in spans.place(area.height(), self.render.cues_scroll).into_iter().enumerate() {
                if let Some(at) = at {
                    let row = Rect::from_min_size(pos2(area.left(), area.top() + at), vec2(area.width(), sizes[n]));
                    out.cues.push((n, row));
                }
            }
            (out.cues_area, out.cues_h) = (area, spans.total);
        }
        (out, top)
    }

    fn tab_words(&self) -> [(RenderTab, String); 2] {
        let files = self.render_preview().iter().filter(|p| p.is_ok()).count();
        [
            (RenderTab::Files, format!("Files · {files}")),
            (RenderTab::Cues, format!("Pedal changes · {}", self.render.show.cues())),
        ]
    }

    /// What a change is, "Program 12 · Big riff" or "CC 4 Wah · 0 to 127 in 2.0 s", with the
    /// track's own names and its device map's, and the section it is in.
    fn cue_text(&self, cue: &Cue) -> (String, String) {
        let target = AutoTarget::of_control(cue.kind);
        let map = self.device_map_of(cue.track);
        let number = target.midi_name().unwrap_or_default();
        let value = |v: u16| match cue.kind {
            ControlKind::Program { bank } => {
                let v = program_value(bank, v as u8);
                map.and_then(|m| m.label(&target, v)).unwrap_or_else(|| program_text(v))
            }
            ControlKind::PitchBend => format!("{:+}", v as i32 - 8192),
            _ => map.and_then(|m| m.label(&target, v as f64)).unwrap_or_else(|| v.to_string()),
        };
        let section = cue.section.clone().unwrap_or_default();
        if matches!(cue.kind, ControlKind::Program { .. }) {
            return (format!("{number} {}", value(cue.value)), section);
        }
        let own = self.session.project().track(cue.track).and_then(|t| t.props.control_names.get(&target.key()).cloned());
        let what = match own.or_else(|| map.and_then(|m| m.controller(&target)).map(|c| c.name.clone())) {
            Some(name) if name != number => format!("{number} {name}"),
            _ => number,
        };
        let value = match cue.events {
            1 => value(cue.value),
            _ => format!("{} to {} in {:.1} s", value(cue.value), value(cue.last), cue.until - cue.at),
        };
        (format!("{what} · {value}"), section)
    }

    /// A press on a note's button, a tab or a change; false when it landed beside them.
    pub(super) fn press_show(&mut self, p: Pos2, layout: &RenderLayout) -> bool {
        let at = &layout.show;
        if at.list.contains(p)
            && let Some((n, ..)) = at.notes.iter().find(|(_, _, help)| help.is_some_and(|r| r.contains(p)))
        {
            self.did(places::RENDER_NOTE, Kind::Click);
            self.help_note(*n);
        } else if let Some((tab, _)) = at.tabs.iter().flatten().find(|(_, r)| r.contains(p)) {
            self.did(places::RENDER_TAB, Kind::Click);
            self.render.tab = *tab;
        } else if at.cues_area.contains(p)
            && let Some((n, _)) = at.cues.iter().find(|(_, r)| r.contains(p))
            && let Some(CueLine::Cue(_, to)) = self.render.show.lines.get(*n)
        {
            let to = *to;
            self.did(places::RENDER_CUE, Kind::Click);
            self.act("cursor.set", json!({ "seconds": to }));
        } else {
            return false;
        }
        true
    }

    fn help_note(&mut self, n: usize) {
        let Some((_, Some(help))) = self.render.show.notes.get(n).cloned() else { return };
        match help {
            Help::Unmute(id) => self.act("track.set_mute", json!({ "on": false, "tracks": id.to_string() })),
            Help::Tick(tracks) => {
                let mut ranges: Vec<super::Range> = Vec::new();
                for (_, range) in &self.render.ticks {
                    if !ranges.contains(range) {
                        ranges.push(*range);
                    }
                }
                let cells = tracks.iter().flat_map(|id| ranges.iter().map(|r| (Source::Track(*id), *r)));
                self.render.ticks.extend(cells);
            }
            Help::Untick(id) => self.render.ticks.retain(|(source, _)| *source != Source::Track(id)),
            Help::Show(id) => self.show_track(id),
        }
    }

    /// Selects a track and brings its row in sight.
    pub(super) fn show_track(&mut self, id: TrackId) {
        self.session.view_mut().selection.tracks = [id].into();
        if let Some(row) = self.track_rows().into_iter().find(|row| row.track == id) {
            self.reveal_row(row.top, row.total());
        }
    }

    pub(super) fn draw_show(&self, painter: &Painter, at: &ShowLayout) {
        let t = &self.theme;
        let show = &self.render.show;
        let armed = |amount: f32, over: Color32| tint([t.armed.r(), t.armed.g(), t.armed.b()], amount, over);
        if !show.notes.is_empty() {
            let view = scroll::view(painter, at.list, scroll::Axis::Down);
            for (n, row, help) in &at.notes {
                let Some((text, what)) = show.notes.get(*n) else { continue };
                view.rect_filled(*row, 6.0, armed(0.07, t.strip));
                view.rect_stroke(*row, 6.0, Stroke::new(1.0, armed(0.45, t.line)), StrokeKind::Inside);
                let right = help.map_or(row.right() - PAD, |h| h.left() - PAD);
                let galley = wrapped(&view, &[(text, 11.0, t.text)], right - row.left() - PAD);
                view.galley(pos2(row.left() + PAD, row.center().y - galley.size().y * 0.5), galley, t.text);
                if let (Some(r), Some(what)) = (help, what) {
                    kit::button::text(&view, t, *r, what.word(), kit::State::Rest, false);
                }
            }
            let bar =
                Rect::from_min_max(pos2(at.list.right() + 3.0, at.list.top()), pos2(at.list.right() + 5.0, at.list.bottom()));
            scroll::draw_bar(painter, t, bar, at.list.height(), at.list_h, self.render.notes_scroll);
        }
        for ((tab, r), (_, word)) in at.tabs.iter().flatten().zip(self.tab_words()) {
            kit::button::text(painter, t, *r, &word, kit::State::Rest, *tab == self.render.shown_tab());
        }
        if !at.cues_area.is_positive() {
            return;
        }
        let area = at.cues_area;
        let small = FontId::proportional(10.0);
        if show.lines.is_empty() {
            painter.text(
                area.min + vec2(0.0, 3.0),
                egui::Align2::LEFT_TOP,
                "The MIDI files send no programs or controllers",
                small,
                t.faint,
            );
            return;
        }
        let view = scroll::view(painter, area, scroll::Axis::Down);
        let mono = FontId::monospace(10.0);
        for (n, row) in &at.cues {
            match show.lines.get(*n) {
                Some(CueLine::File(name)) => {
                    let galley = scroll::fitted(&view, name.clone(), small.clone(), t.dim, row.width());
                    view.galley(pos2(row.left(), row.bottom() - 4.0 - galley.size().y), galley, t.dim);
                }
                Some(CueLine::Cue(cue, _)) => {
                    view.line_segment([row.left_bottom(), row.right_bottom()], Stroke::new(1.0, t.line));
                    // The first line of each, in the middle of a line as high as one.
                    let y = row.top() + LINE_H * 0.5 + 2.0;
                    let put = |x: f32, galley: Arc<egui::Galley>| {
                        view.galley(pos2(row.left() + x, y - galley.rows[0].height() * 0.5), galley, t.text);
                    };
                    let bar = cue.bar.map_or("count-in".into(), |(bar, beat)| {
                        let unit = self.session.project().props.tempo.signature_at_bar(bar).beat_unit as f64;
                        format!("{}.{}", bar + 1, (beat * unit / 4.0) as u32 + 1)
                    });
                    put(0.0, view.layout_no_wrap(bar, mono.clone(), t.dim));
                    let tenths = (cue.at * 10.0).round() as u64;
                    let time = format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10);
                    put(BAR_W, view.layout_no_wrap(time, mono.clone(), t.dim));
                    let name = self.session.project().track(cue.track).map(|t| t.props.name.clone()).unwrap_or_default();
                    put(BAR_W + TIME_W, scroll::fitted(&view, name, FontId::proportional(11.0), t.text, TRACK_W - 8.0));
                    let (what, section) = self.cue_text(cue);
                    let x = BAR_W + TIME_W + TRACK_W;
                    let parts = [(what.as_str(), 11.0, t.text), ("  ", 10.0, t.dim), (section.as_str(), 10.0, t.dim)];
                    put(x, wrapped(&view, &parts, row.width() - x));
                }
                None => {}
            }
        }
        let bar = Rect::from_min_max(pos2(area.right() + 3.0, area.top()), pos2(area.right() + 5.0, area.bottom()));
        scroll::draw_bar(painter, t, bar, area.height(), at.cues_h, self.render.cues_scroll);
    }

    /// What the reading back of a job found, in `line`.
    pub(super) fn draw_verdict(&self, painter: &Painter, line: Rect, job: &JobView) {
        let t = &self.theme;
        let (text, ink) = match &job.check {
            Check::Done(read) if read.checked.faults.is_empty() => (read.text.as_str(), t.text),
            Check::Done(read) => (read.text.as_str(), t.armed),
            Check::Reading(_) => ("Reading the files back…", t.dim),
            _ => return,
        };
        let c = pos2(line.left() + 5.0, line.top() + 9.0);
        if let Check::Done(read) = &job.check {
            if read.checked.faults.is_empty() {
                let tick = vec![c + vec2(-3.5, 0.0), c + vec2(-1.0, 2.5), c + vec2(3.5, -2.5)];
                painter.add(egui::Shape::line(tick, Stroke::new(1.6, t.accent)));
            } else {
                for s in [-1.0, 1.0] {
                    painter.line_segment([c + vec2(-3.0, -3.0 * s), c + vec2(3.0, 3.0 * s)], Stroke::new(1.6, t.armed));
                }
            }
        }
        let galley = wrapped(painter, &[(text, 11.0, ink)], line.width() - 14.0);
        painter.galley(pos2(line.left() + 14.0, line.top() + 2.0), galley, ink);
    }
}

/// Text of some pieces in two lines at most.
fn wrapped(painter: &Painter, parts: &[(&str, f32, Color32)], width: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    for (text, size, ink) in parts {
        job.append(text, 0.0, egui::TextFormat::simple(FontId::proportional(*size), *ink));
    }
    job.wrap = egui::text::TextWrapping { max_width: width, max_rows: 2, ..Default::default() };
    painter.layout_job(job)
}
