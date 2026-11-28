//! Track headers: the name, the buttons, the pan, the meter, the grips, and the foot of the list.
//! The header of a take's row, the takes control and the headers of automation rows are in
//! `takes` and `automation`.

use super::Kind::{Click, Double, Drag, Escape, Hover};
use super::{ALT, CMD, CTRL, Gesture, Keys, Place, SHIFT, Tools, Zone, nothing, on};

const Z: Zone = Zone::Headers;
pub(crate) const BACKGROUND: Place = Place(Z, "Header background");
pub(crate) const NAME: Place = Place(Z, "Track name");
pub(crate) const NAME_FIELD: Place = Place(Z, "Name being edited");
pub(crate) const TRIANGLE: Place = Place(Z, "Fold triangle");
pub(crate) const AS_ONE: Place = Place(Z, "Edit-as-one switch");
pub(crate) const MUTE: Place = Place(Z, "Mute button");
pub(crate) const SOLO: Place = Place(Z, "Solo button");
pub(crate) const ARM: Place = Place(Z, "Arm button");
pub(crate) const INPUT: Place = Place(Z, "Input label");
pub(crate) const FREEZE: Place = Place(Z, "Freeze button");
pub(crate) const INSTRUMENT: Place = Place(Z, "Instrument button");
pub(crate) const FX_CHIP: Place = Place(Z, "Fx chip");
pub(crate) const PAN: Place = Place(Z, "Pan bar");
pub(crate) const FORMAT: Place = Place(Z, "Channel format sign");
pub(crate) const VOLUME: Place = Place(Z, "Volume (Mix headers)");
pub(crate) const SENDS: Place = Place(Z, "Sends chip (Mix headers)");
pub(crate) const OUTPUT: Place = Place(Z, "Output (Mix headers)");
pub(crate) const AUTO_MODE: Place = Place(Z, "Automation mode");
pub(crate) const GRIP: Place = Place(Z, "Header lower edge");
pub(crate) const BELOW: Place = Place(Z, "Empty space below the last header");
pub(crate) const FOOT: Place = Place(Z, "Foot of the track list");
pub(crate) const INPUT_ROW: Place = Place(Z, "Input menu row");
pub(crate) const INPUT_BESIDE: Place = Place(Z, "Beside the open input menu");
pub(crate) const COMMENT_PIN: Place = Place(Z, "Comment's pin after the name");

/// What a drag moves the track by.
const BODY: &[Place] = &[BACKGROUND, NAME];
/// What acts at the press and is not dragged.
const NOT_SWIPED: &[Place] = &[AS_ONE, INPUT, FREEZE, INSTRUMENT, FX_CHIP, FORMAT, AUTO_MODE, SENDS, OUTPUT];
/// Where `⇧` works on the selection of tracks. A `⌃`-press alone reaches no header (`overlays::CTRL_PRESS`).
const SELECTS: &[Place] =
    &[BACKGROUND, NAME, AS_ONE, MUTE, SOLO, ARM, INPUT, FREEZE, INSTRUMENT, FX_CHIP, FORMAT, AUTO_MODE, SENDS, OUTPUT];
/// Where `⌘` does: M, S and R have a meaning of their own for it.
const CMD_SELECTS: &[Place] = &[BACKGROUND, NAME, AS_ONE, INPUT, FREEZE, INSTRUMENT, FX_CHIP, FORMAT, AUTO_MODE, SENDS, OUTPUT];

const ANY: Tools = Tools::ANY;
/// No `⌘` and no `⇧`.
const PLAIN: Keys = Keys::PLAIN.free(ALT | CTRL);
/// No `⇧`: on M and R `⌘` presses the button as a plain press does, as in Cubase.
const SWITCHED: Keys = Keys::PLAIN.free(CMD | ALT | CTRL);

