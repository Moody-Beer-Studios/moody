//! The disk of a page: files and folders in memory, behind the calls Rust's `std::fs` makes on
//! WASI (preview 1). The page sends each of those calls back to this module (`wasi_*` in
//! `wasi`), whose memory all its threads share, so one thread reads what another wrote.
//!
//! There are no links and no permissions. A file removed or replaced while it is open goes on
//! being read by who has it open, as on a real disk.
//!
//! The browser keeps the disk between visits: about once a second the page asks what changed
//! (`Disk::changes`) and writes that to its own store (`page/disk.js`), from which the disk is
//! filled again before Moody opens (`Disk::restore`).

use std::collections::{BTreeMap, HashMap, HashSet};
#[cfg(target_family = "wasm")]
use std::sync::{Mutex, MutexGuard};

/// WASI's error numbers.
pub type Errno = i32;
pub const BADF: Errno = 8;
pub const EXIST: Errno = 20;
pub const INVAL: Errno = 28;
pub const ISDIR: Errno = 31;
pub const NOENT: Errno = 44;
pub const NOTDIR: Errno = 54;
pub const NOTEMPTY: Errno = 55;

/// `path_open`'s flags.
pub const CREATE: i32 = 1;
pub const DIRECTORY: i32 = 2;
pub const EXCLUSIVE: i32 = 4;
pub const TRUNCATE: i32 = 8;

/// What the browser need not keep: scratch files, and what is computed again.
const PASSING: [&str; 2] = ["/tmp", "/home/.cache"];
/// A file larger than this that is being written to is kept once it is closed, or a recording
/// would be written whole every second.
const LARGE: usize = 1 << 20;

pub type Id = u64;
const ROOT: Id = 1;
/// The one folder WASI hands a program at its start, `/`, after its three standard streams.
pub const ROOT_FD: i32 = 3;

pub enum Node {
    File(Vec<u8>),
    Folder(BTreeMap<String, Id>),
}

struct Entry {
    node: Node,
    /// Nanoseconds since 1970.
    changed: u64,
}

struct Open {
    id: Id,
    at: u64,
    append: bool,
    /// Whether it has been written to.
    written: bool,
}

/// What the browser is to keep now, in one go: a folder comes with or after the files it
/// names, so that what is kept is whole at any moment.
#[derive(Debug, Default)]
pub struct Changes {
    pub files: Vec<(Id, u64, Vec<u8>)>,
    pub folders: Vec<(Id, u64, BTreeMap<String, Id>)>,
    pub gone: Vec<Id>,
    /// There was more than was asked for: ask again.
    pub more: bool,
}

/// What a file or folder is, for `stat`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stat {
    pub id: u64,
    pub folder: bool,
    pub size: u64,
    pub changed: u64,
}

pub struct Disk {
    entries: HashMap<Id, Entry>,
    next: Id,
    open: BTreeMap<i32, Open>,
    /// What time it is: the page's clock, a test's own.
    now: fn() -> u64,
    /// What the browser keeps, and what of all there is changed since it was handed over.
    kept: HashSet<Id>,
    touched: HashSet<Id>,
    /// What was handed over last, until the browser has it (`kept`).
    handed: (Vec<Id>, Vec<Id>),
}

impl Disk {
    pub fn new(now: fn() -> u64) -> Self {
        let root = Entry { node: Node::Folder(BTreeMap::new()), changed: now() };
        let open = BTreeMap::from([(ROOT_FD, Open { id: ROOT, at: 0, append: false, written: false })]);
        Self {
            entries: HashMap::from([(ROOT, root)]),
            next: ROOT + 1,
            open,
            now,
            kept: HashSet::new(),
            touched: HashSet::from([ROOT]),
            handed: Default::default(),
        }
    }

    fn opened(&self, fd: i32) -> Result<&Open, Errno> {
        self.open.get(&fd).ok_or(BADF)
    }

    fn folder(&self, id: Id) -> Result<&BTreeMap<String, Id>, Errno> {
        match &self.entries.get(&id).ok_or(NOENT)?.node {
            Node::Folder(names) => Ok(names),
            Node::File(_) => Err(NOTDIR),
        }
    }

    fn file(&self, id: Id) -> Result<&Vec<u8>, Errno> {
        match &self.entries.get(&id).ok_or(NOENT)?.node {
            Node::File(data) => Ok(data),
            Node::Folder(_) => Err(ISDIR),
        }
    }

    /// The names in a folder, to change: it is changed now.
    fn folder_mut(&mut self, id: Id) -> Result<&mut BTreeMap<String, Id>, Errno> {
        let now = (self.now)();
        let entry = self.entries.get_mut(&id).ok_or(NOENT)?;
        match &mut entry.node {
            Node::Folder(names) => {
                entry.changed = now;
                self.touched.insert(id);
                Ok(names)
            }
            Node::File(_) => Err(NOTDIR),
        }
    }

    fn file_mut(&mut self, id: Id) -> Result<&mut Vec<u8>, Errno> {
        let now = (self.now)();
        let entry = self.entries.get_mut(&id).ok_or(NOENT)?;
        match &mut entry.node {
            Node::File(data) => {
                entry.changed = now;
                self.touched.insert(id);
                Ok(data)
            }
            Node::Folder(_) => Err(ISDIR),
        }
    }

