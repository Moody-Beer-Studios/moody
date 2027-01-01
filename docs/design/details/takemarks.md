# What went wrong with a take

GitHub issue 430, the design page's `#takemarks`.

## What is said when a take lands

The status line, what went wrong first, since the line may be cut at its end: *Guitar Left clipped 3 times, first at bar 12 · the input
dropped out at bar 14 · playback dropped out at bar 15 · peak 0.0 dB · round trip 12.0 ms, as the devices report*.

- **Clipped**: a sample of 0.9999 or more (a 16-bit input's highest is a hair under 1). What clips again within a quarter of a second is
  one place. The track's name stands before it where more than one recorded.
- **The input dropped out**: its device reported an xrun, or the disk was too slow. The hole, measured by the buffers' stamps, becomes
  silence, so that what follows stays in its place. Every track has the same input, so it is said once.
- **Playback dropped out**: the output's count rose while recording. The take is whole; the player heard a gap. Placed where the transport
  was at that frame.
- **The round trip**: *measured*, *as the devices report*, or *not known: the take may lie late*.
- Only what the take has is said: the pre-roll and the post-roll do not count. Round a loop, each pass has its own places.

## The marks

- **A clipped peak** is red from the middle of the wave to the side it hit, 2 wide and never wider than it was, with a tick of 5 × 4 on
  the take's upper edge. Ticks less than 6 apart are one. Where the clip is 3 wide or more on screen, the flat stretch itself is a red line.
- **An input's hole**: the wave stops, 5 wide or its true width, with a flat red line through it. **A gap in the playback** is a dotted line
  and its tick an outline: the take is whole.
- On the red of a recording a peak has a light edge. All edges go under all marks, or close peaks would be striped.
- While recording a mark comes as it happens. Peaks within 1 ms on one side are one; past 1000 places in a take, that distance doubles.
- Kept with the source, in the project, so a trimmed, split, reversed, stretched, copied or imported take has those that are in it.
  They show in the lanes too. They stay until *Clear the marks* (an item's menu or the list), one undo step for all takes of a recording.
- The marks take no press. The tip says what one is: *Clipped at 5.1: 6 samples, 0.13 ms*.

## The count and its list

- The status line's piece `trouble`: a small wave and, in red, how many places the recording has so far, or the last one had. Clips within
  a quarter of a second are one. Nothing to say: a red dot, if a track is armed or something was recorded.
- A click opens the list (392 wide, rows of 28): each armed track with its input and the highest level, *clipped* or *not connected*; the
  delay a take is moved back by, where it comes from, and *Measure*; the places. A click on a place scrolls to it and outlines it.

## In the code

- `moody-model/src/flaws.rs`: `Flaw`, `FlawKind`, `troubles` (what counts as one place). `Project::flaws`, by source; `Op::SetFlaws`.
- `moody-engine/src/recorder.rs`: `Clips`, `Take::flaws`, `LiveTake::flaws`, `PEAK_APART`, `MOST_FLAWS`; `Job::hole_before` fills the hole.
- `moody-core/src/flaws.rs`: where an item has them (`marks`), and the action `item.clear_marks`.
- `moody-draw/src/kit/trouble.rs`: the marks, the small waves and the list. `moody-ui/src/timeline/marks.rs` puts the marks on a take.
- `moody-ui/src/app/trouble.rs`: the words, the list, and where a place in the file is heard. `Recording::gaps` has the playback's.
- `Engine::sim_input_level`, `sim_input_xrun` and `sim_xrun` make each happen on the simulated device;
  `moody-ui/tests/it/window/trouble.rs` and `moody-engine/tests/it/recorder.rs` use them.

**Later, a proposal of its own** (Beer, 2026-12-29): touching up such a place, as a photo editor fills in what is taken out: a clipped peak drawn
round again from the wave on both sides of it, a hole filled from what is around it.

## Still to find out

- Whether real devices report an input's xruns: Core Audio's overloads may only reach the output's count.
