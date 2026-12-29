//! The jobs the agent one talks to hands out (the design page's `agent`, step 2): each is
//! an agent of its own that works on a copy of the song (`Session::begin_work`) while the
//! song goes on.
//!
//! - What a job made waits to be heard. *Listen* gives the engine the song as it would be
//!   (`Session::with_work`), and once more the song as it is; the document is not touched.
//!   *Keep it* puts it on the song as one undo step (`Session::put_in`), *Drop it* forgets
//!   it. Of several versions *Next one* goes through them.
//! - Where the song was changed since in the place a job worked on, what it made is not
//!   merged: the job is done again on the song as it is.
//! - Four work at once, and one at a time where the model is on this computer. While a take
//!   is recorded they stand still.
//!
//! They live as long as the project is open, and end with it.

use crate::agent::Line;
use crate::app::App;
use moody_assistant::ask;
use moody_assistant::tools::{self, Ran};
use moody_assistant::{Chat, Connection, Failure, Pending, Reply};
use moody_core::{Session, Work};
use moody_model::{Project, Target, TrackId};
use serde_json::{Value, json};

pub(crate) const LISTEN: &str = "job.listen";
pub(crate) const NEXT: &str = "job.next";
pub(crate) const KEEP: &str = "job.keep";
pub(crate) const DROP: &str = "job.drop";
pub(crate) const STOP: &str = "job.stop";

/// How many work at once over a hosted connection.
const AT_ONCE: usize = 4;
/// How many times a job may call tools before it must have answered.
const ROUNDS: usize = 48;
/// The most bars *Listen* goes round.
const HEARD_BARS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JobIs {
    /// For another to be done.
    Waiting,
    AtWork,
    /// Waits to be heard, kept or dropped.
    Ready,
    /// Kept, dropped, stopped or failed: its line in the conversation says which.
    Over,
}

/// One thing a job made, on the copy it was made on.
struct Version {
    says: String,
    work: Work,
    copy: Session,
}

pub(crate) struct Job {
    /// Its number, counted from 1.
    pub id: usize,
    pub name: String,
    task: String,
    pub track: Option<TrackId>,
    /// The bars it is about: the first, and the one after the last, counted from 0.
    pub bars: Option<(u32, u32)>,
    pub is: JobIs,
    /// What it does now, for its line.
    pub looking: String,
    connection: Connection,
    chat: Chat,
    pending: Option<Pending<Result<(Reply, bool), Failure>>>,
    rounds: usize,
    /// What it was told since, to go along with what it is sent next.
    told: Vec<String>,
    /// The song it began on, and its copy with what it has done there.
    base: Option<Session>,
    copy: Option<(Session, Work)>,
    versions: Vec<Version>,
    pub chosen: usize,
}

impl Job {
    pub fn versions(&self) -> impl ExactSizeIterator<Item = &str> {
        self.versions.iter().map(|v| v.says.as_str())
    }

    /// Lets go of its copies of the song.
    fn end(&mut self) {
        self.is = JobIs::Over;
        (self.pending, self.base, self.copy) = (None, None, None);
        self.versions.clear();
    }
}

/// A result being listened to: the engine plays the song with it, or without for comparison.
pub(crate) struct Hearing {
    pub job: usize,
    pub without: bool,
    /// The song with it, and the version and the revision it was worked out for.
    project: Project,
    of: (usize, u64),
    /// The range it goes round, and what was there before: the range, the loop, the
    /// playhead, and whether it played.
    span: (f64, f64),
    was: (Option<(f64, f64)>, bool, f64, bool),
}

impl App {
    // Handing out.

    /// Starts a job, in its turn. `input` is the call that asks for it; what goes back is
    /// what the agent is told.
    pub(crate) fn hand_out(&mut self, input: &Value, connection: &Connection) -> Result<String, String> {
        let text = |key: &str| input[key].as_str().unwrap_or_default().trim().to_string();
        let (name, task) = (text("name"), text("task"));
        if name.is_empty() || task.is_empty() {
            return Err("a job needs a name and a task".into());
        }
        let track = match text("track") {
            t if t.is_empty() => None,
            t => Some(tools::find_track(&self.session, &t)?),
        };
        let bar = |key: &str| input[key].as_f64().map(|n| n.max(1.0) as u32);
        let from = bar("from_bar").map(|n| n - 1);
        let bars = from.map(|a| (a, bar("to_bar").unwrap_or(a + 1).max(a + 1)));
        let id = self.agent.jobs.last().map_or(1, |j| j.id + 1);
        self.agent.jobs.push(Job {
            id,
            name: name.clone(),
            task,
            track,
            bars,
            is: JobIs::Waiting,
            looking: String::new(),
            connection: connection.clone(),
            chat: Chat::new(connection.format, ""),
            pending: None,
            rounds: 0,
            told: Vec::new(),
            base: None,
            copy: None,
            versions: Vec::new(),
            chosen: 0,
        });
        Ok(format!("Job {id}, \"{name}\", is handed out. They are told when there is something to hear."))
    }

