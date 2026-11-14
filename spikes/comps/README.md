# Comps spike

Throwaway. Answers one question: **what if a comp is an item that contains a small
project?** No main take, no stored "pieces", no repair pass: a comp is moved, trimmed,
split, faded, crossfaded, stretched and slipped by the same code as an audio item, and the
takes inside it are rows of ordinary items edited by that same code again.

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
says where things land, not how the application's stretch sounds.** Playback was built and
its mixer is tested offline, but it has never been run: nobody has listened to it yet.

## Try

The status line at the bottom names what is under the pointer and what a drag there does.

### On a comp, exactly as on a plain item (tool 1, Select)

| Try | How | What happens |
|---|---|---|
| Move | drag the body | only `start` changes; nothing inside knows where the comp is |
| Trim | drag an edge | shows or hides more of the takes, as an item does of its source; stops where the takes end |
| Fade, gain | top corners; top centre, up/down | on the comp's output, over whatever takes play there |
| Slip | ctrl-drag the body | every take **and every transition** slides under the fixed edges; the takes at the two ends get longer or shorter |
| Stretch | alt-drag an edge, or tool 3 | one time map for the comp: takes and transitions stretch together |
| Split | tool 2 and click, or `S` at the playhead | two comps, each with its own copy of the takes and transitions |
| Crossfade | drag it partly over its neighbour | the overlap is the crossfade (comp over comp, comp over plain item) |
| Glue | `G` (with the item after it) | the inverse of split |
| Open / close | the triangle, double-click, or `T` | take rows beneath, lit where each take plays |
| Flatten | `F` | plain items of what it plays; the takes are gone |
| Delete | `Del` | |

### Inside an open comp

| Try | How | What happens |
|---|---|---|
| Move, trim, fade, gain, slip, stretch, split, glue, delete a take's item | the same gestures and keys, on the item in its take row | the same operations, on the take's row. **No transition ever moves.** |
| Swipe | tool 4 (Comp), drag along a take row | that take plays over the swiped stretch |
| Switch a stretch | double-click a take (Select), or click it (Comp tool) | the whole stretch between two transitions goes to that take |
| Move a transition | drag its line, in the comp or in the take rows | the point moves; no audio moves |
| Crossfade of a transition | alt-drag its line | drawn as a band around the line |
| Remove a take | select one of its items, shift-`Del` | where it played, the stretch before carries on |
| Silence | swipe Take 3 across its hole | hatched in the comp: the chosen take has nothing there |

### Recording (simulated)

Click the ruler to put the playhead, click a track to make it current, press `R`: two bars
are "recorded" there. On empty track: a plain item. Over a plain item: both become a comp of
two equal takes. Over a comp: one more take, and the comp grows over the overhang.

Also: two-finger scroll pans, pinch or cmd-scroll zooms, cmd suspends snap, cmd-Z / shift-cmd-Z.

## The model (`src/model.rs`)

```
Row        = Vec<Item>                         a track is a row; a take is a row
Item       { id, name, start, len,             where it is on its row
             offset, rate,                     the time map onto its contents: slip changes offset, stretch changes rate
             gain, fade_in, fade_out,
             content: Audio { source } | Comp }
Comp       { takes: Vec<Take>,                 all equal; local time
             first: TakeId,                    the take that plays before the first transition
             transitions: Vec<Transition> }
Take       { id, name, items: Row }
Transition { at, take: TakeId, fade }          "from `at` (local time) on, `take` plays", crossfade centred on `at`
Span       { source, out_start..out_end, src_start, rate, gain, envs }   one thing a row plays
```

`eval_row(row) -> Vec<Span>` is the single definition of what a row plays. It calls itself
for the takes of a comp, cuts their spans to the stretches between transitions and to the
comp's window, and maps them through the comp's `offset`/`rate`/gain/fades. The drawing, the
mixer and `flatten` read spans and nothing else. `Project::played(track)` is `eval_row` of
the track.

Invariants (`Project::check`, run after every operation in the tests and, in debug builds,
after every gesture):

1. An item has `len > 0`, `rate > 0`, fades `>= 0`, `fade_in + fade_out <= len`.
2. Ids are unique within a row; take ids within a comp.
3. A comp has at least one take. No take is special.
4. A take's row holds audio items only.
5. `first` and every transition name a take of the comp: a row, never an item.
6. Transitions are strictly ordered, and none names the take already playing before it.
7. Nothing links a transition to an item: editing one never changes the other.
8. A comp owns its contents: an edit inside one comp never changes another item.

