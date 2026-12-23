# Choose a fade's shape

The list is decided and built. *Bend it by hand*, at the end, is a proposal: not to be built before Beer agrees.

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
- `kit/menu.rs`: `curved`, a line with the picture of a curve. `timeline/fades.rs`: `draw_fade_label`.
- `gestures/overlays.rs`: `ON_FADE`; `timeline/zones.rs`: `fade_at`. A MIDI item has no fades: its corners give the
  item's menu.
- `tests/it/window/fades.rs`.

Not drawn while peeking: the Editor's Waveform view, which keeps the fade's own shape until one is chosen.

## Bend it by hand (proposed, 2026-12-23)

Beer: "would be nice to have a handle on the curve that can be used to adjust the amount of bend". Mock part
`window-layout/mock/42-fadebend.js`, demos `fadesbend`, `fadesbendx` and `fadesbendlist`; `fadeBent` in `06-lanes.js` is
`Fade::gain`.

- **The dot** lies on the curve while the pointer is over the fade: 4 points, 5 and filled when hit, reach 8 (a finger's
  18). Only where the row is 40 high or more and the fade 30 wide or more. It stands .5 of the way along, for
  Logarithmic .8 and for S-curve .7: Logarithmic hardly moves in its middle, and an S-curve's middle never does.
- **The drag** goes up and down only. The bend is solved from the gain at the pointer's height, so that the curve stays
  under it, in steps of .01. `⇧` is a fifth. The fade as it is without a bend is dotted behind it. One undo step; Escape
  takes it back; a double click sets the bend to 0. The label is the handle's, with the bend: `7.56 s · Linear +40%`.
- **The list**: the shape stays ticked, its bend at the right and its picture bent. `Straighten` stands above `Length…`
  only while there is a bend. Choosing another shape keeps the bend, as now.
- **A crossfade** has one dot where its curves meet. It bends the earlier item's fade out and the later one's fade in
  alike, in one undo step.
- **The end handle** sets only the length (an open question on the card): today a drag up or down on it bends too.

To build:

- `Fade.bend`, its file format and `Fade::gain` stay as they are, so every fade in a project sounds as it does now.
- `item.set_fade_in` and `item.set_fade_out` take `bend` already; `crossfade.rs` needs an action that sets it on both.
  A crossfade whose two bends differ (made by the end handles) keeps the difference: both move by the same amount.
- Gesture lines of their own for the dot of a fade and of a crossfade: drag, double, hover, right click, Escape.
- REAPER's shapes need a place for their dot too: where the bend moves the curve most. Its S-curves slide with a bend
  instead of growing steeper, so theirs can be the middle.
- The same dot in the Editor's Waveform view (`editor/wave_handles.rs`), and a line in `site/docs`.
- The rig: a drag puts the curve under the pointer for every shape; a double click gives 0; one undo step; no dot in a low
  row or on a short fade; a right click on it lists the shapes; a project with bends opens and renders as before.
