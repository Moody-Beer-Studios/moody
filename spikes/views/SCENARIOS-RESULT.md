# The scenarios in the fourth spike

`spikes/SCENARIOS.md`, G1 to G3 and V1 to V6, walked through `spikes/views`: a comp is a
view on some takes, a take is a view on a recording, and a recording is cut at the edges of
what it crosses (see `README.md`). Then three walks of this spike's own: X1 (a long
recording across a comp, a gap and a plain item), X2 (a comp's edge dragged outward, and a
choice in what it revealed) and X3 (a recording through a crossfade). Every step is a
headless test in `tests/scenarios.rs` that drives the window with a pointer and keys,
asserts what plays, and writes a picture to `target/tmp/scenarios/<scenario>/`.

- **Gestures**: a click, a double-click, a drag or a key is one. A tool key counts. Zoom
  and the time that passes while recording do not.
- **Bars**: "bars 5-6" is from bar 5 to bar 7.
- **Pieces**: audio items on the track, heard or not, inside comps or plain.
- Nothing was heard. Sound and feel need the running window and the owner.

## The four spikes side by side

The columns for `comps`, `lanes` and `both` are those of `spikes/both/SCENARIOS-RESULT.md`,
which took them from the other two result files. The comps spike counts a zoom as a
gesture and sets locators with four gestures where the others drag once.

| | comps | lanes | both | views (this one) |
|---|---|---|---|---|
| **G1** punches; back to the first | 4, 6 + 1, 5; back 1. Good | 4, 4 + 2, 3; back 1. Good | 4, 4 + 2, 3; back 1. Good; one item from the first punch | 4, 4 + 2, 3; back 1. The same as both in every respect |
| **G2** other locators; reach an attempt; move a takeover | 5, 5; reach 1 but wrong extent, or 2; takeover 2, the obvious drag does nothing | 3, 3; reach 1; takeover 1 | 3, 3; reach 1 or 1 with alt; takeover 1 | 3, 3; reach 1 or 1 with alt; takeover 1. The same |
| **G3** move all; copy bars 5-8; slip a punch | 1; 5, ends as five items; 3 | 2; 5, 12 pieces become 23; 1 | 1; 3, one comp, 12 become 17; 2 | 1; 3, one comp, 12 become 17; 2. The same |
| **V1** the session | 4, 4, 4, 8. One comp that grows | 4, 3, 3, 6. Five lanes, no thing | 4, 3, 3, 6. One comp that grows | 4, 3, 3, 6. **Three things**: the comp where the verse was first sung, and the two ends that ran over as plain items beside it. 10 pieces (both: 8) |
| **V2** audition; lines; a word; crossfade and a cut | audition impossible; 2; 1; 3 | 3; 5; 1; 2. 21 pieces | 3; 4; 2; 2. 15 pieces | 3; 4; 2; 2. 15 pieces. The same inside; solo does not silence the ends beside the comp |
| **V3** move a word; stretch a word | 5 + 1, another take heard in the gap; 3 | 4; 2 | 4; 2; gap filled by 1 | 4; 2; gap filled by 1. The same |
| **V4** levels; another attempt for a levelled, moved word | 9; 2. Back restores | 7; 3. Back does not restore; 32 pieces | 7; 2. Back restores exactly; 20 pieces | 7; 2. Back restores exactly; 20 pieces |
| **V5** move the verse; copy and change the copy; flatten | 1; 1 + 4; 2 but twelve items | 5; 1 + 2; 3 | 1; 1 + 2; 2, one item | **5 + 1** (the ends have to go first); 1 + 2; 2, one item |
| **V6** a word from elsewhere | not walked | not walked | 3; 2; 1. A lane of copies | 3; 2; 1. A lane of copies. The same |
| **A recording past the end of what is there** | the comp grows | a longer lane | the comp grows | cut at the edge: a plain item beside the comp |
| **A recording across two items** | not handled | lanes do not care | joins the first, which then overlaps the second: unsolved | a take in each, and in every gap an item of its own (X1: 3 gestures, as any recording) |
| **A recording into a crossfade** | not handled | not handled | not handled | ends in it: the item fading out only; starts in it: the item fading in only; through it: both (X3) |
| **More of a take than the comp shows** | no | the lane is all there is | trim out, as far as the takes lie | drag the edge: 1. What played at the edge plays on (X2) |
| **See what a take holds outside the comp** | no | yes, it is all one lane | no | yes, dimmed, while the comp is open |
| **The whole as one thing** | from the first overdub | not until a range and `G` | from the first overdub | from the first overdub *inside the first take's edges*; beyond them, after `G` (2 gestures) |
| **The same bar, the same choices?** | yes | yes | yes | no: each comp has its own takes and choices of a recording they share |

