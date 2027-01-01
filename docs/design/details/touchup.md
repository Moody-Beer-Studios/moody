# Touch up a clip or a dropout

The design page's `#touchup`, a proposal of 2027-01-01: nothing is built. It works on the marks of [takemarks.md](takemarks.md).

## To build, once decided

Mock `touchup`, `touchuppeak`, `touchuphole`, `touchuprange`, `touchupdone`.

- **The repair** replaces a stretch of samples with an estimate from the samples on both sides, one channel at a time. A candidate without a
  new dependency: fit a linear predictor to what is around the stretch and solve for the missing samples (Janssen's interpolation). For a
  clipped peak the samples must also lie at or beyond the level it was cut off at.
- **How long** a stretch can be is to be measured, on recordings with known gaps: take out a stretch, fill it, compare. The page says a few
  hundredths of a second. What is longer says *too long* and has no button.
- **A peak may pass full scale**: the engine is in floating point, and the item's gain stays as it is.
- **The recorded file is never changed.** The repaired stretches are kept beside it, with their place and source, so *As recorded* takes one
  away at any time, also after the song was closed. Trimmed, split and copied takes use the same source, so they have it too.
- **A flaw stays a flaw**, with whether it is touched up: a grey tick, its peak in the take's colour, not in the status line's count.
- **Touch up the range** does the same for a short range without a mark. It gets a mark, already touched up.
- *Touch up all* is one undo step; so is each place.
- The rig should assert: a button for what can be touched up and none for a gap in the playback; *As recorded* gives the same samples back;
  the grey tick. The engine's listening pack gets a clipped string and a hole, before and after.

## Still to find out

- How it sounds on a real guitar: for Beer's ears.
