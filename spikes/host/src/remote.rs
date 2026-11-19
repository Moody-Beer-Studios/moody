//! The host's side of a helper: the process, the talk with it, and the audio half that
//! plays a block through it.

use crate::shm::{self, Region};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub struct Helper {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<Value>,
    next: u64,
    /// What it reported unasked, oldest first.
    pub events: Vec<Value>,
    answers: Vec<Value>,
}

impl Helper {
    pub fn spawn() -> Helper {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("helper")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the helper starts");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if let Ok(v) = serde_json::from_str::<Value>(&line) {
                    if tx.send(v).is_err() {
                        break;
                    }
                }
            }
        });
        Helper { child, stdin, lines, next: 0, events: Vec::new(), answers: Vec::new() }
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Whether the process is still there.
    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Asks without waiting: the answer is for `answer` to find.
    pub fn send(&mut self, mut cmd: Value) -> u64 {
        self.next += 1;
        cmd["id"] = json!(self.next);
        let _ = writeln!(self.stdin, "{cmd}");
        self.next
    }

    /// Takes in what the helper said since.
    pub fn poll(&mut self) {
        while let Ok(v) = self.lines.try_recv() {
            self.sort(v);
        }
    }

    fn sort(&mut self, v: Value) {
        if v.get("event").is_some() { self.events.push(v) } else { self.answers.push(v) }
    }

    /// The answer to `id`, once it is there.
    pub fn answer(&mut self, id: u64) -> Option<Result<Value, String>> {
        self.poll();
        let at = self.answers.iter().position(|a| a["re"] == json!(id))?;
        let a = self.answers.remove(at);
        Some(match a["error"].as_str() {
            Some(e) => Err(e.to_owned()),
            None => Ok(a),
        })
    }

    /// Asks and waits for the answer, as only a spike's main thread may.
    pub fn call(&mut self, cmd: Value) -> Result<Value, String> {
        let id = self.send(cmd);
        self.wait(id)
    }

    pub fn wait(&mut self, id: u64) -> Result<Value, String> {
        let start = Instant::now();
        loop {
            if let Some(a) = self.answer(id) {
                return a;
            }
            if !self.alive() {
                return Err("the helper died".into());
            }
            if start.elapsed() > Duration::from_secs(60) {
                return Err("no answer in a minute".into());
            }
            if let Ok(v) = self.lines.recv_timeout(Duration::from_millis(20)) {
                self.sort(v);
            }
        }
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Where the time of one block through the helper went, in nanoseconds.
#[derive(Clone, Copy, Default)]
pub struct Hop {
    /// From asking to the helper's audio thread having it.
    pub wake: u64,
    /// The plug-in's own work.
    pub work: u64,
    /// From the helper being done to the host knowing.
    pub back: u64,
}

/// The audio half of a plug-in in a helper, as the host's audio thread holds it.
pub struct RemoteFx {
    region: Arc<Region>,
    seq: u32,
    pub spin_ns: u64,
}

impl RemoteFx {
    pub fn new(region: Arc<Region>, spin_ns: u64) -> RemoteFx {
        let seq = region.req.load(SeqCst);
        RemoteFx { region, seq, spin_ns }
    }

    /// Plays a block in place through the helper, waiting no longer than `deadline`. When
    /// the helper is not done by then, or is still behind from before, the block is left
    /// silent and none is given.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], deadline: u64) -> Option<Hop> {
        match self.ask(l, r) {
            Some(asked) => self.collect(l, r, asked, deadline),
            None => {
                l.fill(0.0);
                r.fill(0.0);
                None
            }
        }
    }

    /// Hands the helper a block and comes back at once with when: `collect` waits for it.
    /// None when the helper is still behind from before.
    pub fn ask(&mut self, l: &[f32], r: &[f32]) -> Option<u64> {
        let region = &*self.region;
        if region.done.load(SeqCst) != self.seq {
            return None;
        }
        // SAFETY: the helper is done with the last block and has not been asked for the next.
        let (sl, sr) = unsafe { region.block(l.len()) };
        sl.copy_from_slice(l);
        sr.copy_from_slice(r);
        region.frames.store(l.len() as u32, SeqCst);
        self.seq = self.seq.wrapping_add(1);
        let asked = shm::now();
        shm::post(&region.req, self.seq, &region.helper_parked);
        Some(asked)
    }

    pub fn collect(&mut self, l: &mut [f32], r: &mut [f32], asked: u64, deadline: u64) -> Option<Hop> {
        let region = &*self.region;
        let before = self.seq.wrapping_sub(1);
        if shm::wait(&region.done, before, &region.host_parked, self.spin_ns, Some(deadline)).is_none() {
            l.fill(0.0);
            r.fill(0.0);
            return None;
        }
        let heard = shm::now();
        // SAFETY: the helper said it is done with the block.
        let (sl, sr) = unsafe { region.block(l.len()) };
        l.copy_from_slice(sl);
        r.copy_from_slice(sr);
        let (seen, done) = (region.seen_ns.load(SeqCst), region.done_ns.load(SeqCst));
        Some(Hop { wake: seen.saturating_sub(asked), work: done.saturating_sub(seen), back: heard.saturating_sub(done) })
    }
}

/// A helper with the plug-in of `bundle` loaded and playing blocks of `block` frames.
pub struct Hosted {
    pub helper: Helper,
    pub region: Arc<Region>,
    pub loaded: Value,
    pub prepared: Value,
}

pub fn host(
    bundle: &str,
    id: Option<&str>,
    rate: f64,
    block: usize,
    helper_spin_ns: u64,
    state: Option<&str>,
) -> Result<Hosted, String> {
    host_in(bundle, id, rate, block, helper_spin_ns, state, None)
}

/// As `host`, with the helper's audio thread in `workgroup`, which is the host's own.
pub fn host_in(
    bundle: &str,
    id: Option<&str>,
    rate: f64,
    block: usize,
    helper_spin_ns: u64,
    state: Option<&str>,
    workgroup: Option<&shm::Workgroup>,
) -> Result<Hosted, String> {
    static TAG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let mut helper = Helper::spawn();
    let loaded = helper.call(json!({ "cmd": "load", "bundle": bundle, "plugin": id }))?;
    if let Some(state) = state {
        helper.call(json!({ "cmd": "restore", "state": state }))?;
    }
    let region = Arc::new(Region::create(TAG.fetch_add(1, SeqCst)));
    let tag = TAG.fetch_add(1, SeqCst);
    let meet = workgroup.map(|_| crate::ports::Rendezvous::new(tag).ok_or("no name for the helper to find")).transpose()?;
    let asked = helper
        .send(json!({ "cmd": "prepare", "rate": rate, "block": block, "shm": region.name, "spin_ns": helper_spin_ns,
        "workgroup": meet.as_ref().map(|m| m.name.clone()) }));
    if let (Some(meet), Some(wg)) = (&meet, workgroup) {
        let port = crate::ports::port_of(wg.0).ok_or("the workgroup has no port")?;
        if !meet.give(port) {
            return Err("the helper never asked for the workgroup".into());
        }
    }
    let prepared = helper.wait(asked);
    region.unlink();
    Ok(Hosted { helper, region, loaded, prepared: prepared? })
}
