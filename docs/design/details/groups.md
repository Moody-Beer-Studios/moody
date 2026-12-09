# Folders, groups and presets

Builder details for the design page's `#groups` (A folder is a bus; a group edits as one). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

11 · Folders, groups and presets

## A folder is a bus; a group edits as one

Two ways tracks belong together, and a way to keep a track's set-up for the next project.

as built

sound

### Folders

Any track with tracks inside it is a folder, and the tracks inside play through it. There is no other kind of bus. A folder has a fader, fx and sends like any track.

editing

### Edit groups

An edit to an item on one track of a group is made to the items lined up with it on the others, or not made at all. Nothing about the sound.

set-up

### Track presets

A track's fx chain and routing under a name, to apply to a track or to add as a new one.

- **Making a folder:** drag a header onto the middle half of another. The upper and lower quarters put it before or after instead; dropped under an open folder it becomes the first inside. *Move into* and *Move out* are in the Track menu and the palette.
- **Folding:** the triangle in the header (`track.toggle_folded`, no key). What is folded belongs to the view, not the project. A folded folder's row is the overview of [Items](items.md).
- **In the mixer** a folder's strips stand together on a ground in the folder's colour (filled at 12%, outlined at 35%), a little larger for each level. Folding in the timeline does not hide them.
- **Grouping:** ⌘G on the selected tracks. None of them in a group: a new group, of two tracks or more. All in one group: they leave it. Some in a group: the rest join it. A selected folder stands for everything in it.
- **A group shows** faintly, so that it does not read as a colour bar. In a folder edited as one, the folder's own bar runs on down the edge of its tracks, at 40%, unbroken from row to row. A group made by hand is a line 3 points wide in its own colour, just right of each track's bar, as faint and as unbroken. ⇧⌘G suspends every group for a while: the marks go hollow and the status line says so.
- **Edit as one** is the button on a folder's header: the folder's tracks become a group and are armed together. It is lit in the folder's colour, the colour of the bar that runs on down its tracks. Tracks in such a folder cannot be grouped by hand as well.
- **A preset holds** the track's name and colour, input, phase and channel format, its fx with their settings and bypass, its sends (the target by name), output, MIDI in and out, drum map and device map. It does not hold the fader, the pan, mute or solo, automation or items.
- **Presets have four actions and no panel:** *Save track preset* (of the first selected track; it asks for a name, and the same name replaces), *Apply* (to the selected tracks), *Add track from preset* and *Remove*. The first two are in a header's menu; all four in the Track menu and the palette, where each preset is a line with its fx beside it.
- **A preset is a file,** `track-presets/<name>.json` beside the keymap. One dropped into the folder appears within half a second; one that cannot be read is reported in the status line.

**Not there**

- A mark for edit groups in the mixer. Groups for faders or mutes (VCAs). A preset for an fx chain alone.

**In the code**

- `crates/moody-ui/src/timeline/header.rs`: the drop zones, the fold, a group's mark (`draw_group_mark`), *edit as one* (`draw_as_one`). `timeline/overview.rs`: a folder's row. `mixer/draw.rs`, `mixer/layout.rs`: the folder's ground, `PAD` 4.
- `crates/moody-core/src/groups.rs`: what ⌘G does. `crates/moody-ui/src/presets.rs`, `moody-core/src/presets.rs`, `moody-model/src/preset.rs`: presets.
