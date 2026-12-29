//! A trackpad as the kernel has it (evdev, multitouch protocol B): which devices are one,
//! taking it from everything else, and its events made into frames of fingers.

use crate::Touch;
use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::path::{Path, PathBuf};

// linux/input-event-codes.h
const EV_SYN: u16 = 0;
const EV_ABS: u16 = 3;
const SYN_REPORT: u16 = 0;
const SYN_DROPPED: u16 = 3;
const PROP_POINTER: usize = 0;
const PROP_DIRECT: usize = 1;
const BTN_MOUSE: usize = 0x110;
const BTN_TOOL_FINGER: usize = 0x145;
const BTN_TOUCH: usize = 0x14a;
const KEY_MAX: usize = 0x2ff;
const SLOT: u16 = 0x2f;
const TOUCH_MAJOR: u16 = 0x30;
const TOUCH_MINOR: u16 = 0x31;
const POSITION_X: u16 = 0x35;
const POSITION_Y: u16 = 0x36;
const TOOL_TYPE: u16 = 0x37;
const TRACKING_ID: u16 = 0x39;
const PRESSURE: u16 = 0x3a;
const TOOL_PALM: i32 = 2;

/// `_IOC(dir, 'E', nr, size)` as every system Moody runs on numbers it.
const fn ioc(dir: u32, nr: u32, size: usize) -> u32 {
    (dir << 30) | ((size as u32) << 16) | ((b'E' as u32) << 8) | nr
}
const READ: u32 = 2;
const EVIOCGRAB: u32 = ioc(1, 0x90, size_of::<libc::c_int>());

/// Whether `bit` is set in a mask as sysfs writes one: words in hex, the highest first.
fn has(mask: &str, bit: usize) -> bool {
    let per = libc::c_ulong::BITS as usize;
    mask.split_whitespace()
        .rev()
        .nth(bit / per)
        .and_then(|w| u64::from_str_radix(w, 16).ok())
        .is_some_and(|w| w >> (bit % per) & 1 == 1)
}

/// Whether a device is a trackpad that tells its fingers apart, from its masks in sysfs. Not a
/// touchscreen (`PROP_DIRECT`), and never a keyboard.
pub fn is_trackpad(properties: &str, abs: &str, key: &str) -> bool {
    has(properties, PROP_POINTER)
        && !has(properties, PROP_DIRECT)
        && [SLOT, POSITION_X, POSITION_Y, TRACKING_ID].iter().all(|c| has(abs, *c as usize))
        && has(key, BTN_TOUCH)
        && has(key, BTN_TOOL_FINGER)
}

/// The trackpads there are. Found in sysfs, so that no other device is ever opened.
pub fn trackpads() -> Vec<PathBuf> {
    let Ok(dir) = std::fs::read_dir("/sys/class/input") else { return Vec::new() };
    let mut found: Vec<PathBuf> = dir
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("event"))
        .filter(|e| {
            let read = |what: &str| std::fs::read_to_string(e.path().join("device").join(what)).unwrap_or_default();
            is_trackpad(&read("properties"), &read("capabilities/abs"), &read("capabilities/key"))
        })
        .map(|e| Path::new("/dev/input").join(e.file_name()))
        .collect();
    found.sort();
    found
}

#[derive(Clone, Copy, Debug)]
struct Slot {
    /// −1: no finger.
    tracking: i32,
    x: i32,
    y: i32,
    major: i32,
    minor: i32,
    pressure: i32,
    tool: i32,
}

const EMPTY: Slot = Slot { tracking: -1, x: 0, y: 0, major: 0, minor: 0, pressure: 0, tool: 0 };

/// The fingers as the events have told them so far.
#[derive(Debug)]
pub struct Fingers {
    slots: Vec<Slot>,
    at: usize,
    x: (i32, i32),
    y: (i32, i32),
    /// It says how big or how hard a contact is: one with neither only hovers.
    sized: bool,
}

