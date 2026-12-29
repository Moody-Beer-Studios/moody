//! The trackpad's fingers on Linux, where only root may read them: a small helper
//! (`crates/moody-trackpad`) does, which `pkexec` starts once the person has said yes to the
//! system's question (a password, or a finger where the system takes one). It is asked once a
//! run. While the trackpad plays the helper takes it from the desktop, so the pointer stays
//! and nothing taps, scrolls or swipes.

use super::{Contact, Needs, Pads};
use eframe::egui;
use moody_trackpad::{PLAY, REST, SAY_EVERY, Said, VERSION};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Where the packages and `trackpad/install.sh` put it. Only root can write there: what runs
/// as root is never looked for anywhere else.
const HELPERS: [&str; 2] = ["/usr/local/lib/moody/moody-trackpad", "/usr/lib/moody/moody-trackpad"];
/// The helper's installer: in what the `.tar.gz` unpacks beside `bin/moody`, and in the source
/// from `target/release/moody`: how many folders up, and where from there.
const INSTALLERS: [(usize, &str); 2] = [(2, "share/moody/trackpad/install.sh"), (3, "packaging/linux/trackpad/install.sh")];
/// The kernel says nothing of a finger that lies still, and the pads count on frames to hear a
/// landing out and to repeat a held note: the last frame comes again this often.
const STILL: Duration = Duration::from_millis(8);
/// How long after a yes the window may take to come back to the front.
const COMES_BACK: Duration = Duration::from_secs(2);

#[derive(Default)]
enum State {
    #[default]
    Off,
    Asking,
    Ready(Instant),
}

#[derive(Default)]
struct Inner {
    state: State,
    /// The helper ends when this closes, and with Moody.
    tell: Option<ChildStdin>,
    /// When it was last told that the trackpad plays.
    said: Option<Instant>,
}

#[derive(Clone, Default)]
pub(super) struct Helper(Arc<Mutex<Inner>>);

impl Helper {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Starts the helper unless it runs, its frames going to `pads`.
    pub(super) fn listen(&self, pads: &Arc<Mutex<Pads>>) {
        self.listen_to(&HELPERS, pads);
    }

    fn listen_to(&self, helpers: &[&str], pads: &Arc<Mutex<Pads>>) {
        // It runs, or its installer does, which goes on as the helper: not there yet is not missing.
        if !matches!(self.inner().state, State::Off) {
            return;
        }
        let Some(helper) = helpers.iter().find(|p| Path::new(p).exists()) else {
            need(pads, Needs::Installing);
            return;
        };
        let mut ask = pkexec();
        ask.arg(helper);
        self.start(ask, pads, None);
    }

    /// Runs the installer, which goes on as the helper: one question for both.
    pub(super) fn set_up(&self, pads: &Arc<Mutex<Pads>>, needs: Option<Needs>) {
        let Some(installer) = installer() else { return };
        lock(pads).setting_up = needs;
        let mut ask = pkexec();
        ask.arg(installer).arg("--then-play");
        self.start(ask, pads, needs);
    }

    /// Runs `command` as the helper. `needs` is what is needed still when it never gets ready.
    fn start(&self, mut command: Command, pads: &Arc<Mutex<Pads>>, needs: Option<Needs>) {
        let mut inner = self.inner();
        if !matches!(inner.state, State::Off) {
            return;
        }
        let mut child = match command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn() {
            Ok(child) => child,
            Err(why) => {
                {
                    let mut pads = lock(pads);
                    (pads.needs, pads.setting_up) = (needs, None);
                }
                refuse(pads, format!("The system could not be asked for the trackpad: pkexec: {why}"));
                return;
            }
        };
        *inner = Inner { state: State::Asking, tell: child.stdin.take(), said: None };
        {
            let mut pads = lock(pads);
            (pads.trouble, pads.needs) = (None, None);
        }
        let (helper, pads) = (self.clone(), pads.clone());
        std::thread::spawn(move || helper.read(child, &pads, needs));
    }

    pub(super) fn asking(&self) -> bool {
        match self.inner().state {
            State::Off => false,
            State::Asking => true,
            State::Ready(at) => at.elapsed() < COMES_BACK,
        }
    }

