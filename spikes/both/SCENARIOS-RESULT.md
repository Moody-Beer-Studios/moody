# The scenarios in the third spike

`spikes/SCENARIOS.md`, G1 to G3 and V1 to V6, walked through `spikes/both`: a comp is an
item on the track, and inside it is a lane per take holding ordinary items that each say
whether they play (see `README.md`). Every step is a headless test in
`tests/scenarios.rs` that drives the window with a pointer and keys, asserts what plays,
and writes a picture to `target/tmp/scenarios/<scenario>/`.

- **Gestures**: a click, a double-click, a drag or a key is one. A tool key counts. Zoom
  and the time that passes while recording do not.
- **Bars**: "bars 5-6" is from bar 5 to bar 7, as in the lanes spike's walk.
- **Pieces**: audio items on the track, heard or not, inside comps or plain.
- Nothing was heard. Sound and feel need the running window and the owner.

## The three spikes side by side

Gestures per step, and a verdict, from `spikes/comps/SCENARIOS-RESULT.md` and
`spikes/lanes/SCENARIOS-RESULT.md`. The comps spike counts a zoom as a gesture and sets
locators with four gestures where the others drag once; that is the window, not the model.

| | comps (a comp holds takes and transitions) | lanes (no comp, one flag) | both (this one) |
|---|---|---|---|
| **G1** punches; back to the first | 4, 6 + 1, 5; back 1. Good: what it was made for | 4, 4 + 2, 3; back 1. Good; there and back exact | 4, 4 + 2, 3; back 1. Good; there and back exact; one item from the first punch |
| **G2** other locators; reach an attempt; move a takeover | 5, 5; reach 1 but the wrong extent and the wrong take fills, or 2; takeover 2 on two things, the obvious drag does nothing | 3, 3; reach 1, at the attempt's own length; takeover 1 | 3, 3; reach 1 (where the narrow punch played) or 1 with alt (its own length); takeover 1 |
| **G3** move all; copy bars 5-8; slip a punch | 1; 5, and the part ends as five items, some no longer comps; 3 | 2; 5, through a group that had to be made, 12 pieces become 23; 1 | 1; 3, the part stays one comp, nothing cut at the source, 12 pieces become 17; 2 |
| **V1** the session | 4, 4, 4, 8. Good: one comp that grows | 4, 3, 3, 6. Good; five lanes, no thing | 4, 3, 3, 6. Good: one comp that grows, a lane per take |
| **V2** audition; lines; a word; crossfade and a cut | audition impossible (switch and switch back); 2; 1; 3 | 3; 5; 1; 2. 21 pieces | 3; 4; 2; 2. 15 pieces |
| **V3** move a word; stretch a word | 5 + 1, and another take is heard in the gap, stored for good; 3, the edge is under its neighbour | 4; 2. A gap is silence; an unasked crossfade ahead; trim only on the lane | 4; 2. The same; the gap is filled by 1 click if wanted |
| **V4** levels; another attempt for a levelled, moved word | 9; 2. Level and timing stay behind; back restores | 7; 3. They stay behind; back does not restore the edges; 32 pieces | 7; 2. They stay behind (as the owner wants); back restores exactly; 20 pieces |
| **V5** move the verse; copy and change the copy; flatten | 1; 1 + 4; 2 but twelve items, not one | 5; 1 + 2; 3, one item | 1; 1 + 2; 2, one item |
| **V6** a word from elsewhere | not walked | not walked | 3; 2; 1. The copy has a lane of copies |
| **The whole** | a thing from the first overdub | not a thing until a range and `G` | a thing from the first overdub |
| **Inside** | transitions, a fill rule, stored fills, a repair pass | a flag; swipes cut every lane | a flag; a choice cuts two things |
| **A gap** | another take is heard in it | silence | silence; one click fills it |
| **There and back** | not after moving or trimming a take's piece | not after a swipe, not after V4 | yes, in every case the scenarios reach; one trace (see below) |
| **Hear a take without choosing** | cannot | solo a lane (which is not a take) | solo a take |
| **Copy a range** | cut in three by hand | range, group, alt-drag; cuts | range, alt-drag; cuts nothing at the source |
| **One item at the end** | no (one per stretch) | yes | yes |

