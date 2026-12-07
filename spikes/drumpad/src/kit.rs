//! The drums and where they lie on the trackpad.

/// What a pad plays: a synthesised drum, so the spike needs no samples.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drum {
    Kick,
    Snare,
    ClosedHat,
    OpenHat,
    Clap,
    TomLow,
    TomHigh,
    Crash,
}

impl Drum {
    pub const ALL: [Drum; 8] =
        [Drum::Kick, Drum::Snare, Drum::ClosedHat, Drum::OpenHat, Drum::Clap, Drum::TomLow, Drum::TomHigh, Drum::Crash];

    pub fn name(self) -> &'static str {
        match self {
            Drum::Kick => "Kick",
            Drum::Snare => "Snare",
            Drum::ClosedHat => "Hi-hat",
            Drum::OpenHat => "Open hat",
            Drum::Clap => "Clap",
            Drum::TomLow => "Low tom",
            Drum::TomHigh => "High tom",
            Drum::Crash => "Crash",
        }
    }

    /// General MIDI drum note, for the exported file.
    pub fn note(self) -> u8 {
        match self {
            Drum::Kick => 36,
            Drum::Snare => 38,
            Drum::ClosedHat => 42,
            Drum::OpenHat => 46,
            Drum::Clap => 39,
            Drum::TomLow => 45,
            Drum::TomHigh => 50,
            Drum::Crash => 49,
        }
    }

    pub fn index(self) -> usize {
        Drum::ALL.iter().position(|d| *d == self).unwrap()
    }

    /// The pattern's rows, top to bottom: cymbals over drums, as a drum grid has them.
    pub const ROWS: [Drum; 8] =
        [Drum::Crash, Drum::OpenHat, Drum::ClosedHat, Drum::Clap, Drum::TomHigh, Drum::TomLow, Drum::Snare, Drum::Kick];
}

/// How the trackpad is cut into pads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    /// Two rows of four: drums near you, cymbals and the clap at the far edge.
    Eight,
    /// Three columns, the whole depth each: kick, snare, hi-hat. Fewer, bigger targets for
    /// fast playing.
    Three,
}

impl Layout {
    pub fn name(self) -> &'static str {
        match self {
            Layout::Eight => "2 × 4 pads",
            Layout::Three => "3 columns",
        }
    }

    /// Columns and rows, the rows counted from the edge nearest you.
    pub fn grid(self) -> (usize, usize) {
        match self {
            Layout::Eight => (4, 2),
            Layout::Three => (3, 1),
        }
    }

    pub fn drum(self, col: usize, row: usize) -> Drum {
        match self {
            Layout::Eight => {
                const NEAR: [Drum; 4] = [Drum::Kick, Drum::Snare, Drum::TomLow, Drum::TomHigh];
                const FAR: [Drum; 4] = [Drum::ClosedHat, Drum::OpenHat, Drum::Clap, Drum::Crash];
                if row == 0 { NEAR[col] } else { FAR[col] }
            }
            Layout::Three => [Drum::Kick, Drum::Snare, Drum::ClosedHat][col],
        }
    }

    /// The pad under a point of the trackpad, 0..1 each way, y up from the edge nearest you.
    pub fn at(self, x: f32, y: f32) -> Drum {
        let (cols, rows) = self.grid();
        let col = ((x.clamp(0.0, 0.9999)) * cols as f32) as usize;
        let row = ((y.clamp(0.0, 0.9999)) * rows as f32) as usize;
        self.drum(col, row)
    }
}
