# Every effect's settings, easier to use

The design page's `#fxpanels`, decided 2026-12-24 as drawn. Beer: go over each fx, too many or too few settings, how many
clicks; the EQ's type should be a drop-down, and be changed in the graph too. Mock part
`window-layout/mock/43-fxpanels.js`: `NXFX` lists every effect's rows in order.

## What was found

- A choice steps on with each click, round to the first, with no way back (`CHOICE_ROW`). Each step is set, heard and an
  undo step. The notes are 13: from 1/8 D to 1/8 T is 11 clicks. An EQ's Bell to Low cut 24 is 6, after the one on the handle.
- Note and Time (or Rate) are two rows of which one does nothing: with a note set, dragging Time is not heard, and the row
  goes on saying its own time.
- Rows that do nothing in the mode chosen: the Wah's Pedal, Sense, Speed and Note; an EQ cut's Gain; a capture's Sag.
- At most 420 points high (`MOST_H`), seven windows scroll: EQ, Compressor, Shimmer, Gated reverb, Cloud, Delay, Tape echo.
  The EQ shows one band of six, and Freeze is under the edge on two of them.
- Mix is last on some, fourth on the Delay, before Freeze on the reverbs.
- A built-in's window says its name twice: in its bar and in the panel's head under it (26 points).

## What it is

- **Side by side** for at most four choices whose words are 24 letters or fewer together, else **a list** (`kit::menu`'s look):
  it opens on the press, takes the line the button is let go on when the pointer has moved onto one and 220 ms are
  past, else a click. The line under the pointer, or reached with ↑↓, is previewed: heard and drawn. A click or Return
  keeps it, one undo step; Escape or a press beside it puts the old one back.
- **The note grid:** a row a length, columns straight, triplet, dotted; only the notes the effect has. The Delay's Right
  side has *Same as the left* over it.
- **Time:** `note` and `time` (or `rate`) stay two parameters, so files and automation do not change. ♪ to ms writes the
  note's time at the tempo there into `time` and sets `note` Off; ms to ♪ picks the nearest note. Each is one undo step.
- **Cuts:** `low_cut` and `high_cut` (the Plate's `bandwidth`; the Gate's two keys; the Compressor's one) on one bar from
  20 Hz to 20 kHz. A press takes the nearest end; between the
  ends, 16 points from both, it takes both, as wide apart as they were (Beer, 2026-12-24), where they have room to move. At its outer end a cut is off: *up to 6.00 kHz*, *from 100 Hz*,
  *everything*. A double click puts both back. Each end keeps its own range.
- **The EQ:** the graph 160 high, six buttons with a dot and the type's curve, a line with the band's bypass and its type, a
  line with Frequency, Gain and Q. The band held stays the one shown. Its name stands by its handle and opens the same list as
  a right click on any handle, which has *Bypass this band* and *Back to flat* under the types. A cut's handle
  stands as high as its corner peaks (20 log Q/0.71), and up and down sets the Q; ⌥ and the wheel stay.
- **The window** may be 440 points high, not 420: the tallest here (Shimmer, Cloud) is 437. It says the fx's name once: the
  panel's head is the mixer column's only.
- **Clean** on the Distortion and the Fuzz: a new parameter, 0 % by default, so it needs no version 2 (`soundversions.md`):
  at 0 % the output must be what it is today, bit for bit.

## In the code

- `moody-draw/src/kit/pick.rs`: a choice side by side (`sides`) or as the button of a list (`drop_rect`), and the list
  (`list`, `draw`, `step` for the arrows), a grid where the names are notes.
- `moody-ui/src/choicelist.rs`: the list open, in the main window or one of the system's: its preview
  (`fx.set_param` previewed, so that one undo step is left), its keys and its pointer (`Part::ChoiceList`). A value that is
  automated is not heard before it is chosen: choosing writes into its lane.
- `moody-draw/src/fxview/eqface.rs`: the EQ's buttons, line and values (`EqFace`), how a handle's drag becomes values
  (`dragged`, `handle_db`), *Back to flat* (`flat`). `mixer/detail.rs` answers it; the band held is `Mixer::eq_held`, the
  first until one is pressed, and not kept with the project.
- `moody-draw/src/fxview/panel.rs` (`lines`, `place`, `row`: one row a parameter, to become one a control, which may hold
  two), `kit/param.rs`, `mixer/window.rs` (`MOST_H`), `gestures/mixer.rs` (`CHOICE_ROW`, `CHOICE_SIDE`, `EQ_*`).
- `mixer/board.rs`: a pedal board's EQ keeps all its bands' rows, with the lists, and has no band held.
- The web page's panel (`moody-web`, the docs' *Try it live*) draws and answers the same rows: it has to follow.
- `moody-draw/src/fxview/pair.rs`: which two values share a row (`Pair::of`, by their names), what a press between the ends
  takes (`end_at`), what a drag makes of them (`dragged`), a note as its own time and back (`own_of_note`, `note_of_own`,
  by ratio). `kit/span.rs` draws the bar with two ends and the time. The row goes by the time's or the low cut's name.
  A click on the words of the cuts types the end said there, the left half the low one where both are.
- `moody-draw/src/fxview/rows.rs`: each effect's rows in order (`order`), the ones that do nothing (`idle`), Freeze and Hold
  (`big`), and the switches in one row (`switches`: a Tape echo's heads, Utility's Inverts; Auto beside Make-up and Output).
- `moody-draw/src/fxview/grips.rs`: what is dragged in the four pictures (`grip_at`, `dragged`) and where it is drawn. A double
  click puts the value back. A row keeps the value's name and is lit while its picture is dragged.
- *File…* and *Capture…* in a list open the file chooser (`App::ask_fx_file`). Until a file is there the value stays what it was.
- On a pedal board every value has its own row, always there and in the values' own order, as each has its own mark and its
  own MIDI; its nodes' pictures only show. The lists are the same.
- Titles changed, not the names things are stored under: the Flanger's Manual is Delay, the Delay's Right is Right side, the
  Cab's responses are Cab A and B, the Wah's Note is Sweep, the Octaver's Mode is Plays (One note, Chords).
- `moody-dsp/src/fx/drive.rs`: Clean is the last parameter of the Distortion and the Fuzz; at 0 % the output is what it was.
- A double click on a handle puts all of the band back, its type and frequency too, as before; *Back to flat* leaves it
  where it stands.
