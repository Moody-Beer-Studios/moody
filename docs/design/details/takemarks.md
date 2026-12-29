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

The page's `#takemarks`, mock `takemarks`, `takemarksclose`, `takemarkslist`, `takemarksrec`, `takemarksclean`.

- **Each clipped peak is a mark of its own**, never wider than it was: a red line 1.5 wide from the middle of the waveform to the side it hit,
  a pale edge on both sides of it, and a head (a triangle 8 wide, 6 high) over the waveform. Peaks closer than a head share its room, a line each.
  Where a sample is wider than a pixel, the flat stretch is red instead of the line.
- An input's hole is a dashed line, or its true width where that is more; a gap in the playback a head in outline, with no line.
- **While recording** a mark comes at the moment it happens, on the take as it grows; the status line's count with it.
- `Take::clips` joins what clips within a quarter of a second: right for the count, too coarse for the marks. The recorder has to keep each
  stretch of clipped samples with its side, and hand them over while it records. A long distortion gives very many: join those less than a few
  milliseconds apart once there are thousands.
- Kept with the source, not the item, so that a trimmed or split take keeps the marks that are in it.
- The marks take no click. A line of the list brings its place into view.
- The rig should assert: a mark per peak in every row that shows the take, a mark in a recording that still runs, clearing is one undo step.

**Later, a proposal of its own** (Beer, 2026-12-29): touching up such a place, as a photo editor fills in what is taken out: a clipped peak drawn
round again from the wave on both sides of it, a hole filled from what is around it.

## Still to find out

- Whether real devices report an input's xruns: Core Audio's overloads may only reach the output's count.
