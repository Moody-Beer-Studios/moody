//! Talking to Moody aloud (the design page's `agent`, step 3): while voice commands listen
//! (`voice.rs`), what follows "Moody" and is no command is written out by the computer
//! (`speech.rs`) and said to the agent (`agent.rs`) as if it was typed.
//!
//! - It is shown at the foot of the lanes as it is heard, then what Moody answers, large
//!   enough to read from a chair, with the words to say next. A result that waits to be heard
//!   is shown there too, while it listens and the conversation's window is closed.
//! - The listener calls on little proof ("Moody" half heard in a song); what is written out
//!   has to begin with the name, or it was not meant for Moody and goes nowhere.
//! - A sentence ends when nothing more is written for a moment: not when it is quiet, as a
//!   guitar may be playing.

use crate::agent::{self, Line};
use crate::app::App;
use crate::gestures::Kind;
use crate::gestures::overlays as places;
use crate::jobs;
use crate::kit;
use crate::pointer::Part;
use crate::speech::{self, Able, Dictation};
use eframe::egui::{self, Rect, pos2};
use moody_analysis::voice::{Command, Heard};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

/// With nothing new written for this long, in seconds of sound, the sentence is over; and
/// with nothing but the name.
const OVER: f64 = 1.3;
const NOTHING: f64 = 4.0;
const LONGEST: f64 = 30.0;
/// How long the last of it may take to be written.
const LAST: Duration = Duration::from_secs(2);
/// How often it is asked whether speech can be written out: the user may allow it meanwhile.
const LOOK: Duration = Duration::from_secs(1);
/// How long an answer stays, and how much longer for each character past the first `SHORT`.
const STAYS_MS: u64 = 3500;
const READ_MS: u64 = 60;
const SHORT: usize = 40;
const STAYS_MOST_MS: u64 = 15_000;
/// The most names of the song that are told to who writes it out.
const NAMES: usize = 80;
/// What else "Moody" is written as; one letter off is let through as it is.
const ALSO: &[&str] = &["muddy", "moodie", "moodi", "mudi"];
const YES: &[&str] = &["yes", "yes please", "do it", "go ahead", "sure", "ok", "okay"];
const NO: &[&str] = &["no", "no thanks", "dont", "do not", "leave it", "leave them"];

/// What the listener heard.
pub(crate) enum Said {
    Command(Heard),
    /// "Moody", which something may follow: the sound from there on, mono, and its rate.
    Called {
        sound: Vec<f32>,
        rate: f64,
    },
    /// What came after it.
    Sound(Vec<f32>),
}

/// A sentence being written out.
struct Sentence {
    text: String,
    rate: f64,
    /// Seconds of sound since something new was written, and in all.
    quiet: f64,
    given: f64,
    ended: Option<Instant>,
}

/// What was said last, and where its answer comes.
struct Told {
    you: String,
    /// Its line in the conversation; none for a word about a result, which has `said`.
    at: Option<usize>,
    said: String,
    until: Option<Instant>,
    /// The conversation's window was opened for its question.
    opened: bool,
}

/// What a press on a word does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Word {
    Job(&'static str),
    Wish(usize, bool),
}

#[derive(Default)]
pub(crate) struct Spoken {
    dictation: Option<Box<dyn Dictation>>,
    looked: Option<Instant>,
    /// To ask the user whether speech may be written out.
    ask: bool,
    sentence: Option<Sentence>,
    told: Option<Told>,
    /// The result whose line was sent away.
    away: Option<usize>,
    /// Where it was drawn, for the tests: all of it, its words and its cross.
    pub drawn: Option<(Rect, Vec<Rect>, Rect)>,
}

impl Spoken {
    /// Whether a sentence is open of which no more than the name was written.
    pub fn only_called(&self) -> bool {
        self.sentence.as_ref().is_some_and(|s| after_name(&s.text).is_none_or(|rest| rest.is_empty()))
    }
}

