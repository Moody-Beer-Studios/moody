# The mix against a finished recording

Builder details for the design page's `#reference` (proposed 2026-12-28, for issue 429). Mock part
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

- What it can stand on: `Listen` and `listen_fx` (`moody-engine/src/processor.rs`), `moody_dsp::matching` for the mix's
  loudness, `moody_dsp::loudness::gated` and the true peak for the passage's.

## To build

- All of it. The rig should assert: the playhead is where it was after coming back; the display and the bar say which one
  plays; a render made meanwhile is the song's.
