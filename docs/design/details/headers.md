# Track headers

Builder details for the design page's `#headers` (Two lines, in one of three sets). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

3 · Track headers

> **Superseded on 2026-12-15.** The header drawn in the window is now the one of Track Headers Compared
> (`#try`): [the header as built](strips.md) has its layout, sizes, gestures and code. What follows is the
> header as it was up to then, kept for the reasoning. Of it there is no longer: the table of pieces per set (the
> three sets show the same header), the second line's order and its giving way by rank (the buttons wrap and are
> counted in *+n*), the fx chip's *fx2* (a drawing of a rack), the pan on the second line with its position
> beside it (the knob alone, on line 1), the Mix header's volume bar, sends chip and output (the level block is
> the volume; the path button stands in for sends; the output has no place yet), `F` on the freeze button (a
> snowflake) and the count on the takes control. Still as written: the colour bar and the instrument's button.
>
> **The three sets were retired on 2026-12-15**: one header for every track. Their setting, palette command
> (`view.header_preset`), menu line (*Headers show…*) and place in a layout are gone; files that still name a
> set load without a problem line ([Layouts](model.md)).

## Two lines, in one of three sets

Cubase's *Track Controls Settings* and Logic's *Configure Track Header* let every control be ticked. Three sets cover what they are used for: recording, mixing, and seeing many tracks.

as built (2026-11-27): the three sets and their second lines

The first line is for the switches you hit while playing: fold, name, then the buttons. The second is for what a track is connected to and how it sounds, in the order built so far. The colour bar, name and meter are always there, and so is the takes control under the buttons.

| Piece                                | Line   | Record (default) | Mix    | Compact |
|--------------------------------------|--------|------------------|--------|---------|
| Colour bar, fold, name, meter        | first  | always           | always | always  |
| Edit as one (folders)                | first  | ✓                | ✓      | —       |
| Mute, Solo, Arm                      | first  | ✓                | ✓      | ✓       |
| Input                                | second | 1                | —      | —       |
| Freeze                               | second | 2                | —      | —       |
| Instrument                           | second | 3                | 1      | —       |
| Fx chain                             | second | 4                | 2      | —       |
| Volume                               | second | —                | 3      | —       |
| Pan                                  | second | 5                | 4      | —       |
| Channel format                       | second | 6                | —      | —       |
| Sends                                | second | —                | 5      | —       |
| Automation mode                      | second | 7                | 6      | —       |
| Output                               | second | —                | 7      | —       |
| Takes, at the end of the second line | second | always           | always | —       |

- A number in the table is the piece's place on the second line, from the left.
- **Compact** is `M · S · R` alone, for low rows. A set never changes a row’s height (in the mock it does, to show it). A row shorter than 46 points always falls back to one line, whatever the set (`TWO_LINES`, as built).
- **In no set:** a track number, a content icon and an input-monitoring button. Monitoring is a setting ([Recording](recording.md)).
- **The instrument** stays the button it is, its name in the tooltip: one click opens its window. A chip with the name would leave no room for the pan. **Fx** is a chip that counts the chain; a click opens the chain under the header. See [Plug-ins](plugins.md). **Built** (`timeline/header.rs`, `FX_W` 20): the chip says *fx2*, or *fx+* in the faint colour while the chain is empty, and is lit while its list is open. It counts what comes after the instrument. Where the second line is short it gives way after the format and before the pan; a click track keeps its room empty.
- **Pan** as built is a round knob with its position beside it (*C*, *L30*, *R100*): the same knob as on a mixer strip, a little smaller. It is lit from the top to where the track stands, so hard left and hard right read at a glance. On a short second line (beside the takes control and the automation mode) the knob keeps its ring and drops its position text before it gives way entirely; the order of giving way is the format, the fx chip, the pan's text, then the pan, and the mode stays longest. A drag up or right turns it right, 52 points from hard left to hard right, ⇧ finer, a double click centres it; the pointer is the up-down one. **In the code:** `kit/knob.rs` (`Knob::Header`, ring 13, width 39), `timeline/header.rs` (`PAN_W`, `PAN_RING_W`, `draw_pan`, `drag_pan`).
- **Volume** as built is the strip's fader in small, the same value, dragged sideways. It is off in Record, on in Mix. Built 2026-11-27: a bar 36 points wide filled to where the fader stands, with the value in it (*0.0*, *−6.0*, *−∞*), faint at 0 dB on a quiet row and lit in the accent while it is held. A drag right is louder, 120 points from silence to +12 dB, so 0 dB is 30 points under the top; ⇧ is finer, a double click gives 0 dB, a single click does nothing; the drag is one undo step, or writes automation as the strip's fader does; the pointer is the sideways one. **Sends** is a chip as the fx chip, the path icon and *+* faint with none, and *2* with two (`kit::button::icon_chip`, as built 2026-11-28); a click shows the track's path in the mixer (`view.show_path`). **Output** says where the track goes, *→ Master* faint, or the outputs of its own; a click asks in the palette (`track.set_output`), and it takes what room the line has left, up to 76 points. A track in a folder plays through it and has no output; a click track keeps the fx and sends' room empty. **In the code:** `kit/fader.rs` (`header`, `HEADER_W` 36, `HEADER_SPAN` 120), `timeline/header.rs` (`mix_line`, `SENDS_W` 24, `OUTPUT_W` 44, `OUTPUT_GROWS` 32, `draw_volume`).
- **The colour bar** as built is 4 points wide and square, and runs the row's full height at the header's left edge; a track inside a folder has it 10 points further in for each level. What marks a group beside it is in [Folders, groups and presets](groups.md). **In the code:** `timeline/header.rs` (`BAR_W` 4, `BAR_STEP` 10, `bar_x`).
- **Quiet at rest.** Line-two controls at their defaults (pan centred, no fx) are drawn in the faint colour; hovering the row or selecting it brings them up to dim. A row says what is unusual about it without shouting what is normal.
- **The three sets** as built (2026-11-27): the setting `headers` in *Settings › Appearance*, `view.header_preset` in the palette and as *Headers show…* in a header's menu, and every layout. Record is the header as it was. Mix leaves out the input, freeze and the format, so the instrument, the fx chip, the pan and the mode start under the name. Compact is one line whatever the row's height: no second line, no Edit as one, no takes control. Mix's volume, sends and output are built as their lines say. The rig asserted it (`window::layouts`). **Retired 2026-12-15**, code and all; the rig now asserts that nothing offers them and that old files load.
