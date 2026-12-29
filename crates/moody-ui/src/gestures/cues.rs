//! The Headphone mixes window (`cuewindow.rs`): a column a mix, and a level of each track in
//! each. *Phones*, which opens it, is with the monitor's other buttons.

use super::Kind::{Click, Double, Drag, Escape, Hover, Right, Wheel};
use super::{ALT, CMD, CTRL, Gesture, Keys, Place, SHIFT, Zone, nothing, on};

const Z: Zone = Zone::Cues;
pub(crate) const CUE_NAME: Place = Place(Z, "Name of a mix");
pub(crate) const CUE_HEAD: Place = Place(Z, "Head of a mix elsewhere");
pub(crate) const CUE_OUTPUT: Place = Place(Z, "Outputs of a mix");
pub(crate) const CUE_GAIN: Place = Place(Z, "How loud a mix is");
pub(crate) const CUE_LISTEN: Place = Place(Z, "Listen button of a mix");
pub(crate) const CUE_MUTE: Place = Place(Z, "Mute button of a mix");
pub(crate) const CUE_DOT: Place = Place(Z, "Dot before a track's level in a mix");
pub(crate) const CUE_LEVEL: Place = Place(Z, "Level of a track in a mix");
pub(crate) const CUE_MAIN: Place = Place(Z, "Level of a track in the main mix");
pub(crate) const CUE_FOLD: Place = Place(Z, "Triangle of a folder");
pub(crate) const CUE_ADD: Place = Place(Z, "Add a mix");
pub(crate) const CUE_LIST: Place = Place(Z, "Anywhere over the mixes");
pub(crate) const CUE_REST: Place = Place(Z, "Headphone mixes elsewhere");

const LEVELS: &[Place] = &[CUE_GAIN, CUE_LEVEL, CUE_MAIN];
const BUTTONS: &[Place] = &[CUE_OUTPUT, CUE_LISTEN, CUE_MUTE, CUE_DOT, CUE_FOLD, CUE_ADD];
/// Where a press acts at once or does nothing: nothing is held that Escape could let go.
const ACTED: &[Place] = &[CUE_NAME, CUE_HEAD, CUE_OUTPUT, CUE_LISTEN, CUE_MUTE, CUE_DOT, CUE_FOLD, CUE_ADD, CUE_REST];
/// The head of a mix, whose menu a right click opens.
const HEADS: &[Place] = &[CUE_NAME, CUE_HEAD, CUE_OUTPUT, CUE_GAIN, CUE_LISTEN, CUE_MUTE];

const PLAIN: Keys = Keys::PLAIN.free(CMD | ALT | CTRL);
const FINE: Keys = Keys::held(SHIFT).free(CMD | ALT | CTRL);

pub(crate) const LINES: &[Gesture] = &[
    on(&[CUE_NAME], Double, Keys::ANY, "Types another name there, the one it has selected: Enter or a press elsewhere keeps it, Escape does not. One undo step."),
    nothing(&[CUE_NAME], Click, Keys::ANY, "the first press of two; the name is not a button"),
    on(HEADS, Right, Keys::ANY, "Opens the mix's menu: Rename, Duplicate, Every level as in the main mix, Remove."),
    on(&[CUE_OUTPUT], Click, Keys::ANY, "Opens the list of the device's pairs of outputs, each with who is on it: the main mix, or another mix. On the press.")
        .when("Red and dashed, with 'not there', while the device does not have the mix's outputs"),
    on(&[CUE_LISTEN], Click, Keys::ANY, "Plays that mix on your own monitors in the main mix's place, or the main mix again: Dim, the monitor level and the rest go on working on it, and nobody's headphones change. Not an undo step. On the press."),
    on(&[CUE_MUTE], Click, Keys::ANY, "Silences that mix, or lets it play again, as one undo step. On the press."),
    on(&[CUE_DOT], Click, Keys::ANY, "Leaves the track out of that mix, or brings it back at the level it had there; of a track in a folder it takes away what was added. One undo step, on the press.")
        .when("Not before the + of a track that has nothing of its own in the mix"),
    on(&[CUE_LEVEL], Drag, PLAIN, "Gives the track a level of its own in that mix, as one undo step, to a tenth of a dB: right is louder, measured from the press. The main mix and the other mixes stay as they are, and the main fader no longer moves it here. Of a track in a folder it adds to what the folder brings.")
        .when("Grey while it is as in the main mix, the accent once it is the mix's own")
        .cursor("ResizeHorizontal"),
    on(&[CUE_LEVEL], Double, Keys::ANY, "Puts the track back as it is in the main mix, moving with it again; what was added of a track in a folder goes. At the second press.")
        .when("Two presses within 0.5 s; one that moved more than 2 points is not the first of two"),
    on(&[CUE_MAIN], Drag, PLAIN, "Sets the volume of the track, which becomes the selection, as one undo step: the same value as the level block of its header. Every mix that is grey there moves with it.")
        .cursor("ResizeHorizontal"),
    on(&[CUE_GAIN], Drag, PLAIN, "Sets how loud the whole mix is, as one undo step, to a tenth of a dB.")
        .cursor("ResizeHorizontal"),
    on(LEVELS, Drag, FINE, "Ten times finer. ⇧ is read every frame: what was dragged before it went down or up stays."),
    on(&[CUE_MAIN, CUE_GAIN], Double, Keys::ANY, "Puts it back to 0 dB, at the second press.")
        .when("Two presses within 0.5 s; one that moved more than 2 points is not the first of two"),
    nothing(LEVELS, Click, Keys::ANY, "a press that does not move changes no level: it is the first of two, or the start of a drag"),
    on(LEVELS, Escape, Keys::ANY, "Takes the drag back: the level is what it was at the press, and no undo step is left."),
    on(LEVELS, Hover, Keys::ANY, "The groove gets an edge and the value lifts. After a rest a tooltip says where the level comes from.")
        .cursor("ResizeHorizontal"),
    on(&[CUE_FOLD], Click, Keys::ANY, "Shows the tracks inside the folder, or puts them away, in this window only. On the press.")
        .when("A folder; one that has a level of a track inside it in some mix is open from the start"),
    on(&[CUE_ADD], Click, Keys::ANY, "Adds a mix that is the main mix, on the next pair of outputs that nothing plays to, and selects its name to type over. On the press."),
    on(BUTTONS, Hover, Keys::ANY, "The button lifts. After a rest a tooltip says what it does."),
    nothing(BUTTONS, Drag, Keys::ANY, "a button acts at the press and is not dragged"),
    on(&[CUE_LIST], Wheel, Keys::ANY, "Scrolls the tracks, and sideways the mixes, no further than the last."),
    nothing(&[CUE_HEAD, CUE_REST], Click, Keys::ANY, "the tracks' names, the heads and the room around them take no press"),
    on(ACTED, Escape, Keys::ANY, "On a button held: what Escape does with no button down (deselects all, or clears the range when nothing is selected)."),
    nothing(&[CUE_DOT, CUE_LEVEL, CUE_MAIN, CUE_FOLD, CUE_ADD, CUE_REST], Right, Keys::ANY, "only a mix's head has a menu"),
];
