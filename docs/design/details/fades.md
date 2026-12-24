# Choose a fade's shape

Decided on the design page, `#fades` (2026-12-23), as drawn. Beer: it is not obvious how to change a fade's shape, and *Set
fade out…* asks for it as typed text. Mock part `window-layout/mock/41-fades.js`, demos `fades`, `fadesitem`,
`fadeslabel` and `fadescross`; the shapes themselves are `FADES` in `06-lanes.js`.

## What it is

- A right click on a fade's corner or handle (the places a drag takes, `Zone::FadeIn` and `FadeOut`) opens a menu
  headed `Fade out · 0.50 s`: Logarithmic, Equal power, Linear, S-curve, each with its curve (20 × 13, falling for a
  fade out) between the tick and the name; then `Length…` with the length at the right, and `Remove fade`.
  It opens 4 points under the row, so that the item stays in sight.
- Resting on a shape draws it on the selected items, curve and waveform; nothing is set or heard until it is chosen.
  One undo step, on every selected item that has that fade. The bend stays, as with a double click.
- The item's menu and a take's: `Gain ›`, `Fade in ›` and `Fade out ›` in place of `Gain and fades ›`. The two fades
  open the same lines. The heading there is the submenu's own line.
- Where there is no fade, no shape is ticked and choosing one asks for the length, then makes the fade in that shape.
- A new fade is Linear (`FadeShape::ITEM`), a new crossfade Equal power. A fade a file has without a shape is Equal
  power still (`FadeShape::default()`), as it always sounded.
- On the handle, and while it is dragged, a label like the gain's: `0.50 s · Logarithmic`.
- A crossfade's menu starts with Equal power and Linear, in place of `Set crossfade shape…`.
- A fade with one of REAPER's shapes lists that one too, ticked, for as long as it has it.
- A length under 0.1 s is said in milliseconds. Selected fades that differ: no tick, `differs` for the length.
- Typing in the item's menu finds the lines of both submenus by the submenu's name: "fade" lists them all.
- The palette's Shape field knows the shapes by their names ("equal power") as well as by what an action calls them.

## In the code

- `moody-ui/src/fademenu.rs`: the lines (`fade_lines`, `crossfade_lines`), what each is run with (`args_of`), and
  `Peek`, the fades an open menu is about and the shape its lit line would give them. Peeking only draws:
  `fades_seen` is what the waveform (`timeline/wave.rs`), the fade curves and the crossfades are drawn with.
- `context.rs`: `Target::Fade`, the lists `ITEM`, `TAKE_ITEM` and `CROSSFADE`, and `clear`, the row a fade's menu
  stands under, or over where the window ends.
- `moody-draw/src/kit/menu.rs`: `curved` and `shape_title` (the names, which the kit's sheet shows too), a line with the picture of a curve. `timeline/fades.rs`: `draw_fade_label`.
- `gestures/overlays.rs`: `ON_FADE`; `timeline/zones.rs`: `fade_at`. A MIDI item has no fades: its corners give the
  item's menu.
- `tests/it/window/fades.rs`.

Not drawn while peeking: the Editor's Waveform view, which keeps the fade's own shape until one is chosen.

## Bend it by hand

Decided as drawn, 2026-12-23. Beer: "would be nice to have a handle on the curve that can be used to adjust the amount of
bend". Mock part `window-layout/mock/42-fadebend.js`, demos `fadesbend`, `fadesbendx` and `fadesbendlist`; `fadeBent` in
`06-lanes.js` is `Fade::gain`. As built:

- **The dot** lies on the curve while the pointer is over the fade: 4 points, 5 and filled when hit, reach 8. Only where
  the item is drawn 34 high or more (a row of 40) and the fade 30 wide or more. It stands .5 of the way along, for
  Logarithmic .8 and for S-curve .7: Logarithmic hardly moves in its middle, and an S-curve's middle never does.
  With `⌘`, `⌥` or `⌃` a press there is on the item under it.
- **The drag** goes up and down only. The bend is solved from the gain at the pointer's height, so that the curve stays
  under it, in steps of .01. `⇧` makes it ten times finer, as other values. The shape without its bend is dotted behind
  it. One undo step, on every selected item that has that fade, which take the same bend; Escape takes it back; a double
  click sets the bend to 0. The label is the handle's, with the bend: `7.56 s · Linear +40%`.
- **The list**: the shape stays ticked, its bend at the right and its picture bent. `Straighten` stands above `Length…`
  only while there is a bend. Choosing another shape keeps the bend.
- **A crossfade**, of two items or at a cut between takes, has one dot where its curves meet. It bends the earlier item's
  fade out and the later one's fade in by as much, in one undo step (`crossfade.adjust_bend`); two bends that differ keep
  their difference. Two S-curves always meet halfway up, so theirs lies on the one that rises. Straight again is
  `crossfade.set_bend`.
- **The end handle** sets only the length: a drag up or down on it no longer bends.
- **The Waveform view** has the same dot on each fade, always shown, with `Fade in · Linear +40%` beside the pointer.
- `Fade.bend`, its file format and `Fade::gain` are what they were, so every fade in a project sounds as it did.
- A take's fade in its own lane shows no curve there, so no dot: it is bent in the track's own row, or in the Editor.

In the code: `timeline/bend.rs` (the dot, the solving, the press), `fademenu.rs` (`bend`, `said`, `Straighten`),
`editor/wave_handles.rs` (`BendIn`, `BendOut`), `gestures/lanes.rs` (`FADE_BEND`, `XFADE_BEND`), `gestures/editor.rs`
(`WAVE_BEND`), `moody-core/src/crossfade.rs`. Tests: `tests/it/window/fades.rs`, `tests/it/audio_editor.rs`.
