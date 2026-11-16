# Comps spike

Throwaway. Answers one question: **what if a comp is an item that contains a small
project?** No main take, no stored "pieces", no repair pass: a comp is moved, trimmed,
split, faded, crossfaded, stretched, slipped and muted by the same code as an audio item,
and the takes inside it are rows of ordinary items edited by that same code again.

This is the fifth round. What changed is listed under "Fifth round" below. The scenarios of
`spikes/SCENARIOS.md`, played through this spike step by step, are in
`SCENARIOS-RESULT.md`; `cargo test --test scenarios` plays them again and writes a picture
per step to `target/tmp/scenarios/`.

    cargo run --release                     # synthetic takes
    cargo run --release -- ~/some/takes     # every WAV file of a folder becomes a take of the first comp
    cargo run --release -- --sim            # recordings cut from the synthetic takes, as before
    cargo run --release -- --mute           # never opens an audio device (and so records simulated)
    cargo test                              # the model, the mixer, and the window driven headless
    cargo test --test shots                 # ... which also writes pictures to target/tmp/shots/

Four tracks: **Lead** has a comp of four takes (Take 3 has a hole in it); **Two comps** has
two comps side by side, overlapping half a second; **Plain** has plain items, two of them
overlapping; **Record (R)** has one plain item to record over. Each synthetic take has its
own rhythm, shape and pitch, so the take that plays can be seen and heard.

Sound: Space opens the default output device on first use and plays what `played()` says,
all tracks mixed to mono. **Stretch here is a resampler (pitch follows speed, like tape); it
says where things land, not how the application's stretch sounds.**

## Recording for real

Arm a track (the circle in its header, or `A` for the current track; one track at a time),
put the playhead somewhere, `R`, play, `R` or Space (with punch on, it plays and records on
past the right locator until stopped, and keeps only what is between the locators). With a device, shift-`R`
does the same as `R`; the simulated two-bar `R` and the shift-`R` from/to the playhead are
there with `--sim`. The default input device is open while
a track is armed and only then. The first time, macOS asks whether the terminal that ran
`cargo run` may use the microphone; if it was refused, a take comes back silent and the
status line says where to allow it (System Settings, Privacy & Security, Microphone; then
start the spike again).

- **What is recorded**: the first channel of the input (input 1 of an interface), at the
  rate of the synthetic takes, 48 kHz (linear resampling), into the bank as a source on the project's
  timeline. It then lands by the same model call as a simulated recording: punch, comps,
  everything else as before.
- **Where it lands**: by the clocks cpal puts on each buffer (when the input captured it,
  when the output will be heard), which on macOS include the buffer, the device latency and
  its safety offset. If takes still land late or early, `EXTRA_LATENCY` in `src/rec.rs` is
  the one place to correct it. Bluetooth headphones report less than they delay: use wired.