    /// Walks `path` from the folder open as `fd`: the folders passed, that folder first, and
    /// the last name when there is one (`.` and `/` have none).
    fn walk(&self, fd: i32, path: &str) -> Result<(Vec<Id>, Option<String>), Errno> {
        let mut at = vec![self.opened(fd)?.id];
        let mut parts = path.split('/').filter(|p| !p.is_empty() && *p != ".").peekable();
        while let Some(part) = parts.next() {
            let here = *at.last().expect("never empty");
            if part == ".." {
                self.folder(here)?;
                if at.len() > 1 {
                    at.pop();
                }
            } else if parts.peek().is_none() {
                self.folder(here)?;
                return Ok((at, Some(part.to_owned())));
            } else {
                at.push(*self.folder(here)?.get(part).ok_or(NOENT)?);
            }
        }
        Ok((at, None))
    }

    fn find(&self, fd: i32, path: &str) -> Result<Id, Errno> {
        let (at, name) = self.walk(fd, path)?;
        let here = *at.last().expect("never empty");
        match name {
            None => Ok(here),
            Some(name) => {
                let id = *self.folder(here)?.get(&name).ok_or(NOENT)?;
                // `file/` is no file.
                if path.ends_with('/') {
                    self.folder(id)?;
                }
                Ok(id)
            }
        }
    }

    fn add(&mut self, folder: Id, name: String, node: Node) -> Result<Id, Errno> {
        let id = self.next;
        self.folder_mut(folder)?.insert(name, id);
        self.next += 1;
        self.entries.insert(id, Entry { node, changed: (self.now)() });
        Ok(id)
    }

    /// Lets go of what no folder names and nobody has open.
    fn forget(&mut self, id: Id) {
        let open = self.open.values().any(|o| o.id == id);
        let named = || self.entries.values().any(|e| matches!(&e.node, Node::Folder(names) if names.values().any(|n| *n == id)));
        if id != ROOT && !open && !named() {
            self.entries.remove(&id);
        }
    }

    pub fn open(&mut self, fd: i32, path: &str, flags: i32, append: bool) -> Result<i32, Errno> {
        let id = match self.find(fd, path) {
            Ok(_) if flags & CREATE != 0 && flags & EXCLUSIVE != 0 => return Err(EXIST),
            Ok(id) => id,
            Err(NOENT) if flags & CREATE != 0 => {
                let (at, name) = self.walk(fd, path)?;
                self.add(*at.last().expect("never empty"), name.ok_or(ISDIR)?, Node::File(Vec::new()))?
            }
            Err(e) => return Err(e),
        };
        if flags & DIRECTORY != 0 {
            self.folder(id)?;
        }
        if flags & TRUNCATE != 0 {
            self.file_mut(id)?.clear();
        }
        let new = (ROOT_FD + 1..).find(|n| !self.open.contains_key(n)).expect("numbers do not run out");
        self.open.insert(new, Open { id, at: 0, append, written: false });
        Ok(new)
    }

    pub fn close(&mut self, fd: i32) -> Result<(), Errno> {
        let id = self.open.remove(&fd).ok_or(BADF)?.id;
        self.forget(id);
        Ok(())
    }

    /// Reads into `into` from `at`, or from where the file is read to, which then moves on.
    pub fn read(&mut self, fd: i32, at: Option<u64>, into: &mut [u8]) -> Result<usize, Errno> {
        let open = self.opened(fd)?;
        let data = self.file(open.id)?;
        let from = at.unwrap_or(open.at).min(data.len() as u64) as usize;
        let n = into.len().min(data.len() - from);
        into[..n].copy_from_slice(&data[from..from + n]);
        if at.is_none() {
            self.open.get_mut(&fd).ok_or(BADF)?.at = (from + n) as u64;
        }
        Ok(n)
    }

    /// Writes `what` at `at`, or where the file is written to (its end when it was opened to
    /// append), which then moves on.
    pub fn write(&mut self, fd: i32, at: Option<u64>, what: &[u8]) -> Result<usize, Errno> {
        let &Open { id, at: own, append, .. } = self.opened(fd)?;
        let data = self.file_mut(id)?;
        let from = match at {
            Some(at) => at,
            None if append => data.len() as u64,
            None => own,
        };
        let from = usize::try_from(from).map_err(|_| INVAL)?;
        let end = from.checked_add(what.len()).ok_or(INVAL)?;
        if data.len() < end {
            data.resize(end, 0);
        }
        data[from..end].copy_from_slice(what);
        let open = self.open.get_mut(&fd).ok_or(BADF)?;
        open.written = true;
        if at.is_none() {
            open.at = end as u64;
        }
        Ok(what.len())
    }

    /// `whence`: 0 from the start, 1 from where it is, 2 from the end.
    pub fn seek(&mut self, fd: i32, by: i64, whence: i32) -> Result<u64, Errno> {
        let open = self.opened(fd)?;
        let from = match whence {
            0 => 0,
            1 => open.at,
            2 => self.file(open.id)?.len() as u64,
            _ => return Err(INVAL),
        };
        let to = from.checked_add_signed(by).ok_or(INVAL)?;
        self.open.get_mut(&fd).ok_or(BADF)?.at = to;
        Ok(to)
    }

