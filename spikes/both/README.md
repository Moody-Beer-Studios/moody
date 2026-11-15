# Both spike

Throwaway. The third answer to "what should takes and comps be", made from the two before
it. `spikes/comps` has a comp that is an item (good for the whole: move, copy, one thing
from the first overdub) with transitions and a fill rule inside (bad: stored choices, a
repair pass). `spikes/lanes` has lanes of ordinary items with one flag (simple inside)
and no comp at all (bad for the whole: the verse is not a thing, pieces pile up, lanes are
not takes). Here:

**A comp is an item on the track. Inside it is a lane per take, holding ordinary items
that each say whether they play.**

    cargo run --release               # the session after G1 (steps 1-3) and V1 of ../SCENARIOS.md
    cargo run --release -- --empty    # nothing recorded yet
    cargo run --release -- --sim      # recordings cut from the built-in performances, as before
    cargo run --release -- --mute     # never opens an audio device (and so records simulated)
    cargo test                        # the model, and the scenarios driven through the window
    cargo test --test scenarios       # ... which writes pictures to target/tmp/scenarios/

How the scenarios went, and a table against the other two spikes, is in
`SCENARIOS-RESULT.md`.

Three tracks: **Guitar** and **Vocal** to record on, and **Double**, the vocal's double
to line up against. The ruler counts bars at 120 bpm; bar 1 is at two seconds. Recording
is real (see below); with `--sim` (and in the tests) it is simulated as in `spikes/lanes`:
every performance is a synthetic source as long as the song, so takes line up as real ones do. The vocal is four lines of four words with silence
between; in every take the third word of the line at bars 3-4 is early and the fourth stops
short. Sound: Space opens the default *output* device and plays what `played()` says, mono;
stretch is a resampler.

## Recording for real

Arm a track (the circle in its header, or `A` for the current track; one track at a time),
put the playhead somewhere, `R`, play, `R` or Space. The default input device is open while
a track is armed and only then. The first time, macOS asks whether the terminal that ran
`cargo run` may use the microphone; if it was refused, a take comes back silent and the
status line says where to allow it (System Settings, Privacy & Security, Microphone; then
start the spike again).

- **What is recorded**: the first channel of the input (input 1 of an interface), at the
  project's rate of 48 kHz (linear resampling), into the bank as a source on the project's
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

## The model (`src/model.rs`)

```
Track { items: Vec<Item> }
Item  { start, len, offset, rate,        where it is, and its time map onto its contents
        gain, fade_in, fade_out,
        active,                           whether it plays: mute on a track, the choice in a comp
        source, lo..hi,                   audio: the file, and what was recorded of it
        comp: Option<Comp> }              or: lanes
Comp  { lanes: Vec<Lane>, solo }          local time
Lane  { name, items: Vec<Item> }          a take (or "Copies"); its items are audio
Cut   { at, left, right, fade }           derived: where two active pieces meet
```

One `Item` type at both levels, so move, trim, slip, stretch, split, fades, gain and mute
are one piece of code for an item on a track, a comp on a track, and a piece of a take.

- **What a comp plays** (`Comp::plays`): its active pieces, whatever lane they are on, as
  one row; where two overlap in part they crossfade over the overlap; where none is
  active, silence. Then through the comp's time map, gain and fades, cut off at its edges
  (`Item::spans`). No transitions, no fill, nothing stored about the choice but the flag.
- **A comp is made when a recording lands on an item**, with the item as its first take
  and the recording as its second. A recording over a comp is one more lane, named after
  it. The comp grows to hold every take. A comp left with one lane is plain items again
  (`Track::tidy`, the one place for it).
- **Choosing is cutting and activating** (`Comp::activate`): the lane is cut at the ends
  of the range and those pieces play; what played there is cut at the same ends and goes
  silent. **Nothing else is cut**: a take that does not change keeps its pieces.
- **A click chooses over the stretch of what plays under the pointer** (`Comp::choose`):
  the piece that plays there, or the gap there. So a take never has to be cut in advance
  to be clicked later, and a gap is filled, on purpose, by a click on a take beneath it.
  Alt-click chooses over the clicked piece's own length instead.
