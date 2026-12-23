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