    pub fn resize(&mut self, fd: i32, size: u64) -> Result<(), Errno> {
        let id = self.opened(fd)?.id;
        self.file_mut(id)?.resize(usize::try_from(size).map_err(|_| INVAL)?, 0);
        Ok(())
    }

    fn stat_id(&self, id: Id) -> Result<Stat, Errno> {
        let entry = self.entries.get(&id).ok_or(NOENT)?;
        let (folder, size) = match &entry.node {
            Node::File(data) => (false, data.len() as u64),
            Node::Folder(_) => (true, 0),
        };
        Ok(Stat { id, folder, size, changed: entry.changed })
    }

    pub fn stat_open(&self, fd: i32) -> Result<Stat, Errno> {
        self.stat_id(self.opened(fd)?.id)
    }

    pub fn stat(&self, fd: i32, path: &str) -> Result<Stat, Errno> {
        self.stat_id(self.find(fd, path)?)
    }

    /// Says when an open file, or the one at `path` from it, was changed: at `time`, or now.
    pub fn touch(&mut self, fd: i32, path: Option<&str>, time: Option<u64>) -> Result<(), Errno> {
        let id = path.map_or_else(|| Ok(self.opened(fd)?.id), |path| self.find(fd, path))?;
        let time = time.unwrap_or_else(self.now);
        self.entries.get_mut(&id).ok_or(NOENT)?.changed = time;
        self.touched.insert(id);
        Ok(())
    }

    /// What is in the open folder, by name.
    pub fn list(&self, fd: i32) -> Result<Vec<(String, Stat)>, Errno> {
        let names = self.folder(self.opened(fd)?.id)?;
        names.iter().map(|(name, id)| Ok((name.clone(), self.stat_id(*id)?))).collect()
    }

    pub fn make_folder(&mut self, fd: i32, path: &str) -> Result<(), Errno> {
        if self.find(fd, path).is_ok() {
            return Err(EXIST);
        }
        let (at, name) = self.walk(fd, path)?;
        self.add(*at.last().expect("never empty"), name.ok_or(EXIST)?, Node::Folder(BTreeMap::new()))?;
        Ok(())
    }

    /// Removes a file, or an empty folder when `folder`.
    pub fn remove(&mut self, fd: i32, path: &str, folder: bool) -> Result<(), Errno> {
        let id = self.find(fd, path)?;
        match (&self.entries.get(&id).ok_or(NOENT)?.node, folder) {
            (Node::Folder(names), true) if !names.is_empty() => return Err(NOTEMPTY),
            (Node::Folder(_), false) => return Err(ISDIR),
            (Node::File(_), true) => return Err(NOTDIR),
            _ => {}
        }
        let (at, name) = self.walk(fd, path)?;
        self.folder_mut(*at.last().expect("never empty"))?.remove(&name.ok_or(INVAL)?);
        self.forget(id);
        Ok(())
    }

    pub fn rename(&mut self, from: (i32, &str), to: (i32, &str)) -> Result<(), Errno> {
        let id = self.find(from.0, from.1)?;
        let (from_at, from_name) = self.walk(from.0, from.1)?;
        let (to_at, to_name) = self.walk(to.0, to.1)?;
        let (from_name, to_name) = (from_name.ok_or(INVAL)?, to_name.ok_or(EXIST)?);
        // Not into itself.
        if to_at.contains(&id) {
            return Err(INVAL);
        }
        let to_folder = *to_at.last().expect("never empty");
        let there = self.folder(to_folder)?.get(&to_name).copied();
        if there == Some(id) {
            return Ok(());
        }
        if let Some(there) = there {
            match (self.folder(id).is_ok(), self.folder(there)) {
                (true, Ok(names)) if !names.is_empty() => return Err(NOTEMPTY),
                (true, Err(e)) => return Err(e),
                (false, Ok(_)) => return Err(ISDIR),
                _ => {}
            }
        }
        self.folder_mut(*from_at.last().expect("never empty"))?.remove(&from_name);
        self.folder_mut(to_folder)?.insert(to_name, id);
        if let Some(there) = there {
            self.forget(there);
        }
        Ok(())
    }

    /// Puts a whole file at `path`, from the root, with the folders on its way.
    pub fn store(&mut self, path: &str, data: Vec<u8>) -> Result<(), Errno> {
        let mut way = String::new();
        let (folders, _) = path.rsplit_once('/').unwrap_or(("", path));
        for part in folders.split('/').filter(|p| !p.is_empty()) {
            way = format!("{way}/{part}");
            match self.make_folder(ROOT_FD, &way) {
                Ok(()) | Err(EXIST) => {}
                Err(e) => return Err(e),
            }
        }
        let fd = self.open(ROOT_FD, path, CREATE | TRUNCATE, false)?;
        let id = self.opened(fd)?.id;
        *self.file_mut(id)? = data;
        self.close(fd)
    }

    /// All a folder leads to and that is worth keeping, from the root.
    fn lasting(&self) -> HashSet<Id> {
        let passing: Vec<Id> = PASSING.iter().filter_map(|path| self.find(ROOT_FD, path).ok()).collect();
        let (mut found, mut ahead) = (HashSet::new(), vec![ROOT]);
        while let Some(id) = ahead.pop() {
            if !passing.contains(&id) && self.entries.contains_key(&id) && found.insert(id) {
                ahead.extend(self.folder(id).into_iter().flat_map(|names| names.values()));
            }
        }
        found
    }

