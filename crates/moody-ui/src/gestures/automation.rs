//! Automation rows: their headers, points, curves and empty space.
//!
//! With the Range tool a press outside the time range draws the range as anywhere in the
//! lanes (`lanes::RANGED`), and files dropped on an automation row find no track there
//! (`lanes::LANE_ROW`). The mode chip is a button of the track's header.

use super::Kind::{Click, Double, Drag, Escape, Hover};
use super::{ALT, CMD, CTRL, Gesture, Keys, Place, SHIFT, Tools, Zone, nothing, on};
use crate::app::{DRAW, ERASE, RANGE, SELECT};

const Z: Zone = Zone::Automation;
pub(crate) const HEAD: Place = Place(Z, "Automation row's header");
pub(crate) const POINT: Place = Place(Z, "Automation point");
pub(crate) const SEGMENT: Place = Place(Z, "Curve between two points");
pub(crate) const EMPTY: Place = Place(Z, "Empty space of an automation row");

/// The row in the lanes.
const ROW: &[Place] = &[POINT, SEGMENT, EMPTY];
/// Where no point is: the curve is only a place of its own with `⌥`.
const BESIDE: &[Place] = &[SEGMENT, EMPTY];

const SEL: Tools = Tools::of(&[SELECT]);
const PEN: Tools = Tools::of(&[DRAW]);
const RUBBER: Tools = Tools::of(&[ERASE]);
const SPAN: Tools = Tools::of(&[RANGE]);
/// The tools that have nothing to do on an automation row.
const OTHERS: Tools = Tools::but(&[SELECT, DRAW, ERASE, RANGE]);
const PLAIN: Keys = Keys::PLAIN;
/// Whatever is down but `⌥`.
const NOT_ALT: Keys = Keys::PLAIN.free(CMD | SHIFT | CTRL);

