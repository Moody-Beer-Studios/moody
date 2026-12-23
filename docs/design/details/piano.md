# The Piano

Builder details for Moody's modelled grand piano, a built-in instrument. It uses the panel every built-in has (its
rows), and *Add instrument track* lists it beside the Drum machine. A face of its own is proposed on the design
page, `#piano` (2026-12-17, waiting on Beer); see "The face" below.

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
- Taken from the other model's own v4 (2026-12-17, Beer kept our phantoms): the bass corner at 60 Hz instead of 79
  and its body drive curve; a per-key trim of the first twelve partials (`trim.rs`, fitted by its calibration);
  in the upper half the first partial leads and the upper ones come in over a quarter second, most at a medium
  touch; soft treble blows lose less brightness; and the bridge return (`acoustics::Bridge`): the board's modes
  and the duplex drive the wires back, so open strings take up sound after a strike. Its wider sympathetic set
  (16 modes a wire), felt memory and hysteresis were left out: costly or under hearing.
- The bass, against the Salamander Grand (issue #276, worked on with ChatGPT): in the wound pairs (G1–B2) each partial
  from the second up has its own extra detune between the two wires (`unison_scatter`, ±0.35–0.9 cents, fixed per key
  and partial, summing to zero), so the beats no longer sweep down through the partials like a flanger. Single wires
  and the plain trichords are as before.
- The wound strings' bending stiffness is the core's times 2.7 at A0 falling to about 2 at B2 (`scale.rs`, `winding`): the
  core alone left them 2–3 times too harmonic against the recording, the plain strings matched. Measured B after it:
  A0 2.75e-4 (recording 2.74e-4), D♯1 1.66e-4 (1.75e-4), A1 1.05e-4 (0.93e-4), D♯2 0.81e-4 (0.91e-4), A2 0.80e-4 (0.82e-4).
- Up to B2, each partial below 1.6 kHz takes on the board's peaks and dips where its string crosses the bass bridge
  (`voicing.rs`, `board_modes`, `bumps`: the plate's modes weighted by their shape there, conductance against its
  average over an octave): cubed in the radiation (how fast it dies), to the 1.5 in the level. Before, every partial
  of A0 died at nearly the same rate; the spread across partials 1–14 is now A0 2.0 dB/s (recording 4.0), D♯1 2.7
  (3.5), A1 4.9 (4.8), and of the levels A0 8.3 dB (8.0), D♯1 5.6 (7.1), A1 7.3 (7.3).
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
the stretch is measured every 32 samples between them and the partials' rotations turned to follow it then
(smoothed over 4 ms) rather than in every sample, and the loop over the partials chooses its branches once.
The last two, with the bridge return added, measured on 10 s at velocity 90: one note 10 % (before 10 %), a
ten-note chord 23 % (26 %), pedalled 36 % (39 %); the opening minute of K. 397 renders in 28 s (31 s).
`Course::set_ceiling` leaves out partials above a frequency (8 kHz saves about a tenth); it is not a row.

## In the code

- `crates/moody-dsp/src/fx/piano.rs`: the built-in (`Fx`), its rows, the trim, sleeping.
- `crates/moody-dsp/src/fx/piano/`: the model (`model.rs` the instrument, `strings.rs` the wires, `action.rs` the
  hammer, `scale.rs` the string scale, `voicing.rs` and `regulation.rs` the fitted curves, `acoustics.rs` and
  `wood.rs` the board, microphones and room, `trim.rs` the per-key trim).
- `track.add_instrument` kind `piano` (`moody_core::drums::PIANO`, `midi.rs`); the choice in
  `moody-ui/src/mixer/mod.rs`.
- The face: `moody-draw/src/fxview/piano.rs` (the keys, dampers, pedals, presets: `PRESETS`, `key_at`, `draw_keys`,
  `draw_pedal`); the layout in `mixer/detail.rs` (`piano_face_layout`, `piano_rows`, `PIANO_KEYS_H`), the presses
  there and in `mixer/press.rs` (`MixPress::PianoKey`, `PianoPedal`), `piano_send` and `route_pad`. What it shows
  comes from the Piano's `Readout` (`fx/piano.rs`: `LEVELS` 88 ring levels 0–1 over 50 dB, `STATES` 1 key down + 2
  damper up, `SUSTAIN`, `SOSTENUTO`, `SOFT`), the model's `take_keys` and `pedals`. Places `PIANO_KEY`,
  `PIANO_PEDAL`, `PIANO_PRESET` in `gestures/mixer.rs`. The face plays through Moody's own port (`Trackpad`), as
  the trackpad does: `Engine::set_trackpad` makes the track hear it armed or not, the trackpad playing first;
  `Engine::keep_trackpad` (`MidiIo::keep_pad`) adds the track to a running recording, and
  `start_midi_recording` starts one where any track has a Piano.
