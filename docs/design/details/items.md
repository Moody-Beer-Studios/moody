# Items and their zones

Builder details for the design page's `#items` (One item, six places to grab it). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

8 · Items

## One item, six places to grab it

An item has no handles drawn on it. Where the pointer is decides what a drag does, and that place lights up before you press.

as built

Try *Items and their zones* above and move over the Vocal's first item. The body is the track's colour at 22% over the lane with a line of 1 inside it in the colour at 62%, corner 3; selected it is at 40%, with a one-point accent outline. A muted item, or any item on a muted track, is grey (85% of its saturation gone) and at 64% of its strength, its name too (the look of 2026-12-15: [the track header](strips.md), stage 4 of the refinement).

| Zone         | Where                                                                           | Drag                                                                                                                                                                    | Double click                                                                                                                                          | Pointer     |
|--------------|---------------------------------------------------------------------------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------------------|-------------------------------------------------------------------------------------------------------------------------------------------------------|-------------|
| Body         | Everything else                                                                 | Moves the selected items, across tracks too. ⌥ copies, ⌃ slips the contents inside the edges, ⌘ suspends snap, or snaps while the snap button is off ([Top bar](top.md)). | A MIDI item opens the Editor (an audio item too: proposed in [16a](audio.md)). ⌥-double-click plays that piece (`lanes.choose`), in a take lane or not. | `grab`      |
| Trim edges   | 6 points at each end                                                            | Trims. Snaps to the grid, to other edges and to shown transients.                                                                                                       | —                                                                                                                                                     | `ew-resize` |
| Fade corners | 14 × 12 points at the top of each end, and the dot where a fade ends            | Sets the fade's length. The dot on its curve bends it ([Fades](fades.md)).                                                                                              | Next shape: logarithmic, equal power, linear, S-curve.                                                                                                | `crosshair` |
| Gain         | The middle 40% of the top edge, 9 points high, on items wider than 60           | 0.1 dB a point, −60 to +24. The waveform follows and the value is shown beside the pointer.                                                                             | Back to 0 dB.                                                                                                                                         | `ns-resize` |
| Crossfade    | Where two items on a one-lane track overlap                                     | An edge trims one item; the middle slides both.                                                                                                                         | Linear or equal power. ⌥-double-click removes it.                                                                                                     | `ew-resize` |
| Warp marker  | The lowest 10 points of the row at a marker (its foot); ⌘⌥ anywhere on the item | Moves the marker. A ⌘⌥-click on it, let go where it was, removes it; a ⌘⌥-drag where there is none adds one and drags it.                                                | —                                                                                                                                                     | `ew-resize` |