/// What an event asks for.
#[derive(Debug, PartialEq)]
pub enum Next {
    More,
    /// The frame is whole.
    Frame,
    /// Events were lost: the state must be read again.
    Lost,
}

impl Fingers {
    /// `x` and `y` are the least and most the trackpad reports.
    pub fn new(slots: usize, x: (i32, i32), y: (i32, i32), sized: bool) -> Fingers {
        Fingers { slots: vec![EMPTY; slots.clamp(1, 64)], at: 0, x, y, sized }
    }

    pub fn event(&mut self, kind: u16, code: u16, value: i32) -> Next {
        match (kind, code) {
            (EV_SYN, SYN_REPORT) => return Next::Frame,
            (EV_SYN, SYN_DROPPED) => return Next::Lost,
            (EV_ABS, SLOT) => self.at = value.max(0) as usize,
            (EV_ABS, _) => self.set(self.at, code, value),
            _ => {}
        }
        Next::More
    }

    fn set(&mut self, slot: usize, code: u16, value: i32) {
        let Some(slot) = self.slots.get_mut(slot) else { return };
        match code {
            TRACKING_ID => slot.tracking = value,
            POSITION_X => slot.x = value,
            POSITION_Y => slot.y = value,
            TOUCH_MAJOR => slot.major = value,
            TOUCH_MINOR => slot.minor = value,
            PRESSURE => slot.pressure = value,
            TOOL_TYPE => slot.tool = value,
            _ => {}
        }
    }

    /// The fingers down now; a palm and a finger that hovers are none.
    pub fn touches(&self) -> Vec<Touch> {
        let part = |v: i32, (lo, hi): (i32, i32)| ((v - lo) as f32 / (hi - lo).max(1) as f32).clamp(0.0, 1.0);
        self.slots
            .iter()
            .filter(|s| s.tracking >= 0 && s.tool != TOOL_PALM && (!self.sized || s.major > 0 || s.pressure > 0))
            .map(|s| Touch {
                id: s.tracking as u32,
                x: part(s.x, self.x),
                // The kernel counts from the far edge.
                y: 1.0 - part(s.y, self.y),
                major: s.major,
                minor: s.minor,
                pressure: s.pressure,
            })
            .collect()
    }
}

/// A trackpad, open.
pub struct Device {
    file: File,
    fingers: Fingers,
    grabbed: bool,
}

impl Device {
    pub fn open(path: &Path) -> io::Result<Device> {
        use std::os::unix::fs::OpenOptionsExt;
        let file = File::options().read(true).custom_flags(libc::O_NONBLOCK).open(path)?;
        let fd = file.as_raw_fd();
        let slots = range(fd, SLOT)?.1.max(0) as usize + 1;
        let sized = [TOUCH_MAJOR, PRESSURE].iter().any(|c| range(fd, *c).is_ok_and(|(lo, hi)| hi > lo));
        let fingers = Fingers::new(slots, range(fd, POSITION_X)?, range(fd, POSITION_Y)?, sized);
        Ok(Device { file, fingers, grabbed: false })
    }

    pub fn fd(&self) -> RawFd {
        self.file.as_raw_fd()
    }

    pub fn grabbed(&self) -> bool {
        self.grabbed
    }

    /// Takes the trackpad from everything else, once nothing touches or clicks it: the desktop
    /// would never hear a finger that is down now lift. Whether it is taken.
    pub fn grab(&mut self) -> io::Result<bool> {
        if self.grabbed {
            return Ok(true);
        }
        if self.touched()? {
            return Ok(false);
        }
        self.set_grab(true)?;
        // One landed in between, and the desktop may have heard it.
        if self.touched()? {
            self.set_grab(false)?;
            return Ok(false);
        }
        // What came before it was taken is nobody's here: only what is down from now on.
        self.drain()?;
        self.read_again()?;
        self.grabbed = true;
        Ok(true)
    }

    pub fn let_go(&mut self) -> io::Result<()> {
        if self.grabbed {
            self.grabbed = false;
            self.set_grab(false)?;
        }
        Ok(())
    }

