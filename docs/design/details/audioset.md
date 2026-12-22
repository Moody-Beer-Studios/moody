# Settings › Audio, laid out again

Builder details for the design page's `#audioset`. A proposal (2026-12-22): nothing of it is built. Mock part
`window-layout/mock/40-audioset.js`.

## What is on it

The place's line: *Of this computer, the same in every project*. The control column is 372 wide here, for the pickers, the
meters and the buffer sizes; the other places keep theirs.

| Row | Under its name | Its control |
|---|---|---|
| Output | rate · outputs, or *Playing on … until it is back* | the picker, naming the device that *System default* is; a meter an output; *Test sound* |
| Input | rate · inputs, or *Nothing can be recorded until it is back* | the picker; a meter an input, four to a line, with its level in dB when there is one; closed: *Check the levels* |
| Sample rate | | the picker, *device's own* beside the rate it is |
| Buffer size | one line on small against large | a button a size, those the device allows, first *Own · 512* |
| From playing to hearing it | *Through Moody, on a track that is monitored* | *about 57 ms* |
| Load | with dropouts: since when | dropouts, a bar, the percentage; with dropouts *Use 128*, the next larger size |
| Round trip | what it is for | *measured · the devices report 35.1*, or *as the devices report*; the figure; *Measure* |
| Render ahead, When playback stops | as short as said in the mock | as built |
| MIDI inputs, outputs | | the names; to Settings › MIDI once `#velocity` is decided |

- *Dropouts* is the word in the window for xruns.
- An action's name shows on the row under the pointer or highlighted by the keys, in every place of Settings. The search
  still finds it.
- The delay from playing to hearing is the round trip and two buffers. The device's safety offsets are not in that sum, so
  it says *about*.
- The input is not opened by the page itself: that turns on the system's microphone light, may ask for permission, and
  makes Bluetooth headphones play at call quality. *Check the levels* opens it until the window closes or leaves the place.
- *Not connected* is the wording of `#inputs`.

## In the code

- `settingswindow.rs`: `now_lines`, `audio_lines`, `playback_lines`, and `Line`'s kinds, which are one line of text with
  one control each.
- `App::audio_choices` and `App::buffers` (`audio.rs`): the devices, rates and sizes offered.
- `Engine::take_input_peaks`: a peak a channel. `app/mod.rs` already takes them once a frame, so the page reads what is
  kept there and never takes them itself.
- `Engine::load`: the load's average since the stream started, the xruns, the buffer the device asked for.
- `App::round_trip_now` gives a measured figure only. The reported one is in the engine (`device.rs`, `coreaudio.rs`).

## To build

- Rows with a meter, a row of sizes and a second line under the picker; the meters from the kit.
- The reported round trip from the engine to the window, on every platform that has it.
- A peak for each output of the device, and the test sound: a soft tone on each output in turn, past the monitor's level,
  refused while recording.
- The load over the last second or so, rather than since the stream started, so that it answers a change of size.
- The rig, with the simulated device: *System default* names its device in `texts`; eight inputs have eight meters and the
  one with a signal moves; another size changes the delay; `simulate_xrun` shows *1 dropout* and *Use …*, which sets it;
  a device removed says *not connected* and comes back; the input stays closed until *Check the levels*.
- The mock's states: `audioset`, `audiosethelix`, `audiosetdrops`, `audiosetgone`, `audiosetclosed`.