Tested as consequences (`tests/model.rs`, also after 40 x 120 random operations, where
`played` is compared with a second, point-by-point definition of what should be heard):
a move is only a shift; slip there and back is the identity; split then glue is the
identity; an edit of a take's item moves no transition; an edit inside a comp changes no
other item; a stretched and slipped comp of identical takes renders like the uncut audio at
48 kHz; flatten plays the same; the mixer renders what `played` says.

## Decisions on the open points

- **No main take.** A comp has takes and a choice among them. An item that was never
  recorded over is simply not a comp.
- **Transitions name a take row, and are points in the comp's local time.** So moving,
  trimming or deleting a take's item never touches them, and there is nothing to repair.
  Where the chosen take has nothing the comp is silent, and drawn hatched. This is the
  opposite of today's rule ("a comp range never extends past the audio of its take").
- **"The stretch between two transitions" is not an object.** It is derived (`regions()`)
  for drawing and for "switch this stretch". No gesture needed it to be one. Nudging the
  audio of just one stretch is: split the take's item at the two transitions (`S`), slip
  the middle piece. Slipping without splitting moves that item in every stretch it plays in,
  which is correct for what was asked of it.
- **Split copies the contents.** Sharing them would mean an edit inside one half changes
  the other half, which may be anywhere by then. With copies each half is an ordinary item:
  it can be opened again over what the split hid, and moved alone. Cost: the two halves
  drift apart if edited inside, and the takes are in the document twice (the audio is not).
- **Glue** is the inverse of split. Two comps that were never one glue too: takes are
  matched by id, the rest become separate rows, a hard transition is put at the join. What
  each had hidden past the join is dropped. An audio item and a comp do not glue.
- **Crossfade between items on a row is derived from their overlap**, not stored, for comps
  and plain items alike. An item dropped wholly over a shorter one removes it; dropped
  inside a longer one, cuts it in two.
- **Recording over a plain item** wraps it: the comp's first take is the old item exactly
  as it was (fades and all), the second the recording. **Over a comp**: one more take.
  **Overhang**: the comp grows, as far as the items beside it allow; the whole recording is
  in the take either way. The new take plays where it was recorded. Into a stretched comp
  the recording goes in stretched the other way, so it plays at its own speed.
- **A comp with one take stays a comp.** It never collapses by itself: that would be the
  model guessing again. `F` (flatten) is the way back, and it is one-way.
- **Nesting is forbidden** (invariant 4), though `eval_row` is recursive and would play it.
- **Stretching a comp scales its fades and everything inside**, transitions and crossfades
  included.

## What broke or felt wrong

- **Select or comp?** With the comp open, a drag on a take must mean either "move this
  item" or "swipe". The spike gives each a tool (1 and 4) plus double-click to switch a
  stretch. Logic has the same split (quick-swipe mode on or off). Same gestures at both
  levels costs a tool change for the most common comping gesture.
- **Slip exposes silence.** Takes are rarely the same length, so slipping or trimming a
  comp open brings in stretches where the chosen take has ended. The model is content with
  that; whether you are is a question below. Slip stops when the *longest* take runs out.
- **A transition can lie on or outside the comp's edges** (after a trim or slip). It is
  kept, so that trimming back brings it back, but it cannot be seen or grabbed until then.
- **Two open comps that overlap** draw their take rows over each other: unreadable in the
  overlap. Take rows also hang under one comp only, so a track with several open comps of
  different take counts wastes space.
- **A take's item can lie outside its comp** (drawn faint). It plays nothing there. It is
  how "extend the comp to reveal more" works, but it is also clutter.
- **Split then glue is not the identity when a fade is longer than its half**: the split
  cuts the fade down. Same for plain items.
- **A comp that shows more than its takes hold** (after cutting takes back inside) slips
  only towards them, so there slip there-and-back is not the identity.
- **Flatten approximates the comp's own fades**: they land on the first and last piece, so
  a fade longer than that piece is shortened. Transition crossfades are exact.
- **Recording over a comp and a plain item at once** puts the take in the comp and leaves
  the plain item alone: the comp stops growing at its neighbours. Probably the plain item
  should be absorbed; undecided.
