# Lanes spike

Throwaway. The second answer to "what should takes and comps be", to compare with
`spikes/comps`. There a comp is an item that holds its takes. Here **there is no comp at
all**: a track has lanes, every recording is an ordinary item on a lane, and every item
says for itself whether it plays. That is how Cubase's track lanes work, with one
simplification (see "Cubase").

    cargo run --release               # the session after G1 (steps 1-3) and V1 of ../SCENARIOS.md
    cargo run --release -- --empty    # nothing recorded yet
    cargo run --release -- --sim      # recordings cut from the built-in performances, as before
    cargo run --release -- --mute     # never opens an audio device (and so records simulated)
    cargo test                        # the model, and the scenarios driven through the window
    cargo test --test scenarios       # ... which writes pictures to target/tmp/scenarios/

How the scenarios went is in `SCENARIOS-RESULT.md`.

Three tracks: **Guitar** and **Vocal** to record on, and **Double**, the vocal's double
to line up against. The ruler counts bars at 120 bpm; bar 1 is at two seconds so that a
recording can start before it. Recording is real (see below); with `--sim` (and in the
tests) it is simulated: every "performance" is a synthetic
source as long as the song, and a recording shows the part of it at the time it was made,
so takes line up as real ones do. The guitar performances differ in rhythm and pitch; the
vocal ones are four lines of four words with silence between the words, each with its own
word shape. In every vocal take the third word of the line at bars 3-4 is early and the
fourth stops short; the double has both right.

Sound: Space opens the default *output* device on first use and plays what `played()`
says, all tracks mixed to mono. Stretch is a resampler (pitch follows speed).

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
Track  { lanes: Vec<Lane>, solo: Option<lane>, groups: Vec<Group> }
Lane   { name, items: Vec<Item> }             belongs to the track, runs its whole length
Item   { start, len, offset, rate, gain, fade_in, fade_out,
         active: bool,                        whether it plays: the only thing that decides
         group: Option<Id>,                   the "comp" it belongs to, if any
         lo, hi }                             what was recorded, in source time