Read bluntly: **inside a comp this spike is `both`**, gesture for gesture. Everything that
differs is at the edges. It solves what `both` left unsolved (a recording across two
items) and makes a comp's extent something the player decides rather than something the
longest take decided. It pays with the chaotic session: V1 is three things, V5 costs five
gestures more, and a recording can be split over views that then know nothing of each
other.

---

## G1. Fix mistakes with punches

**1. Record bars 1-16.** 4 (header, ruler, `R`, `R`). A plain item, "Take 1".

**2. Locators 5-6, punch on, record; again.** 4, then 2. The item became a comp of the
whole long take (not of bars 5-6 only): a recording inside a plain item makes all of it a
comp. Asserted, not looked at in this spike: a lane "Take 1" cut at 5 and 7, a lane per punch.

**3. Locators 11-12, record.** 3. Four lanes, each named after its recording (asserted).

**4. Play it.** Closed: Take 1 / Take 3 / Take 1 / Take 4 / Take 1 by name and colour
under "Comp, 4 takes" (asserted on the text drawn). The colours are the recordings', not
the lanes' positions.

**5. Back to the first attempt.** 1. And back again: the track is exactly what it was
(asserted).

**Judgement.** Identical to `both`. Nothing here crosses an edge. 8 pieces.

## G2. Change the locators afterwards

**1.** 3. **2.** 3. **3.** Reach an earlier attempt: 1 double-click (where the narrow punch
played) or 1 alt-double-click (over its own length); the long take whole: 1 alt-double-
click. Each undone with cmd-Z (asserted). **4.** 1 drag of the cut; it stops at the half
second the punch was recorded before its punch-in (asserted).

Seen (`g2/02`): six lanes, Take 5 lit, dim, lit around Take 6; Take 1's lane goes on dimmed
for its half second beyond both ends of the comp.

**Judgement.** Identical to `both`. 12 pieces, 6 lanes.

## G3. The part as a whole

**1.** 1 drag; nothing inside changed (asserted). **2.** 3 (Range tool, drag, alt-drag):
four pieces copied into the comp, nothing cut where they came from, one lands on "Copies",
12 pieces become 17. **3.** 2 (Select tool, ctrl-drag), 5 ms; only tested.

**Judgement.** Identical to `both`.

---

## V1. The session

4 + 3 + 3 + 6 gestures, as in `both`. What is there afterwards is not as in `both`:

- **Take 2 from bar 0.5** was cut at bar 1, where the first take starts. Bars 1-9 are a
  comp of two takes; the half bar before it is a plain item "Take 2" beside it (asserted).
- **Take 3 from bar 3 to 11** was cut at bar 9. Its two bars after the verse are a plain
  item "Take 3" beside the comp.
- The two redone lines are takes of the comp.

Seen (`session/02`, `v1/05`): three things on the row. "Take 2" before bar 1 is so narrow
that its name reads "Take". Open, the lanes of Take 2 and Take 3 go on dimmed under the
two items beside the comp, in the same colours: that is how the window says they are the
same recording. 10 pieces (both: 8).

**5. What is heard, and does the window show what there is?** Take 2 (0.5-1) / Take 2 /
Take 3 / Take 5 / Take 3 / Take 3 (9-11). The ends nobody chose play, as in every spike.
Here they are separate items: click, `Del` removes one (2 gestures), and the recording is
still in the comp's reach if it is wanted after all (one drag of the edge).

**Surprise.** The comp's extent is the *first* take's extent, an accident of what was sung
first. Had the first take been the short one, the verse would have been a comp of one line
and plain items around it.

## V2. Choose

**1. Audition.** 1 click per take on its `S`, 1 to return. The comp's row shows that take
alone. The two items beside the comp go on playing while a take is soloed: solo is the
comp's.

**2. A choice for each line.** 4 double-clicks. Take 2 | Take 1 | Take 2 | Take 4 | Take 1
| Take 3, the first and the last being the items beside the comp. 11 pieces.

**3. One word from another attempt.** 2 (Comp tool, swipe). Take 1, which does not change
there, is not cut (asserted). 15 pieces.

**4. A crossfade, and a cut earlier.** 2.

**Judgement.** As `both`.

## V3. Timing

**1.** 4 (Split tool, click, Select tool, cmd-drag). A gap behind the word, silent; an
overlap ahead, an X nobody asked for. **2.** 2 (trim, alt-drag): "Take 2 x1.66".
**3.** The next line did not move. **A gap filled on purpose:** 1 double-click on Take 1
under it.

**Judgement.** As `both`.

## V4. Levels

**1.** 7. "Take 4 -6.0 dB", "Take 4 +3.0 dB". 18 pieces. **2.** 1 to move, 1 to choose
Take 5 under the word: Take 5 has its own level and timing; the old piece lies silent with
its level and its move (asserted field by field). 1 more to fill the tenth of a second.
**Back:** 1; the track is exactly what it was (asserted).