- **The file**: every take is written while it records to
  `recordings/<seconds>-<track>-<n>.wav` (32-bit float, mono, the device's own rate),
  its header brought up to date as it goes, so that a crash does not lose it.
- **The click**: `C` or "click" in the top bar. A tick on every beat, higher on the bar,
  in the output only, never in what is recorded.
- **The playhead**: `[` and `]` a bar earlier or later, as in the application; shift-`[`
  and shift-`]` put the left and right locator at it. Stopping playback or a recording returns it to where it started, so
  Space, Space is "listen and come back".

## Try

The status line at the bottom names what is under the pointer and what a drag there does.

### On a comp, exactly as on a plain item (tool 1, Select)

| Try | How | What happens |
|---|---|---|
| Move | drag the body | only `start` changes; nothing inside knows where the comp is |
| Copy | alt-drag the body; `D` duplicates right after itself | a comp of its own: all takes and transitions, under new ids |
| Trim | drag an edge | inwards: hides its takes. Outwards: shows what was hidden, and **takes the take items that end on the edge along**, as far as their sources reach |
| Fade, gain | top corners; top centre, up/down | on the comp's output, over whatever takes play there |
| Slip | ctrl-drag the body | every take **and every transition** slides under the fixed edges |
| Stretch | alt-drag an edge, or tool 3 (drag in the half nearer the edge to move) | one time map for the comp: takes and transitions stretch together |
| Split | tool 2 and click, or `S` at the playhead | two comps; **every take is cut there** and each half holds its side; a take with nothing on a side has no row there |
| Crossfade | drag it partly over its neighbour | the overlap is the crossfade (comp over comp, comp over plain item) |
| Glue | `G` (with the item after it; they must touch) | the inverse of split. Two comps that share no take: takes of the same source share a row, the others keep rows and names. **A comp and a plain item: refused** |
| Mute | tool 5, click | plays nothing, changes nothing else |
| Open / close | the triangle, double-click, or `T` | take rows beneath, lit where each take plays. **One open comp per track** |
| Flatten | `F` | plain items of what it plays; the takes are gone |
| Playhead | click the item (or the ruler) | |

### Inside an open comp

| Try | How | What happens |
|---|---|---|
| Move, copy, trim, fade, gain, slip, stretch, split, glue, delete a take's item | the same gestures and keys, on the item in its take row | the same operations, on the take's row. **No transition ever moves.** |
| Swipe | tool 4 (Comp), drag along a take row | that take is chosen over the swiped stretch |
| Switch a stretch | double-click a take (Select), or click it (Comp tool) | the whole stretch between two transitions goes to that take |
| Move a transition | drag its line, in the comp or in the take rows | the point moves; no audio moves |
| Crossfade of a transition | alt-drag its line | drawn as a band around the line |
| A gap | trim a chosen take's item back from either end, or delete part of it | the take it touches fills it: the one after for a gap at the end, the one before for a gap at the start. Where the take so changes, the comp shows a **fill point**: a line like a transition's, through the comp and the take rows |
| A fill point | drag it, or alt-drag for a crossfade | it becomes a stored transition there, and an ordinary one from then on. A click changes nothing. **The fill points that an edit of a take's item leaves (a drag of it, or its deletion) become transitions by themselves when the edit ends**; those a swipe or a moved transition leaves stay worked out |
| Mute a take, or one item of it | tool 5: click the take's name tag, or the item | silent in place: nothing else plays instead |
| Remove a take | delete its last item (`Del`), or shift-`Del` on any item of it | no empty rows: the take goes. **One take left: the comp becomes plain items** |

The take rows are cut off at the comp's edges. What a take has beyond them is still there:
trim the comp's edge outwards, or slip it, to bring it in.

A take's item cannot be dragged or copied to another take's row or out of the comp: there
is no vertical drag in the spike at all. See the questions.

### Recording (simulated)

| Try | How |
|---|---|
| Two bars from the playhead (`--sim`) | `R` |
| From the playhead to wherever (`--sim`) | shift-`R`, put the playhead where it should stop, shift-`R` |
| For real | arm, `R`, play, `R` or Space |
| Locators | shift-`[` and shift-`]` put them at the playhead; a band in the ruler shows them |
| Playhead a bar back or on | `[` and `]` |
| Arm, click | the circle in a track's header or `A`; `C` |
| Punch | `P`: with punch on, `R` records between the locators, wherever the playhead is |
| Level of the selection (a comp, or a piece of a take) | `-` and `=`, 2 dB a press |


Click a track to make it current, click the ruler or an item to put the playhead, press
`R`: two bars are "recorded" there. On empty track: a plain item. Over a plain item: both
become a comp of two equal takes. Over a comp: one more take, and the comp grows over the
overhang. **`O` sets whether a recording opens the comp it makes** (default: it does); the
key list at the top shows the setting.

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

**The choice and what plays (the fill rule).** The transitions are the choice. What plays
at a local time is the chosen take if it has an item there. If not, that time is in a gap
of the chosen take's stretch, and **a gap is filled by the neighbour it touches**:

- a gap at the *end* of the stretch (the take's audio stops before the next transition):
  by the take chosen *after* it, reaching back;
- a gap at the *start*, a hole in the *middle*, or a stretch with *nothing* of the take in
  it: by the take chosen *before* it, carrying on.

Each falls back on the other side, then on takes chosen further away on that side, and
last on a take that is chosen nowhere. Silence (hatched) only where no take has audio. A
gap at both ends of one item is two gaps, each filled from its own side.
`Comp::playing_at` is the rule, `Comp::plan` the stretches it gives. Transitions never move
for any of it.

The rule looks at where the chosen take's audio lies in its stretch, so an operation that
takes audio or choices away from there could change what a gap is filled with. Three do:
a split (each half loses the other's audio), a glue of two comps (two histories of choices
become one) and dropping an empty take. Each of them **keeps what played**: where the
result would fill a gap otherwise, the take that played is chosen there outright
(`Comp::keep`). That adds a transition, with the short crossfade a fill has.

**Fill points.** Where a fill makes the playing take change away from a transition, the
comp has a fill point (`Comp::fills`). It is worked out from what plays and never stored,
so it comes and goes with the gap: move an item away and back and the comp is exactly what
it was. It is drawn and grabbed like a transition. Dragging it (or alt-dragging) makes it
real (`Comp::realise`): the takes playing on either side of it are chosen there outright,
which puts a stored transition at that point. Nothing is then left to fill on those sides,
and a transition that now only repeats the choice before it is gone: after a gap at the
end of a stretch, the transition that ended the stretch; before a gap at its start, the
one that began it. What plays is the same before and after.

**Crossfades.** At a transition: its own `fade`, centred on the point, kept within the
transitions beside it. Where a gap is filled: a fixed 10 ms (`CARRY_FADE`), placed on the
side where both takes have audio, so that it never clicks. It is not stored; to set it,
alt-drag the fill point, which makes it a transition. Next to silence: none.

**Move and slip of a take's item.** Neither moves a transition. A *move* takes the item's
edges along with its audio, so it can uncover a gap (which the fill rule fills) or
bring audio to where there was none. A *copy* is a second item on the same row, and
like a move it only changes what plays where its take is chosen or fills a gap. A *slip* keeps the item's edges and slides the audio
inside them. Where the item covers its stretch before and after, the two sound the same.

**Mute** is silence in place. A muted item or take still holds its time for the fill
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
3. A comp has at least two takes, and a take at least one item. No take is special. One
   function, `tidy`, run after every edit, removes a take left empty and replaces a comp
   left with one take by plain items.
4. A take's row holds audio items only.
5. `first` and every transition name a take of the comp: a row, never an item.
6. Transitions are strictly ordered, and none names the take already chosen before it.
7. Nothing links a transition to an item. No edit of a take's item (move, trim, slip,
   stretch, split, delete, mute, copy) changes a transition, and no edit of a transition
   changes an item.
8. A comp owns its contents: an edit inside one comp never changes another item. A split
   divides the contents; nothing is in both halves.

Tested as consequences (`tests/model.rs`, also after 40 x 120 random operations, where
`played` is compared with a second, point-by-point definition of what should be heard,
fill rule and mute included): a move of a comp is only a shift; a copy plays what its
original plays; the halves of a split play what the whole played; dropping an empty take
changes nothing that plays; slip there and back is
the identity; split then glue is the identity; no edit of a take's item moves a transition
or touches another take; mute and unmute is the identity and changes what no other item
plays; an edit inside a comp changes no other item; a stretched and slipped comp of
identical takes renders like the uncut audio at 48 kHz; flatten plays the same; the mixer
renders what `played` says.

## Decisions

- **No main take.** An item that was never recorded over is not a comp, and a comp that
  comes down to one take stops being one.
- **Transitions name a take row, at a point in the comp's local time.** Nothing an item
  does moves them.
- **A gap is filled by the neighbour it touches**, as above. I found no single statement
  simpler than "end gap: the take after; any other gap: the take before; then the other
  side" that gives the owner's two cases.
- **A take chosen nowhere can still fill a gap, last of all.** Otherwise deleting the only
  chosen take's last item would turn silence into sound when the comp collapses.
- **"The stretch between two transitions" is not an object.**
- **Split cuts every take at the split point.** Both halves keep all the transitions; those
  past a half's edge are dormant there. A take with nothing on a side loses its row there.
- **A comp's edge trimmed outwards takes along the take items that end exactly on it**, as
  far as their sources reach. That is a rule for every comp, not for split halves. Inwards
  nothing inside changes, and an edge with hidden audio behind it just shows it.
- **Glue** is the inverse of split: rows are joined by take id and items cut at the join
  become whole when they carry on.
  - *Two comps that share no take*: takes that use the same source share a row; every
    other take keeps a row and its name.
  - *A comp and a plain item*: refused, with a line saying so.
  - Fades the two had at the join are dropped. They must touch.
- **No empty take rows.** Deleting a take's last item removes the take. Shift-`Del` removes
  the whole take of the selected item, whatever it holds.
- **Collapse** at one take, as before: that take's items inside the comp's edges, with the
  comp's gain worked in and its fades put on the first and last item (approximate when a
  fade is longer than that item). They keep their own names.
