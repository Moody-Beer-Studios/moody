//! Which window has the sound (`#projects`): with several songs open, each in a Moody of its
//! own, one of them has the audio device, the inputs and the controllers. They go to the window
//! you go to, unless the one that has them plays or records; Play elsewhere stops one that
//! plays; and during a take nothing takes them away.
//!
//! The windows agree through a folder they share: `sound.json` says who has it and who has
//! asked for it, and is locked while it is read and changed. Each window also holds a lock on a
//! file of its own as long as it lives, which the system lets go of when it crashes: so one
//! that is gone is known at once, without asking after process numbers, which are used again.

use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{SystemTime, UNIX_EPOCH};

/// What the window that has the sound does with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Doing {
    #[default]
    Idle,
    Playing,
    Recording,
}

/// Why a window wants the sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wants {
    /// It came to the front.
    Front,
    Play,
    Record,
}

/// Another window that has the sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    pub song: String,
    pub doing: Doing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// This window has it.
    Yes,
    /// The other was asked, and lets go once it has stopped and closed its device: look at
    /// `Window::has` until then.
    Soon(Holder),
    /// It stays where it is.
    No(Holder),
}

/// This window's part in it. Dropping it lets go of the sound.
#[derive(Debug)]
pub struct Window {
    dir: PathBuf,
    id: String,
    song: String,
    /// Locked as long as the window lives.
    _alive: File,
}

#[derive(Clone, Debug, PartialEq)]
struct Who {
    id: String,
    song: String,
}

/// What `sound.json` says. One that cannot be read says nobody has it.
#[derive(Debug, Default, PartialEq)]
struct State {
    has: Option<Who>,
    doing: Doing,
    asked: Option<Who>,
}

impl State {
    fn parse(text: &str) -> State {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let who = |key: &str| {
            let text = |of: &str| Some(v.get(key)?.get(of)?.as_str()?.to_string());
            Some(Who { id: text("window")?, song: text("song")? })
        };
        let doing = match v.get("doing").and_then(Value::as_str) {
            Some("playing") => Doing::Playing,
            Some("recording") => Doing::Recording,
            _ => Doing::Idle,
        };
        State { has: who("has"), doing, asked: who("asked") }
    }

    fn text(&self) -> String {
        let who = |w: &Option<Who>| w.as_ref().map(|w| json!({ "window": w.id, "song": w.song }));
        let doing = match self.doing {
            Doing::Idle => "idle",
            Doing::Playing => "playing",
            Doing::Recording => "recording",
        };
        json!({ "has": who(&self.has), "doing": doing, "asked": who(&self.asked) }).to_string()
    }

    fn holder(&self) -> Option<Holder> {
        self.has.as_ref().map(|w| Holder { song: w.song.clone(), doing: self.doing })
    }

    fn gives_to(&mut self, who: Option<Who>) {
        *self = State { has: who, ..State::default() };
    }
}

impl Window {
    /// Joins the windows that share `dir`. It fails where files cannot be locked, as on a page
    /// on the web: there is one window there, and it has the sound.
    pub fn join(dir: &Path, song: &str) -> io::Result<Window> {
        static WINDOWS: AtomicUsize = AtomicUsize::new(0);
        fs::create_dir_all(dir)?;
        let since = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let id = format!("{}-{since}-{}", moody_model::system::process_id(), WINDOWS.fetch_add(1, Relaxed));
        let alive = File::create(alive_file(dir, &id))?;
        alive.lock()?;
        Ok(Window { dir: dir.to_path_buf(), id, song: song.to_string(), _alive: alive })
    }

    /// Asks for the sound.
    pub fn wants(&self, why: Wants) -> io::Result<Answer> {
        self.change(|state| {
            let Some(holder) = state.holder().filter(|_| !self.is(&state.has)) else {
                // Ours already: another's asking for it stands, and `doing` answers it.
                if state.has.is_none() {
                    state.gives_to(Some(self.who()));
                }
                return Answer::Yes;
            };
            match (holder.doing, why) {
                (Doing::Recording, _) | (Doing::Playing, Wants::Front) => Answer::No(holder),
                _ => {
                    state.asked = Some(self.who());
                    Answer::Soon(holder)
                }
            }
        })
    }

