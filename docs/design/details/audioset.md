# Settings › Audio, laid out again

Builder details for the design page's `#audioset`. Decided and built on 2026-12-22. Mock part
`window-layout/mock/40-audioset.js`.

## What is on it

The place's line: *Of this computer, the same in every project*. The control column is 372 wide here, for the pickers, the
meters and the buffer sizes; the other places keep theirs.

| Row | Under its name | Its control |
|---|---|---|
| Output | rate · outputs, or *Playing on … until it is back* | the picker, naming the device that *System default* is; a meter an output; *Test sound* |
| Input | rate · inputs, or *Recording from … until it is back* | the picker; a meter an input, four to a line, with its level in dB when there is one; closed: *Check the levels* |
| Sample rate | | the picker, *device's own* beside the rate it is |
| Buffer size | one line on small against large | a button a size, those the device allows, first *Own · 512* |
| From playing to hearing it | *Through Moody, on a track that is monitored* | *about 57 ms* |
| Load | with dropouts: since when | dropouts, a bar, the percentage; with dropouts *Use 128*, the next larger size |
| Round trip | what it is for | *measured · the devices report 35.1*, or *as the devices report*; the figure; *Measure* |
| Render ahead, When playback stops | as short as said in the mock | as built |
| MIDI inputs, outputs | | the names, or under the title when they are long; to Settings › MIDI once `#velocity` is decided |

- *Dropouts* is the word in the window for xruns.
- An action's name shows on the row under the pointer or highlighted by the keys, in every place of Settings. The search
  still finds it.
- The delay from playing to hearing is the round trip, two buffers and the 3 ms the monitoring keeps in hand
  (`moody_engine::MONITOR_MARGIN`). The device's safety offsets are not in that sum, so it says *about*.
- What the devices report is known once the input has been open; before that, and without a measured figure, the round trip
  and the delay say *known once the input is open*. A figure seen is kept for the pair until Moody closes.
- *Own* names its size once the device has run at it.
- There is no room for *Reset* beside these boxes: the lists and the row of sizes have the default, and `⌘R` puts it back.
- The input is not opened by the page itself: that turns on the system's microphone light, may ask for permission, and
  makes Bluetooth headphones play at call quality. *Check the levels* opens it until the window closes or leaves the place.
- *Not connected* is the wording of `#inputs`.

## Where the app differs from the mock

- **An input that is gone** is not silence: the engine records from the system's default input until the chosen one is back,
  so the row says *Recording from … until it is back* where the mock says *Nothing can be recorded*. `#inputs` may change
  what the engine does.
- The buffer sizes and *When playback stops* are drawn as the other settings' choices are: parts of one box, not buttons apart.

## In the code

- `settingswindow.rs`: `device_lines`, `delay_lines`, `playback_lines`, `port_lines`; `Line`'s `note`, `aside`, `options`,
  `meters`, `bar` and `buttons` (`Act`); `draw_meters`; `AUDIO_W` 372. `kit/meter.rs`: `across`.
- `app/status.rs`: `watch_devices` keeps the peaks (they fall 20 dB a second), the load of the last second (`load_now`, the
  status line's too), what each pair of devices reported and each output's own buffer. `App::check_levels` opens the input
  while the place shows. `app/measure.rs`: `round_trips`.
- Engine: `take_output_peaks`, `reported_round_trip`, `test_sound`, `testing_sound`; `processor.rs`: `play_test`, `TEST_SECS`
  0.5 an output at -20 dBFS, past the monitor section, stopped when a recording starts; `METERED` 32 outputs have a meter.
- `feedback.rs`: the window's drawing and start times are a line of the log when the feedback window opens.
- Tests: `moody-ui/tests/it/audiosettings.rs`, `window/settings.rs`, `audio.rs`; `moody-engine/tests/it/outputs.rs`
  (`the_test_sound…`, `the_round_trip_the_devices_report…`), `listen.rs` (the listening pack's `test_sound`).
