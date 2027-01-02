//! What went wrong while recording: said once the take has landed (where it clipped, where the
//! input or the playback dropped out, and what the take was placed with), counted in the status
//! line while it records and after, and listed behind that count (`#takemarks`), where each place
//! can be touched up (`#touchup`).

use super::*;
use crate::kit::trouble as kit;
use eframe::egui::{Color32, Rect, pos2};
use moody_core::{Pass, flaws};
use moody_model::{Flaw, FlawKind, Flaws, Project, TOUCH_MOST, Trouble, troubles};

/// The most places of the list in sight at once, and the least; the rest scrolls.
const MOST_SHOWN: usize = 10;
const LEAST_SHOWN: usize = 3;
/// The most armed tracks it names.
const MOST_ARMED: usize = 8;
/// Two takes of one recording that have the same hole have it this close.
const SAME: f64 = 1e-3;

/// A place in the last recording, or in the one that runs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Place {
    pub track: TrackId,
    /// None while it still records.
    source: Option<SourceId>,
    trouble: Trouble,
    rate: u32,
    /// The same place in the other takes of the recording, where it is listed once.
    also: Vec<flaws::Spot>,
    /// Where it was recorded, seconds on the timeline.
    pub at: f64,
    /// How long the first of it is, for a clip that is one peak.
    secs: f64,
}

impl Place {
    /// Where it is in the files, to touch it up; none while it still records.
    fn spots(&self) -> impl Iterator<Item = flaws::Spot> {
        let own = self.source.map(|id| (id, self.trouble.from, self.trouble.to));
        own.into_iter().chain(self.also.iter().copied())
    }

    fn can_touch_up(&self) -> bool {
        // A place made of several flaws is clipped peaks, which can be.
        let Trouble { from, to, kind, .. } = self.trouble;
        Flaw { at: from, len: to - from, channel: 0, kind, touched: 0 }.can_touch_up(self.rate)
    }

    fn end(&self) -> kit::End<'static> {
        match self.trouble.kind {
            _ if self.source.is_none() => kit::End::Empty,
            _ if self.trouble.touched => kit::End::Button(kit::BACK),
            _ if self.can_touch_up() => kit::End::Button(kit::TOUCH),
            FlawKind::Input if self.secs > TOUCH_MOST => kit::End::Words("too long"),
            _ => kit::End::Words("nothing to do"),
        }
    }
}

/// The last recording, as the status line counts it and the list says it.
#[derive(Clone, Default)]
pub(super) struct LastTake {
    /// Each take that landed: its track and file, the file's rate, and the passes heard of it.
    takes: Vec<(TrackId, SourceId, u32, Vec<Pass>)>,
    pub places: Vec<Place>,
    /// The highest level of each track's take, linear.
    pub peaks: Vec<(TrackId, f32)>,
}

/// The list behind the count.
#[derive(Default)]
pub(crate) struct TroubleUi {
    pub(super) last: LastTake,
    /// The status line's piece, while the list stands over it.
    card: Option<Rect>,
    over: Option<egui::Pos2>,
    at: Option<kit::CardLayout>,
    /// The place shown on its take, and how many of the list are above those in sight.
    hot: Option<usize>,
    scrolled: usize,
    wheel: f32,
}

/// How often something happened, and where first: `did` with "at bar 12" or "3 times, first at
/// bar 12". Nothing where it never did.
fn said(did: &str, bars: &[u32]) -> Option<String> {
    let first = bars.iter().min()?;
    Some(match bars.len() {
        1 => format!("{did} at bar {first}"),
        n => format!("{did} {n} times, first at bar {first}"),
    })
}

