# What went wrong with a take

GitHub issue 430. What a take says when it lands is built; the marks on the take and the list are the design page's `#takemarks`.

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

## In the code

- `moody-engine/src/recorder.rs`: `Take::clips`, `Take::dropouts`, `CLIPPED`, `CLIP_APART`; `Job::hole_before` fills the hole.
- `moody-ui/src/app/trouble.rs`: the words, and where a place in the file is heard. `Recording::gaps` has the playback's.
- `Engine::sim_input_level`, `sim_input_xrun` and `sim_xrun` make each happen on the simulated device;
  `moody-ui/tests/it/window/trouble.rs` and `moody-engine/tests/it/recorder.rs` use them.

## To build

- The flags, the red waveform and the hatched hole on the take; the status line's count; the list (`#takemarks`, mock
  `takemarks`, `takemarkslist`, `takemarksrec`).
- Kept with the source, not the item, so that a trimmed or split take keeps the flags that are in it.
- The rig should assert: a flag per place in every row that shows the take, a click plays from a bar before, clearing is one undo step.

## Still to find out

- Whether real devices report an input's xruns: Core Audio's overloads may only reach the output's count.
