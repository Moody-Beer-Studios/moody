//! Talking to Moody (the design page's `agent`, step 1): one conversation a project with
//! an agent that knows the song. What is asked for in so many words it does at once, as
//! one undo step a sentence, with *Undo* under its answer.
//!
//! - `agent.ask` says a sentence; sentences are answered one after another, over the
//!   connection *@Moody* uses (`assistant.rs`), with its question before a hosted one is
//!   first sent anything.
//! - The model finds an action with `actions` and does it with `run`: an action of the
//!   session, or one of the window's commands that `at_once` lists. What undo does not
//!   bring back (`ASKED`) waits for a yes.
//! - Nothing is sent and nothing runs while a take is recorded or something is dragged.
//! - The conversation is kept in `.moody/agent.json`, on this computer; the sentence's
//!   undo steps are not, as their numbers mean nothing in the next run.
//!
//! What takes judgement or many edits it hands to jobs (`jobs.rs`).
//!
//! The window it is held in is `agentwindow.rs`.

use crate::app::App;
use crate::field::TextField;
use crate::jobs::{self, JobIs};
use moody_assistant::ask::{self, Said};
use moody_assistant::tools::{self, Ability, Ran};
use moody_assistant::{Call, Chat, Connection, Failure, Pending, Reply};
use moody_core::{Args, Selection, StepIs};
use moody_model::{ItemId, Target, TrackId};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

pub(crate) const WINDOW: &str = "agent.window";
pub(crate) const ASK: &str = "agent.ask";
pub(crate) const STOP: &str = "agent.stop";

/// How many times it may call tools for one sentence before it must answer.
const ROUNDS: usize = 16;
/// How many of the conversation's lines go along with a sentence, and how many are kept.
const TOLD: usize = 40;
const KEPT: usize = 400;
/// How long an undo step's title gets.
const TITLE: usize = 48;

/// What the window can do that the agent may, besides the session's own actions: the
/// transport, the view, saving.
const AT_ONCE: &[&str] =
    &["transport.", "view.", "render.panel", "media.panel", "click.panel", "arrangement.panel", "snap.toggle", "job."];
const AT_ONCE_WHOLE: &[&str] = &["project.save", "track.freeze", "track.toggle_freeze", "item.flatten", "item.render_in_place"];
/// What undo does not bring back: files written over, moved or removed.
const ASKED: &[&str] = &[
    "render.start",
    "render.master",
    "render.selected_stems",
    "render.anyway",
    "media.collect",
    "track.remove_preset",
    "project.save_version",
];

/// Something it wants to do that waits for a yes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wish {
    action: &'static str,
    args: Value,
    items: Vec<ItemId>,
    tracks: Vec<TrackId>,
    pub says: String,
}

/// A line of the conversation: a sentence of the user's, or what Moody said and did.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Line {
    pub mine: bool,
    pub text: String,
    pub at: u64,
    /// What it did, each in a few words.
    pub did: Vec<String>,
    /// The undo steps that made, in this run of the app.
    pub steps: Vec<u64>,
    /// What waits for a yes under it.
    pub wishes: Vec<Wish>,
    /// The job whose result it is, while that is there to hear, keep or drop.
    pub job: Option<usize>,
    /// Said by the window rather than the model: what went wrong, or was stopped.
    pub note: bool,
}

/// A sentence on its way from one round to the next.
struct Work {
    connection: Connection,
    chat: Chat,
    pending: Pending<Result<(Reply, bool), Failure>>,
    looking: String,
    rounds: usize,
    /// What "this" was when it was said.
    on: Target,
    sentence: String,
    /// The answer so far: what it did, before it has words.
    line: Line,
    /// The newest undo step before the sentence's newest one, to join what follows to it.
    from: u64,
}

#[derive(Default)]
pub(crate) struct Agent {
    pub lines: Vec<Line>,
    work: Option<Work>,
    /// The sentences not yet sent: which lines, oldest first.
    queue: VecDeque<usize>,
    /// The hosted connection that has to be agreed to first.
    pub question: Option<String>,
    pub jobs: Vec<crate::jobs::Job>,
    pub hearing: Option<crate::jobs::Hearing>,
    pub field: TextField,
    /// The field has the keys.
    pub typing: bool,
    /// How many answers came while the window was closed.
    pub unseen: usize,
    /// Where the conversation was written or read last, and whether it has changed since.
    file: Option<PathBuf>,
    changed: bool,
    pub shown: crate::agentwindow::Shown,
}

