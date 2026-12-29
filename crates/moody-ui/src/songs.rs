//! Several songs open (`#projects`), each in a window of a Moody of its own: a window for
//! another song, going to one that is open, items copied from one to the next, and the sound,
//! which one of them has at a time. They share the folder `windows` beside `settings.json`
//! (`moody_core::sound`); where that cannot be, as on a page, a window is on its own.

use crate::app::App;
use crate::commands::{COPY_ITEMS, PASTE_ITEMS};
use eframe::egui;
use moody_core::clip::{Clipboard, ItemClip};
use moody_core::sound::{Answer, Doing, Look, Other, Wants, Window};
use moody_model::ItemId;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime};

/// Opens a window with the song at this path, or with a new idea.
pub type NewWindow = Box<dyn Fn(Option<&Path>) -> Result<(), String>>;

/// What was copied last, in the folder the windows share.
const CLIP: &str = "clipboard.json";
/// Between two looks at what the other windows do, seconds of the window's clock.
const LOOK: f64 = 0.2;
/// How long a window that does nothing with the sound is waited for, and one that stops first.
const ANSWERS: Duration = Duration::from_secs(1);
const STOPS: Duration = Duration::from_secs(5);
/// How often another window's change is looked for while this one sleeps.
const STIRS: Duration = Duration::from_millis(100);

pub(crate) struct Songs {
    dir: PathBuf,
    window: Option<Window>,
    pub new_window: Option<NewWindow>,
    /// Start with a new idea, whatever the settings start with: a new window.
    pub start_empty: bool,
    /// This window has the sound, and its engine the devices.
    pub here: bool,
    look: Look,
    looked: f64,
    /// It came to the front and has not had the sound since.
    wanting: bool,
    in_front: bool,
    told: Doing,
    named: (String, Option<PathBuf>),
    /// Since when the other window has been asked, and the command that waits for the sound.
    asked: Option<Instant>,
    then: Option<&'static str>,
    /// The clipboard's file as it was last read, and whether it holds items.
    clip: Option<(SystemTime, u64)>,
    items: bool,
    /// The devices opening are not said: the sound goes to and fro as windows are gone to.
    pub quiet: bool,
    /// Set by the thread that watches the folder while other windows are open.
    stirred: Option<Arc<AtomicBool>>,
    /// The song asked for is open in another window: this one is not needed.
    pub close: bool,
}

impl Songs {
    pub fn new(machine: &Path, new_window: Option<NewWindow>, start_empty: bool) -> Self {
        let dir = machine.with_file_name("windows");
        let window = Window::join(&dir, "").map_err(|e| log::info!("this window is on its own: {e}")).ok();
        let look = window.as_ref().and_then(|w| w.look().ok()).unwrap_or_default();
        if look.others.is_empty() {
            // What was copied before Moody was last quit may play files that have gone since.
            let _ = std::fs::remove_file(dir.join(CLIP));
        }
        Songs {
            dir,
            // Alone, nobody else can have the sound.
            here: window.is_none(),
            window,
            new_window,
            start_empty,
            look,
            looked: f64::NEG_INFINITY,
            wanting: true,
            in_front: true,
            told: Doing::Idle,
            named: Default::default(),
            asked: None,
            then: None,
            clip: None,
            items: false,
            quiet: false,
            stirred: None,
            close: false,
        }
    }

    /// The other windows that are open.
    pub fn others(&self) -> &[Other] {
        &self.look.others
    }

    /// The window closes: the sound goes to the next.
    pub fn leave(&mut self) {
        self.window = None;
    }

    fn look(&mut self) {
        if let Some(Ok(look)) = self.window.as_ref().map(Window::look) {
            // Said once by the file: kept until it is done.
            self.look = Look { front: look.front || self.look.front, ..look };
        }
    }

    fn clip_file(&self) -> PathBuf {
        self.dir.join(CLIP)
    }

    fn clip_stamp(&self) -> Option<(SystemTime, u64)> {
        let file = std::fs::metadata(self.clip_file()).ok()?;
        Some((file.modified().ok()?, file.len()))
    }