    /// Something more for a job: taken along by one at work, and one that is ready goes on
    /// from what it made.
    pub(crate) fn tell_job(&mut self, input: &Value) -> Result<String, String> {
        let id = input["job"].as_u64().unwrap_or_default() as usize;
        let text = input["text"].as_str().unwrap_or_default().trim().to_string();
        let Some(n) = self.agent.jobs.iter().position(|j| j.id == id) else { return Err(format!("there is no job {id}")) };
        if self.agent.hearing.as_ref().is_some_and(|h| h.job == id) {
            self.end_hearing(true);
        }
        let job = &mut self.agent.jobs[n];
        if job.is != JobIs::Over {
            // Done again from the start, it has to know this too.
            job.task.push_str(&format!("\nThen they said: {text}"));
        }
        match job.is {
            JobIs::Over => return Err(format!("job {id} is over: start a new one")),
            JobIs::Waiting => {}
            JobIs::AtWork => job.told.push(text),
            JobIs::Ready => {
                let version = job.versions.remove(job.chosen.min(job.versions.len() - 1));
                job.copy = Some((version.copy, version.work));
                job.chat.user(&format!("They heard \"{}\" and say: {text}\nGo on from there.", version.says));
                (job.is, job.rounds, job.looking) = (JobIs::AtWork, 0, "is thinking…".into());
                self.send_job(n);
            }
        }
        Ok(format!("Job {id} is told."))
    }

    fn send_job(&mut self, n: usize) {
        let client = self.assistant.client.clone();
        let job = &mut self.agent.jobs[n];
        for text in job.told.drain(..) {
            job.chat.user(&format!("They say about your job: {text}"));
        }
        let (asked, to) = (job.chat.clone(), job.connection.clone());
        job.pending = Some(Pending::spawn(move || client.send(&to, &asked)));
    }

    /// The jobs as the agent is told of them with a sentence.
    pub(crate) fn jobs_told(&self) -> String {
        let mut out = String::new();
        for job in self.agent.jobs.iter().filter(|j| j.is != JobIs::Over) {
            let state = match job.is {
                JobIs::Ready if job.versions.len() > 1 => {
                    let all: Vec<String> = job.versions().enumerate().map(|(n, s)| format!("{}. {s}", n + 1)).collect();
                    format!("waits to be heard, {} versions: {} (number {} is chosen)", all.len(), all.join("; "), job.chosen + 1)
                }
                JobIs::Ready => "waits to be heard".into(),
                JobIs::Waiting => "waits for its turn".into(),
                _ => format!("at work: {}", job.looking),
            };
            out.push_str(&format!("- Job {}, \"{}\": {state}\n", job.id, job.name));
        }
        if out.is_empty() {
            out
        } else {
            format!("The jobs, which job.listen, job.next, job.keep, job.drop and job.stop are about:\n{out}")
        }
    }

    // At work.

    /// Each frame: starts those whose turn it is and takes in what came back.
    pub(crate) fn poll_jobs(&mut self) {
        self.poll_hearing();
        if self.recording() {
            return;
        }
        for n in 0..self.agent.jobs.len() {
            if self.agent.jobs[n].is == JobIs::Waiting {
                let at_work = self.agent.jobs.iter().filter(|j| j.is == JobIs::AtWork).count();
                let most = if self.agent.jobs[n].connection.is_local() { 1 } else { AT_ONCE };
                if at_work < most {
                    self.begin_job(n);
                }
            }
            let outcome = self.agent.jobs[n].pending.as_ref().and_then(Pending::poll);
            if let Some(outcome) = outcome {
                self.agent.jobs[n].pending = None;
                self.job_heard(n, outcome);
            }
        }
    }

