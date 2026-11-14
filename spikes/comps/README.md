# Comps spike

Throwaway. Answers one question: **what if a comp is an item that contains a small
project?** No main take, no stored "pieces", no repair pass: a comp is moved, trimmed,
split, faded, crossfaded, stretched, slipped and muted by the same code as an audio item,
and the takes inside it are rows of ordinary items edited by that same code again.

This is the second round, after the owner tried the first. What changed is listed under
"Second round" below.

    cargo run --release                     # synthetic takes
    cargo run --release -- ~/some/takes     # every WAV file of a folder becomes a take of the first comp
    cargo run --release -- --mute           # never opens an audio device
    cargo test                              # the model, the mixer, and the window driven headless
    cargo test --test shots                 # ... which also writes pictures to target/tmp/shots/

Four tracks: **Lead** has a comp of four takes (Take 3 has a hole in it); **Two comps** has
two comps side by side, overlapping half a second; **Plain** has plain items, two of them
overlapping; **Record (R)** has one plain item to record over. Each synthetic take has its
own rhythm, shape and pitch, so the take that plays can be seen and heard.

Sound: Space opens the default output device on first use and plays what `played()` says,
all tracks mixed to mono. **Stretch here is a resampler (pitch follows speed, like tape); it
says where things land, not how the application's stretch sounds.**

## Try

The status line at the bottom names what is under the pointer and what a drag there does.

### On a comp, exactly as on a plain item (tool 1, Select)

| Try | How | What happens |
|---|---|---|
| Move | drag the body | only `start` changes; nothing inside knows where the comp is |
| Trim | drag an edge | shows or hides more of the takes, as an item does of its source; stops where the takes end |
| Fade, gain | top corners; top centre, up/down | on the comp's output, over whatever takes play there |
| Slip | ctrl-drag the body | every take **and every transition** slides under the fixed edges |
| Stretch | alt-drag an edge, or tool 3 | one time map for the comp: takes and transitions stretch together |
| Split | tool 2 and click, or `S` at the playhead | two comps; **every take is cut there** and each half holds its side |
| Crossfade | drag it partly over its neighbour | the overlap is the crossfade (comp over comp, comp over plain item) |
| Glue | `G` (with the item after it; they must touch) | the inverse of split; two unrelated comps join row with row; a plain item goes onto the row of the take playing at the join |
| Mute | tool 5, click | plays nothing, changes nothing else |
| Open / close | the triangle, double-click, or `T` | take rows beneath, lit where each take plays. **One open comp per track**: opening another closes the first |
| Flatten | `F` | plain items of what it plays; the takes are gone |
| Playhead | click the item (or the ruler) | |

### Inside an open comp

| Try | How | What happens |
|---|---|---|
| Move, trim, fade, gain, slip, stretch, split, glue, delete a take's item | the same gestures and keys, on the item in its take row | the same operations, on the take's row. **No transition ever moves.** |
| Swipe | tool 4 (Comp), drag along a take row | that take is chosen over the swiped stretch |
| Switch a stretch | double-click a take (Select), or click it (Comp tool) | the whole stretch between two transitions goes to that take |
| Move a transition | drag its line, in the comp or in the take rows | the point moves; no audio moves |
| Crossfade of a transition | alt-drag its line | drawn as a band around the line |
| Carry-on | swipe Take 3 across its hole, or trim a chosen take's item back | where the chosen take has nothing, the take chosen before it is lit and heard |
| Mute a take, or one item of it | tool 5: click the take's name tag, or the item | silent in place: nothing else plays instead |
| Remove a take | select one of its items, shift-`Del` | the choice before it carries on. **One take left: the comp becomes plain items** |

The take rows are cut off at the comp's edges. What a take has beyond them is still there:
trim the comp's edge outwards, or slip it, to bring it in.

### Recording (simulated)

