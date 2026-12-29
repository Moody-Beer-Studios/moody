//! A song made ready to give to someone else (design page `#sharing`, issue #416): a copy
//! in one `.zip` that holds everything it plays, the recordings and effects' files from
//! outside the project's folder too, named from the copy's own folder. The project itself
//! is only read. `check` then opens the copy away from the project and says what is
//! not in it.

use crate::store::{Store, StoreError, io, local_time};
use crate::zip;
use moody_analysis::content_hash;
use moody_model::{Content, Freeze, Print, Project, SourceId, Track, TrackId};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// The list for the other, in the archive.
pub const READ_ME: &str = "Read me.txt";

/// Files of a kind: how many, and their bytes together.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Amount {
    pub files: usize,
    pub bytes: u64,
}

impl Amount {
    fn add(&mut self, bytes: u64) {
        self.files += 1;
        self.bytes += bytes;
    }
}

/// A file the song plays that is not there: it cannot go in.
#[derive(Clone, Debug, PartialEq)]
pub struct Lost {
    /// The source, or the id its path goes by where only fx play it (`SourceId::of_path`).
    pub id: SourceId,
    pub name: String,
    /// The names of the tracks that play it, "Master" for the master.
    pub on: Vec<String>,
}

/// A plug-in that is not Moody's, which the other needs to change the sounds it makes.
#[derive(Clone, Debug, PartialEq)]
pub struct Needed {
    pub name: String,
    /// "3.80 · VST3", or the format alone where the version is not known.
    pub version: String,
    pub on: Vec<String>,
}

#[derive(Clone)]
struct Packed {
    from: PathBuf,
    /// Where it goes in the copy's folder, with forward slashes.
    to: String,
    size: u64,
}

/// A track printed to audio for the copy: `files` are those of `audio`, in its order.
pub struct Printed {
    pub track: TrackId,
    pub audio: Freeze,
    pub files: Vec<PathBuf>,
}

/// What goes in, and what cannot.
#[derive(Clone)]
pub struct Pack {
    pub name: String,
    /// The document of the copy.
    project: Project,
    files: Vec<Packed>,
    pub recordings: Amount,
    pub fx: Amount,
    /// The audio of printed tracks.
    pub prints: Amount,
    /// Of both, those from outside the project's folder.
    pub outside: usize,
    /// Recordings of the project that nothing plays, whether they go in or not.
    pub spare: Amount,
    pub lost: Vec<Lost>,
    /// Where each file it plays goes, with what to say when the copy lacks it.
    places: BTreeMap<String, Lost>,
    /// The document, the comments, the presets.
    pub song: u64,
    with_spare: bool,
}

/// How far a copy is, shared with the thread that makes it.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    /// Bytes to write and to read back.
    pub total: AtomicU64,
    /// Whether the copy is written and being checked.
    pub checking: AtomicBool,
    pub cancel: AtomicBool,
}

impl Progress {
    fn pass(&self, bytes: u64) -> bool {
        self.done.fetch_add(bytes, Relaxed);
        !self.cancel.load(Relaxed)
    }

    pub fn fraction(&self) -> f32 {
        let total = self.total.load(Relaxed).max(1);
        (self.done.load(Relaxed) as f64 / total as f64).min(1.0) as f32
    }
}

/// Why no copy was made.
#[derive(Debug)]
pub enum Stopped {
    Cancelled,
    Failed(String),
}

impl From<StoreError> for Stopped {
    fn from(e: StoreError) -> Self {
        Stopped::Failed(e.0)
    }
}

