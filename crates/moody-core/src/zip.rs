//! A `.zip` of whole files, written and read: what a shared song is sent in (`share.rs`).
//! Nothing is packed smaller, as recordings hardly shrink, so any computer opens it as fast
//! as it copies. Files and archives over 4 GB are written the ZIP64 way.

use flate2::Crc;
use std::fs;
use std::io::{self, Error, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path};

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const END_64: u32 = 0x0606_4b50;
const END_64_AT: u32 = 0x0706_4b50;
/// What a field of 32 bits holds when its number is in the ZIP64 part.
const FULL: u32 = u32::MAX;
/// The names are UTF-8.
const UTF8: u16 = 1 << 11;

/// Told of the bytes as they pass; false stops the work.
pub type Told<'a> = &'a mut dyn FnMut(u64) -> bool;

fn cancelled() -> Error {
    Error::new(ErrorKind::Interrupted, "cancelled")
}

/// Whether an error is a stop that was asked for.
pub fn is_cancelled(e: &Error) -> bool {
    e.kind() == ErrorKind::Interrupted
}

struct Entry {
    name: String,
    crc: u32,
    size: u64,
    at: u64,
}

pub struct Writer<W> {
    out: W,
    entries: Vec<Entry>,
    /// The date and time every file gets, as DOS writes them.
    stamp: (u16, u16),
}

fn put(out: &mut Vec<u8>, fields: &[(u64, usize)]) {
    for (value, bytes) in fields {
        out.extend(&value.to_le_bytes()[..*bytes]);
    }
}

impl<W: Write + Seek> Writer<W> {
    /// `now` is the local year, month, day, hour, minute and second (`local_time`).
    pub fn new(out: W, now: (i32, u32, u32, u32, u32, u32)) -> Self {
        let (year, month, day, hour, minute, second) = now;
        let date = ((year - 1980).clamp(0, 127) as u32) << 9 | month << 5 | day;
        let time = (hour << 11) | (minute << 5) | (second / 2);
        Writer { out, entries: Vec::new(), stamp: (time as u16, date as u16) }
    }

    /// Adds a file called `name`, folders before it with `/`, of about `size` bytes.
    pub fn add(&mut self, name: &str, from: &mut dyn Read, size: u64, told: Told) -> io::Result<()> {
        let at = self.out.stream_position()?;
        // Room for the long sizes is made before the file is read; its true size is put in after.
        let long = size >= FULL as u64 / 2;
        let mut head = Vec::new();
        let (time, date) = (self.stamp.0 as u64, self.stamp.1 as u64);
        let need = if long { 45 } else { 20 };
        let short = if long { FULL as u64 } else { 0 };
        put(&mut head, &[(LOCAL as u64, 4), (need, 2), (UTF8 as u64, 2), (0, 2), (time, 2), (date, 2)]);
        put(&mut head, &[(0, 4), (short, 4), (short, 4), (name.len() as u64, 2), (if long { 20 } else { 0 }, 2)]);
        head.extend(name.as_bytes());
        if long {
            put(&mut head, &[(1, 2), (16, 2), (0, 8), (0, 8)]);
        }
        self.out.write_all(&head)?;
        let (crc, size) = copy(from, &mut self.out, told)?;
        let end = self.out.stream_position()?;
        self.out.seek(SeekFrom::Start(at + 14))?;
        self.out.write_all(&crc.to_le_bytes())?;
        if long {
            self.out.seek(SeekFrom::Start(at + head.len() as u64 - 16))?;
            self.out.write_all(&[size.to_le_bytes(), size.to_le_bytes()].concat())?;
        } else {
            let size = u32::try_from(size).map_err(|_| Error::other(format!("{name} grew while it was read")))?;
            self.out.write_all(&[size.to_le_bytes(), size.to_le_bytes()].concat())?;
        }
        self.out.seek(SeekFrom::Start(end))?;
        self.entries.push(Entry { name: name.into(), crc, size, at });
        Ok(())
    }