- **A copy of a comp is a comp of its own**: new take ids, so gluing it to its original
  goes by the rule for comps that share no take (and since the takes are of the same
  sources, they share rows).
- **A take's item stays on its row**: no drag or copy to another take or out of the comp.
- **A transition past the comp's edge is dormant, not removed.** Inside the comp, one where
  nothing changes is drawn faint.
- **Take rows are cut off at the comp's edges, and the comp's edge wins.**
- **One open comp per track.** A recording opens its comp unless `O` says not to.
- **A click on an item puts the playhead there** (Select tool).
- **Crossfade between items on a row is derived from their overlap**, for comps and plain
  items alike.
- **Nesting is forbidden** (invariant 4).

## Fifth round: what changed

Locators, punch, recording from the playhead, gain keys, sung material with words, a ruler
that can count from a count-in: what the scenarios needed to be played at all. With the
Comp and Split tools a transition line in the take rows is no longer a handle (the swipe
or the cut wins; the transition is grabbed in the comp itself), and the Split tool cuts a
comp on a transition.

**Fill points left by an edit of a take's item are stored when the edit ends** (the owner's
wish for the prototype): `Comp::realise_new` makes transitions of the fill points that
were not there before the gesture. What it costs: there and back is no longer the
identity. Trim a take's item in and a transition appears where it now starts; trim it back
out and the transition stays, so the take before is still heard where the item is again.
Only that edit's fills are stored; fills from a swipe over a hole or from a transition
dragged past the audio stay worked out, so the two kinds live side by side.

