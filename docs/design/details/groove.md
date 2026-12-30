# A played groove on another part

Builder details for the design page's `#groove` (the timing and accents of a performance, put on other parts; issue #433).
Decided and built 2026-12-29. Mock states *Applying a groove*, *Copying one*, *Timing only*, *As it was* and *On a recording*
(`window-layout/mock/57-groove.js`).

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
- **Audio** takes the timing by warp markers, as quantize does. A reversed item is left out.
- **Accents on audio** only with `audio` (off unless asked; without it, accents alone on audio are refused). A hit's change is its
  line's accent as dB, by the scale of *Notes to MIDI* (0.3 dB a velocity), added to the item's gain line from the hit until the next one, with
  the line's 10 ms ramp before it (half the way between two hits closer than 20 ms). What is drawn in the line stays under it. The accents are added, not put in place
  of the recording's own as on notes: a recording's kick and hat cannot be told apart, and evening them out would spoil the balance.
  So applying twice adds twice. The mics of a group get the same change, so their balance stays.
- **A trial**: while the window is open the change is on the part, seen and heard, and is no step yet. Unlike a drag's preview it is taken back by
  whatever else is done, so nothing is built on it, and the window puts it on again. It is not saved, and the undo list does not show it.

## The window

*Apply groove*, 360 wide, a window as *Notes to MIDI…* has (inside the main one, at the right, where the system gives none):

- *From … to …*, and a picture of 118: above, a round of the groove as it is read; below, the same bars of the part as it is heard now, each hit
  as high as it is hard. Under it the reason when there is nothing to put on.
- *Timing* and *Accents*, the kit's parameter rows: dragged across the row's width, `⇧` ten times finer, a double click for 100%, Escape puts a drag back.
- *Accents on the recording too*, only when an item it goes on is audio.
- *Repeats*: the lengths that go into the bars found. *Grid*: 1/8 and 1/16.
- *Hear it as it was*, *Cancel*, *Apply*. Any other choice, and a drag, puts the groove on again. *Apply* with nothing to change says why and stays open.
- What it goes on is what was selected when it was opened. Copying another groove while it is open puts that one on. It closes when the part is gone, or the
  notes it was opened on were changed.

## In the code

- `crates/moody-core/src/groove.rs`: the actions `groove.copy` and `groove.apply` (timing, accents, audio, bars, grid), `Copied` (the hits, kept in
  `Session::groove_clip` beside the clipboard), `Session::plays`, `Groove::of`, `Groove::moves`, `apply`, `accented` (the gain line). Constants at its top.
- `Session::stand`, `take_down`, `keep_standing` (`session.rs`): the trial.
- `crates/moody-ui/src/groovewindow.rs` (`groove.open`): the window, its sizes at the top.
- Tests: `moody-core/tests/it/groove.rs`, `moody-ui/tests/it/window/groove.rs`; to listen, `moody-engine/tests/it/listen.rs` (`a_groove_on_a_loop…`).