- **The fade corners and the gain zone shrink with the row.** They scale by `clamp(height / 40, 0.6, 1)`. Trim edges stay 6 points. What a small item still has is in the table below.
- **A fade's curve shows only while the pointer is over its stretch.** The waveform already shows the fade. The lit zone is the accent at about 60% (`lit` in the theme).
- **The name** stands in a strip across the item's top in a row of 40 or more: 15 high, the track's colour at 33%, the name bold 10, cut with "…" at the item's width; the waveform, the notes and the marks are drawn under the strip. In a row over 30 and under 40 it is drawn when the item is wider than 48, on a backing so the waveform never crosses it; in a lower row not at all. After it, joined by a dot, comes what was done to the item: *offline*, *frozen*, *reversed*, *rendered*, *×1.02* or *warped*, *varispeed*, and *voice* or *chords* where it is stretched or transposed as one.
- **Marks.** An offline item is hatched in the clip colour with a border (the Vocal's second item). A frozen track's items are striped in frost (`frozen_hatch`, 2 in 6 at 135°) and refuse edits. Warp markers are accent lines with a square at the foot. Transients (⌥T) are thin lines with a notch at the top.
- **Content.** Audio is a min/max waveform, one band a channel when each gets 12 points. MIDI shows its notes as bars, brighter the harder they are played. On a track that names a drum map (a drum instrument's, or the Editor's *Drum grid*) it is a small drum grid instead: a row for each drum the item plays, in the grid's order, each hit a diamond where it starts, as in the Editor (`timeline/notes.rs`, `MIN_DRUM_ROWS` 4, a diamond 1.5 to 4.5 points either side of its middle; as built 2026-11-26). A click item is a tick a click, as the mock's click track draws it (as built 2026-12-08, `timeline/draw.rs`, `CLICK_ACCENT`, `CLICK_BEAT`): an accent 44% of the item's height at 80%, any other click 24% at 35%, less as its level falls, each 1.5 points wide and centred on the row; the region's body is only 8% of the track's colour (20% selected), enough to show where it starts and ends. A silent click is a gap.
- **A folder's row** is an overview: a block wherever a track inside has something, drawn as a band across the row's middle (from 40% to 60% of its height, the folder's colour at 47% with an end of 2 at each side); a block with what is under it selected shows whole, washed and outlined. A block can be selected and dragged, and a double click folds the folder.
- **Selecting.** A click selects, ⇧ toggles at once, ⌘ toggles on release. A drag from empty space is a rubber band; if it crosses no items it takes automation points instead. Esc first undoes a drag, then deselects, then clears the range.

### What gives way on a small item

| The item is                    | It has                                                                         |          |
|--------------------------------|--------------------------------------------------------------------------------|----------|
| 40 high and 60 wide, or more   | Every zone at full size.                                                       | as built |
| Under 40 high                  | Corners and gain shrink with the height, down to 0.6 at 24. Trim stays 6 wide. | as built |
| Under 24 high (a row under 29) | No fades. Trim and gain stay.                                                  | as built |
| Under 60 wide                  | No gain.                                                                       | as built |
| Under 48 wide                  | No fade corners: its ends trim over their whole height.                        | proposal |
| Under 24 wide                  | Body only.                                                                     | as built |

- **Where zones meet, the order is fixed** as built: a fade's dot, then a fade's corner, then trim, then gain, then the body. A dot only takes hold in the top band (12 points, scaled), within 6 points of where its fade ends.
- **So an edge is always two things:** the corner at the top sets the fade and the rest of the edge trims. On an item 24 high that is 7 points of corner over 17 of trim; on one 40 high, 12 over 28.
- **Why corners go under 48 wide** proposal: as built they stay down to 24, where the two corners are 28 points of a 24-point item. They meet in the middle, and the body cannot be taken hold of in the top band at all. From 48 up the body keeps at least 20 points between them.
- **Nothing is lost for good:** zoom in or make the row taller and the zone is back. The lit zone always says before the press which one it will be.

### What the nine tools did

as built 2026-12-04 There are no tools: [One pointer](tools.md) says where each went. On an item, ⌥-click cuts it (snapped, just before a note's attack; with the snap off exactly there), G glues the selection, ⌫ deletes it, M mutes it, ⌘⌥ stretches it by an edge and adds, drags or removes warp markers, ⇧⌥-drag draws the range. On empty lane space of a MIDI track ⌥ makes an empty item.

A right click on an item gives the app's menu, word for word; so do a take, a lane, a crossfade, the ruler, a section and an automation lane. They are in the mock.

**Decided here**

- The header is 248 points wide, in this design and in the app (as built 2026-11-27, decided over 200 so that the second line's pieces have room).
- The mock moves items in time only. Moving across tracks, slipping and copying are as built and not acted out here.

**The Listen tool** (proposed and built 2026-11-28; since 2026-12-04 an ⌥-press in the upper ruler, the whole mix, [One pointer](tools.md))

- **Press and hold plays from the pointer,** the track under it alone, until the button is let go; then the transport is where it was, stopped or playing, and the playhead has not moved. The press is on an item or empty lane space; on a take lane it plays that take. It is Logic's Solo tool, and it answers "what is this bit?" without touching the solo buttons or the playhead.
- **Dragging sideways while held** moves where it plays from: it starts again from the pointer each time the pointer has moved 4 points, snapped as the playhead is, so a drag along an item hops through it. It is not a scrub: nothing plays at the pointer's speed. ⇧ held plays the whole mix from there, not the track alone.
- **While it plays**, a line in the accent colour stands at the pointer's place and runs on as it plays, over the lanes only; the track's header is lit as a soloed one is, faintly. Nothing is an undo step.
- **Not** a scrub of the audio under the pointer (a separate gesture, if ever), and not on the ruler, where a click already places the playhead.

**Built** (`window::items::the_listen_tool_held_plays_from_the_pointer…`)

- As proposed, but for the line at the pointer: the playhead itself jumps to the press and runs, which shows the same thing. The track heard alone is soloed in what the engine is given only (`heard_alone`), so the solo buttons and the project are not touched and nothing is an undo step.
- In the code: `crates/moody-ui/src/timeline/listen.rs` (`press_listen`, `RESTART_AFTER` 4 points), the place `LISTENED` in `gestures/lanes.rs`, `TOOL_READY` in `app/mod.rs`, the solo in `App::sync`.
- The rig asserts: a press on the second track plays from under the pointer with that track alone; 30 points on, it plays from there; let go, it stops and the playhead is back; the solo buttons are as they were; with ⇧ it is the whole mix; playing, it keeps playing once let go. Not heard here: nothing plays in a test.

**In the code** (`crates/moody-ui/src/timeline/`)

- `zones.rs`: `zone_at`, `zone_with_fades` and `zone_rect` go by named sizes: `TRIM_W` 6, `CORNER_W` 14, `CORNER_H` 12, `GAIN_H` 9, `GAIN_MIN_W` 60, `ZONES_MIN_W` 24, `FADES_MIN_H` 24, `FADES_MIN_W` 48, `FULL_H` 40, `SCALE_MIN` 0.6; `HANDLE_R` 6, `CUT_R` 5.
- `items.rs`: `BEND_AFTER` 6, and the gain drag (0.1 dB a point, −60 to +24).
- `theme.rs`: `Theme::item` and the `ITEM_*` constants (the fills 0.22, 0.40 selected, the strip's 0.33, the line's 0.62, a muted item's grey and 0.64). `draw.rs`: the name's strip (`ITEM_STRIP` 15 from `ITEM_STRIP_FROM` 40; else wider than 48 in a row taller than 30), the frost stripes (`FROZEN_STRIPE`). `overview.rs`: `BAND`. `wave.rs`: `MIN_BAND_H` 12. `mod.rs`: `HEADER_W` 248. `theme.rs`: `lit`.

**Narrow items** (built)

- An item under 48 points wide has no fade corners and no fade dot: its ends trim over their whole height (`has_fades` in `zones.rs`).
- The rig holds it: on an item 40 points wide, a press 3 points in from the left edge and 3 from the top trims; on one 60 wide the same press sets the fade.

**Stretched as** (built 2026-12-22)

- The item menu's *Stretch* holds *Stretch automatically*, *as any sound*, *as a voice*, *as held chords*; the one it has is dim. A new audio item is automatic.
- After the ratio the name says "voice" or "chords", for an automatic item what was found (`App::stretched_as`, from the engine's `stretched_as`); any sound is not said. *Properties* adds "(automatic)".
- What is found: `moody-dsp/src/suits.rs`, kept per source in `GrainCache.kinds` (`moody-engine/src/warp.rs`).