`Comp::keep` stays as it is. It is there because a split, a glue or a dropped take
changes what the fill rule sees, and derived fills still exist (from swipes and moved
transitions). If every gesture stored the fills it leaves, `keep` would only be needed for
audio beyond a comp's edges, and could shrink to that.

## Fourth round: what changed

The dashed tick is gone. A fill shows as a fill point, derived, drawn and grabbed like a
transition, and a drag makes it a stored one. I kept it derived rather than storing a
transition at edit time: stored, a move away and back would leave it behind (or a pass
would have to take it out again, which is the repair pass once more). `Comp::keep` is as
it was: it exists because a split, a glue or a dropped take changes what the fill rule
sees, and showing fills differently does not change that.

## Third round: what changed

A gap is filled by the neighbour it touches, and a tick marks it. A comp's edge pulled out
takes the items on it along. No empty take rows, in a split half or anywhere. Glue of comps
by source; no glue of a comp and a plain item. Copy (alt-drag, `D`) at both levels.
Recording opens the comp, as a setting (`O`). Split, glue and tidy keep what played. The
Stretch tool and double-click to open are now covered by a window test and a picture.

## What still feels wrong

- **The fill rule is not local.** What fills a gap depends on where the chosen take's
  audio lies in its whole stretch, so a split, a glue or a dropped take could change it.
  They do not, because each chooses outright what played where it would differ; but that
  is a pass that compares before and after and adds transitions, which is close kin to the
  repair pass this spike set out to do without. It never moves a transition or looks at
  intent, only at what played. The plainer rule of round two ("the take before, always")
  needed none of it.
