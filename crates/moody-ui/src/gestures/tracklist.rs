//! The left zone's track list: the whole tree of tracks, hidden ones included, with an eye
//! on each row that is the hide of `⌃H`, and the visibility sets as chips at its top. Like
//! the inspector it is a zone, not a list over the window: nothing closes it but its button
//! and `⌃T`.

use super::Kind::{Click, Escape, Right, Wheel};
use super::{ALT, CMD, Gesture, Keys, Place, SHIFT, Tools, Zone, nothing, on};

const ANY: Tools = Tools::ANY;
const L: Zone = Zone::TrackList;

pub(crate) const EYE: Place = Place(L, "Eye of a track's row");
pub(crate) const ALL: Place = Place(L, "The chip All");
pub(crate) const SET: Place = Place(L, "Chip of a visibility set");
pub(crate) const SAVE: Place = Place(L, "The chip + that saves a set");
pub(crate) const REST: Place = Place(L, "Track list elsewhere");
pub(crate) const ANYWHERE: Place = Place(L, "Anywhere in the track list");

const PLACES: &[Place] = &[EYE, ALL, SET, SAVE, REST];

pub(crate) const LINES: &[Gesture] = &[
    on(
        &[EYE],
        Click,
        ANY,
        Keys::PLAIN.free(CMD | SHIFT),
        "Hides that track, or shows it when it is out of sight: a track inside a hidden folder comes back with the folder, alone in it. As ⌃H and Show a hidden track do, whatever is selected. On the press.",
    )
    .when("Open while the track is shown, struck through while it or a folder above it is hidden"),
    on(
        &[EYE],
        Click,
        ANY,
        Keys::held(ALT).free(CMD | SHIFT),
        "Shows only that track, what is in it and the folders above it, as Show only the selected tracks does. On the press.",
    ),
    on(&[ALL], Click, ANY, Keys::ANY, "Shows all tracks, as ⌃0 does. On the press.")
        .when("Lit while no set is chosen and nothing is hidden"),
    on(&[SET], Click, ANY, Keys::ANY, "Shows that set, as ⌃1…9 do. On the press.")
        .when("Lit while it is the set last shown; it says changed once a track has been hidden or shown on top of it"),
    on(&[SAVE], Click, ANY, Keys::ANY, "Saves a set of the selected tracks and shows it, as ⌥⌘V does. On the press.")
        .when("With no track selected it says so in the status line"),
    nothing(&[REST], Click, ANY, Keys::ANY, "the title, the heading and a row's colour and name only say"),
    on(&[ANYWHERE], Wheel, ANY, Keys::ANY, "Scrolls the list by points, when it is taller than the zone.")
        .when("Not while the palette, the settings window or a menu is open"),
    on(
        PLACES,
        Escape,
        ANY,
        Keys::ANY,
        "Takes nothing back, as the press has acted or does nothing: Escape goes to what is open now, or does what it does with no button down.",
    ),
    nothing(PLACES, Right, ANY, Keys::ANY, "the right button is not read there"),
];
