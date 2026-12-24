# Special reverbs

Builder details for the design page's `#reverbs` (Special reverbs). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

6b · Reverbs

## Special reverbs

Seven more of Moody's own, beside the Reverb, each a built-in like the others: a picture over its rows, the same panel in the mixer's detail column and in a window, every value a row that is dragged, typed and automated. Freeze is a row on each that holds a tail. Try *Reverbs: shimmer, plate, gated, reverse* and *Reverbs: convolution, spring, cloud, frozen* above.

all seven as built (2026-11-28), the convolution's own file by a drop; a click to choose a file proposed

reverb · 220 wide

### Reverb, with Freeze and Modulation

The Reverb as built gains two rows. **Freeze** (off by default) holds the tail where it is: what is already ringing goes on for ever, nothing new comes in, and what is played goes past it dry. **Modulation** (0 % by default, so a saved project sounds as it did) slowly moves the lengths of its lines, so a long tail does not ring on one note. **The picture**, frozen, holds both lines flat from where it was frozen and says *Frozen* in the accent.

shimmer · 220 wide

### Shimmer

A large space whose tail is fed back into it shifted up in pitch, so it climbs and glows: pads, guitars, drones. Size, decay, damping, **pitch** (−12, +5, +7, +12, +19 or +24 semitones; +12 by default), **shimmer** (how much comes back shifted, 45 %), modulation, low cut, high cut, width, mix, freeze. **The picture** is the tail over time and pitch: the sound itself, then each step up later and fainter; *+12 st · 45 %* at the top right.

plate · 220 wide

### Plate

The studio plate: dense from the first moment, bright and smooth, for vocals and snares. Decay, pre-delay, size, damping, **bandwidth** (a low-pass before the plate), modulation, low cut, width, mix, freeze. **The picture** is the Reverb's: lows and highs dying away after the pre-delay.

spring · 220 wide

### Spring

The amp's spring tank, with its drip: each repeat a chirp, the highs arriving after the lows. Decay, **springs** (1 to 3, each its own length), **tension** (how long a trip along a spring takes, so how fast the repeats come), **drip** (how much it chirps), low cut, high cut, mix. Mono in, stereo out. **The picture** is the repeats as chirps over the first 0.6 s.

gated reverb · 220 wide

### Gated reverb

A big room cut off hard: the 80s snare. Size and decay of the room behind it, **note** (Off, or a note value following the tempo) and **length** (when the note is off), **release** (how fast it shuts), **threshold** (what opens it again: each hit over it starts the length anew), pre-delay, low cut, high cut, width, mix. **The picture** is the wet sound's level: in, held for the length, cut; dashed, the room it cut off.

reverse reverb · 220 wide

### Reverse reverb

Each stretch of the tail played backwards, so it swells up after a hit and stops dead on the next beat. **Note** and **length** as the gated reverb's, size, decay, **curve** (*Swell*: as the tail is, backwards; *Even*: a straight rise), low cut, high cut, mix. It swells after the sound, never before it: a swell that leads into a note is Render in place and Reverse on a copy (the reversed-reverb swell of DESIGN §8). **The picture** is a bar of hits with their swells.

convolution · 220 wide

### Convolution

A real space, a plate, a spring or a cabinet, played from an impulse response: a sound file of one. **Response** (a choice of the ones Moody brings, or a file: dropped on the picture, or a click on it to choose one), **length** (how much of it, from its start), **stretch** (50 to 150 %: a smaller or larger room from the same file), pre-delay, low cut, high cut, width, mix. **The picture** is the response as a waveform, its name and length; with none, where to drop one.

cloud · 220 wide

### Cloud

A granular space: small grains taken from the last seconds of what is played, scattered in time and pitch and fed back, so a note turns to a haze. **Grain** (its length), **density**, **spread** (how far back grains are taken), **pitch** (how far they wander: 0, ±5, ±7, ±12 st, or octaves only), feedback, decay, damping, width, mix, freeze. **The picture** is the grains that sound now, as dots: across, how long ago each was taken; up, how far it was moved.