Click a track to make it current, click the ruler or an item to put the playhead, press
`R`: two bars are "recorded" there. On empty track: a plain item. Over a plain item: both
become a comp of two equal takes. Over a comp: one more take, and the comp grows over the
overhang. The comp stays closed (`T` opens it).

Also: two-finger scroll pans, pinch or cmd-scroll zooms, cmd suspends snap, cmd-Z / shift-cmd-Z.

## The model (`src/model.rs`)

```
Row        = Vec<Item>                         a track is a row; a take is a row
Item       { id, name, start, len,             where it is on its row
             offset, rate,                     the time map onto its contents: slip changes offset, stretch changes rate
             gain, fade_in, fade_out, muted,
             content: Audio { source } | Comp }
Comp       { takes: Vec<Take>,                 at least two, all equal; local time
             first: TakeId,                    the take chosen before the first transition
             transitions: Vec<Transition> }
Take       { id, name, muted, items: Row }
Transition { at, take: TakeId, fade }          "from `at` (local time) on, `take` is chosen", crossfade centred on `at`
Span       { source, out_start..out_end, src_start, rate, gain, envs, muted }   one thing a row holds
```

**The choice and what plays (the carry-on rule).** The transitions are the choice. What
plays at a local time is the chosen take if it has an item there; if it has none, the take
chosen before it; and so on back to `first`. Silence (hatched) only when none of them has
anything. `Comp::playing_at` is the rule, `Comp::plan` the stretches it gives. So a take
that is short, has a hole, or was cut back or moved away leaves no hole while an earlier
choice has audio there, and slipping or trimming a comp past a short take's end brings in
the take before it.

**Crossfades.** At a transition: its own `fade`, centred on the point. Where a take's audio
starts or ends inside a stretch and another carries on: a fixed 10 ms (`CARRY_FADE`), placed
on the side where both takes have audio, so that it never clicks. It is not stored and
cannot be set. Next to silence: none (the item's own fade is what there is).

**Move and slip of a take's item.** Neither moves a transition. A *move* takes the item's
edges along with its audio, so it can uncover a gap (which the carry-on rule fills) or
bring audio to where there was none. A *slip* keeps the item's edges and slides the audio
inside them. Where the item covers its stretch before and after, the two sound the same.

**Mute** is silence in place. A muted item or take still holds its time for the carry-on
rule, so nothing else is heard instead, no transition moves, and unmuting brings back
exactly what was heard. `played` leaves muted spans out; `eval_row` keeps them, marked, for
the drawing.

`eval_row(row) -> Vec<Span>` is the single definition of what a row holds. It calls itself
for the takes of a comp, cuts their spans to the plan and to the comp's window, and maps
them through the comp's `offset`/`rate`/gain/fades. `Project::played(track)` is that without
the muted spans; the mixer reads it, the drawing reads `eval_row`, `flatten` reads the plan.

Invariants (`Project::check`, run after every operation in the tests and, in debug builds,
after every gesture):

1. An item has `len > 0`, `rate > 0`, fades `>= 0`, `fade_in + fade_out <= len`.
2. Ids are unique within a row; take ids within a comp.
3. A comp has at least two takes. No take is special. A comp left with one take is replaced
   by plain items.
4. A take's row holds audio items only.
5. `first` and every transition name a take of the comp: a row, never an item.
6. Transitions are strictly ordered, and none names the take already chosen before it.
7. Nothing links a transition to an item. No edit of a take's item (move, trim, slip,
   stretch, split, delete, mute) changes a transition, and no edit of a transition changes
   an item.
8. A comp owns its contents: an edit inside one comp never changes another item. A split
   divides the contents; nothing is in both halves.

Tested as consequences (`tests/model.rs`, also after 40 x 120 random operations, where
`played` is compared with a second, point-by-point definition of what should be heard,
carry-on rule and mute included): a move of a comp is only a shift; slip there and back is
the identity; split then glue is the identity; no edit of a take's item moves a transition
or touches another take; mute and unmute is the identity and changes what no other item
plays; an edit inside a comp changes no other item; a stretched and slipped comp of
identical takes renders like the uncut audio at 48 kHz; flatten plays the same; the mixer
renders what `played` says.

