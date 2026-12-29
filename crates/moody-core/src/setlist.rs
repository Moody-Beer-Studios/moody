//! A setlist on disk (#425): the file, the projects it names, and the folder beside it with what
//! was prepared of each song.
//!
//! ```text
//! Friday.moodyset
//! Friday prepared/
//! └─ <the song's id>/   prepared.json and the sound of each output
//! ```
//!
//! The folder is all a show needs: a project that is gone or was changed still plays as it was
//! prepared.

use crate::store::{Store, StoreError, io};
use crate::{Journal, bring};
use moody_model::setlist::{Prepared, SETLIST_FORMAT, SetSong, Setlist, Show};
use moody_model::{Project, SetSongId, Track};
use std::fs;
use std::path::{Path, PathBuf};

pub const EXTENSION: &str = "moodyset";

/// What was prepared of a song, in its folder.
const PREPARED: &str = "prepared.json";

/// How a song of the setlist stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Standing {
    /// Prepared, and the project is as it was then.
    Ready,
    /// Prepared, and the project was changed since.
    Changed,
    /// Its project is there and it was not prepared.
    New,
    /// Its project cannot be played, and why; whether it was prepared, and so plays all the same.
    Gone { why: String, prepared: bool },
}

impl Standing {
    /// Whether the show can play it.
    pub fn plays(&self) -> bool {
        !matches!(self, Standing::New | Standing::Gone { prepared: false, .. })
    }
}

/// A setlist's file.
#[derive(Clone, Debug, PartialEq)]
pub struct SetFile {
    path: PathBuf,
}

