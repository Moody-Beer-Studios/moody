# Plug-ins in a helper process: spike

Throwaway. Answers one question: can Moody host a plug-in in a process of its own, so that
loading it, its editor and its crashes stay out of Moody's window, without the audio
paying for it? Tried with Helix Native (VST3) and Moody's own test plug-ins, on an M-series
Mac (4 fast cores, 4 slow), macOS 15.

No audio device is opened: the "audio thread" is a real-time thread that wakes once a block,
as a device's would. Every crate is one the workspace builds already (`--offline` builds).

    cargo build --release --offline
    B="/Library/Audio/Plug-Ins/VST3/Line 6/Helix Native.vst3"
    target/release/moody-host-spike check BUNDLE.clap           # same sound as in process?
    target/release/moody-host-spike hop "$B" --join             # what a block through a helper costs
    target/release/moody-host-spike crash "$B"                  # kill the helper while it plays
    target/release/moody-host-spike mem "$B" --instances 3      # memory of instances sharing a process
    target/release/moody-host-spike demo "$B" --mode panel      # the editor, for hands (see below)

`hop` takes `--block 64,128`, `--secs N`, `--instances N` (helpers one after another in a
block), `--parallel` (all asked before any is waited for), `--workgroup` (the host's thread
in an audio workgroup), `--join` (the helpers' threads in it too), `--spin-host µs`,
`--spin-helper µs`, `--load N` (threads burning cores), `--no-baseline`.

## How it is made

- The helper is this same binary run as `helper`. It holds one plug-in through
  `moody-plugins` as it is (`PluginHandle`, `PluginFx`), runs AppKit on its main thread and
  has one audio thread.
- Talk is lines of JSON over the helper's stdin and stdout (`remote.rs`, `helper.rs`).
  When the host goes, stdin closes and the helper exits.
- Audio is one block in shared memory (`shm.rs`). The host copies a block in, bumps a word
  and wakes the helper; the helper plays it in place, bumps another word and wakes the host.
  The words are futexes (`os_sync_wait_on_address`, macOS 14.4), so a wait takes a deadline
  and neither side allocates or locks.
- The host's wait has a deadline. A helper that misses it gives a silent block, and is not
  asked again until it has caught up.

## What was found

All at 48 kHz, in µs, over 10 to 20 seconds a row.

**The sound is the same.** 25 600 frames through the test gain in a helper are bit for bit
the frames it gives in process, and it reports the same latency.

**A hop costs about 10 µs, when the helper's thread is in the host's workgroup.** Helix
Native, 64 frames (a block is 1333 µs):

|                                        | p50 | p99 | p99.9 | max |
|----------------------------------------|----:|----:|------:|----:|
| the plug-in, in process                |  86 | 106 |   116 | 183 |
| the plug-in, in a helper               |  87 | 111 |   126 | 159 |
| the hop (there and back)               | 9.5 |  18 |    23 |  26 |
| the hop, 128 frames                    |  14 |  19 |    23 |  29 |
| the hop, all cores busy (`--load 8`)   | 4.6 | 7.9 |    10 |  14 |

That is under 1% of a 64-frame block for a plug-in, 2% at the worst seen. Nearly all of it
is waking the helper's thread; the way back is free while the host spins for the answer
(`--spin-host 200`) and 5 to 10 µs when it sleeps.

**The workgroup is not optional.** macOS runs a real-time thread fast only when it knows
the thread works toward an audio deadline: a device's thread is in the device's workgroup.
With the host's thread in a workgroup and the helper's not:

|                                        | p50 | p99 | p99.9 | max |
|----------------------------------------|----:|----:|------:|----:|
| the plug-in, in a helper, not joined   | 216 | 364 |   450 | 597 |
| the hop, not joined                    |  30 |  50 |    64 |  95 |

Two and a half times slower. The helper's thread can join the host's workgroup: the host
hands it a mach port of the workgroup (`os_workgroup_copy_port`, a name checked in with the
bootstrap server, `os_workgroup_create_with_port` in the helper: `ports.rs`). It worked the
first time and is what the first table was measured with.

**Several helpers.** 64 frames, joined:

|                                        | p50 | p99 | p99.9 | max |
|----------------------------------------|----:|----:|------:|----:|
| a block through 8 test gains in a row  |  59 |  78 |    89 | 109 |
| a block through 4 Helix in a row       | 373 | 427 |   464 | 668 |
| a block through 4 Helix at once        | 187 | 219 |   230 | 259 |

A hop in a chain is 3 µs: the cores are awake. Asked at once, four helpers take half the
time of four in a row: plug-ins in helpers run on other cores for free, if the engine asks
before it waits. Moody's engine plays on one thread today.

**A crash costs one silent stretch, not the session.** Helix Native's helper killed with
`SIGKILL` while it played 64-frame blocks:

- the audio thread gave silence from the next block (0.7 ms); no block ran over (the
  longest took 1240 µs of 1333, with a deadline at three quarters of the block);
- the host saw the process gone after 35 ms;
- a new helper had the plug-in loaded with its state, and sound was back, 2.2 s after the
  kill (2.0 s of it is Helix Native's own loading).

Its state (93 445 bytes, read in 10 to 15 ms) read back from the new helper is byte for
byte what was restored.

**Loading stays out of the window.** While the helper loaded Helix Native (2.0 s) the
stand-in window took 330 turns of its event loop, the longest gap 30 to 43 ms (the same gap
shows with a plug-in that loads in 1 ms: it is the window coming up). In process, Helix
Native's `initialize` alone holds Moody's main thread for 1.8 s (ARCHITECTURE §8).

**The editor opens from the helper, and can be looked at.** Helix Native's editor
(1034 × 684) opened in a window of the helper's in 0.5 s, and a picture of it taken inside
the helper (`cacheDisplayInRect`, `--snap`) shows all of it: presets, signal chain, amp
controls. So third-party editors can be looked at in tests after all.

**Memory.** A helper with Helix Native is 860 MB. In one process the first instance is
851 MB and every further one 567 MB: a helper for every instance costs about 285 MB an
instance more than a helper for all instances of one plug-in.

## What it does not tell

- **Focus, by hand.** Nobody has clicked or typed in the editor yet: the stand-in could
  not be made the active app from a background shell, and an unbundled binary cannot be
  driven by computer use. See below.
- **A device's own workgroup.** The workgroup here is one made without a device
  (`AudioWorkIntervalCreate`). A device's is another object from the same family
  (`kAudioDevicePropertyIOThreadOSWorkgroup`); handing that one over is untried.
- **A changed state after a crash.** Only a fresh instance's state was compared. Helix
  Native's parameters are knobs that do nothing until a preset assigns them, so a moved
  parameter proved nothing. The host must also keep a recent copy of the state: at 10 to
  15 ms a read, after every change the plug-in reports is affordable.
- **Everything but audio in the block.** Parameter changes, notes, the transport and
  mono are not in the shared block yet, and a plug-in that asks for a restart (a latency
  change) is only reported.
- **A sandbox.** Checking a name in with the bootstrap server works for an app that is
  not sandboxed, as Moody is.
- **Windows and Linux.** The futex and shared memory have equals there; the workgroup has
  none and may not need one.

## Try this: focus

The editor is in another process, so it cannot be a child of Moody's window. Two ways to
make it behave as if it were:

    target/release/moody-host-spike demo "$B" --mode panel
    target/release/moody-host-spike demo "$B" --mode app

`panel`: the editor's window takes clicks and keys while Moody stays the active app.
`app`: clicking the editor makes the helper the active app (it has no Dock icon and no
menu bar of its own).

The stand-in window's title and the terminal say who has the keyboard, count Space here
and Space passed on from the editor, and show the last key the stand-in got. Close the
stand-in to quit.

The stand-in plays an animation, drawn on its main thread as Moody draws its window: a
playhead sweeping four lanes, a ball landing on every beat, and along the bottom the time
each frame took (a bar a frame, red over 50 ms, also logged as "the window stood still").
It starts before the plug-in loads, so a load, an editor opening or a busy editor that held
the window up would show as a stutter. Unattended, one frame of 50 to 70 ms shows as the
window comes up and none through Helix Native's 2 s of loading or the 0.5 s its editor
takes to open.

| Try | Look for |
|---|---|
| Click in the editor, turn a knob, pick a preset | Does it work at the first click? Does the stand-in's title bar stay lit (`panel`) or go grey (`app`)? What does the menu bar show? |
| Rename a preset: type in a text field of the editor | The letters land in the field, none in the stand-in ("last key here" stays) |
| Press Space with the editor in front, no field being edited | "from the editor" counts up and PLAYING/stopped flips |
| Click the stand-in, press Space and a letter | "Space here" counts up; the editor stays above the stand-in |
| Hover over the editor's controls without clicking | Tooltips and highlights, also while the stand-in has the keyboard |
| Open a menu or a dialog of the editor (the gear, Import) | It opens in front and takes keys |
| ⌘-Tab to another app and back | The editor goes with the stand-in and comes back with it, no flash |
| Drag the editor, resize it | Smooth, stays above the stand-in |
| ⌘W, ⌘Z with the editor in front | Note what happens: nothing passes these on to Moody yet |