/// The places of a take of `track` with `flaws` in its file, where they are heard: the pre-roll
/// and the post-roll are not, and one that goes on into another pass of a loop is heard in both.
fn places(track: TrackId, source: Option<SourceId>, flaws: &[Flaw], rate: u32, passes: &[Pass]) -> Vec<Place> {
    let secs = |frames: u64| frames as f64 / rate.max(1) as f64;
    let heard = |trouble: Trouble| {
        let place = move |p: &Pass| {
            // A dropout whose length is not known is where it is.
            let to = trouble.to.max(trouble.from + 1);
            let (from, to) = ((p.file_start + secs(trouble.from)).max(p.from), (p.file_start + secs(to)).min(p.until));
            (from < to).then(|| Place {
                track,
                source,
                trouble,
                rate,
                also: Vec::new(),
                at: from,
                secs: secs(trouble.to - trouble.from),
            })
        };
        passes.iter().filter_map(place)
    };
    troubles(flaws, rate).into_iter().flat_map(heard).collect()
}

/// Adds the places of another take of the same recording: one input feeds them all and one
/// output was heard, so what those did is said once.
fn add_places(all: &mut Vec<Place>, more: Vec<Place>) {
    for place in more {
        let like = |p: &Place| (p.trouble.kind, p.trouble.touched) == (place.trouble.kind, place.trouble.touched);
        let same = |p: &&mut Place| like(p) && (p.at - place.at).abs() < SAME;
        match all.iter_mut().find(same).filter(|_| !place.trouble.kind.clipped()) {
            Some(first) => first.also.extend(place.spots()),
            None => all.push(place),
        }
    }
}

/// How long something was, in words.
fn duration(secs: f64) -> String {
    match secs {
        s if s < 0.0995 => {
            format!("{} ms", if s < 0.000995 { format!("{:.2}", (s * 1e5).round() / 1e2) } else { format!("{:.0}", s * 1e3) })
        }
        s => format!("{s:.1} s"),
    }
}

/// What happened, and what is known of it: "Clipped" and "6 samples, 0.13 ms", or what was done
/// about it.
fn told(trouble: &Trouble, secs: f64) -> (&'static str, String) {
    let frames = trouble.to - trouble.from;
    match trouble.kind {
        FlawKind::Top | FlawKind::Bottom => (
            "Clipped",
            match (trouble.count, frames) {
                (1, _) if trouble.touched => "peak drawn round again".into(),
                (n, _) if trouble.touched => format!("{n} peaks redrawn"),
                (1, 1) => format!("one sample, {}", duration(secs)),
                (1, n) => format!("{n} samples, {}", duration(secs)),
                (n, _) => format!("{n} peaks in {}", duration(secs)),
            },
        ),
        FlawKind::Input if trouble.touched => ("The input dropped out", format!("filled in, {}", duration(secs))),
        FlawKind::Chosen => ("A spot you selected", format!("drawn again, {}", duration(secs))),
        FlawKind::Input if frames == 0 => ("The input dropped out", "silence".into()),
        FlawKind::Input => ("The input dropped out", format!("silence, {}", duration(secs))),
        FlawKind::Playback => ("Playback dropped out", "the take is whole".into()),
    }
}

/// The dropouts of the playback in the frames of a take's file: `gaps` are where the transport
/// was and how often the loop had gone round. `start` and `wraps` are the take's own.
fn gaps_in(gaps: &[(f64, usize)], start: f64, wraps: &[(u64, f64)], rate: u32) -> Vec<Flaw> {
    let place = |(pos, rounds): &(f64, usize)| {
        let (frame, from) = match rounds.checked_sub(1) {
            None => (0, start),
            // The input has not heard that round yet.
            Some(n) => *wraps.get(n)?,
        };
        let at = frame as f64 + (pos - from) * rate as f64;
        (at >= 0.0).then(|| Flaw { at: at.round() as u64, len: 0, channel: 0, kind: FlawKind::Playback, touched: 0 })
    };
    gaps.iter().filter_map(place).collect()
}

/// `flaws` with what the playback did among them, in the order of the file.
fn with_gaps(mut flaws: Vec<Flaw>, gaps: Vec<Flaw>) -> Vec<Flaw> {
    if !gaps.is_empty() {
        flaws.extend(gaps);
        flaws.sort_by_key(|f| f.at);
    }
    flaws
}