    /// While other windows are open, a thread sees what they write, so that one that sleeps
    /// lets go of the sound at once and not at its next tick.
    fn watch(&mut self, ctx: &egui::Context) {
        if self.look.others.is_empty() {
            self.stirred = None;
        } else if self.stirred.is_none() {
            let stirred = Arc::new(AtomicBool::new(false));
            let (mine, ctx, file) = (Arc::downgrade(&stirred), ctx.clone(), self.dir.join("sound.json"));
            let changed = move || std::fs::metadata(&file).and_then(|m| m.modified()).ok();
            let watch = move || {
                let mut seen = changed();
                while let Some(stirred) = mine.upgrade() {
                    let now = changed();
                    if now != seen {
                        seen = now;
                        stirred.store(true, Relaxed);
                        ctx.request_repaint();
                    }
                    drop(stirred);
                    std::thread::sleep(STIRS);
                }
            };
            let _ = std::thread::Builder::new().name("moody-windows".into()).spawn(watch);
            self.stirred = Some(stirred);
        }
    }
}

/// A song as it is named in a message.
fn called(song: &str) -> String {
    if song.is_empty() { "the new idea".into() } else { format!("“{song}”") }
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

// Windows and the songs in them.
impl App {
    /// `window.new`: a window with a new idea, or with the song at `path`.
    pub(crate) fn new_window(&mut self, args: &Value) {
        let path = args["path"].as_str().unwrap_or_default().trim();
        let path = (!path.is_empty()).then(|| Path::new(path));
        if let Some(path) = path {
            if self.store().is_some_and(|store| crate::projects::same(store.dir(), path)) {
                return self.message = "it is the song in this window".into();
            }
            if self.go_to_open(path) {
                return;
            }
            if !moody_core::Store::is_project(path) {
                return self.message = format!("{} holds no project", path.display());
            }
        }
        let Some(start) = &self.songs.new_window else {
            return self.message = "there is one window here".into();
        };
        self.message = match start(path) {
            Ok(()) => match path.and_then(Path::file_name) {
                Some(name) => format!("Opening “{}” in a window of its own", name.to_string_lossy()),
                None => "Opening a new window".into(),
            },
            Err(e) => format!("cannot open another window: {e}"),
        };
    }

    /// How another window is opened, for a test that opens none.
    pub fn open_windows_with(&mut self, open: NewWindow) {
        self.songs.new_window = Some(open);
    }

    /// The window that has the song in `dir` open, if another has.
    pub(crate) fn open_elsewhere(&mut self, dir: &Path) -> Option<Other> {
        self.songs.look();
        let dir = if dir.is_dir() { dir } else { dir.parent()? };
        self.songs.others().iter().find(|o| o.folder.as_deref().is_some_and(|f| crate::projects::same(f, dir))).cloned()
    }

    /// Goes to the window that has the song at `path` open; whether there is one.
    pub(crate) fn go_to_open(&mut self, path: &Path) -> bool {
        let Some(other) = self.open_elsewhere(path) else { return false };
        self.go_to_window(&other);
        self.message = format!("{} is open already, in the window that came to the front", capital(&called(&other.song)));
        true
    }

    fn go_to_window(&mut self, other: &Other) {
        if let Some(window) = &self.songs.window {
            let _ = window.bring(&other.id);
        }
        // On a Mac only the app in front can hand the front to another.
        if self.finder
            && let Some(process) = other.process()
        {
            moody_plugins::hand_front_to(process);
        }
    }

    /// A press on the chip: to the window that has the sound.
    pub(crate) fn go_to_sound(&mut self) {
        let holder = self.songs.window.as_ref().and_then(|w| w.holder().ok().flatten());
        let other = holder.and_then(|id| self.songs.others().iter().find(|o| o.id == id).cloned());
        if let Some(other) = other {
            self.go_to_window(&other);
        }
    }

    /// What the chip says while another window plays or records: the song, and whether it records.
    pub(crate) fn sound_elsewhere(&self) -> Option<(String, bool)> {
        let holder = self.songs.look.elsewhere.as_ref().filter(|h| h.doing != Doing::Idle)?;
        let song = if holder.song.is_empty() { "The new idea" } else { &holder.song };
        Some((song.to_string(), holder.doing == Doing::Recording))
    }

    /// The song that has the sound while this window has not, for the status line.
    pub(crate) fn sound_is_with(&self) -> Option<String> {
        let holder = self.songs.look.elsewhere.as_ref().filter(|_| self.audio && !self.songs.here)?;
        Some(called(&holder.song))
    }

    /// Whether this window has the audio devices and the controllers: with audio on, one of
    /// the open windows has.
    pub fn has_sound(&self) -> bool {
        self.audio && self.songs.here
    }

    /// How many other windows of Moody are open now.
    pub(crate) fn window_count(&mut self) -> usize {
        self.songs.look();
        self.songs.others().len()
    }
}

// The sound.
impl App {
    /// The first frame: the sound is this window's, unless another plays or has still to let go.
    pub(crate) fn first_sound(&mut self) {
        let wants = self.songs.window.as_ref().map(|w| w.wants(Wants::Front));
        match wants {
            Some(Ok(Answer::Soon(_))) => self.songs.asked = Some(Instant::now()),
            Some(Ok(Answer::No(_))) => {}
            _ => self.gain_sound(),
        }
    }

    /// Asks for the sound to play or record with: true when it is this window's now. If not
    /// it says why, or the command `then` runs once the other window has stopped.
    pub(crate) fn sound_for(&mut self, why: Wants, then: Option<&'static str>) -> bool {
        if !self.audio {
            return true;
        }
        let doing = if why == Wants::Record { Doing::Recording } else { Doing::Playing };
        let Some(window) = &self.songs.window else { return true };
        if self.songs.here {
            // A file that cannot be written now is no reason for silence.
            if window.doing(doing).unwrap_or(true) {
                self.songs.told = doing;
                return true;
            }
            // It was promised to another, a moment ago.
            self.lose_sound();
        }
        let Some(window) = &self.songs.window else { return true };
        match window.wants(why) {
            Ok(Answer::Yes) => {
                let _ = window.doing(doing);
                self.gain_sound();
                self.songs.told = doing;
                true
            }
            Ok(Answer::Soon(_)) => {
                (self.songs.asked, self.songs.then) = (Some(Instant::now()), then);
                if then.is_none() {
                    self.message = "the sound comes over from the other window: try again".into();
                }
                false
            }
            Ok(Answer::No(holder)) => {
                self.message = format!("{} is recording: stop it there first", capital(&called(&holder.song)));
                false
            }
            Err(_) => true,
        }
    }

    fn gain_sound(&mut self) {
        self.songs.here = true;
        self.songs.wanting = false;
        self.songs.asked = None;
        if self.audio {
            match self.engine.take_up() {
                Ok(event) => self.note(&event),
                Err(e) => self.message = format!("no audio output: {e}"),
            }
        }
    }

    /// Closes the devices and the ports, and lets the window that asked have them.
    fn lose_sound(&mut self) {
        self.hear_mix(false);
        if self.playing || self.recording() {
            self.stop(self.settings.text("stop_returns") != "off");
        }
        self.engine.give_up();
        self.songs.quiet = true;
        self.forget_voice();
        self.input_wanted = false;
        self.songs.here = false;
        self.songs.told = Doing::Idle;
        if let Some(window) = &self.songs.window {
            let _ = window.let_go();
        }
    }

    fn doing(&self) -> Doing {
        if self.recording() || self.mixer.pad_recording.is_some() || self.measuring.is_some() {
            Doing::Recording
        } else if self.playing || self.reference_runs() {
            Doing::Playing
        } else {
            Doing::Idle
        }
    }

    /// Once a frame: what the other windows are told of this one, and what they want of it.
    pub(crate) fn tick_songs(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.songs.close) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // Not before the song asked for is open, and its folder known.
        if self.frames < 2 {
            return;
        }
        let named = self.project_place().map_or_else(Default::default, |(name, dir)| (name, Some(dir)));
        let doing = self.doing();
        let now = ctx.input(|i| i.time);
        let songs = &mut self.songs;
        let Some(window) = &mut songs.window else { return };
        if named != songs.named && window.renamed(&named.0, named.1.as_deref()).is_ok() {
            songs.named = named;
        }
        if songs.here && doing != songs.told && window.doing(doing).is_ok() {
            songs.told = doing;
        }
        let came = self.in_front && !songs.in_front;
        songs.in_front = self.in_front;
        // Also while it still has it: another, gone to and left again, may have asked meanwhile.
        songs.wanting = self.in_front && (songs.wanting || came);
        let stirred = songs.stirred.as_ref().is_some_and(|s| s.swap(false, Relaxed));
        if songs.asked.is_some() {
            ctx.request_repaint_after(Duration::from_millis(30));
        } else if !came && !stirred && now - songs.looked < LOOK {
            return;
        }
        songs.looked = now;
        songs.look();
        songs.watch(ctx);
        if std::mem::take(&mut songs.look.front) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        self.read_clipboard();
        if self.audio {
            self.follow_sound();
        }
    }

    fn follow_sound(&mut self) {
        let Look { has, elsewhere, asked, .. } = self.songs.look.clone();
        if self.songs.here {
            // A freeze or a render with this engine's plug-ins, a measurement and a take end first.
            let busy = self.doing() == Doing::Recording || self.render_borrows();
            if let Some(song) = asked.filter(|_| has && !busy) {
                let played = self.playing || self.reference_runs();
                self.lose_sound();
                if played {
                    self.message = format!("Stopped: {} plays now", called(&song));
                }
            } else if !has && !busy {
                // It was taken while this window was held up, or nobody is said to have it.
                match self.songs.window.as_ref().map(|w| w.wants(Wants::Front)) {
                    Some(Ok(Answer::Soon(_) | Answer::No(_))) => self.lose_sound(),
                    _ => self.songs.told = Doing::Idle,
                }
            }
            return;
        }
        if has {
            return self.sound_came();
        }
        let Some(window) = &self.songs.window else { return };
        if let Some(since) = self.songs.asked {
            if since.elapsed() >= ANSWERS && window.take().unwrap_or(false) {
                self.sound_came();
            } else if since.elapsed() >= STOPS {
                self.songs.asked = None;
                if self.songs.then.take().is_some() {
                    let song = elsewhere.map(|h| called(&h.song)).unwrap_or_default();
                    self.message = format!("cannot play here: {song} does not stop");
                }
            }
        } else if self.songs.wanting || elsewhere.is_none() {
            match window.wants(Wants::Front) {
                Ok(Answer::Yes) => self.sound_came(),
                Ok(Answer::Soon(_)) => self.songs.asked = Some(Instant::now()),
                _ => {}
            }
        }
    }

    /// The other window has let go: the devices are opened, and what waited for them begins.
    fn sound_came(&mut self) {
        self.gain_sound();
        if let Some(then) = self.songs.then.take() {
            self.run_command(then, Value::Null);
        }
    }
}

