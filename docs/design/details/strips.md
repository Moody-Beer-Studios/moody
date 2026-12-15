# The track header (Track Headers Compared, `#try`)

Builder details for the design page's `#strips`. The design is no longer the Moody Track Strips page: it is the
header of [**Track Headers Compared**](https://claude.ai/artifact/Squy5BtkA9NgVvpzYeZAjn), section `#try`, as
settled on 2026-12-14 (copy in `docs/design/track-headers/index.html`; its mock is the reference, and where its
text and its mock differ the mock is right). This file says what is built of it, with its sizes, its gestures and
its code, and what the later stages still have to build. The wide option of the mock (`up`, line two on line one
from 430 points) is left out.

## Built: stage 1 (2026-12-15)

All sizes are whole points. `W` is the headers' width, `h` a row's height, `x` and `y` are from the header's
left and the row's top.

### The kit

- **Icons** (`kit/icon.rs`, `HeadIcon`): the mock's twelve drawings on a 16-point grid, stroke 1.3 with round
  ends: fx rack, path (io), automation, lanes, monitor, input, freeze, instrument, mono, stereo, pin, group.
  `fx_rack(lit)` lights a bar for each of the first three fx that are not bypassed; `io(input, output)` draws its
  two arrows in a colour each.
- **Header buttons** (`kit/button.rs`): `head_icon` 22 × 20 (`HEAD_W`, `HEAD_H`), 3 apart (`HEAD_GAP`),
  corner 4; `head_input` (the input's drawing and its name in the armed colour on a tint of it, as wide as the
  name: `head_input_width`); `head_word` (the automation's mode after its icon, struck through while off);
  `head_more` (*+n*). `Theme::head_button(state, on, row_lit)` gives their look: faint at rest, dim on a row that
  is pointed at or selected, a ground only when lifted or on.
- **The level block** (`kit/level.rs`): the meter and the volume in one. A block 16 high, 64 or 40 wide
  (`WIDE`, `MID`), or upright 10 wide (`THIN`, drawn upright under 20) and as high as the row. Its law (`LAW`,
  `pos`, `db_at`) is the mock's: −60 dB at 0.04, −24 at 0.34, −12 at 0.54, 0 at 0.78, +6 at 0.9, +12 at 1. It
  draws the level filled in the meter's colours, the peak hold as a line, the clip mark (the last 4 points, or the
  top 3 of the thin one), and the volume as two triangles meeting across the block (4 points; 3 on the thin one,
  from the sides). `value` writes the volume under it (*−4.0 dB*, monospace 10, right-aligned). `dragged` is the
  drag: along the law over the block's width, never less than 60 points (30 up the thin meter), to 0.1 dB.
- **The pan knob** (`kit/knob.rs`, `Knob::Header`): the ring alone in a box of 18, radius 6, no position text.
- Each has its row on the kit's sheet (`kit/sheet.rs`): `icon::HeadIcon, fx_rack, io`, `button::head_icon,
  _input, _word, _more`, the header knob, `level::draw, value`.

### The layout (`timeline/header.rs`, `header_layout`, `HeaderLayout`)

- **Line 1**, 16 high at `y` 4 (`LINE_1`; a row lower than 24 has it in its middle). From the right: the level
  ends at `W − 5` (`AFTER_LEVEL`); 6 before it (`BEFORE_LEVEL`) the pan, 18 wide; then R, S, M, each 19 × 16
  (`LETTER`), 3 apart, R ending 5 before the pan. From the left: the colour bar, a folder's triangle 16 × 16 at
  `8 + 10 × depth` (`indent`, `INDENT`), the name (from the triangle's right + 5 in a folder, else from
  `indent + 4`) to 3 before M, with the comment pins at the end of its room.
- **R is absent**, its gap kept, on a click track and on a frozen track.
- **Width trades** (`fit`): the pan from 232 (`PAN_FROM`); the level 64 wide from 300 (`LEVEL_WIDE_FROM`), 40
  from 236 (`LEVEL_MID_FROM`), below that the thin meter from `y` 4 to `h − 4`.
- **The lines of buttons** begin at `y` 24 (`LINE_2`) and every 21 after (`LINE_STEP`): a second line shows from
  `h` 46 (`TWO_LINES`), a third from 68 (`THREE_LINES`), a further one every 21 (the mock never shows a fourth).
  They begin under the name (`indent + 4`; under the triangle in a folder) and end where line 1's controls begin
  (the pan, or the level). The order: fx, path (io), input (only while armed), instrument, the automation's icon
  with its mode word (the word only on a track with automation lanes; the two wrap as one), lanes (a track with
  takes), edit as one (a folder), freeze (absent while armed, unless the track is frozen), format. A click track
  has no fx and no path.
- **They wrap** (`flow`): a button that does not fit begins the next line. A row too low for all of them ends
  its last shown line in ***+n***, the count of what gave way for it; a click on it makes the row as high as all
  the lines need (`full_h`: 46 for one line, 68 for two, 89 for three).
- **The value's place** (`value`): under the level at `y` 28, in a row of two lines and a level of 40 or more.
  The volume shows there while the level is pointed at or held, and the pan's position (*L30*) while the pan is.

### The width and the heights

- **The width** is the app's (`App::header_w`, `HEADER_W` 248, `MIN_HEADER_W` 196, `MAX_HEADER_W` 520), kept
  with the view's sizes (`viewfile.rs`, `header_w` in `.moody/view.json`). The last 4 points of the headers
  (`EDGE`) are its grip: a drag sets it, Escape puts it back, a double click gives 248; the pointer is the
  column one and the edge is lit in the accent. Take rows, automation rows, the global lanes' labels, the foot
  and the input menu follow it.
- **Heights**: a dragged lower edge lands on 24, 48 and 68 when within 6 points (`SNAPS`, `SNAP`), after the
  tracks' common height within 2 as before.
- **Take rows and automation rows** only follow the width and line up: a take's S under the track's S, its name
  a level further in than the track's (`takes.rs`, `take_header`); an automation row's name likewise and its
  value at the right (`timeline/auto.rs`, `row_layout`). Their redesign is a later stage.

### What the buttons do

- **fx** opens the chain's list under the header, as the chip did; its tooltip counts the chain.
- **The path (io)** is a stopgap: it shows the track's path in the mixer (`view.show_path`), as the Mix
  header's sends chip did. It is green while the track gets from another (a folder, a send's target), else red
  while armed, and its lower arrow is in the accent while it sends.
- **The input** opens the menu of inputs. **The instrument** opens its window. **The automation's icon** shows
  or hides the automation rows (`automation.toggle`, which is every track's: the icon is lit on a track that has
  lanes while they show) and **its word** steps the mode. **Lanes** shows or hides the takes. **Edit as one**,
  **freeze** (its progress fills it, frozen it is in the frozen colour) and **the format** as before.
- **The level**: a drag sets the volume (sideways; up and down on the thin meter), ⇧ ten times finer, a double
  click 0 dB, Escape puts it back; one undo step, or written to automation, as the strip's fader. A click on the
  clip mark clears it: the header's mark stays lit until then (`App::clipped`), where a strip's goes out by
  itself. The peak hold is the meter's (1.5 s; the mock holds 2 s).
- **The three sets** (Record, Mix, Compact) keep their setting, palette command, menu line and place in a
  layout, and show the same header: whether they stay is asked.

### Gestures

Every line is in `gestures/headers.rs`: the places `FX`, `IO`, `LEVEL`, `CLIP`, `AUTO_ROWS`, `AUTO_MODE`,
`MORE` and `EDGE` are new, `VOLUME`, `SENDS` and `OUTPUT` are gone. A single click on the level does nothing.

## In the code

- `crates/moody-ui/src/kit/icon.rs` (`HeadIcon`, `HEAD_STROKE`, `fx_rack`, `io`), `kit/level.rs`,
  `kit/button.rs` (`head_*`), `kit/knob.rs` (`Knob::Header`), `kit/state.rs` (`Theme::head_button`),
  `kit/sheet.rs`.
- `crates/moody-ui/src/timeline/header.rs`: the constants named above, `fit`, `columns`, `indent`, `lines_in`,
  `height_for`, `flow`, `Facts`, `header_layout`, `HeaderLayout`, `press_track_header`, `press_header_edge`,
  `drag_header_edge`, `drag_grip`, `press_pan`, `drag_pan`, `LevelDrag`, `draw_header`, `draw_level`,
  `draw_pan`, `header_tips`.
- `crates/moody-ui/src/timeline/input.rs` (`PRESS_ORDER`: the edge before the grips; the pointer's shapes),
  `app/keys.rs` (Escape), `viewfile.rs` and `app/project.rs` (the width kept), `freeze.rs`
  (`draw_freeze_button`), `takes.rs` (`take_header`), `timeline/auto.rs` (`row_layout`).
- Tests: `tests/it/window/headers.rs` (wrap and *+n* at 48 and 68, the width trades at 196, 232, 236 and 300,
  the edge and its limits, the heights' snaps, the level's drag, double click and Escape, the thin meter, the
  frozen track without R, the armed track without freeze, the path's stopgap, the clip mark),
  `window/tracks.rs`, `window/layouts.rs`, `window/fxlist.rs`; the rig's `headers_edge`, `widen_headers`,
  `set_height` and `tip_at`.

## Where the app differs from the mock

- The comment pin stands at the end of the name's room, not right after the name's text.
- The pan's position is written where the level's value is; the mock writes it beside the knob and moves M, S
  and R while it does.
- The value has a true minus and a plus (*−4.0 dB*, *+10.8 dB*); the mock writes *-4.0 dB*.
- The pan is dragged up or sideways over 52 points, as on a strip; the mock's only up and down.
- The widths of the input's name and the mode word are reckoned from their letters, not measured.
- The format's sign is no brighter for mono.
- A fourth line and further show in a row high enough; the mock stops at three.
- No dot beside the fx rack, no monitor button: stages to come.

## To build

- **The chain's bypass dot** beside the fx rack (the mock's green dot): a click bypasses the whole chain, grey
  while bypassed. Needs an action that bypasses a chain; the rig asserts the dot's place after the rack, the
  chain bypassed in one undo step, and the rack's bars unlit. Mock: any track with fx.
- **The path's list**: the io button opens a list under the header (where it gets from, its input, its output,
  its sends with their levels), in place of the stopgap. The rig asserts the list's lines for a track with a
  send and for a folder, and that a line's click does what the mixer's does. Mock: the `io` button's popover.
- **The monitor button** (the headphones, `HeadIcon::Mon`, drawn in the kit): on an armed track after its input.
  It waits for monitoring per track in the model and the engine. The rig asserts it only on an armed track, and
  what `monitors()` then says. Mock: the armed Vocal row.
- **The automation and take rows, redesigned** as the mock has them (their own buttons and columns): now they
  only follow the width.
- **Freeze on folders**: the button on a folder freezes what plays through it. The rig asserts one file for the
  folder and its tracks' plug-ins gone.
- **The automation's icon for one track**: `automation.toggle` shows every track's rows; the mock's shows that
  track's.
- **The three sets**: go, or get a meaning again, once decided.
