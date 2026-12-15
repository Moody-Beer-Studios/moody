# Automation rows

Builder details for the design page's `#automation` (Rows under the track, in the track's colour). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

10 · Automation

## Rows under the track, in the track's colour

A shows and hides them all; a header's automation icon its own track's. The mode is on the track's header, not on each lane.

as built

Try *Automation* above. Automation rows sit under the take lanes, 48 points high each unless dragged. A row's head is the one of the track header's stage 3 ([strips.md](strips.md)): a dot that bypasses it, its name, W, a cross that hides it, and its value at the playhead as a bar with the value in the parameter's own units under it.

- **The curve** is 1.5 points in the track's colour: strong while the track reads, faint when automation is off. A lane with no points shows a dashed line at the control's own value. Points are small rings, accent when selected.
- **Stepped controls** (a program, a snapshot, a switch) are drawn as named blocks, not a line: Guitar Left's Helix snapshot reads *Clean*, *Crunch*, *Big Lead*.
- **Modes:** off, read, touch, latch. The header's chip says the mode and a click steps through them. Touch and latch write what a fader or pan does while playing, as a 2-point accent line, and the pass is one undo step when the transport stops. While writing, the value in the row's head is in the accent.
- **Select tool:** drag a point, with the selected points of other lanes too. ⌥ on empty space adds a point; ⌥-drag on a segment bends it and ⌥-double-click straightens it. A rubber band that crosses no items takes points across lanes.
- **Draw tool:** a click adds a point; a drag writes a stroke with a point on each grid line it passes, thinned so a straight line is two points. **Erase** deletes the point it is on. Inside a time range, a drag moves that stretch of automation.
- The value is shown in a small box beside the point while it is dragged.

### Adding and removing a row

- **One action adds a row,** `automation.add`: from the Automation menu, the palette, the menu of a track's header or of an automation row, and *+ Add automation* under a track's rows.
- **It asks what to automate** in the palette's list. With one track selected: Gain (*the fader*), Pan and Mute, less the ones that have a row; then the named MIDI controllers; a line a send (*Send → FX*); a line for every parameter of every fx (*EQ · Low cut*), a plug-in's too where it can be automated; then the bare controllers (*CC 74*). With several tracks selected: Gain, Pan and Mute only.
- **Adding one shows its track's.** A is one switch for every track; a header's icon shows and hides one track's rows, a row's cross hides that row (`automation.hide`, `automation.show`).
- **Removing and renaming** are in the row's menu and the palette (`automation.remove`, `automation.rename`).
- **The mode's chip** is on the track's header only once the track has a row. The master can hold automation but has no row to show it.

| Tool                                  | Gesture                    | Does                                                                                                                                          |
|---------------------------------------|----------------------------|-----------------------------------------------------------------------------------------------------------------------------------------------|
| Select                                | Click a point              | Selects it. ⇧ toggles at once; ⌘ adds, or takes away on release.                                                                              |
| Select                                | Drag a point               | Moves the selected points in time and value, across rows. ⇧ is finer, a tenth up and down; ⌘ suspends snap, or snaps while the button is off. |
| Select                                | Drag from empty space      | A rubber band over the points of every row it crosses. A click there clears the points and places the playhead.                               |
| Select                                | ⌥-drag a segment           | Bends it, 80 points for the whole way. A second ⌥-click within half a second straightens it. Not on stepped rows or level segments.           |
| Draw, or Select with ⌥ on empty space | Click; drag                | A point; a stroke, a point a grid line, thinned to within 1.5 points of a straight line.                                                      |
| Erase                                 | Click a point              | Deletes it. A click only: Erase does not sweep here as it does in the Editor.                                                                 |
| Range                                 | Drag inside the time range | Moves that stretch of this row (`automation.move_range`).                                                                                     |
| —                                     | ⌫; Esc                     | Deletes the selected points; takes back the drag under way.                                                                                   |

**In the code** (`crates/moody-ui/src/`)

- `timeline/auto.rs`: the curve (1.5 points), the write pass (2 points), `GRAB` 6, `STROKE_THIN` 1.5, the plot inset 5 above and 4 below. `automation.rs`: the list of targets. `timeline/header.rs`: `AUTO_W` 30, the mode's chip. `timeline/autohead.rs`: a row's header and the add row. `takes.rs`: `AUTO_H` 48, `MIN_AUTO_H` 24, `ADD_H` 24.