impl Agent {
    /// Whether something is on its way or waits to be sent: the window comes round for it.
    pub fn waiting(&self) -> bool {
        self.at_work_jobs() > 0 || self.work.is_some() || (!self.queue.is_empty() && self.question.is_none())
    }

    /// What its line says it does, and what it has done so far of the sentence at work.
    pub fn at_work(&self) -> Option<(&str, &Line)> {
        self.work.as_ref().map(|w| (w.looking.as_str(), &w.line))
    }

    /// Whether line `at` still waits to be sent.
    pub fn queued(&self, at: usize) -> bool {
        self.queue.contains(&at)
    }

    /// How many jobs are at work or wait for their turn, and how many results to be heard.
    pub fn at_work_jobs(&self) -> usize {
        self.jobs.iter().filter(|j| matches!(j.is, JobIs::Waiting | JobIs::AtWork)).count()
    }

    pub fn to_hear(&self) -> usize {
        self.jobs.iter().filter(|j| j.is == JobIs::Ready).count()
    }

    /// The conversation is to be written again.
    pub fn changed(&mut self) {
        self.changed = true;
    }

    pub fn say(&mut self, line: Line) {
        self.lines.push(line);
        self.changed = true;
        self.shown.back = 0.0;
    }
}

fn note(text: impl Into<String>) -> Line {
    Line { text: text.into(), at: crate::comments::now_ms(), note: true, ..Line::default() }
}

/// `text` as the title of an undo step.
fn title(text: &str) -> String {
    match text.char_indices().nth(TITLE) {
        Some((at, _)) => format!("{}…", text[..at].trim_end()),
        None => text.to_string(),
    }
}

/// The names or ids of a call's `key`.
fn named(call: &Call, key: &str) -> Vec<String> {
    let listed = call.input[key].as_array().into_iter().flatten();
    listed.filter_map(|v| v.as_str()).map(String::from).collect()
}

impl App {
    /// `agent.ask`: says `text` to Moody. It is answered in its turn, in the conversation.
    pub(crate) fn ask_agent(&mut self, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let mine = Line { mine: true, text: text.into(), at: crate::comments::now_ms(), ..Line::default() };
        self.agent.say(mine);
        // About a result that waits these few words need no model.
        if let Some(command) = jobs::said(text).filter(|_| self.job_meant(0).is_some()) {
            return self.run_command(command, Value::Null);
        }
        if self.assistant.connections.used().is_none() {
            let said =
                "Moody has no connection yet. Settings › Assistant makes one: to a model on this computer, or a hosted one.";
            self.message = "Moody has no connection: Settings › Assistant makes one".into();
            return self.agent.say(note(said));
        }
        self.agent.queue.push_back(self.agent.lines.len() - 1);
        if self.recording() {
            self.message = "Moody answers after this take".into();
        }
    }

    /// The answer to the question before a hosted connection is first sent anything.
    pub(crate) fn agree_agent(&mut self, yes: bool) {
        let Some(id) = self.agent.question.take() else { return };
        if yes {
            self.agree_connection(&id);
        } else {
            self.agent.queue.clear();
            self.agent.say(note("Nothing was sent."));
        }
    }

    /// `agent.stop`: lets go of the answer on its way and of what waits to be sent. What
    /// was done stays, with its *Undo*.
    pub(crate) fn stop_agent(&mut self) {
        let waited = self.agent.queue.len();
        self.agent.queue.clear();
        self.agent.question = None;
        let work = self.agent.work.take();
        if work.is_none() && waited == 0 {
            return;
        }
        let mut line = work.map(|w| w.line).unwrap_or_default();
        (line.text, line.note, line.at) = ("Stopped.".into(), true, crate::comments::now_ms());
        self.agent.say(line);
        self.message = "Moody stopped".into();
    }

