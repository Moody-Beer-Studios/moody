# The scenarios, played through the comps spike

`spikes/SCENARIOS.md`, step by step, through the window of this spike: pointer and keys
only, in `tests/scenarios.rs` (`cargo test --test scenarios`). Every step asserts what
plays and writes a picture to `target/tmp/scenarios/<guitar|vocals>/<nn>-<step>.png`, and
`steps.txt` beside the pictures lists the gestures of each step and what plays after it.

A gesture is one click, one drag or one key. A zoom counts as one. Bars are the scenario's
(the spike's ruler counts from a two-bar count-in, so "bar 0.5" exists).

The model, in one line: a comp is an item that holds takes (rows of ordinary items) and
transitions ("from here, this take"); where the chosen take has no audio, the take beside
the gap fills it.

Pictures I opened and looked at are marked **(seen)**; the others were rendered and their
state asserted, not looked at.

## Guitar

### G1. Fix mistakes with punches

| Step | Gestures | What it took | What plays after |
|---|---|---|---|
| 1. Record bars 1–16 | 4 | ruler at 1, shift-R, ruler at 17, shift-R | `rec 1-17`, a plain item |
| 2a. Locators 5–6, punch, record | 6 | ruler, `[`, ruler, `]`, `P`, `R` | `Take 1 1-5, Take 2 5-7, Take 1 7-17` |
| 2b. Again | 1 | `R` | `Take 1, Take 3 5-7, Take 1` |
| 3. Locators 11–12, record | 5 | ruler, `[`, ruler, `]`, `R` | `… Take 4 11-13 …` |
| 4. Play it | 0 | (Space) | long take, last punch at 5–6, fix at 11–12 |
| 5. Back to the first attempt at 5–6 | 1 | double-click Take 2 in its row | `Take 1, Take 2 5-7, Take 1, Take 4, Take 1` |

- **Went well.** This is the case the model was made for. The first punch turns the plain
  item into a comp whose Take 1 is the long take, untouched; every punch is one more row;
  the comp opens and shows them; going back is one double click, because the punch's two
  bars are exactly a stretch between two transitions.
- **Read off the window:** yes. Closed, the comp names the take of every stretch; open,
  the rows show each attempt where it was played, lit where it plays.
- **Surprise:** none of note. The comp is called "rec", after the first recording.

### G2. Change the locators afterwards

| Step | Gestures | What it took | What plays after |
|---|---|---|---|
| 1. Locators 4.5–7, record | 5 | as before | `Take 1 1-4.5, Take 5 4.5-8, Take 1 8-…` |
| 2. Locators 5.25–5.75, record | 5 | as before | `… Take 5 4.5-5.25, Take 6 5.25-5.75, Take 5 5.75-8 …` **(seen)** |
| 3a. Reach an earlier attempt: double-click Take 3 | 1 | | `… Take 6 5.25-5.75, Take 3 5.75-7, Take 1 7-11 …` |
| 3b. Or: swipe along Take 3 from 5 to 7 | 2 | `4`, drag | `… Take 5 4.5-5, Take 3 5-7, Take 5 7-8 …` |
| 4a. Newest attempt takes over earlier: drag its transition from 5.25 to 5 | 1 | | nothing heard changes **(seen)** |
| 4b. Then pull the left edge of Take 6's item out to 5 | 1 | | `… Take 5 4.5-5, Take 6 5-5.75 …` |

- **Went well.** A wider or a narrower punch is the same thing as any punch: a take chosen
  over the locators. Nothing has to be said about how it relates to the earlier ones.
- **What the wider punch touched besides itself:** the choice at 5–6. Take 2 and Take 3
  are still rows with their audio, but nothing in the comp says any more that one of them
  was the pick there. "Which was my favourite before I recorded over it" is lost.
- **Awkward (3a).** A double click switches *the stretch under the pointer*, and after
  the narrow punch the stretch under Take 3's second bar is what is left of Take 5's
  (5.75–8), not Take 3's own two bars. So Take 3 comes back from 5.75, not from 5; and
  where Take 3 ends (7) it is not Take 5 that carries on but **Take 1, the long take**,
  because a gap at the end of a stretch is filled by the take chosen *after* it. That is
  the rule working as specified and it is not what anyone would expect here: Take 5 was
  playing at 7–8 a moment ago. The swipe (3b) does the right thing but needs the other
  tool.
- **Awkward (4).** Dragging the transition earlier is the obvious gesture and does
  nothing audible: the punch has no audio before 5.25, so Take 5 fills the gap and a fill
  point appears where Take 6 really starts. One has to know to pull the *item's* edge out
  as well. (That this works at all is because the simulated recording keeps the source
  from before the punch-in. An application would have to record pre-roll.) Two gestures
  on two different things for one intention.
- **Read off the window:** the three-way cut at 5–5.75 is readable when open **(seen)**;
  closed, Take 6's stretch is too narrow for its name.

### G3. The part as a whole

| Step | Gestures | What it took | What plays after |
|---|---|---|---|
| 1. Everything one bar later | 1 | drag the comp by its body | all of it, one bar later |
| 2. Copy bars 5–8 to 13–16 | 5 | `2`, click at 5, click at 9, `1`, alt-drag the piece | bars 13–17 play what 5–9 play **(seen)** |
| 3. Slip one punch 10 ms | 3 | double-click to open, zoom, ctrl-cmd-drag | Take 4's audio 10 ms earlier, its edges and the transitions where they were **(seen)** |

- **Went well (1).** One drag, and the test asserts that nothing inside the comp changed:
  only its start. All six attempts travel with it. This is the strongest point of the
  model.
- **Went well (3).** Slip is slip: the item's edges and every transition stay, the audio
  moves under them, the long take is untouched.
- **Awkward (2).** There is no "copy this range": the comp has to be cut in three first.
  And the cuts have side effects:
  - The pieces that hold nothing but the long take (2–5 and 17–18) **stop being comps**:
    one take is a plain item. Correct by the rule, but the part is now two plain items and
    three comps on one row, and the take rows are gone for those pieces.
  - The comp that was open **closed**, because the piece that kept its identity is one of
    those that became plain.
  - The copy landed on the comp from 9 to 18 and cut it in two around itself.
  - To undo the cutting afterwards the pieces have to be glued one by one, and the plain
    ones do not glue to the comps at all (refused).
- **Awkward (3).** After step 2 the punch at 12 lives in the third of five items; one has
  to find it and open that one. "A few milliseconds" needs a zoom first: the drag is in
  points.

## Vocals

### V1. The session

| Step | Gestures | What plays after |
|---|---|---|
| 1. Verse, bars 1–8 | 4 | `rec 1-9` |
| 2. Again from 0.5 to 8 | 4 | `Take 2 0.5-9` |
| 3. A third from 3 to 10 | 4 | `Take 2 0.5-3, Take 3 3-11` |
| 4. Bars 5–6 twice | 8 | `Take 2 0.5-3, Take 3 3-5, Take 5 5-7, Take 3 7-11` **(seen)** |

- **Went well.** Recordings that start and end anywhere need no rule of their own. The
  comp grows to the left (bar 0.5) and to the right (bar 11) as takes overhang it; each
  take is a row with its audio where it was sung; the newest is heard wherever it is.
- **Read off the window:** yes, and this picture is the best argument for the model: five
  rows, each attempt where it was sung, lit where it is heard, the result on top.
- **Surprise:** after step 2, Take 1 is heard nowhere. It is still there as a row.
- **Not shown:** which take is *newest* at a place, other than by its number.

### V2. Choose

| Step | Gestures | What it took | What plays after |
|---|---|---|---|
| 1. Hear each attempt of line 1–2 alone | 2 + 2 | `4`, click Take 1; click Take 2, click Take 1 | the comp is changed each time |
| 2. A take for each line | 2 | swipe Take 2 over 3–5, click Take 4 | `Take 1 1-3, Take 2 3-5, Take 4 5-7, Take 3 7-11` |
| 3. One word from another take | 1 | cmd-swipe along Take 3 over the word | `… Take 2 3-3.7, Take 3 3.7-4.1, Take 2 4.1-5 …` |
| 4. A crossfade on one cut, the other earlier | 3 | `1`, alt-drag, drag | as asked; no audio moved |

- **Could not be done (1).** There is no way to *hear* a take without *choosing* it. The
  spike can only switch the stretch, listen, switch back. Mute is the wrong way round (it
  silences in place). An audition (solo one row) is missing from the model's vocabulary,
  not just from the spike.
- **Went well (2, 3, 4).** One gesture per decision. A click on a take chooses it for the
  line because the lines happen to be stretches already; a word is a swipe; a cut is a
  transition, dragged or alt-dragged, and the test asserts no item changed.
- **Surprise (1).** Take 1 is chosen from bar 0.5 but starts at bar 1. The half bar
  before it is filled by Take 2, which is chosen nowhere by then (the last resort of the
  fill rule). Harmless here, but nothing chose it.
- **Tools.** Choosing wants the Comp tool, cuts want the Select tool: two tool changes in
  four steps.

### V3. Timing

| Step | Gestures | What it took | What plays after |
|---|---|---|---|
| 1a. Cut the word out of its take | 5 | zoom, `2`, click, click, `1` | unchanged |
| 1b. Move it 60 ms later | 1 | cmd-drag | `Take 4 5-5.375, **Take 2 5.375-5.425**, Take 4 5.4-7` **(seen)** |
| 2. Stretch it 80 ms longer | 3 | `3`, cmd-drag in its right half, `1` | the same stretches |
| 3. The cuts and the neighbours | – | – | neighbours and transitions as they were, plus two new transitions |

- **Bad (1b).** The word moves and its neighbours do not, as asked. But the 60 ms it left
  behind is a gap in Take 4's stretch, and a gap is filled: **for those 60 ms another
  take is heard** (Take 2, chosen before this stretch). A singer's breath or the tail of
  a different performance, where silence, or Take 4's own room, was wanted. And since the
  drag ended, that is two stored transitions in the comp that nobody asked for; moving
  the word back does not remove them.
  The model has no way to say "this take, and nothing where it has nothing". The fill
  rule was chosen so that trimming never opens a hole; here a hole is exactly what is
  meant.
- **Awkward (1a).** A word is not an object until it is cut out: two cuts before the
  move, and from then on the take is three items.
- **Awkward (2).** The moved word overlaps the next piece of its own take, and its right
  edge lies under that piece: alt-drag on the edge takes hold of the *neighbour's* left
  edge. Only the Stretch tool, dragged inside the word, reaches it. The overlap itself
  becomes a crossfade between two pieces of one take, which is right.
- **Went well (3).** The existing cuts did not move, and the neighbouring words are
  untouched, to the sample.
- **The double** on the other track is only something to look at: nothing snaps to it.

### V4. Levels

| Step | Gestures | What it took | What plays after |
|---|---|---|---|
| 1. Line into words; one down, one up | 9 | `2`, click, click, `1`; click, `-`, `-`; click, `=` | the same takes, two words levelled |
| 2. Another take for a word that was levelled and moved | 2 (+2 to level it first) | `4`, cmd-swipe along Take 5 over the word | Take 5's word **at Take 5's level, speed and time** **(seen)** |

- **Went well (1).** A level is a property of a piece of a take, and a piece is an item:
  nothing new. (The spike needed keys for it: a word is too narrow for the gain handle.)
- **The answer to "what happens to its level and timing" (2): they stay behind.** The
  level, the move and the stretch belong to Take 4's piece. Choosing Take 5 for that word
  plays Take 5's audio as Take 5 has it: full level, unmoved, unstretched. The work is
  not lost (choose Take 4 again and it is back) but it does not carry over, and there is
  no way to make it. In this model "the word at bar 5.4" is not a thing that has a level;
  only "Take 4's piece" is.
- **Awkward (2).** A double click on Take 5 would have switched the stretch the word is
  in, which by now runs from the moved word to the end of the line. Only a swipe over
  exactly the word does it, and it has to be aimed by eye (cmd, no snap).

### V5. Afterwards

| Step | Gestures | What it took | What plays after |
|---|---|---|---|
| 1. The verse half a bar later | 1 (+ zoom, tool) | drag the comp | everything, half a bar later |
| 2a. Copy to bars 17–24 | 1 | alt-drag the comp | the same again from 17 |
| 2b. One choice changed in the copy | 4 | `T`, `4`, click Take 2 in the copy, `1` | the copy differs; the original is equal to what it was |
| 3. One plain item | 2 | click, `F` | **twelve** plain items **(seen)** |

- **Went well (1, 2).** A comp is an item: one drag moves it with everything in it, one
  alt-drag copies it with all takes and transitions, and the copy is independent (the
  test compares the original before and after, whole). This and G3.1 are where the model
  pays for itself.
- **Bad (3).** Flatten gives one plain item *per stretch*, overlapping where they
  crossfade: twelve items for this verse, named after their takes. It is "no comp any
  more", not "one item". One item would need a render, which the spike does not have.
- **Surprise (2b).** Opening the copy closes the original (one open comp per track), so
  the two cannot be compared side by side.

## What the model leaves open

- **A punch over a comp versus over a plain item.** No difference to the user, which is
  the point. But the first punch renames the world: the plain item becomes "Take 1" inside
  a comp called after it.
- **Wider or narrower locators than the last time.** No special case. What is lost is
  the earlier *choice* under the new punch, never the audio.
- **Recordings that start and end at different places.** The comp grows. But what is
  chosen before a take's first audio is whatever the fill rule finds (V2.1), and a take
  that starts early drags the comp's edge with it for good.
- **Reaching an earlier attempt.** A double click chooses for "the stretch under the
  pointer", which is the *current* cutting, not the attempt's own extent. After a few
  punches the two differ, and what fills the rest is the take *after* (G2.3a). Should a
  double click choose the attempt for as far as its own audio goes instead?
- **A word levelled and moved, then another take chosen.** Level and timing stay with the
  old take's piece. If they should belong to the *place in the comp*, the model needs
  something it does not have: an object for the stretch (which rounds one to four all
  argued away), or levels and offsets on transitions.
- **A hole on purpose.** Moving a word inside a stretch lets another take in (V3.1). The
  model needs a way to say "silence here": an empty region in a take that still counts as
  audio, or a switch on the stretch. Mute does not do it (a muted piece is silent *where
  it is*, and the gap is where it is not).
- **Fills stored at the end of a drag.** Asked for, built, and in V3.1 it is what makes
  the stray sliver permanent. There-and-back is not the identity (see the README).
- **Copying a comp and changing a choice in the copy.** Works, cleanly. Open: should the
  copy know it is a copy (to offer "same takes, other choices" without doubling the
  rows when glued)? Today glue puts takes of the same file on one row.
- **Copying a range.** Only by cutting the comp first, and cutting collapses the pieces
  with one take into plain items (G3.2). A range copy that does not cut, or a rule that a
  piece of a comp stays a comp, would be needed.
- **Audition.** Missing entirely.
- **One item at the end.** Flatten is not it.

## Against "what to judge"

- **Gestures per step, and whether the next is obvious.** Recording and choosing whole
  stretches: one each, obvious. Anything about a *word* (cut it out, move, stretch,
  level, re-choose): three to nine, and the obvious gesture is wrong twice (G2.4 the
  transition drag that changes nothing; V3.2 the edge under an overlap).
- **Heard, read off the window without opening anything.** Mostly: the closed comp names
  every stretch that is wide enough. Narrow stretches (a word, a 60 ms sliver) are lines
  without names.
- **What an edit touches besides the thing edited.** A punch: the choice under it. A
  move of a piece: the choice around the gap it leaves (stored). A split of the comp:
  which pieces are still comps. Everything else: nothing, and the tests assert it.
- **There and back.** Moving or copying a comp: yes. Switching a stretch and back: yes.
  Moving a transition and back: yes. Trimming or moving a take's piece and back: **no**,
  since this round (the fills it left are stored). Splitting and gluing: only when no
  piece collapsed to a plain item.
- **What cannot be done at all.** Hear a take without choosing it. Copy a time range.
  Keep a word's level and timing when choosing another take for it. Leave a hole on
  purpose. End with one item.