**Judgement.** As `both`.

## V5. Afterwards

**1. The verse half a bar later.** **5 + 1.** The verse is the comp, and the comp cannot
simply move: two bars of Take 3 lie right behind it and would be crossfaded into, and
Take 2's half bar would stay behind. So first: Select tool, click the item before, `Del`,
click the item after, `Del`. Then 1 drag; nothing inside changed (asserted). The other
way, cmd-A and a drag (2), moves all three and keeps the ends playing.
In `both` this was 1.

**2. A second verse, one choice changed.** 1 (alt-drag), then 2: a double-click on the
copy opens it *and closes the first verse* (one comp per track, asserted), a double-click
on Take 5 changes the choice in the copy only (asserted).
Seen (`v5/04`): the copy open, the first verse closed. Beyond the copy's edges Take 2 and
Take 3 go on dimmed, although the items that held those ends were deleted: the recordings
are still there, and the copy can be dragged out over them.

**3. One plain item.** 2 (click, `F`); renders as the comp did (asserted on the mixer's
output). `K` on the copy: 2.

**Judgement.** Worse than `both` by the five gestures of step 1, and better in one way:
with one comp open per track the names beside the lanes are never those of the wrong comp.

## V6. A word from elsewhere

**1.** 3 (Split tool, two clicks on Take 3's lane); nothing heard changes. **2.** 2 (Select
tool, alt-drag): the copy plays at bar 7 although its original does not; it lands on
"Copies". **3.** 1: "Take 3 -3.0 dB", the original at 0 dB.

Seen (`v6/02`): the copy in Take 3's colour on the lane of copies. A first render showed a
dimmed continuation of the copy beyond the comp's edge, which was nonsense (a copy is not
where its recording was made); the lane of copies has none now.

**Judgement.** As `both`. The view idea suggests the copy is simply a second view of
Take 3 and could have a lane named "Take 3"; not built.

---

## X1. A long recording across a comp, a gap and a plain item

Set up: a comp of two takes at bars 1-4, nothing at 5-6, a plain item at 7-8.

**1. Record from bar 3 to bar 10.** 3, as any recording.
The row afterwards (asserted): `[Take 1 Take 3 Take 4]` 1-5, `Take 4` 5-7,
`[Take 2 Take 4]` 7-9, `Take 4` 9-10. Heard: Take 3 to bar 3, then Take 4 to the end.
Seen (`x1/02`): four things in a row, Take 4 in one colour through all of them. The first
comp is open; its Take 4 lane goes on dimmed from bar 5 to past bar 10, under the three
other things. The note says "Recorded across edges ... G glues them into one."
A double-click and a drag on the dimmed part do nothing (asserted); the status line says
to drag the comp's edge.

**2. The other comp.** 1 double-click on it: it opens, the first closes (asserted).
Seen (`x1/03`): two lanes, Take 2 and Take 4; Take 4 dimmed to the left back to bar 3 and
to the right to bar 10.

**3. All of it as one thing.** 2 (cmd-A, `G`). One comp, bars 1-10, four lanes; Take 4 is
one piece from 3 to 10 on one lane (asserted); what is heard did not change (asserted).
Seen (`x1/04`).

**Or:** the end that ran over is not wanted: click, `Del` (2).

**Surprised.** How much one recording makes: one press of `R` left four items and turned a
plain item into a comp. It reads well only because of the colour. Without glue the take
can be made to disagree with itself: slip it in one comp and not the next.
**Could not be done.** Choose, across the gap, "Take 4 from 3 to 10" as one thing before
gluing. Record across and have it come out as one comp without `G`.

## X2. A comp's edge dragged outward, and a choice in what it revealed

Set up: three recordings, 1-9, 5-13 and 7-13, give two comps side by side:
`[Take 1 Take 2 Take 3]` 1-9 and `[Take 2 Take 3]` 9-13.
Seen (`x2/01`): the first comp open; Take 2 and Take 3 go on dimmed under the second.

**1. The first comp's right edge two bars out, pushing the other's.** 1 ctrl-drag.
One grew, one shrank (asserted). Take 3, which played at the edge, plays on to bar 11;
Take 2 came along silent to bar 11; Take 1 came as far as it was recorded, half a second
(asserted). The comp that shrank lost nothing (asserted equal).
Seen (`x2/02`).

**2. Choose in what was revealed.** 2 (Comp tool, swipe along Take 2 from 9 to 11).
Seen (`x2/03`): Take 1 | Take 2 | Take 3 | Take 2 in the first comp, then the second
comp's Take 3. A double-click would have taken Take 2 from bar 7, where the piece that
plays starts; alt-double-click likewise.

