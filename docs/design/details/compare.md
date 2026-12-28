# An effect with and without, equally loud

Builder details for the design page's `#compare` (proposed 2026-12-28, for issue 428). Mock part
`window-layout/mock/48-compare.js`, demos `abwithout`, `abwith`, `abstart` and `abplug`; `B` works in the mock.

## The design

- **A/B in an fx window's bar**, after the bypass circle, opens a line of 32 points under the bar: *With | Without*, and at
  its right what *Without* is turned by (`+4.2 dB`; `w/o +4.2 dB` while *With* is heard; *play to match* or
  *measuring…* before it is known). `B` goes from one to the other while an fx is compared.
- **Without is turned, never the effect**, so what follows in the chain hears one level.
- One fx at a time. Its slot in the mixer and its line in the fx list carry a mark, `A` with it and `B` without.
- It ends with a second press on A/B or when the window closes. No undo step, nothing saved, not in a render.
- An fx that is bypassed runs while it is compared and is bypassed again after.
- Not on an instrument, nor on what only measures (`Fx::only_measures`, the tuner).

## How it matches

- Both sides run at once. What goes into the fx is kept as late as the fx's latency, so both are the same passage.
- K-weighted, in stretches of 100 ms, over the last 5 s that counted; a reading after 1.5 s. Of those, stretches 10 LU
  under their mean are left out, as BS.1770 gates.
- A stretch counts by the plain sound: not under −70 LUFS on either side, nor more than 20 LU under the loudest of late,
  which is let go of by 2 LU a second. So silence and a tail leave the gain where it was, and a quieter passage that goes on is
  matched after a few seconds.
- The gain is at most 24 dB either way and glides (0.3 s). Going from one side to the other takes the 10 ms a bypass does.

## In the code

- `moody-dsp/src/matching.rs`: `Matching<N>`: `N` signals side by side, the first of which decides what counts. The
  reference (`#reference`) can measure the mix with it.
- `moody-engine/src/compare.rs`: `Side` (the plain sound beside an fx, on the audio thread), `Comparing` (in the rack, so
  a render's rack has none), `Compared`. `Engine::compare`, `compare_without`, `compared`. `PlanFx::compare`;
  `processor.rs`: `keep_plain`, `choose_side`. The track of an fx compared is live, not rendered ahead.
- Tests: `moody-engine/tests/it/compare.rs`; to listen to: `target/tmp/listen/listen-compare/`.

## To build

- The button and the line in the window's bar (`mixer/window.rs`, `crate::kit`: a two-way switch, if the kit has none),
  a built-in's and a plug-in's; actions `fx.compare` and `fx.compare_flip`; `B` only while one is compared.
- The mark in the chains, the line in the fx's menu, the docs' effects page.
- The rig should assert: the line opens and closes; `B` changes the side; closing the window, removing the fx or opening
  another project ends it; the project and undo are untouched.
