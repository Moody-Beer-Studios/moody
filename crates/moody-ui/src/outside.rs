//! An assistant outside, through `moody mcp` (O-5): while the window has a project with a
//! folder open, and its lock, it listens on 127.0.0.1 (`moody_assistant::relay`) and runs the
//! calls that come in with the same tools `moody mcp` would run on the files, on the song as
//! it is here: unsaved changes and all, a reply drawn at once, and `apply` one undo step,
//! said by Moody through the client. Who is connected is what *@Moody* says when this
//! window has no connection of its own.

use crate::app::App;
use eframe::egui;
use moody_assistant::mcp::{Song, Tools};
use moody_assistant::relay::Listener;
use moody_core::Session;
use moody_model::{ConversationId, EventId};
use std::collections::HashMap;

/// What the window keeps of the assistants outside.
#[derive(Default)]
pub(crate) struct Outside {
    listener: Option<Listener>,
    /// The tools' state of each link: the proposal each made, until it replies.
    tools: HashMap<u64, Tools>,
}

/// The song as `Tools` sees it from the window.
struct Window<'a>(&'a mut App);

impl Song for Window<'_> {
    fn session(&mut self) -> Result<&mut Session, String> {
        Ok(&mut self.0.session)
    }

    fn write(&mut self) -> Result<(), String> {
        self.0.write_comments();
        Ok(())
    }

    /// As *Apply* under it: its items selected and its action run as every action is.
    fn apply(&mut self, conversation: ConversationId, message: EventId, via: &str) -> Result<String, String> {
        let app = &mut *self.0;
        app.stop_audition();
        let says = app.session.proposal_of(conversation, message).map(|p| p.says).map_err(|e| e.to_string())?;
        app.message.clear();
        if !app.apply_proposal(conversation, message) {
            return Err(app.message.clone());
        }
        app.session.mark_applied_via(conversation, message, via);
        app.write_comments();
        app.message = format!("Applied by Moody via {via}: {says}");
        Ok(format!("Applied in Moody's window, as one undo step: {says}."))
    }
}

impl App {
    /// Each frame: listens while the project has a folder and this window its lock, and
    /// answers the calls that came in.
    pub(crate) fn tick_outside(&mut self, ctx: &egui::Context) {
        let door = self.store().filter(|_| self.holds_lock()).map(|s| s.door_file());
        let open = self.outside.listener.as_ref().map(|l| l.file().to_path_buf());
        if door != open {
            self.outside = Outside::default();
            if let Some(door) = door {
                match Listener::open(&door) {
                    Ok(listener) => {
                        let ctx = ctx.clone();
                        listener.set_waker(move || ctx.request_repaint());
                        self.outside.listener = Some(listener);
                    }
                    Err(e) => self.message = format!("moody mcp cannot reach this window: {e}"),
                }
            }
        }
        let Some(listener) = &self.outside.listener else { return };
        let asked = listener.take();
        let gone: Vec<u64> = self.outside.tools.keys().copied().filter(|link| !listener.connected(*link)).collect();
        for link in gone {
            self.outside.tools.remove(&link);
        }
        for asked in asked {
            let mut tools = self.outside.tools.remove(&asked.link).unwrap_or_else(|| Tools::new(&asked.client));
            tools.client = asked.client.clone();
            let (text, failed) = tools.call(&mut Window(self), &asked.name, &asked.input);
            self.outside.tools.insert(asked.link, tools);
            asked.answer(text, failed);
        }
        self.clear_answered_asks();
    }

    /// The clients connected through `moody mcp` now, by name.
    pub fn outside_clients(&self) -> Vec<String> {
        self.outside.listener.as_ref().map(Listener::clients).unwrap_or_default()
    }
}