    /// What changed since it was last asked, `most` bytes of files or a single larger one. The
    /// browser says with `handed` whether it could keep it, before the next is asked for.
    pub fn changes(&mut self, most: usize) -> Changes {
        let mut changes = Changes::default();
        if self.touched.is_empty() {
            return changes;
        }
        let lasting = self.lasting();
        self.touched.retain(|id| lasting.contains(id));
        let mut ids: Vec<Id> =
            lasting.iter().copied().filter(|id| !self.kept.contains(id) || self.touched.contains(id)).collect();
        ids.sort_unstable();
        let mut size = 0;
        for id in &ids {
            let Some(Entry { node: Node::File(data), changed }) = self.entries.get(id) else { continue };
            if data.len() > LARGE && self.open.values().any(|o| o.id == *id && o.written) {
                continue;
            }
            if size > 0 && size + data.len() > most {
                changes.more = true;
                break;
            }
            size += data.len();
            changes.files.push((*id, *changed, data.clone()));
        }
        if !changes.more {
            for id in &ids {
                if let Some(Entry { node: Node::Folder(names), changed }) = self.entries.get(id) {
                    changes.folders.push((*id, *changed, names.clone()));
                }
            }
            changes.gone = self.kept.difference(&lasting).copied().collect();
        }
        let given = changes.files.iter().map(|f| f.0).chain(changes.folders.iter().map(|f| f.0)).collect();
        self.handed = (given, changes.gone.clone());
        for id in &self.handed.0 {
            self.touched.remove(id);
            self.kept.insert(*id);
        }
        for id in &self.handed.1 {
            self.kept.remove(id);
        }
        changes
    }

    /// Whether the browser could keep the last `changes`: what it could not is changed still.
    pub fn handed(&mut self, kept: bool) {
        let (given, gone) = std::mem::take(&mut self.handed);
        if !kept {
            self.touched.extend(given);
            self.kept.extend(gone);
            self.touched.insert(ROOT);
        }
    }

    /// Whether anything changed that the browser does not have yet.
    pub fn unkept(&self) -> bool {
        !self.touched.is_empty()
    }

    /// Puts back what the browser kept, on a disk nobody has used yet; `restored` after the last.
    pub fn restore(&mut self, id: Id, changed: u64, node: Node) {
        if id != ROOT || matches!(node, Node::Folder(_)) {
            self.entries.insert(id, Entry { node, changed });
        }
        self.kept.insert(id);
        self.next = self.next.max(id + 1);
    }

    /// Lets go of names without a file (it was still being written, or need not be kept) and of
    /// files without a name.
    pub fn restored(&mut self) {
        let there: HashSet<Id> = self.entries.keys().copied().collect();
        for entry in self.entries.values_mut() {
            if let Node::Folder(names) = &mut entry.node {
                names.retain(|_, id| there.contains(id));
            }
        }
        let lasting = self.lasting();
        self.entries.retain(|id, _| lasting.contains(id));
        // Told to the browser with the next changes.
        self.touched.insert(ROOT);
    }
}

#[cfg(target_family = "wasm")]
static DISK: Mutex<Option<Disk>> = Mutex::new(None);

/// The page's disk, for one call: no call into it may touch `std::fs`.
#[cfg(target_family = "wasm")]
fn with<T>(f: impl FnOnce(&mut Disk) -> T) -> T {
    let mut disk: MutexGuard<Option<Disk>> = DISK.lock().unwrap_or_else(|e| e.into_inner());
    f(disk.get_or_insert_with(|| {
        Disk::new(|| {
            let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            since.map_or(0, |d| d.as_nanos() as u64)
        })
    }))
}

/// As `Disk::changes` and the others below it.
#[cfg(target_family = "wasm")]
pub fn changes(most: usize) -> Changes {
    with(|disk| disk.changes(most))
}

#[cfg(target_family = "wasm")]
pub fn handed(kept: bool) {
    with(|disk| disk.handed(kept));
}

#[cfg(target_family = "wasm")]
pub fn unkept() -> bool {
    with(|disk| disk.unkept())
}

#[cfg(target_family = "wasm")]
pub fn restore(id: Id, changed: u64, node: Node) {
    with(|disk| disk.restore(id, changed, node));
}

#[cfg(target_family = "wasm")]
pub fn restored() {
    with(Disk::restored);
}

/// Puts a file on the page's disk (`Disk::store`).
#[cfg(target_family = "wasm")]
pub fn store(path: &str, data: Vec<u8>) -> Result<(), Errno> {
    with(|disk| disk.store(path, data))
}

/// WASI's calls as Rust's standard library makes them, their pointers in this module's memory.
/// `page/wasi.js` sends each here by its name; the clock, the standard streams and waiting are
/// the page's own.
#[cfg(target_family = "wasm")]
mod wasi {
    use super::*;
    use std::slice;

    /// The path a caller hands in.
    ///
    /// # Safety
    /// `ptr` and `len` are a buffer the caller's thread keeps for the call, as WASI has it.
    unsafe fn text<'a>(ptr: *const u8, len: usize) -> Result<&'a str, Errno> {
        // SAFETY: as this function's.
        std::str::from_utf8(unsafe { slice::from_raw_parts(ptr, len) }).map_err(|_| INVAL)
    }

