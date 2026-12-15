//! The five states of a control (the design page, section `mouse`): at rest, under the
//! pointer, pressed, on, and not applying now. What a control is drawn with in each, so
//! that a header's button and a strip's button are one button.

use crate::theme::Theme;
use eframe::egui::{Color32, Pos2, Rect};

/// How a button stands to the pointer. What is on is the caller's to say.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum State {
    Rest,
    Hover,
    Press,
    /// It does not apply now: drawn at a third, and it does not react.
    NotNow,
}

impl State {
    /// The state of a button in `rect` with the pointer at `pointer` and its button `down`.
    pub(crate) fn at(rect: Rect, pointer: Option<Pos2>, down: bool) -> Self {
        match (pointer.is_some_and(|p| rect.contains(p)), down) {
            (false, _) => State::Rest,
            (true, false) => State::Hover,
            (true, true) => State::Press,
        }
    }

    /// Under the pointer or at rest, for a zone that keeps only where the pointer is.
    pub(crate) fn hovered(rect: Rect, hover: Option<Pos2>) -> Self {
        Self::at(rect, hover, false)
    }
}

/// How much is left of a control that does not apply now.
pub(crate) const NOT_NOW: f32 = 0.35;
/// How much of its colour an icon button that is on stands on, at rest and under the pointer.
const ON_TINT: f32 = 0.16;
const ON_TINT_HOVER: f32 = 0.24;
/// How far a button filled with its colour goes toward the text's colour under the pointer
/// and pressed: one step up, as every button goes (section `mouse`), lighter on the dark
/// theme and darker on the light one.
const ON_LIFT: f32 = 0.16;
const ON_LIFT_PRESS: f32 = 0.26;

/// What a button is drawn with: what it stands on and the colour of its letter or icon.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Look {
    pub fill: Color32,
    pub ink: Color32,
}

impl Theme {
    /// Black or white, whichever reads on `fill`.
    fn ink_on(&self, fill: Color32) -> Color32 {
        let [r, g, b, _] = fill.to_array();
        let light = (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000 >= 150;
        if light { Color32::from_rgb(0x1b, 0x1d, 0x25) } else { Color32::WHITE }
    }

    fn quiet(&self, state: State, rest: Color32, rest_ink: Color32) -> Look {
        match state {
            State::Rest => Look { fill: rest, ink: rest_ink },
            State::Hover => Look { fill: self.button_hover, ink: self.text },
            State::Press => Look { fill: self.button_press, ink: self.text },
            State::NotNow => Look { fill: rest.gamma_multiply(NOT_NOW), ink: rest_ink.gamma_multiply(NOT_NOW) },
        }
    }

    /// A button with a letter (M, S, R): quiet at rest, a dim letter on a ground that is
    /// barely there (a faint one read as a button that cannot be pressed), and filled with
    /// its own colour, `on`, when it is on.
    pub(crate) fn letter_button(&self, state: State, on: Option<Color32>) -> Look {
        match on {
            Some(fill) if state == State::NotNow => Look { fill: fill.gamma_multiply(NOT_NOW), ink: self.ink_on(fill) },
            Some(fill) => Look { fill: self.lifted(fill, state), ink: self.ink_on(fill) },
            None => self.quiet(state, self.button, self.dim),
        }
    }

    /// A button's own colour, one step up under the pointer and two while pressed.
    fn lifted(&self, fill: Color32, state: State) -> Color32 {
        match state {
            State::Hover => fill.lerp_to_gamma(self.text, ON_LIFT),
            State::Press => fill.lerp_to_gamma(self.text, ON_LIFT_PRESS),
            State::Rest | State::NotNow => fill,
        }
    }

    /// A button with an icon: no ground at rest, and when it is on its colour, `on`, over
    /// a tint of itself.
    pub(crate) fn icon_button(&self, state: State, on: Option<Color32>) -> Look {
        match on {
            Some(ink) => Self::tinted(state, ink),
            None => self.quiet(state, Color32::TRANSPARENT, self.dim),
        }
    }

    /// A button on a track header's lines 2 and 3: no ground and faint at rest, dim on a
    /// row that is selected or under the pointer (`row_lit`), so that a list of rows at
    /// rest is quiet; `on`, the text's colour on the button's ground.
    pub(crate) fn head_button(&self, state: State, on: bool, row_lit: bool) -> Look {
        match (on, state) {
            (true, State::Hover | State::Press) => Look { fill: self.button_hover, ink: self.text },
            (true, State::Rest) => Look { fill: self.button, ink: self.text },
            (true, State::NotNow) => Look { fill: self.button.gamma_multiply(NOT_NOW), ink: self.text.gamma_multiply(NOT_NOW) },
            (false, _) => self.quiet(state, Color32::TRANSPARENT, if row_lit { self.dim } else { self.faint }),
        }
    }

    /// A header's button that is on in a colour of its own, over a tint of it: the monitor
    /// of an armed track, in the accent.
    pub(crate) fn head_lit(&self, state: State, ink: Color32) -> Look {
        Self::tinted(state, ink)
    }

    /// A button that is on: `ink` over a tint of itself, a stronger one under the pointer.
    fn tinted(state: State, ink: Color32) -> Look {
        match state {
            State::NotNow => Look { fill: Color32::TRANSPARENT, ink: ink.gamma_multiply(NOT_NOW) },
            State::Hover | State::Press => Look { fill: ink.gamma_multiply(ON_TINT_HOVER), ink },
            State::Rest => Look { fill: ink.gamma_multiply(ON_TINT), ink },
        }
    }
}

impl Theme {
    /// A word on a panel's line (the mock's `.sbt`): the button's ground at rest, a step up
    /// under the pointer, and when it is on its colour, `on` (mostly the accent), over a
    /// tint of itself, as an icon button that is on.
    pub(crate) fn text_button(&self, state: State, on: Option<Color32>) -> Look {
        match on {
            Some(ink) => Self::tinted(state, ink),
            None => self.quiet(state, self.button, self.dim),
        }
    }