    fn set_grab(&self, on: bool) -> io::Result<()> {
        // SAFETY: EVIOCGRAB takes a plain number, not a pointer.
        done(unsafe { libc::ioctl(self.fd(), EVIOCGRAB as _, libc::c_int::from(on)) })
    }

    /// A finger or a button is down.
    fn touched(&self) -> io::Result<bool> {
        let mut keys = [0u8; KEY_MAX / 8 + 1];
        read_into(self.fd(), 0x18, &mut keys)?;
        let down = |bit: usize| keys[bit / 8] >> (bit % 8) & 1 == 1;
        Ok(down(BTN_TOUCH) || (0..8).any(|n| down(BTN_MOUSE + n)))
    }

    fn drain(&mut self) -> io::Result<()> {
        while !read_events(&self.file)?.is_empty() {}
        Ok(())
    }

    /// The whole state from the kernel: at the start, and when events were lost.
    fn read_again(&mut self) -> io::Result<()> {
        let n = self.fingers.slots.len();
        self.fingers.slots.fill(EMPTY);
        for code in [TRACKING_ID, POSITION_X, POSITION_Y, TOUCH_MAJOR, TOUCH_MINOR, PRESSURE, TOOL_TYPE] {
            // The code asked for, then a value a slot.
            let mut ask = vec![0i32; n + 1];
            ask[0] = code.into();
            // An axis the trackpad has not got stays 0; without tracking there are no fingers.
            if read_into(self.fd(), 0x0a, &mut ask).is_err() {
                continue;
            }
            for (slot, value) in ask[1..].iter().enumerate() {
                self.fingers.set(slot, code, *value);
            }
        }
        self.fingers.at = absinfo(self.fd(), SLOT)?[0].max(0) as usize;
        Ok(())
    }

    /// The frames that came since the last look.
    pub fn frames(&mut self) -> io::Result<Vec<Vec<Touch>>> {
        let mut out = Vec::new();
        loop {
            let events = read_events(&self.file)?;
            if events.is_empty() {
                return Ok(out);
            }
            for e in events {
                match self.fingers.event(e.type_, e.code, e.value) {
                    Next::More => {}
                    Next::Frame => out.push(self.fingers.touches()),
                    Next::Lost => {
                        self.drain()?;
                        self.read_again()?;
                        out.push(self.fingers.touches());
                        break;
                    }
                }
            }
        }
    }
}

