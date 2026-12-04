//! Automation rows: their headers, points, curves and empty space.
//!
//! A `⇧⌥`-press outside the time range draws the range as anywhere in the lanes
//! (`lanes::RANGED`), and files dropped on an automation row find no track there
//! (`lanes::LANE_ROW`). The mode chip is a button of the track's header.

use super::Kind::{Click, Double, Drag, Escape, Hover};
use super::{ALT, CMD, CTRL, Gesture, Keys, Place, SHIFT, Zone, nothing, on};

const Z: Zone = Zone::Automation;
pub(crate) const HEAD: Place = Place(Z, "Automation row's header");
pub(crate) const POINT: Place = Place(Z, "Automation point");
pub(crate) const SEGMENT: Place = Place(Z, "Curve between two points");
pub(crate) const EMPTY: Place = Place(Z, "Empty space of an automation row");

/// The row in the lanes.
const ROW: &[Place] = &[POINT, SEGMENT, EMPTY];
/// Where no point is: the curve is only a place of its own with `⌥`.
const BESIDE: &[Place] = &[SEGMENT, EMPTY];

const PLAIN: Keys = Keys::PLAIN;
/// Whatever is down but `⌥`.
const NOT_ALT: Keys = Keys::PLAIN.free(CMD | SHIFT | CTRL);

pub(crate) const LINES: &[Gesture] = &[
    // The header.
    on(&[HEAD], Click, Keys::ANY, "Selects the row's track alone and makes it the one a ⇧-click extends from, on the press.")
        .when("The whole header, name and value alike; ⌘ and ⇧ do not add as they do on a track's header"),
    nothing(&[HEAD], Drag, Keys::ANY, "an automation row's header is not dragged"),
    // Points.
    on(&[POINT], Click, PLAIN, "Selects only this point, in every lane: at the press when it was not selected, on release when it was one of several.")
        .when("Within 6 points of it, the nearest; a point wins over the curve and over drawing with ⌥")
        .cursor("Grab"),
    on(&[POINT], Click, Keys::held(CMD), "Toggles the point in the selection: added at the press, taken out on release when it was in it."),
    on(&[POINT], Click, Keys::held(ALT).free(CMD | CTRL), "Deletes the point, on the press, and deselects all points.")
        .when("⌥ at the press; with ⇧ too it toggles the point instead"),
    nothing(&[POINT], Drag, Keys::held(ALT).free(CMD | CTRL), "the ⌥-press has deleted the point"),
    on(&[POINT], Click, Keys::held(SHIFT).free(CMD | ALT | CTRL), "Toggles the point in the selection at once, on the press. No drag can follow."),
    on(&[POINT], Drag, Keys::ANY, "Moves the point in time, snapped to the grid, and in value, which is written beside it; with several selected all of them, those of other lanes too, by the same time and the same part of their travel. One undo step; the moved points stay selected. ⌘: not snapped. ⇧: the value moves a tenth as far, from where it is when ⇧ goes down, and on at the full rate from where it is when ⇧ is let go.")
        .when("Starts after 3 points. ⌘ and ⇧ are read every frame; ⇧ at the press toggles instead and no drag follows")
        .cursor("Grabbing"),
    // The curve, with `⌥`.
    on(&[SEGMENT], Drag, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Bends the curve between the two points, the curve following the hand: 80 points for the whole way. ⇧: a tenth as fast, from where it is when ⇧ goes down or up.")
        .when("⌥ at the press, within 6 points of the curve and of no point; not on a stepped lane or one drawn as blocks, a level stretch or a jump")
        .cursor("ResizeVertical"),
    on(&[SEGMENT], Double, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Straightens the curve between the two points.")
        .when("Second ⌥-click on the same stretch within 0.5 s"),
    nothing(&[SEGMENT], Click, Keys::held(ALT).free(CMD | SHIFT | CTRL), "a single ⌥-click on the curve only waits for a second"),
    on(&[SEGMENT], Hover, Keys::held(ALT).free(CMD | SHIFT | CTRL), "The pointer says that a drag would bend the curve.").cursor("ResizeVertical"),
    // Beside the points.
    on(BESIDE, Click, PLAIN, "Deselects the points of every lane, on the press, and places the playhead there, snapped to the grid. The selected items stay selected.")
        .when("Without ⌥ the curve is not a place of its own"),
    on(BESIDE, Click, Keys::held(SHIFT).free(CTRL), "Places the playhead there, snapped; the points stay selected."),
    on(BESIDE, Click, Keys::held(CMD).free(SHIFT), "Places the playhead there, not snapped; the points stay selected."),
    on(&[EMPTY], Click, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Adds a point at the pointer's time and value, ⌘: not snapped.")
        .when("⌥ at the press; also on the curve of a stepped lane, which cannot be bent"),
    on(BESIDE, Drag, PLAIN.free(CTRL), "A rubber band over the points of every automation row it crosses: they become the selection. The playhead stays.")
        .when("Starts after 3 points"),
    on(BESIDE, Drag, Keys::held(SHIFT).free(CMD | CTRL), "A rubber band that adds the points it holds to those selected at the press.")
        .when("⇧ or ⌘ is read at the press only, unlike for the band over items"),
    on(BESIDE, Drag, Keys::held(CMD).free(CTRL), "As with ⇧: here ⌘ adds, and has nothing to do with snap."),
    on(&[EMPTY], Drag, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Draws a stretch, ⌘: points wherever the hand went."),
    // `⇧⌥` inside the time range.
    on(ROW, Drag, Keys::held(SHIFT | ALT).free(CMD | CTRL), "Moves the automation of that row inside the time range, and the range with it, snapped to the grid. ⌘: not snapped.")
        .when("The press is at a time within the range, its ends included. Outside it ⇧⌥ draws the range as anywhere in the lanes"),
    nothing(ROW, Click, Keys::held(SHIFT | ALT).free(CMD | CTRL), "a ⇧⌥-click inside the range leaves it and the automation as they are"),
    on(ROW, Escape, Keys::held(SHIFT | ALT).free(CMD | CTRL), "Takes the move back and puts the range where it was."),
    on(&[POINT], Hover, Keys::ANY, "The point's ring grows.")
        .cursor("Grab"),
    // Escape while the button is down.
    on(&[POINT], Escape, Keys::ANY, "Takes the move back: nothing is changed, there is no undo step and the press is over. Before the drag has begun it does what Escape does with no button down."),
    on(BESIDE, Escape, NOT_ALT, "Does not end a rubber band: it does what Escape does with no button down (deselects all items, or clears the range when none is selected), and the band goes on at the next move."),
    on(BESIDE, Escape, Keys::held(ALT).free(CMD | SHIFT | CTRL), "Takes the bend or the stretch drawn back, and the press is over. Before the drag has begun it does what Escape does with no button down."),
    on(&[HEAD], Escape, Keys::ANY, "Does what Escape does with no button down: deselects all, or clears the range when nothing is selected."),
];
