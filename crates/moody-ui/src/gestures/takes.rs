//! Take lanes: a take's row under its track, its header, and the cut between two pieces in the own row of a track with takes.
//!
//! What is not here is in the lanes' lines: a take under a tool other than Select and Draw
//! is an item (`lanes::ITEM_BODY`), empty space in a take's row or the "New take" row under
//! a tool other than Draw is empty lane space (`lanes::EMPTY`), and a piece in the own row
//! of a track with takes is an item there. Files dropped on a take's row land on its track
//! (`lanes::LANE_ROW`).

use super::Kind::{Click, Double, Drag, Escape, Hover};
use super::{ALT, CMD, CTRL, Gesture, Keys, Place, SHIFT, Tools, Zone, nothing, on};
use crate::app::{DRAW, SELECT};

const Z: Zone = Zone::TakeLanes;
pub(crate) const TAKE_BODY: Place = Place(Z, "Take body");
pub(crate) const TAKE_EDGE: Place = Place(Z, "Take edge");
pub(crate) const TAKE_FADE: Place = Place(Z, "Take fade corner");
pub(crate) const TAKE_GAIN: Place = Place(Z, "Take gain handle");
pub(crate) const ROW_EMPTY: Place = Place(Z, "Empty space in a take's row");
pub(crate) const NEW_ROW: Place = Place(Z, "New take row");
pub(crate) const CUT: Place = Place(Z, "Cut between two pieces in the track's own row");
pub(crate) const DISCLOSURE: Place = Place(Z, "Takes control in a track's header");
pub(crate) const LANE_NAME: Place = Place(Z, "Take row's name");
pub(crate) const LANE_SOLO: Place = Place(Z, "Take row's S button");
pub(crate) const LANE_HEAD: Place = Place(Z, "Rest of a take row's header");
pub(crate) const NEW_HEAD: Place = Place(Z, "New take row's header");

/// Every zone of a take.
const TAKE: &[Place] = &[TAKE_BODY, TAKE_EDGE, TAKE_FADE, TAKE_GAIN];
/// Those a click on which selects it alone.
const TAKE_BUT_GAIN: &[Place] = &[TAKE_BODY, TAKE_EDGE, TAKE_FADE];
/// Where a swipe can begin.
const SWIPED: &[Place] = &[TAKE_BODY, TAKE_EDGE, TAKE_FADE, TAKE_GAIN, ROW_EMPTY];
/// The header of a take's row and of the empty one under them.
const HEADS: &[Place] = &[LANE_NAME, LANE_SOLO, LANE_HEAD, NEW_HEAD];

const SEL: Tools = Tools::of(&[SELECT]);
const PEN: Tools = Tools::of(&[DRAW]);
/// The tools that take a cut, and a take as a take.
const BOTH: Tools = Tools::of(&[SELECT, DRAW]);
const PLAIN: Keys = Keys::PLAIN;
/// Whatever is down but `⌥`.
const NOT_ALT: Keys = Keys::PLAIN.free(CMD | SHIFT | CTRL);

