# Let the last chorus be different

Decided as drawn on the design page, `#variations` (2026-12-28, issue #423). Mock part `window-layout/mock/51-variations.js`,
demos `vary`, `varybefore` and `varyplay`. It needs [linked copies](linked.md) first.

## The model

An entry of an arrangement plays a section's stretch of the timeline, so every time round is the same music by itself.
What differs once needs a place of its own, and a variation is a section:

- `Section::varies: Option<SectionId>`: the section it is a variation of. It lies after the end of the song, a bar's gap
  before it, with linked copies of every item over the section, and its automation, tempo, signatures and key copied.
- The entry names the variation in the section's place. Nothing else has to know: playing (`Arrangement::legs`),
  *Apply*, the audio render and the `.mid` export all go by sections, so they play the same by construction. A longer
  ending is time put into the variation.
- The other way, differences kept on the entry and laid over the section as it plays, would need a second truth in the
  engine's plan, freezing, the render and the `.mid`, and has no place for a longer ending.

**The end of the song** is before the first variation: the timeline as it lies stops there, and the render's *whole
project* leaves the variations out. A render of an arrangement plays them.

**What stays in step** is what linked items share, both ways. Items added to, moved in or taken out of the section
later, and automation, are each stretch's own.

## The actions

- `arrangement.make_variation` (an entry; with a count over 1 the last time round is taken off as an entry of its own). One undo step.
- `arrangement.revert_variation`: the entry plays the section again and joins an entry of it before it. A variation no
  entry of any arrangement plays goes with its time, in the same step.
- Deleting the section a variation is of leaves the variation as an ordinary section.

## In the window

- The Arrangement window's entry has a fork before its count; a varied one is dashed, says *variation* before its
  length, and has the arrow back in the fork's place.
- The Sections lane draws a variation dashed, its name, *variation* in the accent, then its place in the arrangement. A line down the lanes marks the end of the song.

## To build

- Tests: the variation of the last of two entries differs from the first in the engine's offline render, in the `.mid`
  and after *Apply*, and the three agree; a note changed in the section is changed in both; going back gives the
  arrangement and the timeline as they were; a longer variation makes the arrangement longer and the song not.
