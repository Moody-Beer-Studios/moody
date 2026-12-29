# Several songs open

Builder details for the design page's `#projects` (a window per song, items copied between them, one window with the sound; issue
#432). Proposed 2026-12-29. The core has the copying and who has the sound; the windows wait for the decision. Mock part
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
    copied leave no gap. A folder, a click's track and a frozen one are passed over; where there are too few, and with none
    selected, a new track has the name of the one it came from.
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
- Tests: `moody-core/tests/it/clip.rs`, `sound.rs` (one with a second process that is killed in a take), `machine.rs`'s own.

## To build

- *New window* (⇧⌘N) and ⌘Enter in *Open recent*: start Moody again with the song. On macOS a second process of the app has an icon
  of its own; try whether ⌘` can go between them.
- Coming to the front: the window that has the song's lock is told through its door (`window.json`).
- ⌘C with no time range and ⌘V: `ItemClip`, the project's folder made first where a recording comes (`ensure_store`), the audio and
  the waveforms loaded as after an import. ⌘C with a range or notes takes the file away, as one clipboard holds one thing. Notes of
  the Editor need a line in the file as well.
- The sound: ask on focus, on play and on record; look at `asked` a few times a second while another window is open; close the device
  and the MIDI ports, then `let_go`. The chip in the window bar while another song plays or records, and a click on it.
- An update waits until the last window has closed.
- The rig should assert: a copy in one rig pastes in another; ⌘C with a range copies time as before; with the sound elsewhere, Play
  asks and Record in a take is refused with the song's name; the chip is there and goes.
- By hand: two windows on a Mac with a real interface, the sound going across while you switch.
