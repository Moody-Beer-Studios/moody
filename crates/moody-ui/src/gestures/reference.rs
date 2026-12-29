//! The Reference window (`referencewindow.rs`) and the bar over the lanes while a finished
//! recording is heard in the mix's place. *Ref*, which plays it, is with the monitor's other
//! buttons.

use super::Kind::{Click, Double, Drag, Drop, Escape, Hover, Right, Wheel};
use super::{Gesture, Keys, Place, Zone, nothing, on};

const Z: Zone = Zone::Reference;
pub(crate) const REF_WORDS: Place = Place(Z, "Mix and Reference");
pub(crate) const REF_WAVE: Place = Place(Z, "Waveform of the reference");
pub(crate) const REF_ROW: Place = Place(Z, "Recording in the list");
pub(crate) const REF_REMOVE: Place = Place(Z, "Cross of a recording");
pub(crate) const REF_ADD: Place = Place(Z, "Add a recording");
pub(crate) const REF_WINDOW: Place = Place(Z, "Anywhere over the Reference window");
pub(crate) const REF_REST: Place = Place(Z, "Reference window elsewhere");
pub(crate) const REF_NOTICE: Place = Place(Zone::Lanes, "Bar that says the reference is heard");
pub(crate) const REF_BACK: Place = Place(Zone::Lanes, "Back to the mix, in the reference's bar");

const BUTTONS: &[Place] = &[REF_WORDS, REF_ROW, REF_REMOVE, REF_ADD];
const ACTED: &[Place] = &[REF_WORDS, REF_ROW, REF_REMOVE, REF_ADD, REF_REST, REF_NOTICE, REF_BACK];

pub(crate) const LINES: &[Gesture] = &[
    on(&[REF_WORDS], Click, Keys::ANY, "Hears the mix, or the reference in its place, as ⇧B does. On the press."),
    on(&[REF_WAVE], Drag, Keys::ANY, "Chooses the passage that repeats, from the press to the pointer. While the reference is heard it begins again with the new passage once the button is let go. No undo step.")
        .when("From a second of the recording on; a recording just added has its loudest 30 seconds")
        .cursor("ResizeHorizontal"),
    nothing(&[REF_WAVE], Click, Keys::ANY, "a press that does not move leaves the passage"),
    on(&[REF_WAVE], Escape, Keys::ANY, "Takes the drag back: the passage is what it was at the press."),
    on(&[REF_WAVE], Hover, Keys::ANY, "After a rest a tooltip says what a drag does.").cursor("ResizeHorizontal"),
    nothing(&[REF_WAVE], Double, Keys::ANY, "two presses are two presses"),
    on(&[REF_ROW], Click, Keys::ANY, "Makes it the reference; while one is heard, it is heard next. On the press."),
    on(&[REF_REMOVE], Click, Keys::ANY, "Takes it off the project's list. The file stays, and there is no undo step. On the press."),
    on(&[REF_ADD], Click, Keys::ANY, "Opens the system's chooser for a recording, on a Mac; elsewhere it says to drop one. On the press."),
    on(BUTTONS, Hover, Keys::ANY, "It lifts. After a rest a tooltip says what it does, or where the recording's file is."),
    nothing(BUTTONS, Drag, Keys::ANY, "it acts at the press and is not dragged"),
    on(&[REF_WINDOW], Drop, Keys::ANY, "Puts the recordings on the project's list and chooses the first. They are not imported as tracks, nor copied into the project."),
    on(&[REF_WINDOW], Wheel, Keys::ANY, "Scrolls the list, no further than its end."),
    nothing(&[REF_REST], Click, Keys::ANY, "the room around the list takes no press"),
    nothing(&[REF_WORDS, REF_WAVE, REF_ROW, REF_REMOVE, REF_ADD, REF_REST], Right, Keys::ANY, "it has no menu"),
    on(&[REF_BACK], Click, Keys::ANY, "Hears the mix again, as ⇧B does: the song goes on from where it stood, if it played. On the press."),
    nothing(&[REF_NOTICE], Click, Keys::ANY, "it only says what is heard, and the lanes under it take no press"),
    on(ACTED, Escape, Keys::ANY, "On a button held: what Escape does with no button down (deselects all, or clears the range when nothing is selected)."),
];