- **A choice only happens where the take has something**, and never moves a piece.
- **Healing** (`Comp::heal`): on the lanes a choice touched, a cut between two pieces that
  carry on and differ in nothing is glued. Cuts made by hand on lanes it did not touch are
  left alone.
- **The ends of a choice snap** to an edge of what plays within a quarter of a second, so
  that a choice beside a crossfade, or aimed a little off, leaves no sliver of the old
  piece playing. Where the old piece crossfaded with a neighbour, the new piece reaches as
  far as the old one did (`Comp::reach`): the only time a choice trims a piece.
- **A recording and a copy land the same way**: they play where they lie, and what played
  there goes silent. A recording gets its own lane. A copy goes to the lane it came from
  if that is free there, else to a lane called **Copies**, and plays whether its original
  played or not (V6).
- **A range of a comp** (the Range tool) is copied as what plays in it, into the same
  comp, without cutting anything where it comes from (`Comp::copy_range`).
- **Moving a cut** trims both pieces and the silent pieces cut at the same place.
- **Solo** of a take plays all of it instead of the choice.
- **Flatten** renders the comp to one file: one plain item.

Invariants (`Project::check`, after every frame of the scenario tests and after 30 x 80
random operations): lengths and rates positive, fades fit, audio inside its recording, ids
unique, a comp has two lanes or more and no empty lane, no comp inside a comp. Tested as
consequences: moving, stretching and slipping a comp changes nothing inside it; a copy is
independent; the halves of a split play what the whole played; a choice changes nothing
that is heard outside its range; a choice and the choice back give the same pieces.

## Where this departs from the starting idea

- **A click takes the extent of what plays, and alt takes the piece's own length.** After
  a narrow punch inside a wide one, "what plays there" is the narrow stretch, and the
  older punch comes back only that wide (G2.3). Both readings are wanted, so both exist.
- **Copies do not always go to their own take's lane.** A lane is a take: what the singer
  did at that time. The word from bar 5 pasted at bar 7 is not what take 3 did at bar 7,
  and take 3's lane has take 3's own bar 7 there. So: own lane if free, else "Copies".
- **A range copy goes into the comp**, as pieces, rather than making a second comp on top
  of the first. The part stays one item, and nothing is cut where the range was.
- **No glue.** Split is there (each half keeps the lanes it has anything of). With the
  range copy, the reason the comps spike needed split and glue is gone, and glue is where
  that spike grew its repair pass. Not built rather than built badly.
- **A crossfade survives a change of choice** by letting the new piece reach as far as the
  old one did. That trims the new piece, against "a choice never trims". Without it the
  crossfade at a cut halves every time the choice beside it changes.
- **Heal only the lanes a choice touched**, so that a cut made by hand in a take that is
  not chosen (V6.1) is not undone by a choice elsewhere.

## Try

The status line names what is under the pointer and what a drag there does.

### The comp, on the track's row (closed or open)

| Try | How | What happens |
|---|---|---|
| Arm | the circle in a track's header, or `A` | the track R records on; the input opens |
| Record | arm, click the ruler, `R`, play, `R` | on empty track a plain item; over an item, a comp of takes, opened. With nothing armed: nothing (`--sim`: the current track) |
| Punch | drag in the ruler (locators), `P`, playhead before them, `R` | one more take, between the locators only |
| Read it | look | the pieces that play, each named after its take and in its colour; the strip says how many takes |
| Open, close | the triangle, a double-click on the comp, `L` | the takes beneath |
| Move, copy | drag the body or the strip; alt-drag | one item; a copy is a comp of its own |
| Trim | drag an edge | in: the takes are cut off, not changed. Out: as far as the takes reach |
| Fade, level | top corners; top centre, up and down | on everything the comp plays |
| Slip, stretch | ctrl-drag; alt-drag an edge | all takes together, in step |
| Move a cut, crossfade | drag a bright line between two pieces; alt-drag it | both pieces; the X is their overlap |
| Split | Split tool (2), click | two comps; a half with one take in it is a plain item |
| Copy a range | Range tool (3), drag over the comp; alt-drag the range | what plays there, copied into the comp where you drop it. Nothing is cut where it came from |
| Silence, flatten, tidy | click it, then `M`; `F`; `K` | mute; one plain item in a file of its own; what does not play deleted |

