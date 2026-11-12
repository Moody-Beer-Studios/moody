//! The click (M-4): a pattern of clicks laid on the bars and beats of the tempo map. A
//! click item is a window onto that pattern, so moving the item changes where the
//! clicks are heard, never where they fall.

use crate::TempoMap;
use serde::{Deserialize, Serialize};

/// What a click region plays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClickPattern {
    /// Clicks per beat of the signature's beat unit: 1 is on the beat, 2 eighths in x/4.
    pub subdivision: u32,
    /// Level from 0 to 1 of each click in a bar, cycling when the bar has more clicks.
    /// Empty is the default: 1 on the bar, 0.6 on the other beats, 0.3 between them.
    pub accents: Vec<f64>,
    pub sound: ClickSound,
}

/// The built-in sounds, synthesised by the engine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClickSound {
    /// A short sine.
    #[default]
    Beep,
    /// A wooden knock.
    Block,
    /// A noisy rim shot.
    Rim,
}

impl ClickSound {
    pub const ALL: [ClickSound; 3] = [ClickSound::Beep, ClickSound::Block, ClickSound::Rim];

    pub fn name(self) -> &'static str {
        match self {
            ClickSound::Beep => "beep",
            ClickSound::Block => "block",
            ClickSound::Rim => "rim",
        }
    }

    pub fn from_name(name: &str) -> Option<ClickSound> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// The most clicks a beat may be divided into.
pub const MAX_SUBDIVISION: u32 = 16;

/// One click: when, how loud, and whether it is an accent, which sounds higher. Where it
/// falls in the bar is kept for drawing, which thins the clicks out when they are dense.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    pub secs: f64,
    pub level: f64,
    pub accent: bool,
    /// The bar it is in, counted from 0.
    pub bar: u32,
    /// It falls on a beat, not between two.
    pub beat: bool,
    /// It is the first click of its bar.
    pub downbeat: bool,
}

impl Default for ClickPattern {
    fn default() -> Self {
        Self { subdivision: 1, accents: Vec::new(), sound: ClickSound::Beep }
    }
}

impl ClickPattern {
    /// The level of the `n`th click of a bar whose beats are split into `subdivision`.
    pub fn level(&self, n: usize) -> f64 {
        if !self.accents.is_empty() {
            return self.accents[n % self.accents.len()];
        }
        match (n, n % self.subdivision.max(1) as usize) {
            (0, _) => 1.0,
            (_, 0) => 0.6,
            _ => 0.3,
        }
    }

    /// Why the pattern cannot be played, if it cannot.
    pub fn problem(&self) -> Option<String> {
        if !(1..=MAX_SUBDIVISION).contains(&self.subdivision) {
            return Some(format!("a beat is split into 1 to {MAX_SUBDIVISION} clicks, not {}", self.subdivision));
        }
        if self.accents.iter().any(|a| !(0.0..=1.0).contains(a)) {
            return Some("click levels are between 0 and 1".into());
        }
        None
    }

    /// The clicks from `from` up to `to` seconds, in order. A click at full level is an
    /// accent.
    pub fn clicks(&self, tempo: &TempoMap, from: f64, to: f64) -> Vec<Click> {
        let mut out = Vec::new();
        if !(to.is_finite() && to > from) {
            return out;
        }
        let sub = self.subdivision.clamp(1, MAX_SUBDIVISION);
        let (mut bar, _) = tempo.bar_at(tempo.beat_at(from.max(0.0)));
        loop {
            let signature = tempo.signature_at_bar(bar);
            let start = tempo.beat_of_bar(bar);
            let step = 4.0 / (signature.beat_unit * sub) as f64;
            for n in 0..(signature.beats_per_bar * sub) as usize {
                let secs = tempo.secs_at(start + n as f64 * step);
                if secs >= to {
                    return out;
                }
                if secs >= from {
                    let level = self.level(n);
                    let beat = n % sub as usize == 0;
                    out.push(Click { secs, level, accent: level >= 1.0, bar, beat, downbeat: n == 0 });
                }
            }
            bar += 1;
        }
    }
}
