# Menu bar and right-click menus

Builder details for the design page's `#menus` (The palette's actions, sorted into thirteen menus). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

22 · Menu bar

## The palette's actions, sorted into thirteen menus

On macOS the system's menu bar has every action, under the palette's own titles. It is a place to look things up, not a second way of working.

as built submenus, an Editor menu, shorter right-click menus: as built

| Menu       | Holds, in its order                                                                                                                                                                                                                                                                 |
|------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Moody      | About Moody, which takes the place of the system's own panel ([About window](about.md)) · Settings (⌘,), among the system's own lines.                                                                                                                                                |
| File       | New, Open, Open recent · Save, Open a copy · Import · the Render window and its actions, render presets, MIDI out · the project's rate · Media files and its actions · the drum maps' folder.                                                                                       |
| Edit       | Undo, Redo · Select all, none · the range: set, clear, on or off, from the selection, from a section · cut, copy, paste, delete time, insert silence, duplicate.                                                                                                                    |
| Item       | Split, Glue · Duplicate · move, trim, slip · gain and fades · transients · crossfades · mute, reverse, rename, timebase · stretch and warp · render in place · an empty MIDI item · Delete.                                                                                         |
| Editor     | Select notes · nudge and quantize to the grid · notes, changing them, velocity, controller events · the grid, the channel, the lanes, the drum map · the gain line and sung notes of an audio item.                                                                                 |
| Track      | Add, add instrument, add from preset · select previous, next · name, colour, gain, pan · mute, solo, arm, inputs, drum map, phase · outputs and format · freeze · duplicate · presets · move, into, out, fold · edit as one, groups · add fx, add send, rescan plug-ins · Delete.   |
| Takes      | Show lanes · rename, move a lane, move or copy a take, hear alone · the comp's actions · Flatten, Clean up.                                                                                                                                                                         |
| Automation | Show · Add, the mode · clear or move a range.                                                                                                                                                                                                                                       |
| Song       | Tempo · signature · key · sections and markers · next and previous section · the Arrangement window and its actions · the click · then each arrangement by name.                                                                                                                    |
| Transport  | Play, Record, Stop, Loop · Capture · the playhead · the audio device · the monitor strip · measure latency.                                                                                                                                                                         |
| View       | Mixer, Editor · zoom · the nine tools · theme · full screen · hide and show tracks · visibility sets, then each set by name (⌃1 to ⌃9).                                                                                                                                             |
| Macros     | Open the macros file · then each macro.                                                                                                                                                                                                                                             |
| Help       | The palette (⌘K) · the settings file, the keymap file · REAPER's keys · Send feedback… · Show Moody's logs, and while a crash report waits, Send the crash report and Discard the crash report ([Feedback and crash reports](feedback.md)). The system's search of the menus is here. |

- **A line is an action, by its palette title.** One that needs something first ends in *…* and opens the palette on it. A line with nothing to work on is greyed.
- **The keys beside the lines are for reading.** Every key goes to the window first, so a menu never acts on a key; the key shown is the keymap's, yours included.
- **Lines that come and go:** each arrangement, each visibility set, each macro; *Open a copy* only when the project cannot be written.
- **A menu named More** appears at the end if an action was given no place, so none can go missing. Settings are in no menu; neither are the actions that only make sense where they are pressed (an fx, a send, an automation point).
- **Windows and Linux have no menu bar.** The palette is the whole list there.

**Worth mending**

- The Item menu carries some thirty raw note actions (*Move notes…*, *Set velocity…*), most of which only ask for numbers. They read as noise beside Split and Glue. A *Notes* menu of their own, or the palette alone, would be kinder. The proposal below moves them into an Editor menu.
- The Editor's keys (Q, the arrows) show beside no line, and neither do \[ and \], because the menu shows only keys bound without a value.
- When panels can be in windows ([Panels](lower.md)), View wants a line a panel and a line a layout, and a Window menu listing the open ones.

### As built: menus that fit on a screen

Item has 120 lines, Song 61, Track 51 and View 45: on a laptop's screen Item scrolls for three screens, and the line looked for is lost among the ones that ask for numbers. The track header's right-click menu has 26 lines and the item's 23. They were sorted out with submenus. Pick a menu below: *Before* on the left, *Now* on the right, where a line ending in *›* opens its submenu under the pointer. Try a right click on an item in the mock too.