    /// One of a row of counts that picks one, the click's splits of a beat (the mock's
    /// `.spl`): the button's ground, and the one picked in the lit colour.
    pub(crate) fn count_button(&self, on: bool) -> Look {
        if on { Look { fill: self.lit, ink: self.text } } else { Look { fill: self.button, ink: self.dim } }
    }

    /// What a control that is not lit stands on in a row: the line's colour, or the
    /// background on a selected row, whose own colour is near the line's.
    pub(crate) fn quiet_on(&self, selected: bool) -> Color32 {
        if selected { self.bg } else { self.line }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_that_is_on_is_read_on_its_colour_and_one_that_does_not_apply_is_at_a_third() {
        let theme = crate::theme::builtin("dark").unwrap();
        let rest = theme.letter_button(State::Rest, None);
        assert_eq!((rest.fill, rest.ink), (theme.button, theme.dim));
        assert_eq!(theme.letter_button(State::Hover, None), Look { fill: theme.button_hover, ink: theme.text });
        assert_eq!(theme.letter_button(State::Rest, Some(theme.muted)).ink, Color32::WHITE);
        assert_eq!(theme.letter_button(State::Rest, Some(theme.armed)).ink, Color32::WHITE);
        assert_ne!(theme.letter_button(State::Rest, Some(theme.solo)).ink, Color32::WHITE);
        assert_eq!(theme.icon_button(State::Rest, None), Look { fill: Color32::TRANSPARENT, ink: theme.dim });
        assert_eq!(theme.icon_button(State::Rest, Some(theme.accent)).ink, theme.accent);
        assert_eq!(theme.icon_button(State::NotNow, None).ink, theme.dim.gamma_multiply(NOT_NOW));
        // One that is on lifts under the pointer as one that is off does, and keeps its ink.
        let (rest, hover) =
            (theme.letter_button(State::Rest, Some(theme.muted)), theme.letter_button(State::Hover, Some(theme.muted)));
        assert_ne!(rest.fill, hover.fill);
        assert_eq!(rest.ink, hover.ink);
        // A word that is on is its colour over a tint, as the design page's mock has it.
        let word = theme.text_button(State::Rest, Some(theme.accent));
        assert_eq!((word.fill, word.ink), (theme.accent.gamma_multiply(ON_TINT), theme.accent));
        assert_eq!(theme.text_button(State::Rest, None), Look { fill: theme.button, ink: theme.dim });
    }
}