impl Pack {
    /// What sharing `project`, open in `store`, would put in: with `spare` the recordings
    /// nothing plays too. The files of `offline` are there but are not what was recorded: they
    /// count as lost.
    pub fn of(store: &Store, project: &Project, offline: &HashSet<SourceId>, spare: bool) -> Pack {
        let mut copy = project.clone();
        let mut places = Places::default();
        let mut out = Pack {
            name: clean(&store.name()),
            project: Project::new(),
            files: Vec::new(),
            recordings: Amount::default(),
            fx: Amount::default(),
            prints: Amount::default(),
            outside: 0,
            spare: Amount::default(),
            lost: Vec::new(),
            places: BTreeMap::new(),
            song: 0,
            with_spare: spare,
        };
        // Its cache of frozen tracks stays behind: they play live there.
        each_mut(&mut copy.tracks, &mut |t| t.props.freeze = None);

        let used = played(project);
        let mut heard: HashSet<PathBuf> = HashSet::new();
        let mut keep = HashSet::new();
        for source in &mut copy.sources {
            let from = store.resolve(&source.path);
            let size = size_of(&from).filter(|_| !offline.contains(&source.id));
            let on = used.get(&source.id);
            if on.is_some() {
                heard.insert(from.clone());
            }
            match (size, on) {
                (Some(size), Some(_)) => out.recordings.add(size),
                (Some(size), None) => out.spare.add(size),
                (None, _) => {}
            }
            let plays = on.map(|on| names(project, on)).unwrap_or_default();
            let file = Lost { id: source.id, name: name_of(&source.path).into(), on: plays };
            if size.is_none() && on.is_some() {
                out.lost.push(file.clone());
            }
            if on.is_none() && !spare {
                continue;
            }
            keep.insert(source.id);
            out.outside += usize::from(size.is_some() && !from.starts_with(store.dir()));
            source.path = places.of(store, &from, &source.path, "audio");
            out.places.insert(source.path.clone(), file);
            if let Some(size) = size {
                out.put(from, &source.path, size);
            }
        }
        copy.sources.retain(|s| keep.contains(&s.id));

        let mut moved = BTreeMap::new();
        for file in project.fx_files() {
            let from = store.resolve(file.path);
            let on = file.track.map(|t| vec![t]).unwrap_or_default();
            if moved.contains_key(file.path) {
                let id = SourceId::of_path(file.path);
                if let Some(lost) = out.lost.iter_mut().find(|l| l.id == id) {
                    lost.on.extend(names(project, &on).into_iter().filter(|n| !lost.on.contains(n)).collect::<Vec<_>>());
                }
                continue;
            }
            let there = heard.contains(&from);
            let to = places.of(store, &from, file.path, "files");
            let lost = Lost { id: SourceId::of_path(file.path), name: name_of(file.path).into(), on: names(project, &on) };
            out.places.entry(to.clone()).or_insert_with(|| lost.clone());
            match size_of(&from) {
                // A slice of a recording, which is in already.
                Some(_) if there => {}
                Some(size) => {
                    out.fx.add(size);
                    out.outside += usize::from(!from.starts_with(store.dir()));
                    out.put(from, &to, size);
                }
                None if there => {}
                None => out.lost.push(lost),
            }
            moved.insert(file.path.to_string(), to);
        }
        for op in copy.move_fx_files(&moved) {
            // The slots are the document's own: nothing in it can refuse them.
            let _ = op.apply(&mut copy);
        }

        // Recordings in its folder that the document no longer names.
        let named: HashSet<PathBuf> = project.sources.iter().map(|s| store.resolve(&s.path)).collect();
        let mut loose: Vec<PathBuf> = fs::read_dir(store.audio_dir())
            .map(|dir| dir.flatten().map(|e| e.path()).filter(|p| p.is_file() && !hidden(p)).collect())
            .unwrap_or_default();
        loose.sort();
        loose.retain(|p| !named.contains(p) && !places.taken.contains_key(p));
        for file in loose {
            let Some(size) = size_of(&file) else { continue };
            out.spare.add(size);
            if spare {
                let to = places.of(store, &file, &store.source_path(&file), "audio");
                out.put(file, &to, size);
            }
        }

        out.song = copy.to_json().len() as u64;
        let comments = store.comments_file();
        if let Some(size) = size_of(&comments) {
            out.song += size;
            out.put(comments, "comments.jsonl", size);
        }
        for file in inside(&store.dir().join("presets")) {
            let (to, size) = (store.source_path(&file), size_of(&file).unwrap_or(0));
            out.song += size;
            out.put(file, &to, size);
        }
        // The prints it has already are a part of the song; one whose file is gone is not.
        let (mut lost, mut there) = (Vec::new(), Vec::new());
        for t in copy.all_tracks() {
            let Some(print) = &t.props.print else { continue };
            let files: Vec<PathBuf> = print.audio.files().map(|id| store.prints_dir().join(format!("{id}.wav"))).collect();
            match files.iter().all(|f| f.is_file()) {
                true => there.push(Printed { track: t.id, audio: print.audio.clone(), files }),
                false => lost.push(t.id),
            }
        }
        each_mut(&mut copy.tracks, &mut |t| t.props.print = t.props.print.take().filter(|_| !lost.contains(&t.id)));
        out.project = copy;
        there.iter().for_each(|print| out.put_print(print));
        out
    }