What cannot be done closed: choose, audition, and anything to a single piece (move a word,
its level, its fades). Those are on the lanes.

### Inside, on the takes

| Try | How | What happens |
|---|---|---|
| Hear a take alone | `S` beside its name | the comp's row shows that take; click again for the choice |
| Choose | double-click a take (tool 1), or click it with the Comp tool (4) | it plays where the piece under the pointer played. Only it, and what it silenced, are cut |
| ... the whole piece | alt-double-click, alt-click | over the clicked piece's own length |
| ... a stretch | Comp tool, drag along a take | over the stretch, where the take has anything |
| Fill a gap | double-click a take beneath the gap | that take plays in the gap, and no further |
| There and back | choose something else, then the first again | the pieces are what they were |
| Move, trim, stretch, slip, fades, level | as for any item, on the piece | its own. A gap stays silent; an overlap is a crossfade |
| Cut | Split tool, click (alt: every take); `S` at the playhead | |
| Copy a piece | alt-drag it | heard where it lands, on its take's lane if free there, else on "Copies" |
| Silence a piece | click it, `M` | silence; `M` again and it plays |
| Remove | `Del` | a take with nothing left goes; one take left and the comp is plain items |

Also: `[` `]` a bar back or on, shift-`[` `]` the locators at the playhead, `C` the click, two-finger scroll pans, pinch or
cmd-scroll zooms, cmd suspends snap, cmd-Z.

## What feels wrong

- **Pieces still multiply, more slowly.** Five vocal recordings are 15 pieces after V2
  (lanes spike: 21) and 20 at the worst of V4 (32). The long guitar take is in five after
  three punches, as before: a recording has to cut what played.
- **Two ways to click.** Plain and alt give different extents and nothing on screen says
  which you will get before you click.
- **The snap is a guess.** A quarter of a second decides whether the end of a choice
  "means" the edge next to it.
- **A choice can leave a trace**: the reach given to a piece to keep a crossfade stays on
  it when it goes silent again.
- **The ends nobody chose still play**: take 2's half bar before the verse, take 3's two
  bars after it. The comp could be trimmed to the verse (one drag of its edge), which
  hides them without deleting them; nothing does it for you.
- **A recording over two items** joins the first comp it touches and the comp grows over
  the other item: they then overlap on the track. Not solved.
- **"Copies" is a drawer.** Pieces of different takes share it; solo of it plays odds and
  ends. It is named for what it is not.
- **Colour is the lane's place in the list**, so removing a take recolours the ones after.
- **Split halves are full copies** that then drop the lanes with nothing in them; a half
  with one take stops being a comp, as in the comps spike. Glue is not built.
- **One header for two open comps**: the take names beside the lanes are those of the comp
  the selection or the playhead is in.
- **No auto-fade**: a cut without a crossfade is a hard cut.
- Level and timing belong to the piece, as the owner wants; so a word tuned in one take is
  untuned in the next (V4.2). Going back restores it exactly.

## Not built

Glue; dragging a piece to another lane or out of the comp; renaming and reordering takes;
moving (not copying) a range; loop recording; MIDI; edit groups across tracks; tempo;
persistence; real time-stretch.

## Questions for the owner

1. Double-click a take somewhere: it plays where the piece under the pointer played. Alt:
   over its own length. Which should be the plain one? (G2.3 argues for the piece's own
   length when it is a punch, V2.2 for "what plays here" when it is a whole take.)
2. Alt-drag a word to another bar (V6): it lands on "Copies" when its own take has
   material there. Is a lane of copies right, or should it sit on top of its own take's
   lane, hiding what that take sang there?
3. Range tool, drag over the guitar comp, alt-drag: the copy goes *into* the comp. Is that
   what "copy bars 5-8 to 13-16" means to you, or should it be a separate item?
4. Trim a piece back so that there is a gap, then double-click another take under the gap.
   Is "one click fills it" enough, given that nothing fills it by itself?
5. The comp shows the ends of takes that nobody chose (before bar 1, after bar 9). Should
   a comp start out trimmed to its first take, or is "everything that was recorded" right?
6. After a punch, should the comp open by itself (as now)?
7. Is glue needed at all, now that a range can be copied without cutting?
8. Should one recording over two items make one comp of both?