- **The chooser** offers them after the Reverb: EQ, Compressor, Limiter, Gate, Saturator, Reverb, Shimmer, Plate, Spring, Gated reverb, Reverse reverb, Convolution, Cloud, Delay, Utility, Tuner, Analyser, Loudness. A filter finds them by name, and by their sort, which each shows beside its name: *reverb* finds all eight (built 2026-11-28).
- **Freeze is a row,** on the Reverb, Shimmer, Plate and Cloud: a switch that is automated as any other, so a song can freeze a chord at a bar and let it go at another. It fades the input out and back over 20 ms, so freezing never clicks.
- **None adds latency** but the Convolution, which hears 128 samples late (2.7 ms at 48 kHz); the mix compensates it as it does a plug-in's.
- **A render's tail** is each one's decay, as the Reverb's is; a frozen one is rendered as it sounds until the end of the render, and its tail stops there.

**Decided here**

- **Each is a built-in of its own,** not a type inside the Reverb: each has rows that mean something to it, and a picture of what it does. The chooser grows by seven, and its filter finds them.
- **Shimmer feeds back its tail, shifted,** into the space, so each step up comes later and quieter than the one before; inside the space the pitch would climb with every echo, far too fast.
- **The Convolution's responses that Moody brings are made by Moody** (the other reverbs rendered, and rooms worked out), so there is no question of a licence. A file of one's own is, for now, kept where it is, by its path (see Built).
- **The order they are built in**: Shimmer with Freeze (and the Reverb's Freeze and Modulation), Gated, Plate, Reverse, Convolution, Spring, Cloud. Each is a pull request of its own.

**Open**

- **Freeze from a note or a pedal** (the sustain pedal as a freeze, on stage): it can follow automation now; a note to freeze it waits for a built-in that takes notes as a switch.
- **The delays' turn:** proposed in [`#delays`](delays.md) (2026-11-29).

**Built**

- **Shimmer, and the Reverb's Freeze and Modulation** (2026-11-28), as proposed. Where it differs: the Reverb's picture, frozen, names *lows* and *highs* over their held lines and *Frozen* at the foot; the Shimmer's says *Frozen · +12 st · 45 %* at the top right, and its rows of steps go downward when the pitch is −12. The Shimmer has no pre-delay row (20 ms, fixed). The panel is 220 wide, its picture 96 high.
- **Gated reverb** (2026-11-28), as proposed, with these differences: the note is *Off* by default, so the length (250 ms) holds; with a note set, the length follows the tempo and the picture says *1/8 · 250 ms* at the top right, and *Open* while the gate is. It has no pre-delay row (none, so the cut lands on the beat) and its damping is fixed. The gate listens to what comes in, not to the reverb: a hit over the threshold opens it in 1 ms and starts the length anew, and it opens again only once the sound has fallen 6 dB below the threshold. The panel is 220 wide, its picture 80 high. In `gated.rs`; picture `draw_gated`. Tests: `reverbs::a_gated_reverb_rings_for_its_length…` (silent once the length and release are over), `reverbs::a_gated_reverbs_note_follows_the_tempo`, `listen::a_gated_reverb_on_hits`, `look::the_gated_reverb_draws_the_length_its_note_gives`.
- **Plate** (2026-11-28), as proposed: Dattorro's figure-of-eight tank (1997, after Griesinger), its lengths scaled from the paper's 29 761 Hz to the rate and by size. Driven in mono, its seven taps a side make it wide. Its picture is the Reverb's. Where it differs: no high cut row (the bandwidth is the low-pass before the plate; damping darkens the tail). Once the size rests the tank's lengths are whole samples, so a frozen plate loses nothing between samples. In `plate.rs`; picture `draw_plate`. Tests: `reverbs::a_plates_tail_dies_at_its_decay`, `…_is_dense_from_the_first_moment` (no millisecond silent from 30 ms on), `…_is_wide`, `a_frozen_plate_holds_and_lets_go`, `a_long_plate_never_runs_away…`; `listen::a_plate_on_hits_and_plucks`; `look::the_plate_draws_its_decay_and_holds_it_frozen`.
- **Reverse reverb** (2026-11-28), as proposed: a tail backwards is noise rising to its end, so it is that, convolved. 384 taps a side spread over the length with a jitter, each with a random sign and the curve's gain there (*Swell*: a room of the decay, backwards; *Even*: a straight rise), scaled so a swell carries the same energy whatever its length; then three short allpasses whose lengths the size sets. Where it differs: the note is *Off* by default (500 ms, up to 2 s), and the picture draws four hits a length apart, each swell stopping on the next, with *1/4 · 500 ms* at the top right. In `reverse.rs`; picture `draw_reverse`. Tests: `reverbs::a_reverse_swell_rises_to_its_length_and_stops_dead`, `…_is_as_loud_whatever_its_length`, `a_reverse_swells_note_follows_the_tempo`; `listen::a_reverse_reverb_swells_into_each_beat`; `look::the_reverse_reverb_draws_its_swells_and_their_length`.
- **Convolution** (2026-11-28), in part: Moody's own responses, not yet a file. **Response** is a choice of five Moody makes when it is prepared: *Room* (1 s), *Hall* (3.2 s), *Church* (5.5 s), noise dying away in three bands (lows longest) with early reflections and a build-up; *Plate*, the Plate's own response; *Cabinet*, a guitar cabinet from a chain of filters. Left and right are responses of their own. Length (10 to 100 % of it, faded over its last 30 %), stretch (50 to 150 %: the response played as if made at a lower or higher rate, so larger and darker or smaller and brighter), pre-delay, low cut, high cut, width, mix. No latency: the first 128 samples are convolved directly, then partitions of 128 and of 2048 in the frequency domain. A new response or stretch fades the wet sound out, is made over a few blocks and fades in, the old tail gone. The picture is the response's peaks on 48 dB, what the length no longer reaches dimmed, its name at the top left and how long it plays at the top right. **A file of one's own** (built 2026-11-28; Beer chose the drop): a WAV dropped on the picture is its response, an undo step (`fx.set_file`): Response turns to *File*, the picture shows the file's name, and the slot keeps its path, saved with the project. A file at another rate is resampled; one longer than 10 s is cut with a fade; mono plays on both sides. With Response *File* and no file, the picture says *Drop a WAV file here*. Another kind of file is refused with a message and is not imported as a track. **Not built:** a click on the picture to choose one; other formats than WAV; copying the file into the project or relinking it with the Media panel (a moved file plays nothing, and the picture says it could not be read); a drop on a built-in's own window. In `convolution.rs`; picture `draw_convolution`. Tests: `reverbs::a_convolution_is_the_sum_of_its_response…` (and its parts meet without a gap), `each_response_dies_within_its_length_and_its_tail`, `…_length_and_stretch_set_how_long_it_rings`, `a_new_response_takes_over_without_a_click…`; `listen::a_convolution_through_moodys_hall_and_cabinet`; `look::the_convolution_draws_its_response_and_how_long_it_plays`; the file: `reverbs::a_convolution_plays_the_response_of_a_file…`, `mix::a_convolution_takes_a_wav_file…`, `look::a_wav_dropped_on_the_convolutions_picture_is_its_response`.
- **Spring** (2026-11-28), as proposed, after Välimäki, Parker and Abel (2010): each spring a loop of 80 stretched first-order allpasses (the dispersion, below 4.5 kHz, so the highs come back after the lows), a low-pass at 4.5 kHz, a line for the trip and a loss for the decay. Tension sets the trip from 70 ms (slack) to 20 ms (taut); drip the allpasses' coefficient (0.3 to 0.7), so how long each chirp is; springs 1 to 3, each 1, 1.19 or 1.43 times as long, to the left, the right and the middle. The picture is each repeat's chirp over the first 0.6 s, across when each pitch arrives and up the pitch, fainter as they die, with *3 springs · 48 ms* at the top right. In `spring.rs`; picture `draw_spring`. Tests: `reverbs::each_repeat_of_a_spring_is_a_chirp…`, `a_tauter_spring_repeats_sooner`, `a_spring_dies_at_its_decay_and_never_runs_away`; `listen::a_spring_drips_on_hits_and_plucks`; `look::the_spring_draws_its_repeats_as_chirps`.
- **Cloud** (2026-11-28), as proposed: the last 4 s of what comes in kept; grains taken from it at random as far back as the spread, on average *density* a second, each under a Hann window of the grain's length, moved by a random step of the pitch chosen (0; −5, 0, +5; −7, 0, +7; −12, 0, +12; or −12, 0, +12, +24 for *Octaves*) and panned at random within the width; then a small room of the decay and damping. Some of the grains go back into what is kept, damped, high-passed at 30 Hz and gently clipped (feedback 100 % is 0.9). Frozen, nothing new is kept and the grains go on taking from what was. The picture is the grains sounding now as dots, as proposed, with *120 ms · 20/s* at the top right (*Frozen · …* in the accent when frozen). Density reads in Hz. In `cloud.rs`; picture `draw_cloud`. Tests: `reverbs::a_note_in_a_cloud_turns_to_a_haze_of_itself_and_its_steps`, `a_frozen_cloud_keeps_its_sound_and_lets_nothing_in`, `a_cloud_on_full_feedback_never_runs_away…`; `listen::a_cloud_turns_plucks_to_haze`; `look::the_cloud_draws_its_grains_as_they_sound`.
- The Shimmer's loop is high-passed at 60 Hz: a shift leaves DC where it is, and the network kept it for its whole decay, so a full shimmer on a long decay ran away without it.
- In `crates/moody-dsp/src/fx/`: `reverb.rs` (`Space`, the network both share: `MOST_SWING_SECS` 1.2 ms, `SWING_HZ`, freeze gliding over 20 ms), `shimmer.rs` (`WINDOW_SECS` 60 ms, `SPACE_GAIN`, `MOST_LOOP` 0.85, `LOOP_LOW_CUT`); pictures in `crates/moody-draw/src/fxview.rs` (`draw_reverb`, `draw_shimmer`).
- Tests: `moody-dsp` `reverbs::` (a frozen tail holds within 1.5 dB for six seconds and dies when thawed; what is played into it frozen is not heard; freezing has no corner; a modulated 2 s decay measures 2 s; a project without the new rows sounds the same to the sample; a shimmer's tail has 20 dB more at the octave; a full shimmer on 30 s never runs away; its tail dies within `tail()`). The listening pack: `listen::a_shimmer_climbs_and_a_frozen_reverb_holds`. The rig: `look::the_shimmer_and_a_frozen_reverb_draw_what_they_do`.

**To build**

- Each in `crates/moody-dsp/src/fx/` and in `BUILTINS`; its picture in `crates/moody-draw/src/fxview.rs`, its width in `panel_width` and `view_height`. The Reverb, Shimmer and Gated reverb share one network of eight lines (`reverb.rs`).
- The engine's tests, for each: a measure that can be told beforehand (a frozen tail keeps its level; a shimmer's tail has more an octave up than the sound had; the gate's tail is silent after its length; a reverse swell rises to its end), and a case in the listening pack.
- The rig: each one's picture and rows in the detail column, with `texts_in` on its label (*Frozen*, *+12 st · 45 %*).
- In the mock: the chips *Reverbs: shimmer, plate, gated, reverse* and *Reverbs: convolution, spring, cloud, frozen*, on the FX bus (part 14).