    /// Each frame: sends the next sentence, and takes in what came back. During a take, and
    /// while something is dragged, both wait.
    pub(crate) fn poll_agent(&mut self) {
        self.keep_agent();
        self.poll_jobs();
        if self.recording() || self.session.previewing() || self.hand.holding() || self.agent.question.is_some() {
            return;
        }
        if let Some(work) = &self.agent.work {
            let Some(outcome) = work.pending.poll() else { return };
            if let Some(work) = self.agent.work.take() {
                self.agent_heard(work, outcome);
            }
        }
        if self.agent.work.is_none()
            && let Some(at) = self.agent.queue.front().copied()
        {
            let Some(connection) = self.assistant.connections.used().cloned() else {
                self.agent.queue.clear();
                return self.agent.say(note("Moody has no connection any more: Settings › Assistant makes one."));
            };
            if !connection.is_local() && !connection.agreed {
                self.agent.question = Some(connection.id);
                return;
            }
            self.agent.queue.pop_front();
            self.start_sentence(at, connection);
        }
    }

    fn start_sentence(&mut self, at: usize, connection: Connection) {
        let Some(sentence) = self.agent.lines.get(at).map(|l| l.text.clone()) else { return };
        let on = self.agent_this();
        // A sentence said while this one waited is not part of what came before it.
        let ahead = |n: usize| self.agent.queue.contains(&n);
        let me = self.session.author().name.clone();
        let before: Vec<Said> = (self.agent.lines.iter().enumerate())
            .filter(|(n, l)| *n != at && !ahead(*n) && !(l.note && l.did.is_empty()))
            .map(|(_, l)| Said { who: me.clone(), text: self.told(l), assistant: !l.mine, proposal: None })
            .collect();
        let before = &before[before.len().saturating_sub(TOLD)..];
        let mut chat = ask::sentence(connection.format, &self.agent_now(&on), before, &sentence);
        chat.tools = tools::agent_tools();
        let line = Line::default();
        self.send_sentence(connection, chat, "is thinking…".into(), 0, (on, sentence, line, self.session.newest_step()));
    }

    fn send_sentence(
        &mut self,
        connection: Connection,
        chat: Chat,
        looking: String,
        rounds: usize,
        (on, sentence, line, from): (Target, String, Line, u64),
    ) {
        let (client, asked, to) = (self.assistant.client.clone(), chat.clone(), connection.clone());
        let pending = Pending::spawn(move || client.send(&to, &asked));
        self.agent.work = Some(Work { connection, chat, pending, looking, rounds, on, sentence, line, from });
    }

    /// A line as the model is told it later: with what it did and what became of that.
    fn told(&self, line: &Line) -> String {
        let mut text = line.text.clone();
        if !line.did.is_empty() {
            let back = if self.agent_took_back(line) { "; since taken back" } else { "" };
            text.push_str(&format!(" (You did: {}{back}.)", line.did.join("; ")));
        }
        if let Some(id) = line.job {
            text.push_str(&format!(" (The result of job {id}.)"));
        }
        for wish in &line.wishes {
            text.push_str(&format!(" (You asked whether to: {}. Not answered.)", wish.says));
        }
        text.trim().to_string()
    }

    /// What "this" is: what is selected, else the time range, else the bar at the playhead.
    pub(crate) fn agent_this(&self) -> Target {
        self.session.comment_target("", "", f64::NAN).unwrap_or(Target::Song)
    }

    /// What goes along with a sentence: the song, and the window as it is now.
    fn agent_now(&self, on: &Target) -> String {
        let project = self.session.project();
        let view = self.session.view();
        let tempo = &project.props.tempo;
        let mut out = moody_assistant::describe::song(&self.session);
        if !project.props.sections.is_empty() {
            out.push_str("The sections' ids and where they are in seconds:\n");
            for s in &project.props.sections {
                out.push_str(&format!("- {}: {}, {:.3} to {:.3}\n", s.name, s.id, s.start, s.end()));
            }
        }
        let bar = tempo.bar_at_secs(view.cursor).floor().max(0.0) as u32;
        let (start, end) = (tempo.bar_start_secs(bar), tempo.bar_start_secs(bar + 1));
        out.push_str(&format!(
            "\nNow: the playhead is at {} ({:.3} s; that bar is {start:.3} to {end:.3} s). The song is {}. Looping is {}.\n",
            moody_assistant::describe::bar_beat(tempo, view.cursor),
            view.cursor,
            if self.playing() { "playing" } else { "not playing" },
            if self.looping { "on" } else { "off" },
        ));
        if let Some((a, b)) = view.range {
            out.push_str(&format!("The time range is {a:.3} to {b:.3} s.\n"));
        }
        out.push_str(&self.jobs_told());
        out.push_str(&format!("\"This\" is {}.\n", moody_assistant::describe::what(&self.session, on)));
        out
    }

