# Take lanes and comps

Builder details for the design page's `#takes` (The track's row is the comp; its takes lie under it). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

9 · Takes and comps

## The track's row is the comp; its takes lie under it

Every recording over an item becomes a lane. The row on top always shows what plays.

as built

Try *Take lanes* above, on Guitar Right. A track with more than one lane gets the takes control at the end of its header's second line: a triangle and the lane count while the lanes are hidden, a triangle pointing down while they are shown. T opens or closes what is selected: the lanes of the selected items' tracks, else of the selected tracks, and a selected folder folds or unfolds with the same key; when nothing selected has lanes or is a folder, every track's lanes. ⇧T always shows or hides every track's lanes (`track.toggle_open`, `lanes.toggle_all`; as built 2026-12-05). The control's tooltip shows T, though its action (`lanes.toggle`) has no key of its own; a key given to it goes first (as built 2026-12-21).

- **Rows, top to bottom:** the track's own row, a row a lane, an empty *New take* row, then the automation rows. A lane's row is 0.6 of the track's height, never under 18 points, and its lower edge is dragged for a height of its own (kept in the view); an automation row is 48.
- **A lane's head** has its colour, its name (*Take 1* unless renamed by a second click on the name) and one button, **S**: hear this lane alone. While a lane is heard alone the row on top shows that lane and no cuts.
- **Lane colours** come from the theme's track colours, leaving out the one nearest the track's own. While the lanes are shown, each piece of the comp wears its lane's colour, so the row on top reads as a map of where it came from. While they are hidden it is all the track's colour.
- **In a lane,** a take is faint (0.10) and its waveform dim where it does not play, and lit (0.24) with a full waveform where it does. A muted piece is at half.
- **In the row on top,** slanted hatching marks every stretch where the lanes hold more than one piece: there is a choice to make there. Pieces have no name on a multi-lane track.

| Gesture                         | Tool         | Does                                                                                                                                                                                                                                                          |
|---------------------------------|--------------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Swipe along a lane              | Draw         | That lane plays over the swept stretch, wherever it has something. Previewed while dragging, snapped, one undo step (`lanes.activate`). Over a lane the Draw tool's pointer is a pointing hand.                                                               |
| Click a take                    | Draw         | It plays over its whole length (`lanes.choose`). A click beside it places the playhead.                                                                                                                                                                       |
| ⌥-double-click a take           | Select       | The same. If it already plays, it is glued to the neighbours that carry on.                                                                                                                                                                                   |
| Drag a cut                      | Select, Draw | Moves where one take hands over to the next. No audio moves (`lanes.move_cut`). The cut under the pointer is a 2-point accent line in the row on top, carried on faintly down the lanes.                                                                      |
| ⌥-drag away from a cut          | Select, Draw | A crossfade of twice the distance, up to 10 s. A double click on it switches linear and equal power; ⌥-double-click removes it.                                                                                                                               |
| Drag a take's body              | Select       | Sideways it swipes the comp (below). Up or down: to the lane level with the pointer; in time only after 8 points sideways. ⌥ copies. Onto *New take*: a lane of its own. A lane left empty goes when the drag ends.                                           |
| Click in the row on top         | Split        | Cuts every take there, not only the piece that plays, at one point: near an attack, just before the earliest of the takes' attacks, so they stay cut together. The later pieces stay selected. (Built 2026-12-03; before, only the piece that plays was cut.) |
| Rubber band over the row on top | Select       | Selects what lies under it in every take, shown or not, so that ⌫ clears that stretch of all of them. Over a lane's row it takes only that lane's items. (Built 2026-12-03.)                                                                                  |
| ⇧F                              | —            | Flatten: the comp becomes one item, rendered in the background.                                                                                                                                                                                               |

### Comping without changing tools

Swiping a comp used to need the Draw tool, and the same sideways drag in Select moved the take in time once it had gone 8 points, so a comp made in the wrong tool moved audio out of time with its other takes. The sideways drag is the comp's in both tools now.

| In a lane, with Select           | Before                                         | Now                                                                    |
|----------------------------------|------------------------------------------------|------------------------------------------------------------------------|
| Drag a take's body sideways      | Moves the take in time, after 8 points.        | Swipes the comp, as Draw does: that lane plays over the swept stretch. |
| Drag a take's body up or down    | Carries it to the lane level with the pointer. | The same. Once lifted it also moves in time after 8 points sideways.   |
| Click a take                     | Selects it.                                    | The same.                                                              |
| ⌥-drag, ⌃-drag                   | Copies; slips.                                 | The same, in any direction.                                            |
| An edge, a corner, the gain zone | Trim, fade, gain.                              | The same: the zones come before the swipe.                             |

- **The first 6 points decide:** further sideways than up or down is a swipe; otherwise the take is lifted. After that the gesture does not change its mind.
- **The pointer is a pointing hand** over a take's body in a lane, with Select as with Draw. It says *this will choose*, where the open hand says *this will move*.
- **To move a take in time and nothing else,** lift it and bring it back to its lane, or nudge it with the keys. That is rare on purpose: a take moved in time no longer lines up with the others.
- **Draw keeps what it does,** and its click still plays a take over its whole length. In Select that stays ⌥-double-click.
- **A slip now costs nothing:** a wrong swipe is a comp choice, one undo step, and no audio has moved.

&nbsp;

- Takes are items: trim, fades, gain, Split, Glue, Erase, Mute and Stretch work on them as anywhere.
- Recording with the loop on makes a take a pass, and the last whole pass plays. Record in the mock (R) and stop: the armed tracks each get a take and their lanes open.

**Decided here**

- The takes control keeps its place at the right end of the second line and is lit while the lanes are shown, like every other toggle in the header.
- A lane's head shows a swatch of its colour before the name (built 2026-12-15, with the track header's stage 3).

**In the code** (`crates/moody-ui/src/`)

- `takes.rs`: `sub_of` (`TAKE_PART` 0.6 of the height, at least `MIN_TAKE_H` 18), `take_header`, `TakeRowLayout`, the fills (0.10, 0.24, half when muted), and `FREE` 8, the points sideways before a lifted take moves in time. `timeline/zones.rs`: `CUT_R` 5. `moody-core/src/takes.rs`: `MAX_FADE` 10 s.
- Actions: `lanes.activate`, `lanes.choose`, `lanes.move_cut`.

**Comping with Select** (built)

- `takes.rs`, `drag_takes`: a body drag waits 6 points (`DECIDE`), then becomes the swipe that Draw starts (`lanes.activate`) or the drag between lanes. A swipe puts the selection back as it was before the press. ⌘ only takes the snap away, in either.
- The rig holds it: with Select, a drag sideways over a take changes the comp and leaves every item's start where it was; a drag down moves the take one lane and leaves the comp; one undo takes each back.
- In the mock: *Take lanes*, then drag along a lane with the Select tool.
