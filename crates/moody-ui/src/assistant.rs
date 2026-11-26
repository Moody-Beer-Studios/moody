//! The assistant's connections in the window (Settings › Assistant, the `assistant.`
//! commands): kept in `assistant.toml` beside the settings, the keys in the system's
//! keychain through `moody_assistant::Keys`. *Test* asks the service for its models on a
//! thread of its own and says what came back.

use crate::app::App;
use crate::palette::Choice;
use moody_assistant::{Client, Connection, Connections, Failure, Format, Http, KNOWN, Keychain, Pending, shown};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

/// What *New connection* offers after the known places.
pub(crate) const OWN: &str = "own";

pub(crate) struct Assistant {
    path: PathBuf,
    pub connections: Connections,
    /// What could not be read of the file.
    pub problems: Vec<String>,
    pub client: Client,
    /// The id of the connection Settings shows; the one in use when none.
    pub shown: Option<String>,
    /// The models each service listed when it was last tested.
    pub models: HashMap<String, Vec<String>>,
    /// What the last test of each said.
    pub tested: HashMap<String, String>,
    testing: Option<Testing>,
}

/// A test under way: of which connection, since when, and what it will come back with.
type Testing = (String, Instant, Pending<Result<Vec<String>, Failure>>);

impl Assistant {
    /// The connections in `path`, sent with `client`; with none, the system's keychain and
    /// HTTP.
    pub fn new(path: PathBuf, client: Option<Client>) -> Self {
        let (connections, problems) = Connections::load(&path);
        let client = client.unwrap_or_else(|| Client::new(Arc::new(Http::new()), Arc::new(Keychain)));
        Assistant {
            path,
            connections,
            problems,
            client,
            shown: None,
            models: HashMap::new(),
            tested: HashMap::new(),
            testing: None,
        }
    }

    /// The connection Settings shows.
    pub fn shown(&self) -> Option<&Connection> {
        self.shown.as_ref().and_then(|id| self.connections.get(id)).or_else(|| self.connections.used())
    }

    pub fn is_used(&self, id: &str) -> bool {
        self.connections.used().is_some_and(|c| c.id == id)
    }

    pub fn testing(&self) -> bool {
        self.testing.is_some()
    }

    /// The key as Settings shows it.
    pub fn key_shown(&self, id: &str) -> String {
        match self.client.keys.get(id) {
            Ok(Some(key)) if !key.is_empty() => shown(&key),
            Ok(_) => "None".into(),
            Err(why) => why,
        }
    }

    fn write(&self) -> Result<(), String> {
        self.connections.save(&self.path).map_err(|err| format!("assistant.toml was not written: {err}"))
    }
}

impl App {
    /// Sends with `client` from now on: a stand-in, in the tests.
    pub fn use_assistant(&mut self, client: Client) {
        self.assistant.client = client;
    }

    /// The `assistant.` commands. Those that change a connection change the one named by
    /// `connection`, else the one Settings shows.
    pub(crate) fn assistant_command(&mut self, id: &str, args: &Value) {
        let text = |name: &str| args[name].as_str().unwrap_or("").trim().to_string();
        if id == "assistant.panel" {
            return self.open_settings_at(crate::settingswindow::Place::Assistant);
        }
        if id == "assistant.new" {
            return self.new_connection(&text("at"));
        }
        let named = text("connection");
        let target = match named.is_empty() {
            true => self.assistant.shown().map(|c| c.id.clone()),
            false => {
                let found = self.assistant.connections.list.iter().find(|c| c.id == named || c.name.eq_ignore_ascii_case(&named));
                found.map(|c| c.id.clone())
            }
        };
        let Some(target) = target else {
            self.message = match named.is_empty() {
                true => "There is no connection yet: New connection makes one".into(),
                false => format!("There is no connection \"{named}\""),
            };
            return;
        };
        let assistant = &mut self.assistant;
        let name = assistant.connections.get(&target).map(|c| c.name.clone()).unwrap_or_default();
        let said = match id {
            "assistant.show" => {
                assistant.shown = Some(target);
                return;
            }
            "assistant.use" => {
                assistant.connections.used = Some(target);
                format!("@Moody asks {name} from now on")
            }
            "assistant.rename" => match text("name") {
                new if new.is_empty() => return self.message = "A connection needs a name".into(),
                new => {
                    let new = if new.eq_ignore_ascii_case(&name) { new } else { assistant.connections.fresh_name(&new) };
                    change(assistant, &target, |c| c.name = new.clone());
                    format!("{name} is now {new}")
                }
            },
            "assistant.set_format" => {
                match Format::ALL.into_iter().find(|f| f.key() == text("format") || f.label() == text("format")) {
                    Some(format) => {
                        change(assistant, &target, |c| c.format = format);
                        format!("{name} speaks {}", format.label())
                    }
                    None => return self.message = format!("not a format: \"{}\"; openai or anthropic", text("format")),
                }
            }
            "assistant.set_address" => {
                let address = text("address").trim_end_matches('/').to_string();
                change(assistant, &target, |c| {
                    c.address = address.clone();
                    // A new address is a new service: what the old one agreed or refused is not its.
                    (c.agreed, c.no_tools) = (false, false);
                });
                assistant.models.remove(&target);
                match moody_assistant::is_local(&address) {
                    true => format!("{name} is at {address}, on this computer or network"),
                    false => format!("{name} is at {address}: hosted, so it asks before it is first sent anything"),
                }
            }
            "assistant.set_model" => {
                let model = text("model");
                change(assistant, &target, |c| (c.model, c.no_tools) = (model.clone(), false));
                format!("{name} asks {model}")
            }
            "assistant.set_key" => {
                let key = args["key"].as_str().unwrap_or("").trim().to_string();
                let done = match key.is_empty() {
                    true => assistant.client.keys.remove(&target),
                    false => assistant.client.keys.set(&target, &key),
                };
                self.message = match done {
                    Ok(()) if key.is_empty() => format!("{name} has no key: taken from the keychain"),
                    Ok(()) => format!("{name}'s key is kept in the keychain"),
                    Err(why) => why,
                };
                return;
            }
            "assistant.test" => return self.test_connection(&target),
            "assistant.remove" => {
                let key = assistant.client.keys.remove(&target);
                assistant.connections.list.retain(|c| c.id != target);
                if assistant.connections.used.as_deref() == Some(target.as_str()) {
                    assistant.connections.used = None;
                }
                assistant.shown = None;
                match key {
                    Ok(()) => format!("{name} is gone, and its key from the keychain"),
                    Err(why) => format!("{name} is gone; {why}"),
                }
            }
            _ => return,
        };
        self.message = match self.assistant.write() {
            Ok(()) => said,
            Err(why) => why,
        };
    }