    /// Everything the agent may do: the session's actions and those of the window's.
    fn abilities(&self) -> Vec<Ability> {
        let allowed = |id: &str| {
            let core = self.session.action(id).is_some() && !id.starts_with("comment.");
            core || id.starts_with(moody_core::MACRO_PREFIX)
                || AT_ONCE.iter().any(|a| id.starts_with(a))
                || AT_ONCE_WHOLE.contains(&id)
                || ASKED.contains(&id)
        };
        let ability = |e: crate::commands::Entry| Ability {
            id: e.id,
            title: e.title,
            also: e.also,
            params: e.params,
            asks: ASKED.contains(&e.id),
        };
        self.entries().into_iter().filter(|e| allowed(e.id)).map(ability).collect()
    }

    /// What came back for a sentence: its calls run, and it is asked again; or it answered.
    fn agent_heard(&mut self, mut work: Work, outcome: Result<(Reply, bool), Failure>) {
        let reply = match outcome {
            Ok((reply, with_tools)) => {
                if !with_tools && !work.chat.tools.is_empty() && !work.connection.no_tools {
                    self.connection_without_tools(&work.connection.id);
                    work.connection.no_tools = true;
                }
                reply
            }
            Err(failure) => {
                let said = format!("Moody could not answer through {}: {failure}", work.connection.name);
                return self.agent_answers(work.line, said, true);
            }
        };
        if !reply.calls.is_empty() && work.rounds < ROUNDS {
            let mut results = Vec::new();
            let mut looking = String::new();
            for call in &reply.calls {
                looking = tools::doing(&self.session, call);
                let (text, failed) = self.agent_call(&mut work, call);
                results.push((call.id.clone(), text, failed));
            }
            work.chat.heard(&reply);
            work.chat.results(&results);
            let Work { connection, chat, rounds, on, sentence, line, from, .. } = work;
            return self.send_sentence(connection, chat, looking, rounds + 1, (on, sentence, line, from));
        }
        let text = reply.text.trim();
        let done = !work.line.did.is_empty() || !work.line.wishes.is_empty();
        match (reply.declined, text) {
            (true, _) => self.agent_answers(work.line, "The service declined to answer.".into(), true),
            (false, "") if !done => {
                let said = match reply.calls.is_empty() {
                    true => "Moody answered with nothing.",
                    false => "Moody kept looking and did not get to an answer.",
                };
                self.agent_answers(work.line, said.into(), true)
            }
            (false, text) if reply.cut => self.agent_answers(work.line, format!("{text} …"), false),
            (false, text) => self.agent_answers(work.line, text.to_string(), false),
        }
    }

    fn agent_answers(&mut self, mut line: Line, text: String, note: bool) {
        (line.text, line.note, line.at) = (text, note, crate::comments::now_ms());
        self.message = match (line.did.is_empty(), line.wishes.first()) {
            (_, Some(wish)) => format!("Moody asks first: {}", wish.says),
            (false, None) => line.did.join(" · "),
            (true, None) => line.text.clone(),
        };
        if !self.out.agent_open() {
            self.agent.unseen += 1;
        }
        self.agent.say(line);
    }

    /// One call of a tool: what goes back to the model, and whether it failed.
    fn agent_call(&mut self, work: &mut Work, call: &Call) -> (String, bool) {
        let text = |key: &str| call.input[key].as_str().unwrap_or_default().trim().to_string();
        match call.name.as_str() {
            "actions" => (tools::listed(&self.abilities(), &text("find"), &text("group")), false),
            "run" => match self.wish(call) {
                Ok((wish, true)) => {
                    let said = format!("The person is asked first, with a button: {}. It has not been done.", wish.says);
                    work.line.wishes.push(wish);
                    (said, false)
                }
                Ok((wish, false)) => match self.agent_does(&wish, &mut work.line, (&mut work.from, &work.sentence)) {
                    Ok(said) => (said, false),
                    Err(why) => (why, true),
                },
                Err(why) => (why, true),
            },
            "job" | "tell_job" => {
                let told = match call.name.as_str() {
                    "job" => self.hand_out(&call.input, &work.connection),
                    _ => self.tell_job(&call.input),
                };
                match told {
                    Ok(said) => (said, false),
                    Err(why) => (why, true),
                }
            }
            "describe" | "analyse" => tools::run(&self.session, &work.on, call).result(),
            other => Ran::Failed(format!("there is no tool \"{other}\"")).result(),
        }
    }

