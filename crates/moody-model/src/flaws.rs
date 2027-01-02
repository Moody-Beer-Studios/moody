//! What went wrong in a recording (GitHub issue 430): where the input clipped, where it dropped
//! out, and where the player heard a gap. Kept by source, not by item, so that a trimmed or
//! split take keeps the marks that are in it.

use crate::SourceId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The flaws of the sources that have any.
pub type Flaws = BTreeMap<SourceId, Vec<Flaw>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlawKind {
    /// The wave met the top, or the bottom, and was cut off there.
    Top,
    Bottom,
    /// The input gave nothing: silence in the file.
    Input,
    /// Only the playback dropped out: the file is whole.
    Playback,
    /// Nothing the recorder found: a short range that was touched up, a tap against the strings.
    Chosen,
}

impl FlawKind {
    pub fn clipped(self) -> bool {
        matches!(self, FlawKind::Top | FlawKind::Bottom)
    }
}

/// How a place is touched up: the version of `moody_dsp::mend`, which draws it from the recording
/// each time a project is opened. A change that sounds different is the next one.
pub const TOUCH_UP: u8 = 1;
/// The longest stretch without sound that can be filled from what is around it, seconds. On
/// played guitars a fill is about 10 dB under what was there up to here, and worse from there.
pub const TOUCH_MOST: f64 = 0.05;

/// A stretch of a file, in its frames. Written as a list, as a distorted take has hundreds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "Written", into = "Written")]
pub struct Flaw {
    pub at: u64,
    /// 0 where it is not known how long it was.
    pub len: u64,
    /// The channel that clipped, from 0; the other kinds are of all of them.
    pub channel: u16,
    pub kind: FlawKind,
    /// Touched up, with this version of it (`TOUCH_UP`); 0 is as it was recorded.
    pub touched: u8,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Written {
    Recorded(u64, u64, u16, FlawKind),
    Touched(u64, u64, u16, FlawKind, u8),
}

impl From<Written> for Flaw {
    fn from(written: Written) -> Self {
        let (at, len, channel, kind, touched) = match written {
            Written::Recorded(at, len, channel, kind) => (at, len, channel, kind, 0),
            Written::Touched(at, len, channel, kind, touched) => (at, len, channel, kind, touched),
        };
        Flaw { at, len, channel, kind, touched }
    }
}

impl From<Flaw> for Written {
    fn from(f: Flaw) -> Self {
        match f.touched {
            0 => Written::Recorded(f.at, f.len, f.channel, f.kind),
            touched => Written::Touched(f.at, f.len, f.channel, f.kind, touched),
        }
    }
}

impl Flaw {
    pub fn end(&self) -> u64 {
        self.at + self.len
    }

    /// Whether touching it up does anything: not where the file is whole, nor where too much of it
    /// is gone.
    pub fn can_touch_up(&self, rate: u32) -> bool {
        match self.kind {
            FlawKind::Top | FlawKind::Bottom => true,
            FlawKind::Input | FlawKind::Chosen => self.len > 0 && self.len as f64 <= TOUCH_MOST * rate as f64,
            FlawKind::Playback => false,
        }
    }
}

/// Seconds between two clipped places of a take: a strum that clips four times is one.
pub const CLIP_APART: f64 = 0.25;

/// A place where something went wrong, as it is counted and listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trouble {
    /// From the first flaw's start to past the last one's end, in frames.
    pub from: u64,
    pub to: u64,
    /// The first one's.
    pub kind: FlawKind,
    /// How many flaws it is made of.
    pub count: usize,
    pub touched: bool,
}

/// `flaws`, in the order of the file, as places: what clips within `CLIP_APART` of the last is
/// one with it, unless only one of them is touched up.
pub fn troubles(flaws: &[Flaw], rate: u32) -> Vec<Trouble> {
    let apart = (CLIP_APART * rate as f64) as u64;
    let mut out: Vec<Trouble> = Vec::new();
    let mut clip: Option<usize> = None;
    for f in flaws {
        match clip.map(|n| &mut out[n]) {
            Some(last) if f.kind.clipped() && f.at <= last.to + apart && last.touched == (f.touched > 0) => {
                last.to = last.to.max(f.end());
                last.count += 1;
            }
            _ => {
                if f.kind.clipped() {
                    clip = Some(out.len());
                }
                out.push(Trouble { from: f.at, to: f.end(), kind: f.kind, count: 1, touched: f.touched > 0 });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flaw_is_written_as_a_short_list_and_says_when_it_is_touched_up() {
        let recorded = Flaw { at: 5, len: 2, channel: 1, kind: FlawKind::Top, touched: 0 };
        let touched = Flaw { touched: TOUCH_UP, ..recorded };
        for (flaw, text) in [(recorded, r#"[5,2,1,"top"]"#), (touched, r#"[5,2,1,"top",1]"#)] {
            assert_eq!(serde_json::to_string(&flaw).unwrap(), text);
            assert_eq!(serde_json::from_str::<Flaw>(text).unwrap(), flaw);
        }
    }

    #[test]
    fn a_hole_can_be_touched_up_only_while_it_is_short() {
        let hole = |len| Flaw { at: 0, len, channel: 0, kind: FlawKind::Input, touched: 0 };
        assert_eq!([0, 528, 2_400, 2_401].map(|len| hole(len).can_touch_up(48_000)), [false, true, true, false]);
        assert!(!Flaw { kind: FlawKind::Playback, ..hole(0) }.can_touch_up(48_000));
    }
}