/// How many letters have to change to make `b` of `a`.
fn apart(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let changed = corner + usize::from(x != *y);
            corner = row[j + 1];
            row[j + 1] = changed.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// What was said after the name, or nothing when it does not begin with it: "Moody" as it
/// may have been written ("Muddy", "Moodie"), after "hey" or not.
fn after_name(text: &str) -> Option<String> {
    let bare = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let mut words = text.split_whitespace().peekable();
    if words.peek().is_some_and(|w| ["hey", "hi", "ok", "okay", "so"].contains(&bare(w).as_str())) {
        words.next();
    }
    let name = bare(words.next()?);
    (apart(&name, "moody") <= 1 || ALSO.contains(&name.as_str()))
        .then(|| words.collect::<Vec<_>>().join(" ").trim_end_matches(['.', ',']).to_string())
}

/// With a capital, as a sentence.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// An answer's first sentence, and the rest.
fn first_sentence(text: &str) -> (String, String) {
    let text = text.trim();
    let end = text.char_indices().find(|(at, c)| {
        let next = text[at + c.len_utf8()..].chars().next();
        *c == '\n' || (['.', '?', '!'].contains(c) && next.is_some_and(char::is_whitespace))
    });
    match end {
        Some((at, c)) => (text[..at + c.len_utf8()].trim().into(), text[at + c.len_utf8()..].trim().into()),
        None => (text.into(), String::new()),
    }
}

impl App {
    /// Writes out speech with `dictation` from now on: a stand-in, in the tests.
    pub fn use_dictation(&mut self, dictation: Box<dyn Dictation>) {
        self.voice.spoken.dictation = Some(dictation);
        self.voice.spoken.looked = None;
    }

    /// Where the sentence at the foot of the lanes was drawn, its words and its cross.
    pub fn spoken_layout(&self) -> Option<&(Rect, Vec<Rect>, Rect)> {
        self.voice.spoken.drawn.as_ref()
    }

    /// Voice commands were turned on or off: with a model to talk to, the system may ask
    /// whether speech may be written out. Now, and not once the hands are on the guitar.
    pub(crate) fn may_write_out(&mut self) {
        self.voice.spoken.ask = self.voice.on && self.assistant.connections.used().is_some();
        self.voice.spoken.looked = None;
        self.voice.spoken.away = None;
        if !self.voice.on {
            self.voice.spoken.told = None;
            self.drop_sentence();
        }
    }

    /// Lets go of the sentence being written out.
    pub(crate) fn drop_sentence(&mut self) {
        self.voice.writes.open.store(false, Relaxed);
        if self.voice.spoken.sentence.take().is_some()
            && let Some(dictation) = &mut self.voice.spoken.dictation
        {
            dictation.cancel();
        }
    }

    /// The names in the song, which are likely to be said and hard to guess.
    fn names_to_say(&self) -> Vec<String> {
        let project = self.session.project();
        let tracks = project.tracks_flat().into_iter().map(|(t, _)| t.props.name.clone());
        let sections = project.props.sections.iter().map(|s| s.name.clone());
        let mut names = vec!["Moody".to_string()];
        for name in tracks.chain(sections).filter(|n| !n.trim().is_empty()) {
            if names.len() < NAMES && !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The sound of a sentence, from its "Moody" on.
    pub(crate) fn spoken_sound(&mut self, said: Said) {
        let names = if matches!(said, Said::Called { .. }) { self.names_to_say() } else { Vec::new() };
        let Spoken { dictation: Some(dictation), sentence, .. } = &mut self.voice.spoken else { return };
        let sound = match said {
            Said::Command(_) => return,
            Said::Called { sound, rate } => {
                dictation.begin(rate, &names);
                *sentence = Some(Sentence { text: String::new(), rate, quiet: 0.0, given: 0.0, ended: None });
                sound
            }
            Said::Sound(sound) => sound,
        };
        let Some(sentence) = sentence.as_mut().filter(|s| s.ended.is_none()) else { return };
        dictation.push(&sound);
        let secs = sound.len() as f64 / sentence.rate;
        sentence.quiet += secs;
        sentence.given += secs;
    }

    /// Each frame: what was written since, whether the sentence is over, and how long its
    /// answer still stays.
    pub(crate) fn follow_spoken(&mut self, ctx: &egui::Context) {
        self.look_for_dictation(ctx);
        if self.voice.hearing.is_none() {
            self.drop_sentence();
        }
        self.write_out();
        if self.voice.spoken.sentence.is_some() {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        let Some(told) = &self.voice.spoken.told else { return };
        if self.agent.question.is_some() && !told.opened {
            // Its first question has to be read and pressed.
            if !self.out.agent_open() {
                self.run_command(agent::WINDOW, serde_json::Value::Null);
            }
            if let Some(told) = &mut self.voice.spoken.told {
                told.opened = true;
            }
            return;
        }
        match told.until {
            Some(until) if until <= Instant::now() => self.voice.spoken.told = None,
            Some(until) => ctx.request_repaint_after(until - Instant::now()),
            None => {
                let Some(at) = told.at else { return };
                let answer = self.answer_to(at);
                let open = self.agent.queued(at) || self.agent.at_work().is_some();
                if open || answer.is_some_and(|(_, l)| !l.wishes.is_empty()) {
                    return;
                }
                let long = answer.map_or(0, |(_, l)| l.text.chars().count() + l.did.iter().map(String::len).sum::<usize>());
                let stays = (STAYS_MS + READ_MS * long.saturating_sub(SHORT) as u64).min(STAYS_MOST_MS);
                if let Some(told) = &mut self.voice.spoken.told {
                    told.until = Some(Instant::now() + Duration::from_millis(stays));
                }
                ctx.request_repaint_after(Duration::from_millis(stays));
            }
        }
    }

    /// Whether speech can be written out now. The simulated devices do without the system's.
    fn look_for_dictation(&mut self, ctx: &egui::Context) {
        if !self.voice.on || self.voice.spoken.looked.is_some_and(|at| at.elapsed() < LOOK) {
            return;
        }
        let spoken = &mut self.voice.spoken;
        spoken.looked = Some(Instant::now());
        if spoken.dictation.is_none() && !self.engine.simulating() {
            spoken.dictation = speech::of_the_system(ctx);
        }
        let able = spoken.dictation.as_ref().map(|d| d.able());
        self.voice.writes.able.store(able == Some(Able::Yes), Relaxed);
        if std::mem::take(&mut spoken.ask) {
            match (able, &mut spoken.dictation) {
                (Some(Able::NotAsked), Some(dictation)) => dictation.ask(),
                (Some(Able::No(why)), _) => self.message = format!("{}; “Moody, …” needs more: {why}", self.message),
                _ => {}
            }
        }
    }

    fn write_out(&mut self) {
        let Spoken { dictation: Some(dictation), sentence: Some(sentence), .. } = &mut self.voice.spoken else { return };
        let (mut done, mut error) = (false, None);
        if let Some(written) = dictation.written() {
            if !written.text.is_empty() && written.text != sentence.text {
                (sentence.text, sentence.quiet) = (written.text, 0.0);
            }
            (done, error) = (written.done, written.error);
        }
        let rest = after_name(&sentence.text);
        let more = !sentence.text.is_empty() && rest.as_ref().is_none_or(|r| !r.is_empty());
        done |= sentence.ended.is_some_and(|at| at.elapsed() > LAST);
        if !done {
            if sentence.ended.is_some() || (sentence.quiet < if more { OVER } else { NOTHING } && sentence.given < LONGEST) {
                return;
            }
            if more {
                sentence.ended = Some(Instant::now());
                dictation.end();
                // The listener listens on for the next.
                return self.voice.writes.open.store(false, Relaxed);
            }
        }
        self.drop_sentence();
        match rest.filter(|r| !r.is_empty()) {
            Some(rest) => self.say_aloud(&rest),
            None => {
                if let Some(why) = error.filter(|_| !more) {
                    self.message = format!("“Moody, …” was not written out: {why}");
                }
            }
        }
    }

    /// What was said after "Moody": an answer to what it asks first, or a sentence.
    fn say_aloud(&mut self, rest: &str) {
        let bare: String = rest.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
        let asks = self.voice.spoken.told.as_ref().and_then(|t| self.answer_to(t.at?)).filter(|(_, l)| !l.wishes.is_empty());
        if let Some((n, _)) = asks
            && let Some(yes) = [(YES, true), (NO, false)].iter().find(|(w, _)| w.contains(&bare.trim())).map(|(_, yes)| *yes)
        {
            return self.answer_wish(n, 0, yes);
        }
        let you = format!("Moody, {rest}");
        self.message.clear();
        let result = jobs::said(rest).filter(|_| self.job_meant(0).is_some()).is_some();
        let at = self.agent.lines.len();
        self.ask_agent(&capital(rest));
        let (at, said, until) = match result {
            true => (None, self.message.clone(), Some(Instant::now() + Duration::from_millis(STAYS_MS))),
            false => (Some(at), String::new(), None),
        };
        self.voice.spoken.told = Some(Told { you, at, said, until, opened: false });
    }

    /// The answer to line `at` of the conversation, once there is one: which line, and it.
    fn answer_to(&self, at: usize) -> Option<(usize, &Line)> {
        let mut after = self.agent.lines.iter().enumerate().skip(at + 1);
        after.rfind(|(_, l)| !l.mine && l.job.is_none())
    }

    /// `command` was said about a result: its line says what came of it (`message`), and not
    /// the strip. Whether it does.
    pub(crate) fn spoken_answered(&mut self, command: Command) -> bool {
        let about = matches!(command, Command::Listen | Command::NextOne | Command::KeepIt | Command::DropIt);
        if !about || self.out.agent_open() {
            return false;
        }
        self.voice.spoken.away = None;
        let until = Some(Instant::now() + Duration::from_millis(STAYS_MS));
        let (you, said) = (capital(&command.said()), self.message.clone());
        self.voice.spoken.told = Some(Told { you, at: None, said, until, opened: false });
        true
    }

    /// Escape, or its cross: away with what is shown. Whether there was something.
    pub(crate) fn drop_spoken(&mut self) -> bool {
        let there = self.voice.spoken.drawn.is_some();
        self.voice.spoken.drawn = None;
        if there {
            self.drop_sentence();
            self.voice.spoken.told = None;
            self.voice.spoken.away = self.job_meant(0);
        }
        there
    }

    /// The result that is shown: the one *listen* means.
    fn spoken_result(&self) -> Option<usize> {
        let shown = self.voice.hearing.is_some() && !self.recording() && !self.out.agent_open();
        self.job_meant(0).filter(|id| shown && self.voice.spoken.away != Some(*id))
    }

    /// What is shown, and what a press on each of its words does.
    fn spoken_now(&self) -> Option<(kit::spoken::Spoken, Vec<Word>)> {
        let mut shown = kit::spoken::Spoken::default();
        let mut words = Vec::new();
        if let Some(sentence) = &self.voice.spoken.sentence {
            let rest = after_name(&sentence.text)?;
            shown.you = if rest.is_empty() { "Moody, …".into() } else { format!("Moody, {rest}") };
            return Some((shown, words));
        }
        let told = self.voice.spoken.told.as_ref();
        if let Some(told) = told {
            shown.you = told.you.clone();
        }
        if let Some((told, at)) = told.and_then(|t| t.at.map(|at| (t, at))) {
            let queued = self.agent.queued(at);
            if queued && self.recording() {
                shown.more = "Answered after this take".into();
            } else if queued && self.agent.question.is_some() {
                shown.more = "Moody asks something first, in its window".into();
            } else if let Some((looking, _)) = self.agent.at_work().filter(|_| told.until.is_none()) {
                shown.more = format!("Moody {looking}");
            } else if queued {
                shown.more = "Moody has heard it".into();
            } else if let Some((n, answer)) = self.answer_to(at) {
                let (first, rest) = first_sentence(&answer.text);
                (shown.say, shown.more) = match (answer.wishes.first(), answer.did.is_empty()) {
                    (Some(wish), _) => (format!("{}?", wish.says.trim_end_matches(['.', '?'])), answer.text.clone()),
                    (None, false) => (format!("{}.", answer.did.join(", ").trim_end_matches('.')), answer.text.clone()),
                    (None, true) => (first, rest),
                };
                if !answer.wishes.is_empty() {
                    shown.words = vec!["Moody, yes".into(), "Moody, no".into()];
                    words = vec![Word::Wish(n, true), Word::Wish(n, false)];
                }
            } else {
                shown.say = self.message.clone();
            }
            return Some((shown, words));
        }
        let said = told.map(|t| t.said.clone()).unwrap_or_default();
        let Some(id) = self.spoken_result() else {
            shown.say = said;
            return told.is_some().then_some((shown, words));
        };
        let line = self.agent.lines.iter().rfind(|l| l.job == Some(id))?;
        let job = self.agent.jobs.iter().find(|j| j.id == id)?;
        (shown.say, shown.more) = first_sentence(&line.text);
        let versions = job.versions();
        let several = versions.len() > 1;
        if several && let Some(says) = job.versions().nth(job.chosen) {
            shown.more = format!("{} of {}: {says}", job.chosen + 1, versions.len());
        }
        if !said.is_empty() {
            shown.more = said;
        }
        let can = [("listen", jobs::LISTEN), ("next one", jobs::NEXT), ("keep it", jobs::KEEP), ("drop it", jobs::DROP)];
        for (word, command) in can.into_iter().filter(|(_, c)| several || *c != jobs::NEXT) {
            shown.words.push(capital(word));
            words.push(Word::Job(command));
        }
        Some((shown, words))
    }

    /// Draws it over the foot of the lanes. Whether it takes the place of the strip with the
    /// words that count, which stays under it during a take and while it says what was heard.
    pub(crate) fn spoken_ui(&mut self, ui: &egui::Ui) -> bool {
        self.voice.spoken.drawn = None;
        if !self.voice.on || self.above(Part::Timeline).is_some() {
            return false;
        }
        let Some((shown, words)) = self.spoken_now() else { return false };
        let over_strip = self.recording() || self.voice.shown.is_some();
        let strip = if self.voice.shown.is_some() { kit::voice::HEARD_HEIGHT } else { kit::voice::HEIGHT };
        let lanes = self.layout().lanes;
        let margin = kit::voice::MARGIN;
        let up = if over_strip { strip + 8.0 } else { 0.0 };
        let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("spoken")));
        let at = pos2(lanes.left() + margin, lanes.bottom() - margin - up);
        let laid = kit::spoken::lay(&painter, &self.theme, &shown, at, lanes.width() - 2.0 * margin);
        let pointer = self.pointer_in(Part::Spoken, laid.rect);
        kit::spoken::paint(&painter, &self.theme, &shown, &laid, pointer.over);
        self.voice.spoken.drawn = Some((laid.rect, laid.words.clone(), laid.cross));
        if let Some(p) = pointer.press() {
            let word = laid.words.iter().position(|r| r.contains(p)).and_then(|n| words.get(n).copied());
            if laid.cross.contains(p) {
                self.did(places::SPOKEN_CLOSE, Kind::Click);
                self.drop_spoken();
            } else if let Some(word) = word {
                self.did(places::SPOKEN_WORD, Kind::Click);
                match word {
                    Word::Job(command) => self.run_command(command, serde_json::Value::Null),
                    Word::Wish(n, yes) => self.answer_wish(n, 0, yes),
                }
            } else {
                self.did(places::SPOKEN, Kind::Click);
                if !self.out.agent_open() {
                    self.run_command(agent::WINDOW, serde_json::Value::Null);
                }
            }
        }
        !over_strip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_is_moodys_only_when_it_begins_with_the_name() {
        let rest = |text| after_name(text);
        assert_eq!(rest("Moody, tighten the drums.").as_deref(), Some("tighten the drums"));
        assert_eq!(rest("hey muddy loop the chorus").as_deref(), Some("loop the chorus"));
        assert_eq!(rest("Moodie").as_deref(), Some(""));
        for text in
            ["", "movie night was fun", "the moody blues", "my baby left me", "more bass", "body and soul", "money for nothing"]
        {
            assert_eq!(rest(text), None, "{text}");
        }
    }

    #[test]
    fn an_answer_is_its_first_sentence_and_the_rest() {
        assert_eq!(first_sentence("Mostly. In bar 5.5 it is late."), ("Mostly.".into(), "In bar 5.5 it is late.".into()));
        assert_eq!(first_sentence("On it"), ("On it".into(), String::new()));
    }
}
