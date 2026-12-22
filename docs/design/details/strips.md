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

### Colours

- **A track's colour** is its own (`props.colour`, set in the colour picker), else its folder's, and so on
  outwards; a track at the top with none takes the palette's by its place among the tracks at the top
  (`Theme::track_colour`; decided 2026-12-15). Every place that shows a track's colour asks that one
  function. A new track (recorded onto, or made from a dropped file) is given no colour of its own.
- **A selected header** leans 7% to the accent over the panel (`SELECTED_TINT`), as the mock, not the grey
  `selected` of a list's line.
- **M S R at rest** are `dim` on the button's ground (`Theme::letter_button`): `faint` read as disabled.
- **The line under a row**, header and lane, is the theme's `line`.

### The width and the heights

- **The width** is the app's (`App::header_w`, `HEADER_W` 248, `MIN_HEADER_W` 196, `MAX_HEADER_W` 520), kept
  with the view's sizes (`viewfile.rs`, `header_w` in `.moody/view.json`). The last 4 points of the headers
  (`EDGE`) are its grip: a drag sets it, Escape puts it back, a double click gives 248; the pointer is the
  column one and the edge is lit in the accent. Since 2026-12-16 the grip is as high as the timeline: beside
  the ruler and the global lanes' labels, the tracks, the empty space under the last of them and the foot, and
  it is lit over that whole height; it is first in `PRESS_ORDER`, so within its 4 points it wins over the foot,
  the lanes' labels and the Tempo lane's lower edge. Take rows, automation rows, the global lanes' labels, the foot
  and the input menu follow it. A dragged width is taken at the start of the next frame (`header_w_dragged`):
  the frame's rects are made before the pointer is read, and a width changed in between drew the headers a
  step against the drag.
- **Heights**: a dragged lower edge lands on 24, 48 and 68 when within 6 points (`SNAPS`, `SNAP`), after the
  tracks' common height within 2 as before.
- **Take rows and automation rows** only follow the width and line up: a take's S under the track's S, its name
  a level further in than the track's (`takes.rs`, `take_header`); an automation row's name likewise and its
  value at the right (`timeline/auto.rs`, `row_layout`). Their redesign is a later stage.

### What the buttons do

