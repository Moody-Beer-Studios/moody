# Two settings of an effect, at a fair level

Builder details for the design page's `#compare` (proposed 2026-12-28 for issue 428 as *with and without*, drawn again on
2026-12-29 as two settings and a matched level). Mock part `window-layout/mock/48-compare.js`, demos `abtwo`, `abmatch`,
`abbypass` and `abplug`. In the mock `B`, the right click on A | B, *Match* and the drags work.

## The design

- **A | B in an fx window's bar**, after the bypass circle (two cells of 18 × 16). The first press on B copies A. The setting
  heard is the fx's in the document; the other is kept beside it and saved with the song. `B` goes between them while an fx's
  window is in front and it has two. Right click: *Copy A to B*, *Forget B*. A built-in's window is at least 248 wide for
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

- `moody-model/src/mix.rs`: `FxSlot::level_db` (of an fx with no level of its own), `matched` (`Match::Off`, `Set`, `Due`),
  `other` (the setting not heard, a `Setting`) and `on_b`. Files of both settings belong to the song.
- `moody-core/src/twosettings.rs`: `fx.other_setting`, `fx.copy_setting`, `fx.forget_setting`, `fx.match_level`,
  `fx.set_level`, and `Session::level_matched`, which writes what was heard without a step of undo. A change of a setting makes
  a `Set` match `Due` again; the level set by hand turns it off. Going to and fro with nothing between leaves no steps.
- `moody-dsp/src/fx.rs`: `own_level` and `own_auto` say which parameter is an fx's own level and its old *Auto*.
- `moody-engine/src/listening.rs` (`Engine::listen_to`, `listen_anew`, `louder`): what goes in, kept as late as the fx, beside
  what comes out, both measured by `moody-dsp/src/matching.rs`: K-weighted stretches of 100 ms, a reading after 1.5 s, silence
  and tails left out.
- `moody-ui/src/mixer/compare.rs`: *A | B*, the foot with *Level*, and `tick_matching`, which listens to every `Due` fx that
  is not bypassed. An fx whose level does not carry all that comes out (a mix below 100 %, the overdrive's clean) is heard up
  to three times more, and from the second on the part beside the level is reckoned with (`wanted_level`).
- `moody-draw/src/kit/twosettings.rs` draws the two cells; `fxview/rows.rs` (`matching`) puts *Match* on the row.
- `B` (`fx.go_between`) goes between the settings of the front-most fx window that has two.
- *Auto* that is on stays lit in *Match*'s place; a click gives way to *Match*. On the monitor's fx and on a board's pedals
  *Auto* stays as it was, and there is neither *Match* nor *A | B*.
- Tests: `moody-engine/tests/it/listening.rs`, `moody-core/tests/it/twosettings.rs`, `moody-ui/tests/it/window/compare.rs`.
- The window of a plug-in's own interface (macOS): `moody-plugins/src/window/mac.rs` draws *A | B* after the bypass circle, and a
  line of 24 under the interface (`FootView`) with *Level*, *Match* and the bar. `EditorBar` (`settings`, `level`) says what they
  show; a press comes back in `Tick::presses` (`BarPress`), through the helper's `News::Tick` too, and `press_in_editor` in
  `moody-ui/src/plugins.rs` runs the action. The line is there or not from when the window opens, and is left out of the sizes
  the plug-in is asked and told. Tests: `moody-plugins/tests/editor.rs`, `moody-ui/tests/editors.rs`, on macOS only.
