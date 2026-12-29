# Master and Monitor on one line

Builder details for the design page's `#pinned` (the pinned rows as low as they go). A proposal: nothing is built. Mock
states *One line*, *Dimmed, mono, headphones gone*, *Or two low rows* and *As it is today*
(`window-layout/mock/63-pinned.js`). What it would replace is in [strips.md](strips.md), "The master and the monitor,
pinned".

## One line (recommended)

- 24 high for both, and the line above it: 25 points instead of 97. The same whatever the tracks' height.
- **The master** in the headers' columns: name, the fx button where a track has its pan, the level block in the tracks' level column.
- **The monitor** from the lanes' left edge: 12 in, name, its level block (40 wide, as a track's; one empty rail as today),
  *M*, *Dim*, *Mono*, *Swap*, a gap of 8, *Ref* (`#reference`), *Phones* (`#cues`). It needs about 355 points. In a
  narrower lane side *Swap*, *Mono* and *Dim* go, in that order, into a *+n* that lists them; one that is on stays out.
- The words' looks are those of today: lit while on, *Ref* in the reference's colour, *Phones* red while a mix's outputs are gone.
- The heights of their own go (`App::pin_h`, `PIN_GRIP` and its gestures); a height kept in a view file is passed over.
- Each is hidden on its own as today (`track.toggle_hidden`). One hidden leaves its side as empty ground; with both hidden the line is gone.

## Two low rows (the other way)

- Two rows of 24 in the headers' width, 49 with the line. The monitor's *Ref*, *Phones*, *Dim*, *Mono* and *Swap* are icons
  of 20, which just fit a header of 248; a narrower header needs a *+n*.

## In the code

- `moody-ui/src/timeline/pinned.rs` (`PIN_H`, `PIN_LOW`, `pinned_heights`, `pinned_layout`, `pinned_place`, `draw_pinned`),
  `gestures/headers.rs` (`PIN_*`), `App::pin_h`. Tests: `moody-ui/tests/it/window/pinned.rs`.

## To build

- The line, its place in the table of gestures (`PIN_LANES` becomes the monitor's), the *+n*, and the docs' pictures.
- The rig asserts: the pinned part is 25 high at tracks of 24, 48 and 200; the monitor's words are all in `texts_in` of the
  line at 1440 wide; a click on each runs its action; hiding one leaves the other in place, hiding both gives the lanes the room.