    /// The same with the tracks of `made` printed, in place of the prints they have. What a
    /// print goes by is its `key` in the copy, where files have other names; `project` is the
    /// one the pack was made of, which says whether a print it has was up to date.
    pub fn with_prints(mut self, project: &Project, made: &[Printed], key: &dyn Fn(&Project, &Track) -> String) -> Pack {
        let mut own: HashMap<TrackId, Print> = HashMap::new();
        for t in self.project.all_tracks() {
            let now = key(&self.project, t);
            if let Some(new) = made.iter().find(|m| m.track == t.id) {
                own.insert(t.id, Print { audio: Freeze { key: now, ..new.audio.clone() }, plays: Default::default() });
            } else if let Some(print) = &t.props.print {
                let fits = project.track(t.id).is_some_and(|was| key(project, was) == print.audio.key);
                let key = if fits { now } else { print.audio.key.clone() };
                own.insert(t.id, Print { audio: Freeze { key, ..print.audio.clone() }, plays: print.plays });
            }
        }
        for new in made {
            let old =
                self.project.track(new.track).and_then(|t| t.props.print.as_ref()).map(|p| p.audio.files().collect::<Vec<_>>());
            for to in old.unwrap_or_default().into_iter().map(print_path) {
                if let Some(at) = self.files.iter().position(|f| f.to == to) {
                    let gone = self.files.remove(at);
                    (self.prints.files, self.prints.bytes) = (self.prints.files - 1, self.prints.bytes - gone.size);
                }
                self.places.remove(&to);
            }
            self.put_print(new);
        }
        each_mut(&mut self.project.tracks, &mut |t| t.props.print = own.remove(&t.id));
        self
    }

    fn put_print(&mut self, print: &Printed) {
        let name = self.project.track(print.track).map(|t| t.props.name.clone()).unwrap_or_default();
        for (id, from) in print.audio.files().zip(&print.files) {
            let (to, size) = (print_path(id), size_of(from).unwrap_or(0));
            self.prints.add(size);
            self.places.insert(to.clone(), Lost { id, name: format!("The printed audio of {name}"), on: vec![name.clone()] });
            self.put(from.clone(), &to, size);
        }
    }

    /// Of all that goes in.
    pub fn bytes(&self) -> u64 {
        self.song + self.recordings.bytes + self.fx.bytes + self.prints.bytes + if self.with_spare { self.spare.bytes } else { 0 }
    }

    fn put(&mut self, from: PathBuf, to: &str, size: u64) {
        if self.files.iter().all(|f| f.to != to) {
            self.files.push(Packed { from, to: to.to_string(), size });
        }
    }

    /// Writes the archive at `to`, which must not be there yet, with `read_me` in it, and
    /// checks it (`check`). It gets its name only once it is whole; nothing is left of one
    /// that stopped. Returns what the copy lacks.
    pub fn make(&self, to: &Path, read_me: &str, progress: &Progress) -> Result<Vec<Lost>, Stopped> {
        // Its own names: one that was just cancelled may still be clearing up after itself.
        static MADE: AtomicU64 = AtomicU64::new(0);
        let n = MADE.fetch_add(1, Relaxed);
        let name = to.file_name().unwrap_or_default().to_string_lossy();
        let hidden = |what: &str| to.with_file_name(format!(".{name}.{n}.{what}"));
        let (part, unpacked) = (hidden("part"), hidden("check"));
        let made = self.write(&part, read_me, progress).and_then(|()| {
            progress.checking.store(true, Relaxed);
            // One left by a Moody that was stopped here.
            let _ = fs::remove_dir_all(&unpacked);
            let lacks = self.check(&part, &unpacked, progress)?;
            if to.exists() {
                return Err(Stopped::Failed(format!("{} turned up while it was being made", to.display())));
            }
            fs::rename(&part, to).map_err(io(to))?;
            Ok(lacks)
        });
        let _ = fs::remove_dir_all(&unpacked);
        let _ = fs::remove_file(&part);
        made
    }