    /// Tells the helper whether the trackpad plays, again and again while it does: it lets go
    /// of the trackpad when Moody falls silent.
    pub(super) fn play(&self, plays: bool, ctx: &egui::Context) {
        let mut inner = self.inner();
        if !matches!(inner.state, State::Ready(_)) {
            return;
        }
        let word = match (plays, inner.said) {
            (true, Some(at)) if at.elapsed() < SAY_EVERY => None,
            (true, _) => Some(PLAY),
            (false, Some(_)) => Some(REST),
            (false, None) => None,
        };
        if let Some(word) = word {
            inner.said = plays.then(Instant::now);
            // One that has gone is found out where it is read.
            if let Some(tell) = &mut inner.tell {
                let _ = tell.write_all(format!("{word}\n").as_bytes());
            }
        }
        if plays {
            ctx.request_repaint_after(SAY_EVERY);
        }
    }

    /// The helper's life, on a thread of its own.
    fn read(&self, mut child: Child, pads: &Mutex<Pads>, needs: Option<Needs>) {
        let mut trouble = None;
        if let Some(out) = child.stdout.take() {
            trouble = self.follow(out, pads);
        }
        // Closes what it listens to, so that it ends.
        *self.inner() = Inner::default();
        let code = child.wait().ok().and_then(|s| s.code());
        let why = trouble.map(|why| format!("The trackpad cannot be read: {why}")).unwrap_or_else(|| match code {
            Some(126) => "The trackpad was not given to Moody: Fingers play asks again".into(),
            Some(127) => "The system did not let Moody read the trackpad: Fingers play asks again".into(),
            _ => "The trackpad's helper stopped: Fingers play starts it again".into(),
        });
        log::info!("trackpad: {why}");
        {
            let mut pads = lock(pads);
            let ready = std::mem::take(&mut pads.taken);
            pads.needs = pads.needs.or(needs.filter(|_| !ready));
            pads.setting_up = None;
        }
        refuse(pads, why);
    }