## Decisions

- **No main take.** An item that was never recorded over is not a comp, and a comp that
  comes down to one take stops being one.
- **Transitions name a take row, at a point in the comp's local time.** Nothing an item
  does moves them. (The second round first had a moved item take its transitions along, as
  an explicit transform; the owner reversed that the same day, and it is out again.)
- **Carry-on instead of silence**, as above.
- **"The stretch between two transitions" is not an object.** It is derived, for drawing
  and for "switch this stretch".
- **Split cuts every take at the split point.** Each half holds its side of every take's
  items; an item across the split is cut like a plain one. Both halves keep all the take
  rows (some may be empty on one side) and all the transitions; the transitions past a
  half's edge are dormant there, which is what keeps the carry-on chain, and so the sound,
  the same in each half. A comp's edge opens no further than its takes hold, so to open a
  half back over the cut, pull the cut pieces back out inside it (their handles are at the
  comp's edge) and then the comp.
- **Glue** is the inverse of split: rows are joined by take id and items cut at the join
  become whole when they carry on (same source, contiguous, same rate and gain).
  - *Two comps that were never one*: rows are joined **by order** (first with first), so
    the comp does not double its rows; the alternative, keeping every take as its own row,
    is a question below.
  - *A plain item and a comp*: the item becomes an item on the row of the take that plays
    at the join, and that take is chosen over it. No new row.
  - Fades the two had at the join are dropped. They must touch: an overlap (a crossfade)
    does not glue.
- **Collapse.** Removing the last take but one turns the comp into plain items: that take's
  items inside the comp's edges, with the comp's gain worked in and its fades put on the
  first and last item (approximate when a fade is longer than that item). Split and trim
  never remove a take row, so they never collapse a comp.
- **A transition past the comp's edge is dormant, not removed**: trimming back, or
  slipping, restores it. Inside the comp, a transition where nothing changes (it names a
  take with no audio there) is drawn faint.
- **Take rows are cut off at the comp's edges, and the comp's edge wins**: a take's item
  that runs past the edge has no handle there. Trim the comp open, or slip, to reach it.
- **One open comp per track.**
- **A click on an item puts the playhead there** (Select tool), so recording over an item
  needs no trip to the ruler.
- **Crossfade between items on a row is derived from their overlap**, for comps and plain
  items alike. An item dropped wholly over a shorter one removes it; dropped inside a
  longer one, cuts it in two.
- **Recording** as in round one; the comp stays closed.
- **Nesting is forbidden** (invariant 4), though `eval_row` is recursive and would play it.

## Second round: what changed

Carry-on rule everywhere (model, second evaluator, drawing, flatten, mixer). Split cuts
the takes instead of copying them. Glue of unrelated comps and of a plain item with a
comp. Collapse at one take. Mute tool (5). One open comp per track. Take rows clipped.
Click on an item places the playhead. Recording no longer opens the comp.

## What still feels wrong

- **Carry-on changes take without a line.** A change of take at a transition has a line; a
  carry-on has none, only the take's name in the comp and the lit row beneath. A short
  stretch (as after trimming a take back a little) can be easy to miss.
- **Carry-on reaches back, never forward.** A gap at the *start* of a chosen take's item is
  filled by the take before, as the owner asked; but a gap inside a stretch is also filled
  by the take before, not by the one that follows, even when that would be the natural
  neighbour.
- **Muted is not "has nothing".** A muted take is silent where it is chosen; a deleted or
  trimmed one lets the take before carry on. Consistent with "mute changes nothing else",
  but two kinds of absence.
- **A split half does not open back over the cut from its own edge**: two steps (the cut
  pieces inside, then the comp). A plain item does it in one.
- **A split half does not slip past the cut either**: its takes end there.
- **Glue by order is arbitrary**: "row 1 with row 1" means nothing when two comps were
  recorded on different days. The take names of the right comp are lost.
- **Glue changes the carry-on chain of unrelated comps**: the right comp's fallbacks become
  the left comp's choices. Where the right comp was relying on carry-on from its own dormant
  transitions, the glued comp can play something else there.
- **Split then glue is not the identity when a fade is longer than its half**, now also for
  an item of a take that the split cuts. Kept as it is.
- **A comp that shows more than its takes hold slips only towards them.**
- **Flatten and collapse approximate the comp's own fades.**
- **Empty take rows after a split** (a take with nothing on that side) are kept, and look
  like clutter.
- **Recording over a comp and a plain item at once** still leaves the plain item alone.
- **Three items overlapping at one point** are not at unity gain; nothing prevents it.
- **Select or Comp tool**: unchanged, "probably tolerable".

## Not built

MIDI, edit groups, tempo, persistence, moving an item to another track or take, snapping to
transitions, copy/paste, renaming and reordering takes, auditioning one take, loop
recording, muting a comp's single stretch. Stretch has one ratio, no warp map. Playback is
mono.

## What this would mean for the application

- **Recording and loop passes**: a punch over material makes or extends a comp; each loop
  pass is one more take in the same comp, all at the same local time. No main lane.
- **MIDI takes**: a take's row holds MIDI items instead. The boundary rules of DESIGN §10
  (pickup window, controller chase) are rules of *evaluating* a change of take, so they move
  into the MIDI counterpart of `eval_row`, at transitions and at carry-ons alike; nothing in
  the stored model changes.
- **Edit groups**: a comp on each member track, with one transition list owned by the group
  and referenced by its comps. Carry-on is then per track, so grouped tracks can differ in
  what plays where one of them has a hole: to decide.
- **Range operations and ripple**: a comp is an item. Cut, copy, ripple and paste it like
  one; a range cut splits it at both ends, through its takes.
- **Render in place and freeze**: render the item's spans. Flatten is the non-destructive
  cousin.
- **Tempo**: a comp is musical or absolute as a whole, like an item, and its inside follows
  through its one time map.
- **Document format**: lanes, `CompSeg` and `Comp` objects go; an item gains `muted` (if not
  there) and `content: Audio | Comp { takes, first, transitions }`. Old documents are not
  converted: print that the format is unexpected and quit.

## Questions to answer by trying it

1. Tool 5, click the **Take 2** tag of the open Lead comp. Its stretch goes silent. Should
   a muted take instead let the take before it carry on, i.e. mute as "do not use this
   take"?
2. Tool 4, swipe Take 3 across its hole. Take 1 plays in the hole, with no line where it
   takes over. Does a carry-on need a mark of its own in the comp?
3. Split Lead (tool 2), then drag the right half's left edge outwards. It does not open.
   Should a comp's edge pull the cut takes back out with it, as a plain item's does?
4. Split Lead where Take 3 has its hole and open a half. Take 3's row is empty on one side.
   Keep empty rows in a half, or drop them?
5. On **Two comps**, drag Chorus right until it touches Verse, select Verse, `G`. The rows
   were joined by order: two takes. Or should every take keep its own row (four)?
6. On **Plain**: record over Plain C, drag the comp against Plain B, select B, `G`. B went
   onto the row of the take playing at the join. Right row? Or a row of its own?
7. Record twice on **Record (R)**, open it (`T`), shift-`Del` two takes. It became a plain
   item again. Was that the moment you expected it to?
8. After `R` the comp stays closed. Should a recording open it?
9. Open Verse, then Chorus: Verse closes. One open comp per track, or one in the whole
   window?
10. Move a take's item, then ctrl-drag it. Is the difference (edges come along, or stay)
    clear enough from what you see?
