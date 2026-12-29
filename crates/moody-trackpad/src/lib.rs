//! What Moody and its trackpad helper (`main.rs`) say to each other, a line at a time.
//!
//! Moody writes `PLAY` once a second while the trackpad plays and `REST` when it stops. The
//! helper writes `ready <VERSION>` once it has the trackpads, then a line per frame of fingers,
//! or `trouble <why>` before it gives up. It sends fingers only while it holds the trackpad
//! from everything else, so that nothing can start it and watch unnoticed.

#[cfg(target_os = "linux")]
pub mod evdev;

/// Changes with the lines below: a helper is installed by hand, so it can be older than Moody.
pub const VERSION: u32 = 1;

pub const PLAY: &str = "play";
pub const REST: &str = "rest";

/// How often Moody says `PLAY`, and how long the helper holds the trackpad without hearing it:
/// a Moody that hangs must not keep the trackpad.
pub const SAY_EVERY: std::time::Duration = std::time::Duration::from_secs(1);
pub const LET_GO_AFTER: std::time::Duration = std::time::Duration::from_secs(3);

/// One finger: `x` and `y` 0 to 1, y up from the edge nearest you. The rest is as the kernel
/// has it, 0 where the trackpad does not say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub major: i32,
    pub minor: i32,
    pub pressure: i32,
}

impl Touch {
    /// How much of the finger touches, in the trackpad's own unit: the contact's area, or the
    /// pressure where it has none. Always 0 where it says neither.
    pub fn size(&self) -> f32 {
        match (self.major, self.minor) {
            (major, minor) if major > 0 && minor > 0 => major as f32 * minor as f32,
            (major, _) if major > 0 => major as f32 * major as f32,
            _ => self.pressure.max(0) as f32,
        }
    }
}

/// What the helper says.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Ready(u32),
    Trouble(String),
    /// Every finger down on one trackpad.
    Frame {
        device: u32,
        touches: Vec<Touch>,
    },
}

impl Said {
    /// The line, with its end.
    pub fn line(&self) -> String {
        match self {
            Said::Ready(version) => format!("ready {version}\n"),
            Said::Trouble(why) => format!("trouble {}\n", why.replace('\n', " ")),
            Said::Frame { device, touches } => {
                let mut line = format!("frame {device}");
                for t in touches {
                    line += &format!(" {}:{:.5}:{:.5}:{}:{}:{}", t.id, t.x, t.y, t.major, t.minor, t.pressure);
                }
                line + "\n"
            }
        }
    }

    pub fn read(line: &str) -> Option<Said> {
        let line = line.trim_end();
        let (what, rest) = line.split_once(' ')?;
        match what {
            "ready" => rest.parse().ok().map(Said::Ready),
            "trouble" => Some(Said::Trouble(rest.into())),
            "frame" => {
                let mut words = rest.split(' ');
                let device = words.next()?.parse().ok()?;
                Some(Said::Frame { device, touches: words.map(touch).collect::<Option<_>>()? })
            }
            _ => None,
        }
    }
}

fn touch(word: &str) -> Option<Touch> {
    let mut parts = word.split(':');
    let touch = Touch {
        id: parts.next()?.parse().ok()?,
        x: parts.next()?.parse().ok()?,
        y: parts.next()?.parse().ok()?,
        major: parts.next()?.parse().ok()?,
        minor: parts.next()?.parse().ok()?,
        pressure: parts.next()?.parse().ok()?,
    };
    parts.next().is_none().then_some(touch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_helper_says_reads_back_as_it_was() {
        let finger = Touch { id: 7, x: 0.25, y: 0.75, major: 300, minor: 200, pressure: 40 };
        for said in [
            Said::Ready(VERSION),
            Said::Trouble("no trackpad was found".into()),
            Said::Frame { device: 1, touches: vec![finger, Touch { id: 8, ..finger }] },
            Said::Frame { device: 0, touches: vec![] },
        ] {
            assert_eq!(Said::read(&said.line()), Some(said));
        }
        for broken in ["", "frame", "frame x", "frame 0 1:2", "frame 0 1:0:0:0:0:0:0", "else 1"] {
            assert_eq!(Said::read(broken), None, "{broken:?}");
        }
    }

    #[test]
    fn a_finger_s_size_is_its_area_else_its_pressure() {
        let t = Touch { id: 0, x: 0.0, y: 0.0, major: 30, minor: 20, pressure: 9 };
        assert_eq!(t.size(), 600.0);
        assert_eq!(Touch { minor: 0, ..t }.size(), 900.0);
        assert_eq!(Touch { major: 0, minor: 0, ..t }.size(), 9.0);
    }
}