pub(crate) const LINES: &[Gesture] = &[
    // The header.
    on(&[HEAD], Click, Tools::ANY, Keys::ANY, "Selects the row's track alone and makes it the one a ⇧-click extends from, on the press.")
        .when("The whole header, name and value alike; ⌘ and ⇧ do not add as they do on a track's header"),
    nothing(&[HEAD], Drag, Tools::ANY, Keys::ANY, "an automation row's header is not dragged"),
    // Points, with the Select tool.
    on(&[POINT], Click, SEL, PLAIN, "Selects only this point, in every lane: at the press when it was not selected, on release when it was one of several.")
        .when("Within 6 points of it, the nearest; a point wins over the curve and over drawing with ⌥")
        .cursor("Grab"),
    on(&[POINT], Click, SEL, Keys::held(CMD), "Toggles the point in the selection: added at the press, taken out on release when it was in it."),
    on(&[POINT], Click, SEL, Keys::held(ALT).free(CMD | CTRL), "Deletes the point, on the press, as the Erase tool does, and deselects all points.")
        .when("⌥ at the press; with ⇧ too it toggles the point instead"),
    nothing(&[POINT], Drag, SEL, Keys::held(ALT).free(CMD | CTRL), "the ⌥-press has deleted the point"),
    on(&[POINT], Click, SEL, Keys::held(SHIFT).free(CMD | ALT | CTRL), "Toggles the point in the selection at once, on the press. No drag can follow."),
    on(&[POINT], Drag, SEL, Keys::ANY, "Moves the point in time, snapped to the grid, and in value, which is written beside it; with several selected all of them, those of other lanes too, by the same time and the same part of their travel. One undo step; the moved points stay selected. ⌘: not snapped. ⇧: the value moves a tenth as far, from where it is when ⇧ goes down, and on at the full rate from where it is when ⇧ is let go.")
        .when("Starts after 3 points. ⌘ and ⇧ are read every frame; ⇧ at the press toggles instead and no drag follows")
        .cursor("Grabbing"),
    // The curve, with `⌥`.
    on(&[SEGMENT], Drag, SEL, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Bends the curve between the two points, the curve following the hand: 80 points for the whole way. ⇧: a tenth as fast, from where it is when ⇧ goes down or up.")
        .when("⌥ at the press, within 6 points of the curve and of no point; not on a stepped lane or one drawn as blocks, a level stretch or a jump")
        .cursor("ResizeVertical"),
    on(&[SEGMENT], Double, SEL, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Straightens the curve between the two points.")
        .when("Second ⌥-click on the same stretch within 0.5 s"),
    nothing(&[SEGMENT], Click, SEL, Keys::held(ALT).free(CMD | SHIFT | CTRL), "a single ⌥-click on the curve only waits for a second"),
    on(&[SEGMENT], Hover, SEL, Keys::held(ALT).free(CMD | SHIFT | CTRL), "The pointer says that a drag would bend the curve.").cursor("ResizeVertical"),
    // Beside the points, with the Select tool.
    on(BESIDE, Click, SEL, PLAIN, "Deselects the points of every lane, on the press, and places the playhead there, snapped to the grid. The selected items stay selected.")
        .when("Without ⌥ the curve is not a place of its own"),
    on(BESIDE, Click, SEL, Keys::held(SHIFT).free(CTRL), "Places the playhead there, snapped; the points stay selected."),
    on(BESIDE, Click, SEL, Keys::held(CMD).free(SHIFT), "Places the playhead there, not snapped; the points stay selected."),
    on(&[EMPTY], Click, SEL, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Adds a point at the pointer's time and value, as the Draw tool does. ⌘: not snapped.")
        .when("⌥ at the press; also on the curve of a stepped lane, which cannot be bent"),
    on(BESIDE, Drag, SEL, PLAIN.free(CTRL), "A rubber band over the points of every automation row it crosses: they become the selection. The playhead stays.")
        .when("Starts after 3 points"),
    on(BESIDE, Drag, SEL, Keys::held(SHIFT).free(CMD | CTRL), "A rubber band that adds the points it holds to those selected at the press.")
        .when("⇧ or ⌘ is read at the press only, unlike for the band over items"),
    on(BESIDE, Drag, SEL, Keys::held(CMD).free(CTRL), "As with ⇧: here ⌘ adds, and has nothing to do with snap."),
    on(&[EMPTY], Drag, SEL, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Draws a stretch, as the Draw tool does. ⌘: points wherever the hand went."),
    // The Draw tool.
    on(ROW, Click, PEN, Keys::ANY, "Adds a point at the pointer's time, snapped to the grid, and value. ⌘: not snapped.")
        .when("Anywhere in the row: a point there is not taken hold of")
        .cursor("Crosshair"),
    on(ROW, Drag, PEN, Keys::ANY, "Draws a stretch: a point on each grid line the hand passed, less those a straight line between the others gives back, in place of what was there; going back draws it again. One undo step, and the value is written beside the hand. ⌘: points wherever the hand went, read every frame.")
        .when("Starts after 3 points; a drag that never leaves the grid step it began in adds one point on release"),
    on(ROW, Hover, PEN, Keys::ANY, "The crosshair, anywhere in the row.").cursor("Crosshair"),
    // The Erase tool.
    on(&[POINT], Click, RUBBER, Keys::ANY, "Deletes the point, on the press, and deselects all points. Dragging on erases no more.")
        .cursor("PointingHand"),
    nothing(BESIDE, Click, RUBBER, Keys::ANY, "the Erase tool deletes the point it is on, and nothing beside one"),
    nothing(ROW, Drag, RUBBER, Keys::ANY, "the Erase tool acts at the press and does not follow the pointer"),
    // The Range tool.
    on(ROW, Drag, SPAN, Keys::ANY, "Moves the automation of that row inside the time range, and the range with it, snapped to the grid. ⌘: not snapped.")
        .when("The press is at a time within the range, its ends included: there it wins over taking hold of the range's edge. Outside it the tool draws the range as anywhere in the lanes"),
    nothing(ROW, Click, SPAN, Keys::ANY, "a click inside the range leaves it and the automation as they are"),
    // The other tools.
    nothing(ROW, Click, OTHERS, Keys::ANY, "the Split, Glue, Mute, Stretch and Listen tools have nothing to do on an automation row; the press is taken and nothing below gets it"),
    nothing(ROW, Drag, OTHERS, Keys::ANY, "these tools have nothing to do on an automation row"),
    // Any tool.
    on(&[POINT], Hover, Tools::but(&[DRAW]), Keys::ANY, "The point's ring grows.")
        .cursor("Grab with the Select tool, PointingHand with the Erase tool"),
    // Escape while the button is down.
    on(&[POINT], Escape, SEL, Keys::ANY, "Takes the move back: nothing is changed, there is no undo step and the press is over. Before the drag has begun it does what Escape does with no button down."),
    on(BESIDE, Escape, SEL, NOT_ALT, "Does not end a rubber band: it does what Escape does with no button down (deselects all items, or clears the range when none is selected), and the band goes on at the next move."),
    on(BESIDE, Escape, SEL, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Takes the bend or the stretch drawn back, and the press is over. Before the drag has begun it does what Escape does with no button down."),
    on(ROW, Escape, PEN, Keys::ANY, "Takes the stretch drawn back and the press is over: no point is added. Before the drag has begun it does what Escape does with no button down, and letting go still adds the point."),
    on(ROW, Escape, SPAN, Keys::ANY, "Takes the move back and puts the range where it was."),
    on(ROW, Escape, Tools::but(&[SELECT, DRAW, RANGE]), Keys::ANY, "Does what Escape does with no button down: deselects all, or clears the range when nothing is selected."),
    on(&[HEAD], Escape, Tools::ANY, Keys::ANY, "Does what Escape does with no button down: deselects all, or clears the range when nothing is selected."),
];
