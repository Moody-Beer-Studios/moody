//! Reads the trackpad's fingers for Moody on Linux, where only root may. Moody starts it with
//! `pkexec`, so the system asks the person first (`packaging/linux/trackpad`).
//!
//! It is small because it starts as root: it opens the trackpads and nothing else, becomes
//! the person who asked, and says fingers only while it holds the trackpad from everything
//! else. It ends with whoever started it.

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("moody-trackpad reads a trackpad on Linux only");
    std::process::exit(1);
}

#[cfg(target_os = "linux")]
fn main() {
    if let Err(why) = linux::run() {
        linux::say(&moody_trackpad::Said::Trouble(why));
        std::process::exit(1);
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use moody_trackpad::evdev::{Device, stdout, trackpads};
    use moody_trackpad::{LET_GO_AFTER, PLAY, REST, Said, VERSION};
    use std::io::{self, Read, Write};
    use std::os::fd::RawFd;
    use std::time::{Duration, Instant};

    /// How soon to look again whether the last finger has lifted, to take the trackpad.
    const TRY_AGAIN: Duration = Duration::from_millis(20);

    pub fn run() -> Result<(), String> {
        let found = trackpads();
        let opened: Vec<_> = found.iter().map(|p| Device::open(p)).collect();
        become_the_person()?;
        let why = opened.iter().find_map(|d| d.as_ref().err().map(|e| e.to_string()));
        let mut devices: Vec<(u32, Device)> = (0..).zip(opened.into_iter().flatten()).collect();
        if devices.is_empty() {
            return Err(match why {
                Some(why) => format!("the trackpad could not be opened: {why}"),
                None => "no trackpad was found that tells its fingers apart".into(),
            });
        }
        if !say(&Said::Ready(VERSION)) {
            return Ok(());
        }
        let mut asked: Option<Instant> = None;
        let mut heard = Vec::new();
        let mut lost = String::new();
        loop {
            // Moody hangs, or its window is hidden and draws no more: the trackpad goes back.
            asked = asked.filter(|at| at.elapsed() < LET_GO_AFTER);
            let mut waits = false;
            devices.retain_mut(|(id, d)| {
                let had = d.grabbed();
                let went = if asked.is_some() { d.grab() } else { d.let_go().map(|()| true) };
                // What a finger still down was holding ends.
                if had && !d.grabbed() {
                    say(&Said::Frame { device: *id, touches: Vec::new() });
                }
                waits |= matches!(went, Ok(false));
                went.map_err(|e| lost = e.to_string()).is_ok()
            });
            if devices.is_empty() {
                return Err(format!("the trackpad is gone: {lost}"));
            }

            let held: Vec<usize> = (0..devices.len()).filter(|n| devices[*n].1.grabbed()).collect();
            let mut fds = vec![0];
            fds.extend(held.iter().map(|n| devices[*n].1.fd()));
            let timeout = match asked {
                _ if waits => Some(TRY_AGAIN),
                Some(at) => Some(LET_GO_AFTER.saturating_sub(at.elapsed())),
                None => None,
            };
            let ready = wait(&fds, timeout).map_err(|e| e.to_string())?;

            if ready[0] {
                let mut bytes = [0; 256];
                match io::stdin().read(&mut bytes) {
                    Ok(0) => return Ok(()),
                    Ok(n) => heard.extend_from_slice(&bytes[..n]),
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => return Ok(()),
                }
                while let Some(end) = heard.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = heard.drain(..=end).collect();
                    match line.trim_ascii() {
                        l if l == PLAY.as_bytes() => asked = Some(Instant::now()),
                        l if l == REST.as_bytes() => asked = None,
                        _ => return Err("it was told something it does not know".into()),
                    }
                }
                if heard.len() > 256 {
                    return Err("it was told something it does not know".into());
                }
            }
            let mut gone = Vec::new();
            for (n, _) in held.iter().zip(&ready[1..]).filter(|(_, ready)| **ready) {
                let (id, device) = &mut devices[*n];
                match device.frames() {
                    Ok(frames) => {
                        for touches in frames {
                            if !say(&Said::Frame { device: *id, touches }) {
                                return Ok(());
                            }
                        }
                    }
                    Err(e) => {
                        lost = e.to_string();
                        gone.push(*id);
                    }
                }
            }
            devices.retain(|(id, _)| !gone.contains(id));
            for device in gone {
                say(&Said::Frame { device, touches: Vec::new() });
            }
        }
    }

    /// From root to the person `pkexec` asked for, for good; the trackpads stay open. Nothing
    /// of theirs can look inside and take the open trackpad: the process is not dumpable.
    fn become_the_person() -> Result<(), String> {
        // SAFETY: plain calls; `getpwuid`'s answer is read before anything else is called, on
        // the only thread.
        unsafe {
            if libc::geteuid() == 0 {
                let uid: libc::uid_t = std::env::var("PKEXEC_UID")
                    .ok()
                    .and_then(|uid| uid.parse().ok())
                    .filter(|uid| *uid != 0)
                    .ok_or("it is started by Moody, through pkexec")?;
                let person = libc::getpwuid(uid);
                if person.is_null() {
                    return Err("the system does not know who asks".into());
                }
                let gid = (*person).pw_gid;
                if libc::setgroups(0, std::ptr::null()) != 0
                    || libc::setresgid(gid, gid, gid) != 0
                    || libc::setresuid(uid, uid, uid) != 0
                    || libc::setuid(0) == 0
                {
                    return Err("it could not give up root".into());
                }
            }
            if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 || libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) != 0 {
                return Err("it could not close itself off".into());
            }
        }
        Ok(())
    }

    /// Which of `fds` have something to read, or have ended.
    fn wait(fds: &[RawFd], timeout: Option<Duration>) -> io::Result<Vec<bool>> {
        let mut polls: Vec<_> = fds.iter().map(|fd| libc::pollfd { fd: *fd, events: libc::POLLIN, revents: 0 }).collect();
        // Rounded up, or the last part of a millisecond is spent spinning.
        let ms = timeout.map_or(-1, |t| t.as_millis() as libc::c_int + 1);
        // SAFETY: the pointer and the count are the vector's own.
        if unsafe { libc::poll(polls.as_mut_ptr(), polls.len() as libc::nfds_t, ms) } < 0 {
            let why = io::Error::last_os_error();
            if why.kind() != io::ErrorKind::Interrupted {
                return Err(why);
            }
        }
        Ok(polls.iter().map(|p| p.revents != 0).collect())
    }

    /// Says a line; false when nobody listens any more. One that does not fit is dropped: a
    /// Moody that hangs must not hold this up, with the trackpad taken.
    pub fn say(said: &Said) -> bool {
        let mut poll = libc::pollfd { fd: 1, events: libc::POLLOUT, revents: 0 };
        // SAFETY: one descriptor, alive for the call.
        let room = unsafe { libc::poll(&mut poll, 1, 0) };
        if poll.revents & libc::POLLERR != 0 {
            return false;
        }
        room <= 0 || stdout().write_all(said.line().as_bytes()).is_ok()
    }
}