impl SetFile {
    /// The setlist at `path`, which need not be there yet; its folder must.
    pub fn at(path: &Path) -> Result<SetFile, StoreError> {
        let dir = crate::canonical_parent(path).map_err(io(path))?;
        let mut path = dir.join(path.file_name().ok_or_else(|| StoreError("a setlist needs a name".into()))?);
        if path.extension().is_none_or(|e| e != EXTENSION) {
            path.as_mut_os_string().push(format!(".{EXTENSION}"));
        }
        Ok(SetFile { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn name(&self) -> String {
        self.path.file_stem().unwrap_or_default().to_string_lossy().to_string()
    }

    fn dir(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("."))
    }

    pub fn read(&self) -> Result<Setlist, StoreError> {
        let text = fs::read_to_string(&self.path).map_err(io(&self.path))?;
        Setlist::from_json(&text).map_err(|e| StoreError(format!("{}: {e}", self.path.display())))
    }

    /// Writes it in one step, so that a crash leaves the old one or the new one.
    pub fn write(&self, set: &Setlist) -> Result<(), StoreError> {
        let scratch = self.path.with_added_extension("tmp");
        fs::write(&scratch, set.to_json()).map_err(io(&scratch))?;
        fs::rename(&scratch, &self.path).map_err(io(&self.path))
    }

    /// The song of the project at `path`, as this setlist names it.
    pub fn song(&self, path: &Path) -> Result<SetSong, StoreError> {
        let (store, _) = Store::read(path)?;
        Ok(SetSong::new(crate::store::source_path(self.dir(), store.dir()), store.name()))
    }

    /// The project of `song`, as it would open: with what is in its journal. Where it is no longer
    /// where it was, one of its name beside the setlist is taken: a show carried over
    /// to another computer. Nothing is written.
    pub fn open(&self, song: &SetSong) -> Result<(Store, Project), String> {
        let named = self.dir().join(&song.project);
        let beside = song.project.rsplit(['/', '\\']).next().map(|name| self.dir().join(name));
        let there = std::iter::once(named.clone()).chain(beside).find(|dir| Store::is_project(dir));
        let Some(dir) = there else { return Err(format!("there is no project at {}", named.display())) };
        let (store, mut project) = Store::read(&dir).map_err(|e| e.to_string())?;
        Journal::recover(&store, &mut project).map_err(|e| e.to_string())?;
        if let Some(id) = song.arrangement
            && project.props.arrangements.iter().all(|a| a.id != id)
        {
            return Err(format!("the arrangement it plays is no longer in “{}”", store.name()));
        }
        Ok((store, project))
    }

    /// The folder with what was prepared of a song.
    pub fn prepared_dir(&self, song: SetSongId) -> PathBuf {
        self.dir().join(format!("{} prepared", self.name())).join(song.to_string())
    }

    /// What was prepared of a song: none when nothing was, or when a file of it is gone.
    pub fn prepared(&self, song: SetSongId) -> Option<Prepared> {
        let dir = self.prepared_dir(song);
        let prepared: Prepared = serde_json::from_str(&fs::read_to_string(dir.join(PREPARED)).ok()?).ok()?;
        let whole = prepared.audio.iter().all(|a| dir.join(&a.file).is_file());
        (prepared.format == SETLIST_FORMAT && whole).then_some(prepared)
    }

    /// Takes in a song that was prepared into the folder `from`, in place of what was there. Until
    /// then the old one plays. Its files get their hashes here.
    pub fn take_in(&self, song: SetSongId, mut prepared: Prepared, from: &Path) -> Result<Prepared, StoreError> {
        for audio in &mut prepared.audio {
            let file = from.join(&audio.file);
            audio.hash = moody_analysis::content_hash(&file).map_err(io(&file))?;
        }
        let text = serde_json::to_string_pretty(&prepared).expect("a prepared song is plain data");
        fs::write(from.join(PREPARED), text).map_err(io(from))?;
        let to = self.prepared_dir(song);
        if to.exists() {
            fs::remove_dir_all(&to).map_err(io(&to))?;
        }
        fs::rename(from, &to).map_err(io(&to))?;
        Ok(prepared)
    }

    pub fn standing(&self, song: &SetSong) -> Standing {
        let prepared = self.prepared(song.id);
        match (self.open(song), prepared) {
            (Err(why), prepared) => Standing::Gone { why, prepared: prepared.is_some() },
            (Ok(_), None) => Standing::New,
            (Ok((_, project)), Some(prepared)) if prepared.key == key(&project, song) => Standing::Ready,
            (Ok(_), Some(_)) => Standing::Changed,
        }
    }

    /// The show as it can be played now; the names of the songs that keep it from that otherwise.
    pub fn show(&self, set: &Setlist) -> Result<Show, String> {
        let mut songs = Vec::new();
        let mut lacking = Vec::new();
        for song in &set.songs {
            match self.prepared(song.id) {
                Some(prepared) => songs.push((song.clone(), prepared)),
                None => lacking.push(format!("“{}”", song.name)),
            }
        }
        if !lacking.is_empty() {
            return Err(format!("not prepared: {}", lacking.join(", ")));
        }
        Show::lay(set.count_in, &songs).map_err(|e| e.to_string())
    }

    /// Writes the show as a project of its own at `dir`, its files brought along.
    pub fn write_show(&self, set: &Setlist, dir: &Path) -> Result<Store, String> {
        let mut show = self.show(set)?;
        if show.songs.is_empty() {
            return Err("there is no song in the setlist".into());
        }
        let store = Store::create(dir).map_err(|e| e.to_string())?;
        for (id, song, file) in &show.files {
            let from = self.prepared_dir(set.songs[*song].id).join(file);
            let to = bring(&store.audio_dir(), &from).map_err(|e| format!("{}: {e}", from.display()))?;
            if let Some(source) = show.project.sources.iter_mut().find(|s| s.id == *id) {
                source.path = store.source_path(&to);
            }
        }
        store.save(&show.project).map_err(|e| e.to_string())?;
        Ok(store)
    }
}

/// What a song's prepared copy depends on: all of the project that can be heard, and which
/// arrangement plays. Files that an effect plays go by their path.
pub fn key(project: &Project, song: &SetSong) -> String {
    fn quiet(tracks: &mut [Track]) {
        for t in tracks {
            (t.props.armed, t.props.monitor, t.props.freeze) = (false, false, None);
            quiet(&mut t.children);
        }
    }
    let mut project = project.clone();
    quiet(&mut project.tracks);
    project.props.arrangements.retain(|a| Some(a.id) == song.arrangement);
    // Its name is not heard.
    project.props.arrangements.iter_mut().for_each(|a| a.name = "played".into());
    (project.props.sets, project.props.keep_history) = (Vec::new(), None);
    let hash = project.to_json().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}
