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

- `moody-dsp/src/fx/drums.rs`: the Drum machine. 16 pads of `PER_PAD` (8) values each (`param(pad, value)`: tune,
  decay, level, pan, tone, character, start), then velocity and the kit's level (−8 dB). `MOODY_KIT` lists the
  synthesized voices (`Voice`) on their GM keys, hats in choke group 1. Two hits a pad, a retrigger or a choke fades the
  old one in 4 ms. The readout is each pad's level now (for the lit pads).
- `moody-dsp/src/fx/sampler.rs`: the Sampler. Root (`Unit::Note`), tune, plays (one shot / while held / loop), start,
  end, loop start and end, ADSR, low pass and resonance, glide, voices (1–16), velocity, level, pitch (Repitch / Keep
  length, id 17, last). Readout 0 is where the newest voice is in the sound (0–1), 1 its length, then `PEAKS` peaks.
  *Keep length*: the voice moves through the sound at its own pace; two grains of `GRAIN_SECS` (30 ms), half a grain
  apart, each read at the key's speed under a sin² window; a new grain starts within `SLIDE_SECS` of where the sound is,
  where it best matches the grain it takes over from (`matched`, sparse correlation on the audio thread).
- `moody-model/src/mix.rs`: `FxSlot::pads` (`Pad`: key, name, `PadSound` voice or file, choke), saved with presets.
- `moody-engine/src/rack.rs`: `pad_specs` turns pads into the instance's sounds (files through `Audio::load`); an
  instance is rebuilt when its pads change.
- `moody-core/src/drums.rs`: `drums.set_pad`, `set_pad_sound`, `rename_pad`, `set_pad_key`, `set_pad_choke`,
  `clear_pad`, `fill_pads`; `midi.rs` `track.add_instrument` kinds `drums` (its track's drum map is "Drum machine")
  and `sampler`. A Sampler's sound is `fx.set_file`.
- `moody-ui/src/drummap.rs`: `DrumMaps::kits`, the map of each track whose Drum machine names its pads
  (`sync_kits`, `of_track`).
- `moody-draw/src/fxview/instruments.rs`: the faces. `pad_cells` (pad 1 bottom left), `draw_drums` (a pad lit by the
  readout, the selected ringed, an empty one dashed), `draw_sampler` (the readout's `PEAKS` outline, start/end marks, the
  loop's band, the playhead). `fxview::panel_width` 300 for both; `view_height` drums `(h − 150).clamp(104, 168)`,
  sampler 96 + `SAMPLER_KEYS_H` (34): the keys under the sound (`sampler_wave`, `sampler_keys`, `sampler_key_at`: two
  octaves and a C from the C under the root's octave, the root dotted, the key under the pointer lit).
- The pad's buttons (`mixer::PadTool`, `ParamsLayout::pad_tools`, place `PAD_TOOL`): *Moody kit…* (the palette asks
  `drums.set_pad_sound`), *Sample…* (`choose_pad_file`), *Record…*/*Stop* (`toggle_pad_recording`: `Engine::record`
  of inputs 1–2 to `recording_path(<pad name>)`, then `set_pad_sound`; R refuses while a pad records), *Own track*/*Back
  to kit*. In the fx's window (`DRUMS_WINDOW_W` 620) the pads are left and the buttons and rows right of them.
- Pictures of the pads' sounds: `drums::outline` (moody-dsp) plays one hit offline at 24 kHz with the pad's values and
  gives 48 peaks over what is heard (down to −50 dB of the loudest). `App::pad_outline` (mixer/detail.rs) keeps one a
  pad in `Mixer::pad_outlines`, made again when the pad's sound or values change, the files read once
  (`pad_sounds`). Drawn small on a pad 44 high or more (`draw_drums`) and as the selected pad's picture
  (`ParamsLayout::pad_picture`, `PAD_PICTURE_H` 52, `draw_pad_picture`): a made sound's level standing on the foot, a
  sample's waveform about the middle, with its length.
- Kits: `drums::Kit` (Moody, Boom, Punch, Tick), `Kit::pads`/`spare_keys`; the classic voices (`Voice::Boom*`,
  `Punch*`, `Tick*`, stored as `boom_kick` etc.) are made in `fx/drums/classic.rs` after how the analog circuits make
  them (struck ringing filters, six squares for metal, noise through envelopes), under Moody's own names: no
  machine's or maker's name appears. `track.add_instrument` kind `drums:<kit>`; `drums.set_kit` replaces every pad and
  clears the pads' values (a pad's own track goes). The pad button *Sound…* lists every kit's voices.
  Listening: `listen-instruments/<kit>-kit-tour` and `<kit>-kit-beat`.
- A pad on its own track: `drums.pad_to_track` makes a track named after the pad under the kit's, `MidiIn::track` the
  kit, a Drum machine with that pad alone (its values copied); `Pad::out` names it. The kit's `PadSpec::out` pads
  are not played but their notes go out (`Fx::midi_out`; `plan.rs` gives such a track a MIDI key), one block late.
  `drums.pad_to_kit` removes the track; `track.delete` of it clears `out`.
- `moody-ui/src/mixer/detail.rs`: the selected pad (`Mixer::pad_sel`, `select_pad`, `play_pad` through
  `Engine::try_note`), a Drum machine's rows (the pad's, headed by its name and key, then Kit), Tone/Character named by
  the voice (`drum_row_title`), no Character on a sampled pad. `mixer/mod.rs` `pad_in`/`drop_on_pad`, the Sampler in
  `file_taker_in` (place `SAMPLER`), palette choices for a pad's sound and choke group. `context.rs` `Target::Pad`.
  Gestures `PAD` (click, drop, right) and `SAMPLER` (click, drop) in `gestures/mixer.rs`.
- Slicing: `moody-core/src/drums.rs` `item.slice_to_pads` (the window gives `folder`, `app/keys.rs`, for a source's
  relative path): the strongest 16 of `transients::hits_of_item`, in order, each from its hit to the next (the last to
  the item's end) as `PadSound::Slice { file, from, to }` (frames of the file), keys from 36 up, on a track under the
  item's named "<item> slices"; a MIDI item over the item, a note of velocity 127 a slice; the item muted. One undo step.
  The engine cuts the stretch in `rack::pad_specs`.
- Tests: `moody-ui/tests/it/instruments.rs` (pads, drops, the pad's menu, the Sampler's sound, slicing, the window's
  columns, Own track, Record…, the keys),
  `moody-dsp/tests/it/instruments.rs`, `moody-core/tests/it/drums.rs`, the listening pack's
  `listen-instruments/moody-kit-beat` and `sampler-pluck`.

## To build

The design's window has the pads and the selected pad's values side by side: so has the fx's window; the detail column
stacks them, with the buttons between. The design names the buttons *Made by Moody* · *Sample* · *Record…*; built as
*Moody kit…* · *Sample…* · *Record…* · *Own track*. The design's Record… takes the track's input from the next attack to
its tail; built, it records the device's first inputs from the click until Stop. The design's sample picture shows the whole file with its start marked; built, it shows what the pad plays, from
its start. The design's keyboard runs C1 to C7
with the range it plays; built, two octaves round the root, without the range. The sliced item is muted (the design left it playing),
so that the song sounds the same. The Pitch row comes last of the Sampler's rows (its id is the last). Still to build:
the root found by the pitch detector.
Listening: `listen-instruments/sampler-keep-length` (a phrase at the root, a fifth and an octave up, an octave down).