/// The round trip a take was moved back by, and how it is known.
pub(super) fn round_trip(secs: f64, measured: bool) -> String {
    match measured {
        true => format!("round trip {:.1} ms, measured", secs * 1e3),
        // Nothing was heard of the transport's place, or the devices say nothing.
        false if secs <= 0.0 => "round trip not known: the take may lie late".into(),
        false => format!("round trip {:.1} ms, as the devices report", secs * 1e3),
    }
}

impl Recording {
    /// Keeps where the playback dropped out: `count` is how often it has since the device was
    /// opened, `pos` where the transport is now.
    pub(super) fn hear_dropouts(&mut self, count: u32, pos: f64) {
        // A device opened again counts from 0.
        let new = count.saturating_sub(self.dropouts);
        self.dropouts = count;
        if self.tail.is_none() {
            self.gaps.extend(std::iter::repeat_n((pos, self.rounds), new as usize));
        }
    }

    /// What went wrong in a take so far: what the recorder found, and the playback's dropouts.
    pub(super) fn flaws(&self, found: Vec<Flaw>, start: f64, wraps: &[(u64, f64)], rate: u32) -> Vec<Flaw> {
        with_gaps(found, gaps_in(&self.gaps, start, wraps, rate))
    }
}

impl LastTake {
    pub(super) fn add(&mut self, track: TrackId, source: Option<SourceId>, flaws: &[Flaw], rate: u32, passes: &[Pass]) {
        add_places(&mut self.places, places(track, source, flaws, rate, passes));
        self.takes.extend(source.map(|id| (track, id, rate, passes.to_vec())));
    }

    /// The places as the project has them by now: touched up, cleared, or undone.
    fn follow(&mut self, now: &Flaws) {
        if self.takes.is_empty() {
            return;
        }
        self.places.clear();
        for (track, source, rate, passes) in &self.takes {
            if let Some(flaws) = now.get(source) {
                add_places(&mut self.places, places(*track, Some(*source), flaws, *rate, passes));
            }
        }
    }
}

impl App {
    fn bars(&self, places: &[&Place]) -> Vec<u32> {
        let tempo = &self.session.project().props.tempo;
        places.iter().map(|p| tempo.bar_at_secs(p.at.max(0.0)).floor() as u32 + 1).collect()
    }

    /// What is said of a recording once it has landed; each clipped track by its name where
    /// more than one recorded.
    pub(super) fn trouble_says(&self, last: &LastTake, tracks: &[TrackId]) -> Vec<String> {
        let of = |which: &dyn Fn(&&Place) -> bool| self.bars(&last.places.iter().filter(which).collect::<Vec<_>>());
        let clipped = |track: &TrackId| {
            let bars = of(&|p| p.track == *track && p.trouble.kind.clipped());
            let did = if tracks.len() > 1 { format!("{} clipped", self.track_name_of(*track)) } else { "clipped".into() };
            said(&did, &bars)
        };
        let mut says: Vec<String> = tracks.iter().filter_map(clipped).collect();
        says.extend(said("the input dropped out", &of(&|p| p.trouble.kind == FlawKind::Input)));
        says.extend(said("playback dropped out", &of(&|p| p.trouble.kind == FlawKind::Playback)));
        says
    }

    /// Has what is touched up sound, drawn and listed as `played` has it, once it changed.
    pub(super) fn follow_touch_ups(&mut self, played: Option<&Project>) {
        for (id, frames) in self.media.mend(played.unwrap_or(self.session.project())) {
            if let (Some(audio), Some(peaks)) = (self.media.get(id), self.peaks.get_mut(&id)) {
                peaks.redraw(audio.rate, &audio.channels, &frames);
            }
        }
        self.trouble.last.follow(&self.session.project().flaws);
    }

