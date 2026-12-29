# The Handpan

Builder details for Moody's modelled handpan, a built-in instrument with the panel every built-in has. Beer asked for it
on 2026-12-29, the first of three after the Piano (a harp and a xylophone come later). Nothing is sampled.

## The model

- A **field** for every key from F2 (41) to C7 (96), eight modes each: the note, the octave, the twelfth (each up to 2.5
  cents off, fixed per key), and five untuned ones from 4.35 times the note up. The smallest fields' third mode falls to
  2.5 times the note, as makers cannot get a whole twelfth into them.
- A **finger** is a mass on a spring that goes with the power 1.5 (Hertz), with loss, thrown at the field with the
  velocity's speed. It meets the field as it moves, so a blow on a ringing field also takes from it. Contact 2.5 ms to
  0.5 ms (Touch). Where it lands (Place, and which way round) decides how much of each mode it wakes: the octave and the twelfth
  each have a still line through the middle, across each other.
- The **dome's stiffness** has a square and a small cubic part of how far it bends (`SQUARE`, `CUBE`): the note then feeds
  its octave (1:2) and with it the twelfth (1:2:3) while it rings, and forced lines appear at 4, 5 and 6 times the note.
  Bloom scales it. The bend is held at `MOST_BEND`, as the square part alone has no floor.
- **One shell**: a blow on a field reaches all others, the near ones more (`SHARED`, laid out as on the instrument: the
  lowest in the middle, the rest up from the player, left and right by turns), and the tuned modes of all fields are tied
  through the shell (`TIE`), so modes of one pitch trade their motion. Sympathetic scales both. The scale's fields are always
  there; a key outside it has a field only while it rings.
- **The shell's own modes**: nine low ones at the pitches found under every recorded note (the first, 92 Hz, is the air in
  the shell), and 64 bright ones from 1.25 to 10 kHz, woken by a short tick (the bone behind the fingertip) that grows
  with the speed to the power 1.7. Each place on the shell wakes them in its own mix.
- C2 plays the hole in the underside, D2 a knock between the fields, E2 a slap on the rim.
- **What lands** (Stroke): a fingertip, a thumb (heavier, longer, less bone, more of the shell's low modes) or a palm
  (much more so). Mixed takes a fingertip or a thumb for each blow, the thumb mostly low down.
- **Every blow is its own** (Variation, the same again after every reset): how firm it is moves its contact, the bone's
  tick and the tick's length together; besides, the speed, the place, how much skin rubs on the steel and for how long,
  which other place's colour the shell's bright modes take on, and in about a third of the blows a second, softer tick 4
  to 15 ms later. Beer heard the first model's even attacks at once (2026-12-29); see the spread below.
- The room is the Reverb's `Space`, small and dull.

## Measured against

The FreePats project's "Hang D minor" (github.com/freepats/hang-D-minor, CC0): nine notes, 5 to 7 blows each, close and
dry, each made as loud as the others, so nothing about touch can be learnt from it. The scale *High minor* on A3 is that
instrument. The median over the blows of a note against three blows of the model (velocities 75, 95, 110), the mean over the
nine notes, dB beside the first 0.3 s, at 30, 80, 200, 400, 700 and 1000 ms:

| | Recorded | Model |
|---|---|---|
| The note | 4, 2, −1, −7, −14, −22 | 6, 4, 0, −6, −14, −21 |
| Octave | −10, −11, −13, −16, −25, −30 | −9, −9, −10, −14, −24, −33 |
| Twelfth | −14, −15, −22, −31, −43, −53 | −15, −16, −16, −23, −40, −54 |

How much the blows on one field differ (the standard deviation from blow to blow, dB, each beside its own ring from 0.1 to
0.4 s), the mean over the nine notes. The first model, whose blows Beer found too alike, is there to show what the measure
hears:

| The first 12 ms | Recorded | First model | Now |
|---|---|---|---|
| 0.6–1.3 kHz | 3.6 | 1.0 | 4.6 |
| 1.3–3 kHz | 7.2 | 1.0 | 7.6 |
| 3–6 kHz | 9.0 | 0.7 | 9.4 |
| 6–12 kHz | 12.3 | 0.7 | 13 |
| Octave against the note | 6.2 | 0.9 | 4.4 |

Single notes are further off, since each recorded field has a balance of its own (its octave from 31 dB under the reference
to 4 over it) and the model's fields are more alike. Known differences: the recording has less between 50
and 200 Hz at the attack (its recorder may be why), and the model's twelfth holds on longer between 80 and 400 ms.

The recorded Hang is a rather short one (the note loses about 25 dB a second). That is Ring at 100 %; today's handpans ring
longer.

## Rows

Hand: Stroke, Touch, Place, Variation, Mute on release. Shell: Scale, Lowest note, Ring, Bloom, Sympathetic. Room: Room, Level.
Defaults and ranges: `PARAMS`. The scales, from the lowest note: `SCALES`.

## Cost

About 3 % of a core with all nine fields of a scale ringing (release build, 44.1 kHz, a cloud machine). At rest only its
room runs, and that stops after three seconds.

## In the code

- `crates/moody-dsp/src/fx/handpan.rs`: all of it; the numbers above are the constants at its top.
- `crates/moody-dsp/tests/it/instruments.rs`: pitch and partials, touch, bloom, ringing along, muting, staying whole at
  every extreme, the same after a reset.
- `crates/moody-engine/tests/it/listen.rs`: `listen-instruments/handpan.wav`.

## To build

- A face: the shell from above, its fields lit as they ring and played with the pointer. To be proposed on the design page.
