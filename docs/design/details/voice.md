# Record with your voice

Builder details for the design page's `#voice`. Decided and built 2026-12-25, but for sentences to `#agent`. The mock is
`mock/46-voice.js`.

## The commands

A fixed list, each an action there is. The sound goes nowhere.

| Said | While recording | Stopped | Action |
|---|---|---|---|
| stop | stops, keeps the take, back to its start | stops playing | `App::keep_until`, `transport.toggle_play` |
| pause | stops, keeps the take, the playhead stays | stops, stays | `App::keep_until`, or a stop that does not return |
| again, redo | drops the try, records from the same start | takes the last take back and records again | `transport.retry` (`#retry`) |
| another take | keeps the take, records from the same start | records from the last start | stop, then record there |
| record | – | from the playhead, or the range when one is on | `transport.toggle_record` |
| play | – | from the start of the last take, else the playhead | `transport.toggle_play` |
| next track, previous track | – | selects and arms it, disarms the ones armed | `track.select_next` / `_previous`, `track.toggle_arm` |
| from 9 to 17, no range | – | sets or clears the range | `range.set`, `range.clear` |
| go back | – | the playhead to the last take's start | `cursor.set` |
| take it back | after *again*: this try stops, the dropped one lands as a take | the dropped try as a take, else undo | `transport.bring_back`, `edit.undo` |

- "Redo" is the musician's: do it again. It never means Redo of the undo history.
- *Listen*, *next one*, *keep it* and *drop it* count while a result of `#agent` waits (`jobs.rs`), and not while recording.
- *Moody* before a command is always allowed. A sentence after *Moody* that is no command is not understood yet: it will go
  to `#agent` as text, held during a recording until it stops.
- The range goes up to where the second bar starts: *from 9 to 17* is eight bars.
- A command is its words alone: 0.7 s without other speech before it and 0.24 s of quiet after it, 0.6 s when more could
  follow (*from nine to twenty …*), 1 s after half of one (*from nine to …*). A *from* or a *to* that was not heard is
  done without: *nine to seventeen*, *from nine, bar seventeen*. So "we could stop here" stops nothing.

## The window

- The sign: a button after record in the transport (`voice.toggle`, ⇧⌘V), accent when on, a 2-point level under it.
- The strip: 46 high at the foot of the lanes, at their left; words at 15 points. Heard: 66 high, the word at 26 and what
  it did at 15, for 2.2 s while recording and 3.2 s otherwise; *Say it again?* 2.6 s, and nothing is done. Its edge is the
  record colour while recording. It is there while the microphone is open, and takes no press but on *All words*.
- On or off is not kept: it is off when Moody starts.
- Settings › Voice: microphone, when it listens, *Moody* first, a tone when heard, and the table of words.

## The microphone

- An input stream of its own (`moody-engine/src/ear.rs`), beside the recording's: its clock need not match, since nothing of
  it is placed in the song. When it is the recording's own device that is opened a second time.
- With none chosen: the computer's own by its name, else the system's default that is not the one recording, never one that
  is known to be on Bluetooth: opening one switches many headphones to their low-quality mode.
- The take's end: the recogniser says when the first word began, and the item ends 50 ms before it; the rest stays behind
  the edge, as post-roll does. So it does whichever microphone listens: the hands are done playing.
- *Moody* first, *singing*: needed when an armed track records the input that listens.
- Tried again a second after it went away, and 5 s after it could not be opened.

## Recognising, as measured

`tools/voice/measure.py`, on voices and guitar players the network was not taught with. The share heard well enough to be
done, with no guitar, one as loud as the voice, and one 5 dB louder than it:

| | none | as loud | 5 dB louder |
|---|---|---|---|
| Commands, computer voices | 98 % | 91 % | 80 % |
| Bar numbers ("from nine to seventeen"), computer voices | 87 % | 51 % | 35 % |
| "Stop", real people told to say it | 92 % | 89 % | 81 % |
| Stop, again, pause, real people, most cut out of a sentence | 84 % | 67 % | 49 % |

- Taken for another command: at most 1 in 100, but bar numbers 3, 8 and 10 in 100. The strip shows what was understood.
- Guitar alone, 61 minutes: nothing heard. Other words said one by one, 60 minutes on end: 28 words that count while
  recording. Sentences written to have the commands in them, 17 minutes: 6.
- From the end of a command to the decision: 0.42 s in the middle, 0.71 s for the slowest tenth.
- The aim was 95 % with a guitar as loud as the voice: 91 % is what this size of network came to. A guitar in headphones or
  through an interface is far under that.
- Not measured: Beer's voice, a MacBook's microphone in a room, Dutch.


## Before it was built: which kind of recogniser (2026-12-25)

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

- The recogniser: `moody-analysis/src/voice.rs` (what counts as a command, and its thresholds), `voice/net.rs` (the network
  in plain Rust, no runtime), `voice/words.rs` (words to commands), `voice/weights.i8` (394 KB). Taught and measured with
  `tools/voice/`.
- The microphone: `moody-engine/src/ear.rs`, `Engine::listen` and `take_ear`; `sim_say` speaks into the simulated one.
- What a command does, the listening thread, the strip: `moody-ui/src/voice.rs`. Its look: `moody-draw/src/kit/voice.rs`.
- Tests: `moody-analysis/tests/it/spoken.rs`, `moody-ui/tests/it/window/voice.rs`, with the clips in
  `moody-analysis/tests/files/voice`.

## To build

- *Moody, …* to `#agent` as text (`agent.ask`): it needs a recogniser of whole sentences, which this one is not.
- Not measured: Dutch, Beer's voice, a real room, the Mac's microphone.