    /// What the status line has to say: how many places that are not touched up, and the kind of the first. `None` when
    /// there is no recording to speak of and none to come.
    pub(super) fn trouble_piece(&self) -> Option<Option<(usize, FlawKind)>> {
        let left = || self.trouble.last.places.iter().filter(|p| !p.trouble.touched);
        match left().next() {
            Some(first) => Some(Some((left().count(), first.trouble.kind))),
            None => (!self.armed().is_empty() || !self.trouble.last.peaks.is_empty()).then_some(None),
        }
    }

    /// A press on the status line's piece: its list, or away with it.
    pub(super) fn toggle_trouble_card(&mut self, piece: Rect) {
        match self.trouble.card {
            Some(_) => _ = self.close_trouble_card(),
            None => self.trouble.card = Some(piece),
        }
    }

    pub(crate) fn close_trouble_card(&mut self) -> bool {
        (self.trouble.hot, self.trouble.scrolled, self.trouble.at) = (None, 0, None);
        self.trouble.card.take().is_some()
    }

    /// Where the parts of the list are, while it is open.
    pub fn trouble_card(&self) -> Option<&kit::CardLayout> {
        self.trouble.at.as_ref()
    }

    /// The stretch of a source that the list shows on its take.
    pub(crate) fn hot_trouble(&self) -> Option<(SourceId, u64, u64)> {
        let place = self.trouble.last.places.get(self.trouble.hot?)?;
        Some((place.source?, place.trouble.from, place.trouble.to))
    }

    pub(super) fn trouble_card_pointer(&mut self) {
        let Some(at) = self.trouble.at.clone() else { return };
        if self.above(Part::Trouble).is_some() {
            self.close_trouble_card();
            return;
        }
        let pointer = self.pointer_in(Part::Trouble, at.rect);
        self.trouble.over = pointer.over;
        let wheel = crate::scroll::wheel(&self.turned(&pointer)).y;
        if wheel != 0.0 {
            self.did(places::TROUBLE_CARD, Kind::Wheel);
            self.trouble.wheel -= wheel;
            let lines = (self.trouble.wheel / kit::ROW_H).trunc();
            self.trouble.wheel -= lines * kit::ROW_H;
            self.trouble.scrolled = (self.trouble.scrolled as f32 + lines).max(0.0) as usize;
        }
        let Some(p) = pointer.press() else {
            // A press on the piece folds it there.
            if pointer.pressed && !self.trouble.card.is_some_and(|piece| pointer.hover.is_some_and(|p| piece.contains(p))) {
                self.close_trouble_card();
            }
            return;
        };
        if at.measure.contains(p) {
            self.did(places::TROUBLE_BUTTON, Kind::Click);
            self.run_command("audio.measure_latency", Value::Null);
        } else if at.clear.is_some_and(|r| r.contains(p)) {
            self.did(places::TROUBLE_BUTTON, Kind::Click);
            self.clear_trouble();
        } else if at.all.is_some_and(|r| r.contains(p)) {
            self.did(places::TROUBLE_BUTTON, Kind::Click);
            self.touch_up_all();
        } else if let Some(n) = at.buttons.iter().position(|r| r.is_some_and(|r| r.contains(p))) {
            self.did(places::TROUBLE_BUTTON, Kind::Click);
            self.touch_up_place(self.trouble.scrolled + n);
        } else if let Some(n) = at.places.iter().position(|r| r.contains(p)) {
            self.did(places::TROUBLE_PLACE, Kind::Click);
            self.show_trouble(self.trouble.scrolled + n);
        } else {
            self.press_on(places::TROUBLE_CARD);
        }
    }

    /// Takes the marks of the last recording off its takes.
    fn clear_trouble(&mut self) {
        let sources = self.trouble.last.places.iter().filter_map(|p| p.source).collect();
        if let Err(e) = self.session.clear_marks(&sources) {
            return self.message = e.to_string();
        }
        self.trouble.hot = None;
        let back = self.key_label("edit.undo").map(|key| format!("; {key} brings them back")).unwrap_or_default();
        self.message = format!("The marks are gone{back}");
    }