    /// What a call of `run` asks for, and whether the person is asked first; or what is
    /// wrong with it.
    fn wish(&self, call: &Call) -> Result<(Wish, bool), String> {
        let action = call.input["action"].as_str().unwrap_or_default().trim();
        let Some(ability) = self.abilities().into_iter().find(|a| a.id == action) else {
            return Err(format!("\"{action}\" is not something Moody can do here: call actions to find one"));
        };
        let args = match &call.input["args"] {
            Value::Null => json!({}),
            args => args.clone(),
        };
        Args::parse(ability.params, &args).map_err(|why| format!("{action}: {why}"))?;
        let item = |name: &String| tools::find_item(&self.session, name).ok_or_else(|| format!("there is no item \"{name}\""));
        let items = named(call, "items").iter().map(item).collect::<Result<_, _>>()?;
        let tracks = named(call, "tracks").iter().map(|t| tools::find_track(&self.session, t)).collect::<Result<_, _>>()?;
        let says = call.input["says"].as_str().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(ability.title).to_string();
        Ok((Wish { action: ability.id, args, items, tracks, says }, ability.asks))
    }

    /// Does it, with what it names selected meanwhile, and joins what it made to the undo
    /// step of the same sentence (which began after the step `from`).
    fn agent_does(&mut self, wish: &Wish, line: &mut Line, (from, sentence): (&mut u64, &str)) -> Result<String, String> {
        self.stop_audition();
        // A plug-in's own changes until now are a step of the user's, not of the sentence.
        self.store_plugin_states();
        let kept = self.session.view().selection.clone();
        let names = !wish.items.is_empty() || !wish.tracks.is_empty();
        if names {
            let selected = Selection {
                items: wish.items.iter().copied().collect(),
                tracks: wish.tracks.iter().copied().collect(),
                ..Selection::default()
            };
            self.session.view_mut().selection = selected;
        }
        let before = self.session.newest_step();
        (self.message, self.refused) = (String::new(), None);
        self.run_command(wish.action, wish.args.clone());
        let refused = self.refused.take();
        let made = self.session.join_since(before, &title(&wish.says), Some(kept.clone()));
        let mut said = match self.message.is_empty() {
            true => "Done.".to_string(),
            false => format!("Done. The window says: {}.", self.message.trim_end_matches('.')),
        };
        if names {
            let left = self.session.view().selection.clone();
            if refused.is_none() && !left.items.is_empty() && left.items.iter().ne(wish.items.iter()) {
                let ids: Vec<String> = left.items.iter().map(ItemId::to_string).collect();
                said.push_str(&format!(" It left these items: {}.", ids.join(", ")));
            }
            if !wish.action.starts_with("select.") || refused.is_some() {
                self.restore_selection(kept);
            }
        }
        if let Some(why) = refused {
            return Err(why);
        }
        if let Some(step) = made {
            // What came just before is of the same sentence: they are one step.
            if line.steps.last() == Some(&before) {
                line.steps.pop();
                line.steps.extend(self.session.join_since(*from, &title(sentence), None));
            } else {
                *from = before;
                line.steps.push(step);
            }
        } else if self.session.action(wish.action).is_some() {
            said.push_str(" It changed nothing in the song itself.");
        }
        said.push_str(&format!(
            " The playhead is at {:.3} s; {}, looping {}.",
            self.cursor(),
            if self.playing() { "playing" } else { "not playing" },
            if self.looping { "on" } else { "off" },
        ));
        line.did.push(wish.says.clone());
        Ok(said)
    }

    /// `kept` is selected again, as far as it still exists.
    fn restore_selection(&mut self, mut kept: Selection) {
        let project = self.session.project();
        kept.items.retain(|id| project.item(*id).is_some());
        kept.tracks.retain(|id| project.track(*id).is_some());
        self.session.view_mut().selection = kept;
    }