    /// Begins it on the song as it is now.
    fn begin_job(&mut self, n: usize) {
        let now = moody_assistant::describe::song(&self.session);
        let (base, _) = self.session.begin_work();
        let job = &mut self.agent.jobs[n];
        let mut chat = ask::job(job.connection.format, &now, &job.name, &job.task);
        chat.tools = tools::job_tools();
        job.chat = chat;
        job.copy = Some(base.begin_work());
        job.base = Some(base);
        job.versions.clear();
        (job.is, job.rounds, job.chosen, job.looking) = (JobIs::AtWork, 0, 0, "is reading the song…".into());
        self.send_job(n);
    }

    fn job_heard(&mut self, n: usize, outcome: Result<(Reply, bool), Failure>) {
        let reply = match outcome {
            Ok((_, false)) => {
                let name = self.agent.jobs[n].connection.name.clone();
                return self.job_fails(n, format!("the model of {name} cannot use tools, which a job needs"));
            }
            Ok((reply, _)) => reply,
            Err(failure) => return self.job_fails(n, failure.to_string()),
        };
        self.agent.jobs[n].chat.heard(&reply);
        if reply.calls.is_empty() {
            // Told something while it wrote its answer: it goes on with that.
            if !self.agent.jobs[n].told.is_empty() {
                return self.send_job(n);
            }
            return match reply.declined {
                true => self.job_fails(n, "the service declined to answer".into()),
                false => self.job_ends(n, reply.text.trim()),
            };
        }
        if self.agent.jobs[n].rounds >= ROUNDS {
            return self.job_fails(n, "it kept on and did not get to an end".into());
        }
        let mut results = Vec::new();
        for call in &reply.calls {
            let looking = self.agent.jobs[n].copy.as_ref().map(|(copy, _)| tools::doing(copy, call));
            let (text, failed) = self.job_call(n, call);
            results.push((call.id.clone(), text, failed));
            self.agent.jobs[n].looking = looking.unwrap_or_default();
        }
        let job = &mut self.agent.jobs[n];
        job.chat.results(&results);
        job.rounds += 1;
        self.send_job(n);
    }

    fn job_call(&mut self, n: usize, call: &moody_assistant::Call) -> (String, bool) {
        let Some((mut copy, mut work)) = self.agent.jobs[n].copy.take() else {
            return ("the copy of the song is gone".into(), true);
        };
        if call.name == "version" {
            let job = &mut self.agent.jobs[n];
            if work.is_empty() {
                job.copy = Some((copy, work));
                return ("nothing was changed since the last one: make it first".into(), true);
            }
            let says = call.input["name"].as_str().unwrap_or_default().trim();
            let says = if says.is_empty() { format!("Version {}", job.versions.len() + 1) } else { says.into() };
            job.versions.push(Version { says, work, copy });
            job.copy = job.base.as_ref().map(Session::begin_work);
            return (format!("That is version {}. The song is as it was again, for the next.", job.versions.len()), false);
        }
        let on = match self.agent.jobs[n].track {
            Some(track) => Target::Track { track },
            None => Target::Song,
        };
        let ran = tools::run_on(&mut copy, &on, call, |action, args| self.with_settings(action, args));
        copy.add_work(&mut work);
        self.agent.jobs[n].copy = Some((copy, work));
        match ran {
            Ran::Proposed(..) => ("there is no proposing here: run it".into(), true),
            ran => ran.result(),
        }
    }

    /// It is done: what it made waits to be heard, and `text` says what that is.
    fn job_ends(&mut self, n: usize, text: &str) {
        let job = &mut self.agent.jobs[n];
        if let Some((copy, work)) = job.copy.take().filter(|(_, work)| !work.is_empty()) {
            // One said more about is known by its name still, the last of several too.
            let says = if job.versions.is_empty() { job.name.clone() } else { format!("Version {}", job.versions.len() + 1) };
            job.versions.push(Version { says, work, copy });
            job.chosen = job.versions.len() - 1;
        }
        let (id, name) = (job.id, job.name.clone());
        if job.versions.is_empty() {
            job.end();
            let text = if text.is_empty() { "It changed nothing." } else { text };
            return self.job_says(Line { text: format!("{name}: nothing to hear. {text}"), ..Line::default() });
        }
        job.is = JobIs::Ready;
        let text = if text.is_empty() { format!("{name} is ready.") } else { text.to_string() };
        self.message = format!("Moody: there is something to hear, {name}");
        self.job_says(Line { text, job: Some(id), ..Line::default() });
    }

