# A Drum machine and a Sampler

Builder details for the design page's `#sampler`. A proposal of 2026-12-16, not built; mock states *Drum machine:
Moody kit*, *Samples on pads*, *The pads are the drum grid*, *An item sliced to pads*, *Sampler*, *Sampler: loop, keep
length* (mock part `30-sampler.js`; *Slice to a drum machine…* is in the mock's item menu).

Beer asked for sampler and drum machine instruments (2026-12-16). Moody stays small: no samples ship with it (the
Moody kit's sounds are made as it plays), and no new dependency.

## The design

- **Two built-in instruments**, `track.add_instrument` kinds `drum-machine` and `sampler`, listed in *Add instrument
  track* beside Modular. One engine: a pad is a small Sampler (one sound, its pitch, start, end, envelope) with a choke
  group and an out.
- **Drum machine window** (an instrument window with Moody's own face, 600 wide): a bar (*Kit* preset chip, *Slice an
  item…*, *Drum grid*), 16 pads four by four with pad 1 bottom left (name, key, a small picture of the sound, ⊘n for a
  choke group, dashed when empty), and the chosen pad on the right: *Made by Moody* · *Sample* · *Record…*, its
  picture (the level over time for a made sound, the waveform with its start for a sample), its rows, then the pad's
  rows (level, pan, velocity, start, choke, out). A click on a pad plays it at velocity 100 and chooses it.
- **The pads are the track's drum map**: the kit gives its pads' keys and names to the drum grid's rows, the trackpad's
  pads (found by row name, as today) and Follow's kit (`Follow::kit`, GM key → map key by row name). A Drum machine
  track has no drum map file to choose; renaming a row renames the pad and the other way round.
- **Made by Moody** voices: kick (tune, sweep, decay, click, drive), snare (tune, snares, decay, snap, tone), clap
  (claps, spread, decay, tone), closed/open hat and shaker (tune, decay, metal, tone), tom (tune, sweep, decay, skin),
  crash and ride (tune, decay, metal/bell, tone), cowbell and rim (tune, decay, tone). Keys follow General MIDI: 36
  kick, 37 rim, 38 snare, 39 clap, 42/46 hats (choke 1), 45/47/50 toms, 49 crash, 51 ride, 56 cowbell, 70 shaker.
- **Samples on a pad**: a file dropped on a pad, an item dragged from the lanes (its stretch, with its fades and gain,
  written to the project's folder as a file), or *Record…* (the track's input, from the next attack to its tail). Several
  dropped on an empty pad fill the pads after it. A sample pad's rows: tune, fine, start, end, attack, decay.
- **Kits** are presets of the built-in (as any built-in's), the samples kept in the project's folder.
- **Slice to a drum machine…** (`item.slice_to_pads`), in an audio item's menu: a pad per transient the item shows (at
  most 16, the strongest), each slice from its onset to the next; a new MIDI track under the item's with a Drum machine
  of the slices and a MIDI item at the same place playing them as recorded. One undo step.
- **Sampler window** (560 wide): the file and its found root (*root C3 (found)*, from the Pitch view's detector, the
  median of the voiced stretch; C3 when none), *Replace…*; the waveform with start, end and, for *Loop*, the loop's
  two marks; a keyboard C1 to C7 with the range it plays and the root; *Pitch*: *Repitch* · *Keep length* (Moody's
  stretch, per voice); *Plays*: *One shot* · *While held* · *Loop*; attack, decay, sustain, release, filter (low pass),
  resonance, glide, voices, velocity.

## In the code

Nothing yet. The voices would sit beside the other built-ins in `crates/moody-dsp/src/fx/` (an instrument `Fx` with
MIDI in, as `synth.rs` and `modular.rs`); samples read through `moody-engine`'s decoders (`decode/`) into memory at
load, resampled with `moody_dsp::resample`; *Keep length* through `moody_dsp::stretch`; slices from
`moody_analysis` onsets (`Analysis::onsets_in`); the root from the Pitch view's detector; the kit as the drum map
in `moody-ui/src/drummap.rs` (a map from the instrument, not a file).

## To build

Waiting for Beer's decisions (the card's open questions). The rig should assert: a new Drum machine's drum grid rows
are the pads' names; a click on a pad plays its key (the engine's MIDI in); dropping a file on a pad sets it, on an empty
pad several fill the following pads; *Slice to a drum machine…* makes one track, one item and a pad per onset, one undo
step; the listening pack gets the Moody kit played as a beat, and a sampled note repitched and kept in length.