    /// Writes an answer where the caller wants it.
    ///
    /// # Safety
    /// `at` has room for `bytes`, as WASI has it.
    unsafe fn put(at: *mut u8, bytes: &[u8]) {
        // SAFETY: as this function's; the caller's buffer is not the answer's own.
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), at, bytes.len()) }
    }

    fn answer(done: Result<(), Errno>) -> Errno {
        done.err().unwrap_or(0)
    }

    fn stat_bytes(s: Stat) -> [u8; 64] {
        let mut b = [0; 64];
        b[8..16].copy_from_slice(&s.id.to_le_bytes());
        b[16] = kind(&s);
        b[24..32].copy_from_slice(&1u64.to_le_bytes());
        b[32..40].copy_from_slice(&s.size.to_le_bytes());
        for at in [40, 48, 56] {
            b[at..at + 8].copy_from_slice(&s.changed.to_le_bytes());
        }
        b
    }

    fn kind(s: &Stat) -> u8 {
        if s.folder { 3 } else { 4 }
    }

    #[repr(C)]
    struct Piece {
        ptr: *mut u8,
        len: usize,
    }

    /// Runs `each` over the caller's buffers until one is not filled; the whole count goes to
    /// `total`.
    ///
    /// # Safety
    /// `pieces` are `count` buffers of the caller's, and `total` has room for a `u32`.
    unsafe fn pieces(
        pieces: *const Piece,
        count: usize,
        total: *mut u8,
        mut each: impl FnMut(u64, &mut [u8]) -> Result<usize, Errno>,
    ) -> Errno {
        let mut done = 0;
        // SAFETY: as this function's.
        for piece in unsafe { slice::from_raw_parts(pieces, count) } {
            if piece.len == 0 {
                continue;
            }
            // SAFETY: as this function's: each buffer is the caller's for the call.
            let buffer = unsafe { slice::from_raw_parts_mut(piece.ptr, piece.len) };
            match each(done, buffer) {
                Ok(n) => {
                    done += n as u64;
                    if n < piece.len {
                        break;
                    }
                }
                Err(e) => return e,
            }
        }
        // SAFETY: as this function's.
        unsafe { put(total, &(done as u32).to_le_bytes()) };
        0
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_prestat_get(fd: i32, to: *mut u8) -> Errno {
        if fd != ROOT_FD {
            return BADF;
        }
        // SAFETY: WASI's prestat: a folder (0), and its name's length.
        unsafe { put(to, &[0, 0, 0, 0, 1, 0, 0, 0]) };
        0
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_prestat_dir_name(fd: i32, to: *mut u8, len: usize) -> Errno {
        if fd != ROOT_FD || len < 1 {
            return BADF;
        }
        // SAFETY: the caller has room for the length it was told.
        unsafe { put(to, b"/") };
        0
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_path_open(
        fd: i32,
        _follow: i32,
        path: *const u8,
        len: usize,
        flags: i32,
        _rights: i64,
        _inherit: i64,
        fd_flags: i32,
        to: *mut u8,
    ) -> Errno {
        // SAFETY: WASI's path.
        let opened = unsafe { text(path, len) }.and_then(|path| with(|d| d.open(fd, path, flags, fd_flags & 1 != 0)));
        // SAFETY: WASI's result, an fd.
        answer(opened.map(|new| unsafe { put(to, &new.to_le_bytes()) }))
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_close(fd: i32) -> Errno {
        answer(with(|d| d.close(fd)))
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_read(fd: i32, to: *const Piece, count: usize, total: *mut u8) -> Errno {
        // SAFETY: WASI's buffers and result.
        unsafe { pieces(to, count, total, |_, buffer| with(|d| d.read(fd, None, buffer))) }
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_pread(fd: i32, to: *const Piece, count: usize, at: i64, total: *mut u8) -> Errno {
        // SAFETY: WASI's buffers and result.
        unsafe { pieces(to, count, total, |done, buffer| with(|d| d.read(fd, Some(at as u64 + done), buffer))) }
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_write(fd: i32, from: *const Piece, count: usize, total: *mut u8) -> Errno {
        // SAFETY: WASI's buffers and result.
        unsafe { pieces(from, count, total, |_, buffer| with(|d| d.write(fd, None, buffer))) }
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_pwrite(fd: i32, from: *const Piece, count: usize, at: i64, total: *mut u8) -> Errno {
        // SAFETY: WASI's buffers and result.
        unsafe { pieces(from, count, total, |done, buffer| with(|d| d.write(fd, Some(at as u64 + done), buffer))) }
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_seek(fd: i32, by: i64, whence: i32, to: *mut u8) -> Errno {
        // SAFETY: WASI's result, an offset.
        answer(with(|d| d.seek(fd, by, whence)).map(|at| unsafe { put(to, &at.to_le_bytes()) }))
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_tell(fd: i32, to: *mut u8) -> Errno {
        wasi_fd_seek(fd, 0, 1, to)
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_fdstat_get(fd: i32, to: *mut u8) -> Errno {
        let stat = match with(|d| d.stat_open(fd)) {
            Ok(stat) => stat,
            Err(e) => return e,
        };
        let mut b = [0; 24];
        b[0] = kind(&stat);
        // Every right: this disk has no permissions.
        b[8..].fill(0xff);
        // SAFETY: WASI's fdstat is 24 bytes.
        unsafe { put(to, &b) };
        0
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_filestat_get(fd: i32, to: *mut u8) -> Errno {
        // SAFETY: WASI's filestat is 64 bytes.
        answer(with(|d| d.stat_open(fd)).map(|s| unsafe { put(to, &stat_bytes(s)) }))
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_path_filestat_get(fd: i32, _follow: i32, path: *const u8, len: usize, to: *mut u8) -> Errno {
        // SAFETY: WASI's path.
        let stat = unsafe { text(path, len) }.and_then(|path| with(|d| d.stat(fd, path)));
        // SAFETY: WASI's filestat is 64 bytes.
        answer(stat.map(|s| unsafe { put(to, &stat_bytes(s)) }))
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_filestat_set_size(fd: i32, size: i64) -> Errno {
        answer(with(|d| d.resize(fd, size as u64)))
    }

    /// The time to set, of WASI's flags: 4 the one given, 8 now; none when neither.
    fn time(given: i64, flags: i32) -> Option<Option<u64>> {
        match flags {
            f if f & 4 != 0 => Some(Some(given as u64)),
            f if f & 8 != 0 => Some(None),
            _ => None,
        }
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_filestat_set_times(fd: i32, _read: i64, changed: i64, flags: i32) -> Errno {
        time(changed, flags).map_or(0, |time| answer(with(|d| d.touch(fd, None, time))))
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_path_filestat_set_times(
        fd: i32,
        _follow: i32,
        path: *const u8,
        len: usize,
        _read: i64,
        changed: i64,
        flags: i32,
    ) -> Errno {
        // SAFETY: WASI's path.
        let path = unsafe { text(path, len) };
        time(changed, flags).map_or(0, |time| answer(path.and_then(|path| with(|d| d.touch(fd, Some(path), time)))))
    }

    /// Entries from the `from`th on, as many bytes of them as there is room for: a last one
    /// cut short tells the caller there is more.
    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_readdir(fd: i32, to: *mut u8, room: usize, from: i64, used: *mut u8) -> Errno {
        let list = match with(|d| d.list(fd)) {
            Ok(list) => list,
            Err(e) => return e,
        };
        let mut b = Vec::new();
        for (n, (name, stat)) in list.iter().enumerate().skip(from as usize) {
            if b.len() >= room {
                break;
            }
            b.extend((n as u64 + 1).to_le_bytes());
            b.extend(stat.id.to_le_bytes());
            b.extend((name.len() as u32).to_le_bytes());
            b.extend([kind(stat), 0, 0, 0]);
            b.extend(name.as_bytes());
        }
        b.truncate(room);
        // SAFETY: the caller's buffer has `room` bytes, and WASI's result is a `u32`.
        unsafe {
            put(to, &b);
            put(used, &(b.len() as u32).to_le_bytes());
        }
        0
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_path_create_directory(fd: i32, path: *const u8, len: usize) -> Errno {
        // SAFETY: WASI's path.
        answer(unsafe { text(path, len) }.and_then(|path| with(|d| d.make_folder(fd, path))))
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_path_unlink_file(fd: i32, path: *const u8, len: usize) -> Errno {
        // SAFETY: WASI's path.
        answer(unsafe { text(path, len) }.and_then(|path| with(|d| d.remove(fd, path, false))))
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_path_remove_directory(fd: i32, path: *const u8, len: usize) -> Errno {
        // SAFETY: WASI's path.
        answer(unsafe { text(path, len) }.and_then(|path| with(|d| d.remove(fd, path, true))))
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_path_rename(fd: i32, path: *const u8, len: usize, to_fd: i32, to_path: *const u8, to_len: usize) -> Errno {
        // SAFETY: WASI's paths.
        let paths = unsafe { text(path, len).and_then(|from| Ok((from, text(to_path, to_len)?))) };
        answer(paths.and_then(|(from, to)| with(|d| d.rename((fd, from), (to_fd, to)))))
    }

    /// Memory has nothing to wait for.
    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_sync(_fd: i32) -> Errno {
        0
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_datasync(_fd: i32) -> Errno {
        0
    }

    #[unsafe(no_mangle)]
    extern "C" fn wasi_fd_fdstat_set_flags(_fd: i32, _flags: i32) -> Errno {
        0
    }

    /// There are no links to read.
    #[unsafe(no_mangle)]
    extern "C" fn wasi_path_readlink(fd: i32, path: *const u8, len: usize, _to: *mut u8, _room: usize, _used: *mut u8) -> Errno {
        // SAFETY: WASI's path.
        answer(unsafe { text(path, len) }.and_then(|path| with(|d| d.stat(fd, path))).and(Err(INVAL)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk() -> Disk {
        Disk::new(|| 7)
    }

    fn read_all(d: &mut Disk, path: &str) -> Result<Vec<u8>, Errno> {
        let fd = d.open(ROOT_FD, path, 0, false)?;
        let mut data = vec![0; d.stat_open(fd)?.size as usize];
        let n = d.read(fd, None, &mut data)?;
        assert_eq!(n, data.len());
        d.close(fd)?;
        Ok(data)
    }

    #[test]
    fn a_stored_file_is_read_back_with_its_folders_made() {
        let mut d = disk();
        d.store("/home/me/song.txt", b"la la".to_vec()).unwrap();
        assert_eq!(read_all(&mut d, "home/me/song.txt").unwrap(), b"la la");
        assert_eq!(read_all(&mut d, "home/../home/./me//song.txt").unwrap(), b"la la");
        assert!(d.stat(ROOT_FD, "home/me").unwrap().folder);
        assert_eq!(d.stat(ROOT_FD, "home/you").unwrap_err(), NOENT);
        assert_eq!(d.stat(ROOT_FD, "home/me/song.txt/").unwrap_err(), NOTDIR);
        assert_eq!(d.open(ROOT_FD, "home/me/song.txt/more", CREATE, false).unwrap_err(), NOTDIR);
    }

    #[test]
    fn reading_and_writing_move_on_and_a_place_given_does_not() {
        let mut d = disk();
        let fd = d.open(ROOT_FD, "a", CREATE, false).unwrap();
        d.write(fd, None, b"hello").unwrap();
        d.write(fd, Some(7), b"!").unwrap();
        d.write(fd, None, b" w").unwrap();
        assert_eq!(d.seek(fd, 0, 1).unwrap(), 7);
        d.seek(fd, 0, 0).unwrap();
        let mut b = [0; 20];
        assert_eq!(d.read(fd, None, &mut b).unwrap(), 8);
        assert_eq!(&b[..8], b"hello w!");
        assert_eq!(d.read(fd, None, &mut b).unwrap(), 0);
        assert_eq!(d.seek(fd, -100, 2).unwrap_err(), INVAL);
        d.touch(fd, None, Some(9)).unwrap();
        assert_eq!(d.stat(ROOT_FD, "a").unwrap(), Stat { id: 2, folder: false, size: 8, changed: 9 });
        d.resize(fd, 2).unwrap();
        d.close(fd).unwrap();
        let fd = d.open(ROOT_FD, "a", 0, true).unwrap();
        d.write(fd, None, b"y").unwrap();
        assert_eq!(read_all(&mut d, "a").unwrap(), b"hey");
        assert_eq!(d.close(99).unwrap_err(), BADF);
    }

    #[test]
    fn a_new_file_moved_over_an_old_one_replaces_it_and_its_reader_reads_on() {
        let mut d = disk();
        d.store("/song", b"old".to_vec()).unwrap();
        d.store("/song.new", b"new".to_vec()).unwrap();
        let reader = d.open(ROOT_FD, "song", 0, false).unwrap();
        d.rename((ROOT_FD, "song.new"), (ROOT_FD, "song")).unwrap();
        assert_eq!(read_all(&mut d, "song").unwrap(), b"new");
        let mut b = [0; 3];
        d.read(reader, None, &mut b).unwrap();
        assert_eq!(&b, b"old");
        let held = d.entries.len();
        d.close(reader).unwrap();
        assert_eq!(d.entries.len(), held - 1, "the old one is let go of");
        assert_eq!(d.list(ROOT_FD).unwrap().len(), 1);
    }

    #[test]
    fn a_folder_moves_whole_but_not_into_itself_or_over_a_full_one() {
        let mut d = disk();
        d.store("/a/b/c", vec![1]).unwrap();
        d.store("/full/x", vec![2]).unwrap();
        d.make_folder(ROOT_FD, "empty").unwrap();
        assert_eq!(d.rename((ROOT_FD, "a"), (ROOT_FD, "a/b/a")).unwrap_err(), INVAL);
        assert_eq!(d.rename((ROOT_FD, "a"), (ROOT_FD, "full")).unwrap_err(), NOTEMPTY);
        d.rename((ROOT_FD, "a"), (ROOT_FD, "empty")).unwrap();
        assert_eq!(read_all(&mut d, "empty/b/c").unwrap(), [1]);
        assert_eq!(d.stat(ROOT_FD, "a").unwrap_err(), NOENT);
    }

    #[test]
    fn what_is_removed_is_gone_and_a_full_folder_stays() {
        let mut d = disk();
        d.store("/a/b", vec![1]).unwrap();
        assert_eq!(d.remove(ROOT_FD, "a", true).unwrap_err(), NOTEMPTY);
        assert_eq!(d.remove(ROOT_FD, "a", false).unwrap_err(), ISDIR);
        assert_eq!(d.remove(ROOT_FD, "a/b", true).unwrap_err(), NOTDIR);
        d.remove(ROOT_FD, "a/b", false).unwrap();
        d.remove(ROOT_FD, "a", true).unwrap();
        assert_eq!(d.entries.len(), 1);
        assert_eq!(d.open(ROOT_FD, "b", CREATE | EXCLUSIVE, false).map(|_| ()), Ok(()));
        assert_eq!(d.open(ROOT_FD, "b", CREATE | EXCLUSIVE, false).unwrap_err(), EXIST);
    }

    /// Hands the changes over to `browser`, as `page/disk.js` keeps them; how many files and
    /// folders were written.
    fn keep(d: &mut Disk, browser: &mut BTreeMap<Id, (u64, Node)>) -> usize {
        let mut written = 0;
        loop {
            let c = d.changes(100);
            written += c.files.len() + c.folders.len();
            browser.extend(c.files.into_iter().map(|(id, changed, data)| (id, (changed, Node::File(data)))));
            browser.extend(c.folders.into_iter().map(|(id, changed, names)| (id, (changed, Node::Folder(names)))));
            browser.retain(|id, _| !c.gone.contains(id));
            d.handed(true);
            if !c.more {
                return written;
            }
        }
    }

    fn visit(browser: BTreeMap<Id, (u64, Node)>) -> Disk {
        let mut d = disk();
        for (id, (changed, node)) in browser {
            d.restore(id, changed, node);
        }
        d.restored();
        d
    }

    #[test]
    fn the_next_visit_finds_the_disk_as_it_was_kept() {
        let (mut d, mut browser) = (disk(), BTreeMap::new());
        d.store("/home/song/take.wav", vec![5; 80]).unwrap();
        d.store("/home/song/other.wav", vec![6; 80]).unwrap();
        d.store("/home/song/old", vec![1]).unwrap();
        d.store("/home/.cache/moody/peaks", vec![2]).unwrap();
        d.store("/tmp/part", vec![3]).unwrap();
        d.touch(ROOT_FD, Some("home/song/take.wav"), Some(12)).unwrap();
        // The root, home, song and its three files.
        assert_eq!(keep(&mut d, &mut browser), 6);
        assert!(!d.unkept());
        assert_eq!(keep(&mut d, &mut browser), 0, "nothing changed");
        // Only what changed is written again; what is moved goes on as it is.
        d.store("/home/song/new", vec![4]).unwrap();
        d.rename((ROOT_FD, "home/song/new"), (ROOT_FD, "home/song/old")).unwrap();
        d.rename((ROOT_FD, "home/song"), (ROOT_FD, "home/tune")).unwrap();
        d.rename((ROOT_FD, "tmp/part"), (ROOT_FD, "home/part")).unwrap();
        assert_eq!(keep(&mut d, &mut browser), 4, "two files and the two folders they went to");

        let mut d = visit(browser);
        assert_eq!(read_all(&mut d, "home/tune/take.wav").unwrap(), [5; 80]);
        assert_eq!(d.stat(ROOT_FD, "home/tune/take.wav").unwrap().changed, 12);
        assert_eq!(read_all(&mut d, "home/tune/old").unwrap(), [4]);
        assert_eq!(read_all(&mut d, "home/part").unwrap(), [3]);
        assert_eq!(d.list(ROOT_FD).unwrap().len(), 1, "no tmp");
        assert_eq!(d.stat(ROOT_FD, "home/.cache").unwrap_err(), NOENT);
        // A new file takes no number of an old one.
        d.store("/home/tune/more", vec![9]).unwrap();
        assert_eq!(read_all(&mut d, "home/tune/take.wav").unwrap(), [5; 80]);
    }

    #[test]
    fn a_large_file_is_kept_once_it_is_written() {
        let (mut d, mut browser) = (disk(), BTreeMap::new());
        let fd = d.open(ROOT_FD, "take.wav", CREATE, false).unwrap();
        d.write(fd, None, &vec![1; LARGE + 1]).unwrap();
        keep(&mut d, &mut browser);
        assert!(d.unkept());
        assert_eq!(browser.len(), 1, "the root alone");
        d.close(fd).unwrap();
        // Reading it holds nothing up.
        d.open(ROOT_FD, "take.wav", 0, false).unwrap();
        keep(&mut d, &mut browser);
        assert!(!d.unkept());
        assert_eq!(visit(browser).stat(ROOT_FD, "take.wav").unwrap().size, LARGE as u64 + 1);
    }

    #[test]
    fn a_folder_waits_for_its_files_and_what_could_not_be_kept_comes_again() {
        let mut d = disk();
        d.store("/a", vec![1; 80]).unwrap();
        d.store("/b", vec![2; 80]).unwrap();
        let first = d.changes(100);
        assert!(first.more && first.folders.is_empty() && first.files.len() == 1);
        d.handed(false);
        let (mut browser, a) = (BTreeMap::new(), first.files[0].0);
        assert_eq!(keep(&mut d, &mut browser), 3);
        d.remove(ROOT_FD, "a", false).unwrap();
        assert_eq!(d.changes(100).gone, [a]);
        d.handed(false);
        keep(&mut d, &mut browser);
        assert_eq!(browser.len(), 2);
    }

    #[test]
    fn a_visit_cut_short_leaves_no_name_without_a_file_and_no_file_without_a_name() {
        let (mut d, mut browser) = (disk(), BTreeMap::new());
        d.store("/a", vec![1]).unwrap();
        d.store("/b", vec![2]).unwrap();
        keep(&mut d, &mut browser);
        let a = d.stat(ROOT_FD, "a").unwrap().id;
        browser.remove(&a);
        browser.insert(50, (7, Node::File(vec![3])));
        let mut d = visit(browser);
        assert_eq!(d.stat(ROOT_FD, "a").unwrap_err(), NOENT);
        assert_eq!(read_all(&mut d, "b").unwrap(), [2]);
        assert_eq!(d.changes(100).gone, [50]);
    }
}
