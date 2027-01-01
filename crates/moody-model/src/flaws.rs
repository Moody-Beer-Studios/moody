//! What went wrong in a recording (GitHub issue 430): where the input clipped, where it dropped
//! out, and where the player heard a gap. Kept by source, not by item, so that a trimmed or
//! split take keeps the marks that are in it.

use crate::SourceId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The flaws of the sources that have any.
pub type Flaws = BTreeMap<SourceId, Vec<Flaw>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlawKind {
    /// The wave met the top, or the bottom, and was cut off there.
    Top,
    Bottom,
    /// The input gave nothing: silence in the file.
    Input,
    /// Only the playback dropped out: the file is whole.
    Playback,
}

impl FlawKind {
    pub fn clipped(self) -> bool {
        matches!(self, FlawKind::Top | FlawKind::Bottom)
    }
}

/// A stretch of a file, in its frames. Written as a list, as a distorted take has hundreds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "(u64, u64, u16, FlawKind)", into = "(u64, u64, u16, FlawKind)")]
pub struct Flaw {
    pub at: u64,
    /// 0 where it is not known how long it was.
    pub len: u64,
    /// The channel that clipped, from 0; the other kinds are of all of them.
    pub channel: u16,
    pub kind: FlawKind,
}

impl From<(u64, u64, u16, FlawKind)> for Flaw {
    fn from((at, len, channel, kind): (u64, u64, u16, FlawKind)) -> Self {
        Flaw { at, len, channel, kind }
    }
}

impl From<Flaw> for (u64, u64, u16, FlawKind) {
    fn from(f: Flaw) -> Self {
        (f.at, f.len, f.channel, f.kind)
    }
}

impl Flaw {
    pub fn end(&self) -> u64 {
        self.at + self.len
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
}

/// `flaws`, in the order of the file, as places: what clips within `CLIP_APART` of the last is
/// one with it.
pub fn troubles(flaws: &[Flaw], rate: u32) -> Vec<Trouble> {
    let apart = (CLIP_APART * rate as f64) as u64;
    let mut out: Vec<Trouble> = Vec::new();
    let mut clip: Option<usize> = None;
    for f in flaws {
        match clip.map(|n| &mut out[n]) {
            Some(last) if f.kind.clipped() && f.at <= last.to + apart => {
                last.to = last.to.max(f.end());
                last.count += 1;
            }
            _ => {
                if f.kind.clipped() {
                    clip = Some(out.len());
                }
                out.push(Trouble { from: f.at, to: f.end(), kind: f.kind, count: 1 });
            }
        }
    }
    out
}