    /// Touches up the `n`th place of the list, or has it as it was recorded.
    fn touch_up_place(&mut self, n: usize) {
        let Some(place) = self.trouble.last.places.get(n).cloned() else { return };
        let on = !place.trouble.touched;
        if let Err(e) = self.session.touch_up(&place.spots().collect::<Vec<_>>(), on) {
            return self.message = e.to_string();
        }
        self.follow_touch_ups(None);
        // Peaks that were one place may be two by now, or the other way round.
        let of_it =
            |p: &Place| p.source == place.source && p.trouble.to >= place.trouble.from && p.trouble.from <= place.trouble.to;
        self.trouble.hot = self.trouble.last.places.iter().position(of_it);
        let bar = self.bars(&[&place])[0];
        let what = match (place.trouble.kind.clipped(), place.trouble.count) {
            (true, 1) => "The clipped peak",
            (true, _) => "What clipped",
            (false, _) => "The dropout",
        };
        self.message = match on {
            true => format!("{what} in bar {bar} is touched up; {} brings back what was recorded", self.back_by()),
            false => format!("As it was recorded, in bar {bar}"),
        };
    }

    fn back_by(&self) -> String {
        self.key_label("edit.undo").map_or(kit::BACK.into(), |key| format!("{key} or {}", kit::BACK))
    }

    /// Whether *Touch up all* has anything to do, or else *All as recorded*; none when neither has.
    fn all_of_them(&self) -> Option<bool> {
        let places = || self.trouble.last.places.iter().filter(|p| p.source.is_some());
        let left = places().any(|p| !p.trouble.touched && p.can_touch_up());
        (left || places().any(|p| p.trouble.touched)).then_some(left)
    }

    fn touch_up_all(&mut self) {
        let Some(on) = self.all_of_them() else { return };
        let wanted = |p: &&Place| p.trouble.touched != on && (!on || p.can_touch_up());
        let places: Vec<&Place> = self.trouble.last.places.iter().filter(wanted).collect();
        let (count, spots) = (places.len(), places.iter().flat_map(|p| p.spots()).collect::<Vec<_>>());
        if let Err(e) = self.session.touch_up(&spots, on) {
            return self.message = e.to_string();
        }
        self.trouble.hot = None;
        self.message = if on { self.touched_up(count) } else { "The take as it was recorded".into() };
    }

    fn touched_up(&self, count: usize) -> String {
        let places = if count == 1 { "1 place".into() } else { format!("{count} places") };
        format!("{places} touched up; {} brings back what was recorded", self.back_by())
    }

    /// The actions on the selected takes, and on a short range, each with what came of it.
    pub(super) fn touch_up_command(&mut self, id: &str) {
        if id == "range.touch_up" {
            let spots = self.session.range_spots();
            if spots.is_empty() {
                return self.message = match self.session.view().range {
                    Some((a, b)) if b - a > TOUCH_MOST => {
                        format!("Too long to touch up: {} at most, and this range is {}", duration(TOUCH_MOST), duration(b - a))
                    }
                    Some(_) => "No recording lies in the range".into(),
                    None => {
                        format!("Touch up the range works on a range of {} at most: ⇧⌥-drag over the spot", duration(TOUCH_MOST))
                    }
                };
            }
            let before = self.session.revision();
            self.act(id, Value::Null);
            if self.session.revision() != before {
                let secs = self.session.view().range.map_or(0.0, |(a, b)| b - a);
                self.message = format!("The range is touched up: {} drawn again from what is around it", duration(secs));
            }
            return;
        }
        let places = |app: &App, on: bool| {
            let project = app.session.project();
            let of = |id: &moody_model::ItemId| {
                let item = project.item(*id)?.item;
                let rate = project.source(item.source()?)?.rate;
                let marks: Vec<Flaw> = flaws::marks(project, item).iter().map(|m| m.flaw).collect();
                let wanted =
                    marks.into_iter().filter(|f| if on { f.touched == 0 && f.can_touch_up(rate) } else { f.touched > 0 });
                Some(troubles(&wanted.collect::<Vec<_>>(), rate).len())
            };
            app.session.view().selection.items.iter().filter_map(of).sum::<usize>()
        };
        let on = id == "item.touch_up";
        let (count, before) = (places(self, on), self.session.revision());
        self.act(id, Value::Null);
        if self.session.revision() != before {
            self.message = if on { self.touched_up(count) } else { "As it was recorded".into() };
        }
    }

