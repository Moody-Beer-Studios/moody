# A velocity curve for each MIDI input

Proposed on the design page, `#velocity` (2026-12-17, after Beer asked whether Moody has one: it has none). Mock
part `window-layout/mock/32-velocity.js`, demos `velocity` and `velocityfixed`.

## What it is

- Settings gains a place *MIDI*, after *Audio*: the MIDI inputs Moody sees (the list the Audio place shows as
  "MIDI inputs"), and for the one chosen its curve.
- A curve: *Light*, *Even*, *Heavy*, *Fixed*, or the user's own (the handle dragged). In the mock, heard =
  softest + (loudest − softest) · (played / 127)^(2^−bend), rounded, 1 to 127; bend +0.9 is Light, 0 Even, −0.9
  Heavy, −2 to +2 by the handle (a drag the picture's height is 4). Fixed gives every note-on one velocity.
- The picture (300 × 230 in the mock): played along, heard up, a dashed diagonal for Even, the last eight notes as
  dots (the newest larger). A press on it plays a note at the velocity under the press. Softest and Loudest are rows.
- Kept in this machine's settings (`settings.json`, beside the audio device), by the input port's name; a new
  input starts Even.

## In the code

Nothing yet. A track's MIDI input is `MidiIn` (port, channel, track) in moody-model; ports are opened in
`moody-ui/src/midi.rs` and read in `moody-engine/src/midi_io.rs` (note-ons and offs at line ~600). The curve would
be applied there, per port, before the message is heard, captured or recorded, so that items hold the velocities
heard.

## To build

- A setting per input port (name → shape, bend, softest, loudest, fixed); Settings › MIDI with the picture.
- Applied in `midi_io.rs` to note-ons only (velocity 0 stays a note-off; note-off velocity and controllers pass).
- The rig: a note-on of 64 through a Light curve arrives at the instrument and in the recorded item as the curve's
  value; Fixed gives every note the fixed value; a note-on with velocity 0 is still a note-off.