---

## G1. Fix mistakes with punches

**1. Record bars 1-16.** 4 gestures (header, ruler, `R`, `R`). A plain item, "Take 1".

**2. Locators 5-6, punch on, record; again.** 4, then 2.
Seen: the item became a comp, "Comp, 2 takes", open, with a lane "Take 1" (cut at 5 and
7, dim between) and a lane "Take 2", lit. The second punch is a third lane; Take 2 dims.
It is still one item on the track (asserted).

**3. Locators 11-12, record.** 3. "Take 4" on a lane of its own: four lanes, each named
after its recording (asserted). One more row than the lanes spike, and a lane is a take.

**4. Play it.** Seen closed: Take 1 / Take 3 / Take 1 / Take 4 / Take 1 by name and
colour under "Comp, 4 takes". Take 2, which does not play, is not named (asserted).

**5. Back to the first attempt.** 1: double-click Take 2. And back again: the track is
exactly what it was (asserted on the whole track).

**Judgement.** As good as either spike, and the punches are inside one item from the
start. 4 recordings, 8 pieces: a recording has to cut what played, and the long take
stays in five.

## G2. Change the locators afterwards

**1. Locators 4.5-7.** 3. Seen: Take 5 from 4.5 to 8; the long take's dim piece under it
whole (the old cuts at 5 and 7 healed, asserted).

**2. Locators 5.25-5.75.** 3. Seen: Take 6 on its lane; Take 5 lit, dim, lit.

**3. What is heard, and what can be reached?** Every attempt is one double-click, and
there are two meanings of it:

- plain: the attempt plays **where the piece under the pointer played**. Double-click
  Take 2 under the narrow punch: Take 5 / Take 2 (5.25-6.75) / Take 5. Seen.
- alt: the attempt plays **over its own length**. Take 5 / Take 2 (5-7) / Take 5.
- alt-double-click the long take's dim piece: the long take plays 1-11, in one piece.

The comps spike had only the first and it surprised; the lanes spike had only the second.
Here both exist and nothing in the window says which a plain click will be. Each was
undone with cmd-Z and the track was what it had been (asserted).

**4. The newest attempt takes over earlier.** 1: drag the cut on the comp's row. The
silent piece of Take 5 follows. It stops at the half second of pre-roll the punch has
(asserted).

**Judgement.** Good. 6 recordings, 12 pieces, 6 lanes.

## G3. The part as a whole

**1. Everything one bar later.** 1 drag. Nothing inside the comp changed (asserted: the
comp's contents are equal).

**2. Copy bars 5-8 as they sound to bars 13-16.** 3: Range tool, drag over the comp,
alt-drag the range.
Seen: bars 13-16 show the four pieces of bars 5-8; the range still lies over bars 5-8.

- Nothing was cut where the range was (asserted: what plays there is as it was).
- The part is still one comp (asserted).
- The copies are what *sounds*, four pieces; the attempts beneath were not copied.
- Three of them landed on their own takes' lanes. The piece of the long take could not
  (the long take is there already) and went to a new lane, "Copies". Seen: one small
  piece alone on a seventh row.
- They landed like a recording: the long take and half of Take 4 (the fix at 11-12!) went
  dim under them. Same surprise as in the lanes spike: a copy onto material silences it.
- 12 pieces became 17 (lanes spike: 23).

**3. Slip a punch.** 2 (Select tool, ctrl-drag its piece on its lane, zoomed in). Only
tested: 5 ms later, edges unmoved.

**Judgement.** The best of the three for this scenario. The lane of copies is the wart.

---

## V1. The session

4 + 3 + 3 + 6 gestures.
Seen: one comp that grows to the left (bar 0.5) and to the right (bar 11) as takes
overhang it; five lanes named Take 1 to Take 5; the newest lit wherever it lies. 8 pieces.
Take 1 is whole and dim.

**5.** Closed: Take 2 / Take 3 / Take 5 / Take 3 under "Comp, 5 takes". Open: everything.
The ends nobody chose (Take 2 before bar 1, Take 3 after bar 9) play, as in both other
spikes. Here one drag of the comp's edge would hide them.

## V2. Choose

**1. Audition.** 1 click per take on its `S`, 1 to return. Seen: the button lit, the strip
says "solo: Take 2", the comp's row shows take 2 alone. The choice is untouched (asserted
on the whole track). Solo is of a take now, but Take 4 and Take 5 still only exist at
bars 5-6.