    /// Brings the `n`th place into view and outlines it on its take.
    fn show_trouble(&mut self, n: usize) {
        let Some(place) = self.trouble.last.places.get(n) else { return };
        let (project, at, track) = (self.session.project(), place.at, place.track);
        // Where the take plays it now: it may have been moved since.
        let flaws = |item: &moody_model::Item| {
            let same = |m: &flaws::Mark| m.flaw.end() >= place.trouble.from && m.flaw.at <= place.trouble.to;
            flaws::marks(project, item).into_iter().find(same).map(|m| m.start)
        };
        let items = project.all_tracks().into_iter().flat_map(|t| t.items()).filter(|i| i.source() == place.source);
        // Of a loop's passes, the one that was being played.
        let now = items.filter_map(flaws).min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()));
        let at = now.unwrap_or(at);
        let row = self.track_rows().iter().find(|r| r.track == track).map(|r| (r.top, r.h));
        self.trouble.hot = Some(n);
        self.reveal_span(at, at, row);
    }

    /// How loud each armed track has been, where its sound comes from, and whether that is there.
    fn armed_lines(&self) -> Vec<(String, String, String, Color32, bool, bool)> {
        let project = self.session.project();
        let flat = project.tracks_flat();
        let places = &self.trouble.last.places;
        let line = |t: &&Track| {
            let [r, g, b] = self.track_colour(&flat, t);
            let input = crate::timeline::header::input_short(t.props.input.unwrap_or(DEFAULT_INPUT));
            let device = self.engine.input().map(|(name, ..)| format!(" · {name}")).unwrap_or_default();
            let away = self.away(t);
            let clipped = places.iter().any(|p| p.track == t.id && p.trouble.kind.clipped() && !p.trouble.touched);
            let peak = self.trouble.last.peaks.iter().find(|(id, _)| *id == t.id).filter(|_| self.recording.is_none());
            let db = match peak {
                Some((_, peak)) => 20.0 * peak.max(1e-6).log10(),
                None => self.meter(t.id).map_or(f32::NEG_INFINITY, |m| m.hold[0].max(m.hold[1])),
            };
            let level = match &away {
                Some(away) => away.in_short().to_string(),
                None if clipped => "clipped".into(),
                None if db <= -60.0 => "silent".into(),
                None => format!("{db:.1} dB").replace('-', "−"),
            };
            let colour = Color32::from_rgb(r, g, b);
            (t.props.name.clone(), format!("input {input}{device}"), level, colour, away.is_some() || clipped, away.is_some())
        };
        self.armed().iter().take(MOST_ARMED).map(line).collect()
    }

    /// What a take is moved back by, how it is known, and what the button beside it does.
    fn delay_says(&self) -> (String, String, &'static str) {
        let ms = |secs: f64| format!("{:.1} ms", secs * 1e3);
        let word = if self.measuring.is_some() { "Measuring…" } else { "Measure" };
        match self.round_trips() {
            (Some(measured), reported) => {
                let reported = reported.map(|r| format!(" · the devices report {:.1}", r * 1e3)).unwrap_or_default();
                (ms(measured), format!("measured{reported}"), if self.measuring.is_some() { word } else { "Measure again" })
            }
            (None, Some(reported)) if reported > 0.0 => (ms(reported), "as the devices report, not measured".into(), word),
            _ => ("Not known".into(), "a take may lie late".into(), word),
        }
    }

    pub(super) fn trouble_card_ui(&mut self, ctx: &egui::Context) {
        let Some(piece) = self.trouble.card else { return };
        let armed = self.armed_lines();
        let armed: Vec<kit::Armed> = armed
            .iter()
            .map(|(name, input, level, colour, bad, away)| kit::Armed {
                name,
                input,
                level,
                colour: *colour,
                bad: *bad,
                away: *away,
            })
            .collect();
        let foot = self.status.top() - 6.0;
        let room = ((foot - self.window.top() - 6.0 - kit::card_height(armed.len(), 0)) / kit::ROW_H).max(0.0) as usize + 1;
        let shown = room.clamp(LEAST_SHOWN, MOST_SHOWN);
        let found = &self.trouble.last.places;
        let scrolled = self.trouble.scrolled.min(found.len().saturating_sub(shown));
        let places: Vec<(Place, String, String)> = found
            .iter()
            .skip(scrolled)
            .take(shown)
            .map(|p| {
                let (_, note) = told(&p.trouble, p.secs);
                let name = if p.trouble.kind.clipped() { format!("{}, ", self.track_name_of(p.track)) } else { String::new() };
                (p.clone(), format!("{name}{note}"), self.ruler_position(p.at))
            })
            .collect();
        let lines: Vec<kit::Place> = places
            .iter()
            .enumerate()
            .map(|(n, (p, note, at))| {
                let (says, _) = told(&p.trouble, p.secs);
                kit::Place { kind: p.trouble.kind, says, note, at, hot: self.trouble.hot == Some(scrolled + n), end: p.end() }
            })
            .collect();
        let last = match (self.recording.is_some(), found.len() > shown) {
            (true, _) => "This recording".to_string(),
            (false, false) => "The last recording".into(),
            (false, true) => format!("The last recording · {}–{} of {}", scrolled + 1, scrolled + lines.len(), found.len()),
        };
        let none = match (self.recording.is_some(), self.trouble.last.peaks.is_empty()) {
            (true, _) => "Nothing went wrong so far",
            (false, true) => "Nothing was recorded yet",
            (false, false) => "Nothing is marked: the take is clean",
        };
        let (value, how, word) = self.delay_says();
        let can_clear = self.recording.is_none() && found.iter().any(|p| !p.trouble.touched);
        let all = self.all_of_them().map(|on| if on { "Touch up all" } else { "All as recorded" });
        let card = kit::Card { armed: &armed, delay: (&value, &how, word), last: &last, places: &lines, all, can_clear, none };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("trouble-card")));
        let right = (piece.right() + 80.0).clamp(self.window.left() + 6.0 + kit::CARD_W, self.window.right() - 6.0);
        let at = kit::lay_card(&painter, pos2(right, foot), &card);
        kit::card(&painter, &self.theme, &at, &card, self.trouble.over);
        (self.trouble.scrolled, self.trouble.at) = (scrolled, Some(at));
    }

    /// The tip of a mark: "Clipped at 5.1: 6 samples, 0.13 ms".
    pub(crate) fn trouble_tip(&self, trouble: &Trouble, rate: u32, at: f64) -> String {
        let (says, note) = told(trouble, (trouble.to - trouble.from) as f64 / rate.max(1) as f64);
        format!("{says} at {}: {note}", self.ruler_position(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trouble_says_how_often_and_where_first() {
        assert_eq!(said("clipped", &[]), None);
        assert_eq!(said("clipped", &[12]).unwrap(), "clipped at bar 12");
        assert_eq!(said("clipped", &[12, 12, 14]).unwrap(), "clipped 3 times, first at bar 12");
    }

    #[test]
    fn what_happened_in_the_pre_roll_is_not_said_and_a_loop_s_pass_places_its_own() {
        let pass = |file_start, from, until| Pass { file_start, from, until, complete: true };
        let one = [pass(8.0, 10.0, 12.0)];
        let heard = |stretches: &[(u64, u64)], passes: &[Pass]| {
            let flaw = |(at, to): &(u64, u64)| Flaw { at: *at, len: to - at, channel: 0, kind: FlawKind::Top, touched: 0 };
            let flaws: Vec<Flaw> = stretches.iter().map(flaw).collect();
            places(TrackId::new(), None, &flaws, 1000, passes).iter().map(|p| p.at).collect::<Vec<_>>()
        };
        assert_eq!(heard(&[(1000, 1001), (3000, 3001), (5000, 5001)], &one), [11.0]);
        assert_eq!(heard(&[(1000, 2500)], &one), [10.0], "it goes on into the take");
        // Round a loop of 10 to 12: the second pass begins at frame 4000.
        let two = [pass(8.0, 10.0, 12.0), pass(6.0, 10.0, 12.0)];
        assert_eq!(heard(&[(3000, 3001), (5000, 5001)], &two), [11.0, 11.0]);
    }

    #[test]
    fn a_round_trip_says_whether_it_was_measured() {
        assert_eq!(round_trip(0.0123, true), "round trip 12.3 ms, measured");
        assert_eq!(round_trip(0.0123, false), "round trip 12.3 ms, as the devices report");
        assert!(round_trip(0.0, false).contains("not known"));
    }

    #[test]
    fn a_gap_in_the_playback_is_placed_in_the_round_it_was_heard_in() {
        // The file begins at 8 s; the loop of 10 to 12 went round at frame 4000.
        let at = |gap| gaps_in(&[gap], 8.0, &[(4000, 10.0)], 1000).first().map(|f| f.at);
        assert_eq!(at((11.0, 0)), Some(3000));
        assert_eq!(at((11.0, 1)), Some(5000));
        assert_eq!(at((11.0, 2)), None, "a round the input has not heard yet");
    }

    #[test]
    fn what_all_takes_of_a_recording_share_is_listed_once_and_a_clip_for_each() {
        let pass = [Pass { file_start: 0.0, from: 0.0, until: 9.0, complete: true }];
        let flaws = [FlawKind::Top, FlawKind::Input].map(|kind| Flaw { at: 1000, len: 6, channel: 0, kind, touched: 0 });
        let mut last = LastTake::default();
        for _ in 0..2 {
            last.add(TrackId::new(), None, &flaws, 48_000, &pass);
        }
        assert_eq!(last.places.iter().filter(|p| p.trouble.kind.clipped()).count(), 2);
        assert_eq!(last.places.len(), 3);
    }

    #[test]
    fn a_place_says_what_is_known_of_it() {
        let say = |kind, frames, count, touched| {
            let (says, note) = told(&Trouble { from: 0, to: frames, kind, count, touched }, frames as f64 / 48_000.0);
            format!("{says}: {note}")
        };
        let of = |kind, frames, count| say(kind, frames, count, false);
        assert_eq!(say(FlawKind::Top, 6, 1, true), "Clipped: peak drawn round again");
        assert_eq!(say(FlawKind::Input, 528, 1, true), "The input dropped out: filled in, 11 ms");
        assert_eq!(say(FlawKind::Chosen, 62, 1, true), "A spot you selected: drawn again, 1 ms");
        assert_eq!(of(FlawKind::Top, 6, 1), "Clipped: 6 samples, 0.13 ms");
        assert_eq!(of(FlawKind::Bottom, 1, 1), "Clipped: one sample, 0.02 ms");
        assert_eq!(of(FlawKind::Top, 33_600, 4), "Clipped: 4 peaks in 0.7 s");
        assert_eq!(of(FlawKind::Input, 528, 1), "The input dropped out: silence, 11 ms");
        assert_eq!(of(FlawKind::Playback, 0, 1), "Playback dropped out: the take is whole");
    }
}
