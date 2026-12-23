# Settings, drops and notices

Builder details for the design page's `#rest` (The rest of what the window can show). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

23 · Settings, drops and notices

## The rest of what the window can show

One more window, a few ghosts, and no dialogs.

as built

- **Settings** (⌘,) is 920 × 620 in the middle of the window, or as much of that as the window has room for, over a scrim as the palette is. A column of places at the left: Appearance, Timeline, Playback, Recording, Plug-ins, Files, Audio, Keys, Project. Each place says under its heading where its values are kept (*Yours, in every project: kept in settings.toml*). Values are searched, changed, bound and reset in place. **Find by key** (as built 2026-12-08), a button at the right of Keys' heading, waits for a key: Keys then lists only what that key runs, in the timeline and in the editor, the button reads *Key T* with a cross after it that lists every key again, and the foot says *T is Open or close tracks* (or that it runs no action). Escape lets go of the key before it closes the window. A key is found by pressing it, as a search for a letter finds every title with that letter in it. The rows in the mock are examples of the settings the app has. *Appearance* has the headers' set, the strips' width and the list of layouts ([The model](model.md)).
- **Audio** is this machine's, kept in `settings.json`: the devices, then under *Rendering ahead* two lines (ARCHITECTURE §7). *Render ahead* is Off, 50, 100 or 200 ms (Moody's own on a real device is 200, the simulated device's Off): the tracks nothing live reaches are rendered that far ahead of the device, so that a small buffer has room for a big song, and an edit to their effects is heard that much later; a track armed, played or with an effect's window open plays live. *When playback stops* is *Stop at once* (the default: the tails of the effects rendered ahead are cut, as a hard stop) or *Let effects ring out* (every tail exact from what was heard, the stop heard up to the render-ahead time late). Both take effect from the next start, and are in the palette as `audio.render_ahead` and `audio.when_stopped`.
- **Files held over the window** show where they will land before they are dropped: an accent ghost for each item, with its file name, and for a file that makes a track, a ghost header and a washed row under the last track. Try *Dropping files* above. An empty project says *Drop audio files here*.
- **Dragging a header** shows a 2-point accent line where the track will go, indented to its depth, or lights a folder it would go into.
- **A rubber band** is an accent wash with a one-point border.
- **Values beside the pointer** while dragging: an item's gain, a stretch's ratio, an automation value, a note's pitch and place.
- **There are no snap guides:** snapping is felt, not drawn.
- **There are no toasts and no modal dialogs.** What an action did, and why one could not, goes to the status line (*only audio is stretched*; *Cut time works on a time range across all tracks: draw one with the Range tool (2)*). Saving is automatic. A project that cannot be written offers *Open a copy*.
- **The input menu** off a header's input is a plain list: *Input 1*, *Inputs 1–2 (stereo)*, or the MIDI ports, the current one in the accent.
- **The line under the pointer** is lit in the line's colour, its text as it was, in every menu, the palette and the lists (`kit/menu.rs`): quieter than the accent, easier on the eyes in a menu run down line by line.

### Freeze, in one button

livefreezingfrozenthawed, file lostrender in place

Header's freeze

The button is its own progress bar: it fills in the frost colour while a track freezes and in the accent while items render in place, and a click on it cancels. A frozen track whose file was lost is outlined in the record colour.

A folder freezes too (2026-12-15), with every track inside it: its button fills the same way, and the tracks inside then show a pale snowflake that names the folder and does nothing when pressed. What is rendered, what stays live and what is refused is in [the track header's details](strips.md), "Freeze on folders".

**Decided here**

- The mock still uses a toast for things it cannot act out. The app has none and this design adds none.

A choice's values are the panels' word buttons, side by side, the one in force lit in the accent (`kit::form::choice`); a group's heading is the menus' (`kit::menu::heading_at`).

**In the code**

- `crates/moody-ui/src/settingswindow.rs`: `WIDTH` 920, `HEIGHT` 620. `settings.rs`: every setting with its range and default (`pre_roll_bars` is 0 to 16, 2).
- Rendering ahead: `settingswindow.rs` `playback_lines`, `audio.rs` (the commands and their choices), `machine.rs` (`playback` in `settings.json`); the engine's `ahead::DEFAULT_MS` 200 and `StopMode`.
