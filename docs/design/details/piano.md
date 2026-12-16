# The Piano

Builder details for Moody's modelled grand piano, a built-in instrument. It has no card on the design page: it
uses the panel every built-in has (its rows), and *Add instrument track* lists it beside the Drum machine. A face
of its own (a keyboard, the pedals) would start as a card.

Beer asked for it on 2026-12-16, after trying v3 and v4 of the model outside Moody (thread "Build piano model v4").
Nothing is sampled and nothing ships but code: the coefficients were fitted offline to measurements of recorded
notes (the University of Iowa's Steinway B, the Salamander Grand V3, CC BY 3.0), and the module's first comment
credits them.

## The model

- 88 keys, 227 wires (one from A0, two from G1, three from C3), up to 144 partials a wire under 14.5 kHz, the first
  four in two polarisations. A key throws a hammer (a 5:1 lever, escapement 1.5 mm under the wires) at each wire
  of its course; the felt is a compression-only spring with hysteresis, each wire met at its own height.
- The wires lose energy through the bridge, which drives a soundboard (plate modes under 1.9 kHz), heard by a
  spaced pair of microphones in a recital room (direct path, six first-order reflections, an eight-line tail).
- Version 4: the wires stretch as they swing (a loud note starts a few cents sharp and settles), longitudinal modes
  driven by pairs of partials add the phantom partials, each wire has its own stiffness, each strike its own small
  differences (hammer speed, felt, strike point, which wire first; repeatable from the key and started over by a
  reset, so a render and a seek give the same sound), and rear duplex segments ring from E3 up.
- Pedals: CC 64 sustain (continuous), CC 66 sostenuto, CC 67 soft (una corda). Lifted dampers let open strings
  take up the sound of the others.

## Rows

| Row | Range | Default | What it does |
|---|---|---|---|
| Hardness | 25–200 % | 100 % | Felt stiffness: brighter, harder attacks. |
| Room | 0–100 % | 84 % | The reflections and tail; the direct sound stays. |
| Sympathetic | 0–100 % | 19 % | How much open strings take up from each other. |
| Phantoms | 0–200 % | 100 % | The longitudinal partials (0: as v3). |
| Stretch | 0–200 % | 100 % | The pitch rise of a loud note (0: as v3). |
| Variation | 0–200 % | 100 % | Differences between strikes (0: every strike alike). |
| Action noise | 0–300 % | 100 % | Key bed, release and pedal noise. |
| Level | −24–12 dB | 0 dB | After an 8 dB trim: a loud pedalled chord peaks near −3 dBFS. |

All change while it plays; nothing is rebuilt on the audio thread. The model is made in `prepare` (32–192 kHz).

## Cost

Measured in the test build (moody-dsp at opt-level 2), one 48 kHz piano, 512-frame blocks: silence 0.5 % of a
core (after a second under −140 dBFS it stops until the next event), the pedal down with nothing played 2 %, one
held note 9 %, a ten-note chord 34 %, the same with the pedal 49 %, eighths in both hands with the pedal 53 %. The
wires' partials are most of it. What makes it cheaper than the first draft: damped keys at rest are skipped, open
keys at rest are not stepped until something drives them, the pair sums stop once a wire's stretch has faded,
the stretch is measured every 16 samples between them, and the loop over the partials chooses its branches once.
`Course::set_ceiling` leaves out partials above a frequency (8 kHz saves about a tenth); it is not a row.

## In the code

- `crates/moody-dsp/src/fx/piano.rs`: the built-in (`Fx`), its rows, the trim, sleeping.
- `crates/moody-dsp/src/fx/piano/`: the model (`model.rs` the instrument, `strings.rs` the wires, `action.rs` the
  hammer, `scale.rs` the string scale, `voicing.rs` and `regulation.rs` the fitted curves, `acoustics.rs` and
  `wood.rs` the board, microphones and room).
- `track.add_instrument` kind `piano` (`moody_core::drums::PIANO`, `midi.rs`); the choice in
  `moody-ui/src/mixer/mod.rs`.
- Tests: `moody-dsp/tests/it/instruments.rs` (pitch, velocity, pedal, variation, phantoms, stretch, sleep),
  `moody-ui/tests/it/instruments.rs` (its rows), the listening pack's `listen-instruments/piano.wav`.

## To build

- A face: a keyboard lit as it plays, the three pedals.
- Presets (a brighter, a softer, a dry one).