- **Split then glue is no longer always the identity**: where a half had to choose
  outright, the glued comp has a transition the original had not. It plays the same.
- **A split through a crossfade of two items of a take shortens that crossfade**, as it
  does for two plain items.
- **A fill point and a transition look almost the same.** The shade between them is hard
  to see, and a stored transition where nothing changes (drawn faint) is fainter than a
  fill point beside it. A fill point is also hidden when the playhead is on it.
- **Making a fill point real removes the transition next to it** (it only repeated the
  choice). True to the model, but the owner asked for "add one, do not move the other".
- **A fill point made real has its 10 ms crossfade centred**, so half of it has only one
  take's audio. Dragging it away from the audio's edge, or giving it a crossfade, is what
  one does next anyway.
- **Dragging a made-real point past the audio's edge** opens a new gap, and a new fill
  point appears where the old one was.
- **Trimming a comp outwards changes its takes' items** when they end on the edge, and not
  when they do not. The same gesture does two things, depending on a coincidence of edges.
- **A split half still does not slip past the cut**: slip does not pull items out.
- **Glue by source** puts unrelated material on one row if it happens to come from one
  file, and gives duplicate names ("Take 1", "Take 1") to rows that do not.
- **Muted is not "has nothing"**: a muted take is silent where chosen; a trimmed one lets
  its neighbours in. As the owner chose.
- **Flatten and collapse approximate the comp's own fades.**
- **Recording over a comp and a plain item at once** still leaves the plain item alone.
- **Three items overlapping at one point** are not at unity gain.

## Not built

MIDI, edit groups, tempo, persistence, moving or copying an item to another track or take
or out of a comp, snapping to transitions, clipboard copy/paste, renaming and reordering
takes, auditioning one take, loop recording. Stretch has one ratio, no warp map. Playback
is mono.

## What this would mean for the application

- **Recording and loop passes**: a punch over material makes or extends a comp; each loop
  pass is one more take in the same comp, all at the same local time. No main lane.
- **MIDI takes**: a take's row holds MIDI items instead. The boundary rules of DESIGN §10
  (pickup window, controller chase) are rules of *evaluating* a change of take, so they move
  into the MIDI counterpart of `eval_row`, at transitions and at fills alike; nothing in
  the stored model changes.
- **Edit groups**: a comp on each member track, with one transition list owned by the group
  and referenced by its comps. Filling a gap is then per track, so grouped tracks can differ in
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

1. Open Lead. Trim Take 2's item back from its right end, then from its left. The gap at
   the end is filled by Take 4 (chosen after), the gap at the start by Take 1 (chosen
   before). Is that the rule you meant?
2. Swipe Take 3 (tool 4) across its hole. The hole is in the middle, so the take chosen
   before fills it. Right, or should the nearer neighbour fill each half?
3. Trim Take 2's item back at both ends: each fill has a point now, a line through the
   comp and the rows. Visible enough? Should it differ more from a stored transition, or
   not at all?
4. Split Lead (tool 2), then pull the left half's right edge out. The takes came along,
   and the halves crossfade. Is that what "a comp like any other" should do?
5. On **Two comps**, drag Chorus right until it touches Verse, select Verse, `G`: four rows,
   since the four takes are of four files. Then undo, delete Chorus, select Verse, `D`,
   select Verse, `G`: two rows, since the copy's takes are of the same files. Is "same file,
   same row" the rule, or should a glue always keep every row?
6. Open a comp and delete a take's last item with `Del`. The row went. And shift-`Del`
   still removes a whole take at once: keep both?
7. Alt-drag a take's item along its row, and press `D` on a comp. Then: should a take's
   item be draggable to *another* take's row, and out of the comp onto the track (as a
   plain item)? Neither is built.
8. Press `O`, then record over the Guitar item. The comp stayed closed. Is a key the right
   place for that setting?
9. Drag a fill point. It became a transition, and the transition beside it (which only
   repeated the choice) went. Fine, or should that one stay, faint?
10. Should a click on a fill point already make it a transition, or only a drag (as now)?
