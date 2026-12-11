# Drop the take, record again

Builder details for the design page's `#retry` (one key drops a take that went wrong and records again from the same
place). A proposal of 2026-12-11, not built; mock states *Recording, the third try* and *Just stopped: ⌘. takes it
back* (⌘. works in the mock).

The idea came from Nota's *Discard and retry take* (⌘.); only the idea is taken, not its code.

## The design

- **`transport.retry`, ⌘.**, also in the Transport menu and the palette (*Drop the take and record again*; words:
  retry, again, discard, redo take, start over).
- **While recording or in pre-roll**: what this recording made on every armed track (audio and MIDI, loop passes,
  automation written) is dropped, no undo step; the playhead goes back to where the recording started; from a
  standstill the pre-roll plays again (2 bars) and recording comes in where it did; started while playing, it
  goes back to where record was pressed with the pre-roll before it. The take lanes it would have made are never
  made.
- **With a range to punch into**: back to the pre-roll before the range.
- **Loop recording**: drops the pass being recorded and starts that pass again from the loop's start; the passes
  already made stay.
- **Just after a recording stopped**, when the last undo step is that recording: ⌘. takes it back as undo does
  (⌘Z brings it back; the redo side keeps it) and records again from the same start, pre-roll and all. After any
  other step, ⌘. says *nothing was recorded since* and does nothing.
- **The status line counts the tries** while recording: *Try 3 · recording Guitar Left, Guitar Right · ⌘. drops it
  and starts again*. The count starts again when the playhead or the armed tracks change.
- **A dropped try's file** is deleted at once (nothing refers to it: S-2 allows removing a recording no step
  knows). **Capture** (⇧R) should still hold the input it heard, for as long as Capture holds, so a try dropped too
  fast can come back as a take (to check: whether Capture's buffer keeps running while recording).
- **Feel**: the jump back must not click (to check against how the engine stops today). Whether the pre-roll's restart is quick
  enough is for Beer's hands, not the rig.

## In the code

- Recording: `crates/moody-ui/src/app/record.rs` (`toggle_record`, `stop_recording`, `finish_recording`, `capture`),
  `crates/moody-engine/src/recorder.rs` (what is being written, `capture_held`), `crates/moody-core/src/record.rs`.
- Keys: `crates/moody-ui/src/keymap.rs` (⌘. is free today); the command in `crates/moody-ui/src/commands.rs`.
- The status line's message while recording: `crates/moody-ui/src` status piece (*Recording 2 tracks: …*).
- The mock: `window-layout/mock/27-retry.js`.

## To build

1. The engine: drop the files being written and start again at a position, without stopping the device.
2. `transport.retry` while recording (and in pre-roll, and in a loop, and punched), and just after one.
3. The status line's try count.
4. The rig asserts (with `record` on the simulated device): ⌘. while recording leaves no take lane and no undo step
   and the playhead is back at the start; after a stop, ⌘. leaves the lanes as before the take, ⌘Z brings the take
   back; after another step ⌘. changes nothing and says so; in a loop the earlier passes stay. A listening case
   for the jump back (no click).