- **Submenus, one level deep.** A family of lines that share what they work on (an item's transients, a track's inputs and outputs, the monitors) goes under one line named after it, ending in *›*. No submenu holds a submenu, and none has more than 13 lines.
- **No menu has more than 25 lines at its top**, counting a submenu's line as one: File 15, Edit 16, Item 19, Editor 15, Track 25, Takes 13, Automation 5, Song 15, Transport 10, View 20.
- **What stays on top** is what is used most and what has a key: Split, Glue, Duplicate, Mute, Delete; Add track, the track's name, colour, gain and pan, mute, solo, arm; Add section and marker; Play, Record, Loop. A line with a key may still go into a submenu (the tools, Tab to the next transient): its key shows there.
- **A new menu, Editor**, between Item and Track, has what works inside the item the Editor shows: its notes, their velocity and controller events, the grid, the channel, the lanes under the notes, the drum map, and for audio the gain line and the sung notes. That is the second half of today's Item, which keeps what works on whole items in the timeline.
- **Inside a submenu a line loses the prefix its submenu names:** *Drum map: rename…* reads *Rename…* under *Drum map ›*, *Editor: next channel* reads *Next channel* under *Channel ›*. The palette keeps the whole title, where nothing else says it.
- **Two titles mended on the way:** *Editor grid: other tuplet……* has one *…* too many, and two lines read *Duplicate notes*; the one that asks where becomes *Duplicate notes to a place*, as items have it.
- **Right-click menus get the same submenus.** The item's goes from 23 lines to 14: *Gain and fades ›* (since 2026-12-23 *Gain ›*, *Fade in ›* and *Fade out ›*, `#fades`), *Transients ›* and *Stretch ›* hold the lines that ask for numbers. *Find this file…* stays where it is, between *Rename items…* and *Properties…*, while the file is offline. The track header's goes from 26 to 19: *Freeze* and *Unfreeze* become the one line *Freeze or unfreeze tracks*; *Lanes and automation ›*, *Presets ›* and *Edit groups ›* take nine lines. A strip's follows the header's, as built: *Rename* and *Colour* first, *Freeze or unfreeze tracks* one line, *Presets ›* a submenu, so it goes from 19 lines to 17. A take's (an item in a lane row) follows the item's: *Gain and fades ›* holds *Set item gain…* and the two fades, 10 lines (11 while the file is offline). The others (the ruler 15, an empty lane 17, a section 13) stay as they are: each line there is what that place is pressed for.
- **A submenu in a right-click menu** opens when the pointer rests on its line (150 ms) or presses it, or with → or ⏎ on it; it stands beside the line, at its top, on the left where the window ends on the right, and moves up to stay inside the window. Moving onto another line of the menu closes it; ← and Esc close it and leave the menu open; a second Esc closes the menu. A line in it runs as any line does. A greyed line in the menu bar's submenus is greyed as anywhere.
- The menu bar's submenus are the system's own, which behave as every Mac app's do.

**Decided here**

- The Editor's menu is always there, its lines greyed when nothing is open in the Editor, so the bar does not jump.

**Built** (`window::menus`; the look in `look::an_items_menu_opens_a_submenu_beside_it`)

- **The model:** `MenuItem::Sub { title, items }` in `menu.rs`; `MENUS` written as above, a group's entry either an id or a submenu of groups. The sets, the arrangements and the macros by name go at the end of their submenu (*Visibility sets ›*, *Arrangement ›*) and of Macros. The menu bar (`menubar.rs`) hangs a submenu as an `NSMenu` on its line. The rig asserts: every action and command is in exactly one place still, looking into submenus; no menu has more than 25 lines at its top and no submenu more than 13; no submenu is empty; no title in a menu ends in *……* and no two lines of one menu read the same.
- **The context menu** (`context.rs`): its lists take a submenu the same way; a line with one draws *›* where a key goes (`kit/menu.rs`, a row on the kit's sheet); the submenu is a second frame. The table of gestures has a place for a submenu's line (`MENU_SUB`): a press opens its submenu. The rig asserts: resting on *Transients ›* in an item's menu opens it with *Split items at transients*, and choosing that splits; → and ← open and close it; Esc closes the submenu and then the menu; a submenu by the window's right edge opens to the left and stays inside the window. Looked at: the item's menu with *Transients ›* open, in dark and light.
- The mock's state: a right click on an item in the mock shows the proposed menu; the plan above shows every menu.

- **One look for all that hangs** (2026-12-23, `kit/menu.rs`): menus, the fx and io lists, the input menu and the search under a window's name share a frame (`menu::frame`: the theme's `raise`, an edge in `line`, corners of 7), and the line under the pointer is `button`. Lines are 12 points, keys 11 mono and faint. A right-click menu is headed by what it is about (`MenuItem::Heading`, from `context_heading` in `context.rs`): the item's, the track's or the section's name, in small spaced capitals; the heading stays over the filter.

**In the code** (`crates/moody-ui/src/`)

- `menu.rs`: `MENUS`, the whole list as data; `IN_PLACE`, what is left out; `run_menu`. `menubar.rs`: the AppKit side and the key monitor. `commands.rs`, `moody-core/src/actions.rs`: the titles. `keymap.rs`: the keys.
