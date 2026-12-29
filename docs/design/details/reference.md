# The mix against a finished recording

Builder details for the design page's `#reference` (decided 2026-12-29 as drawn, for issue 429). Mock part
`window-layout/mock/49-reference.js`, demos `refon`, `refwin` and `refmix`; `⇧B` works in the mock.

## The design

- **Ref**, a word after *Swap* in the Monitor's header and a button after *Mute* on its strip; `⇧B`. A right click opens the
  Reference window (480 × 292): *Mix | Reference*, what the reference is turned by, its waveform with the passage that
  repeats (a drag chooses it), and the project's list of recordings with their loudness.
- **While it is heard**: the position display is tinted and has its name and time, the rows are faded, and a bar over the
  lanes says *You hear …, not the mix* with a way back.
- **The song stands still** meanwhile and goes on from the same place. Space starts and stops whichever is heard.
- **Only the reference is turned**, to the loudness of the mix as last heard, never so far up that its true peak passes
  −1 dBTP.
- **Where it goes in**: after the master's fx and fader, before the monitor section and the monitor fx. Never in a
  render. A recording goes back to the mix first.
- The list is the project's; the files are neither copied nor changed. No undo step.

## In the code

- The engine's part: `moody-engine/src/reference.rs`. `Reference::new(audio, from, to, rate)` reads the passage into memory at
  the engine's rate (8 bytes a frame: a whole song of 4 minutes at 48 kHz is 92 MB) and measures it; it takes a while, so it
  runs off the window's thread. At least half a second; 5 ms of fade at its ends, where it repeats.
- `Engine::set_reference`, `hear_reference`, `run_reference` (Space while it is heard) and `reference` (what the window shows:
  where it is, the mix's loudness, the gain, `held_back`). `play` goes back to the mix first, and so does a recording, which
  plays. Fades of 10 ms.
- The mix's loudness is that of the last 20 s that it played (`moody_dsp::matching`), from 1.5 s on. Before that the
  reference is heard as it is.
- A reference is made for one rate: after `Event::Opened` with another, make it again. It is not heard until then.
- Only the master's outputs change places with it: a track with a device output of its own rings out there as at any stop.
- Tests: `moody-engine/tests/it/reference.rs`; to listen, `target/tmp/listen/listen-reference/`.

- The window's part: `moody-ui/src/referencewindow.rs`. `References` (a field of the app) has the list, which one is chosen and
  whether it is heard; the kit draws it (`moody-draw/src/kit/reference.rs`: the two words, the waveform, the bar), in the theme's
  `reference` colour. Actions: `monitor.toggle_reference` (`⇧B`), `view.reference`, `monitor.add_reference` (`file`).
- The list, the chosen one and each passage are in the project's `.moody/view.json` (`KeptReference`): no undo step. A file
  in the project's folder is kept by its path in it.
- A file is read on a thread of its own when it is first shown or heard, one at a time, and only its chosen passage stays in
  memory. A new one begins with its loudest 30 s. One that is no recording leaves the list; one that is gone says *not there*.
- The song's place moved while the reference is heard: the song goes on from there.
- *Ref* is just before *Phones*: `PinnedRow.reference` in the monitor's row, `REF` among the strip's buttons.
- Tests: `moody-ui/tests/it/window/reference.rs`.