    /// Writes the list of what is in it, without which it is no archive.
    pub fn finish(mut self) -> io::Result<W> {
        let start = self.out.stream_position()?;
        let (time, date) = (self.stamp.0 as u64, self.stamp.1 as u64);
        let mut list = Vec::new();
        for e in &self.entries {
            let mut long = Vec::new();
            let mut short = |value: u64| {
                if value < FULL as u64 {
                    return value;
                }
                long.extend(value.to_le_bytes());
                FULL as u64
            };
            // In this order in the ZIP64 part: the size, the size as packed, the place.
            let (size, packed, at) = (short(e.size), short(e.size), short(e.at));
            let need = if long.is_empty() { 20 } else { 45 };
            // Made on Unix, so that the files get the rights of an ordinary one.
            put(&mut list, &[(CENTRAL as u64, 4), (3 << 8 | 45, 2), (need, 2), (UTF8 as u64, 2), (0, 2), (time, 2), (date, 2)]);
            let extra = if long.is_empty() { 0 } else { long.len() as u64 + 4 };
            put(&mut list, &[(e.crc as u64, 4), (packed, 4), (size, 4), (e.name.len() as u64, 2), (extra, 2), (0, 2), (0, 2)]);
            put(&mut list, &[(0, 2), (0o100_644 << 16, 4), (at, 4)]);
            list.extend(e.name.as_bytes());
            if !long.is_empty() {
                put(&mut list, &[(1, 2), (long.len() as u64, 2)]);
                list.extend(long);
            }
        }
        let (count, size) = (self.entries.len() as u64, list.len() as u64);
        let mut end = Vec::new();
        if count >= u16::MAX as u64 || start >= FULL as u64 || size >= FULL as u64 {
            put(&mut end, &[(END_64 as u64, 4), (44, 8), (3 << 8 | 45, 2), (45, 2), (0, 4), (0, 4)]);
            put(&mut end, &[(count, 8), (count, 8), (size, 8), (start, 8)]);
            put(&mut end, &[(END_64_AT as u64, 4), (0, 4), (start + size, 8), (1, 4)]);
        }
        let few = count.min(u16::MAX as u64);
        put(&mut end, &[(END as u64, 4), (0, 2), (0, 2), (few, 2), (few, 2)]);
        put(&mut end, &[(size.min(FULL as u64), 4), (start.min(FULL as u64), 4), (0, 2)]);
        self.out.write_all(&list)?;
        self.out.write_all(&end)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// Copies all of `from`, giving its checksum and size.
fn copy(from: &mut dyn Read, to: &mut dyn Write, told: Told) -> io::Result<(u32, u64)> {
    let mut crc = Crc::new();
    let mut size = 0;
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let n = match from.read(&mut buffer) {
            Ok(0) => return Ok((crc.sum(), size)),
            Ok(n) => n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        crc.update(&buffer[..n]);
        to.write_all(&buffer[..n])?;
        size += n as u64;
        if !told(n as u64) {
            return Err(cancelled());
        }
    }
}

fn broken(why: &str) -> Error {
    Error::new(ErrorKind::InvalidData, format!("not a whole archive: {why}"))
}

fn number(bytes: &[u8], at: usize, len: usize) -> io::Result<u64> {
    let part = bytes.get(at..at + len).ok_or_else(|| broken("it ends too soon"))?;
    let mut whole = [0; 8];
    whole[..len].copy_from_slice(part);
    Ok(u64::from_le_bytes(whole))
}

/// The files in the archive at `path`, of those `Writer` makes.
fn entries(file: &mut fs::File) -> io::Result<Vec<Entry>> {
    let len = file.seek(SeekFrom::End(0))?;
    let from = len.saturating_sub(22 + 20 + 56);
    file.seek(SeekFrom::Start(from))?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail)?;
    let end = tail.len().checked_sub(22).ok_or_else(|| broken("it is too short"))?;
    if number(&tail, end, 4)? != END as u64 {
        return Err(broken("its list is not there"));
    }
    let (mut size, mut start) = (number(&tail, end + 12, 4)?, number(&tail, end + 16, 4)?);
    let long = end.checked_sub(20).filter(|at| number(&tail, *at, 4).is_ok_and(|n| n == END_64_AT as u64));
    if let Some(at) = long {
        let at = (number(&tail, at + 8, 8)?).checked_sub(from).ok_or_else(|| broken("its list is not there"))? as usize;
        (size, start) = (number(&tail, at + 40, 8)?, number(&tail, at + 48, 8)?);
    }
    if start.checked_add(size).is_none_or(|end| end > len) {
        return Err(broken("its list is not there"));
    }
    file.seek(SeekFrom::Start(start))?;
    let mut list = vec![0; size as usize];
    file.read_exact(&mut list)?;
    let (mut out, mut at) = (Vec::new(), 0);
    while at < list.len() {
        if number(&list, at, 4)? != CENTRAL as u64 {
            return Err(broken("its list makes no sense"));
        }
        let field = |offset, len| number(&list, at + offset, len);
        let (name_len, extra, comment) = (field(28, 2)? as usize, field(30, 2)? as usize, field(32, 2)? as usize);
        let name = list.get(at + 46..at + 46 + name_len).ok_or_else(|| broken("it ends too soon"))?;
        let mut long = at + 46 + name_len + 4;
        let mut whole = |short: u64| -> io::Result<u64> {
            if short != FULL as u64 {
                return Ok(short);
            }
            long += 8;
            number(&list, long - 8, 8)
        };
        let size = whole(field(24, 4)?)?;
        whole(field(20, 4)?)?;
        let place = whole(field(42, 4)?)?;
        let name = String::from_utf8(name.to_vec()).map_err(|_| broken("a name in it is not UTF-8"))?;
        out.push(Entry { name, crc: field(16, 4)? as u32, size, at: place });
        at += 46 + name_len + extra + comment;
    }
    Ok(out)
}

/// Unpacks an archive of `Writer`'s into the folder `into`, checking each file's checksum.
pub fn unpack(archive: &Path, into: &Path, told: Told) -> io::Result<()> {
    let mut file = fs::File::open(archive)?;
    for e in entries(&mut file)? {
        let name = Path::new(&e.name);
        if name.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(broken("a file in it would land outside its folder"));
        }
        let mut head = [0; 30];
        file.seek(SeekFrom::Start(e.at))?;
        file.read_exact(&mut head)?;
        if number(&head, 0, 4)? != LOCAL as u64 {
            return Err(broken("a file is not where its list says"));
        }
        file.seek(SeekFrom::Current((number(&head, 26, 2)? + number(&head, 28, 2)?) as i64))?;
        let to = into.join(name);
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir)?;
        }
        let (crc, size) = copy(&mut Read::by_ref(&mut file).take(e.size), &mut fs::File::create(&to)?, told)?;
        if (crc, size) != (e.crc, e.size) {
            return Err(broken(&format!("{} is damaged", e.name)));
        }
    }
    Ok(())
}
