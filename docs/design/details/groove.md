# A played groove on another part

Builder details for the design page's `#groove` (the timing and accents of a performance, put on other parts; issue #433).
Proposed 2026-12-29. The core's part is built; the window's waits for the decision. Mock states *Applying a groove*,
*Copying one*, *Timing only* and *As it was* (`window-layout/mock/57-groove.js`).

What was there before: *Quantize transients* moves hits to the nearest hit of a reference track, and *Align timing to track*
to a guide playing the same thing at the same time. Neither repeats a pattern elsewhere in the song, reaches MIDI notes, or
knows accents.

## How it works

- A groove is, for each line of an eighth or sixteenth grid over 1 to 4 bars: how far from the line it was played (beats, so it
  follows the tempo) and how much harder or softer than the mean of the performance (velocity).
- **Read** from the selected notes, else the selected items: notes as heard (muted ones left out), transients at the item's
  sensitivity. A hit's loudness is its loudest 50 ms in the first 100, as velocity by the scale of *Notes to MIDI*. Of several hits
  on a line the loudest counts. A line played more than once has the mean.
- **The length** found is the performance's own up to 4 bars; a longer one is averaged over 4. The grid found is eighths where every
  hit is within 0.2 beat of one and none has two, else sixteenths (so a shuffle is swung eighths).
- **A line that was not played** has what its place in the bar has in the other bars, then its place in the beat; else its push
  lies between its neighbours' and it has no accent.
- **Put on** the selected notes, else the selected items, the groove's first bar on the selection's first bar. A note within 0.24 of
  a step of a line, or within 1/16 beat of where the groove played it (a part that swings already), goes there; one between lines is
  moved by what lies between their pushes, so triplets and rolls keep their place.
- Notes on one line move together by the hardest of them: flams and strums stay. Their lengths stay; a note is cut short only
  where the same key is struck again. No note is moved out of its item.
- **Accents** go round each key's own mean on the lines, so a hat stays under a snare. At 100% they replace the part's own.
- **Audio** takes the timing alone, by warp markers, as quantize does. Accents alone on audio are refused, saying so. A reversed item is left out.

## In the code

- `crates/moody-core/src/groove.rs`: `Session::groove` (reads the selection), `Groove::of`, `Groove::moves`, `apply` (on a `Txn`),
  `Asked` (bars, step), `Strength` (timing, accents). Constants at its top.
- `moody-core/tests/it/groove.rs`.

## To build

- Actions `groove.copy` and `groove.apply` (timing, accents, bars, grid) in the registry and the menus; `groove.apply` locked to edit
  groups (`groups::LOCKS`, `Sel`), so that the mics of a kit move by one map, with a test of that. `apply` already goes by units.
- The copied hits are kept by the session beside `note_clip`, not the groove alone: *Repeats* and *Grid* read them again. Copying notes does not
  empty it.
- The window *Apply groove* (360 wide, a task window as *Notes to MIDI…*): the picture, the two sliders (the kit's), *Repeats*, *Grid*,
  *Hear it as it was*, *Cancel*, *Apply*. While it is open the change is `Session::preview`; *Apply* commits it, *Cancel* and Escape take it back.
- The rig should assert: the notes move while a slider is dragged; Cancel leaves the project and undo as they were; Apply is one step;
  *Hear it as it was* plays the old notes and Apply after it still applies.
- A listening case: a shaker's groove on a stretched loop. The user docs: a section in `midi.html`, a line in `editing.html`.