    fn job_fails(&mut self, n: usize, why: String) {
        let job = &mut self.agent.jobs[n];
        // What it had put aside by then can still be heard.
        if !job.versions.is_empty() {
            job.copy = None;
            return self.job_ends(n, &format!("Not all of it: {why}."));
        }
        job.end();
        let text = format!("“{}” was not done: {why}. The song is as it was.", job.name);
        self.message = text.clone();
        self.job_says(Line { text, note: true, ..Line::default() });
    }

    fn job_says(&mut self, line: Line) {
        if !self.out.agent_open() {
            self.agent.unseen += 1;
        }
        self.agent.say(Line { at: crate::comments::now_ms(), ..line });
    }

    /// `job.stop`, and *Stop* on its line: the song is as it was.
    pub(crate) fn stop_job(&mut self, id: usize) {
        let at_work = |j: &&mut Job| matches!(j.is, JobIs::Waiting | JobIs::AtWork) && (id == 0 || j.id == id);
        let mut names = Vec::new();
        for job in self.agent.jobs.iter_mut().filter(at_work) {
            job.end();
            names.push(format!("“{}”", job.name));
        }
        if names.is_empty() {
            return self.message = "No job is at work".into();
        }
        let text = format!("Stopped {}. The song is as it was.", names.join(", "));
        self.message = text.clone();
        self.agent.say(Line { text, note: true, at: crate::comments::now_ms(), ..Line::default() });
    }

    // Heard, kept, dropped.

    /// The job a word like *keep it* is about: `id`, or with 0 the one that is heard, else
    /// the first that waits to be.
    pub(crate) fn job_meant(&self, id: usize) -> Option<usize> {
        let ready = |j: &&Job| j.is == JobIs::Ready;
        let heard = self.agent.hearing.as_ref().map_or(0, |h| h.job);
        let jobs = || self.agent.jobs.iter().filter(ready);
        match if id == 0 { heard } else { id } {
            0 => jobs().next().map(|j| j.id),
            id => jobs().find(|j| j.id == id).map(|j| j.id),
        }
    }

    /// The commands on a result: which job, and for `job.listen` which version.
    pub(crate) fn job_command(&mut self, action: &str, args: &Value) {
        let number = |key: &str| args[key].as_f64().unwrap_or(0.0).max(0.0) as usize;
        if action == STOP {
            return self.stop_job(number("job"));
        }
        let Some(id) = self.job_meant(number("job")) else {
            return self.message = "Nothing of Moody's waits to be heard".into();
        };
        match action {
            LISTEN => match number("version") {
                0 => self.listen(id),
                n => self.hear_version(id, n - 1),
            },
            NEXT => self.next_version(id),
            KEEP => self.keep_job(id),
            _ => self.drop_job(id),
        }
    }

    fn ready_job(&mut self, id: usize) -> Option<&mut Job> {
        self.agent.jobs.iter_mut().find(|j| j.id == id && j.is == JobIs::Ready)
    }

    /// *Listen*: plays the song with it, round its place; again, without it, and so on.
    pub(crate) fn listen(&mut self, id: usize) {
        if let Some(hearing) = self.agent.hearing.as_mut().filter(|h| h.job == id) {
            hearing.without = !hearing.without;
            self.message = match hearing.without {
                true => "The song as it is now".into(),
                false => "The song with it: nothing is changed yet".into(),
            };
            self.synced = None;
            return;
        }
        self.hear(id);
    }

    /// The next of its versions, heard; the first after the last.
    pub(crate) fn next_version(&mut self, id: usize) {
        let Some(job) = self.ready_job(id) else { return };
        let n = (job.chosen + 1) % job.versions.len();
        if job.versions.len() == 1 {
            self.message = "There is only one".into();
        }
        self.hear_version(id, n);
    }

    pub(crate) fn hear_version(&mut self, id: usize, n: usize) {
        let Some(job) = self.ready_job(id) else { return };
        job.chosen = n.min(job.versions.len() - 1);
        self.hear(id);
    }

