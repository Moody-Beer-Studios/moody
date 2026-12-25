# Record with your voice

Builder details for the design page's `#voice`. A proposal of 2026-12-25: nothing is built. The mock is `mock/46-voice.js`.

## The commands

A fixed list, each an action there is or that `#retry` brings. No model and no network.

| Said | While recording | Stopped | Action |
|---|---|---|---|
| stop | stops, keeps the take, back to its start | stops playing | `transport.toggle_record`, `transport.toggle_play` |
| pause | stops, keeps the take, the playhead stays | stops, stays | `transport.stop_and_return` or its opposite, as Space is set |
| again, redo | drops the try, records from the same start | takes the last take back and records again | `transport.retry` (`#retry`, not built) |
| another take | keeps the take, records from the same start | records from the last start | stop, then record there |
| record | – | from the playhead, or the range when one is on | `transport.toggle_record` |
| play | – | from the start of the last take, else the playhead | `transport.toggle_play` |
| next track, previous track | – | selects and arms it, disarms the ones armed | `track.select_next` / `_previous`, `track.toggle_arm` |
| from 9 to 17, no range | – | sets or clears the range | `range.set`, `range.clear` |
| go back | – | the playhead to the last take's start | `cursor.set` |
| take it back | – | undo; after a misheard *again*, the dropped try as a take | `edit.undo`, Capture's buffer |

- "Redo" is the musician's: do it again. It never means Redo of the undo history.
- A dropped try must be recoverable here. `#retry` deletes its file at once and leans on Capture: by voice, keep the file
  until the next recording is kept or the project closes.
- *Listen*, *next one*, *keep it* and *drop it* count while a result of `#agent` waits; a command for the take wins.
- *Moody* before a command is always allowed. A sentence after *Moody* that is no command goes to `#agent` as text; during
  a recording it is held until the recording stops.

## The window

- The sign: a button after record in the transport (`voice.toggle`, ⇧⌘V), accent when on, a 2-point level under it.
- The strip: 46 high at the foot of the lanes, at their left; words at 15 points. Heard: 66 high, the word at 26 and what
  it did at 15, for 2.2 s while recording and 3.2 s otherwise; *Say it again?* 2.6 s, and nothing is done. Its edge is the
  record colour while recording. It gives way to the conversation's line (`#agent`), which has the same place.
- Settings › Voice: microphone, when it listens, *Moody* first, a tone when heard, and the table of words.

## The microphone

- An input stream of its own, beside the recording's: its clock need not match, since nothing of it is placed in the song.
  When the chosen microphone is on the recording device, tap that input instead of opening it twice.
- Do not choose a Bluetooth microphone by itself: opening one switches many headphones to their low-quality mode.
- The take's end: the recogniser says where the word began. If the listening microphone is one that is recorded, the item
  ends 50 ms before it; the rest stays behind the edge, as post-roll does.
- *When I sing*: *Moody* is needed when an armed track records the input that listens.

## Recognising, as measured (2026-12-25)

Ready-made: sherpa-onnx's keyword spotter (zipformer trained on GigaSpeech, 3.3M weights, 5.2 MB at 8 bits; its model card
says Apache-2.0), which needs onnxruntime. Taught: convolutions over time on 40 mel bands, a window of 1.44 s, 233k weights
(0.9 MB, about a quarter of that at 8 bits), trained in 13 minutes on 4 cores. It fires when two looks in a row, 80 ms
apart, agree. Taught with 520 synthetic voices (Piper, LibriTTS-R) over GuitarSet (CC BY 4.0) by four players, small rooms
and noise. Tried with 40 other voices, guitar by two other players, and "stop" and other words from Google's Speech
Commands (CC BY 4.0). Threshold 0.85 for the taught one, 0.1 for the ready-made one.

| | Ready-made | Taught |
|---|---|---|
| Synthetic voices, no guitar | 75% (11 commands) | 100% (12 commands) |
| Guitar as loud as the voice | 47% | 98% |
| Guitar 5 dB louder | 35% | 89% |
| 200 real people saying "stop", no guitar | 48% | 78% |
| The same, guitar as loud | 29% | 72% |
| Heard in guitar with no voice | 0 in 26 min | 11 in 61 min, 3 of them words that count while recording |
| Heard in other single words by real people | few (2 in 11 min, partly synthetic speech) | 572 in 73 min |
| From the word's end to the answer, median | 0.45 s | 0.02 s |

- The two were not run on the same guitar clips except for the real "stop", so read the synthetic rows as a rough comparison.
- The last failing is the one to fix: other words are taken for commands (*stop*, *pause*, *play*, *again*). It has heard no
  real voice in training. At a threshold of 0.92 it is 238 in 73 min and real "stop" falls to 64%.
- A bare *Moody stop* was found far less often by the ready-made one than *stop*, so *Moody* has to be taught too.
- Not measured: bar numbers, Dutch, Beer's voice, a real room, the Mac's microphone.
- The system's own recogniser (macOS 26: `SpeechAnalyzer` with `DictationTranscriber`, on the device) is for the free
  sentences after *Moody*. Nothing of it is measured, and Linux has no counterpart. It can also stand in for the taught
  network if that does not get good enough.

## In the code

- The network in plain Rust, as `moody-analysis/src/polyphony/net.rs` does it: weights in a file, no runtime.
- Devices: `moody-engine/src/devices.rs`, `device.rs` (`Input`). Recording: `moody-ui/src/app/record.rs`.
- The transport's buttons: `moody-ui/src/topbar.rs`; the settings: `settingswindow.rs`.

## To build

1. The recogniser first, on its own: real recorded voices for the words there are, more speech that is no command, *Moody*
   and the numbers. Go on when, over guitar as loud as the voice, 95% of real commands are heard and a recording word is
   heard by mistake less than once in an hour of guitar and once in ten minutes of talk.
2. `transport.retry` (`#retry`), with a dropped try that can come back.
3. The listening stream, the sign, the strip, Settings › Voice.
4. The rig asserts, with words fed as sound to the simulated device: each word's effect on the project and undo; a word that
   does not count while recording changes nothing; an unsure one changes nothing; the take ends before the word.
5. *Moody, …* to `#agent`.
