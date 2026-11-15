# Views spike

Throwaway. The fourth answer to "what should takes and comps be", built on `spikes/both`
(a comp is an item on the track, inside it a lane per take, pieces with one `active` flag).
What is new is the owner's idea:

**A comp is a view on some takes, and a take is a view on a recording.** A recording never
grows a comp: it is cut at the edges of what it crosses, and so one recording can end up in
several comps and plain items. Open, a comp shows its takes' recordings carrying on,
dimmed, beyond its edges.

    cargo run --release               # the session after G1 (steps 1-3) and V1 of ../SCENARIOS.md
    cargo run --release -- --empty    # nothing recorded yet
    cargo run --release -- --sim      # recordings cut from the built-in performances
    cargo run --release -- --mute     # never opens an audio device (and so records simulated)
    cargo test                        # the model, and the scenarios driven through the window
    cargo test --test scenarios       # ... which writes pictures to target/tmp/scenarios/

How the scenarios went, and a table against the other three spikes, is in
`SCENARIOS-RESULT.md`.

Three tracks: **Guitar** and **Vocal** to record on, and **Double**, the vocal's double to
line up against. The ruler counts bars at 120 bpm; bar 1 is at two seconds. The project
rate is 48 kHz. Recording is real, exactly as in `spikes/both` (`src/rec.rs` and
`src/play.rs` are unchanged): arm a track (the circle, or `A`), put the playhead, `R`, play,
`R` or Space. `P` punches between the locators (drag in the ruler, or shift-`[` `]` at the
playhead), `C` is the click, `[` `]` step a bar, stopping returns the playhead to where it
started. Takes are written to `recordings/` as they come in. With `--sim`, and always in
the tests, a recording is cut from a synthetic performance and no device is opened. See
`spikes/both/README.md`, "Recording for real", for latency, the microphone permission and
the file format.

## The model (`src/model.rs`)

```
Track { items: Vec<Item> }
Item  { start, len, offset, rate,        where it is, and its time map onto its contents
        gain, fade_in, fade_out, active,
        source, lo..hi,                   a plain item: one view on a recording, and how far
                                          the recording reaches
        comp: Option<Comp> }              or a stack of views
Comp  { lanes: Vec<Lane>, solo }          local time
Lane  { name, items: Vec<Item> }          a take: this comp's view on one recording
```

- **A recording is cut at every edge it crosses** (`Track::record`). Each part lands by
  what is there: nothing, a plain item of its own beside what is there; a plain item, which
  becomes a comp of itself and the new take; a comp, which gets the take. On the start side
  as on the end side, and across any number of items in a row. Every part carries the
  recording's whole reach (`lo..hi`), and the same name: "Take 4" is Take 4 everywhere.
- **A recording that starts or ends inside a plain item** makes the whole item a comp and
  covers part of it. So a punch into a long take is as in `spikes/both`: one comp, the
  punch inside it.
- **Items may overlap, and then they crossfade**, comps as plain items. A recording that
  ends inside a crossfade is not for the item that fades in there; one that starts inside
  a crossfade is not for the item that fades out; one that passes through lands in both,
  each view covering its item's own range with the crossfade in it, so the new take
  crossfades with itself there exactly as what played before did.
- **A comp's edge dragged outward reveals more** (`Comp::reveal`): the pieces that end
  where the comp's takes stop follow the edge, each as far as its recording reaches, each
  keeping its flag. So what played at the edge plays on, and the takes that were silent
  there come along silent, ready to choose. Dragged inward the edge only cuts off: in and
  out again is exactly what was there.
- **Ctrl-drag an edge and it pushes the neighbour's edge** (`Track::trim`): one grows as
  the other shrinks, and the one that shrinks loses nothing. A plain neighbour pushed over
  all its length is gone; a comp keeps a sliver.
- **Glue** (`G`, `Track::glue`): items in a row become one comp. A take that carries on
  from one into the next (the same recording at the same place) is one lane again, and its
  pieces join where nothing tells them apart. Split and glue is the identity. A take that
  does not carry on (one of the comps was moved) keeps a lane of its own under the same
  name. Two halves of one plain item glue back to the plain item.
