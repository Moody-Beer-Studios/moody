# Two settings of an effect, at a fair level

Builder details for the design page's `#compare` (proposed 2026-12-28 for issue 428 as *with and without*, drawn again on
2026-12-29 as two settings and a matched level). Mock part `window-layout/mock/48-compare.js`, demos `abtwo`, `abmatch`,
`abbypass` and `abplug`. In the mock `B`, the right click on A | B, *Match* and the drags work.

## The design

- **A | B in an fx window's bar**, after the bypass circle (two cells of 18 × 16). The first press on B copies A. The setting
  heard is the fx's in the document; the other is kept beside it and saved with the song. `B` goes between them while an fx's
  window is in front and it has two. Right click: *Copy A to B*, *Forget B*. A built-in's window is at least 236 wide for
  it, and its track chip shows only the dot.
- **Match** is a switch on the fx's own level row: Make-up (Compressor), Output (Saturator, Amp), Level (the drives). An fx
  without one gets a *Level* row last, −24 to +24 dB; a plug-in has it in a line under its interface. That level is the
  slot's, after the fx.
- **What it does**: measures what goes in and what comes out over the same passage, and sets the level once so that both are
  as loud. *listening…* while it does, *play to match* while nothing plays. Then the number stands, in the document, so a
  render is what was heard. After a change of a setting it listens again. A level set by hand turns it off.
- **So the bypass circle, A and B are equally loud** with nothing turned only for listening.
- Match takes the place of *Auto* on the Compressor and the Saturator, which works the level out from the settings
  (`auto_makeup`, `auto_gain`) and never listens. The parameters stay: a song that has Auto on keeps its sound.
- Not on what only measures (the tuner, `Fx::only_measures`).

## In the code

Built for the first design (PR 437), and what becomes of it:

- `moody-dsp/src/matching.rs` (`Matching`): stays as it is. K-weighted stretches of 100 ms, a reading after 1.5 s, silence and
  tails left out. The reference (`#reference`) measures the mix with it.
- `moody-engine/src/compare.rs`, `Engine::compare`: runs both sides, lines them up by the fx's latency and measures them.
  Match needs that and the reading (`Compared::gain_db`). Its turning of the plain sound (`compare_without`) then goes.
- Tests: `moody-engine/tests/it/compare.rs`.

## To build

- A level on `FxSlot` for the fx without one, and the other setting: the document's format changes, and a render has both.
- Going from A to B: 10 ms, as a bypass, without a click; for a plug-in its state is set, which may take longer.
- Match in the engine: measured again after a change, the level's change in the same undo step as the setting's.
- The line and the switches in the kit, actions `fx.other_setting` and `fx.match_level`, the docs' effects page.
- The rig should assert: B begins as A; going between them changes the document and undoes; a level set by hand turns Match
  off; a song with Auto renders as before.
