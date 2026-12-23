# An input that is not there

Builder details for the design page's `#inputs`. Decided as drawn and built 2026-12-22.

## When an input is not there

- **Audio**: `first + count - 1` is more than the channels of the input device, or the device chosen by name is not
  connected or did not open. Moody then falls back on another device, whose input 1 is not the one that was meant: the
  track counts as without its input, and *Record from …* chooses the other device on purpose. The chosen one is opened
  again when it is back, unless a recording runs.
- **MIDI**: the track names a port that is not among the ports there are. A track that hears every port always has its
  input, and so has one that hears another track.
- *No input*, folders and the click have no sign: they record nothing by choice.

## How it is drawn

| | Its input is there | It is not |
|---|---|---|
| R, armed | filled, `armed` | the rest ground, a 1.5 line and a stroke from top left to bottom right in `armed`, the letter dim |
| R, not armed | as at rest | the letter faint, the whole at 55% |
| The input | `armed` on a 12% ground | no ground, a dashed 1 line in `armed`, the arrow short of the plug |
| Monitor | as it is | at 45% |
| Io's upper arrow | `armed` | as at rest |

The meter is as it is: nothing comes in, so it shows what the track plays, or nothing.

- The status line, in the record colour, while an armed track is in the way and nothing records. What is missing comes
  first, because the line is cut at its end: *No input 5 for “Guitar Left”: MacBook Pro Microphone has 1*, *Helix not
  connected: 2 armed tracks cannot record*.
- The top bar's record button is at 40%. A press on it, or `R`, flashes the R and the input of the tracks in the way, twice
  in 0.44 s: the words already stand in the status line, so repeating them would look as if nothing happened.
- The menu of inputs is a menu as every other (`kit::menu`, 270 wide), headed by the device and its count. The track's own input is first, struck out, *not on this
  device* or *not connected*; then what there is; then *Record from …* for each connected device that has the input
  (`audio.choose_input`); then *Input device…*, which opens Settings › Audio. A MIDI track's menu has only its own port
  on top, struck out.

## In the code

- `crates/moody-ui/src/inputs.rs`: `App::away` is the one answer to why a track's input is not there; the header, the
  status line (`stuck_says`), the record button, the menu (`around_inputs`), the io list and `R` (`refuse_stuck`) go by it.
  The input device is looked up once a frame: the open one, or before a track is armed the one in the engine's list that
  would open.
- `Engine::input_chosen_is_back` goes back to the chosen input device.
- The kit: `button::arm_away`, `head_input_away`, `flash`, on the sheet; `HeadIcon::InputAway`.
- MIDI ports are known once one track that takes MIDI was armed; before that its R is not faint.
- Tests: `crates/moody-ui/tests/it/window/inputs.rs`. The mock's states: `inputs`, `inputsmenu`, `inputsgone`, `inputslow`.
