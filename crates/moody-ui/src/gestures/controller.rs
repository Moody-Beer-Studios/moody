//! The controller's window (`controller/`): a MIDI controller drawn as it stands on the desk.
//! Played, its controls are turned and struck; laid out, they are moved.

use super::Kind::{Click, Double, Drag, Escape, Hover, Right};
use super::{CMD, Gesture, Keys, Place, SHIFT, Zone, nothing, on};

const Z: Zone = Zone::Controller;
pub(crate) const NAME: Place = Place(Z, "Name of the controller");
pub(crate) const BUTTON: Place = Place(Z, "Button in the bar or the foot");
pub(crate) const TURNED: Place = Place(Z, "Knob, fader or strip");
pub(crate) const STRUCK: Place = Place(Z, "Pad, button or key");
pub(crate) const PLAYS: Place = Place(Z, "Name on or under a control: what it plays");
pub(crate) const REST: Place = Place(Z, "Controller’s window elsewhere");
pub(crate) const LOOSE: Place = Place(Z, "Control, while it is laid out");
pub(crate) const CORNER: Place = Place(Z, "Corner of the one chosen, while it is laid out");
pub(crate) const GRID: Place = Place(Z, "Empty spot of the grid, while it is laid out");

/// Where a press acts at once, or does nothing.
const ACTED: &[Place] = &[NAME, BUTTON, REST];
const EVERY: &[Place] = &[NAME, BUTTON, TURNED, STRUCK, PLAYS, REST, LOOSE, CORNER, GRID];

pub(crate) const LINES: &[Gesture] = &[
    on(&[NAME], Click, Keys::ANY, "Lists the controllers drawn, to show another, begin a new one, rename it, or save and open a drawing as a file. On the press.")
        .cursor("PointingHand"),
    on(&[BUTTON], Click, Keys::ANY, "Does what it says, on the press.").cursor("PointingHand"),
    // Played.
    on(&[TURNED], Drag, Keys::PLAIN.free(CMD | super::ALT | super::CTRL), "Turns it, up or right (a fader up): the values it plays follow at once, one undo step a drag, and the real one then has to catch them. The pitch bend and the modulation of an untied strip go to the armed track; the bend springs back.")
        .cursor("ResizeVertical"),
    on(&[TURNED], Drag, Keys::held(SHIFT).free(CMD | super::ALT | super::CTRL), "The same, finer: 1 200 points from end to end instead of 160. Pressed or let go during the drag it counts from there.")
        .cursor("ResizeVertical"),
    on(&[TURNED], Click, Keys::ANY, "Presses the knob, as the real one: its press plays its value, or waits for one when it has none.")
        .when("A knob whose press was laid out; on another nothing happens"),
    on(&[TURNED], Escape, Keys::ANY, "The values go back to where they were before the drag."),
    on(&[STRUCK], Click, Keys::ANY, "Goes down on the press and up when it is let go: it plays the value tied to it, else runs its action, else plays the armed track, as the real one does.")
        .cursor("PointingHand"),
    nothing(&[STRUCK], Drag, Keys::ANY, "it stays down until it is let go"),
    on(&[STRUCK], Escape, Keys::ANY, "It comes up."),
    on(&[PLAYS], Click, Keys::ANY, "One that plays nothing waits for a value to be pressed in an effect's window; pressed again it stops. One that plays a value opens the panel of that tie; one that plays several lists them first; one that runs an action opens its menu.")
        .cursor("PointingHand"),
    on(&[PLAYS], Drag, Keys::ANY, "Draws a line to the pointer; let go on a value in an effect's window or the mixer's column, the control plays it."),
    on(&[PLAYS], Right, Keys::ANY, "As a click on its name, anywhere on the control."),
    on(&[PLAYS], Escape, Keys::ANY, "The line goes; nothing is tied."),
    on(&[TURNED, STRUCK, PLAYS], Hover, Keys::ANY, "The control is tinted, and the values it plays are framed in the effects' windows; a value under the pointer there tints its control here."),
    nothing(&[REST], Click, Keys::ANY, "the room between the controls takes no press"),
    // Laid out.
    on(&[LOOSE], Click, Keys::PLAIN.free(CMD | super::ALT | super::CTRL), "Chooses it, on the press; the foot says what it sends and what it can be."),
    on(&[LOOSE], Click, Keys::held(SHIFT).free(CMD | super::ALT | super::CTRL), "Adds it to those chosen, or takes it from them."),
    on(&[LOOSE], Drag, Keys::ANY, "Moves those chosen by whole steps of the grid. Let go on one of its size they change places; on anything else they go back.")
        .cursor("Move"),
    on(&[LOOSE], Escape, Keys::ANY, "They go back to where they were."),
    on(&[CORNER], Drag, Keys::ANY, "Makes it larger or smaller by whole steps, as far as there is room.").cursor("ResizeNwSe"),
    on(&[CORNER], Escape, Keys::ANY, "It keeps the size it had."),
    nothing(&[CORNER], Click, Keys::ANY, "its size is dragged"),
    on(&[GRID], Click, Keys::PLAIN.free(CMD | super::ALT | super::CTRL), "Nothing is chosen any more, on the press."),
    nothing(&[GRID], Click, Keys::held(SHIFT).free(CMD | super::ALT | super::CTRL), "with ⇧ those chosen stay chosen"),
    on(&[GRID], Drag, Keys::PLAIN.free(CMD | super::ALT | super::CTRL), "Chooses every control the frame touches."),
    on(&[GRID], Drag, Keys::held(SHIFT).free(CMD | super::ALT | super::CTRL), "Adds every control the frame touches to those chosen."),
    on(&[GRID], Escape, Keys::ANY, "The frame goes."),
    nothing(ACTED, Drag, Keys::ANY, "the press has acted already, or nothing is there"),
    nothing(ACTED, Escape, Keys::ANY, "the press has acted already; with no button down Escape stops a control that waits, then lets go of what is chosen, then ends laying out"),
    nothing(EVERY, Double, Keys::ANY, "a second click is a click"),
    nothing(&[NAME, BUTTON, REST, LOOSE, CORNER, GRID], Right, Keys::ANY, "no menu there"),
];