fn done(result: libc::c_int) -> io::Result<()> {
    if result < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// An evdev ioctl that fills `into`.
fn read_into<T: Copy>(fd: RawFd, nr: u32, into: &mut [T]) -> io::Result<()> {
    // SAFETY: the request names the size of `into`, which the kernel writes no further than;
    // it is called with whole numbers only, which any bytes make.
    done(unsafe { libc::ioctl(fd, ioc(READ, nr, size_of_val(into)) as _, into.as_mut_ptr()) })
}

/// value, minimum, maximum, fuzz, flat, resolution.
fn absinfo(fd: RawFd, code: u16) -> io::Result<[i32; 6]> {
    let mut info = [0i32; 6];
    read_into(fd, 0x40 + u32::from(code), &mut info)?;
    Ok(info)
}

fn range(fd: RawFd, code: u16) -> io::Result<(i32, i32)> {
    absinfo(fd, code).map(|i| (i[1], i[2]))
}

/// The events that wait, up to 64; none when there are none.
fn read_events(file: &File) -> io::Result<Vec<libc::input_event>> {
    // SAFETY: whole numbers only, for which zero is a value.
    let mut events: [libc::input_event; 64] = unsafe { std::mem::zeroed() };
    // SAFETY: the kernel writes whole events, no more than the buffer's size.
    let n = unsafe { libc::read(file.as_raw_fd(), events.as_mut_ptr().cast(), size_of_val(&events)) };
    if n < 0 {
        let why = io::Error::last_os_error();
        return match why.kind() {
            io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted => Ok(Vec::new()),
            _ => Err(why),
        };
    }
    Ok(events[..n as usize / size_of::<libc::input_event>()].to_vec())
}

/// Standard output, unbuffered: a line is one write.
pub fn stdout() -> std::mem::ManuallyDrop<File> {
    // SAFETY: descriptor 1 is open for the life of the process, and never closed here.
    std::mem::ManuallyDrop::new(unsafe { File::from_raw_fd(1) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EV_KEY: u16 = 1;

    fn feed(f: &mut Fingers, events: &[(u16, i32)]) -> Vec<Touch> {
        for (code, value) in events {
            assert_eq!(f.event(EV_ABS, *code, *value), Next::More);
        }
        assert_eq!(f.event(EV_SYN, SYN_REPORT, 0), Next::Frame);
        f.touches()
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn a_macbook_s_trackpad_is_one_and_its_click_a_keyboard_and_a_touchscreen_are_not() {
        // As an M1 MacBook Air has them.
        let (abs, key) = ("6ff800001000003", "e520 10000 0 0 0 0");
        assert!(is_trackpad("85", abs, key));
        assert!(!is_trackpad("0", "0", "4000000000 0 0 0 0 0"), "its force click");
        assert!(!is_trackpad("0", "0", "10000 0 0 0 1007b00001007 ff9f217ac14057ff febeffdfffefffff fffffffffffffffe"));
        assert!(!is_trackpad("2", abs, key), "a touchscreen");
        assert!(!is_trackpad("1", "3", key), "one that tells no fingers apart");
    }

    #[test]
    fn two_fingers_land_move_and_lift_each_in_its_slot() {
        let mut f = Fingers::new(10, (-100, 100), (0, 200), true);
        let down = feed(&mut f, &[(TRACKING_ID, 5), (POSITION_X, -100), (POSITION_Y, 200), (TOUCH_MAJOR, 30), (TOUCH_MINOR, 20)]);
        assert_eq!(down, [Touch { id: 5, x: 0.0, y: 0.0, major: 30, minor: 20, pressure: 0 }], "the near left corner");
        let two = feed(&mut f, &[(SLOT, 1), (TRACKING_ID, 6), (POSITION_X, 100), (POSITION_Y, 0), (TOUCH_MAJOR, 40)]);
        assert_eq!((two.len(), two[1].id, two[1].x, two[1].y), (2, 6, 1.0, 1.0), "the far right corner");
        let one = feed(&mut f, &[(SLOT, 0), (TRACKING_ID, -1)]);
        assert_eq!(one.iter().map(|t| t.id).collect::<Vec<_>>(), [6]);
    }

    #[test]
    fn a_palm_and_a_finger_that_hovers_are_no_touch() {
        let mut f = Fingers::new(2, (0, 100), (0, 100), true);
        assert!(feed(&mut f, &[(TRACKING_ID, 1), (POSITION_X, 50)]).is_empty(), "hovers");
        assert_eq!(feed(&mut f, &[(PRESSURE, 10)]).len(), 1);
        assert!(feed(&mut f, &[(TOOL_TYPE, TOOL_PALM)]).is_empty(), "a palm");
        let mut plain = Fingers::new(2, (0, 100), (0, 100), false);
        assert_eq!(feed(&mut plain, &[(TRACKING_ID, 1)]).len(), 1, "a trackpad that says no size");
    }

    #[test]
    fn lost_events_ask_for_the_state_and_a_slot_too_many_is_left_out() {
        let mut f = Fingers::new(2, (0, 100), (0, 100), false);
        assert_eq!(f.event(EV_SYN, SYN_DROPPED, 0), Next::Lost);
        assert!(feed(&mut f, &[(SLOT, 9), (TRACKING_ID, 1)]).is_empty());
        assert_eq!(f.event(EV_KEY, BTN_TOUCH as u16, 1), Next::More);
    }
}
