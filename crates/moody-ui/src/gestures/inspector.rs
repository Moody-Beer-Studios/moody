//! The left zone's inspector: the selected track's routing, chain and sends, a second way
//! to its fx and sends besides
//! the header's list and the mixer. Its lines answer as the header's list does, but the
//! inspector is a zone, not a list over the window: nothing closes it but its button and `I`.

use super::Kind::{Click, Drag, Escape, Right, Wheel};
use super::{Gesture, Keys, Place, Tools, Zone, nothing, on};

const ANY: Tools = Tools::ANY;
const I: Zone = Zone::Inspector;

pub(crate) const DOT: Place = Place(I, "Dot before the instrument or an fx");
pub(crate) const NAME: Place = Place(I, "Line of the instrument or of an fx");
pub(crate) const REMOVE: Place = Place(I, "Cross at the end of the instrument's or an fx's line");
pub(crate) const ADD: Place = Place(I, "The line Add fx");
pub(crate) const INPUT: Place = Place(I, "Routing's line In");
pub(crate) const OUTPUT: Place = Place(I, "Routing's line Out");
pub(crate) const SEND: Place = Place(I, "Line of a send");
pub(crate) const SEND_REMOVE: Place = Place(I, "Cross at the end of a send's line");
pub(crate) const ADD_SEND: Place = Place(I, "The line Add send");
pub(crate) const HEADING: Place = Place(I, "Heading of a part");
pub(crate) const REST: Place = Place(I, "Inspector elsewhere");
pub(crate) const ANYWHERE: Place = Place(I, "Anywhere in the inspector");

pub(crate) const LINES: &[Gesture] = &[
    on(&[DOT], Click, ANY, Keys::ANY, "Bypasses that fx, or has it work again, as one undo step. On the press.")
        .when("Full while the fx works, a ring while it is bypassed"),
    on(
        &[NAME],
        Click,
        ANY,
        Keys::ANY,
        "Opens that fx's window, a built-in's inside the main window and a plug-in's own editor. On release, when it was not dragged; the inspector stays as it is.",
    ),
    on(&[NAME], Drag, ANY, Keys::ANY, "Moves the fx up or down the chain to the gap it is let go in, marked by a line in the accent, as one undo step. The instrument does not move.")
        .when("Past 4 points from the press"),
    on(&[NAME], Escape, ANY, Keys::ANY, "Ends the drag of the fx that was going on, and nothing moves."),
    on(
        &[REMOVE],
        Click,
        ANY,
        Keys::ANY,
        "Removes that fx from the chain, its window and its automation with it, as one undo step. On the press.",
    )
    .when("Drawn while the pointer is on the line"),
    on(
        &[ADD],
        Click,
        ANY,
        Keys::ANY,
        "Asks for an fx in the palette, which is added at the end of the chain of the track the inspector shows. On the press.",
    ),
    on(&[INPUT], Click, ANY, Keys::ANY, "Opens the menu of the track's inputs beside the line, the one its header's input label opens. On the press.")
        .when("Not for the click track, which records nothing"),
    on(
        &[OUTPUT],
        Click,
        ANY,
        Keys::ANY,
        "Asks in the palette where the track goes, as its strip's output does: the master or outputs of its own, or for a track whose MIDI leaves for a port, that port and channel. On the press.",
    )
    .when("A track in a folder plays through it: the line names the folder, faint, and the press does nothing"),
    on(&[SEND], Click, ANY, Keys::ANY, "Asks for the send's level in the palette. On the press; the inspector stays."),
    on(&[SEND_REMOVE], Click, ANY, Keys::ANY, "Removes that send, and its automation with it, as one undo step. On the press.")
        .when("Drawn while the pointer is on the line"),
    on(
        &[ADD_SEND],
        Click,
        ANY,
        Keys::ANY,
        "Selects the track the inspector shows alone and asks in the palette where it sends to, as the strip's + does. On the press.",
    ),
    on(&[HEADING], Click, ANY, Keys::ANY, "Folds the part under its heading, or opens it again: Routing, Instrument, Fx or Sends, for every track alike. On the press."),
    nothing(
        &[REST],
        Click,
        ANY,
        Keys::ANY,
        "the track's name, the line that asks for a track and the room between the lines only say",
    ),
    on(&[ANYWHERE], Wheel, ANY, Keys::ANY, "Scrolls the inspector by points, when what it shows is taller than the zone.")
        .when("Not while the palette, the settings window or a menu is open"),
    on(
        &[DOT, REMOVE, ADD, INPUT, OUTPUT, SEND, SEND_REMOVE, ADD_SEND, HEADING, REST],
        Escape,
        ANY,
        Keys::ANY,
        "Takes nothing back, as the press has acted or does nothing: Escape goes to what is open now, or does what it does with no button down.",
    ),
    on(
        &[DOT, NAME, REMOVE],
        Right,
        ANY,
        Keys::ANY,
        "Opens the menu of that fx, as on a mixer strip: the Fx menu, or the Plug-in menu for a plug-in. The inspector stays; the track is not selected.",
    ),
    on(
        &[SEND, SEND_REMOVE],
        Right,
        ANY,
        Keys::ANY,
        "Opens the menu of that send, as on a mixer strip: before or after the fader, mute, remove. The inspector stays.",
    ),
    nothing(&[ADD, INPUT, OUTPUT, ADD_SEND, HEADING, REST], Right, ANY, Keys::ANY, "the right button is not read there"),
];