    /// The song with what job `id` made.
    fn with_job(&self, id: usize) -> Result<Project, String> {
        let job = self.agent.jobs.iter().find(|j| j.id == id && j.is == JobIs::Ready).ok_or("it is gone")?;
        let version = job.versions.get(job.chosen).ok_or("it is gone")?;
        self.session.with_work(&version.work).map_err(|e| e.to_string())
    }

    fn hear(&mut self, id: usize) {
        if self.recording() {
            return self.message = "It can be heard after this take".into();
        }
        self.stop_audition();
        if self.practising() {
            self.stop(true);
        }
        let project = match self.with_job(id) {
            Ok(project) => project,
            Err(_) => return self.again(id),
        };
        let Some(job) = self.ready_job(id) else { return };
        let (chosen, says) = (job.chosen, job.versions[job.chosen].says.clone());
        let of = (chosen, self.session.revision());
        let span = self.job_span(id, &project);
        self.synced = None;
        self.message = format!("Hearing “{says}”: nothing is changed yet");
        let earlier = self.agent.hearing.take();
        // Another version of the same: from the same place on.
        if earlier.as_ref().is_some_and(|h| h.job == id && h.span == span) {
            self.agent.hearing = earlier.map(|h| Hearing { project, of, without: false, ..h });
            return;
        }
        let was = match earlier {
            Some(earlier) => earlier.was,
            None => (self.session.view().range, self.looping, self.cursor(), self.playing()),
        };
        self.agent.hearing = Some(Hearing { job: id, without: false, project, of, span, was });
        self.session.view_mut().range = Some(span);
        self.looping = true;
        self.go_to(span.0);
        if !self.playing() {
            self.toggle_play();
        }
    }

    fn go_to(&mut self, secs: f64) {
        self.act("cursor.set", json!({ "seconds": secs }));
    }

    /// Where to listen: its bars, else those it changed items in, else the playhead's, with
    /// a bar before and after, and no more than eight.
    fn job_span(&self, id: usize, with: &Project) -> (f64, f64) {
        let tempo = &self.session.project().props.tempo;
        let bar = |secs: f64| tempo.bar_at_secs(secs.max(0.0) + 1e-6).floor().max(0.0) as u32;
        let bars = self.agent.jobs.iter().find(|j| j.id == id).and_then(|j| j.bars).or_else(|| {
            let items = crate::assistant::ghost_items(self.session.project(), with);
            let from = items.iter().map(|g| g.item.start).reduce(f64::min)?;
            let to = items.iter().map(|g| g.item.end()).reduce(f64::max)?;
            Some((bar(from), bar(to - 2e-6) + 1))
        });
        let (from, to) = match bars {
            Some((a, b)) => (a.saturating_sub(1), b + 1),
            None => (bar(self.cursor()), u32::MAX),
        };
        (tempo.bar_start_secs(from), tempo.bar_start_secs(to.min(from + HEARD_BARS)))
    }

    /// The song the engine plays instead of the document, while a result is heard.
    pub(crate) fn heard_instead(&self) -> Option<&Project> {
        self.agent.hearing.as_ref().filter(|h| !h.without).map(|h| &h.project)
    }

    /// Each frame: hearing ends when playback does, and what is heard follows the song.
    fn poll_hearing(&mut self) {
        let Some(hearing) = &self.agent.hearing else { return };
        if !self.playing() {
            self.message = "Heard: nothing was changed".into();
            return self.end_hearing(true);
        }
        let (id, now) = (hearing.job, (hearing.of.0, self.session.revision()));
        if hearing.of == now || self.session.previewing() {
            return;
        }
        match self.with_job(id) {
            Ok(project) => {
                if let Some(hearing) = &mut self.agent.hearing {
                    (hearing.project, hearing.of) = (project, now);
                }
                self.synced = None;
            }
            Err(_) => self.again(id),
        }
    }

    /// Lets go of what is heard. `back`: the range, the loop, the playhead and playing are
    /// as they were before.
    pub(crate) fn end_hearing(&mut self, back: bool) {
        let Some(hearing) = self.agent.hearing.take() else { return };
        self.synced = None;
        let (range, looping, cursor, played) = hearing.was;
        // One set since is kept.
        if self.session.view().range == Some(hearing.span) {
            self.session.view_mut().range = range;
        }
        self.looping = looping;
        if !back {
            return;
        }
        if self.playing() && !played {
            self.stop(false);
        }
        self.go_to(cursor);
    }