Group  { id, name }                           a name over items; a handle, nothing more
Cut    { at, left, right, fade }              derived: where two active pieces meet
```

- **What plays** (`Track::played`): the active items of all lanes, as if they lay on one
  row. Where two overlap in part, they crossfade over the overlap. Nothing else: no
  priority between lanes, no list of transitions, no fill. Where nothing is active there
  is silence, whatever lies inactive beneath.
- **Choosing is cutting and activating** (`Track::activate`). The pieces of one lane in a
  range become active; what was active there on other lanes is cut at the range's ends
  and made inactive (`displace`). A swipe with the Comp tool also cuts every other lane at
  the ends, so that afterwards a click on any lane's piece switches that same stretch. A
  click (or a double-click with Select) activates one piece over its own length.
- **A recording, a copy and a flatten land the same way** (`Track::land`): on the first
  lane that is free there (a new one at the bottom if none is), active where they lie.
  A recording cuts only what played; inactive pieces beneath it stay whole.
- **A choice only happens where the lane has something**, so choosing never makes silence.
- **A cut** is where two active pieces touch or overlap. Moving it (`move_cut`) trims both,
  as far as both recordings reach, and the inactive pieces that were cut at the same place
  follow, so that a later click on one of them still fits. A crossfade (`set_cut_fade`) is
  both pieces reaching half its length past the cut: an overlap, like any other.
- **Healing** (`Track::heal`): after a choice between `a` and `b`, a cut inside the range
  goes where the two pieces of a lane carry on and differ in nothing (same state, gain,
  rate, group); a cut at `a` or `b` goes only when that holds on every lane cut there. This
  is what keeps a session of choosing from leaving a cut for every click.
- **The overhang rule**: an active piece that reaches less than a quarter of a second past
  the end of a range being chosen is taken for a crossfade's overhang. It is trimmed to
  the end instead of cut, and the newly chosen piece takes that reach over; a neighbour
  that only reaches that little *into* the range is left alone. Without it, changing the
  choice beside a crossfade leaves a sliver of the old piece playing.
- **Everything else is the item's own**: move, trim, slip, stretch, split, fades, gain,
  copy, delete. None of them looks at lanes or at what is active elsewhere.
- **Solo** of a lane plays all of that lane instead of the active pieces, for auditioning.

Invariants (`Project::check`, after every frame in the scenario tests and after 30 x 80
random operations): lengths and rates positive, fades fit, an item's window inside what
was recorded, ids unique, groups exist. **That active pieces do not pile up is not an
invariant**: a move can put one over another, and then they crossfade or both sound.

## What a "comp" is here

Three candidates, cheapest first:

1. **Nothing.** Select the pieces and move them. Built: cmd-A selects everything on the
   track, shift-click adds, a drag moves the selection. Enough for "move the whole guitar
   part" (G3.1: two gestures). Not enough for a stretch of a track that holds more than
   that stretch: there is no quick way to select "this verse, every lane", and with the
   lanes closed the inactive pieces cannot be reached at all.
2. **A group over the active pieces of a stretch.** Not built: V5.2 wants one choice
   changed *in the copy*, so the copy must carry the attempts that are not heard. A group
   of only what plays copies a flattened comp.
3. **A group over every piece of a stretch, on every lane, heard or not.** Built, and the
   one I judge best. It is the application's edit group turned ninety degrees: across the
   lanes of one track instead of across tracks. The Range tool drags a stretch over the
   track, `G` cuts every lane at its ends and groups what is inside. The group shows as a
   strip above the track's row, also with the lanes closed. Click it: its pieces are
   selected. Drag it: they all move. Alt-drag: they are all copied, as a group of their
   own, and the copy can be chosen in on its own. `F` flattens the selection.

The group does nothing to what plays and has no level, fades or edges of its own. Its
rules are few: a piece cut from a member is a member; a piece chosen or recorded where a
member played becomes one; a copy of a group is a new group. **It is a handle, not a
comp**: nothing stops a member from being dragged out from under the strip, and a strip
cannot be trimmed, split or faded.

## Try

The status line at the bottom names what is under the pointer and what a drag there does.
A track's own row shows what plays, each piece in the colour of its lane; the lanes are
beneath (the triangle, a double-click on the header, or `L`).

| Try | How | What happens |
|---|---|---|
| Arm | the circle in a track's header, or `A` | the track R records on; the input opens |
| Record | arm, click the ruler, `R`, play, `R` (or Space); with nothing armed nothing happens (`--sim`: the current track) | an item on the first free lane, active where it lies; what played there is cut at its ends and goes dim |
| Punch | drag in the ruler: the locators. `P`: punch on. Playhead before them, `R`, play, `R` (or Space) | only between the locators; plays and records on past the right one until stopped |
| Hear a lane alone | `S` in the lane's header | the track's row shows that lane; click again for the comp |
| Choose a piece | double-click it in its lane (tool 1), or click it with the Comp tool (4) | it plays over its own length; what played there is cut and goes dim |
| Choose a stretch | Comp tool (4), drag along a lane | that lane plays over the stretch; **every lane is cut at its ends** |
| There and back | choose something else, then the first again | the cuts that say nothing any more are gone (see what feels wrong for when not) |
| Move a cut | drag the bright line between two pieces on the track's row | both pieces, and the dim pieces cut there; stops where a recording ends (a punch has half a second each side) |
| Crossfade | alt-drag a cut away from itself | both pieces reach over; the X is the overlap |
| Move, copy, slip | drag a piece's body; alt-drag; ctrl-drag | its own. A move leaves silence behind it and crossfades into what it lands on |
| Trim, stretch | drag an edge; alt-drag an edge | its own. On the track's row an edge between two pieces is a cut: trim one piece alone in its lane |
| Fade, gain | top corners; top centre, up and down | its own; the level is named on the piece |
| Split | Split tool (2), click; alt-click cuts every lane. `S`: at the playhead (the selection, or every lane) | |
| Silence a piece | select it, `M` | it goes dim and nothing comes up instead. `M` again: it plays, and displaces |
| Select | click; shift-click adds; cmd-A: everything on the track; Esc | a drag of one moves all |
| A comp | Range tool (3), drag over the track, `G` | a group of everything in the range on every lane, with a strip above the row. `U` ungroups |
| Move or copy a comp | drag its strip; alt-drag it | all its pieces. A copy lands like a recording: it plays, what was there goes dim, and lanes are added where its own are taken |
| Flatten | click a strip (or select), `F` | one item of what the selection played, in a file of its own; the pieces and the attempts under them are gone |
| Clean up | `K` | Cubase's: what does not play on the track is deleted, what plays moves up to as few lanes as it fits on |
| Undo | cmd-Z, shift-cmd-Z | |

Also: `[` `]` a bar back or on, shift-`[` `]` the locators at the playhead, `C` the click, two-finger scroll pans, pinch or
cmd-scroll zooms, cmd suspends snap.

## Cubase

What I could read: Steinberg's manual pages "Lanes, Takes, and Overlapping Events",
"Assembling a Perfect Take" and "Assembling Operations" (Nuendo/Cubase 8 to 12; the
archive refused a direct fetch, so I have them through search summaries, not in full),
Sound On Sound's "Vocal Comping" for Cubase, and forum threads on "Clean Up Lanes". Treat
the details as second-hand.

**Followed**

- Lanes belong to the track; a recording that overlaps what is there gets a lane of its
  own, and one that does not shares a lane ("the first free lane").
- No comp object. The track shows the result.
- The Comp tool: a drag makes a range, cuts all takes at its ends and brings the swiped
  one to the front; adjacent pieces of matching material are merged within the range; a
  click brings a piece to the front; dragging a cut resizes all takes that share it.
- Solo of a lane for auditioning.
- "Clean Up Lanes" and "Delete Overlaps" as one command (`K`); "Bounce Selection" as the
  way to make one item (`F`).

**Departed**

- **One flag instead of two mechanisms.** Cubase has both a front-to-back order (by
  default the lowest lane, the newest recording, plays) and mute (comping mutes the
  overlapping pieces). The forums are full of people confused by the two ("Unpredictable
  lanes", "Track Lanes On Mute - can't comp"). Here an item plays or it does not, and lane
  order means nothing.
- **So a recording must cut.** In Cubase a new take simply lies in front. With one flag,
  what it covers has to be made inactive, which means cutting what played at its ends.
  Only what played is cut, not every lane as a swipe does.
- **A crossfade is an overlap**, derived, as between the application's plain items. Cubase
  has crossfade objects and auto-fades. This costs the overhang rule.
- **Healing also at the ends of a range**, when no lane changes there. Cubase merges only
  within the range, as far as I can tell.
- **The group and its strip** are not Cubase's (its group editing is across tracks).
- **Half a second of pre- and post-roll** is kept with every recording (Cubase: "audio
  pre-record seconds"), so that punches have something to crossfade, move a cut into and
  slip over.
- **Items may overlap on a lane** after a move; Cubase moves them to another lane.
- No auto-fade: a cut without a crossfade is a hard cut.

## What feels wrong

- **Pieces multiply.** G: six recordings are twelve pieces. V: five recordings are eight
  pieces after the session, fifteen after a choice per line, twenty-one after one word
  from another take, and thirty-three in the middle of V4. A swipe cuts every lane twice.
  Healing takes back only cuts that say nothing on every lane.
- **Two cutting rules.** A recording cuts what played; a swipe cuts every lane. So a
  swipe there and back can leave lanes cut that the recording had left whole
  (`tests/model.rs`: `a_swipe_there_and_back_leaves_a_cut...`).
- **The overhang rule is a guess about intent.** A quarter of a second decides whether a
  piece's edge is "a crossfade" or "a piece". A piece that was moved by a tenth and is then
  replaced hands its reach to the new piece (V4.2), which is right for a crossfade and
  arbitrary for a move.
- **Level and timing belong to a piece, not to a place.** Choose another attempt for a
  word that was turned down and moved, and the new one has neither (V4.2). There is nowhere
  to say "this word, whichever take, 6 dB down".
- **A gap is silence.** Move or trim a chosen piece and nothing comes up from the lanes
  beneath. Simple and local, but a word moved later leaves a hole behind it.
- **A move makes a crossfade nobody asked for**, as long as the overlap.
- **One active piece inside another** is not defined: the outer one stops for good where
  the inner one starts.
- **Nothing can be chosen with the lanes closed.**
- **The group is a handle.** No level or fade for the comp as a whole, no trimming of its
  edges, and members can leave without it knowing. A recording joins only when it replaces
  a member.
- **A range that becomes a group leaves its cuts** in every lane it crossed.
- **Colour is the lane, not the take**: two recordings that share a lane look alike on the
  row, and after a clean-up everything is one colour.
- **The row's edge is a cut**, the lane's edge is a trim. The same line does two things
  depending on where it is grabbed (Cubase does the same with the upper and lower half of
  an event).
- **Flatten and clean up delete** the attempts. Undo is the only way back.

## Not built

Dragging between lanes or tracks, lane reordering and renaming, auto-fades, a range that
moves or copies without becoming a group, trimming or splitting a group, loop recording,
MIDI, tempo, persistence, real time-stretch, more than one selection across tracks.

## Questions for the owner

1. Record a punch over the session (`P`, drag locators in the ruler, `R`). The long take
   is cut where the punch lies and goes dim there. Is "what played is cut" acceptable for
   a recording, or must a recording leave everything whole (which needs lane priority
   back, Cubase's second mechanism)?
2. Swipe a line on the vocal with the Comp tool, then look at the other lanes: all cut at
   the swipe's ends. Then click another lane's piece there: one click switches. Is that
   click worth the cuts, or should a swipe cut only what it changes (fewer pieces, and
   every change of mind is another swipe)?
3. Move a chosen word later (tool 1, drag on the row). Silence behind it, a crossfade into
   the next. Is silence right, or should what lies beneath come up (which is the fill rule
   of the other spike again)?
4. Turn a word down, then choose another take for it: the level is gone. Should a choice
   carry level and timing over from the piece it replaces? If so the "piece" is becoming a
   slot with properties, which is a comp segment by another name.
5. Range, `G`, then drag the strip. Is a group you make yourself enough of a comp, or do
   you expect the verse to be one thing without being told (then the comp object is back)?
6. With the lanes closed the track shows what plays, by lane colour and name. Readable
   enough? Would you want to choose without opening (the other spike cannot either)?
7. `K` after a comp is done. Is "delete what does not play" something you would ever
   press, or is `F` (one item, one file) the only tidy-up that matters?
8. Should a new recording always get a lane of its own (one lane = one take, more rows),
   instead of the first free lane (fewer rows, but a lane is then not a take)?