    /// Its lines until it ends, and why it did where it says so.
    fn follow(&self, mut out: impl Read + AsRawFd, pads: &Mutex<Pads>) -> Option<String> {
        let mut down: BTreeMap<u32, Vec<Contact>> = BTreeMap::new();
        let mut heard: Vec<u8> = Vec::new();
        let mut trouble = None;
        loop {
            let still = down.values().any(|c| !c.is_empty());
            let mut poll = libc::pollfd { fd: out.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            let ms = if still { STILL.as_millis() as libc::c_int } else { -1 };
            // SAFETY: one descriptor, alive for the call.
            if unsafe { libc::poll(&mut poll, 1, ms) } == 0 {
                for (device, contacts) in &down {
                    feed(pads, *device, contacts);
                }
                continue;
            }
            let mut bytes = [0; 4096];
            match out.read(&mut bytes) {
                Ok(0) => break,
                Ok(n) => heard.extend_from_slice(&bytes[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
            while let Some(end) = heard.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = heard.drain(..=end).collect();
                match Said::read(&String::from_utf8_lossy(&line)) {
                    Some(Said::Ready(VERSION)) => {
                        self.inner().state = State::Ready(Instant::now());
                        lock(pads).ready();
                    }
                    Some(Said::Ready(_)) => {
                        need(pads, Needs::Updating);
                        return Some("its helper is another version's".into());
                    }
                    Some(Said::Trouble(why)) => trouble = Some(why),
                    Some(Said::Frame { device, touches }) => {
                        let contacts: Vec<Contact> = touches
                            .iter()
                            .map(|t| Contact { id: u64::from(device) << 32 | u64::from(t.id), x: t.x, y: t.y, size: t.size() })
                            .collect();
                        feed(pads, device, &contacts);
                        down.insert(device, contacts);
                    }
                    None => log::warn!("trackpad: a line that says nothing"),
                }
            }
        }
        for device in down.into_keys() {
            feed(pads, device, &[]);
        }
        trouble
    }
}

fn lock(pads: &Mutex<Pads>) -> MutexGuard<'_, Pads> {
    pads.lock().unwrap_or_else(|e| e.into_inner())
}

fn feed(pads: &Mutex<Pads>, device: u32, contacts: &[Contact]) {
    let mut pads = lock(pads);
    let now = pads.now();
    pads.frame(now, Some(device), contacts);
}

fn need(pads: &Mutex<Pads>, needs: Needs) {
    let mut pads = lock(pads);
    pads.needs = Some(needs);
    if let Some(ctx) = &pads.repaint {
        ctx.request_repaint();
    }
}

fn pkexec() -> Command {
    let mut pkexec = Command::new("pkexec");
    // Without a desktop to ask, no question in the terminal Moody was started from.
    pkexec.arg("--disable-internal-agent");
    pkexec
}

/// The installer that came with this Moody. The `.deb` has none: it brings the helper.
pub(super) fn installer() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    INSTALLERS.iter().find_map(|(up, at)| exe.ancestors().nth(*up).map(|dir| dir.join(at)).filter(|p| p.is_file()))
}

fn refuse(pads: &Mutex<Pads>, why: String) {
    lock(pads).refuse(why);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in for `pkexec` and the helper: a shell script that says its lines.
    fn started(script: &str) -> (Helper, Arc<Mutex<Pads>>) {
        let pads = Arc::new(Mutex::new(Pads { playing: true, pitches: vec![vec![36]; 8], ..Pads::default() }));
        let helper = Helper::default();
        let mut sh = Command::new("sh");
        sh.arg("-c").arg(script);
        helper.start(sh, &pads, None);
        (helper, pads)
    }

    fn until(what: &str, is: impl Fn() -> bool) {
        let from = Instant::now();
        while !is() {
            assert!(from.elapsed() < Duration::from_secs(20), "never: {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_finger_that_lies_still_hits_and_is_held_until_it_lifts() {
        // Told that the trackpad plays, one frame and no more until it is told to rest.
        let (helper, pads) =
            started("echo ready 1; read a; echo frame 0 7:0.1:0.1:30:20:0; read b; echo \"frame 0\"; echo trouble $a $b; read c");
        let ctx = egui::Context::default();
        assert!(helper.asking());
        until("a hit", || {
            helper.play(true, &ctx);
            !lock(&pads).take_hits().is_empty()
        });
        assert_eq!(lock(&pads).held_pads().len(), 1);
        assert!(!lock(&pads).busy(), "a mouse's click is its own: the desktop hears no trackpad");
        helper.play(false, &ctx);
        until("a lift", || lock(&pads).down() == 0);
    }

    #[test]
    fn a_no_is_said_once_and_the_next_time_asks_again() {
        let (helper, pads) = started("exit 126");
        until("a no", || lock(&pads).refused);
        let said = lock(&pads).take_refused().expect("why");
        assert!(said.contains("not given to Moody"), "{said}");
        assert_eq!(lock(&pads).take_refused(), None);
        assert!(!helper.asking());
        let mut sh = Command::new("sh");
        sh.arg("-c").arg("echo ready 1; read a");
        helper.start(sh, &pads, None);
        until("a yes", || lock(&pads).taken);
        assert_eq!(lock(&pads).trouble, None);
    }

    #[test]
    fn a_helper_of_another_version_is_not_listened_to() {
        let (_helper, pads) = started("echo ready 999; read a");
        until("a refusal", || lock(&pads).refused);
        assert!(!lock(&pads).taken);
        assert_eq!(lock(&pads).needs, Some(Needs::Updating), "the view offers to update it");
    }

    #[test]
    fn while_it_is_being_set_up_it_is_not_missing() {
        let (helper, pads) = started("read a; echo ready 1; read b");
        // The view plays from the click on, and asks for the helper, which is not there yet.
        helper.listen_to(&["/nowhere/moody-trackpad"], &pads);
        assert_eq!(lock(&pads).needs, None, "the installer is at it");
        helper.inner().tell.as_mut().expect("it listens").write_all(b"go\n").expect("it is told");
        until("it is set up", || lock(&pads).taken);
        assert_eq!(lock(&pads).needs, None);
    }

    #[test]
    fn a_no_to_setting_it_up_leaves_it_to_set_up() {
        let (helper, pads) = started("exit 0");
        until("the first ends", || lock(&pads).take_refused().is_some());
        let run = |script: &str| {
            let mut sh = Command::new("sh");
            sh.arg("-c").arg(script);
            helper.start(sh, &pads, Some(Needs::Installing));
        };
        run("exit 126");
        until("a no", || lock(&pads).take_refused().is_some());
        assert_eq!(lock(&pads).needs, Some(Needs::Installing));
        run("echo ready 1; read a");
        until("a yes", || lock(&pads).taken);
        assert_eq!(lock(&pads).needs, None);
    }
}