- **After a split the takes exist twice.** Edit a take in one half, glue the halves: both
  versions survive, each on its side of the join. Correct, possibly surprising.
- **Three items overlapping at one point** are not at unity gain; nothing prevents it.

## Not built

MIDI, edit groups, tempo, persistence, moving an item to another track or take, snapping to
transitions, copy/paste, renaming and reordering takes, auditioning one take, loop
recording. Stretch has one ratio, no warp map. Playback is mono.

## Seen, tested, not checked

- **Seen** (pictures from `tests/shots.rs`, rendered offscreen through wgpu): the window as
  it opens; a closed comp (one item, transition lines, take names per stretch); an open comp
  (rows beneath, lit stretches, faint outside the edges, the hole in Take 3); mid-slip;
  after move, trim, fade and stretch; after a split with one half moved; two comps
  crossfaded and with a longer crossfade; a swipe across a hole (hatched silence); a
  recording over a plain item and a third take.
- **Tested but not looked at**: the pictures after a transition drag, after edits of a
  take's item, and after flatten; the status texts beyond two of them; WAV loading.
- **Not checked at all**: sound through a device, the feel of every gesture under a hand,
  trackpad pan and zoom, cursors, the zone highlights.

## What this would mean for the application

- **Recording and loop passes**: a punch over material makes or extends a comp; each loop
  pass is one more take in the same comp, all at the same local time. No main lane.
- **MIDI takes**: a take's row holds MIDI items instead. The boundary rules of DESIGN §10
  (pickup window, controller chase) are rules of *evaluating* a transition, so they move
  into the MIDI counterpart of `eval_row`; nothing in the stored model changes.
- **Edit groups**: a comp on each member track, with transitions shared. Simplest is one
  transition list owned by the group and referenced by its comps, since "kept in step" is
  what this model is trying to get rid of. Slip, stretch and split of grouped comps apply to
  all of them, like any grouped item.
- **Range operations and ripple**: a comp is an item. Cut, copy, ripple and paste it like
  one; a range cut splits it at both ends. No comp-specific code.
- **Render in place and freeze**: render the item's spans. Flatten is the non-destructive
  cousin.
- **Tempo**: a comp is musical or absolute as a whole, like an item, and its inside follows
  through its one time map. Today's rule that a boundary between a musical and an absolute
  take "stays with the absolute take" has no place here: mixed takes in one comp would have
  to be decided (probably: the comp's setting wins).
- **Document format**: lanes, `CompSeg` and `Comp` objects go; an item gains
  `content: Audio | Comp { takes, first, transitions }`. Old documents are not converted:
  print that the format is unexpected and quit.

## Questions to answer by trying it

1. Open **Lead**, ctrl-drag its body. Is this the slip you meant: transitions sliding with
   the takes, the ends growing and shrinking?
2. Keep slipping until the right end goes hatched. Is silence where a take has run out
   acceptable, or should slip (and trim) stop at the *shortest* take?
3. Tool 4, swipe Take 3 across its hole. Should the comp go silent there (as now), or
   should the swipe stop at the hole, or the previous take carry on?
4. Move Take 2's item half a second with tool 1. The transitions stayed. Right, or did you
   expect the stretch to travel with the audio?
5. Is a tool change (1 for editing takes, 4 for swiping) tolerable, or must swiping work
   without leaving Select? If so, which gesture gives way: moving a take's item?
6. Split **Lead** (tool 2), open both halves, edit a take in one. The other half did not
   change. Right, or should the halves stay one set of takes?
7. On **Record (R)**: playhead at bar 5, `R`, then `R` again. Is "old item becomes Take 1,
   no take is special" what you meant? Should the comp have opened by itself?
8. Delete takes until one is left (shift-`Del`). It is still a comp. Should it turn back
   into a plain item by itself, or only on `F`?
9. Open both comps on **Two comps** and look at the overlap. Should overlapping comps be
   allowed to be open together, or should a crossfade between comps be drawn another way?
10. Alt-drag an edge of **Lead**, then press `R` over it. The new take plays at its own
    speed inside a stretched comp. Is that what a stretched comp should do with a recording?
11. Drag a transition line, then alt-drag it. Is alt-drag the right way to set a crossfade,
    or should the band have handles?
12. Press Space. Do slip, stretch and the transitions sound like what you see?