    /// The answer to what line `n` asked first.
    pub(crate) fn answer_wish(&mut self, n: usize, which: usize, yes: bool) {
        let Some(mut line) = self.agent.lines.get(n).cloned() else { return };
        if which >= line.wishes.len() {
            return;
        }
        let wish = line.wishes.remove(which);
        match yes {
            true => {
                let mut from = self.session.newest_step();
                if let Err(why) = self.agent_does(&wish, &mut line, (&mut from, &wish.says)) {
                    self.message = why.clone();
                    line.did.push(format!("Not done, {}: {why}", wish.says));
                }
            }
            false => line.did.push(format!("Left: {}", wish.says)),
        }
        self.agent.lines[n] = line;
        self.agent.changed = true;
    }

    /// Whether what line did can be taken back: a step of it is done.
    pub(crate) fn agent_can_undo(&self, line: &Line) -> bool {
        line.steps.iter().any(|s| matches!(self.session.step_is(*s), StepIs::Done(_)))
    }

    pub(crate) fn agent_took_back(&self, line: &Line) -> bool {
        !line.steps.is_empty() && line.steps.iter().all(|s| self.session.step_is(*s) == StepIs::TakenBack)
    }

    /// *Undo* under an answer: takes back what the sentence did, and only that. Its newest
    /// step as `⌘Z` does; one with later edits after it alone, which those may refuse.
    pub(crate) fn undo_sentence(&mut self, n: usize) {
        let Some(line) = self.agent.lines.get(n).cloned() else { return };
        for step in line.steps.iter().rev() {
            match self.session.step_is(*step) {
                StepIs::Done(0) => self.run_command("edit.undo", Value::Null),
                StepIs::Done(after) => {
                    let nth = self.session.undo_len() - after;
                    self.refused = None;
                    self.run_command("edit.undo_alone", json!({ "step": nth }));
                    if self.refused.is_some() {
                        return;
                    }
                }
                _ => continue,
            }
            self.message = format!("Taken back: {}", line.did.join(" · "));
        }
    }

    // The file.

    /// Writes the conversation when it has changed and the project has a folder.
    fn keep_agent(&mut self) {
        let Some(store) = self.store() else { return };
        // Only the Moody that has the project writes in it.
        if self.read_only().is_some() {
            return;
        }
        let file = store.view_file().with_file_name("agent.json");
        let moved = self.agent.file.as_ref() != Some(&file) && !self.agent.lines.is_empty();
        if self.agent.changed || moved {
            write(&file, &self.agent.lines);
            (self.agent.file, self.agent.changed) = (Some(file), false);
        }
    }

    /// The conversation kept with the project just opened.
    pub(crate) fn read_agent(&mut self, view_file: &Path) {
        let file = view_file.with_file_name("agent.json");
        self.agent.lines = read(&file);
        self.agent.file = Some(file);
        if self.agent.lines.last().is_some_and(|l| l.mine) {
            self.agent.say(note("Not answered: the project was closed first."));
        }
    }

    /// The conversation ends with its project: what was still open is not answered.
    pub(crate) fn forget_agent(&mut self) {
        let left = self.jobs_left();
        if !left.is_empty() {
            let text = format!("Not kept, the project was closed first: {}.", left.join(", "));
            self.agent.say(note(text));
        }
        self.keep_agent();
        self.agent = Agent::default();
    }
}

fn write(file: &Path, lines: &[Line]) {
    let kept = lines[lines.len().saturating_sub(KEPT)..]
        .iter()
        .map(|l| json!({ "who": if l.mine { "me" } else { "moody" }, "text": l.text, "at": l.at, "did": l.did, "note": l.note }));
    let text = json!({ "lines": kept.collect::<Vec<_>>() });
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // Like the view: losing it loses nothing of the song.
    let _ = std::fs::write(file, serde_json::to_string_pretty(&text).unwrap_or_default());
}

fn read(file: &Path) -> Vec<Line> {
    let Ok(text) = std::fs::read_to_string(file) else { return Vec::new() };
    let value: Value = serde_json::from_str(&text).unwrap_or_default();
    let line = |v: &Value| Line {
        mine: v["who"] == "me",
        text: v["text"].as_str().unwrap_or_default().into(),
        at: v["at"].as_u64().unwrap_or_default(),
        did: v["did"].as_array().into_iter().flatten().filter_map(|d| d.as_str()).map(String::from).collect(),
        note: v["note"].as_bool().unwrap_or(false),
        ..Line::default()
    };
    value["lines"].as_array().into_iter().flatten().map(line).collect()
}