- Tests: `moody-dsp/tests/it/instruments.rs` (pitch, velocity, pedal, variation, phantoms, stretch, sleep, readout),
  `moody-ui/tests/it/instruments.rs` (rows, window, keys, glissando, presets, recording), the listening pack's `listen-instruments/piano.wav`, and the
  bridge's ring-down in `acoustics.rs`.

## The face (`#piano`, built)

The mock is `window-layout/mock/31-piano.js`, demos `piano`, `pianoplay`, `pianosost`. Its rows and presets are two
tables at its top (`PIANO_ROWS`, `PIANO_PRESETS`): when the model's rows change, change them there, and the card's
*Rows* line if a group changes.

- Window 680 wide. A bar of preset buttons (Grand, Bright, Mellow, Close, Dry; a dot when a row differs from the
  preset) and *Save…*; on the right the last key played and its velocity.
- The keyboard: 88 keys from A0, 52 white, black keys 62 % as long; C1 to C8 named under it. A key is lit by its
  ring level: struck at 0.35 + 0.65 · velocity/127, fading with a time constant of 1.5–10.5 s (low to high) while its
  damper is up, about 70 ms when it is down, between the two by the square of the sustain's depth. The top 18 keys
  (from F♯6) have no damper and always ring. In the app the level would come from the model's courses, not a
  stand-in.
- The dampers: a dash over each key with one, lifted and in the accent colour when up (key down, sustain ≥ 50 %,
  or caught by the sostenuto), lifted part way by a part-way sustain.
- Pressing a key plays it: velocity 30 at the top of the key to 127 at its front. A drag across the keys is a
  glissando at velocity 80. Each pointer (finger) is its own key; a pedal pressed holds until let go.
- Pedals, left to right: Soft (CC 67), Sostenuto (CC 66), Sustain (CC 64), filled as far as each is down.
- Recording (decided by Beer 2026-12-17 for the face): while Moody records, keys and pedals pressed on the face
  go into the track's recording as a MIDI keyboard's would (notes; the pedals as CC 64, 66, 67). Proposed with it:
  a MIDI track that hears an input but is not armed is recorded too while Moody records. Today only armed tracks
  keep MIDI: `App::armed_midi` in `moody-ui/src/midi.rs` filters on `props.armed && can_arm`, and capture
  (`set_midi_capture`) takes the same list. Such a track's R would show hollow while it records. The face's
  notes have to reach the same capture as a port's, not only the instrument.
- The velocity of a MIDI keyboard is the input's curve (`#velocity`), not the Piano's.
- The rows in three columns: Touch (Hardness, Variation, Action noise), Strings (Sympathetic, Phantoms, Stretch),
  Room (Room, Level). Double click: the preset's value.

As built (2026-12-17), where it differs from the mock:

- One pointer: egui gives the window one, so one key sounds at a time, and a pedal cannot be held while a key is
  played. A quick click on a pedal (let go within 0.3 s) leaves it down until the next press on it; held longer,
  it comes up when let go.
- No *Save…* and no last-key readout in the preset bar: Moody has no fx presets of its own yet. A preset is set as
  one undo step (`fx.set_params`); its button shows a dot (`Grand ·`) once a row differs.
- Double click on a row gives its default, as on every built-in, not the preset's value.
- In the mixer's column (300 wide) the face is the presets, the keys and a row of pedal buttons; the rows scroll
  under them. The window (680) has the pedals on the left and the three groups beside them.
- Lit: 0 dB peak and up is full, −50 dB is dark (the model's own level after the trim, so a key at velocity 64 starts
  about two thirds lit).

## To build

- *Save…* (own presets), once Moody has fx presets.
- Recording a MIDI keyboard on a track that is not armed (proposed with `#piano`, not decided).