    fn write(&self, part: &Path, read_me: &str, progress: &Progress) -> Result<(), Stopped> {
        let document = self.project.to_json();
        let all = self.files.iter().map(|f| f.size).sum::<u64>() + (document.len() + read_me.len()) as u64;
        progress.total.store(all * 2, Relaxed);
        if let Some(dir) = part.parent() {
            fs::create_dir_all(dir).map_err(io(dir))?;
        }
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        let stop = |path: &Path, e: std::io::Error| match zip::is_cancelled(&e) {
            true => Stopped::Cancelled,
            false => Stopped::Failed(format!("{}: {e}", path.display())),
        };
        let file = fs::File::create(part).map_err(io(part))?;
        let mut out = zip::Writer::new(std::io::BufWriter::new(file), local_time(secs));
        let mut told = |n| progress.pass(n);
        let name = &self.name;
        for (to, text) in [(format!("{name}/{name}.moody"), document.as_str()), (format!("{name}/{READ_ME}"), read_me)] {
            out.add(&to, &mut text.as_bytes(), text.len() as u64, &mut told).map_err(|e| stop(part, e))?;
        }
        for packed in &self.files {
            let mut from = fs::File::open(&packed.from).map_err(io(&packed.from))?;
            out.add(&format!("{name}/{}", packed.to), &mut from, packed.size, &mut told).map_err(|e| stop(&packed.from, e))?;
        }
        let file = out.finish().and_then(|out| out.into_inner().map_err(|e| e.into_error())).map_err(|e| stop(part, e))?;
        file.sync_all().map_err(io(part))?;
        Ok(())
    }

    /// Unpacks the archive into a folder of its own and opens it there: the document must be
    /// the one packed, and every file it plays inside that folder, whole.
    fn check(&self, archive: &Path, into: &Path, progress: &Progress) -> Result<Vec<Lost>, Stopped> {
        zip::unpack(archive, into, &mut |n| progress.pass(n)).map_err(|e| match zip::is_cancelled(&e) {
            true => Stopped::Cancelled,
            false => Stopped::Failed(format!("the copy did not come out whole: {e}")),
        })?;
        let (store, project) = Store::open(&into.join(&self.name))?;
        if project != self.project {
            return Err(Stopped::Failed("the copy does not open as the song that was packed".into()));
        }
        store.read_comments()?;
        let lacks = lacking(&store, &project);
        Ok(lacks.into_iter().filter_map(|path| self.places.get(&path).cloned()).collect())
    }
}

/// Where the file `id` of a print is, from the project's folder.
fn print_path(id: SourceId) -> String {
    format!("prints/{id}.wav")
}

/// The files `project`, open in `store`, plays that are not in its own folder, or are not what
/// it recorded: their paths.
fn lacking(store: &Store, project: &Project) -> Vec<String> {
    let sources = project.sources.iter().map(|s| (s.path.clone(), s.hash.as_str()));
    let fx = project.fx_files().into_iter().map(|f| (f.path.to_string(), ""));
    let tracks = project.all_tracks();
    let prints = tracks.iter().filter_map(|t| Some(t.props.print.as_ref()?.audio.files().map(|id| (print_path(id), ""))));
    let mut lacks: Vec<String> = Vec::new();
    for (path, hash) in sources.chain(fx).chain(prints.flatten()) {
        let file = store.resolve(&path);
        let out = Path::new(&path).components().any(|c| !matches!(c, std::path::Component::Normal(_)));
        let whole = || hash.is_empty() || content_hash(&file).is_ok_and(|own| own == hash);
        if !lacks.contains(&path) && (out || !file.is_file() || !whole()) {
            lacks.push(path);
        }
    }
    lacks
}