- **fx** opens the chain's list under the header, as the chip did; its tooltip counts the chain.
- **The io button** opens the io list (stage 2, below). It is green while the track gets from another (a
  folder, a send's target), else red while armed, and its lower arrow is in the accent while it sends.
- **The input** opens the menu of inputs. **The instrument** opens its window. **The automation's icon** shows
  or hides the automation rows (`automation.toggle`, which is every track's: the icon is lit on a track that has
  lanes while they show) and **its word** steps the mode. **Lanes** shows or hides the takes. **Edit as one**,
  **freeze** (its progress fills it, frozen it is in the frozen colour) and **the format** as before.
- **The level**: a drag sets the volume (sideways; up and down on the thin meter), ⇧ ten times finer, a double
  click 0 dB, Escape puts it back; one undo step, or written to automation, as the strip's fader. A click on the
  clip mark clears it: the header's mark stays lit until then (`App::clipped`), where a strip's goes out by
  itself. The peak hold is the meter's (1.5 s; the mock holds 2 s).
- **The three sets** (Record, Mix, Compact) are gone since 2026-12-15: one header for every track
  ([Layouts](model.md) says what went and how old files load).

### Gestures

Every line is in `gestures/headers.rs`: the places `FX`, `IO`, `LEVEL`, `CLIP`, `AUTO_ROWS`, `AUTO_MODE`,
`MORE` and `EDGE` are new, `VOLUME`, `SENDS` and `OUTPUT` are gone. A single click on the level does nothing.

## Built: stage 2 (2026-12-15)

### The chain's dot (`.tpow`)

- Beside the fx button of a track whose chain is not empty: 12 wide (`button::CHAIN_W`), 1 after the rack
  (`CHAIN_GAP`); the two wrap as one (`Slot::Fx`). A dot of 6 in the meter's colour at 0.7 while the chain runs;
  a ring in the accent while it is bypassed, the rack dim and its bars unlit; grey on a frozen track.
- A click runs `fx.toggle_chain_bypass` for its own track (`HeaderLayout::fx_dot`, place `FX_DOT`): one undo
  step, each fx keeps its own switch. On a frozen track the press only selects, and the tooltip says why.
- The fx list has the same switch at the end of its heading (`button::chain_switch`: *chain on*, *all
  bypassed*; `FxListLayout::chain`, place `FXLIST_CHAIN`). Its lines are at half strength while the chain is
  off or the track frozen; a frozen track's list says so in two lines at its top (`FxListLayout::frozen`) and
  has no *Add fx*. Its heading is *name · fx*. An fx and a send stand on a ground of their own (`menu::rest`).

### The monitor button

- The headphones (`HeadIcon::Mon`) after the input of an armed track that records audio (`Slot::Monitor`,
  `HeaderLayout::monitor`, place `MONITOR`): not on a track that takes MIDI, nor on a click track. It wraps
  as any button. On: the accent on a tint of it (`Theme::head_lit`).
- A press runs `track.set_monitor` for its own track, to the opposite of what it shows, whatever is held, and leaves the selection as it is,
  as R does. Disarming by hand switches the monitor off (the action's doing).

### Freeze and arming

- The freeze button is gone only on a track armed by its R (or an action). One armed because it is selected
  (`App::armed_by_selection`) keeps it, beside its input: freezing disarms it.
- Frozen, the button is in the frozen colour on a tint of it, as the mock's `.tq.frz.on`. A frozen track whose
  freeze is thawed (it plays live: `FreezeState::Thawed`) has a red edge instead, which the mock has no state
  for.
- The tooltip says what a press does, in the mock's words: *Freeze: render the chain to audio to save CPU*,
  *Freeze the folder: render its tracks and their fx, with its own, to audio*, *Frozen: the chain is rendered
  to audio and its fx are off. Click to unfreeze*, *Frozen: the folder's whole sub-mix plays as rendered audio.
  Click to unfreeze*, with the key of `track.toggle_freeze`.

### Freeze on folders (decided 2026-12-15, built as stage 4)

A folder is a track that sums the tracks inside it. Freezing it leaves the mix as it was.

- **What is rendered**, in one pass of the offline render: the folder's **own file**, the sum of everything
  inside it through the folder's polarity and fx, taken where a track's is (before the folder's fader, pan and
  sends); and a **tap** for every track inside, at any depth, that has a send to a track outside the folder: that
  track's output before its fader (`Freeze::taps`, a file a track, however many sends it has).
- **While it is frozen** nothing inside is computed: no items, no fx, no instruments, no input. The folder plays
  its file through its fader, pan and sends, as a frozen track. A tapped track plays its file through its own
  fader, pan and mute into the sends that leave the folder, and nowhere else: so a send before the fader and one
  after it each take their signal where they did, and the send's level, its mute, its lane and all it feeds stay
  live. Sends between tracks inside are in the folder's file. Its plug-ins go, as a frozen track's.
- **What is locked**: everything inside. An edit of an item, a lane, an fx, the polarity, the format, the fader,
  the pan, the mute, the solo, the arming or a send of a track inside is refused as a whole: *“Kick” is frozen
  with “Drums”: unfreeze it there*. So are a track moved into the folder, out of it or deleted from it, any
  automation of a track inside, and a send from anywhere turned to a track inside. A solo inside cannot be
  honoured (the tracks beside it are in the same file), so it is refused as the rest. Free: the folder's own
  fader, pan, mute, solo, sends, name and colour; of a send that leaves the folder its level, its mute and its
  automation lane; names and colours inside; removing the folder.
- **The key** covers every track inside: what a track's key covers, and its place in the tree, format, fader,
  pan, mute, solo, a freeze of its own, its automation and its sends (of a send that leaves only where it is
  taken and where it goes). A stale folder, or one with any of its files lost, plays live whole until it is
  frozen again.
- **A track inside that is frozen on its own** plays its file in the folder's render, and keeps its freeze: it
  is not unfrozen while the folder is, and is as it was when the folder is unfrozen.
- **A send into the folder from outside** (to the folder or to a track inside it) refuses the freeze: *“Drums”
  has a track fed from outside it (“Bass” sends to “Snare”): it cannot be frozen*. The decision was to bake
  what came in into the folder's file; that is not built, because the file would then depend on tracks outside
  the folder (their items, fx, fader, mute, solo and all that feeds them), which the key does not cover and the
  folder cannot keep still. See "To build".
- **Not frozen either**: a folder with an armed track inside (*“Kick” is armed: disarm it to freeze “Drums”*; one
  armed only by being selected is disarmed), with a track that plays to a MIDI port, or with no item in it.
- **Latency and tails** are a track's: the render drops the latency of every file's way out, so each file lies
  on the timeline, and a tapped track's send is delayed as a send from a track without latency is. Each file
  runs ten seconds past the last item and is cut back to where it falls silent.
- **Progress and cancel** are a track's: the folder's button fills, a press on it cancels, and the folder is
  frozen as one undo step (*Freeze “Drums”*) when the last of its files is read.

In the header:

- **The folder**: its snowflake lit, its rack dim and its chain's dot grey, R gone with its gap kept.
- **A track inside**: a pale snowflake (`FreezeState::With`, 0.6 of the lit one, the mock's `.tq.frz.on.up`)
  whose press only selects and whose tooltip says *Frozen with Drums: unfreeze it there*; R gone, its gap kept;
  the rack dim and the dot grey (*Frozen with Drums: the chain plays as rendered audio. Unfreeze it there*);
  the level block and the pan do not answer a press, and say the same in their tooltip and the status line. M
  and S are drawn as ever and refused in words.
- **Its fx list**: *Frozen with Drums: the chain plays as rendered audio. Unfreeze it there.* at its top, the
  lines dim, no *Add fx*.
- **Its io list**: the dot and the level block of a send that leaves the folder act as ever; every other press
  in the list does nothing and the status line says where to unfreeze (`IOLIST_FROZEN`); no cross on its sends.
- **Automation rows**: every row of a track inside is frozen, Volume and Pan too, but the level of a send that
  leaves the folder; the tooltip is *Frozen with Drums: this row is baked into the render. Unfreeze it there*.
  Of the folder itself the chain's rows are frozen and Volume, Pan, Mute and its sends stay live.
- **Items** of the tracks inside are striped in frost and named *· frozen*, as a frozen track's.

### The io list (`iolist.rs`)

- Hangs under the io button, 280 wide, as the fx list does (`fxlist::Hung`, shared): the button again, Escape
  or a press beside it closes it, and only one of the two lists is open. Lines of 24; a column of 44 for the
  words *In*, *Gets*, *Sends*, *Out*; heading *name · io*.
- **In**: the input, red and marked *· armed* while armed. A click opens the choice under it, in the list
  (lines of 20, the input it has in the accent and ticked; `App::io_inputs`, the header menu's audio inputs or
  a MIDI track's ports); a line gives that input (`App::give_input`), selects the track and closes the list.
  Not on a click track.
- **Gets**: the tracks that send to it by sends that are on, in green; only while there are any.
- **Sends**, a line each: a dot (`send.toggle_mute`; off, the name is struck through and the level dim), *→
  name*, a quiet *pre* on one taken before the fader, a level block of 96 (`level::draw` with `value_in`: the
  value in the block while it is pointed at or held; a drag `send.set_level` as one undo step or written to
  its lane, ⇧ ten times finer, a double click 0 dB, Escape back), and a cross on the line under the pointer
  (`send.remove`). *Add a send* lists in its place what the track can reach (`App::send_targets`).
- **Out**: Ø (`button::phase`, `track.toggle_phase`), *→ folder* or *→ Master* (on a top-level track a click
  closes the list and asks `track.set_output` in the palette), and the track's own level block, as the
  header's.
- **Routes** (`App::routing`, `Layout::routed`): the io button under the pointer outlines, 2 points inside,
  the headers of the tracks it sends to in the accent and of those that send to it in the meter's green, by
  sends that are on; in the list a send's name and a folder's outline that header in the accent.
- Gestures: `gestures/iolist.rs` (zone *Header's io list*), `FX_DOT`, `MONITOR` and `IO` in
  `gestures/headers.rs`, `FXLIST_CHAIN` in `gestures/overlays.rs`.

## Built: stage 3 (2026-12-15)

The rows under a track, as the mock's `autoRows` and `takeRows`. Every one stands a level in from its track
(`indent(depth + 1)`), on a ground between the panel's and the lanes', with its track's bar at the left at 45 %.

### The automation's icon

It is its own track's: a click shows or hides that track's rows (`automation.toggle {track}`), lit while they
show; showing brings back the rows hidden there. On a track with no lane it shows the row where one is added. A
(`automation.toggle` with no track, the palette's line too) hides every track's rows while any shows, else shows
those of every track that has lanes. Which tracks show them is the view's (`View.auto_shown`, `auto_hidden`), not
undoable and not kept with the project. The mode's word stays on tracks with lanes only.

### An automation row (`timeline/autohead.rs`, `head_parts`, `AutoRowLayout`)

- **Height** 48 (`AUTO_H`), dragged at its lower edge (4 points, across its header) from 24 (`MIN_AUTO_H`) to
  120, landing on 24, 48 and 68 within 6; a double click gives 48 back, Escape what the drag began with. A row's
  height is the view's (`auto_heights` in the view's file, by the lane's id), as a track's.
- **The dot** (8 across, centre 12 down, at `indent(depth + 1) + 4`): green when on, a ring when bypassed
  (`automation.toggle_bypass`, an undo step), grey on a frozen row.
- **The name**, 12 points, lines 19 apart, on `max(1, (h − 2) / 20)` lines, broken at the character
  (`value::wrapped`), the last ending in *…*; after its first line the triangle. A click on either opens the
  list of what the row can move instead, with *Delete this row and its points* (`automation.remove`).
  `automation.set_target` moves only a row without points (same id, same place, its bypass kept): one with
  points says so in the list and is offered its deletion alone.
- **W** (19 × 16, 4 down): in R's column while the pan shows, else left of the cross's room. Arming to write is
  the track's (its mode), so W is lit while the track's mode writes (touch, latch) and the row is not bypassed,
  and a click switches the track between read and touch: every W of the track goes with it.
- **The cross** (17 × 18, ending at the columns' end, drawn while the pointer is on the row) hides the row
  (`automation.hide`); it still plays. Hiding the last one hides the track's rows and none stays hidden.
- **The bar** in the level's column (6 high, 9 down): the value at the playhead; a drag sets the parameter as
  its own control does (written in a pass, else the control is set; ⇧ finer; over the bar's width, never less
  than 40 points). Under it, from 40 points of height, the value in the parameter's units (mono 10).
- **Bypassed, or the track's mode off:** the bar's fill at 30 %, the text at 45 %, the curve at 35 % and dashed.
- **Frozen** (a row of the chain's parameters on a frozen track): grey dot and bar, a snowflake in W's place,
  a hatch over the lane; dot, name and W do nothing and the tooltip says *Frozen: this row is baked into the
  render. Unfreeze to change it*. The rows of Volume, Pan, Mute and the sends stay live.

### The add row (`AutoAddLayout`)

Under a track's rows, 24 high (`ADD_H`): *+ Add automation* opens a list: the track's hidden rows (those with
points first; a click shows one), *Show all*, then everything that has no row yet (`automation.add`). Past 24
lines the fx' parameters and the bare controllers fold into *Other parameters…*, which asks in the palette.
At the right *Show all*, or *Show all · n hidden* while n rows with points are hidden (`automation.show
{track}`); faint while nothing is hidden.

### A take row (`takes.rs`, `take_header`, `TakeRowLayout`)

0.6 of its track's height (`TAKE_PART`), never under 18 (`MIN_TAKE_H`), each dragged at its lower edge as an
automation row is (18 to 120; `take_heights` in the view's file, by the lane's id). Its head: a swatch of the
lane's colour, the name (12 points, *Take n* unless renamed), S in the tracks' S column. All it did, it does.

### Gestures

`gestures/automation.rs` (`DOT`, `NAME`, `WRITE`, `HIDE`, `VALUE`, `ROW_EDGE`, `ADD`, `SHOW_ALL`, `ADD_ROW`,
`HEAD` for the rest of the header), `gestures/takes.rs` (`LANE_EDGE`), `AUTO_ROWS` in `gestures/headers.rs`.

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
- The refinement's stage 1: `themes/dark.toml`, `light.toml`, `theme.rs` (the new tokens); `kit/state.rs`
  (`Look::edge`, `Look::new`, `letter_button`, `head_button`, `head_group`), `kit/button.rs` (`LETTER_R`,
  `HEAD_R`, `letter`, `head_ground`, `chain_dot`), `kit/icon.rs` (`HEAD_STROKE`), `kit/knob.rs`
  (`HEADER_POINTER`), `kit/level.rs` (the ground and its line), `kit/sheet.rs` (the rows `button::letter` and
  `button::head_ground (a group)`); `timeline/header.rs` (`LINE_1`, `LETTER`, `LINE_BOX`, `line_1`,
  `header_layout`, `draw_header`), `timeline/draw.rs` (`draw_row_backs`), `takes.rs` and
  `timeline/autohead.rs` (`LETTER`). Tests: `theme.rs`, `kit/state.rs`, `tests/it/window/headers.rs`
  (line 1's place at 24, 34, 48 and 68), `tests/it/kit.rs`.
- The refinement's stage 2: `kit/level.rs` (`Rails`, `Level`, `rails`, `bar`, `RAIL*`, `BAR*`, `fill`),
  `kit/sheet.rs` (the rows `level::draw, value` and `level::value_in`), `theme.rs` and the two themes
  (`level_peak`, `level_handle`, `level_handle_lit`, `level_halo`), `timeline/header.rs` (`Facts::stereo`,
  `HeaderLayout::rails`, `draw_level`), `iolist.rs` (`Rails::Band`). Tests: `kit/level.rs`,
  `tests/it/window/headers.rs` (a rail a channel, each its own side, the thin meter's).
- The refinement's stage 3: `gestures/headers.rs` (`FREEZE` on line 1, `FORMAT` gone), `gestures/iolist.rs`
  (`IOLIST_FORMAT`, `IOLIST_PHASE`, `IOLIST_FROZEN`); `timeline/header.rs` (`Slot`, `Facts::snow`,
  `header_layout`, `press_track_header`, `draw_header`, `header_tips`); `freeze.rs` (`snowflake_of`,
  `freeze_line`, `draw_freeze_button`); `context.rs` (`context_lines`); `iolist.rs` (`TITLE_GAP`, `TITLE_OFF`,
  `io_list_layout`, `io_list_pointer`, `io_list_ui`, `io_list_tips`); `kit/button.rs` (`SNOW`, `snowflake`,
  `TITLE`, `phase`), `kit/sheet.rs` (the row `button::chain_dot, chain_switch, phase, snowflake`). Tests:
  `tests/it/window/headers.rs` (the flow with two buttons fewer, the snowflake's place on a track and a folder,
  the menu's line), `window/iolist.rs` (the heading's buttons, frozen), `formats.rs`, `freeze.rs` (freezing
  from the menu, unfreezing and stopping from the snowflake, a track inside), `inplace.rs`.
- The refinement's stage 4: `theme.rs` (`Theme::item`, `ItemLook`, `ITEM_*`, `grey`, `frozen_hatch`) and the
  two themes (`bar_line`, `beat_line`, `wave_ink`, `frozen_hatch`); `timeline/draw.rs` (`draw_item`,
  `FROZEN_STRIPE`, `STRIP_PAD`, `draw_names`), `timeline/overview.rs` (`BAND*`, `LIT`, `HALF_LIT`,
  `draw_overview`), `mediapanel.rs` (`stripes`), `timeline/header.rs` (`draw_header_name`). Tests: `theme.rs`,
  `tests/it/look.rs` (the name in its strip over the waveform, none in a low row), `window/tracks.rs` (the
  blocks' gestures, as they were).
- Stage 4, freeze on folders: `moody-model/src/project.rs` (`Freeze::taps`, `FreezeTap`, `Freeze::files`,
  `Project::frozen_above`); `moody-engine/src/freeze.rs` (`key`, `within`, `leaving`, `planned`, `refusal`,
  `with`, `job_of`, `load`, `iced`), `plan.rs` (`compile_metered` plays `iced`'s project; `Compiler::nowhere`,
  the bus no one sums); `moody-core/src/frozen.rs` (`Inside`, `Frozen::check`), `store.rs` (a copy takes every
  file); `moody-plugins/src/render.rs` (no plug-ins for tracks inside); `moody-ui/src/freeze.rs` (`Freezing`,
  `FreezeState::With`, `frozen_with`, `frozen_in`, `take_frozen`), `timeline/header.rs` (`Facts::frozen`,
  `chain_of`, `header_tips`), `timeline/auto.rs` (`auto_layout`), `timeline/draw.rs`, `fxlist.rs`, `iolist.rs`
  (`sends_leaving`), `app/record.rs`; `gestures/headers.rs`, `automation.rs`, `overlays.rs`, `iolist.rs`
  (`IOLIST_FROZEN`).
- Stage 4's tests: `moody-engine/tests/it/freeze.rs` (a frozen folder nulls against the live one, the mix and
  what reaches the bus; the send's level and mute and the folder's fader, pan and sends still act; no fx inside
  is made and nothing inside plays; latency inside still lines up; the key; the refusals; a track frozen on its
  own inside), `listen.rs` (`listen-frozen-folder`); `moody-core/tests/it/freeze.rs` (the refusals with their
  words, what stays free, undo and redo, the document); `moody-ui/tests/it/freeze.rs` (the button on a folder,
  a track inside, the rows).
- Tests: `tests/it/window/headers.rs` (wrap and *+n* at 48 and 68, the width trades at 196, 232, 236 and 300,
  the edge and its limits, the heights' snaps, the level's drag, double click and Escape, the thin meter, the
  frozen track without R, the track armed by its R without freeze, the clip mark),
  `window/tracks.rs`, `window/layouts.rs`, `window/fxlist.rs`; the rig's `headers_edge`, `widen_headers`,
  `set_height` and `tip_at`.
- Stage 2: `kit/button.rs` (`Chain`, `chain_dot`, `chain_switch`, `phase`), `kit/level.rs` (`value_in`),
  `kit/menu.rs` (`rest`), `kit/state.rs` (`Theme::head_lit`); `timeline/header.rs` (`Slot::Monitor`, `chain_of`,
  `io_at`, `routing`, `Routed`, `only_track`); `fxlist.rs` (`Hung`, the chain's switch, the frozen note);
  `iolist.rs` (`IoList`, `IoListLayout`, `IoSendRow`, `io_list_layout`, `send_targets`, `senders_to`,
  `io_list_pointer`, `press_io_level`, `hold_io_level`, `io_list_ui`); `app/record.rs` (`armed_by_selection`,
  `give_input`, `input_choice_label`, `input_now`).
- Stage 2's tests: `tests/it/window/iolist.rs`; in `window/headers.rs` the dot, the monitor button and the
  freeze button of a selected track; in `window/fxlist.rs` the list's switch; in `freeze.rs` the frozen chain;
  `window/mod.rs` (`monitor`: the monitoring tests of `window/transport.rs` press the button).

- Stage 3: `moody-core/src/automation.rs` (`automation.toggle {track}`, `automation.hide`, `automation.show`,
  `automation.set_target`, `retarget`), `session.rs` (`View.auto_shown`, `auto_hidden`); `kit/button.rs`
  (`RowDot`, `row_dot`, `row_mark`, `frozen_mark`, `row_cross`, `words`), `kit/value.rs` (`Bar`, `bar`,
  `bar_text`, `wrapped`); `timeline/autohead.rs` (all of it), `timeline/auto.rs` (`row_layout`, the curve of a
  row that is bypassed or frozen); `takes.rs` (`Row`'s heights, `sub_of`, `take_header`, `take_rows`);
  `context.rs` (`Target::AutoParam`, `AutoAdd`); `viewfile.rs` and `app/project.rs` (the heights kept).
- Stage 3's tests: `moody-core/tests/it/automation.rs` (a track at a time, hiding, moving an empty lane);
  `tests/it/window/rows.rs` (the icon and A, the dot with undo, the cross and *Show all*, adding and deleting
  from the lists, the heights with their limits, double click and Escape, what is kept, the name's lines and
  *…*, a frozen track's rows, W, the bar); the rig's `auto_add`, `take_rows`, `sub_edge`, `drag_sub_edge`.

## The refinement of 2026-12-15 (`docs/design/track-controls`, the Proposal)

Beer's page has two views of the header: *Original* (the header above) and *Proposal*, everything its CSS scopes
by `.new` with the functions those rules go with. The Proposal is the reference for the header's look from then
on; where it says nothing, the header above stands. Where this section and the sections above differ, this one is
right (the letters' height, line 1's place, the grounds, the selected header, the level block's inside, where
freeze, the format and the polarity are, and with them line 2's buttons and the io list's heading and *Out* line).

### Built: stage 1, the look (2026-12-15)

No control does anything it did not do before.

- **The themes** (`themes/dark.toml`, `light.toml`) take the Proposal's tokens, so the whole window changes:
  `panel`, `lane`, `line`, `text`, `dim`, `faint`, `armed`, `meter`, `button` (opaque now) and the third and
  fourth of `tracks`. Following from the button's ground: `button_hover` (`#485265`, light `#cfd6df`),
  `button_press` (`#546073`, `#bec7d3`: the line of a button at rest) and `meter_back` (the Proposal's rail,
  `#29303b`, `#a6b4c3`). New tokens: `button_edge`, `button_faint`, `on_ink`, `mute_fill`, `solo_fill`,
  `arm_fill`, `header_selected`, `header_folder`, `lane_selected`, `level_back`, `level_edge`. `bg`, `accent`,
  `selected` (a list's line), `muted` and `solo` (inks elsewhere) are as they were.
- **M S R** (`button::letter`, `Theme::letter_button`): 19 × 18 (`header::LETTER`), corner 3 (`LETTER_R`), the
  letter 11 points from 18 of height in the text's colour, on `button` with a line of 1 inside in `button_edge`;
  under the pointer the line is `dim`; pressed, `button_press`. On: `mute_fill` `#ff986a`, `solo_fill`
  `#ffda69`, `arm_fill` `#ff6677` (the same on both themes), the letter in `on_ink` `#19141b`, no line; under
  the pointer a line in the text's colour. `armed` stays the ink of armed things (the input, the io's arrow,
  notices). A strip's M S R, a take's S and an automation row's W are the same button, the last two 18 high too.
- **Line 1** is 18 high at `y` 3 (`LINE_1`) in a row with lines of buttons: the name, M S R and the pan fill it,
  the triangle and the level block (16 high) stand 1 lower. **A row with that line alone** (under 46 high) has
  it at `floor((h − 19) / 2)` (`line_1`, the page's `--offset`: 2 in a row of 24, 7 in one of 34), the level
  block 1 lower. The thin meter still runs from `y` 4 to `h − 4`. Line 2 stays at 24.
- **Grounds** (`draw_header`): a selected header is `header_selected` (`#303e50`, light `#e2ecf8`), in place of
  the 7% lean to the accent; a folder's, open or folded, is `header_folder` (`#303744`, `#e3e7ed`); the lane of
  a selected track's own row is washed with `lane_selected` (`#527caa19`, `#b5d4fb42`; `draw_row_backs`), its
  take and automation rows are not.
- **Line-2 buttons**: drawings stroked 1.55 (`icon::HEAD_STROKE`; a rack's units stay 1.8), corner 3
  (`button::HEAD_R`; the input and what stands in a list keep 4). The fx with its dot, the io, and the
  automation's icon with its mode (a track with automation lanes) each rest on `button_faint` (`#ffffff0d`,
  `#0000000c`) with `dim` ink (`Theme::head_group`). The pointer on the dot or on the mode lifts the group
  whole: a line in `dim` around it, a ground of 9% of the text's colour, text ink. The pointer on any one
  button puts it on `button` with a line in `dim` (`Theme::head_button`). The automation's icon while its rows
  show, and the lanes button while the takes show, are in the accent. The automation's icon of a track without
  lanes is no longer at 0.55. The dot's halo under the pointer is its green at 24%.
- **The pan** (`Knob::Header`): the ring in `faint` whole, the pointer's stroke 2.
- **The level block** stands on `level_back` (`#10151c`, `#c1ccd7`) with a line in `level_edge` (`#808da24d`),
  `dim` under the pointer; its inside is stage 2's, below.

### Built: stage 2, the level block's inside (2026-12-15)

The kit's `level::draw`, as the Proposal's `.new .channels`, `.rail`, `levelControl` and `updateChannel`.

- **A rail a channel** (`level::rails`, `HeaderLayout::rails`): a mono track has one, 6 high (`RAIL`); a stereo
  one two of 4 with 2 between (`RAIL_OF_TWO`, `RAIL_GAP`), the left above the right; in the middle of the
  block's 16, from its left to 4 short of its right, where the clip mark is. A rail's ground is `meter_back`,
  its fill the meter's colours over the rail's whole length at full strength, its peak hold a line of 1 in
  `level_peak` (`#c3e6dc`, light `#293642`), each channel's own.
- **Mono or stereo** is the track's format (`props.format`), not what the meter reads: an armed stereo track
  with one input shows that input on both rails, and one rail shows the louder side (`Level::channel`).
- **The thin meter** (under 20 wide) stands on `level_back` too, with its line; its rails are upright side by
  side under the clip mark, 3 wide with 2 between, or one of 5 (`RAIL_UP_OF_TWO`, `RAIL_UP`), the peak a line
  of 1 across each.
- **The fader** (`level::bar`) is a bar 3 wide (`BAR`), 1 inside the block at its top and bottom, corner 1, at
  `round((width − 7) × pos)` from the block's left, in `level_handle` (white on both themes) on a halo of 1 in
  `level_halo` (`#10151cb3`); `level_handle_lit` (`#ffcb6b`) while the level is pointed at or held. In the thin
  meter a bar 2 high across (`BAR_THIN`), its foot at `round((inner height − 5) × pos)` from the inside's foot.
  On a track frozen with its folder it is at 0.35, as the triangles were.
- **A list's block** (`Rails::Band`: a send's and *Out* in the io list): no rail; the fill is a band 6 high in
  the middle over the block's whole width at 0.8, the hold a line in it, the handle still the two triangles.
- **Per channel**: the engine already metered each track's left and right (`Engine::take_track_peaks`, `[f32;
  2]`) and `meter.rs` already kept a level and a hold a channel (`MeterReading::db`, `hold`); the header drew
  the louder of the two. Nothing was added to the engine.

### Built: stage 3, freeze, format and polarity move (2026-12-15)

As the Proposal's `snowflake`, `.track-menu`, `trackFormat`, `formatButton` and `phaseButton`. Line 2 loses two
buttons.

- **Line 2** holds, in order: fx with its dot, io, the input and the monitor of an armed track, the instrument,
  the automation's icon with its mode, lanes, edit as one (`Slot`). A plain track has three (fx, io, automation):
  one line, `full_h` 46. A click track has the automation's icon alone. `flow`, `height_for` and *+n* are as
  they were, with two buttons fewer to place.
- **Freezing is in the header's right-click menu**, on the line the menu already had for `track.toggle_freeze`
  (after *Open the instrument's window*; the menu's other lines stay). It works on the selected tracks, which
  a right click on an unselected header makes that track alone, and reads (`App::freeze_line`): *Freeze track*
  (*tracks* for several); *Unfreeze track* when all of them are frozen; *Stop freezing* while a freeze or a
  render in place of one is under way; *Frozen with <folder>*, which cannot be chosen, when all are inside a
  frozen folder; *Disarm to freeze*, which cannot be chosen, when one is armed by its R (one armed only by being
  selected, as the right click makes it, is disarmed by the freeze and is not in the way). A frozen track that
  plays live (its file lost or stale) reads *Freeze track*: the line freezes it again.
- **The snowflake** (`button::snowflake`, `SNOW`; `HeaderLayout::freeze`, place `FREEZE`): 18 × 18 on line 1
  where the name began (after a folder's triangle + 5; else at `indent + 4`), the name 3 after it; the drawing
  at 14 in the frozen colour on 16% of it; under the pointer a line in `dim` and the drawing in the text's
  colour. Only on a track or folder that is itself frozen (`App::snowflake_of`): a track frozen with its folder
  has none. A click runs `track.toggle_freeze` as the button of line 2 did: it unfreezes (the selected tracks
  when it is one of them), one undo step. Frozen but playing live it has a red edge, and the click freezes it
  again.
- **A freeze under way** shows in the snowflake's place: the button stands there from the moment the freeze
  starts and fills from the left in the frozen colour (`draw_freeze_button`), the name moving 21 to the right
  for as long; a click on it stops the freeze. A render in place fills the same place in the accent.
- **The io list's heading** (`IoListLayout::format`, `phase`; places `IOLIST_FORMAT`, `IOLIST_PHASE`) reads
  *name · I/O*, and at its right stand the format (one ring or two, `button::head_icon`) and then the polarity
  (`button::phase`), each 22 × 19 (`button::TITLE`), 3 apart, the polarity ending 10 from the list's edge. A
  click on the format switches the track between mono and stereo (`track.set_format`), on the polarity inverts
  it (`track.toggle_phase`): the track alone, which becomes the selection, one undo step, the list stays open.
  On a frozen track and on a track inside a frozen folder both are at 0.55 (`TITLE_OFF`) and do nothing: the
  status line and the tooltip say to unfreeze (the folder, for a track inside).
- **The *Out* line** begins with where the track plays to, in the polarity's place.
- **Tooltips**: the snowflake says *Frozen: … Click to unfreeze* (a folder's and a track's as before),
  *Freezing: click to stop*, *Rendering in place: click to stop* or, playing live, *Frozen, but it plays live
  (why). Click to freeze it again*, with the key of `track.toggle_freeze`; the format *Stereo: make it mono* or
  *Mono: make it stereo* with `track.set_format`'s. The palette and the menu bar run both as before.

### Built: stage 4, items, lanes and the names (2026-12-15)

As the Proposal's `.new .tit`, `.tlane`, `.tnm`, `lane()` and `wave()`. Nothing an item showed or did went, and
no gesture changed: every zone of an item and of a folder's block is where it was.

- **An item's body** (`Theme::item`, `ItemLook`): the track's colour at 22% over the lane with a line of 1
  inside it in the colour at 62%, corner 3 (`ITEM_R`), from 2 under the row's top to 2 over the line under the
  row, as it was. Selected, body and strip gain 18% and the accent's outline of 1 is drawn over the waveform,
  as before. A click region keeps its own breath of a body, with no line.
- **The name's strip** in a row of 40 or more (`ITEM_STRIP_FROM`): 15 high (`ITEM_STRIP`) across the item's
  top, the colour at 33%, the name in the bold at 10 in the text's colour, 6 from the strip's left (from the
  lanes' left while the item's start is out of sight), cut with "…" 6 short of its right; under 10 of room no
  name. It is drawn at any width. A piece of a track with takes has the strip without a name, as it had none before
  (every piece would say its file's); what was done to it is still said there. What was appended stays (*· offline*, *· frozen*, *· reversed*,
  *· rendered*, *· ×1.02*, *· varispeed*, *· voice*, *· +2.00 st*, *· tuned*). The waveform, the notes, the transients, the
  warp markers and the gain line are drawn in what is left under the strip; the fades, the zones and the lit
  handle keep the whole item, as the gestures do.
- **A row over 30 and under 40** keeps the name it had: in an item wider than 48, on a backing over the
  waveform, now in the bold. A row of 30 or less has none, as before.
- **The waveform and the notes** (`Theme::wave`, the themes' `wave_ink`): the track's colour with 12% of the
  text's colour on the dark theme and 24% on the light (they were 0 and 30%). The take rows, the recording
  under way and the Editor's waveform go through the same and changed with it.
- **A folder's row** (`timeline/overview.rs`): a band a block, from 40% to 60% of the lane's height (`BAND`,
  at least 4), the folder's colour at 47% with an end of 2 in the colour at each side, corner 1; with items of
  the folder's own on the row, in the strip of 10 above them (5 high). The lines of the tracks inside are gone.
  A block is still pressed anywhere in the row over its span, and with everything under it selected it shows
  whole as before: washed at 22% (it was 34%) with the accent's outline and its lit handle; with some selected
  at 10% (22%); with none the band alone (it was a block at 12%).
- **A muted item**, and any item of a muted track (a muted folder's band too): the colour with 85% of its
  saturation gone, everything at 64% (it was the colour at 40% and a dim name).
- **A frozen item** is striped: `frozen_hatch` (`#66beff20` on both themes), 2 thick and 6 apart at 135°
  (`FROZEN_STRIPE`, `mediapanel::stripes`), in place of the frost edge of 1.5; *· frozen* stays.
- **The grid**: `bar_line` is the Proposal's `#8795ae30` on both themes, `beat_line` the same at `15`, as
  much fainter as it was. The Editor and the global lanes draw with the same tokens.
- **The names** in the header are in the bold at 12 (`draw_header_name`), the field a name is typed in too;
  take rows and automation rows keep the regular face.

### After Beer tried it (2026-12-16)

- **A lit M S R under the pointer** showed its fill around the line: the line was drawn half a point inside
  the rect and the fill on the rect. `button::edge` now strokes inside the rect itself, and a look with a solid
  line has its fill end half a point in (`ground` in `kit/button.rs`), so a button with a line and one without
  cover the same pixels. The header's icons, the groups' grounds and the record button's punch line follow.
- **The input of an armed track** (`button::head_input`) has the dim line of its neighbours under the pointer
  and while its menu is open, over its own tint; a row on the kit's sheet.
- **The input's drawing** (`HeadIcon::Input`): the arrow's tip ends on the outer side of the jack's circle
  (tip at 7.85, the circle at 12 with a radius of 2.6, half the stroke 0.775), where the Proposal's ran half a
  point into it. The io list's *In* line draws the same one.
- **A tooltip stays through a press** (`kit/tooltip.rs`, `Pointer::tipped`): once up it stays while the pointer
  is on its control, whatever is pressed or moved there, and says at once what the press made of it (*Show
  comments* to *Hide comments*, in place). A drag past 6 points, the wheel and leaving the control take it down,
  and it then waits its rest again. A header asks for its tips while M, S or R is held too. A button whose list
  is open still has none.
- The rig asserts (`window::headers`): the line of a lit M under the pointer starts at the rect's first pixel
  and nothing is drawn outside it that is not there at rest; the tip of M through a press and gone in a swipe;
  the edge taken hold of beside the ruler, the Tempo lane, its lower edge, a track, under the last track and
  beside the foot, with Escape and the double click. (`window::topbar`): the comments button's tip through a
  press, changing what it says.

### No input (2026-12-16)

Beer: "select no input for a track, so that the input related controls will disappear. Handy for 'FX tracks',
or when someone wants to make sure no recordings end up on a 'folder' track."

- **The model**: `TrackProps.no_input`, a switch beside `input` and `midi_in`, written only when on (a project
  from before it reads and writes unchanged). The input the track had is kept under it, so that an undo, or the
  same input chosen again, finds it. A track preset keeps it too.
- **The action** `track.set_no_input` (*Give tracks no input*; the palette, and the menu bar's *Inputs and
  outputs*): the selected tracks, one undo step; it disarms them and stops their monitor. `track.set_input`
  and `track.set_midi_input` give an input back and clear it.
- **Never armed**: `track.toggle_arm` refuses it in words (*“Room” has no input: give it one to record on
  it*) and passes it over among others, as a click track; `track.set_arm` (a swipe over R), the arming of a
  folder edited as one (`groups::armed_in`) and the arming that follows the selection (`Session::set_armed`,
  `App::arm_the_selected`) leave it out. So R with it selected records on a new track, as with a frozen track
  selected, and nothing is ever recorded on it.
- **The header** (`Facts::no_input`): no R, its room kept empty as on a frozen track, so M, S, the pan and the
  level stay in their columns; no input and no monitor on line 2. The mixer's strip has no R either
  (`app::can_arm`).
- **Where it is chosen**: *No input* is the first line of the header's menu of inputs (of an armed track), of
  the io list's choice and of the Inspector's menu (`InputChoice::None`), ticked and in the accent while it is
  what the track has.
- **Given an input again** in the io list: its *In* line stays, reads *No input* in `dim`, and a click opens
  the choice as before. Its tooltip says so (*No input: it has no R and nothing is recorded on it. Click to
  give it one*; on a track with an input, *Its input: click to choose another, or none*). The Inspector's *In*
  line reads *No input* too.
- A folder is given no input the same way.
- In the code: `moody-model/src/project.rs` (`TrackProps::no_input`), `preset.rs`;
  `moody-core/src/actions/tracks.rs` (`track.set_no_input`, `arming_tracks`, `no_input`), `groups.rs`
  (`armed_in`), `session.rs` (`set_armed`), `midi.rs` (`set_midi_input`); `moody-ui/src/app/mod.rs`
  (`can_arm`, `records`, `NO_INPUT`, `InputChoice::None`), `app/record.rs` (`open_input_menu`, `give_input`,
  `input_now`, `arm_the_selected`), `timeline/header.rs` (`Facts::no_input`), `iolist.rs` (`io_inputs`, the
  line's ink and tip), `inspector.rs`, `mixer/` (R's place). Tests: `moody-core/tests/it/actions.rs`
  (`a_track_given_no_input…`), `groups.rs` (the folder's arming); `tests/it/window/headers.rs`
  (`a_track_given_no_input_has_no_r…`), `window/iolist.rs` (`no_input_is_the_first_choice…`). The sample
  project's *Room* bus has no input.

### The master and the monitor, pinned (2026-12-16)

Beer: "Maybe the master and monitor tracks should now also show up in the tracks on the side. I think I would
like them to be just like in the mixer: at the bottom (end of the list) and the other tracks scroll beneath
them."

- **Where**: two rows at the end of the timeline's track area, the master's then the monitor's, over the foot
  (the hidden tracks' count) when there is one. They do not scroll: the lanes and the headers end at the line
  above them (1 point, the window's `line`), the tracks are cut off there, and the scroll's range is the
  tracks' height against what is left, so the last track comes clear of them. The wheel over them scrolls the
  tracks.
- **Height**: 48 each (`PIN_H`) while the tracks' common height is 48 or more, 24 (`PIN_LOW`) while it is
  lower, until a row has a height of its own (`App::pin_h`, kept with the view): its upper edge is dragged
  (the line over it and its highest 4 points, 24 to 520 points, landing on 24, 48 and 68), each row alone, and
  a double click there puts it back (2026-12-21, Beer: "I can't resize the monitor/master tracks at the bottom
  individually"). It is the upper edge, not the lower as a track's, because the rows stand on the timeline's
  end. In a timeline too short to leave the tracks 72 points (`LEAST_LANES`) the higher row gives way first,
  down to 48, then both are 24, and then gone.
- **Hidden** each on its own (2026-12-21, Beer): *Hide master track* and *Hide monitor track* at the end of the
  menu a right click on the row opens (the master's from its strip in the mixer too, *Show* while it is
  hidden), or their eyes at the end of the track list. It is `track.toggle_hidden` with `master` or `monitor`
  for the track, view state in `View::master_hidden` and `monitor_hidden`. The foot counts them in *n hidden*
  and its click, or ⌃0, shows them again; sets and *Show only* leave them alone. The mixer's strips stay. With
  the monitor muted out of sight the foot says *monitor muted*.
- **A row is a header in the tracks' columns** (`header_layout` gives them), as wide as the headers and
  following their width: the name in the bold, where a track's is, with the room of the letters it lacks; the
  level block in the tracks' level column; line 2 from where a track's begins. The ground is a folder's
  header's (`header_folder`). No colour bar, no pan, no M S R of a track.
- **The master**: its level block is the mixer's fader and meter in one, two rails with the master's level and
  peak hold (`master_meter`); a drag sets `master.set_gain` as one undo step (⇧ ten times finer, Escape takes
  it back, a second press is 0 dB, a press let go is no edit), written to its lane while its automation
  writes, as a track's block. The value is written under the block while it is pointed at or held (a row of
  48). Line 2 has the fx button: it opens the fx list of the master's chain under it (`fxlist.rs`, whose owner
  is now a track or the master; headed *Master · fx*, no chain switch: the master's chain has none). A right
  click on the row opens the Master menu, as on its strip. Nothing else: the master has no mute, solo, pan or
  input, in the mixer either.
- **The monitor** is this machine's section, not a bus: no meter, and nothing of it is an undo step. Its block
  is its level on one empty rail (`set_monitor`; kept at the release). *M* in the tracks' M column is its Mute;
  *Dim*, *Mono* and *Swap* are words on line 2, each on a faint ground, lit while on (`monitor.toggle_*`). A
  row of 24 has the name, Mute and the level alone. Its fx are not in the row: they stay on its strip.
- **Not tracks**: a press on a name or the ground selects nothing and renames nothing; nothing is dropped on them, and a track dragged onto them
  lands at the end of the list. Every press from the line down is theirs (`press_pinned`), so a header or an
  item scrolled beneath takes none, and no tooltip of a button beneath shows.
- **The lane side** is ground alone, a step darker than the lanes (`lane` at 0.55 over `bg`): no items, no
  grid, the playhead ends at the line. The master's automation rows are not shown there (to build, below).
- The headers' width is taken hold of beside them as beside the tracks; the grip runs to the timeline's end.
- The mixer panel and its strips are as they were.
- Gestures: `gestures/headers.rs`, places `PIN_MASTER`, `PIN_MASTER_LEVEL`, `PIN_MASTER_FX`, `PIN_MONITOR`,
  `PIN_MONITOR_LEVEL`, `PIN_MONITOR_BUTTON`, `PIN_GRIP`, `PIN_LANES`; `gestures/tracklist.rs`, `END_EYE`, `END_ROW`.
- In the code: `timeline/pinned.rs` (`PinnedLayout`, `PinnedRow`, `pinned_layout`, `pinned_heights`, `drag_pinned_grip`,
  `press_pinned`, `drag_pinned`, `release_pinned`, `pinned_escape`, `right_on_pinned`, `draw_pinned`, `PIN_H`,
  `PIN_LOW`, `LEAST_LANES`); `timeline/mod.rs` (`Frame::below`, `pointer_below`, `Press::PinLevel`, the lanes'
  bottom), `timeline/input.rs` (`PRESS_ORDER`), `timeline/header.rs` (`edge_at`, `header_drop`), `fxlist.rs`
  (`FxListLayout::track`, none for the master), `app/query.rs` (`Layout::pinned`). Tests:
  `tests/it/window/pinned.rs`.
- To build: the master's automation rows under its row; the monitor's fx from its row; a clip mark that stays
  on the master's block (it is the meter's own, which goes out by itself).

### Where the app differs from the Proposal

- The input's drawing is the app's since 2026-12-16 (above): its arrow touches the jack.

- **A block ends where every track inside is cut**: two blocks that only touch are two bands, each with its
  ends, since each is pressed, selected and dragged on its own; the page merges spans that touch.
- **A selected item and a selected block** have a look (above); the page has none.
- **A track silenced by another's solo** is drawn as it plays alone: nothing in the lanes says it, as before.
- **A fade's curve** runs over the whole item, the strip too, since its handle is at the item's top corner.
- The bold is Ubuntu Medium (`kit/font.rs`), the page's 600 of Inter.
- The light theme's waveform is mixed with the text's colour (`#171c24`), not with black.
- The fx button of an open fx list and the io button of an open io list stand on `button` in the text's colour,
  as the page's `.tq.on`; the page's accent (`aria-expanded`) is only on the automation's icon and the lanes
  button, whose rows open under the track.
- The io's ink at rest is `dim` on every row; the page has it `faint` on a row that is neither pointed at nor
  selected and connected to nothing.
- The fx group is 35 wide (the rack, 1, the dot's 12); the page's is 32.
- The peak hold is the meter's: held 1.5 s and then falling at the meter's 20 dB a second; the page holds 2 s.
- A list's level block keeps its peak-hold line (in the band, in `level_peak`) and, on *Out*, the clip mark
  once lit; the page's has neither.
- The thin meter's one rail of 5 stands on a half point (1.5 from the inside's left), as the page's does; all
  else is on whole points.
- The header's menu is the app's, with all its lines; the Proposal's has the one line that freezes, with a
  snowflake before its words. The app's menus have no drawings.
- The io list's heading keeps the app's small dim letters, as the fx list's; the Proposal's is 12 points, bold,
  in the text's colour.
- A click track has no io list, so its format is in the palette and the menu bar alone (`track.set_format`).
- A track frozen with its folder has no mark of it in its header but the missing R, the dim rack and the grey
  dot, as the Proposal; its items and its menu's line say it.
- `bg`, behind the rows, is not the Proposal's to say and keeps its warm grey on the light theme, beside cool
  lanes.

### To build

Nothing of the Proposal is left to build. What stage 4 left as it was, for a design to say: a take row's items
(0.10 and 0.24, no line and no strip), a muted item's name in a row under 40, and a look for a track that
another's solo silences.

## Where the app differs from the mock

- The comment pin stands at the end of the name's room, not right after the name's text.
- The pan's position is written where the level's value is; the mock writes it beside the knob and moves M, S
  and R while it does.
- The value has a true minus and a plus (*−4.0 dB*, *+10.8 dB*); the mock writes *-4.0 dB*.
- The pan is dragged up or sideways over 52 points, as on a strip; the mock's only up and down.
- The widths of the input's name and the mode word are reckoned from their letters, not measured.
- The format's sign is no brighter for mono.
- A fourth line and further show in a row high enough; the mock stops at three.
- A new send is at 0 dB, as `send.add` makes it; the mock's is at −12.
- A send can go to any track but the track itself, one whose signal comes back to it, a folder it plays through
  already and one it sends to already (the core refuses only the first two); the mock lists its buses, which
  the model has no kind for.
- The io list has an *In* line on every track but a click track, folders too: the app arms and records folders'
  tracks through R on the folder, the mock gives a folder no input. Since 2026-12-16 a folder can be given no
  input, as any track.
- A send before the fader only says *pre*: there is no switch for it in the list (the mixer and the fx list's
  right click have it).
- The switch at the top of a frozen track's fx list is grey, as the dot; the mock draws it as on.
- The fx list has the chain alone, as the mock's: the section of sends it kept from the old header went on 2026-12-15, and a track's sends are in its io list.
- The rows' lists (a row's parameters, *Add automation*) are the app's menus, with a first line that says whose
  they are; the mock's are its own popovers with a box to filter in.
- A row with points cannot move to another parameter (the core keeps a lane's points in its parameter's
  units); the mock's list moves any row.
- W is the track's mode, not a row's own arming: the model has a mode a track, none a lane.
- *Add automation* lists every hidden row of the track, those with points first; the mock's only those with
  points. The count beside *Show all* counts those with points, as the mock's.
- A take's S stands in the tracks' S column at every width; the mock's stands under R while the pan shows.
- A controller the track's items have events of too still says *also in items* after a name of one line.
- Which tracks show their automation is not kept with the project (it never was); the heights are.

## To build

- **Takes of a folder** (the mock's rows under Drums, *Take 1 · Kick, Snare, Overheads*): not built, because the
  core has no take that spans tracks. What it has: lanes a track (`Track.lanes`); the tracks of a folder edited
  as one are armed together, and the comp's actions (`lanes.activate`, `lanes.choose`, `lanes.move_cut`,
  `lane.move_item`) reach the counterparts by the lane's index and by items that line up. What is missing: (1)
  a recording puts each track's take on *the first lane of that track that is free*, so lane k of one track
  need not be the pass that lane k of another is: the core needs a pass's id on the lanes it made (or lanes
  made at the same index on every track of the folder); (2) `lanes.toggle`, `lane.audition` (`View.audition` is
  one lane) and `lane.rename` are one track's: the folder's lanes button needs them for the set; (3) what a
  folder's row shows when its tracks' lanes differ in number. With those, the button is `Slot::Lanes` on the
  folder, its rows `take_header` with the tracks' names after the take's; the rig asserts one row a pass, S
  hearing the pass on every track, and a comp made on the folder's row cutting every track.
- **A send into a frozen folder from outside**, baked into its file as decided on 2026-12-15: today it refuses
  the freeze. What is missing: the job renders the folder alone, so what a track outside sends in is not there;
  with the senders in the job, the file depends on them and on all that feeds them, at the mute and solo they
  have then. So the key must cover those tracks (a change to any of them makes the folder stale, since they
  cannot be locked for the folder's sake), and the design must say what a solo outside does to the render. The
  rig would assert a folder with a return inside fed from outside nulling against live, and going stale on a
  change of the sender.
- **The io list of a track inside a frozen folder** draws its inert lines (the input, *Add a send*, the output
  with the polarity and the level, a send to a track of the same folder) as live ones; only the press and the
  tooltip say they are not. A dim state for them wants a design.
- **A track inside with a mute lane and a send out of the folder**: the tap is taken through the lane's gate and
  played through it again, so the few milliseconds of the gate's ramp are squared. The engine would need a tap
  that is not gated (a kind of send a render alone has).
- **A row with points moved to another parameter**: needs the core to say what the points become (kept by
  position between the old range and the new, or refused by kind).
- **Arming a row to write** on its own, if the design keeps a W a row: a lane's own switch in the model and
  the engine's pass honouring it.
