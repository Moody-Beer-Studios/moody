//! `moody mcp` (O-5): the assistant's tools for an assistant outside, over the Model Context
//! Protocol on standard input and output (JSON-RPC, a message a line). It is given what the
//! assistant inside is (`tools::tools`), and two tools more, since it is in no conversation
//! of its own: `conversations` lists them, and `reply` answers in one, as *Moody* via the
//! client's name, carrying the proposal `propose` made there. It changes nothing in the song:
//! a proposal is applied in the window by whoever applies it.
//!
//! The song is what `Song` gives: the binary reads the project's files again when they
//! change, so what was saved and what was commented in the window is seen here.

use crate::tools::{self, Ran};
use crate::wire::{Call, Tool};
use moody_core::Session;
use moody_model::{ASSISTANT, ConversationId, Proposal, Target, named};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};

/// The versions of the protocol this speaks, newest first: a client asking for one of them
/// gets it, any other the newest.
pub const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// What the server says of itself to the client, once.
pub const INSTRUCTIONS: &str = "Moody is a digital audio workstation. These tools read one of its songs as it was \
last saved, and its comments as they are now. Musicians name @Moody in a comment to ask; `conversations` lists them, \
the ones waiting for an answer first. Read what a conversation is on with `analyse` (give its id), find what Moody \
can do with `actions`, `propose` one change if it would help, and `reply` in the conversation: the answer, with the \
proposal, shows in Moody's window, where they audition and apply it. Nothing here changes the song. Times are bars \
and beats; say places the same way. Do not invent measurements you were not given.";

/// The song the tools read and the comments they write.
pub trait Song {
    /// The session as the files are now: read again where they changed since.
    fn session(&mut self) -> Result<&mut Session, String>;
    /// Writes the comment lines the session wrote since.
    fn write(&mut self) -> Result<(), String>;
}

/// The server's state between messages.
pub struct Server {
    /// The client's name, from `initialize`: what its answers say they came via.
    client: String,
    /// The proposal `propose` made in each conversation, until `reply` takes it.
    proposals: HashMap<ConversationId, Proposal>,
}

impl Default for Server {
    fn default() -> Self {
        Self { client: "MCP".into(), proposals: HashMap::new() }
    }
}

/// Serves `input` until it ends: a JSON-RPC message a line, the answers to `output`, a line
/// each. What goes wrong with one message is that message's error, not the server's end.
pub fn serve(song: &mut dyn Song, input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut server = Server::default();
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(answer) = server.handle(song, &line) {
            writeln!(output, "{answer}")?;
            output.flush()?;
        }
    }
    Ok(())
}

impl Server {
    /// One message: the response to a request, none to a notification.
    pub fn handle(&mut self, song: &mut dyn Song, line: &str) -> Option<Value> {
        let message: Value = match serde_json::from_str(line) {
            Ok(m) => m,
            Err(e) => return Some(error(Value::Null, -32700, &format!("not JSON: {e}"))),
        };
        let id = message.get("id").cloned();
        let method = message["method"].as_str().unwrap_or_default();
        let params = &message["params"];
        // A notification (no id) is never answered; a response to us neither.
        let id = id?;
        if method.is_empty() {
            return Some(error(id, -32600, "a request names its method"));
        }
        let result = match method {
            "initialize" => Ok(self.initialize(params)),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": mcp_tools().iter().map(listed).collect::<Vec<_>>() })),
            "tools/call" => Ok(self.call(song, params)),
            other => Err(error(id.clone(), -32601, &format!("there is no method \"{other}\""))),
        };
        Some(match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(e) => e,
        })
    }

    fn initialize(&mut self, params: &Value) -> Value {
        if let Some(name) = params["clientInfo"]["name"].as_str().filter(|n| !n.trim().is_empty()) {
            self.client = name.trim().to_string();
        }
        let asked = params["protocolVersion"].as_str().unwrap_or_default();
        let version = VERSIONS.iter().find(|v| **v == asked).unwrap_or(&VERSIONS[0]);
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "moody", "version": env!("CARGO_PKG_VERSION") },
            "instructions": INSTRUCTIONS,
        })
    }

    /// A tool's call: what it said, or why it could not, as the tool's result.
    fn call(&mut self, song: &mut dyn Song, params: &Value) -> Value {
        let name = params["name"].as_str().unwrap_or_default().to_string();
        let input = match &params["arguments"] {
            Value::Null => json!({}),
            args => args.clone(),
        };
        let (text, failed) = match self.run(song, &name, &input) {
            Ok(text) => (text, false),
            Err(why) => (why, true),
        };
        json!({ "content": [{ "type": "text", "text": text }], "isError": failed })
    }

    fn run(&mut self, song: &mut dyn Song, name: &str, input: &Value) -> Result<String, String> {
        let session = song.session()?;
        let conversation = match input["conversation"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            Some(id) => Some(find_conversation(session, id)?),
            None => None,
        };
        let on = conversation.and_then(|id| session.comments().conversation(id)).map_or(Target::Song, |c| c.on.clone());
        match name {
            "conversations" => Ok(conversations(session, input["all"].as_bool().unwrap_or(false))),
            "reply" => {
                let id = conversation.ok_or("reply names the conversation it answers in")?;
                let text = input["text"].as_str().map(str::trim).unwrap_or_default();
                if text.is_empty() {
                    return Err("reply needs words".into());
                }
                let proposal = self.proposals.remove(&id);
                let says = proposal.as_ref().map(|p| p.says.clone());
                session.answer(id, text, &self.client, proposal).map_err(|e| e.to_string())?;
                song.write()?;
                Ok(match says {
                    Some(says) => format!("Answered, with the proposal \"{says}\" under it to audition and apply."),
                    None => "Answered.".into(),
                })
            }
            "propose" if conversation.is_none() => Err("propose names the conversation it is for".into()),
            _ => {
                let call = Call { id: String::new(), name: name.to_string(), input: input.clone() };
                match tools::run(session, &on, &call) {
                    Ran::Said(text) => Ok(text),
                    Ran::Failed(why) => Err(why),
                    Ran::Proposed(proposal, _) => {
                        let says = proposal.says.clone();
                        self.proposals.extend(conversation.map(|id| (id, proposal)));
                        Ok(format!(
                            "Proposed: {says}. It goes under your reply in this conversation (`reply`), where it can be \
                             auditioned and applied; another `propose` here takes its place."
                        ))
                    }
                }
            }
        }
    }
}

