# Run Moody's actions by MIDI

GitHub issue 420. A footswitch, a pad or a program change runs any action a key can. What it does and the file are built;
binding one from the window is the design page's `#midiactions`.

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

## In the code

- `moody-ui/src/midikeys.rs`: reading them, which one answers, what a tap is (`Stands`), and running them with the next frame's keys.
  `Keymap::midi` has them.
- `moody-ui/src/mixer/ties.rs`: `follow_ties` hears every message and `control_does` asks the ties first.
- `moody-engine/src/midi_io.rs`: `TakenMidi`, what no track hears (the tied notes too); `Engine::set_midi_waker`, so that a tap does not wait
  for the idle window's next frame.
- `moody-ui/tests/it/window/midi_actions.rs`, on simulated MIDI.

## Still to find out

- With a real footswitch: what it sends, and whether the delay from tap to recording is felt.
