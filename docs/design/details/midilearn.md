# Play an effect's settings by MIDI

The design page's `#midilearn`, decided 2026-12-24 and built after `#fxpanels`. Beer: "I hadn't thought of 'midi learn' yet, but how could we
integrate that here? Especially the sliders with 2 handles". It stands on `#fxpanels` (its rows and its bar with two
ends) and takes what the Pedal board has (`guitar.md`, *Control by MIDI*) to every built-in. Mock part
`window-layout/mock/44-midilearn.js`; the controller drawn there is the mock's, not Moody's.

## What it is

- **Learning** is a state of one effect's window, begun by the MIDI button in its bar (before the track's chip, which keeps
  only its colour where there is no room). A press on a value then picks it instead of moving it; the next control that
  comes in is tied to it, and the next value without a tie waits. The knob just tied is not heard as a new one: it plays
  its value on. Only another control ties the next. Escape, the button, or closing the window ends it; what was tied stays.
- **From a right click** only what was asked is learnt, and learning ends by itself.
- **A bar with two ends** is two values, so two ties: within 16 points of an end it is that end, outside them the nearest,
  between them both. A knob that would push an end past the other stops there. **Both** is a tie of its own: it keeps the
  distance between the ends (in octaves) and goes from the lowest to the highest place where both keep to their ranges.
  It takes the place of the ends' own ties, and they of it.
- **Time:** a knob plays what the row shows, the note or the row's own time.
- **Catch** (the default for a new tie; one made before keeps jumping): the value follows once the control has passed it, or
  come within 1 % of it. A value changed by anything else is caught again. The ring is where the control stands, once it
  has been heard. Choices and switches never wait.
- **A knob without ends** sends steps, not a place: the value goes on from where it is, so it never catches and shows no ring.
  127 steps go over the reach, as a knob with ends has; four go from one choice to the next; on a switch right is on and
  left off. Quicker turns send bigger steps. Below, *Steps*, for how it is known.
- **A note** turns a switch over, or holds it on only while it is down (the default for the Stutter's Hold); takes the next
  choice, round to the first; and on a bar goes from one end of the reach to the other, as on the board today.
- **One control may play several values.** Learning one that already plays something says so.
- **The tag** says `CC 21` or `Note 36`; the EQ's three columns only the number. `↔` stands before one that plays both ends.

## In the code

- `moody-model/src/board.rs`: `Tie` (`key`, `with` for both ends, `port`, `channel`, `control`, `low`, `high`, `catch`, `held`), kept in
  `Board::ties` or, for any other built-in, `FxSlot::ties` (`FxSlot::ties()` gives either); `PresetFx::ties`. What an older
  project lacks reads as it played: it jumps, and is not held.
- `moody-core/src/ties.rs`: `fx.tie_midi`, `fx.untie_midi`, `fx.set_midi_range`, `fx.set_midi_play`. One tie a value; a control may
  play several. They took the place of the board's own three.
- `moody-engine/src/midi_io.rs`: `ControlIn` (controllers, notes struck and let go, pitch bend), `Engine::listen_controls` and
  `controls`; `Engine::set_tied_notes`: a note that plays a value reaches no armed track, no recording and no step input.
- `moody-ui/src/mixer/ties.rs`: `Learning`, the order of the values (`goals`: the panel laid out with room for all its rows),
  `goal_at` (what a press or a right click is on), `follow_ties` (every frame, whether or not a window is open), `Knob::turn` (the catch),
  `put_tied` (a preview, one undo step 0.4 s after the last move; where the value is automated it is written, and let go, as
  a drag is; while something is dragged MIDI waits), `value_lines` (the menu).
- `moody-ui/src/mixer/tiepanel.rs`: the panel of a tag, 250 wide. A double click on its reach gives the whole range back.
- `moody-draw/src/kit/tag.rs`: the tag, the ring, the ground of a learning row, the bar's button. `panel::Row::tags_in` and
  `PairRow::tags_in` say where a row's tags are, for the drawing and the press.

- `moody-model/src/steps.rs`: `Steps`, kept in `Tie::steps`; `fx.set_midi_steps`. `Steps::read` reads a value as steps,
  `Steps::told` tells steps from places. `App::play_steps` in `ties.rs` moves the value.

## Steps

No message says that a knob has no ends, nor how it writes its steps. Four ways are read:

| | Right | Left | Who |
|---|---|---|---|
| around 64 | 65, 66… | 63, 62… | MiniLab II "Relative 1" |
| around 0 | 1, 2… | 127, 126… | MiniLab II "Relative 2" |
| around 16 | 17, 18… | 15, 14… | MiniLab II "Relative 3" |
| a bit for left | 1, 2… | 65, 66… | Mackie and others; one with the bit for right is turned round with *Down* |

The MiniLab's are from what searches quote of its manual (61–63 and 65–67, 125–127 and 1–3, 13–15 and 17–19), not tried on one.

- **While learning** a controller whose first value is within 3 of one of the middles is not tied at once: *turn it a little
  further*. A value that comes twice, or that goes back and forth over a middle it never sends, is a step. A knob with ends never does
  either; five values that do neither are places. 127 alone may be a knob at its end, so it takes three; on a switch it is a button.
- **While playing** a value that the way kept never sends corrects it (an undo step of its own). So one whose bit is for left,
  learnt turning left, goes right until it is turned back once.

## As built, where the page leaves it open

- Every built-in with rows has it: the instruments' too (a Drum machine's selected pad's), which the page asks about. Not
  plug-ins, faders and the monitor's fx, which are this computer's and not the project's.
- The knob just learnt is known to stand where it was turned to: the ring shows at once, and it catches from there.
- A pad on a time that shows its note takes the next note, round to the first and not to *Off*.
- Where a tag has no room its number stands alone, then the row's name gives way. A row of choices with a tag may become
  a drop-down. A waiting EQ column says *turn a knob* in place of its name.
- `tests/it/window/midi_learn.rs` in moody-ui has what the rig asserts, on simulated MIDI.

## Still to find out

- With a real controller: how catching feels, whether a frame's pace is enough for a quick turn, and whether 127 steps over the
  reach is the right pace for a knob without ends.