**2. A choice for each line.** 4 double-clicks, no tool change, on takes that are whole:
each plays where the piece under the pointer played, which is the line.
Seen: Take 2 | Take 1 | Take 2 | Take 4 | Take 1 | Take 3. 11 pieces (lanes spike: 15).
Take 3's silent pieces healed into one as its lines were taken away.
Luck, partly: it works because the session already cut the comp at the lines. Where the
piece that plays is longer than a line, a click takes all of it and a swipe is needed.

**3. One word from another attempt.** 2: Comp tool, swipe on Take 3 between the words.
Seen: Take 2 | Take 3 | Take 2. Take 1, which does not change there, is still one piece
from 3 to 7 (asserted). 15 pieces (lanes spike: 21).

**4. A crossfade, and a cut earlier.** 2. Seen: the X on the comp's row; the other cut a
tenth earlier, the silent piece of Take 2 following it.

## V3. Timing

**1. Move an early word later.** 4: Split tool, click on Take 2's lane between the words,
Select tool, cmd-drag. The word is found on its take's lane, not on the comp's row: the
row is the comp, and dragging there moves the comp.
Seen: the word 0.12 s later, under the double's. Behind it a gap, silent (asserted:
nothing is heard there). Ahead it overlaps the next piece: an X nobody asked for.

**2. Stretch a short word.** 2: trim its piece to the word, alt-drag the end. On a lane
an edge is always the piece's own. Seen: "Take 2 x1.66".

**3. The cuts.** As in the lanes spike: cuts come and go as pieces touch; the next line
did not move.

**And a gap filled on purpose.** 1: double-click Take 1 under the gap before bar 5.
Seen: a sliver of Take 1 on the row, exactly the gap wide (asserted). The click took the
gap's extent because "what plays there" was nothing.

## V4. Levels

**1. Cut the line into words; one down, one up.** 7, on Take 4's lane. Seen: "Take 4
-6.0 dB", "Take 4 +3.0 dB". 18 pieces: three cuts, in Take 4 only.

**2. Another attempt for the levelled, moved word.** 1 to move, 1 to choose (double-click
Take 5 under the word).
Level and timing: **Take 5's own**, 0 dB, where it was sung (asserted). The owner's
answer makes this right: the level is the piece's. The old piece lies silent with its
level and its move, untouched (asserted, field by field).
Take 5 plays exactly where the moved word played, so the tenth of a second the move left
behind is still silent. 1 more double-click on Take 5 in that gap fills it, and the two
stretches of Take 5 are one piece. Seen. 20 pieces (lanes spike: 32).

**Back.** 1 double-click on the old word. The track is exactly what it was before Take 5
was chosen: level, timing, edges, the gap (asserted on the whole track). The lanes spike
could not do this.

## V5. Afterwards

**1. The verse half a bar later.** 1 drag. Nothing inside changed (asserted).

**2. A second verse, one choice changed in it.** 1 (alt-drag), then 2 (double-click the
copy to open it, double-click Take 5 in it). Seen: two comps, both open, the same lanes;
Take 5 lit in the copy only. The original is equal to what it was (asserted).
The names beside the lanes are those of whichever comp is in focus; with two comps of the
same takes that does not show.