    /// A connection to one of the known places, or to an address of one's own; shown in
    /// Settings, and in use when it is the first.
    fn new_connection(&mut self, at: &str) {
        let known = KNOWN.iter().find(|k| k.name.eq_ignore_ascii_case(at));
        let connection = match known {
            Some(known) => Connection::new(&self.assistant.connections.fresh_name(known.name), known.format, known.address),
            None => Connection::new(&self.assistant.connections.fresh_name("My server"), Format::OpenAi, ""),
        };
        let said = match (known, connection.is_local()) {
            (None, _) => format!("{}: type its address", connection.name),
            (Some(_), true) => format!("{}: Test asks it for its models", connection.name),
            (Some(_), false) => format!("{}: give it a key, then Test asks it for its models", connection.name),
        };
        self.assistant.shown = Some(connection.id.clone());
        self.assistant.connections.list.push(connection);
        self.message = match self.assistant.write() {
            Ok(()) => said,
            Err(why) => why,
        };
    }

    fn test_connection(&mut self, id: &str) {
        let Some(connection) = self.assistant.connections.get(id).cloned() else { return };
        let client = self.assistant.client.clone();
        self.message = format!("Asking {} for its models…", connection.host());
        self.assistant.tested.insert(id.into(), self.message.clone());
        let pending = Pending::spawn(move || client.models(&connection));
        self.assistant.testing = Some((id.into(), Instant::now(), pending));
    }

    /// Each frame: what a test came back with.
    pub(crate) fn poll_assistant(&mut self) {
        let Some((id, started, pending)) = &self.assistant.testing else { return };
        let Some(outcome) = pending.poll() else { return };
        let (id, secs) = (id.clone(), started.elapsed().as_secs_f64());
        self.assistant.testing = None;
        let name = self.assistant.connections.get(&id).map(|c| c.name.clone()).unwrap_or_default();
        let said = match outcome {
            Ok(models) => {
                let count = match models.len() {
                    1 => "1 model".to_string(),
                    n => format!("{n} models"),
                };
                // The first listed is taken when none is chosen yet.
                if let Some(first) =
                    models.first().filter(|_| self.assistant.connections.get(&id).is_some_and(|c| c.model.is_empty()))
                {
                    let first = first.clone();
                    change(&mut self.assistant, &id, |c| c.model = first.clone());
                    if let Err(why) = self.assistant.write() {
                        self.message = why;
                    }
                }
                self.assistant.models.insert(id.clone(), models);
                format!("{count} · answered in {secs:.1} s")
            }
            Err(failure) => failure.to_string(),
        };
        self.message = format!("{name}: {said}");
        self.assistant.tested.insert(id, said);
    }

    pub(crate) fn assistant_choices(&self, id: &str, param: &str) -> Option<Vec<Choice>> {
        let assistant = &self.assistant;
        match (id, param) {
            ("assistant.new", "at") => {
                let mut choices: Vec<Choice> = KNOWN
                    .iter()
                    .map(|k| Choice {
                        title: k.name.into(),
                        note: format!(
                            "{} · {}",
                            if moody_assistant::is_local(k.address) { "this computer" } else { "hosted" },
                            k.address
                        ),
                        value: k.name.into(),
                    })
                    .collect();
                choices.push(Choice {
                    title: "An address of your own".into(),
                    note: Format::OpenAi.label().into(),
                    value: OWN.into(),
                });
                Some(choices)
            }
            ("assistant.show" | "assistant.use", "connection") => Some(
                assistant
                    .connections
                    .list
                    .iter()
                    .map(|c| Choice {
                        title: c.name.clone(),
                        note: format!("{}{}", where_(c), if assistant.is_used(&c.id) { " · in use" } else { "" }),
                        value: c.id.clone(),
                    })
                    .collect(),
            ),
            ("assistant.set_format", "format") => {
                Some(Format::ALL.into_iter().map(|f| Choice::new(f.label(), f.key())).collect())
            }
            ("assistant.set_model", "model") => {
                let shown = assistant.shown()?;
                Some(assistant.models.get(&shown.id)?.iter().map(|m| Choice::new(m.as_str(), m.as_str())).collect())
            }
            _ => None,
        }
    }
}

/// Where a connection is, as a list says it.
pub(crate) fn where_(c: &Connection) -> String {
    match c.is_local() {
        true => "this computer".into(),
        false => format!("hosted · {}", c.host()),
    }
}

fn change(assistant: &mut Assistant, id: &str, f: impl FnOnce(&mut Connection)) {
    if let Some(c) = assistant.connections.get_mut(id) {
        f(c);
    }
}