- **Split**: two comps looking at the same takes. Each holds every piece and shows the
  other's side dimmed beyond its edge.
- **Moving or copying a comp takes its views along.** The same recording then sits at two
  times. Nothing ties the views together but the source and the name.
- **Inside a comp** everything is `spikes/both`: what plays is the active pieces as one
  row, a gap is silence, an overlap is a crossfade; choosing cuts the lane it activates
  and what it silences and nothing else; a click chooses over the stretch of what plays
  under the pointer, alt over the piece's own length; solo auditions; level, timing,
  stretch and fades belong to the piece; a copied word plays where it lands, on its take's
  lane if free there, else on "Copies"; flatten renders to one item; `K` deletes what does
  not play.

Invariants (`Project::check`, after every frame of the scenario tests and after 30 x 80
random operations that include recording, pushing, trimming and gluing): lengths and rates
positive, fades fit, audio inside its recording, ids unique, a comp has two lanes or more
and no empty lane, no comp inside a comp.

## The window

- **One comp is open per track.** Opening another on the same track closes the first. The
  names beside the lanes are always those of that comp.
- **Beyond the open comp's edges** each take's lane goes on, dimmed, as far as its
  recording reaches. Nothing can be done there: clicks and drags do nothing and the status
  line says to drag the comp's edge. Choosing happens between the edges.
- **Where the open comp overlaps a neighbour** its lanes show its own takes over all of
  its range, the overlap included, at full brightness: the fade is not drawn on the lanes.
  The neighbour's takes are not shown; the track's row shows an X over the overlap.
- **A recording has one colour** wherever it shows (by the number in its name), not one
  per lane as in `spikes/both`. So the take in the comp, its end beside the comp and its
  view in the next comp read as one thing.

## Where this departs from the brief

- **Trimming outward does not stretch every take.** Only the pieces that end where the
  takes stop follow the edge. Otherwise a punch that happens to lie across the old edge
  would grow into its half second of handle and crossfade with what follows.
- **The edge that pushes is ctrl-drag**, since a plain drag has to be able to overlap the
  neighbour for a crossfade.
- **Glue drops what an item held beyond the edge it is joined at**, and refuses items that
  lie over one another (two crossfaded comps cannot be glued).
- **A recording wholly inside one crossfade** lands in the item that fades in. **A part
  shorter than 50 ms** beyond an edge is not made into an item; it stays in the reach.
- **Copies no longer grow a comp**: only its edge does. A copy dropped beyond the edge
  lies out there, dimmed, until the edge is dragged over it.
- **The lane of copies has no dimmed continuation**: a copy is not where its recording was
  made.
- **The open comp survives undo** (the window remembers the id even while the comp is gone).

## Try

The status line names what is under the pointer and what a drag there does.

### What is new here

| Try | How | What happens |
|---|---|---|
| Record past an end | arm, `R` inside an item, stop after it | the item is a comp; the rest is a plain item beside it, same name and colour |
| Record across things | `R` before a comp, stop after the item behind it | a take in each, items of its own in the gaps |
| See what a take holds outside | open a comp (triangle, double-click, `L`) | each lane goes on, dimmed, beyond the edges |
| Bring it in | drag the comp's edge outward | what played at the edge plays on; the other takes come along silent |
| ... and choose there | double-click a take in the revealed part, or Comp tool (4) and swipe | as anywhere inside |
| Push a neighbour | ctrl-drag an edge outward | one grows, the other shrinks; ctrl-drag the other's edge back and it is what it was |
| Crossfade two comps | drag an edge over the neighbour, or move one onto the other | an X over the overlap |
| Record into a crossfade | stop inside it; start inside it; pass through it | only the item fading out; only the item fading in; both |
| Glue | shift-click items (or cmd-A), `G`; or click one, `G` | one comp; with one selected, it and what touches it |
| Split and glue | Split tool (2) click on a comp, then cmd-A, `G` | what it was |
| Move a comp away, record where it was | drag; `R` | a plain item that knows nothing of the comp |
| Another comp on the track | double-click it | it opens, the first closes; other tracks keep theirs |
| Get rid of an end that ran over | click it, `Del` | the recording is still in the comp's reach |

