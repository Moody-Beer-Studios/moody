# Several songs open

Builder details for the design page's `#projects` (a window per song, items copied between them, one window with the sound; issue
#432). Decided as drawn and built 2026-12-29. Mock part
`window-layout/mock/61-projects.js`, demos `projects`, `projpaste`, `projplay`, `projrec` and `projopen`.

## How it works

- **A window is a process.** Undo, the selection, the zoom, saving, the lock and the journal are each its own without a line of
  code, and a crash takes one song. A window that opens a song which is open already asks that one to come to the front.
- **The clipboard is a file** beside `settings.json`, as another process reads it. The latest copy counts, whichever window made it.
- **One window has the sound**: the device, the inputs and the controllers go together. The windows agree through a folder.

## In the code

- **Items copied**: `moody-core/src/clip.rs`. `ItemClip::of` takes the chosen items, `write` and `read` are the file, `paste` puts
  them in: one undo step, which selects what it pasted.
  - Places are in beats after the first item as well as in seconds. What is musical starts on its beat, one with an absolute
    timebase after its seconds; notes keep all their beats, their fades going with the length; a recording keeps its speed.
  - The first track copied goes to the highest selected track, the next to those shown below it. Tracks between that held nothing
    copied leave no gap. A folder, a click's track and a frozen one are passed over; where there are too few, a new
    track has the name of the one it came from. With none selected they go to the tracks they came from, or in another song to
    new ones.
  - A take that does not play goes to a lane free under what does; what comes to lie over something lands as a move does.
  - Click regions are not copied. A linked copy and a part that follows a track come across as what they hold now.
- **The recordings**: `moody_core::bring` puts a file in `audio/` as a hard link, or a copy on another disk; *Import tracks…* uses it
  too. A sound that the song has (the same hash, its file there) is used as it is. One that cannot be brought refuses the whole
  paste, and what was brought for it goes again. Undo leaves the file, for a redo, as with a recording.
- **Who has the sound**: `moody-core/src/sound.rs`, a `Window` per process. `wants(Front | Play | Record)` answers `Yes`, `Soon` (the
  other was asked, and lets go after closing its device) or `No` with the song that has it and what it does. The one that has it
  looks at `asked`, stops, closes the device and calls `let_go`; `doing` says it plays or records, before it does.
  - A crash is known by a lock the system holds on a file per window, not by a process number.
  - `join` fails on the page on the web, which has one window.
- **`settings.json`** (`moody-ui/src/machine.rs`): a Moody writes only what it changed over what is there, so that two keep each
  other's recent songs, devices and measurements.
- **The window** (`moody-ui/src/songs.rs`, state `Songs`): the folder is `windows/` beside `settings.json`, with `sound.json` (who has
  the sound, which windows are open with which folders, who is asked to the front), a file per window and `clipboard.json`.
  - *New window*, `window.new`: `Options::new_window`, which `moody/src/main.rs` gives: this binary again, on a Mac with `open -n` so
    that it has a place in the Dock; `--new-window` starts with a new idea whatever the settings start with. It opens `GRAB_H` lower
    and to the right for every window there is (`windowplace.rs`).
  - A song that is open is gone to by `open_project`, `window.new` and a start with its path (that start then closes again). The other
    window asks the system for the front; on a Mac this one hands it over (`moody_plugins::hand_front_to`).
  - `tick_songs`, once a frame, looks at the folder every 0.2 s and as soon as another window wrote there: a thread watches while others
    are open, as a window behind ticks once a second. `sound_for` is asked before playing, recording, a pad's recording and the
    measurement; its `then` runs once the other has let go. An idle window that does not answer within 1 s loses the sound.
  - `Engine::give_up` closes the output, the input, the microphone and the MIDI ports, `take_up` has them back.
  - ⌘C and ⌘V stay `range.copy` and `range.paste` in the keymap; `copies_items` makes them `item.copy` and `item.paste` where there is no
    range, or where items were copied last. Copied time stays in its song and takes the file away. The file goes when Moody starts alone.
  - The chip is `BarLayout::sound`, right of the centre so that the transport stays where it is; its text gives way with the
    arrangement's. The status line says *in another window* where the output's name is.
- **Moody itself**: windows open together write one log (`moody-log`, `begin`); an update goes in once the last window has closed.
- Tests: `moody-core/tests/it/clip.rs`, `sound.rs` (one with a second process that is killed in a take), `machine.rs`'s own,
  `moody-ui/tests/it/window/songs.rs` (two rigs that share a folder).

## Not tried

- Two windows on a Mac and on Windows with a real interface, the sound going across while you switch.
- On Wayland an app may not bring its own window to the front: the system marks it instead. ⌘` stays within one song's windows.
