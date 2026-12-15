# Layouts (and the three sets of headers there were)

Builder details for the design page's `#model` (Fixed zones, three sets of headers, and layouts you name). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

> **The three sets of headers were retired on 2026-12-15** (Beer's decision: one header for every track). Gone
> with them: `HeaderSet`, the setting `headers`, the palette command `view.header_preset`, *Headers show…* in a
> header's menu, and the field `headers` of a layout. A `settings.toml` or a `layouts.toml` that still says
> `headers = …` is read without a problem line and the word is ignored; a layout written again no longer has it.
> A layout now holds what the left zone shows, what is below and how high, the panels in windows of their own and
> what the mixer shows. Where the text below speaks of sets, it is the reasoning as it was.

1 · The model

## Fixed zones, three sets of headers, and layouts you name

This page once gave every zone a list of pieces to tick and reorder, a sheet to do it in and a file to keep it in. That was the largest thing to build here, for one person's window. What changes with the work is not which buttons a zone has. It is what is open, and where.

as built (2026-11-27): layouts, the left zone and what the mixer shows in them

- **Each zone is designed once.** The top bar, the status line and a mixer strip show what their sections say, in that order. Nothing in them is ticked or dragged.
- **Headers come in three sets:** Record, Mix and Compact ([Track headers](headers.md)). One action chooses (`view.header_preset`): a right click on any header, the palette, or *Settings › Appearance*.
- **Pieces that do not apply leave their place empty**, so columns line up down the list. A click track has no input and no R; an audio track has no instrument. This is already how the click track works.
- **What does not fit wraps, and is counted.** Since 2026-12-15 a header's buttons under line 1 wrap to further lines, and a row too low for them ends its last line in *+n* ([the header as built](strips.md)); nothing is left out by rank any more, and there are no sets: one header for every track.

### A layout is a name for what is open

| A layout holds                                                              | It does not hold                                                             |
|-----------------------------------------------------------------------------|------------------------------------------------------------------------------|
| The headers' set                                                            | Which tracks are shown: that is a visibility set ([Showing tracks](hiding.md)) |
| The left zone: closed, Inspector or Track list                              | Zoom, scroll and track heights                                               |
| The lower dock: closed, Mixer or Editor, and its height                     | The selection, the tool, the playhead                                        |
| Each panel that is in a window of its own, with the window's place and size | Plug-in windows: they belong to the tracks                                   |
|                                                                             | Task windows (Arrangement, Render, Media files): opened, used and closed     |
|                                                                             | Take lanes, automation rows and global lanes shown                           |
| What the mixer shows: the timeline's tracks or a path                       | Anything of the project itself                                               |

| Layout                            | Headers | Left      | Below       | In windows |
|-----------------------------------|---------|-----------|-------------|------------|
| Record                            | Record  | closed    | Mixer, 360  | —          |
| Edit                              | Record  | Inspector | Editor, 360 | —          |
| Mix                               | Mix     | closed    | Mixer, 470  | —          |
| Two screens (an example of yours) | Record  | closed    | Editor, 360 | Mixer      |

- **Choosing one.** Try the *Layout* chips above. In the window it is the chip after the panels' buttons in the status line, which names the layout in use and lists them on a click; *Layout…* in the palette; or a key you bind there (none by default). Everything goes where the layout says at once, with no animation.
- **Changing the window does not change the layout.** Open a panel or pull one into a window and the chip says *changed*. *Update “Mix”* keeps what is open now under that name; choosing the layout again goes back to it. Visibility sets already work this way.
- **Save layout as…** asks for a name in the palette, as a new arrangement does. The three it comes with can be updated and put back, and deleted like any other.
- **A window whose screen is gone** is shown docked. The layout keeps its place, for when the screen is back.

Layouts are the user's, kept in `layouts.toml` beside `keymap.toml` and `macros.toml`: a band shares projects, and each member keeps their own window. What is open in a project stays per project in `.moody/view.json`, as hiding and folding already do; a layout is only applied when it is chosen, never when a project opens.

**Decided here**

- **Dropped:** ordered pieces in four zones, the customise sheet, presets for the mixer strip, and `layout.toml`. A control that is missed in a set is a change to that set, made on this page, not a tick box.
- **Layouts were an open question** (Cubase's workspaces, Logic's screensets) left until the single layout had been lived with. Panels in windows of their own ([Panels](lower.md)) make them the thing to build first: a second screen is only useful if one key puts the mixer back on it.

**To build**

- Actions: `view.layout` (a choice), `view.save_layout`, `view.update_layout` (`view.header_preset` went with the sets on 2026-12-15).
- The rig asserts: choosing *Edit* leaves the Editor in the lower dock and the Inspector at the left; opening the mixer afterwards makes the chip's text end in *changed* (`texts_in` the status line); *Update* then choosing another layout and coming back restores the mixer.
- In the mock: the chips *Layout: Edit*, *Layout: Mix*, *Layout: Two screens*, and the chip in the status line.
- **Built 2026-11-27** (`window::layouts`): the actions above and `view.delete_layout`, in the palette and the View menu; the chip after the panels' buttons, with the layout icon, the name and *· changed*, whose click lists the layouts (the one in use ticked), *Update “…”*, *Save layout as…* and *Delete “…”*, and *Put back Record, Edit and Mix* (`view.restore_layouts`, in the palette as *Put back the built-in layouts*: the three come back as they came, deleted or updated, and layouts of other names stay); `layouts.toml`, written by Moody, with Record, Edit and Mix built in while there is no file. The project's view keeps the name of the one chosen last; before one is chosen the chip says *Layout*. The rig asserts the three points above, a mixer in a window of its own saved as *Two screens* and brought back after *Record*, and Delete. **Differs:** the headers' set is one line of a header's menu, *Headers show…*, which asks in the palette; three lines made that menu taller than the window. Where the system gives no second windows a layout's window is drawn below instead. The rig asserts putting back too: a deleted Mix and an updated Edit come back as they came, and a layout of one's own stays.
- **In the code:** `layouts.rs` (`Layout`, `built_in`, `holds`, `choose_layout`, `read_layout`, which passes over a file's `headers`), `settings.rs` (`RETIRED`), `app/status.rs` (the chip), `panelwindow.rs` (`put_panel`), `context.rs` (`Target::Layouts`).
