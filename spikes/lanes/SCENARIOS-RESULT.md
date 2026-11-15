# The scenarios in the lanes model

`spikes/SCENARIOS.md`, walked through `spikes/lanes` (no comp; lanes of ordinary items,
each of which plays or does not; see `README.md`). Every step is a headless test in
`tests/scenarios.rs` that drives the window with a pointer and keys, asserts what plays,
and writes a picture to `target/tmp/scenarios/<scenario>/`. I opened the pictures; what I
saw is under each step.

Reading the numbers:

- **Gestures**: a click, a double-click, a drag or a key is one. Switching tool is a key
  and is counted. Zooming and the time that passes while recording are not.
- **Bars**: "bars 5-6" is from bar 5 to bar 7. I read the locators of G2 the same way:
  "4.5-7" is 4.5 to 8, "5.25-5.75" is 5.25 to 6.75.
- **Pieces**: items on the track, heard or not. It is this model's cost, so it is counted.
- Nothing was heard. Sound and feel need the running window and the owner.

## Summary

| | gestures | pieces after | verdict |
|---|---|---|---|
| G1 punches, and back to the first | 4 + 4 + 2 + 3, back: 1 | 8 (4 recordings) | good |
| G2 other locators, move a takeover | 3 + 3, reach: 1 each, move: 1 | 12 (6 recordings) | good, with a limit |
| G3 move all, copy a stretch, slip | 2, 5, 1 | 23 | move good; copy works but leaves debris |
| V1 chaotic session | 4 + 3 + 3 + 6 | 8 (5 recordings) | good, with two surprises |
| V2 choose lines, a word, crossfade | audition 3, lines 5, word 1, fades 2 | 21 | quick, and the lanes fill with cuts |
| V3 move a word, stretch a word | 4, 2 | 22 | works; gaps and an unasked crossfade |
| V4 levels, then another attempt | 7, then 1 + 2 | up to 32 | level and timing are lost: the model's weak spot |
| V5 move, copy, flatten the verse | 5, 1 + 2, 3 | 21, 42, 22 | works through a group that is only a handle |

---

## G1. Fix mistakes with punches

**1. Record bars 1-16.** 4 gestures: click the header, click the ruler, `R`, `R`.
Seen: one item "Take 1" on the row and the same on Lane 1. 1 piece.

**2. Locators 5-6, punch on, record; again.** First punch 4 gestures (drag in the ruler,
`P`, click the ruler before the punch, `R`; it stops at the right locator). Second punch
2 (ruler, `R`).
Seen: the long take cut at 5 and 7, its middle dim; "Take 2" on Lane 2, lit. After the
second punch "Take 3" on a new Lane 3, lit, and Take 2 dim. On the row: Take 1, Take 3,
Take 1, each in its lane's colour.
Surprise: none. The long take is now three pieces, and stays that way.

**3. Locators 11-12, record.** 3 gestures.
Seen: "Take 4" lands on Lane 2 beside the first punch, because that lane is free there.
So a lane is not a take: Lane 2 holds two unrelated recordings, in one colour.

**4. Play it.** Read off the closed track (`L`): Take 1 / Take 3 / Take 1 / Take 4 /
Take 1, by name and colour, and "3 lanes" in the header says there is more beneath.
Asserted from the drawn text: Take 2, which does not play, is not named on the closed
track.

**5. Back to the first attempt.** 1 gesture: double-click Take 2 in its lane. The lanes
must be open for it.
Seen: Take 2 lit, Take 3 dim, the row shows Take 2.
There and back: double-click Take 3 again and the pieces are exactly what they were, ids
included (asserted).

**Judgement.** This is the model at its best. Each punch is one obvious thing, where it
was recorded, as long as it was recorded, and one click brings it back. 4 recordings are
8 pieces.

## G2. Change the locators afterwards

**1. Locators 4.5-7, record.** 3 gestures.
Seen: "Take 5" on a new Lane 4 from 4.5 to 8. The long take is cut at 4.5 and 8 instead
of at 5 and 7: its dim piece now runs whole from 4.5 to 8, because the old cuts at 5 and
7 said nothing any more and healed. The first punches lie dim and whole on their lanes.

**2. Locators 5.25-5.75, record.** 3 gestures.
Seen: "Take 6" on Lane 5. Take 5 is in three pieces: lit, dim under Take 6, lit. On the
row: Take 1, Take 5, Take 6, Take 5, Take 1, ...

**3. What is heard, and what can still be reached?** Heard at 4.5-8: the wide punch with
the narrow one in its middle. Reached: every earlier attempt is one double-click on its
piece, and it comes back **at its own length, whatever was recorded since**:

- Double-click Take 2: it plays 5-7, and the wide punch still plays 4.5-5 and 7-8 around
  it. Seen. Is that wanted? It is what "the first punch" was, but nobody ever heard that
  combination before.
- Double-click the long take's dim piece: the long take plays 1-11 in one piece again; all
  its cuts are gone (asserted). Seen.

**4. The newest attempt takes over a little earlier.** 1 gesture: drag the bright line
between Take 5 and Take 6 on the row.
Seen: the cut at 5.0 instead of 5.25; Take 5's dim piece under Take 6 followed it.
**Limit**: it stops there. A punch has half a second of recording before its punch-in
(the spike's pre-roll) and not a frame more; a quarter of a bar was exactly that
(asserted that a further drag does nothing). In the comps spike the limit is the same
recording; here it is felt sooner because every punch is its own short item.

**Judgement.** Good. Nothing had to be decided when the locators changed; each recording
cut what played and nothing else. 6 recordings, 12 pieces, 5 lanes for 16 bars of guitar.

## G3. The part as a whole

**1. Everything one bar later.** 2 gestures: cmd-A, drag any piece.
Seen: all 12 pieces outlined, all one bar later, heard and unheard alike (asserted per
item). No comp needed. It works because the track holds nothing but this part.

**2. Copy bars 5-8 as they sound to bars 13-16.** 5 gestures: Range tool, drag over the
row, `G`, Select tool, alt-drag the strip.
Seen: a strip "Comp 1" over 5-9 and "Comp 1 copy" over 13-17; bars 13-16 show the same
four pieces as bars 5-8 (asserted: same sources at the same source times).
What it left behind:

- The range cut the long take at bar 5: one more piece, for good.
- The copy took **everything** in the range, unheard attempts included (8 pieces), not
  "as it sounds". A copy of only what sounds is not built; it would be a selection of the
  lit pieces, which the closed row gives, plus a cut at each end.
- The copy landed like a recording: what played at 13-16 (the long take, and half of
  Take 4, the fix!) was cut and went dim. Take 4 now plays only its first half. Right by
  the rule, and a surprise in the picture.
- The long take's dim piece in the copy found Lane 1 taken and went to a new Lane 6, on
  its own.
- 12 pieces became 23.

**3. Slip a punch a few milliseconds.** 1 gesture, zoomed in: ctrl-drag the body.
Asserted: the edges stay, the audio is 5 ms later. Not visible in a picture at any sane
zoom; only tested. Works only within the half second of pre-roll each side.

**Judgement.** Moving all is trivial. Copying a stretch works but shows the model's
character: a stretch is not a thing until a range and `G` make it one, and making it one
cuts.

---

## V1. The session

**1-4.** 4 + 3 + 3 + 6 gestures (ruler, `R`, `R` per recording, plus the header once).
Seen after each: the newest recording lit over its whole length, on a new lane; what
played under it cut at its ends and dim. After step 4: five lanes; the row shows
Take 2 (0.5-3), Take 3 (3-5), Take 5 (5-7), Take 3 (7-11). 8 pieces from 5 recordings.
Take 1 was never cut: it stopped playing altogether when Take 2 covered it, and a
recording cuts only what played.

**5. What is heard, and does the window show what there is?** Closed: the four pieces by
name and colour, "5 lanes". Open: yes, everything is there, each recording where it was
made, dim where it does not play.
Surprises:

- **The leftovers at the ends play.** Take 2's half bar before bar 1 and Take 3's two bars
  after bar 9 are heard, because the newest recording plays wherever it lies and nothing
  later covered them. Correct, and a singer's breath or chatter before the verse would be
  in the comp until someone silences it (select, `M`).
- Lane = "first free lane", so Take 4 and Take 5 each got a lane though they are one line
  long. Five lanes of height for a verse.

## V2. Choose

**1. Hear each attempt of the first line.** 1 click per attempt (the `S` in the lane's
header), 1 more to return to the comp: 3 for two attempts.
Seen: the soloed lane's `S` lit, the header says "solo: Lane 2", and the row shows that
lane's pieces instead of the comp. The choice is untouched (asserted).
Awkward: solo is per lane, not per line. Lanes 4 and 5 hold only bars 5-6, so soloing
them to hear "the line at bars 1-2" plays nothing. Lanes are not takes.

**2. A choice for each line.** 5 gestures: Comp tool, three swipes and a click (the
line at 5-6 already has a piece of exactly that length on Lanes 4 and 5, so a click does).
Seen: the row reads Take 2 | Take 1 | Take 2 | Take 4 | Take 1 | Take 3; every lane is
cut at 1, 3, 5, 7, 9. 8 pieces became 15.
Surprises:

- The leftovers again: the row starts with half a bar of Take 2 and ends with two bars of
  Take 3 that nobody chose.
- After the swipes, switching a line is a click on any lane's piece. That is Cubase's
  good part and it is real.

**3. One word from another attempt.** 1 gesture: a swipe on Take 3's lane from 3.5 to 4
(between the words; snap to the beat puts it in the silence).
Seen: Take 2 | Take 3 | Take 2 inside the line. Every lane cut at 3.5 and 4: 15 pieces
became 21, for one word.

**4. A crossfade on one cut, another cut earlier.** 2 gestures: alt-drag one cut, drag
the other (cmd for no snap).
Seen: an X over the first cut, a tenth of a second wide; the other cut a tenth earlier,
with the dim pieces on Lanes 1 and 3 following it (asserted).
Underneath: the crossfade is the two pieces overlapping. Nothing is stored for it.

**Judgement.** Fast: 8 gestures from raw session to a comp with a word swapped. The price
is on the lanes: 21 pieces, most of them dim fragments that exist only because some other
lane changes at that bar.

## V3. Timing

**1. Move an early word later, without disturbing its neighbours.** 4 gestures: Split
tool, click between the third and fourth word, Select tool, cmd-drag the word.
Seen: the word 0.12 s later, lined up with the double beneath. The pieces beside it are
untouched (asserted, field by field). But what is *heard* around it changed:

- a gap of 0.12 s behind it, visible as bare track. Nothing comes up from the lanes
  beneath; in this model a gap is silence;
- it now overlaps the next piece by 0.12 s, and an overlap is a crossfade: an X appeared
  that nobody asked for, as long as the move.

Here both fall in the silence between words. On legato material both would be heard.

**2. Stretch a word so that it ends with the double.** 2 gestures: trim the piece to the
word, then alt-drag its end.
Seen: "Take 2 x1.66" named on the piece; it ends near the double's word; a gap up to
bar 5.
Awkward: on the row, that right edge is not the piece's edge but **the cut** with the next
line, and dragging it would pull the next line's piece back. To trim one piece alone I
had to go to its lane. I knew; a user finds out.

**3. The cuts and the neighbours.** The cut before the moved word is gone (there is a gap
instead), the one after it is now a crossfade, the cut at bar 5 is gone (gap). The next
line did not move (asserted). Cuts here are not things: they come and go as pieces touch.

## V4. Levels

**1. Cut the line into words, one down, one up.** 7 gestures: Split tool, 3 clicks,
Select tool, 2 drags of the gain handle.
Seen: "Take 4 -6.0 dB" and "Take 4 +3.0 dB" named on the pieces, waveforms smaller and
larger, on the row and on the lane. Only Take 4 was cut; the Split tool cuts one piece.

**2. Another attempt for a word that was levelled and moved.** Move: 1 gesture. Choose:
2 (Comp tool, swipe Take 5 over the word).
What happens to its level and timing: **both are lost.** Take 5's piece plays at 0 dB
and where it was sung (asserted). The -6 dB and the move stay with the old piece, which
lies dim on Lane 4.

- This is the model being honest: level and timing are properties of an item, and the new
  choice is another item. There is no place to keep "this word, 6 dB down" apart from the
  attempt.
- One thing *was* carried over, by accident of a rule: the moved word reached a tenth
  into the next word, the model took that for a crossfade's overhang, and the new piece
  inherited it. So the new word overlaps the next by a tenth, and has an X.
- The swipe cut all five lanes at 5.5 and 6: 24 pieces became 32.

Back: 1 click on the old piece. Its level and the place of its audio come back with it
(asserted), but not its edges: it comes back from 5.5 to 6.05, having taken over what the
other piece covered. **There and back is not what was there.**

**Judgement.** The worst scenario for this model. Everything works and the answer to
"what happens to its level and timing" is "they belonged to the other one".

## V5. Afterwards

**1. Move the whole comped verse half a bar later.** 5 gestures: Range tool, drag over
the verse, `G`, Select tool, drag the strip. (cmd-A and a drag, 2 gestures, while the
verse is alone on the track.)
Seen: a strip "Comp 1" over the verse; all 21 pieces outlined and half a bar later, dim
ones included (asserted). A range over everything cuts nothing.

**2. Copy as a second verse, change one choice in the copy only.** 1 gesture to copy
(alt-drag the strip), 2 to change (Comp tool, click Take 5 in the copy).
Seen: "Comp 1 copy" sixteen bars on, the same five lanes continued; in the copy Take 5
lit where the first verse has Take 4. The first verse is unchanged (asserted). 42 pieces.
This is the one place where "ordinary items" pays off outright: a copy is just copies,
and it can be comped on as freely as the original.

**3. Flatten.** 3 gestures: Select tool, click the strip, `F`.
Seen: one item "Flat 1" from 1 to 11.5 on Lane 1; the strip and every piece under it
gone. It renders the same as the pieces did (asserted on the mixer's output).
The other tidy-up, Cubase's: `K`, 1 gesture. Seen: the second verse's dim pieces deleted,
what plays moved up to two lanes (two, because the crossfaded word overlaps its neighbour
and needs a lane of its own). Everything is now one colour, since colour is the lane.

**Judgement.** Works, by way of a group the user has to make. Before `G` there is no
"verse" in the model at all.

---

## Where this model is awkward

1. **Many small pieces.** The lanes after V2 hold 21 items for 5 recordings, after V4's
   word swap 32. Most are dim fragments on lanes that did not change, cut because a swipe
   cuts every lane. Healing removes a cut only when it says nothing on *every* lane.
2. **There and back.** Exact for a click between pieces of the same length (G1.5, G2.3).
   Not exact after a swipe where another lane changes at its ends (a lane the recording
   had left whole stays cut), and not after V4.2 (edges differ).
3. **Level and timing follow the piece** (V4.2). A comp that has been tuned word by word
   cannot change an attempt without redoing the tuning.
4. **A gap is silence, an overlap is a crossfade** (V3.1). Local and predictable; also
   holes and unasked fades from any move.
5. **A comped verse is not a thing** until a range and `G` (V5.1, G3.2), and then it is a
   handle: no level, no fades, no edges of its own; pieces can be dragged out of it.
6. **What is left on the lanes**: every attempt, forever, in fragments; plus the ends of
   recordings that nobody chose and that play (V1.5, V2.2).
7. **Lanes are not takes**: Take 2 and Take 4 share Lane 2 on the guitar; solo and colour
   go by lane.
8. **Choosing needs the lanes open.** The closed row shows what plays and can move cuts,
   crossfade, move, trim, level; it cannot choose.
9. **The overhang rule**: a quarter of a second decides whether an edge is a crossfade to
   keep or a piece to cut. It is the one rule here that guesses.

## What could not be done

- Choose with the lanes closed.
- Give the comp as a whole a level, a fade, or trimmed edges.
- Keep a word's level or timing while changing its attempt.
- Copy a stretch "as it sounds" without its unheard attempts, in one gesture.
- Extend a punch's takeover more than half a second past where it was punched.
- Have something beneath come up when a chosen piece is moved or trimmed away.
- Drag a piece to another lane.
- Hear any of it: nothing here was played.

## Seen and only tested

Seen in pictures: every step above except G3.3; closed and open tracks; lit and dim
pieces; lane colours on the row; cut lines, and one lit under the pointer; the crossfade
X; the range band; group strips; the solo button and header text; level and stretch named
on pieces; fade curves and a handle's mark; the red band of a running recording; and the
whole window as the spike opens, with the bar of tools and keys and the status line.

Only tested, not seen: the 5 ms slip (G3.3); that the flat item sounds as its pieces did;
undo; the `M`, `U`, `S` keys, shift-click, alt-click split and alt-drag copy of one piece
(asserted in `the_gestures_the_scenarios_do_not_use_work_too`; its one picture shows the
state at the end). Neither seen nor tested: cursors, the status line's other wordings,
scrolling and zooming by gesture, playback, and anything about how it feels.

## Questions the model leaves open

1. Should a recording cut what played (as here), or lie in front and cut nothing (Cubase,
   which then needs lane priority as a second mechanism)?
2. Should a swipe cut every lane (one click to switch afterwards, many pieces) or only
   what it changes (few pieces, a swipe for every change of mind)?
3. When a chosen piece is moved or trimmed: silence (here) or what lies beneath (the other
   spike's fill)? This one question separates the two models more than any other.
4. Should a choice inherit the level, fades and offset of the piece it replaces? If yes,
   the stretch between two cuts has properties of its own, and that is a comp segment.
5. Are the ends of recordings that nobody chose meant to play?
6. Is one lane per recording better than the first free lane?
7. Is a group the user makes enough of a comp? If the verse must be a thing from the
   moment it is recorded over, this model has no answer.
