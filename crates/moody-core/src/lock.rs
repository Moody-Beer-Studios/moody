//! The lock file (ARCHITECTURE §9): `.moody/lock` names who has a project open, so that a
//! second opener can tell and keep its hands off. It is a line of JSON with the process
//! id, the host name and the time. Disposable like the rest of `.moody/`.
//!
//! A lock is stale, and taken over silently, when its process is gone, when it is from
//! another host and older than a day, or when it cannot be read.

use crate::store::Store;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: u64 = 86_400;

/// Who holds a project that is open elsewhere.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub pid: u32,
    pub host: String,
}

/// Our claim on a project. Released, if still ours, when dropped.
#[derive(Debug)]
pub struct Lock {
    path: PathBuf,
}

impl Lock {
    /// Takes the lock of the project, or says who has it. A lock of our own process is
    /// ours to take again. If the file cannot be written the project opens all the same:
    /// the lock only guards against a second opener, it is not what keeps data safe.
    pub fn acquire(store: &Store) -> Result<Lock, Held> {
        let path = store.lock_file();
        let held = fs::read_to_string(&path).ok().and_then(|text| parse(&text)).filter(live);
        if let Some((held, _)) = held
            && (held.pid != std::process::id() || held.host != host())
        {
            return Err(held);
        }
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let line = json!({ "pid": std::process::id(), "host": host(), "time": now() });
        let _ = fs::write(&path, format!("{line}\n"));
        Ok(Lock { path })
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let ours = fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| parse(&text))
            .is_some_and(|(held, _)| held.pid == std::process::id() && held.host == host());
        if ours {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn parse(text: &str) -> Option<(Held, u64)> {
    let value: Value = serde_json::from_str(text.lines().next()?).ok()?;
    let pid = u32::try_from(value.get("pid")?.as_u64()?).ok()?;
    Some((Held { pid, host: value.get("host")?.as_str()?.to_string() }, value.get("time")?.as_u64()?))
}

/// Whether the lock still means something.
fn live((held, time): &(Held, u64)) -> bool {
    if held.host != host() {
        return now().saturating_sub(*time) < DAY;
    }
    alive(held.pid, *time)
}

#[cfg(unix)]
fn alive(pid: u32, _time: u64) -> bool {
    use std::process::{Command, Stdio};
    // `kill -0` through libc would do, but needs unsafe code and says no for a process
    // of another user; `ps` answers without either.
    Command::new("ps")
        .args(["-p", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(windows)]
fn alive(pid: u32, time: u64) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    // No console flashes up from the window's process.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // `tasklist` answers as `ps` does: a line for the process, quoted in CSV, or none.
    let listed = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match listed {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\"")),
        _ => now().saturating_sub(time) < DAY,
    }
}

/// Without a way to ask, a lock is live for a day.
#[cfg(not(any(unix, windows)))]
fn alive(_pid: u32, time: u64) -> bool {
    now().saturating_sub(time) < DAY
}

/// The name of this machine, as the lock file spells it.
#[cfg(unix)]
pub fn host_name() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: `gethostname` writes at most `buf.len()` bytes into the buffer it is given.
    let ok = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len() - 1) } == 0;
    let len = buf.iter().position(|&b| b == 0).unwrap_or(0);
    if ok && len > 0 { String::from_utf8_lossy(&buf[..len]).into_owned() } else { "unknown".into() }
}

#[cfg(not(unix))]
pub fn host_name() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "unknown".into())
}

fn host() -> String {
    host_name()
}