/// The tools given outside: the assistant's, where `analyse` and `propose` name the
/// conversation they are for, and `conversations` and `reply`.
pub fn mcp_tools() -> Vec<Tool> {
    let conversation = json!({ "type": "string", "description": "A conversation's id, from `conversations`" });
    let mut list = tools::tools();
    for tool in &mut list {
        match tool.name.as_str() {
            "analyse" => {
                tool.doc =
                    tool.doc.replace("of what the conversation is on", "of what the conversation named is on, or the song");
                tool.schema["properties"]["conversation"] = conversation.clone();
            }
            "propose" => {
                tool.doc = tool.doc.replace("the items the conversation is on", "the items the conversation named is on");
                tool.doc.push_str(" It goes under your `reply` in that conversation.");
                tool.schema["properties"]["conversation"] = conversation.clone();
                tool.schema["required"] = json!(["conversation", "action", "says"]);
            }
            _ => {}
        }
    }
    list.push(Tool {
        name: "conversations".into(),
        doc: "The song's open conversations, those waiting for Moody's answer first: each with its id, what it is on, \
              and its messages, oldest first."
            .into(),
        schema: json!({ "type": "object", "properties": {
            "all": { "type": "boolean", "description": "The resolved ones too" }
        } }),
    });
    list.push(Tool {
        name: "reply".into(),
        doc: "Answers in a conversation as Moody, briefly and plainly, with the proposal `propose` made there, if any. \
              It shows in Moody's window at once. Name a person with @ and their name only to call them."
            .into(),
        schema: json!({ "type": "object", "properties": {
            "conversation": conversation,
            "text": { "type": "string", "description": "The answer" }
        }, "required": ["conversation", "text"] }),
    });
    list
}

/// A tool as `tools/list` gives it.
fn listed(tool: &Tool) -> Value {
    json!({ "name": tool.name, "description": tool.doc, "inputSchema": tool.schema })
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// A conversation by its id.
fn find_conversation(session: &Session, id: &str) -> Result<ConversationId, String> {
    id.parse::<ConversationId>()
        .ok()
        .filter(|id| session.comments().conversation(*id).is_some())
        .ok_or_else(|| format!("there is no conversation \"{id}\": `conversations` lists them"))
}

/// The conversations as `conversations` says them: those whose last message names Moody
/// first, then the rest in the order of the song's list.
fn conversations(session: &Session, all: bool) -> String {
    let comments = session.comments();
    let waiting = |c: &&moody_model::Conversation| {
        c.messages.last().is_some_and(|m| m.by != ASSISTANT && named(&m.text).contains(&ASSISTANT))
    };
    let shown: Vec<_> = comments.conversations().iter().filter(|c| all || c.is_open()).collect();
    if shown.is_empty() {
        return if all { "There are no conversations." } else { "There are no open conversations." }.into();
    }
    let (first, rest): (Vec<_>, Vec<_>) = shown.into_iter().partition(waiting);
    let mut out = String::new();
    for c in first.iter().chain(&rest) {
        let state = match (c.is_open(), waiting(c)) {
            (false, _) => " (resolved)",
            (true, true) => " (waiting for Moody's answer)",
            (true, false) => "",
        };
        out.push_str(&format!("Conversation {}{state}, on {}:\n", c.id, crate::describe::what(session, &c.on)));
        for m in &c.messages {
            let who = comments.name(m.by).unwrap_or("someone");
            let via = m.via.as_deref().map(|v| format!(" (via {v})")).unwrap_or_default();
            out.push_str(&format!("  {who}{via}: {}\n", comments.plain(&m.text).trim()));
            if let Some(p) = &m.proposal {
                let done = if m.applied.is_some() { "applied" } else { "not applied yet" };
                out.push_str(&format!("    proposed: {} ({done})\n", p.says));
            }
        }
        out.push('\n');
    }
    out
}
