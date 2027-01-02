# Touch up a clip or a dropout

The design page's `#touchup`, decided 2027-01-02. It works on the marks of [takemarks.md](takemarks.md).

## What it does

- **A clipped peak**: the samples at full scale are solved for from the sound around them (a predictor of 100 samples by Burg's method, then
  least squares, a few rounds). None comes out under where it was cut off. A peak may pass full scale: the engine is in floating point, and
  the item's gain stays as it is.
- **A hole or a tap**: the sound before it is carried on and the sound after it carried back, crossfaded over the stretch.
- **How long**: 50 ms at most (`TOUCH_MOST`). Measured by taking stretches out of the docs' clips and filling them: the error is about 10 dB
  under the sound up to 30 ms, 5 to 9 dB at 50 ms, clearly worse at 80 ms. Clipped peaks come back within −80 dB when they went 2 dB over,
  −20 to −90 dB at 4 dB over.
- **The recorded file is never written.** The project says which places are touched up, and the sound is made from the recording each time it
  is opened. So *As recorded* gives the same samples back, also after the song was closed.
- **The flaw says so itself** (`Flaw::touched`, the version of the repair, 0 for none; a fifth value in its list). Undo, copies, templates and
  import carry it as they carry the marks. An older Moody reads the song without the touch-ups and plays it as recorded. A repair that
  sounds different is a next version, never a change of version 1.
- **A range without a mark** becomes a flaw of its own kind (`chosen`), touched up from the start. *As recorded* takes it away again. It works
  on the selected items, or on all that sound when none is selected.
- *Clear the marks* leaves what is touched up: taking marks off changes nothing that is heard.
- The tick is grey, the peak is the take's own colour, and the count in the status line leaves it out. From 6 points wide on, a dotted red
  line shows what was recorded.
- A frozen track is out of date once a place in it is touched up. A REAPER project written from a song has the recordings as they were.

## In the code

- The repair: `moody-dsp/src/mend.rs` (`unclip`, `fill`).
- What plays: `moody-engine/src/mend.rs` and `Media::mend`, which has each source sound as the project says. A mapped file is mapped once more
  with only the changed pages copied. Every version made stays while the song is open: stretched sound is remembered by where its source is in
  memory.
- The actions `item.touch_up`, `item.as_recorded`, `range.touch_up`: `moody-core/src/flaws.rs`.
- The list: `moody-draw/src/kit/trouble.rs` and `moody-ui/src/app/trouble.rs`; the marks: `moody-ui/src/timeline/marks.rs`.
- Tests: `mend::` in moody-engine (with the listening files in `target/tmp/listen/touch_up/`), `flaws::` in moody-core, `window::trouble::`
  in moody-ui.

## Still to find out

- How it sounds on a real guitar: for Beer's ears.
