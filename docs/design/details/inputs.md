# An input that is not there

Builder details for the design page's `#inputs`. A proposal (2026-12-22): nothing of it is built. What is: `R` refuses to
start while an armed track's input is a channel the open device does not have, and says which (PR 344).

## When an input is not there

- **Audio**: `first + count - 1` is more than the channels of the input device, or the chosen device is not connected.
- **MIDI**: the track names a port that is not among the ports there are. A track that hears every port always has its
  input, and so has one that hears another track.
- *No input*, folders and the click have no sign: they record nothing by choice.

## How it is drawn

| | Its input is there | It is not |
|---|---|---|
| R, armed | filled, `armed` | the rest ground, a 1.5 line and a stroke from bottom left to top right in `armed`, the letter dim |
| R, not armed | as at rest | the letter faint, the whole at 55% |
| The input | `armed` on a 12% ground | no ground, a dashed 1 line in `armed`, the arrow short of the plug |
| Monitor | as it is | at 45% |
| Io's upper arrow | `armed` | as at rest |
| The meter | the input | empty |

- The status line, in the record colour, while an armed track is in the way and nothing records. What is missing comes
  first, because the line is cut at its end: *No input 5 for “Guitar Left”: MacBook Pro Microphone has 1*, *Helix not
  connected: 2 armed tracks cannot record*.
- The top bar's record button is at 40%. A press on it, or `R`, flashes the R and the input of the tracks in the way, twice
  in 0.44 s: the words already stand in the status line, so repeating them would look as if nothing happened.
- The menu of inputs is headed by the device and its count. The track's own input is first, struck out, *not on this
  device* or *waiting for it*; then what there is; then *Record from …* for each connected device that has the input
  (`audio.choose_input`); then *Input device…*.

## In the code

- `App::input_lacking` (`crates/moody-ui/src/app/record.rs`): the refusal of today, for the first armed track. It reads
  `engine.input()`, which is the device that is open.
- The input device opens only once a track is armed. Before that, the channels are in `engine.devices()`
  (`DeviceInfo::channels`), with `devices::pick` for the device that would open; `engine.input_missing()` says that one was
  wanted and is not there. Devices are listed once a second only while one is wanted, so a faint R needs a list from when
  the window opens.
- `engine.midi_ports().inputs`: the MIDI ports there are.
- `timeline/header.rs` draws the header, `kit/button.rs` its R and input (`head_input`), `app/status.rs` the notices,
  `App::open_input_menu` the menu.

## To build

- One answer to "why is this track's input not there" on `App`, used by the header, the status line, the menu and `R`.
- The kit: the two new states of R and the one of the input, each on the sheet.
- The rig, with the simulated device: a track on input 5 of a device with one says so in `texts` before R is pressed, and
  R starts nothing; another device or input clears it; the same at a row of 24 points; a MIDI port that goes away.
- The mock's states: `inputs`, `inputsmenu`, `inputsgone`, `inputslow`.