/// The list for the other: what the song needs that is not in the file.
/// `printed`: their tracks have their sound along as audio.
pub fn read_me(name: &str, plugins: &[Needed], lost: &[Lost], printed: bool) -> String {
    let mut out = format!(
        "{name}\n\nA song made with Moody, https://moody-beer-studios.github.io\nUnpack this folder, then open {name}.moody in Moody.\n"
    );
    if !lost.is_empty() {
        out += "\nMissing, and silent:\n";
        for l in lost {
            out += &format!("- {}, on {}\n", l.name, l.on.join(", "));
        }
    }
    if plugins.is_empty() {
        out += "\nIt needs no plug-ins but Moody's own.\n";
        return out;
    }
    out += match printed {
        true => "\nTracks play printed audio where these plug-ins are not installed. To change their sound you need:\n",
        false => "\nTo hear these tracks as they were made you need these plug-ins:\n",
    };
    for p in plugins {
        out += &format!("- {} ({}), on {}\n", p.name, p.version, p.on.join(", "));
    }
    out
}

/// A file in `dir` called `name.zip`, or the next number that is free.
pub fn free_place(dir: &Path, name: &str) -> PathBuf {
    let name = clean(name);
    (1..)
        .map(|n| dir.join(if n == 1 { format!("{name}.zip") } else { format!("{name} {n}.zip") }))
        .find(|p| !p.exists())
        .expect("some number is free")
}

/// Where each file goes in the copy: its own place when it is in the folder already, else
/// `audio/` or `files/` under its name, or the next that is free.
#[derive(Default)]
struct Places {
    taken: HashMap<PathBuf, String>,
    /// As a system that knows no capitals sees them.
    names: HashSet<String>,
}

impl Places {
    fn of(&mut self, store: &Store, from: &Path, path: &str, folder: &str) -> String {
        if let Some(to) = self.taken.get(from) {
            return to.clone();
        }
        let inside = from.starts_with(store.dir()).then(|| store.source_path(from));
        let own = match inside {
            Some(inside) => inside.split('/').map(clean).collect::<Vec<_>>().join("/"),
            None => format!("{folder}/{}", clean(name_of(path))),
        };
        let (stem, ext) = match own.rsplit_once('.') {
            Some((stem, ext)) if !ext.contains('/') => (stem.to_string(), format!(".{ext}")),
            _ => (own.clone(), String::new()),
        };
        let to = (1..)
            .map(|n| if n == 1 { own.clone() } else { format!("{stem} {n}{ext}") })
            .find(|to| !self.names.contains(&to.to_lowercase()))
            .expect("some number is free");
        self.names.insert(to.to_lowercase());
        self.taken.insert(from.to_path_buf(), to.clone());
        to
    }
}

/// `name` as every system takes it: Windows has characters it refuses.
fn clean(name: &str) -> String {
    let out: String = name.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    let out = out.trim().trim_end_matches('.');
    if out.is_empty() { "Song".into() } else { out.to_string() }
}

/// The last part of a path, whichever system wrote it.
fn name_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn size_of(file: &Path) -> Option<u64> {
    fs::metadata(file).ok().filter(|m| m.is_file()).map(|m| m.len())
}

fn hidden(file: &Path) -> bool {
    file.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// The files in `dir` and its folders, in order; none when it is not there.
fn inside(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    out.sort();
    out.into_iter().filter(|p| !hidden(p)).flat_map(|p| if p.is_dir() { inside(&p) } else { vec![p] }).collect()
}

/// The sources items play, each with the tracks they are on.
fn played(project: &Project) -> HashMap<SourceId, Vec<TrackId>> {
    let mut out: HashMap<SourceId, Vec<TrackId>> = HashMap::new();
    for track in project.all_tracks() {
        for item in track.items() {
            let Content::Audio { source, .. } = item.content else { continue };
            let on = out.entry(source).or_default();
            if !on.contains(&track.id) {
                on.push(track.id);
            }
        }
    }
    out
}

fn names(project: &Project, tracks: &[TrackId]) -> Vec<String> {
    if tracks.is_empty() {
        return vec!["Master".into()];
    }
    tracks.iter().filter_map(|id| project.track(*id)).map(|t| t.props.name.clone()).collect()
}

fn each_mut(tracks: &mut [Track], visit: &mut impl FnMut(&mut Track)) {
    for track in tracks {
        visit(track);
        each_mut(&mut track.children, visit);
    }
}