pub(crate) const LINES: &[Gesture] = &[
    // A take, with the Select tool.
    on(TAKE_BUT_GAIN, Click, SEL, PLAIN.free(ALT | CTRL), "Selects only this take: at the press when it was not selected or was pressed on an edge or a fade corner, on release when its body was one of several selected.")
        .when("The last take of the row under the pointer"),
    on(&[TAKE_GAIN], Click, SEL, PLAIN.free(CTRL), "Selects the take alone when it was not selected; one of several selected leaves the selection as it is.")
        .cursor("ResizeVertical"),
    on(&[TAKE_GAIN], Click, SEL, Keys::held(ALT).free(CTRL), "Selects only this take, also when it was one of several selected."),
    on(TAKE_BUT_GAIN, Click, SEL, Keys::held(CMD).free(ALT | SHIFT), "Toggles the take in the selection: added at the press, taken out on release when it was in it. ⇧ with ⌘ makes no difference, unlike on an item in a track's own row."),
    on(&[TAKE_GAIN], Click, SEL, Keys::held(CMD).free(SHIFT), "Adds the take to the selection at the press. One that was in it stays in it, unlike on the body."),
    on(&[TAKE_GAIN], Click, SEL, Keys::held(CMD | ALT).free(SHIFT), "Toggles the take in the selection, as on its body."),
    on(TAKE, Click, SEL, Keys::held(SHIFT).free(ALT | CTRL), "Toggles the take in the selection at once, on the press. No drag can follow."),
    nothing(TAKE, Click, BOTH, Keys::held(CTRL), "⌃ alone is a right click: the menu opens on release. With the Select tool the press has selected the take as a plain press does; the Draw tool does not act"),
    on(&[TAKE_BODY, TAKE_EDGE], Double, SEL, PLAIN.free(CMD | CTRL), "On a MIDI take, opens the Editor on it. On an audio take nothing more than the two clicks.")
        .when("Second click within 0.5 s on the same take"),
    on(&[TAKE_FADE], Double, SEL, PLAIN.free(CMD | CTRL), "Cycles the fade's shape to the next one, as one undo step, and selects only this take. On a MIDI take it opens the Editor as well.")
        .when("The fade has a length"),
    on(&[TAKE_GAIN], Double, SEL, PLAIN.free(CMD | CTRL), "Puts every selected take back to 0 dB; an unselected take is selected alone first."),
    on(TAKE, Double, SEL, Keys::held(ALT).free(CMD | CTRL), "Chooses the take: it plays over its own length, or, playing already, is glued to the pieces beside it that carry on. On a fade corner with a fade it cycles the fade's shape as well.")
        .when("⌥ on the second click, within 0.5 s"),
    on(&[TAKE_BODY], Drag, SEL, PLAIN.free(SHIFT), "Sideways it swipes the comp: the take's lane plays over the stretch swept, snapped, as one undo step, no audio moves and the selection goes back to what it was. Up or down it lifts the take, and the selected takes of its track with it, to the row level with the pointer: a row of its own track or of another's takes, the New take row for a lane of its own, another track's own row for the first lane free there. Once lifted it moves in time too after 8 points sideways, snapped.")
        .when("The first 6 points decide between the swipe and the lift, and the drag does not change its mind; ⇧ at the press toggles instead and no drag follows")
        .cursor("PointingHand until decided and while swiping, Grab once lifted"),
    on(&[TAKE_BODY], Drag, SEL, Keys::held(CMD).free(SHIFT), "As the plain drag, not snapped: ⌘ is read every frame. The press has added the take to the selection, which a swipe takes back."),
    on(&[TAKE_BODY], Drag, SEL, Keys::held(ALT).free(CMD | SHIFT), "Places a copy of the take, and of the selected takes of its track, in the row it is dragged to and leaves them; never a swipe. ⌘: not snapped.")
        .when("⌥ is read at the press only; starts after 3 points")
        .cursor("Grab"),
    on(&[TAKE_BODY], Drag, SEL, Keys::held(CTRL).free(ALT | CMD | SHIFT), "Slips the take's contents inside its edges by the distance dragged, not snapped; the take keeps its row and its place.")
        .when("⌃ is read every frame and wins over ⌥; held from the press it is never a swipe")
        .cursor("Grab"),
    on(&[TAKE_EDGE], Drag, SEL, Keys::ANY, "Trims that end of the take, the audio staying where it is; snaps to item edges, the standing playhead, shown transients and the grid. ⌘: not snapped.")
        .when("The 6 points at an end, below the fade corner; a take under 24 points wide has no zones and is all body")
        .cursor("ResizeHorizontal"),
    on(&[TAKE_FADE], Drag, SEL, Keys::ANY, "Sets the fade's length; up or down past 6 points bends it, in the same undo step. Not snapped.")
        .when("The corner at the top of an end of a take at least 48 points wide in a row that leaves it 24 high; the dot where a fade ends does not take hold here, unlike in a track's own row")
        .cursor("Crosshair"),
    on(&[TAKE_GAIN], Drag, SEL, Keys::ANY, "Changes the level of every selected take by 0.1 dB a point, up louder.")
        .when("The middle 40% of the top of a take wider than 60 points")
        .cursor("ResizeVertical"),
    on(&[TAKE_BODY], Hover, SEL, Keys::ANY, "The pointing hand says that a drag along the row would choose the take for the comp; with ⌥ or ⌃ the open hand, for a copy or a slip.")
        .cursor("PointingHand; Grab with ⌥ or ⌃"),
    on(&[TAKE_EDGE, TAKE_FADE, TAKE_GAIN], Hover, SEL, Keys::ANY, "The zone under the pointer lights up before the press.")
        .cursor("ResizeHorizontal on an edge, Crosshair on a fade corner, ResizeVertical on the gain handle"),
    // A take's row, with the Draw tool.
    on(TAKE, Click, PEN, Keys::ANY, "Chooses the take: it plays over its whole length. On release, for the take that was under the press; the selection stays.")
        .cursor("PointingHand"),
    on(&[ROW_EMPTY], Click, PEN, PLAIN.free(SHIFT | ALT | CTRL), "Places the playhead there, snapped to the grid; the selection stays.")
        .when("With the other tools this is empty lane space, as in a track's own row"),
    on(&[ROW_EMPTY], Click, PEN, Keys::held(CMD).free(SHIFT | ALT | CTRL), "Places the playhead there, not snapped."),
    on(SWIPED, Drag, PEN, Keys::ANY, "Swipes the comp: the row's lane plays over the stretch swept, snapped at both ends, as one undo step; back where it began nothing is changed. ⌘: not snapped.")
        .when("Starts after 3 points, on a take or beside one"),
    on(SWIPED, Hover, PEN, Keys::ANY, "The pointing hand, wherever a swipe can begin.").cursor("PointingHand"),
    nothing(&[NEW_ROW], Click, PEN, Keys::ANY, "the row has no lane for a swipe to play; with the other tools it is empty lane space"),
    nothing(&[NEW_ROW], Drag, PEN, Keys::ANY, "the row has no lane for a swipe to play"),
    // The cut between two pieces that play.
    on(&[CUT], Click, BOTH, Keys::ANY, "Selects the two pieces that meet there, in place of what was selected, on the press.")
        .when("Within 5 points of the cut or anywhere on its crossfade, the nearest cut; it wins over the pieces' edges. None while a lane is heard alone")
        .cursor("ResizeHorizontal"),
    on(&[CUT], Double, BOTH, NOT_ALT, "Cycles the crossfade's shape between linear and equal power.")
        .when("The cut has a crossfade; second click within 0.5 s"),
    on(&[CUT], Double, BOTH, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Takes the crossfade away: the pieces meet on the cut again.")
        .when("The cut has a crossfade; ⌥ on the second click"),
    on(&[CUT], Drag, BOTH, NOT_ALT, "Moves the cut: both pieces are trimmed and no audio moves; snaps to item edges, the standing playhead and the grid. ⌘: not snapped.")
        .when("Starts after 3 points"),
    on(&[CUT], Drag, BOTH, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Makes a crossfade over the cut of twice the distance dragged, 10 s at most; back at the cut there is none.")
        .when("⌥ is read at the press only"),
    on(&[CUT], Hover, BOTH, Keys::ANY, "The cut lights up.").cursor("ResizeHorizontal"),
    // The headers.
    on(&[DISCLOSURE], Click, Tools::ANY, Keys::ANY, "Selects that track alone and shows or hides its take rows, on the press.")
        .when("A track with takes; ⌃ alone is a right click and does not reach it"),
    on(&[LANE_SOLO], Click, Tools::ANY, Keys::ANY, "Hears that lane alone in place of what plays, or stops hearing it alone, on the press.")
        .when("⌃ alone is a right click and does not reach it"),
    on(&[LANE_NAME], Double, Tools::ANY, Keys::ANY, "Opens the name for editing in place, all of it selected.")
        .when("Second press within 0.5 s on the same name"),
    nothing(&[LANE_NAME], Click, Tools::ANY, Keys::ANY, "a single click on the name only waits for a second"),
    nothing(&[LANE_HEAD, NEW_HEAD], Click, Tools::ANY, Keys::ANY, "nothing is on that part of the header"),
    nothing(HEADS, Drag, Tools::ANY, Keys::ANY, "a take row's header is not dragged: a lane is moved from its menu"),
    // Escape while the button is down.
    on(&[TAKE_BODY, TAKE_EDGE, TAKE_FADE, TAKE_GAIN, ROW_EMPTY, CUT], Escape, BOTH, Keys::ANY, "Takes the drag back: nothing is changed, there is no undo step and the press is over. Before the drag has begun it does what Escape does with no button down (deselects all, or clears the range when nothing is selected)."),
    on(&[NEW_ROW, DISCLOSURE, LANE_NAME, LANE_SOLO, LANE_HEAD, NEW_HEAD], Escape, Tools::ANY, Keys::ANY, "Does what Escape does with no button down: deselects all, or clears the range when nothing is selected."),
];