**3. And back.** 2 (Select tool, drag the edge in to 9): a gap from 9 to 11, because an
edge inward only cuts off (asserted). 1 ctrl-drag of the second comp's left edge out to 9:
it plays what it played at the start (asserted on what is heard and on its contents).
Seen (`x2/05`): the first comp's lanes still hold the choice made in step 2 beyond bar 9,
dimmed like everything else out there.

**Surprised.** Twice. The revealed part offers the first comp's takes only: had a fourth
take been recorded over bars 9-13 alone, it would be in the second comp and not here, in
the same bars. And "back" is two different gestures on two different comps.
**Could not be done.** Tell from the dimmed part which piece is chosen out there. Pull the
neighbour's take into this comp.

## X3. A recording through a crossfade

Set up: two takes side by side, the second moved half a bar earlier (1 drag): they overlap
from bar 4.5 to 5. Seen (`x3/01`): an X over the overlap on the row.

**Record from bar 3 to bar 7.** 3. Both items are comps now and lie as they lay (asserted):
`[Take 1 Take 3]` 1-5 and `[Take 2 Take 3]` 4.5-8.5. Take 3 is 3-5 in the first and 4.5-7
in the second: each view covers the crossfade. In the model tests: in the overlap Take 3
is heard twice at the same place of the recording, at equal power, so it sounds as itself.
Seen (`x3/02`, and the close-up): the X still over 4.5-5, Take 3 on both sides of it in
one colour. The first comp is open; its lanes run at full brightness to its edge at bar 5,
through the overlap, and Take 3 goes on dimmed after it. The second comp's strip lies over
the end of the first's.
Opened the other comp (1 double-click, `x3/03`): its lanes start at 4.5; Take 3 dimmed
before it back to bar 3.

Only in the model tests: a recording that ends inside the crossfade lands in the first
item and leaves the second untouched; one that starts inside it lands in the second only;
one wholly inside it lands in the second.

**Surprised.** Nothing on the lanes shows the fade: the open comp looks as if its takes
play at full level to its edge.

---

## Where this model is awkward

1. **A sloppy session is several things** (V1), and the comp's extent is whatever was
   recorded first.
2. **The verse cannot move without tidying its surroundings first** (V5.1).
3. **Views of one recording are strangers.** Different takes to choose from in the same
   bars (X2), and nothing keeps their timing together.
4. **One recording, many items** (X1): four from one `R`.
5. **Two gestures for an edge** (drag: overlap; ctrl-drag: push), and "back" means the
   other comp's edge.
6. **Dimmed is dimmed**: chosen or not, there or deleted, in place or moved, all look the
   same beyond the edges.
7. **Glue is manual** and drops what lay beyond the joined edges.
8. Everything that is awkward inside a comp in `both` is awkward here.

## What could not be done

- Choose, audition or edit with the comp closed, or beyond its edges.
- Have a recording across several items come out as one comp without `G`.
- Glue two comps that crossfade.
- Bring a neighbour's take into a comp.
- Link two views of a recording.
- Hear any of it.

## Seen and only tested

Seen (pictures opened, 17 of 67): the whole window as the spike opens, with a comp open on
each of two tracks, the bar of tools with `G glue`, and the status line (`session/02`); a
closed session with the two ends beside the comp (`v1/05`); the guitar comp after six
recordings (`g2/02`); two crossfaded items and two comps side by side before anything was done to them (`x3/01`, `x2/01`); a second verse open and the first closed (`v5/04`); a copied word on
the lane of copies, before and after its dimmed continuation was removed (`v6/02`); X1
steps 1, 2 and 3; X2 steps 1, 2 and the way back; X3 after the recording, with the other
comp open, a close-up of the crossfade, and a comp open on each track (`x3/04`). In them:
the dimmed lanes beyond the edges, one colour per recording across comps and plain items,
the X over a crossfade of two comps, the pushed edge, the glued comp.

Rendered and asserted but not opened: the other 50 pictures. Most are steps that are
`both`'s, unchanged inside a comp (all of G1 and G3, V2, V3, V4), plus `x1/01`, `x1/05`,
`x2/04`, the second crossfade close-up and the real-take pictures.

Only tested, with no picture: the three ways a recording meets a crossfade short of
passing through; a plain neighbour pushed away; an edge dragged over a neighbour without
ctrl; split and glue; glue of a moved comp; the 50 ms rule; a comp trimmed in and out;
`Beyond` in the status line.

Neither: cursors, scrolling and zooming by gesture, playback, real recording through a
device, how anything feels.

## Questions the model leaves open

See `README.md`, "Questions for the owner". The one that decides between this spike and
`both`: is the comp's extent something the player sets (this spike, at the price of items
beside it and views that are strangers), or the extent of everything recorded there
(`both`, at the price of comps that grow over their neighbours)?