// The clipboard.
impl App {
    /// What was copied last in another window is what this one pastes.
    pub(crate) fn read_clipboard(&mut self) {
        let stamp = self.songs.clip_stamp();
        if stamp == self.songs.clip {
            return;
        }
        self.songs.clip = stamp;
        let clip = stamp.and_then(|_| Clipboard::read(&self.songs.clip_file()));
        self.songs.items = matches!(clip, Some(Clipboard::Items(_)));
        if let Some(clip) = clip {
            self.session.take_clip(&clip);
        }
    }

    /// Whether items were copied last, here or in another window.
    pub(crate) fn has_items_to_paste(&self) -> bool {
        self.songs.items
    }

    /// After `id` ran here: what it copied, for the other windows too. Time stays in its song.
    pub(crate) fn share_copied(&mut self, id: &str) {
        let clip = match id {
            "note.copy" | "note.cut" | "control.copy" | "control.cut" => {
                match (self.session.note_clip(), self.session.control_clip()) {
                    (Some(notes), _) => Some(Clipboard::Notes(notes.to_vec())),
                    (_, Some(controls)) => Some(Clipboard::Controls(controls.to_vec())),
                    _ => return,
                }
            }
            "range.copy" | "range.cut" => None,
            _ => return,
        };
        let file = self.songs.clip_file();
        // Best effort: this window has it either way.
        let _ = match clip {
            Some(clip) => clip.write(&file),
            None => std::fs::remove_file(&file),
        };
        (self.songs.clip, self.songs.items) = (self.songs.clip_stamp(), false);
    }