### As in `spikes/both`

| Try | How |
|---|---|
| Arm, record, punch | circle or `A`; `R`; drag in the ruler, `P`, `R` |
| Click, bars, locators | `C`; `[` `]`; shift-`[` `]` |
| Move, copy a comp | drag the body or the strip; alt-drag |
| Trim, fade, level | an edge; top corners; top centre, up and down |
| Slip, stretch | ctrl-drag the body; alt-drag an edge |
| Move a cut, crossfade it | drag a bright line between two pieces; alt-drag it |
| Copy a range | Range tool (3), drag over the comp, alt-drag the range |
| Hear a take alone | `S` beside its name |
| Choose | double-click a take; alt: over the piece's own length; Comp tool: swipe |
| Cut | Split tool, click (alt: every take); `S` at the playhead |
| Copy a word | alt-drag its piece |
| Silence, flatten, tidy, remove | `M`; `F`; `K`; `Del` |

Also: two-finger scroll pans, pinch or cmd-scroll zooms, cmd suspends snap, cmd-Z.

## What feels wrong

- **The ends that ran over are items, and they play.** A sloppy session (V1) is three
  things, not one: half a bar before the comp, the comp, two bars after it. Moving "the
  verse" means deleting or selecting them first (V5: five gestures more than `both`).
- **Which takes you can choose depends on which comp you look from.** After pushing comp A
  over what was comp B's range, the revealed part offers A's takes only; the take that was
  recorded over B alone is not there (X2). The same bar of the song has different takes
  in different views.
- **Two views of one recording drift apart.** A take that crosses an edge can be slipped,
  levelled or stretched in one comp and not in the other, and then the seam is audible.
  Nothing warns. Glue makes two lanes of it and says nothing either.
- **Nothing but name and colour says two things are one recording.** The dimmed lane under
  a neighbour shows what the open comp's take holds there, not what the neighbour chose.
- **Out there, chosen and silent look the same.** After an edge went out, a choice was
  made, and the edge came back in, the choice is still there, dimmed like everything else.
- **A moved comp's dimmed lanes are in the wrong place**: relative to the comp, not where
  the recording was made or where the neighbour still has it.
- **The whole plain item becomes a comp**, even when a recording only touches its last
  100 ms.
- **The reveal rule is a guess** ("the pieces that end where the takes stop").
- **A closed comp is a plain item with a strip**, and comps made side by side by one long
  recording do not read as one thing until glued.
- **Pushing a comp away leaves a 10 ms sliver**; pushing a plain item away deletes it.
- **A crossfade between two comps is not drawn on the lanes**, only as an X on the row.
- Everything `spikes/both` lists still holds inside a comp: pieces multiply, two ways to
  click, the snap of a quarter second, the lane of copies, no auto-fade.

## Not built

Dragging a piece to another lane or out of the comp; renaming and reordering takes; moving
a range; loop recording; a link between views of one recording; glue across a crossfade;
MIDI; tempo; persistence; real time-stretch.

## Questions for the owner

1. The ends that ran over (V1): plain items beside the comp, as you asked. After trying
   it: should a short end rather stay out of sight, in the comp's reach, to be dragged in?
2. After a recording across several items, should they be glued by themselves, or is `G`
   right?
3. Dragging an edge outward: what played at the edge plays on. Or should the revealed
   part come in silent, to be chosen?
4. Is ctrl-drag the right gesture for the pushing edge, and should plain drag (overlap,
   crossfade) stay the default now that comps sit side by side so often?
5. A take recorded over the neighbour only is not in this comp when its edge moves over
   there. Should a comp pick up, when its edge goes out, the takes its neighbour has of
   that stretch?
6. Should two views of one recording be linked for timing (slip, stretch) while they are
   at the same place, so that a seam cannot go out of step?
7. A recording that starts and ends inside one crossfade goes to the item that fades in.
   Right?
8. Should the dimmed part beyond the edges show what is chosen out there, or what the
   neighbour plays of it?
9. One colour per recording instead of per lane: keep?
10. Is "Copies" still the right place for a copied word, or is a copy simply one more view
    of its take, on a second lane with the take's name?
