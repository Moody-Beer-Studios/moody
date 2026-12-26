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

## Version 2 (2026-12-23): each key's tone from a recorded grand

Made against real recordings by measures alone, with no listening rounds: whether it sounds better is still to be heard.
Version 2 became the default in 0.1.0-alpha.6. A song made with version 1 (0.1.0-alpha.3) keeps it
(`details/soundversions.md`).

What version 2 has that the first has not, all of it numbers in `fitted.txt` (147 kB of text, read once when the first
Piano is made; no recording is in Moody):

- **Every partial of every key** under 9 kHz (3 889 of them): its level beside the smooth voicing, a fast first stage
  (the mode that pulls at the bridge) and an **afterglow** (the second polarisation, which does not pull at the bridge:
  its own slow fade and its own level). Afterglows too faint to hear have no mode. A **strong partial** (up to 24 a key, within
  40 dB of its loudest: 1 100 on the recorded keys) is made of parts instead: the first stage and up to three more, each
  one mode with its own fade, level and distance in pitch (a fraction of a hertz to a few hertz), starting with or
  against the first stage. Together they are the recorded partial's course, its beats and dips; the wires of such a
  partial are alike, so that nothing else beats in it. The per-key trims, the pickup regulation and the board's bumps of version 1 are
  not used where a partial is fitted. The inharmonicity is the key's as measured (the scale's own from E7 up, where too
  few partials can be told apart).
- **Lines between the partials** in the bass (A0–A♯2, 1 464 of them): in the recording, sums of two partials near
  multiples of about 450 Hz, as loud as the partials above 1.1 kHz. Each is a mode rung by the blow, growing with the
  blow's speed to the power 3.2 (28 dB from a soft to a hard blow, as measured). The Phantoms row scales them.
- **The thump**: the body's answer to a blow, the sound between the partials in a note's first half second. Noise in 34
  bands even on the ear's scale (ERB, 25 Hz to 7.5 kHz), each with a burst (300 dB/s) and a fade (35–43 dB/s) whose
  strengths were measured per key, the two sides as alike as in the recording (alike in the bass, apart higher up). It
  grows with the blow's speed to the power 1.5, is the same noise after every reset, and follows the Action noise row.
- **Touch**: the power of the blow's speed each key answers with, around velocity 92: about 1 up to C4, rising to 1.7 at
  the top, so that the treble's soft notes are as much softer as recorded (version 1: 5–12 dB too loud).
- The unisons are 0.15 as wide and the wires of a key differ a quarter as much in stiffness: the afterglow carries what
  the wide unisons gave, and they made fitted partials beat. The keys' loudness follows the recording's trend over the
  keyboard smoothly (0.4 dB rms around it; the first fit wandered 2.4 dB from key to key).

How it was found (the scripts, tables and notes are in the project's files under `piano/v2/`, not in the repository:
they need the recordings). The reference is the Salamander Grand V3 (Yamaha C5, CC BY 3.0, Alexander Holm), all 30
recorded keys at four of its sixteen strengths. Each partial's two-stage fade was measured, the model rendered with
its room on, measured the same way, and the numbers moved until both agreed; keys between the recorded ones take their
fades by partial number from the two neighbours and their gains by rendering again. Judged by measures that were kept
out of the fitting:

- A **jury** of eight families of measures that track no partials (band loudness over time, spectrum shape, decay,
  attack, movement of the band envelopes, density and depth of lines early and late, stereo), each as the distance to
  the Yamaha divided by the distance of another real grand (VCSL's Steinway B and Kawai, CC0) to it: under 1 is closer
  to the Yamaha than another grand is. It ranks the three versions Beer had judged by ear as he did. Version 1 scores
  1.23 1.32 1.38 1.23 2.25 0.99 0.90 0.93 (mean 1.28), version 2 0.67 0.60 0.76 0.87 1.52 0.87 0.84 0.87 (mean 0.87; the room on for both, see the third round below).
- **Keys it never saw**: fitted on every other recorded key (six semitones apart, twice the final gaps) and judged on
  the other fifteen, mean 1.09 against version 1's 1.37 (0.99 when fitted on them).
- **Phrases**: five phrases (low, chords, high, soft, loud) put together from recorded notes, against the same phrases
  played by the Piano, version 1 then 2: 0.30→0.16, 2.10→0.87, 1.73→0.74, 1.73→0.87, 1.05→0.71, 1.37→1.09, 1.86→1.04,
  1.10→0.97.
- **Each strong partial's level over time** (what Beer's blind tests of 2026-12-17 pointed at), rms over twelve
  moments up to 3 s: a real neighbouring strength 1.2 dB, version 1 9.0 dB, version 2 3.6 dB with its room and 2.3 dB dry (on the measure as mended in the third round).
