# Drop the take, record again

Builder details for the design page's `#retry` (one key drops a take that went wrong and records again from the same
place). Decided 2026-12-25, along with `#voice`, whose "again" it is; built. Mock states *Recording, the third try* and
*Just stopped: ⌘. takes it back* (⌘. works in the mock).

The idea came from Nota's *Discard and retry take* (⌘.); only the idea is taken, not its code.

## The design

- **`transport.retry`, ⌘.**, also in the Transport menu and the palette (*Drop the take and record again*).
- **While recording or in pre-roll**: what this recording made on every armed track (audio and MIDI) is dropped, no undo
  step; the playhead goes back to where it was when the recording was asked for, and recording starts again as `R` from a
  standstill does: the pre-roll plays, a range is punched into. The take lanes it would have made are never made.
- **Loop recording**: the passes played to the end land, as one undo step; the pass that was stopped is dropped, and it
  starts again from the pre-roll before the loop.
- **Just after a recording stopped**, when that recording is the last undo step: ⌘. takes it back as undo does (⌘Z
  brings it back until the next take is kept) and records again from the same start. The steps the session makes itself once
  a take is analysed (its attacks fitted, its level matched, the grid fitted) belong to the recording. After any other
  step, ⌘. says *nothing was recorded since* and does nothing.
- **The status line** says what is recorded and the key: *Recording Guitar Left · ⌘. drops it and starts again*, and from
  the second try on *Try 3 · recording …*. A recording started with `R` is the first try again.
- **Bring back the dropped try** (`transport.bring_back`, Transport menu and palette, no key): the last try dropped lands as
  a take. While the next one runs that one stops and is dropped in its place, so it can come back in turn.
- **A dropped try's file** stays until the next recording is kept, another try is dropped, or the project closes; then
  it is deleted, as nothing refers to it. A try stopped in its pre-roll has nothing, and leaves the one before it.
- **Feel**: the jump back fades out and in as a stop and a start do (listening case
  `listen-transport/a-try-dropped-and-started-again`). Whether the pre-roll's restart is quick enough is for the hands,
  not the rig.

## In the code

- `crates/moody-ui/src/app/retry.rs`: `retry`, `bring_back`, `Ended` (what a recording made before it is on a track),
  `Landed`, `Dropped`, the status line's text. `app/record.rs`: `finish_recording` is `end_recording`, then `land`.
- `crates/moody-core/src/session.rs`: `last_step`, `undos_to`, `redos_to`.
- Tests: `crates/moody-ui/tests/it/window/retry.rs`.
- The mock: `window-layout/mock/27-retry.js`.
