# Gate, delay, saturator, tuner

Builder details for the design page's `#builtins` (The rest of the built-ins). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

6a · Gate, delay, saturator, tuner

## The rest of the built-ins

Four more of Moody's own, drawn like the others: a picture over the rows, the same panel in the mixer's detail column and in a window. Try *Gate, delay, saturator, tuner* above.

as built

gate · 236 wide

### Gate

Threshold, hysteresis (it closes that far under the threshold, so a note dying on it does not chatter), range (how far it closes, −80 dB by default), attack, hold, release, and a high-pass and a low-pass on what it listens to (the key), off at their ends. **The picture** is the last 3 seconds scrolling: what the key hears, filled; the threshold as a line in the accent and where it closes dashed under it; the gate's gain as a line over them, and a green band along the foot while it is open. *Open* or *Closed* at the top right. It stands still when the sound stops.

delay · 220 wide

### Delay

Note (*Off*, or 1/32 to 1/1 with dotted and triplet values, following the tempo), time (used when the note is off), feedback (up to 95 %), mix, mode (*Stereo*, each side its own repeats; *Ping-pong*, the sum bouncing left and right; *Mono*), and a low cut and a high cut inside the repeats, so each one is darker or thinner than the last. A change of time glides like tape, it does not click. **The picture** is each repeat as a bar where it falls in the first 2 seconds, as loud as it is, the dry sound faint at 0; ping-pong's go up for left and down for right. The time it plays is named at the top right (*1/8 D · 281 ms*).

saturator · 220 wide

### Saturator

Drive, shape (*Tape*: soft and even; *Tube*: leaning to one side, so it adds even harmonics; *Hard*: a clip), tone (a tilt around 1 kHz after the curve: under 0 darker), auto gain (on: more drive is not louder), output and mix. **The picture** is its curve, input against output, with the stretch of it the sound uses drawn brighter and the peak it hears as a dot at its end: a light drive stays on the straight part, a heavy one reaches the bend.

tuner · 236 wide

### Tuner

Reference (A = 440 Hz by default, 415 to 466) and mute (silence after it, to tune on stage; off by default). **The picture** is the note large with its octave, a scale of ±50 cents with a needle, green within ±3 cents and in the accent beyond, the cents and the frequency it hears above, and under it what the note should be at the reference. With nothing to hear, the last note stays dimmed for a second, then a dash. It finds 30 Hz (a five-string bass's low B) to 1.5 kHz.

- **The chooser** offers them where they belong: EQ, Compressor, Limiter, Gate, Saturator, Reverb, Delay, Utility, Tuner, Analyser, Loudness.
- **Every value is a row,** dragged on its unit's law and typed as the others are. A note value is a choice and steps on with each click; *1/8 D*, *1/8 dotted*, *1/16 T* can be typed.
- None of the four adds latency, so none moves its track in time.

**Decided here**

- **The gate's picture is a history,** not a curve: whether a gate opens on the snare and stays shut on the hi-hat is seen over time, not at one level.
- **The saturator does not oversample.** Each curve is worked out from its integral (antiderivative anti-aliasing), which keeps most of what folds back under the sound at no latency; it is a colour, not a fuzz.
- **The tuner is a built-in like any other,** put on a track's chain or on the monitor fx. It keeps listening while the transport is stopped, as long as the track is monitored.
- **The delay's time follows the tempo where it is played,** so a tempo change in the song moves it (gliding, as a change of time does).

**Open**

- **A look-ahead for the gate** (a millisecond, which the mix would compensate), so that it opens before a drum's first transient rather than on it. Left out for now.
- **A tuner without a chain:** in the top bar or the header of an armed track, for the one that is recording. Here it is an fx.
- **A sidechain for the gate** (another track as its key) waits for sidechains in the mix.

**Built**

- **Built** as proposed (approved 2026-11-26). Where it differs: the gate's threshold is named at the left end of its line; the delay's *L ↑ R ↓* is at the top left; the saturator names its shape and drive beside its square; a change of the delay's time is a critically damped spring of 50 ms, never faster than half again up or down.
- Each in `crates/moody-dsp/src/fx/` (`gate.rs`, `delay.rs`, `saturator.rs`, `tuner.rs`) and in `BUILTINS`, its picture in `crates/moody-draw/src/fxview.rs` (`draw_gate`, `draw_delay`, `draw_saturator`, `draw_tuner`), its widths in `panel_width` and `view_height`.
- The engine's tests: the gate silences what is under the range and passes what is over the threshold; a sine through the delay comes back at its time and falls by the feedback; a synced delay follows the tempo; a quiet sine through the saturator is nearly as it was, a loud one has harmonics and little above the band (`splatter_db`); the tuner names 82.41 Hz as E2 within a cent, and a bass's 30.9 Hz as B0. Listening pack: the gate on a drum loop, the delay's time moving, the saturator's three shapes.
- The rig (`look::the_gate_the_delay_the_saturator_and_the_tuner_draw_what_they_do`): each one's picture and rows in the detail column, the tuner's note from the sound played through it, the gate open and then shut. The tuner's held note is in `mixer/detail.rs` (`Watch`, `TUNER_HOLD` 1.25 s, `TUNER_FRESH` 0.25 s, `TUNER_CLEAR` 0.8).
- In the mock: the chip *Gate, delay, saturator, tuner*.