- Loudness against the recording over keys and strengths: spread 3.7 dB rms, now 1.6.

What is still not the recording, by the same measures: the movement of the upper range (81 up: 1.7 of another grand,
the top octave more: version 2's partials are stiller than real ones), the top octave's late sound and decay, the attack
of C2–C3 (1.17), and single low partials: the room (84 %) holds a low partial up at about 34 dB/s, so a recorded
fundamental that falls 57 dB/s into a beat's null (C3) cannot be followed; a next step would be to fit with less room.
A direct fit of the partials' courses got that measure to 5.0 dB but made the phrases and two jury families worse, so
it was not taken. Three more tries after the first pull request, each judged the same way:

- **Less room** (40 %, 15 %) brings tone and lines a little nearer and takes movement away (1.78 → 2.02 → 2.37): the
  room's wobble stands in for the beating a real partial has. Over all keys the partials' courses do not get nearer
  with less room (6.3, 6.0, 6.3 dB).
- **Beats** (`fit5.py`: the afterglow of each strong partial at its own distance in pitch): the partials' courses
  6.3 → 5.2 dB and the phrases a little nearer, but single notes below A5 move too much (the room's wobble and the beats
  add up: 0.97 → 1.36 in the lowest octave). Kept from A5 up, where the range was too still: jury mean 0.90 → 0.87,
  movement 1.79 → 1.58, courses 5.8 dB.
- Without the faint afterglows (see Cost) nothing moved.

So three different changes each bought one measure with another, around a jury mean of 0.9: by these measures the
model is about as near the Yamaha as another real grand is, and they cannot tell much more. What would take it
further is not more fitting of this model: a room that does not wobble low partials (or microphones as close as the
recording's), two-way coupling of a key's wires at the bridge so that beats and the double decay come from the wires
themselves, and an ear, since the last few decibels are a matter of which misses are heard.

**The third round (2026-12-24)** found that conclusion wrong in its cause, and went past it:

- The miss of the partials' courses was a third plain level per partial (the same at every strength) and the rest each
  partial's own beating, which a recorded key repeats at every strength (two recorded strengths differ 1.2 dB). The
  room was not its cause: the model's own unison wobble was.
- So a strong partial became parts (above). `fit6.py` fits them to the recorded course on paper (80 moments to 7 s,
  within 1–2 dB; parts may not cancel more than 6 dB at the start, or they do not come out in the model);
  `build8.py` puts them in the table, corrects each partial's level by rendering (the loud moments of the partial
  decide) and holds each key's loudness; a key between two recorded ones takes the nearer one's parts, each distance
  in pitch 0.75–1.25 times as far so that neighbours do not beat alike.
- **The strings are now fitted with the room off.** Until then the model was rendered with its room and matched to a
  dry recording, so the strings were bent to undo the room (and came out wrong at any other Room setting). The room
  only adds reflections, so a dry fit is the same question without it: at Room 0 the Piano is the recording as near as
  the model gets, and the room adds what a room adds. The thump is as it was (it is added beside the room).
- The measure of the partials' courses added the two sides before measuring. On some recorded keys (C5, C7) the sides
  are out of step and cancel, which read as a level error of 8–14 dB. It now takes the power of both sides
  (`penvs.py`); on it version 1 misses by 9.0 dB, the second round 4.0, two recorded strengths 1.2.

Judged dry against the recording (the second round's table rendered dry beside it): the jury 0.69 0.58 0.97 0.84 2.49
1.12 0.78 0.97 (mean 1.05) → 0.55 0.50 0.78 0.80 2.06 1.14 0.76 0.96 (mean 0.94); the phrases 0.17 1.04 0.83 1.13 0.79
1.06 0.99 0.98 → 0.14 0.62 0.73 1.12 0.56 0.97 0.86 0.95; the partials' courses 4.9 → 2.3 dB; loudness over keys and
strengths 2.1 dB, unchanged. With the room on, against the dry recording as before: jury mean 0.87 as it was, the
phrases' attack further off (0.87 → 1.28, the room now sounds on the attack that the fit no longer bends away),
courses 4.0 → 3.6 dB. Two mends after Beer heard glitches in the first clip: the thump's level was added in one
sample, which clicked on the noise of notes still sounding (it now comes in over a millisecond, `Thump::rising`); and
the treble's first moments were fitted with too long a look (40 ms), so C7 and D♯7 started 5–8 dB sharper than
recorded (from A5 up the look is now 8–14 ms, from 12 ms on: jury dry 0.94 → 0.90). And Beer heard the Piano a bit
sharper than the recording, more so higher up: dry, its partials are the recording's within 1 dB up to 6 kHz, but the
room added 2–3 dB between 1.5 and 4.5 kHz (up to 10 dB on partials that fade fast), because its tail rang as long in
the highs as in the middle. Version 2's room therefore swallows the highs (`absorption` 1 where version 1 has 0.47:
the tail's damping at 2 kHz instead of 8 kHz, the walls' at 1.6 kHz instead of 3.1 kHz); with it the partials match
the recording with the room on as they do dry, the partials' courses 4.0 → 3.3 dB, the phrases nearer in five
families and further in one; the single notes' movement further off (1.26 → 1.66). The cost is the same (a ten-note chord 3 % more). Still furthest: the movement of the top octave
and its late sound, and the phrases' attack. Whether it sounds better is Beer's to say: the listening pack has the same phrase on both versions
(`listen-instruments/piano.wav` and `piano-version-1.wav`).

**Soft blows and the microphone pair (2026-12-24, after Beer's ear: "a bit of body missing in the lower register",
"the real one sounds wider").** Two things were measured on a piece played through the recorded samples and through
the Piano:

- The partials were fitted at velocity 92. Softer, the Piano kept too much of its highs: at 68, 4 to 14 dB over the
  recording between 2 and 4 kHz, in every range (harder, at 112, it has 2 to 9 dB too little: left as it is). A key's
  `k` line in `fitted.txt` has a fourth number: the dB a blow loses from 2.8 kHz up (rising from 1 kHz) for each dB it
  is slower than the blow at 92 (`Course::soft`, in `strike`, on what each partial takes of the blow). Fitted per
  recorded key on strengths 68 and 81, room off, smoothed over the keys. Nothing changes at 92 and above.
- The recording's two sides have almost nothing in common above 150 Hz and are alike below; the Piano's were half
  alike everywhere. `acoustics::Pair` (from version 2) takes what differs between the sides through four sections:
  9 dB less under 130 Hz, 3.5 more round 520 Hz, 2 less round 2.2 kHz, 6 more from 4.5 kHz. How alike the sides are
  per band, over 25 keys at three strengths: 0.45 from the recording before, 0.34 now. Still narrower than the
  recording in a piece.

Tried and left out: a place of its own between the sides for each strong partial (level and phase as recorded). The
board and the emitters mix the bridge's two sides again, so a place is only reached by cancelling the partial against
itself, which spoiled the note starts; without that it gave no width.

## Version 3 (2026-12-25)

A new Piano starts here. The first two versions keep their sound, including the second's hammer contact.
All three use the same controls. The measurements in `fitted.txt` have not changed.

- **Quiet notes.** Version 2 darkens every partial above 1 kHz on a soft strike, even the fundamental. At the top
  this takes the pitch away twice, once through the key's touch curve and again through the loss of highs.
  Version 3 leaves the fundamental to the touch curve. Below velocity 68 the exponent of hammer speed eases
  by up to 0.45, reaching that correction at D6. Above A5 the blow drives the frame less, down to 40% at C7,
  as the fitted thump already carries much of the knock.
- **Bass.** Start the extra loss of overtones on soft strikes at 330 Hz up to G2, returning to 1 kHz by G3.
  The loss still reaches its full depth at 2.8 kHz. A hard blow keeps its bite.
- **Soft pedal.** The hammer used to read the modes in rows of two or three. A fitted part standing for a whole
  unison occupies one slot. After it, the rows met the wrong wires and the last incomplete row was skipped.
  A mode now takes the impulse on its own wire. A shared part takes the mean impulse over all wires, including
  zero for a missed wire, and returns the same fraction of its motion to each. The ceiling and sympathetic set
  keep whole partials. On the 17 wound pairs at velocity 92 the pedal changed level by −6.7 to +1.9 dB in
  version 2 and −2.9 to −0.8 dB in version 3 (stereo RMS from 10 to 450 ms, defaults at 48 kHz).
- **Held pitch.** The fit matches beating and decay. It can put the strongest remaining part of the
  fundamental well away from the key's pitch. Moving that part alone caused new cancellations just after
  the strike. Instead, at construction, find the strongest part at two seconds by its fitted level and fade.
  Where it lies over five cents out, shift the whole fundamental group by the same number of Hz, preserving
  the differences between its parts. This affects 18 keys with the present table. It leaves the upper
  partials and the scale's stretched octaves alone.
- **Quiet middle register.** The third to fifth partials died away too soon. Ease the hammer's loss on
  the lingering parts of overtones by up to 0.48. The change rises from F♯2 to E3 and falls from B♭4 to G5.
  It is strongest at velocity 68 and below, fading to zero by 92. The fast stage keeps its old loss.

**Listening and measurements.** At 48 kHz with the default settings, hold each note at velocity 92. In
a Hann window from 0.65 to 3.65 s, add the two channels' powers and find the peak near the fundamental.
Against the Piano's own tuning, D4, E♭4 and E4 went from −10.7, −9.0 and −7.4 cents in version 2 to
+0.2, −0.2 and +0.4 in version 3. The bass has the most audible examples. E♭2 went from 71.39 to
77.32 Hz and E2 from 76.45 to 81.95 Hz. The recorded E♭2 is at 77.27 Hz.

Against the [Salamander Grand V3](https://sfzinstruments.github.io/pianos/salamander/) on intermediate
layers 2, 3 and 6 paired by level with velocities 55, 61 and 74, with a Hann window and both channels'
powers at the default settings, the following checks compare the voicing with the same grand used for the fit.

- On the 13 recorded keys from C5 to C8, RMS error in the level of the fundamental fell from 8.5 to 3.7 dB
  (18–210 ms, within 5.5% of pitch, 10 dB added to both versions). On the ten recorded bass keys through C3
  the error in the balance of 530–1750 Hz against 50–270 Hz fell from 3.9 to 2.7 dB (30–350 ms).
- On the nine recorded keys from C3 to C5, also including layer 10 at velocity 87, compare the power from
  18 Hz below partial 3 to 18 Hz above partial 5 with the fundamental (±16 Hz) from 0.75 to 2.10 s.
  Mean absolute error fell from 3.49 to 2.61 dB, or 2.63 to 1.77 dB with Room off.

**Movement between the microphones (2026-12-26).** Hold F♯4. On the recorded grand the octave can grow
on one side as it fades on the other. The model's two microphones tended to hear it fade together.
Giving each lingering part its own place on the board upset the balance between partials. Instead,
`Course::side` reads the displacement and velocity of the modes already ringing. Each can reach the
microphones at its own level and phase. A single 3.6 ms path brings their sum to `Pair`, after the tone
control, added on the left and subtracted on the right. It cancels in mono. The hammer, damper and
repeated blows all act on the same strings as before.

`stereo.rs` holds the gains for the first eight partials from G♯2 to F5, tapered at either end. At velocity
92, fit each partial to the change in left over right level on the nearest recorded key, layers 8 and 12.
Give less weight to its average position. Penalise changes in total power, with Room at 84 and 0, at 32,
44.1, 48 and 96 kHz. Reduce individual gains where the level moved too far on longer holds. Across the
34 keys at 48 kHz, velocity 92, Room at 84 and 0, the change in stereo RMS from this pickup was at most
1.30 dB in 100 ms windows within 20 dB of each note's peak over eleven seconds.

Check at velocities 74 and 87 (layers 6 and 10), left out of the stereo fit. At the defaults, on the
nine recorded keys from C3 to C5, measure each partial with a 200 ms Hann window every 50 ms, centres
0.35 to 3.35 s. Keep those within 25 dB of the strongest in both the recording and the model before
this change. Add 0.1% of the partial's mean power to each side before taking their ratio in dB. Across
101 partials and touches, the median standard deviation over time rose from 0.88 to 2.32 dB (recording
3.88 dB). The median correlation with the recorded movement rose from 0.18 to 0.70. Absolute position
can still differ. On F♯4 at velocity 74 the model starts further left than the recording.

For the comparison run `cargo test -p moody-engine --test it listen::the_piano`. In `target/tmp/listen/listen-instruments`
compare `piano-quiet-version-2.wav` with `piano-quiet.wav`. The top note is played once more on its own at the end.
In `piano-stereo.wav` listen for the held F♯4 moving from the left towards the centre.

## Rows

| Row | Range | Default | What it does |
|---|---|---|---|
| Hardness | 25–200 % | 100 % | Felt stiffness: brighter, harder attacks. |
| Room | 0–100 % | 84 % | The reflections and tail; the direct sound stays. |
| Sympathetic | 0–100 % | 19 % | How much open strings take up from each other. |
| Phantoms | 0–200 % | 100 % | The longitudinal partials (0: as v3); from version 2 also the lines between the bass partials. |
| Stretch | 0–200 % | 100 % | The pitch rise of a loud note (0: as v3). |
| Variation | 0–200 % | 100 % | Differences between strikes (0: every strike alike). |
| Action noise | 0–300 % | 100 % | Key bed, release and pedal noise; from version 2 also the thump. |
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

Version 2 costs more, because every fitted partial has its afterglow as a mode of its own (version 1: the first four):
measured the same way at velocity 90 over 10 s, one note 12 % (version 1 11 %), a bass note with its lines 17 % (14 %),
a ten-note chord 42 % (29 %), pedalled 64 % (44 %). That was with all 3 889 afterglows; the 2 187 that lie more than
60 dB under their key's loudest partial and 40 dB under its loudest afterglow are left out since (no measure moved, the
sound differs 30 dB and more under the note): a ten-note chord then costs a sixth less (31 % where it was 36 %, timed
another way).

## In the code

- `crates/moody-dsp/src/fx/piano.rs`: the built-in (`Fx`), its rows, the trim, sleeping.
- `crates/moody-dsp/src/fx/piano/`: the model (`model.rs` the instrument, `strings.rs` the wires, `action.rs` the
  hammer, `scale.rs` the string scale, `voicing.rs` and `regulation.rs` the fitted curves, `acoustics.rs` and
  `wood.rs` the board, microphones and room, `trim.rs` the per-key trim).
- `fx/versions.rs` lists the versions. `Piano::first`, `Piano::second` and `Piano::default` choose them through
  `Config::for_version` in `model.rs`. `fitted.rs` reads `fitted.txt` (or, with the crate's feature `fit`, the table `MOODY_PIANO_FITTED` names: the fit's
  way in; lines `b` a thump band, `k` a key, `p` a partial, `x` a line,
  `t` a key's thump in a band). In `strings.rs`: the fitted partial and its afterglow in `Course::new` (`tab`),
  `Line`, `LINE_POWER`, `touch`; in `acoustics.rs`: `Thump`. The versions share one model.
  `moody-engine/tests/it/versions.rs` holds each one to how it sounded.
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
- Tests: `moody-dsp/tests/it/instruments.rs` (pitch, velocity, pedal, variation, phantoms, stretch, sleep, readout; touch, thump, reset, quiet bass and treble, soft pedal),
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
