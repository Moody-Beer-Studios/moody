# Choose a fade's shape

Proposed on the design page, `#fades` (2026-12-23). Beer: it is not obvious how to change a fade's shape, and *Set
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
- A fade with one of REAPER's shapes lists that one too, ticked, for as long as it has it (an open question).

## In the code

- `moody-ui/src/context.rs`: `Target`, the lists `ITEM`, `TAKE_ITEM` and `CROSSFADE`; `kit/menu.rs`: a line has a tick
  and no picture yet.
- `moody-ui/src/timeline/fades.rs`: `draw_fade_curves`; `moody-model`: `FadeShape::ALL`, `Fade::gain`.
- Built (2026-12-23): `item.set_fade_in` and `item.set_fade_out` keep the length, shape or bend that is not given, so a
  line of the menu only gives `shape`; the palette starts from the length the fade has; a double click on a fade
  leaves the Editor closed.

## To build

- The kit's menu line with a picture, and a row for it on the sheet.
- A place in the table of gestures for the right click on a fade, in the lanes and in the take lanes.
- The rig should assert: a right click on the handle lists the four shapes with the fade's own ticked; resting on one
  changes no project and leaves no undo step; choosing one sets it on every selected item that has the fade, in one
  step, its length and bend kept; the item's menu has the same lines; Escape gives the drawing back.