**3. One plain item.** 2: click the comp, `F`. Seen: "Flat 1", one item. It renders as the
comp did (asserted on the mixer's output).
`K` on the copy (2): what does not play is deleted; Take 4, of which nothing played, is
gone as a lane. Seen: four lanes, and the takes after the gap changed colour.

## V6. A word from elsewhere

**1. Split before and after a good word in an attempt that is not chosen.** 3: Split
tool, two clicks on Take 3's lane. Nothing heard changes (asserted). Later choices on
other takes do not heal these cuts.

**2. Copy it to the other place.** 2: Select tool, alt-drag the word from bar 5 to bar 7.
Seen: on the comp's row, "Take 3" at 7-7.5 where Take 1 played; a sixth lane, "Copies",
with the word on it, lit; the strip says "Comp, 5 takes and copies".

- The copy plays although the word it was copied from does not (asserted): a copy is
  heard where it lands.
- It could not go on Take 3's lane: Take 3 sang bar 7 too, and that is there. So "Copies".
- What it silenced (the start of Take 1's line) joined the silent piece of Take 1 before
  it: 3 pieces more in all, not 4.
- The original word is as it was (asserted).

**3. Turn the copy down.** 1: drag its level. Seen: "Take 3 -3.0 dB" on the lane and on
the comp's row; the original at 0 dB (asserted).
Closed, the row reads Take 4 | Take 3 -3.0 dB | Take 1: the copy is named after the take
it came from, and nothing says it is a copy.

**Judgement.** Three small steps, each an ordinary item gesture. The open question is the
lane.

---

## Where this model is still awkward

1. **Plain click or alt-click.** Two extents for "this take here", and the window does
   not say which is coming (G2.3).
2. **A click is as good as the cuts already there.** V2.2 was four clicks because the
   session had cut at the lines. On one long piece a click takes all of it.
3. **The lane of copies.** A range copy and a word copy both end there when their own
   take is in the way. It is a drawer, not a take.
4. **A copy onto material silences it** (G3.2 lost half of the fix at bars 11-12). That
   is "it is heard where it lands", and it is still a surprise.
5. **A recording cuts what played.** The long take is five pieces after three punches.
   Going back to the long take heals them; nothing else does.
6. **One trace.** To keep a crossfade through a change of choice, the new piece is given
   the reach of the old one, and keeps it when it goes silent again. What plays there and
   back is identical; that one silent piece is 50 ms longer than it was
   (`tests/model.rs`, `a_crossfade_at_a_cut_survives...`).
7. **The snap** (a quarter of a second) decides when the end of a choice means the edge
   beside it.
8. **Piece work needs the comp open**: closed, a word cannot be moved or levelled.
9. **A gap is silence, an overlap a crossfade** (V3.1), as in the lanes spike. Filling is
   one click; un-crossfading is trimming by hand.
10. **The ends nobody chose play** (V1.5).

## What could not be done

- Choose, audition or edit a piece with the comp closed.
- Glue two comps (not built).
- Move a range (only copy it).
- Drag a piece to another take's lane, or out of the comp.
- Record over two items and get one comp.
- Keep a word's level when changing its take (by the owner's decision).
- Hear any of it.

## Seen and only tested

Seen (19 of the 47 pictures opened, at least one per scenario): the whole window as the
spike opens, with the bar of tools and the status line; a comp closed and open; the title
strip with its triangle and its count of takes; lanes named after takes with solo buttons;
lit and dim pieces; cuts and one lit under the pointer; the crossfade X; the range band;
the lane of copies after a range copy and after a word copy; a soloed take; a gap and a
gap filled; a word moved and the way back from another take; two comps open side by side;
a flattened item; a cleaned-up comp; a comp with its own level and fade-out; a piece's
fades and levels named; the red band of a recording.

Rendered and asserted but not opened: the other 28 pictures, which are earlier steps of
states seen later, plus G2.4 (the cut moved) and G3.3 (the 5 ms slip), which no opened
picture shows. Only tested, with no picture: trimming a comp in and out, muting it,
splitting it, deleting takes until it collapses, alt-click split, `S`, undo. In the model
tests only, never through the window: slipping and stretching a comp, and recording into
a moved and stretched comp.

Neither: cursors, scrolling and zooming by gesture, playback, how anything feels.

## Questions the model leaves open

1. Which is the plain click: where the piece under the pointer plays, or the clicked
   piece's own length?
2. Where should a copy live when its own take is in the way: a lane of copies, on top of
   its own lane, or a lane of its own each time?
3. Should a copy (or a recording) onto material silence all of it, as now?
4. Should the comp be trimmed to what was chosen, so that stray ends do not play?
5. Is the reach given to keep a crossfade worth its trace, or should a crossfade simply
   shrink when the choice beside it changes?
6. Is glue needed?
7. Two comps of the same takes (a verse and its copy): should they share their take names
   and solo, or stay strangers as now?
