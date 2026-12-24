//! Knobs that turn without end: a controller that sends how far it was turned instead of where
//! it stands. There are four ways to write that in the 7 bits of a controller's value, and no
//! message says which; `read` finds it out from what comes in, `told` whether it is one at all.

use serde::{Deserialize, Serialize};

/// How a controller writes its steps, right and left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Steps {
    /// Around 64: 65, 66 and 63, 62.
    Around64,
    /// Around 16: 17, 18 and 15, 14.
    Around16,
    /// Around 0 in two's complement: 1, 2 and 127, 126.
    Around0,
    /// A bit for left: 1, 2 and 65, 66.
    SignBit,
}

/// What a controller's first values say of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// It sends where it stands.
    Place,
    Steps(Steps),
    /// It takes another to say.
    Unsure,
}

impl Steps {
    pub const ALL: [Steps; 4] = [Steps::Around64, Steps::Around16, Steps::Around0, Steps::SignBit];

    /// As the actions take it.
    pub fn key(self) -> &'static str {
        match self {
            Steps::Around64 => "around 64",
            Steps::Around16 => "around 16",
            Steps::Around0 => "around 0",
            Steps::SignBit => "sign bit",
        }
    }

    pub fn parse(text: &str) -> Option<Steps> {
        Self::ALL.into_iter().find(|s| s.key().eq_ignore_ascii_case(text.trim()))
    }

    /// The steps `value` is, more than 0 to the right, and the way it is written: another than
    /// this where this one never sends such a value.
    pub fn read(self, value: u8) -> (Steps, i32) {
        let v = value as i32;
        match (self, value) {
            (Steps::Around64 | Steps::Around16, 13..=19) => (Steps::Around16, v - 16),
            (Steps::Around16, 8..=24) => (self, v - 16),
            (Steps::SignBit, 0..=63) => (self, v),
            (_, 0..=31) => (Steps::Around0, v),
            (_, 97..=127) => (Steps::Around0, v - 128),
            (_, 32..=64) => (Steps::Around64, v - 64),
            // A step to the right around 64, to the left with a bit for it.
            (Steps::Around0 | Steps::SignBit, 65..) => (Steps::SignBit, 64 - v),
            (_, 65..) => (Steps::Around64, v - 64),
        }
    }

    /// Whether the values heard first from a controller, oldest first, are steps. A step comes
    /// near the middle of its way, and comes again, or the other way and back without the middle
    /// between them; a knob that sends its place neither repeats one nor leaps far.
    pub fn told(heard: &[u8]) -> Told {
        let Some(&first) = heard.first() else { return Told::Unsure };
        let (mut steps, around): (Steps, fn(u8) -> bool) = match first {
            61..=63 | 65..=67 => (Steps::Around64, |v| matches!(v, 1..=15 | 49..=63 | 65..=79)),
            13..=15 | 17..=19 => (Steps::Around16, |v| matches!(v, 10..=15 | 17..=22)),
            1..=3 | 125..=127 => (Steps::Around0, |v| matches!(v, 1..=15 | 65..=79 | 113..=127)),
            _ => return Told::Place,
        };
        if !heard.iter().all(|v| around(*v)) {
            return Told::Place;
        }
        let mut ways = Vec::new();
        for v in heard {
            let (as_, by) = steps.read(*v);
            steps = as_;
            ways.push(by > 0);
        }
        // A quick turn may leap over the middle once.
        let turned_back =
            ways.windows(2).filter(|w| w[0] != w[1]).count() > 1 || heard.windows(2).any(|w| w[0].abs_diff(w[1]) > 32);
        // One that stands at its end may say so twice.
        let again = heard.windows(2).any(|w| w[0] == w[1] && w[0] != 127) || heard.windows(3).any(|w| w == [127; 3]);
        match () {
            _ if turned_back || again => Told::Steps(steps),
            _ if heard.len() >= 5 => Told::Place,
            _ => Told::Unsure,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_read_whichever_way_it_is_written_and_the_way_is_found_out() {
        let read = |steps: Steps, values: &[u8]| {
            let mut steps = steps;
            let by: Vec<i32> = values
                .iter()
                .map(|v| {
                    let (as_, by) = steps.read(*v);
                    steps = as_;
                    by
                })
                .collect();
            (steps, by)
        };
        assert_eq!(read(Steps::Around64, &[65, 67, 63, 61, 64]), (Steps::Around64, vec![1, 3, -1, -3, 0]));
        assert_eq!(read(Steps::Around16, &[17, 19, 15, 13, 16]), (Steps::Around16, vec![1, 3, -1, -3, 0]));
        assert_eq!(read(Steps::Around0, &[1, 3, 127, 125, 0]), (Steps::Around0, vec![1, 3, -1, -3, 0]));
        assert_eq!(read(Steps::SignBit, &[1, 3, 65, 67, 0]), (Steps::SignBit, vec![1, 3, -1, -3, 0]));
        // Begun as around 64, which is what one set by hand begins as.
        assert_eq!(read(Steps::Around64, &[1, 127]), (Steps::Around0, vec![1, -1]));
        assert_eq!(read(Steps::Around64, &[1, 65, 65]), (Steps::SignBit, vec![1, -1, -1]));
        assert_eq!(read(Steps::Around64, &[17, 15]), (Steps::Around16, vec![1, -1]));
        for steps in Steps::ALL {
            assert_eq!(Steps::parse(steps.key()), Some(steps));
        }
    }

    #[test]
    fn steps_are_told_from_the_places_of_a_knob_that_is_turned() {
        for (heard, steps) in [
            (&[65, 65][..], Steps::Around64),
            (&[65, 66, 66], Steps::Around64),
            (&[63, 65, 63], Steps::Around64),
            (&[17, 17], Steps::Around16),
            (&[1, 1], Steps::Around0),
            (&[127, 126, 126], Steps::Around0),
            (&[127, 127, 127], Steps::Around0),
            (&[1, 2, 65], Steps::SignBit),
        ] {
            assert_eq!(Steps::told(heard), Told::Steps(steps), "{heard:?}");
        }
        for heard in [&[40][..], &[64], &[65, 64], &[63, 64, 65], &[66, 67, 68, 69, 70], &[1, 0], &[127, 0], &[126, 127, 100]] {
            assert_eq!(Steps::told(heard), Told::Place, "{heard:?}");
        }
        for heard in [&[65][..], &[65, 66], &[63, 65], &[127, 127], &[1, 2, 3]] {
            assert_eq!(Steps::told(heard), Told::Unsure, "{heard:?}");
        }
    }

    #[test]
    fn a_knob_with_ends_is_never_taken_for_steps_wherever_and_however_fast_it_is_turned() {
        for from in 0..=127i32 {
            for by in [-7, -3, -2, -1, 1, 2, 3, 7] {
                let mut heard = Vec::new();
                let mut at = from;
                while (0..=127).contains(&at) && heard.len() < 8 {
                    heard.push(at as u8);
                    assert!(!matches!(Steps::told(&heard), Told::Steps(_)), "{heard:?}");
                    at += by;
                }
            }
        }
    }
}