    /// What job `id` made no longer fits the song: it is done again on the song as it is.
    fn again(&mut self, id: usize) {
        if self.agent.hearing.as_ref().is_some_and(|h| h.job == id) {
            self.end_hearing(true);
        }
        let Some(job) = self.ready_job(id) else { return };
        let name = job.name.clone();
        (job.is, job.base, job.copy) = (JobIs::Waiting, None, None);
        job.versions.clear();
        self.result_line(id, |line| line.text.push_str("\nThe song has changed there since."));
        let text = format!("The song has changed where “{name}” worked. I do it again on the song as it is now.");
        self.message = text.clone();
        self.agent.say(Line { text, at: crate::comments::now_ms(), ..Line::default() });
    }

    /// Changes the line in the conversation that says job `id`'s result, which is then no
    /// longer to choose from.
    fn result_line(&mut self, id: usize, change: impl FnOnce(&mut Line)) {
        if let Some(line) = self.agent.lines.iter_mut().rfind(|l| l.job == Some(id)) {
            line.job = None;
            change(line);
            self.agent.changed();
        }
    }

    /// *Keep it*: on the song, as one undo step.
    pub(crate) fn keep_job(&mut self, id: usize) {
        if self.recording() {
            return self.message = "It can be kept after this take".into();
        }
        self.stop_audition();
        self.store_plugin_states();
        let Some(job) = self.agent.jobs.iter().find(|j| j.id == id && j.is == JobIs::Ready) else { return };
        let version = &job.versions[job.chosen.min(job.versions.len() - 1)];
        let says = version.says.clone();
        if self.session.put_in(&says, &version.work).is_err() {
            return self.again(id);
        }
        let step = self.session.newest_step();
        self.end_hearing(true);
        if let Some(job) = self.ready_job(id) {
            job.end();
        }
        self.result_line(id, |line| {
            line.did.push(format!("Kept: {says}"));
            line.steps.push(step);
        });
        self.message = format!("Kept: {says}");
    }

    /// *Drop it*: the song stays as it is.
    pub(crate) fn drop_job(&mut self, id: usize) {
        if self.agent.hearing.as_ref().is_some_and(|h| h.job == id) {
            self.end_hearing(true);
        }
        let Some(job) = self.ready_job(id) else { return };
        job.end();
        let name = job.name.clone();
        self.result_line(id, |line| line.text.push_str("\nDropped."));
        self.message = format!("Dropped “{name}”: the song is as it was");
    }

    /// The result the lanes show: the one that is heard, unless without it, else the first
    /// that waits. Its job, its version, and the words of its tag.
    pub(crate) fn job_ghost(&self) -> Option<(usize, usize, String)> {
        if self.agent.hearing.as_ref().is_some_and(|h| h.without) || self.recording() {
            return None;
        }
        let id = self.job_meant(0)?;
        let job = self.agent.jobs.iter().find(|j| j.id == id)?;
        let tag = match job.versions.len() {
            1 => job.name.clone(),
            n => format!("{} · {} of {n}", job.name, job.chosen + 1),
        };
        Some((id, job.chosen, tag))
    }

    /// The items job `id` would change, for the lanes.
    pub(crate) fn job_ghost_items(&self, id: usize) -> Vec<crate::assistant::GhostItem> {
        self.with_job(id).map(|with| crate::assistant::ghost_items(self.session.project(), &with)).unwrap_or_default()
    }

    /// The names of the jobs that end with the project, not done or not heard.
    pub(crate) fn jobs_left(&self) -> Vec<String> {
        self.agent.jobs.iter().filter(|j| j.is != JobIs::Over).map(|j| format!("“{}”", j.name)).collect()
    }
}

/// The word said about a result, where `text` is one of the few that need no model.
pub(crate) fn said(text: &str) -> Option<&'static str> {
    let text: String = text.to_lowercase().chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(match text.strip_prefix("moody ").unwrap_or(&text) {
        "listen" | "let me hear" | "let me hear it" | "hear it" | "play it" | "with it" | "without it" => LISTEN,
        "next" | "next one" | "the next one" | "another" | "another one" | "the other one" => NEXT,
        "keep" | "keep it" | "keep that" | "keep this" | "keep this one" | "use it" | "use that" => KEEP,
        "drop" | "drop it" | "drop that" | "forget it" | "no" => DROP,
        _ => return None,
    })
}