pub(crate) const LINES: &[Gesture] = &[
    // The selection of tracks, from anywhere on a header but the pan, the triangle and the lower edge.
    on(BODY, Click, ANY, PLAIN, "Selects just that track and makes it the anchor for ⇧-click: an unselected track at the press, one of several selected when it is let go.")
        .when("Anything in the header that is not a control: the colour bar, the indent, the meter, the empty room, the name"),
    on(CMD_SELECTS, Click, ANY, Keys::held(CMD).free(SHIFT | ALT), "Toggles that track in the selection of tracks, at the press, and makes it the anchor. A button under the pointer does not run, and no drag follows."),
    on(SELECTS, Click, ANY, Keys::held(SHIFT).free(ALT | CTRL), "Adds the rows from the anchor (the track last clicked plain or with ⌘) to this one to the selection, at the press. A button under the pointer does not run, and no drag follows."),
    on(&[NAME], Double, ANY, Keys::ANY, "Opens the name for editing in place, all of it selected.")
        .when("Two clicks on the name of one track within 0.5 s, both pressed plain and let go without a drag; they are counted when let go. A press anywhere outside the name being edited keeps what was typed, and then does what it does anyway"),
    nothing(&[NAME_FIELD], Click, ANY, Keys::ANY, "a press in the name being edited, a track's or a take's, is left to the text and does nothing"),
    on(BODY, Drag, ANY, Keys::ANY, "Moves the track, or all selected tracks with the tracks inside them when it is one of them, to where it is let go, as one undo step: onto the middle half of a row as the last track inside it, on its upper or lower quarter before or after it (as the first inside an open folder), below the last row to the end of the list. A line or a lit header shows where.")
        .when("Starts after 4 points, from a press without ⌘ or ⇧. No drop on itself or inside itself. The view does not scroll at the edges"),
    nothing(NOT_SWIPED, Drag, ANY, Keys::ANY, "a button acts at the press and is not dragged"),
    on(&[MUTE, SOLO, ARM], Drag, ANY, SWITCHED, "Swipes: each header's same button the pointer passes over takes the state the press gave, as one undo step with the press. A press on a selected track's M or S set all the selected; the swipe adds what it passes. R arms its own track and those passed.")
        .when("Over the same button of other headers, in any order; back over one already passed changes nothing. Not on a click track's R"),
    on(BODY, Escape, ANY, Keys::ANY, "Ends the drag: no track moves, and the click that would select does not happen either."),
    // The buttons, at the press.
    on(&[MUTE], Click, ANY, SWITCHED, "Toggles mute on the track, or on all selected tracks when it is one of them; an unselected track becomes the selection first. On the press, so a swipe can carry on; ⌘ is a plain press here.")
        .when("In a row at least 20 points high"),
    on(&[SOLO], Click, ANY, PLAIN, "Toggles solo on the track, or on all selected tracks when it is one of them; an unselected track becomes the selection first. On the press, so a swipe can carry on."),
    on(&[SOLO], Click, ANY, Keys::held(CMD).free(ALT | CTRL), "Solos this track alone: every other track's solo goes off, as one undo step. The selection stays as it is."),
    on(&[ARM], Click, ANY, SWITCHED, "Toggles record-arm on that track alone and leaves the selection of tracks as it is. On the press, so a swipe can carry on; ⌘ is a plain press here.")
        .when("Not on a click track"),
    on(&[AS_ONE], Click, ANY, PLAIN, "Toggles whether the tracks inside the folder are edited as one, on all selected tracks when it is one of them; an unselected folder becomes the selection first.")
        .when("On a folder, left of mute"),
    on(&[FREEZE], Click, ANY, PLAIN, "Freezes the selected tracks, thaws them when all are frozen, or stops a freeze or a render in place that is under way; an unselected track becomes the selection first.")
        .when("Line 2, in a row at least 46 points high"),
    on(&[INSTRUMENT], Click, ANY, PLAIN, "Opens the window of that track's instrument plug-in; an unselected track becomes the selection first.")
        .when("Line 2, on a track with an instrument plug-in"),
    on(&[FX_CHIP], Click, ANY, PLAIN, "Opens the list of that track's fx under the chip, or closes it when it is that track's that is open; an unselected track becomes the selection first.")
        .when("Line 2, after the instrument; not on a click track. It counts the chain, and says + while it is empty"),
    on(&[FORMAT], Click, ANY, PLAIN, "Switches the selected tracks between mono and stereo, to the opposite of this track's format; an unselected track becomes the selection first.")
        .when("Line 2; left out first where the line is too short"),
    on(&[AUTO_MODE], Click, ANY, PLAIN, "Steps the automation mode of the selected tracks on to the one after this track's: off, read, touch, latch; an unselected track becomes the selection first.")
        .when("Line 2, on a track with automation lanes"),
    on(&[SENDS], Click, ANY, PLAIN, "Shows the path of the selected tracks in the mixer, what they send to with them, and opens the mixer; an unselected track becomes the selection first.")
        .when("Line 2 of the Mix headers; not on a click track. It counts the sends, and says + while there are none"),
    on(&[OUTPUT], Click, ANY, PLAIN, "Asks in the palette where the selected tracks go: the master, or outputs of their own; an unselected track becomes the selection first.")
        .when("Line 2 of the Mix headers, on a track at the top of the tree; left out first after the sends where the line is short"),
    on(&[INPUT], Click, ANY, PLAIN, "Selects just that track and opens the menu of its inputs under the label.")
        .when("Line 2; not on a click track"),
    on(&[MUTE, SOLO, ARM], Escape, ANY, Keys::ANY, "Takes the press and its swipe back: every switch is as it was and there is no undo step."),
    on(NOT_SWIPED, Escape, ANY, Keys::ANY, "On a button held: what Escape does with no button down (deselects all, or clears the range when nothing is selected)."),
    // The menu of inputs, which has every press while it is open.
    on(&[INPUT_ROW], Click, ANY, Keys::ANY, "Gives the track that input (an audio input, or a MIDI port, channel or device map), selects the track alone and closes the menu. A MIDI output's port shows its channels in the same place instead.")
        .when("While the menu of inputs is open"),
    on(&[INPUT_BESIDE], Click, ANY, Keys::ANY, "Closes the menu and selects its track alone; the press goes no further.")
        .when("Anywhere in the window but on a row of the menu"),
    on(&[INPUT_ROW], Hover, ANY, Keys::ANY, "The row under the pointer lights up."),
    on(&[MUTE, SOLO, ARM, AS_ONE, FREEZE, INSTRUMENT, FX_CHIP, FORMAT, AUTO_MODE, SENDS, OUTPUT], Hover, ANY, Keys::ANY, "M, S, R and the freeze button lift. After a rest a tooltip gives its name, its key and its action."),
    // The pan.
    on(&[PAN], Drag, ANY, Keys::PLAIN.free(CMD | ALT | CTRL), "Turns the pan knob of that track alone, which becomes the selection, as one undo step: up or right turns it right, 52 points from hard left to hard right, measured from the press; written to its automation lane when that is being written.")
        .when("Line 2. ⌘ and ⇧ do not select here")
        .cursor("ResizeVertical"),
    on(&[PAN], Drag, ANY, Keys::held(SHIFT).free(CMD | ALT | CTRL), "Pans ten times finer. ⇧ is read every frame: what was dragged before it went down or up stays, and only what follows goes at the new rate, so the value never jumps."),
    on(&[PAN], Double, ANY, Keys::ANY, "Centres the pan of that track, which becomes the selection, at the second press.")
        .when("Two presses within 0.5 s; one that moved more than 2 points is not the first of two"),
    nothing(&[PAN], Click, ANY, Keys::ANY, "a single click changes nothing, not even the selection"),
    on(&[PAN], Escape, ANY, Keys::ANY, "Puts the pan back where it was and ends the drag."),
    on(&[PAN], Hover, ANY, Keys::ANY, "The knob lifts and its ring and position (C, L30, R100) come up to the text's colour; also while it is dragged.")
        .cursor("ResizeVertical"),
    // The volume of the Mix headers, as the pan.
    on(&[VOLUME], Drag, ANY, Keys::PLAIN.free(CMD | ALT | CTRL), "Sets the volume of that track alone, which becomes the selection, as one undo step: right is louder, on the fader's law, 120 points from silence to +12 dB, measured from the press; written to its automation lane when that is being written.")
        .when("Line 2 of the Mix headers. ⌘ and ⇧ do not select here")
        .cursor("ResizeHorizontal"),
    on(&[VOLUME], Drag, ANY, Keys::held(SHIFT).free(CMD | ALT | CTRL), "Ten times finer. ⇧ is read every frame: what was dragged before it went down or up stays."),
    on(&[VOLUME], Double, ANY, Keys::ANY, "Puts the volume of that track, which becomes the selection, back to 0 dB, at the second press.")
        .when("Two presses within 0.5 s; one that moved more than 2 points is not the first of two"),
    nothing(&[VOLUME], Click, ANY, Keys::ANY, "a single click changes nothing, not even the selection"),
    on(&[VOLUME], Escape, ANY, Keys::ANY, "Puts the volume back where it was and ends the drag."),
    on(&[VOLUME], Hover, ANY, Keys::ANY, "It lifts and its value comes up to the text's colour; also while it is dragged.")
        .cursor("ResizeHorizontal"),
    // A folder's triangle.
    on(&[TRIANGLE], Click, ANY, Keys::ANY, "Folds or unfolds the folder, at the press; the selection stays.")
        .when("On a track with tracks inside it; it wins over the name and the header's drag, and loses to the lower edge"),
    on(&[TRIANGLE], Escape, ANY, Keys::ANY, "What Escape does with no button down: deselects all, or clears the range when nothing is selected."),
    // The lower edge.
    on(&[GRIP], Drag, ANY, Keys::ANY, "Sets that track's own height, 24 to 520 points, or the height of all selected tracks when it is one of them; within 2 points of the common height it lands on it. No undo step: it is the view's.")
        .when("The lowest 4 points of a track's own row, across the header; it wins over the triangle, the buttons and the header's drag. It holds from the press, with no distance to start: a press alone already gives every selected track the height of the one pressed")
        .cursor("ResizeVertical"),
    on(&[GRIP], Double, ANY, Keys::ANY, "Puts the height of the track, or of all selected tracks when it is one of them, back to the common height, at the second press.")
        .when("Second press on the same track's edge within 0.5 s"),
    on(&[GRIP], Escape, ANY, Keys::ANY, "Puts every track's height back to what it was at the press."),
    // Under the last header, and the foot.
    on(&[BELOW], Double, ANY, Keys::ANY, "Clears the selection of tracks and adds a track at the bottom of the list, at the second press.")
        .when("Two presses under the last row within 0.5 s, here or in the lanes"),
    nothing(&[BELOW], Click, ANY, Keys::ANY, "a single click under the last header selects and deselects nothing"),
    nothing(&[BELOW], Drag, ANY, Keys::ANY, "nothing is there to take hold of"),
    on(&[BELOW, FOOT], Escape, ANY, Keys::ANY, "What Escape does with no button down: deselects all, or clears the range when nothing is selected."),
    on(&[FOOT], Click, ANY, Keys::ANY, "Shows every hidden track again, at the press.")
        .when("A bar pinned under the headers while tracks are hidden or a visibility set is shown; it takes every press on it, and with no track hidden the press does nothing"),
    on(&[FOOT], Hover, ANY, Keys::ANY, "The foot lights up, and 'Show all' with it.")
        .when("While tracks are hidden"),
    // A comment's pin on the track, after its name (`comments.rs`).
    on(&[COMMENT_PIN], Click, ANY, Keys::PLAIN.free(CMD | SHIFT | ALT), "Opens its conversation under the pin, with any tool: it selects nothing and moves nothing. On the press. A press on another pin opens that one instead.")
        .cursor("Stays an arrow"),
    nothing(&[COMMENT_PIN], Drag, ANY, Keys::ANY, "the press is the pin's: a drag from it moves no track"),
];