    /// ⌘C and ⌘V are of time where a range is drawn or was copied last, else of items.
    pub(crate) fn copies_items(&mut self, id: &str) -> Option<&'static str> {
        match id {
            "range.copy" if self.session.view().range.is_none() && !self.session.view().selection.items.is_empty() => {
                Some(COPY_ITEMS)
            }
            "range.paste" if self.songs.items => Some(PASTE_ITEMS),
            _ => None,
        }
    }

    /// `item.copy`: the selected items, for this song and any other.
    pub(crate) fn copy_items(&mut self) {
        let chosen = &self.session.view().selection.items;
        let Some(clip) = ItemClip::of(self.session.project(), self.store(), chosen) else {
            return self.message = "select items to copy".into();
        };
        let says = self.called_items(chosen);
        let clip = Clipboard::Items(clip);
        if let Err(e) = clip.write(&self.songs.clip_file()) {
            return self.message = format!("cannot copy: {e}");
        }
        self.session.take_clip(&clip);
        (self.songs.clip, self.songs.items) = (self.songs.clip_stamp(), true);
        // The system sends ⌘V to a window only when its own clipboard holds something.
        if let Some(ctx) = &self.projects.ctx {
            ctx.copy_text(says.clone());
        }
        self.message = format!("Copied {says}");
    }

    /// `item.paste`: the items copied last, at the playhead, from the selected track down.
    pub(crate) fn paste_items(&mut self) {
        self.read_clipboard();
        let Some(Clipboard::Items(clip)) = Clipboard::read(&self.songs.clip_file()) else {
            return self.message = "no items have been copied".into();
        };
        if self.recording() {
            return self.message = "stop the recording first".into();
        }
        self.session.commit_preview();
        if clip.has_audio() {
            if let Some(why) = self.read_only() {
                return self.message = why;
            }
            // A new idea gets its folder: the recordings go there.
            if self.ensure_store().is_none() {
                return;
            }
        }
        let had: std::collections::HashSet<_> = self.session.project().sources.iter().map(|s| s.id).collect();
        let (store, at) = (self.store().cloned(), self.cursor());
        let pasted = match clip.paste(&mut self.session, store.as_ref(), at) {
            Ok(pasted) => pasted,
            Err(e) => return self.message = format!("cannot paste: {e}"),
        };
        let new: Vec<_> = self.session.project().sources.iter().filter(|s| !had.contains(&s.id)).cloned().collect();
        let brought = match new.len() {
            0 => "",
            1 => ", its recording with it",
            _ => ", their recordings with them",
        };
        if let Some(store) = &store {
            for source in new {
                self.loader.load(source.id, store.resolve(&source.path), source.hash, Some(store.dir()));
            }
        }
        let on: std::collections::BTreeSet<_> =
            pasted.iter().filter_map(|id| Some(self.session.project().item(*id)?.track.props.name.clone())).collect();
        let on = if on.len() == 1 { on.into_iter().next().unwrap_or_default() } else { format!("{} tracks", on.len()) };
        self.message = format!("Pasted {} on {on}{brought}", self.called_items(&pasted.into_iter().collect()));
    }

    /// Items in a message: one by its name.
    fn called_items(&self, ids: &std::collections::BTreeSet<ItemId>) -> String {
        match ids.first().filter(|_| ids.len() == 1).and_then(|id| self.session.project().item(*id)) {
            Some(one) => format!("“{}”", self.item_name(one.item)),
            None => format!("{} items", ids.len()),
        }
    }
}
