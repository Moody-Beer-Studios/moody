# Play live from a setlist

Builder details for the design page's `#setlist` (a show across projects: the list, the songs prepared, the stage view, one
pedal; issue #425). Proposed 2026-12-29. The file, the preparing and `moody setlist` are built; the window's part waits for
the decision. Mock states *On stage* `setstage`, *The last bars of a section* `setlast`, *Between two songs* `setwait`, *The
setlist* `setlist`, *A project is gone* `setgone` (`window-layout/mock/62-setlist.js`).

## Why prepared files

| | Prepared files | The projects, live |
|---|---|---|
| The next song | There at once: all songs are one project | Has to load its plug-ins, seconds to a minute, or all are held in memory |
| What can fail on stage | A disk | Every plug-in of every song, its licence, its state |
| A changed song | Prepared again before the show | As it is |
| Another computer | The setlist and its folder | Every plug-in installed there too |
| Playing through Moody's plug-ins | Not in the show | Works |

A song that needs a live instrument could later keep that one track live beside its prepared files.

## How it works

- `NAME.moodyset` is JSON: the bars counted in, and for each song its project (from the setlist's folder when it lies in it,
  else in full), its name, the arrangement, a note, and what comes after (wait, on, or after some seconds).
- `NAME prepared/<song id>/` beside it holds what was prepared: `prepared.json` and a float WAV for the main outputs and for each
  track with outputs of its own. MIDI for ports is in the JSON. The folder is replaced once all is written; until then the old one plays.
- A song is always prepared with two bars counted in. The show starts in them where its own count-in asks, so neither the
  order nor the count-in needs anything prepared again. A program that lay before that point is sent at the start.
- *Changed* is a hash of the project without what does not sound (armed, monitoring, freezing, the other arrangements,
  how much history is kept). The journal is read too, in memory: what was not saved counts.
- *Gone*: the project is not where it was, nor a folder of its name beside the setlist. It plays if it was prepared.
- The show is one project: each song on tracks of its own ("Night Bus · Music"), starting on a bar, with its tempo, signatures and
  sections. Each run of songs, from one that waits to the next, is an arrangement ("1 Night Bus") and stops after its last. That
  is the small version that can be played with today's Moody: `moody setlist Friday --project Show`.
- After *on*, the next song starts on the beat and is not counted in; the tail of the one before rings over it.

## Limits

- Headphone mixes (`#cues`) are not in a prepared song.
- A song that misses a plug-in or a recording is not prepared; `--anyway` does it without.
- Not tried: a real show, a real pedal, an interface with more than two outputs.

## In the code

- `moody-model/src/setlist.rs`: `Setlist`, `Prepared` (`at`: the part, the bars left in it and the beat), `Show::lay`, `Show::run`,
  `Show::song_at`. `moody-core/src/setlist.rs`: `SetFile` (`standing`, `take_in`, `show`, `write_show`), `key`.
- `moody-plugins/src/setlist.rs`: `prepare_song`, through the render `moody render` does. `moody/src/setlist.rs`: the command.
- `moody-model/tests/it/setlist.rs`; `moody/tests/setlist.rs` prepares two songs as a user would and plays the show on
  the simulated device with four outputs.

## To build

- The Setlist window: add, drag to reorder, the line between two songs, the note, *Prepare* as a job, what is changed or gone.
- The stage view: `Prepared::at` from the engine's position less `Placed::origin`; the song and `Show::run` for what comes next.
  The show's project is given to the engine in the document's place, and a run as its route (`Engine::set_route`), as `#practice` will.
- Actions `show.go`, `show.stop` (twice within a moment), `show.next`, `show.previous`, for keys and for footswitches (`#midiactions`).
  Go does nothing while a song plays.
- Loading: all files of the show are ready before it can go on stage; one that does not load is said there.
- The rig should assert: go starts the named song at its count-in; a second go changes nothing; the end of a run waits with
  the next song named; stop needs two; the last bar names the next part; a song without a copy keeps the show from starting until
  it is found or left out; the open project, its undo and its selection are as they were afterwards.
- The user docs: `mixing.html#setlist` tells the terminal way until then.