    /// Whether this window has the sound now.
    pub fn has(&self) -> io::Result<bool> {
        self.change(|state| self.is(&state.has))
    }

    /// The other window that has the sound, if one has.
    pub fn elsewhere(&self) -> io::Result<Option<Holder>> {
        self.change(|state| state.holder().filter(|_| !self.is(&state.has)))
    }

    /// Whether another window waits for the sound this one has: stop, close the device, then
    /// `let_go`.
    pub fn asked(&self) -> io::Result<bool> {
        self.change(|state| self.is(&state.has) && state.asked.is_some())
    }

    /// Says what this window does with the sound, before it does it. False when it may not
    /// begin: it does not have the sound, or another waits for it, which is then let through
    /// rather than caught in a take it asked before.
    pub fn doing(&self, doing: Doing) -> io::Result<bool> {
        self.change(|state| {
            let may = self.is(&state.has) && (doing == Doing::Idle || state.doing != Doing::Idle || state.asked.is_none());
            if may {
                state.doing = doing;
                // A take that began while it played: what was asked is taken back.
                state.asked = state.asked.take().filter(|_| doing != Doing::Recording);
            }
            may
        })
    }

    /// Lets go of the sound: it goes to the window that asked for it, if one did.
    pub fn let_go(&self) -> io::Result<()> {
        self.change(|state| {
            state.asked = state.asked.take().filter(|w| w.id != self.id);
            if self.is(&state.has) {
                let next = state.asked.take();
                state.gives_to(next);
            }
        })
    }

    /// The song in this window has another name now, or is another song.
    pub fn renamed(&mut self, song: &str) -> io::Result<()> {
        self.song = song.to_string();
        self.change(|state| {
            for who in [&mut state.has, &mut state.asked].into_iter().flatten().filter(|w| w.id == self.id) {
                who.song = self.song.clone();
            }
        })
    }

    fn who(&self) -> Who {
        Who { id: self.id.clone(), song: self.song.clone() }
    }

    fn is(&self, who: &Option<Who>) -> bool {
        who.as_ref().is_some_and(|w| w.id == self.id)
    }

    /// Reads the state, without the windows that are gone, lets `f` change it and writes it,
    /// with no other window in between.
    fn change<T>(&self, f: impl FnOnce(&mut State) -> T) -> io::Result<T> {
        let path = self.dir.join("sound.json");
        let mut file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
        file.lock()?;
        let mut text = String::new();
        // Not text: written by nobody, so nobody has it.
        if file.read_to_string(&mut text).is_err() {
            text.clear();
        }
        let mut state = State::parse(&text);
        state.asked = state.asked.take().filter(|w| self.lives(w));
        if state.has.as_ref().is_some_and(|w| !self.lives(w)) {
            let next = state.asked.take();
            state.gives_to(next);
        }
        let out = f(&mut state);
        let now = state.text();
        if now != text {
            file.set_len(0)?;
            file.rewind()?;
            file.write_all(now.as_bytes())?;
        }
        Ok(out)
        // Closing the file lets go of its lock.
    }

    fn lives(&self, who: &Who) -> bool {
        if who.id == self.id {
            return true;
        }
        let path = alive_file(&self.dir, &who.id);
        let Ok(file) = File::open(&path) else { return false };
        match file.try_lock() {
            Err(TryLockError::WouldBlock) => true,
            // Nobody holds it: that window crashed, and its file can go.
            _ => {
                let _ = fs::remove_file(path);
                false
            }
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        let _ = self.let_go();
        let _ = fs::remove_file(alive_file(&self.dir, &self.id));
    }
}

fn alive_file(dir: &Path, id: &str) -> PathBuf {
    // Only a name: what `sound.json` holds never leads out of the folder.
    dir.join(format!("window-{}", id.replace(['/', '\\', ':'], "-")))
}
