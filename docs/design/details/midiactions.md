# Run Moody's actions by MIDI

GitHub issue 420. A footswitch, a pad or a program change runs any action a key can. It is bound
from the window (the design page's `#midiactions`) or in the file.

## What it does

- A binding is a `[[midi]]` of `keymap.toml`, beside the keys, and as they are this computer's: `message` (`cc 64`, `note 36`,
  `program 5`, as sent, from 0), `action`, `args`, and to narrow it `input` (the port's name) and `channel` (1 to 16).
- **One tap, once.** A note is pressed when struck; a controller when it comes to 64 or more. `on = "release"` runs it on the way
  up, and one control may have an action for each way. `on = "both"` is for a switch that stays down until the next tap. A switch that
  sends only 127, at each tap, is pressed by each; the same value again within 0.1 s is one tap.
- **One binding answers a message**: one that names the input before one that does not, then one that names the channel. Two that
  could both answer are reported, and the first stays.
- **Kept from the tracks:** what is bound is neither heard on an armed track nor recorded or captured, on whichever inputs and channels it
  listens to. All else reaches them.
- **A tie comes first** (`midilearn.md`): a control that plays a value of the open project runs nothing. While a value is learnt, or a
  controller laid out, no action runs.
- What cannot run says why in the status line, as from a key. A dialog does not stop it: hands are elsewhere.
- An action must have all it needs in `args`, since a footswitch cannot be asked for the rest. `cursor.glide` goes with a held key and is
  refused.
- Moody's own port (the trackpad, a Piano's face, the drawn controller's untied pads) runs nothing, unless named. A drawn pad that is bound
  runs its action when pressed on the screen.

## Bound from the window

- **Where an action waits for its key** (Settings › Keys, `⌘B` in the palette) a switch counts too: a note struck, a controller that comes to
  64 or more, a program change. All MIDI is heard for it then, and nothing is run, tied or drawn by it. Moody's own port is not a switch.
- **A new one** listens to the input and channel it came from, on the press. One that runs something else is asked for a second tap, and
  then every binding that heard it gives way; one for the release on the same input and channel stays. A switch that plays a value of
  the open project is bound, and it is said that here it goes on playing that.
- **Its tag** stands left of the key (`kit/tag.rs`, `before`): what it sends, and `let go` or `each tap`. Its menu changes `on`, `input` and
  `channel` in the file, or takes the `[[midi]]` out; comments stay. *From …* is the input it is bound on, else the one heard last.
- **With options:** `⌘B` on an action that needs some asks for them first; `⌘B` again binds it with them, a key as well. A switch with options has a
  line of its own in Settings, under the action.
- **A drawn pad** (or button, or knob's press) that waits offers *Run an action…*: the palette then gives the action to the pad in place of
  running it. The pad shows the action's name over *Moody*; a press on it opens the menu. A value tied to the pad comes first.

## In the code

- `moody-ui/src/switches.rs`: what waits, taking a switch, the menu of its tag and `keymap.set_switch`, which the menu runs.
  `keymap.rs` writes the file (`write_midi`, `change_midi`).

- `moody-ui/src/midikeys.rs`: reading them, which one answers, what a tap is (`Stands`), and running them with the next frame's keys.
  `Keymap::midi` has them.
- `moody-ui/src/mixer/ties.rs`: `follow_ties` hears every message and `control_does` asks the ties first.
- `moody-engine/src/midi_io.rs`: `TakenMidi`, what no track hears (the tied notes too); `Engine::set_midi_waker`, so that a tap does not wait
  for the idle window's next frame.
- `moody-ui/tests/it/window/midi_actions.rs`, on simulated MIDI.

## Still to find out

- With a real footswitch: what it sends, and whether the delay from tap to recording is felt.
