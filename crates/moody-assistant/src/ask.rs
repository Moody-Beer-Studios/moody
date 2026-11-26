//! Asking: what the assistant is told about itself, and the first message of a request,
//! the conversation and what it is on.

use crate::connection::Format;
use crate::wire::Chat;

/// What the assistant is, said once at the top of every request.
pub const SYSTEM: &str = "You are Moody, the assistant inside Moody, a digital audio workstation. \
Musicians name you (@Moody) in a comment on part of their song: an item, a track, a section, \
a bar or a stretch of bars. You answer in that conversation, briefly and plainly, as a \
knowledgeable bandmate or engineer would: say what you hear in the analysis and what you \
would do about it. You are given text, never audio: a description of what the conversation \
is on and an analysis of it (loudness by bar, the hits and how far each is from the grid, \
sung notes and how many cents each is off, MIDI notes). Times are bars and beats; say \
places the same way. When tools are offered, `describe` and `analyse` give more of the \
song, `actions` lists what Moody can do, and `propose` puts one change under your answer \
for them to audition and apply: propose at most one, only when a change would help, and \
say in your answer what it does. Do not invent measurements you were not given. Write plain sentences, \
no Markdown headings or tables; a short list is fine. Name a person with @ and their name \
only when you mean to call them.";

/// One message of a conversation, as the request gives it.
pub struct Said {
    pub who: String,
    pub text: String,
    pub assistant: bool,
}

/// A request for an answer in a conversation: the description of what it is on, then the
/// messages, the last of which named the assistant.
pub fn chat(format: Format, described: &str, messages: &[Said]) -> Chat {
    let mut chat = Chat::new(format, SYSTEM);
    let mut text = String::new();
    text.push_str(described.trim_end());
    text.push_str("\n\nThe conversation so far, oldest first:\n");
    for m in messages {
        let who = if m.assistant { "You (Moody)".to_string() } else { m.who.clone() };
        text.push_str(&format!("\n{who}: {}\n", m.text.trim()));
    }
    text.push_str("\nAnswer the last message.");
    chat.user(&text);
    chat
}
