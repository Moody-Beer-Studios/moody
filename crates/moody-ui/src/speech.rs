//! Writing out what is said: the system's own speech recognition, on this computer, for the
//! sentences after "Moody" (`spoken.rs`). Only the Mac has one Moody can use; elsewhere the
//! fixed list of voice commands (`voice.rs`) is all that is understood.

#[cfg(target_os = "macos")]
mod mac;

/// Whether it can be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Able {
    Yes,
    /// The system has to ask the user first.
    NotAsked,
    /// Why not, and what would change that.
    No(String),
}

/// What is written out so far of a sentence.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Written {
    pub text: String,
    /// Nothing more comes.
    pub done: bool,
    /// Why it stopped, when it did for a reason of its own.
    pub error: Option<String>,
}

/// Something that writes out speech, a sentence at a time. In the tests a stand-in is.
pub trait Dictation {
    fn able(&self) -> Able;
    /// Has the system ask the user, whose answer `able` tells later.
    fn ask(&mut self);
    /// Begins a sentence, of mono sound at `rate`, in which `names` are likely to be said.
    fn begin(&mut self, rate: f64, names: &[String]);
    fn push(&mut self, sound: &[f32]);
    /// No more sound comes: `written` is done soon after.
    fn end(&mut self);
    /// Lets go of the sentence.
    fn cancel(&mut self);
    /// The sentence so far, all of it, when that changed since the last call.
    fn written(&mut self) -> Option<Written>;
}

/// The system's own, where there is one. Frames are asked for of `ctx` when something is written.
pub(crate) fn of_the_system(ctx: &eframe::egui::Context) -> Option<Box<dyn Dictation>> {
    #[cfg(target_os = "macos")]
    return Some(Box::new(mac::Mac::new(ctx.clone())));
    #[cfg(not(target_os = "macos"))]
    {
        let _ = ctx;
        None
    }
}
