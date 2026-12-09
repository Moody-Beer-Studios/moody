# Guitar fx and a pedal board

Builder details for the design page's `#guitar` (Guitar fx and a pedal board). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

6d · Guitar

## Guitar fx and a pedal board

Thirteen more of Moody's own, for a guitar first: three drives, five that move (chorus, flanger, phaser, vibrato, tremolo), a wah, an octaver, a synth, an amp and a cab. Each is a built-in like the others, on any chain. And one that holds them: the **Pedal board**, a built-in that holds any fx, built-in or plug-in, wired as on a modular synth: split anywhere, mixed back anywhere. The amp plays Moody's own voices, or a capture of a real amp from a **.nam** file (Neural Amp Modeler); the cab plays impulse responses, Moody's own or a file. Try *Guitar: a board with two amps* (drag a node, drag from an output to an input), *Guitar: a .nam amp on the board*, *Bass: a board split by frequency* and the two *Guitar FX* chips above.

as built 2026-12-09 (PRs 186–196), but what “As built” below leaves out

pedal board · 1180 wide

### Pedal board

A built-in that holds a graph of fx. **The board** is the top of its window, on a dotted ground: *In* at the left, *Out* at the right, and between them **nodes**: any built-in (a box in its sort's colour with its name, a light that switches it, and its main values as knobs), any plug-in (a dashed box; a double click opens its own window), and **Split** and **Mix**. A node has an input on its left and an output on its right; **a cable** is drawn from an output to an input, and a cable pulled off an input unplugs it. An output may feed several cables (each gets all of it) and an input may take several (summed), so a dry path, a parallel delay or two amps need nothing more; Split and Mix are for when the ways should differ. **A click on a node** shows its panel under the board (the same picture and rows as its own window); **a drag** moves it on a grid of 8 points; **dropped on a cable** it goes in there; **a click on its light** switches it (no ⌘ to hear one alone, Beer 2026-12-09). A stereo cable is drawn thicker than a mono one. *In* and *Out* are nodes too, with rows of their own (below).

split, mix · nodes of the board only

### Split and Mix

**Split**: one input, two outputs (A and B), and a **mode**: *Copy* (both get all of it), *Frequency* (A the lows, B the highs, at the crossover, 12 or 24 dB/oct, summing back flat), *Left / Right* and *Mid / Side*; **balance** leans it to one way. **Mix**: two inputs (four once more are wired), each with a level, a pan and a polarity switch, and an output level. A mono path into a Mix with its pans apart comes out stereo. **The pictures**: the split's two bands, or the two ways as lines; the mix's inputs as bars where they sit.

in, out · nodes of the board only

### In and Out have rows

**In**: **gain** (−24 to +24 dB, to bring a quiet pickup or a hot one to where the amps expect it), **channels** (*Mono*, *Stereo*, *Left* or *Right* of a stereo input), and a **gate** on what comes in, before every node (on or off, threshold, release; the Gate's own as built, so a high-gain board is quiet between notes, as Helix's input block does). Its node shows the input's level, its gain, and a light green while the gate is open; its picture is the Gate's. **Out**: **level**, **channels** (*Stereo* or *Mono*, folded to one), **width** and **pan**; its node shows the level of each side. Neither can be switched off or removed.

exposed controls

### A few controls on the outside

A board is many values; a few are the ones played. **Any row of any node can be exposed**: each row of the panel under the board starts with a small round mark, filled in the accent when exposed, and a click on it (or *Expose* in a knob's right-click menu) adds or takes it back. The exposed rows are the board's own face: **the mixer's detail column** shows them for a board (with *Open the board* under them) instead of a panel too large for it, each under a name of its own (a double click renames it: *Amp A ↔ B* for the Split's balance) with where it comes from below in small type; a node's light can be exposed as an on/off row. The same rows serve the header's fx list and the strips of `#strips` once a built-in shows rows there. Try *Mixer: a board's exposed controls*.

overdrive, distortion, fuzz · 220 wide

### Three drives

**Overdrive**: drive, tone, **tight** (a low cut before the clip, 300 Hz, so the lows stay clean and the chords do not blur), **clean** (the dry sound under it) and level; soft and even, with the mids lifted. **Distortion**: drive, tone, **clip** (*Silicon*, *LED*: more open, *Op-amp*: hard), tight and level. **Fuzz**: fuzz, tone, **bias** (lower is starved: it splutters and gates), **octave** (an octave up from folding the wave), gate and level. **The picture** is the curve, as the Saturator's, with the tone's tilt beside it. The Saturator stays, as the colour for any track; these are for a guitar.

chorus, flanger, phaser, vibrato · 220 wide

### Four that move

**Chorus**: rate or a note, depth, **voices** (1 to 3), delay, tone, width, mix. **Flanger**: rate or a note, depth, **manual** (where the sweep sits), feedback (−95 to +95 %: under 0 hollow, over 0 ringing), width, mix. **Phaser**: rate or a note, depth, **stages** (2 to 12), centre, feedback, mix. **Vibrato**: rate or a note, depth, shape, **rise** (how long after a note it starts to move), all wet. **The picture** of the first three that use a line is each voice's time over two seconds; the phaser's is its notches now and at the ends of the sweep.

tremolo, wah · 220 wide

### Tremolo and wah

**Tremolo**: note or rate, depth, shape (*Sine*, *Triangle*, *Square*), mode (*Volume*; *Harmonic*: lows and highs taking turns, the brown amps'; *Pan*: across the sides), rise. **The picture** is a bar of its gain. **Wah**: mode (*Pedal*: the pedal row, to automate or, once there is a way, a foot controller; *Auto*: it follows how hard the string is hit; *Note*: it sweeps with the tempo), pedal, range, peak, sense, speed, mix. **The picture** is its peak where the pedal puts it, in the range it sweeps.

octaver, synth · 220 wide

### Octaver and synth

**Octaver**: sub 2, sub 1, dry, up 1, tone (a low-pass on the subs), mode (*Analog*: from the wave's crossings, for single notes, no delay; *Poly*: the Shimmer's shifter, chords too, a little grainy). **Synth**: a guitar that plays a synth, one note at a time. It hears the note with the Tuner's detector and plays it as **wave** (*Saw*, *Square*, *Sub*) through a resonant low-pass that opens with how hard the string is hit: wave, octave, glide, cutoff, resonance, envelope, release, dry, level. **The picture**: the octaves as bars; for the synth, the note heard and what it plays.

amp · 220 wide

### Amp, with Neural Amp Modeler

**Model**: one of Moody's own voices (*Clean*, *Crunch*, *Lead*, *Bass*: stages of tubes worked out, a tone stack and a power stage that sags), or a **.nam file** dropped on its picture (or a click on it to choose one): a capture of a real amp or pedal, made with Neural Amp Modeler and shared by the thousands at TONE3000. Gain, bass, mid, treble, presence, sag and output. On a capture, the tone rows are an EQ after it (a capture's own knobs are fixed where it was made) and gain is the level into it. **The picture** is the model's name and kind over the tone's curve.

cab · 220 wide

### Cab, with impulse responses

The speaker and its microphone, played from an impulse response. **Response A** and **B** (Moody's own cabs, or a WAV dropped on the picture: what a cab IR pack holds), **blend** between them (two mics on one cab, or two cabs), low cut, high cut, mix. Unlike the Convolution, it is heard **at once**: the first part of the response is played directly, so it adds no latency while you play. **The picture** is each response's curve, A full and B dashed.

board's sorts in the chooser

### Where they are

The chooser's sorts gain *Drive* (Overdrive, Distortion, Fuzz; the Saturator moves here from *Distortion*), *Modulation* (Chorus, Flanger, Phaser, Vibrato, Tremolo), *Filter* (Wah), *Pitch* (Octaver, Synth), *Amp* (Amp, Cab) and *Guitar* (Pedal board). A filter finds each by name or sort: *amp* finds both, *guitar* finds the board.

- **Anything can be a node**: every built-in (the Tuner, Gate, Compressor, Tape echo and Spring on the mock's boards are already built) and every plug-in. A plug-in's node shows its name only; its own window is where it is played with, as on a chain, and it runs in its helper process as there.
- **The ways are kept in time**: where two ways meet at a Mix or an input, the one that is heard earlier is held back to match the later (a plug-in's latency, the Convolution's), so a split and mixed signal never combs. The board reports the longest way as its latency.
- **Exposed rows are values like any other**: automated and tied to MIDI under their node's name, so exposing one changes how it is shown, not what it is. A board keeps up to 8; the order is the order they were exposed, and a drag in the detail column changes it.
- **No loops**: a cable that would feed a node from its own output is refused (the status line says so). Feedback is what the delays' own rows are for.
- **The Tuner's node shows the note it hears** (Beer, 2026-12-08): the note, a short scale with its needle, green within ±3 cents, and the cents, so it is in sight on the board while playing without opening its panel. Its light still mutes what comes after it, to tune on stage.
- **Dynamics show what they do on their node** (Beer, 2026-12-08): the Gate a light, green while open, its word (*Open*, *Closed*) and how far it turns down now; the Compressor its gain reduction as a bar growing from the right in the accent, with a tick held at its most for a second, and the dB. These take the place of their knobs, which stay in the panel below. The same readings suit their strips' fx rows and the mixer, later.
- **Every value of every node is the board's, and every one can be automated and played by MIDI** (Beer, 2026-12-08): the knobs and rows of each built-in, the Split's and the Mix's too (a crossover swept, a balance moved, a path's level ridden), each node's light, In's and Out's rows, and a plug-in's own parameters as it offers them. Each is automated as *Board › Overdrive › Drive* (*Board › Split › Balance*, *Board › Overdrive › On*), so a song can switch the fuzz on at the chorus. **MIDI**: a right click on any knob, row or light, *Control by MIDI…*, then the next note or controller that comes in is tied to it (a learn); a controller moves the value over a range that can be set, a note or a switch-type controller toggles a light. The board keeps its map, shown as a small tag on each tied knob, so a rig and its foot controller travel together.
- **A cable is mono or stereo**: mono from *In* on a mono track until a node makes it wide (a chorus, a stereo delay, a reverb, a Mix with its pans apart), so an amp on a mono guitar costs once. *Out* says *mono* or *stereo*.
- **None of the built-ins adds latency** (the Octaver's *Poly* and the Synth hear what they must first: the synth a period or two of the lowest note, about 25 ms for a low E, as any guitar synth does; it is said beside its picture). A .nam capture made at another rate than the project's is played through a short resampler, 1 ms at most.
- **A board is a rig**: kept with a track preset as any chain is, so *Clean rhythm* and *Lead* are two presets of a guitar track.

**As built** (2026-12-08 and 09, PRs 186–196), and where it differs from what follows

- **All thirteen built-ins** are built, in the sorts *Drive*, *Modulation*, *Filter* (wah), *Pitch* (octaver, synth) and *Amp* (amp, cab). The Octaver's *Poly* is synchronised grains, not the Shimmer's shifter: its octaves are exact. The Amp's voices are *Clean*, *Crunch*, *Lead* and *Bass*; a .nam file is played by nam-rs, through a resampler when its rate differs; it is dropped on the picture (no click to choose one yet). The Cab has four responses of Moody's own and a WAV dropped as Response A.
- **The board**: its window is 1180 wide, the graph above the selected node's picture (at the left) and rows (In's and Out's their own); a click selects, a drag moves on the grid of 8, a drag from an output wires (let go on an input, or on a box: its first free input), one off an input replugs, or unplugs when let go off the board; **a new cable let go on the ground or a cable** opens the palette and the fx chosen goes there with the cable into it (Beer, 2026-12-09; `board.add_node` takes `from`); a cable pulled off an input and let go on no input is taken away (Beer, 2026-12-09); a port answers within 13 points, the nearest; a loop is refused; **a click on a cable** selects it (drawn thicker with a glow) and ⌫ or Delete removes it; *+ Add*, *Split*, *Mix* and *Remove* under it. **A double click on the ground** opens the palette and puts the fx chosen there, joined to nothing, and a double click on a cable puts it into that cable (Beer, 2026-12-09); opened from the board's window of its own (a double click or *+ Add*), the palette is drawn in that window, which stays in front. **The view** (Beer, 2026-12-09): the wheel moves the graph, ⌘-wheel and a pinch zoom it about the pointer (40 to 200 %), a drag on the ground moves it (Escape takes it back), *Fit* under the graph shows it all at no more than 100 %; not saved with the project (`Mixer::board_view`, `BoardView`). In and Out stand on the graph (`jacks`): Out at `OUT_X` or right of the rightmost node. *?* under the graph shows how the board is played while the pointer is on it (`draw_help`); there is no hint line. A node's stripe is drawn inside its edge, the selected outline over it. **⌫ or Delete** removes the selected node while the board's graph was pressed last, as *Remove* does; In and Out stay. **A window of the system's**, as a plug-in's editor (Beer, 2026-12-09): named *Pedal board — Track*, sized freely; where the system gives no second windows it is drawn inside the main one as before. **Not built**: a node's knobs on the board (it shows its name and one line: its main value, the tuner's note, the gate open or shut, the compressor's reduction), a node dropped on a cable going in there, thicker stereo cables, and a tidy command.
- **The sound going through the board** (Beer, 2026-12-09: see the flow of audio through the chain): each port is filled in the meter's colours as loud as what passes it: green from −60 dB, turning to the meter's hot colour from −6 dB to 0 dB, and the clip colour at 0 dB and above (Beer, 2026-12-09: a level pushed up should show it), so the ways that sound are lit, a hot one stands out, and a node wired to nothing stays dark. Around the output of what turns the sound down (In's gate, a Gate, a Compressor, a Limiter) a ring: green while a gate is open, and an arc in the accent, clockwise from the top, as far round as the sound is turned down now (all the way at 24 dB). The board measures every port each block (`board::ports` in its readout).
- **Files on a node**: a click on an amp's, a cab's or a convolution's picture opens the system's chooser for its file (a .nam, a WAV); a file dropped on it there or under the board is taken too (`fx.set_file` with `node`).
- **Exposed controls**: a mark before each row; the detail column lists the exposed ones under their names, with *Open the board* above them (In's and Out's rows while none is exposed). A value is named in its menu (*Name a value on the pedal board's face*), not by a double click.
- **Plug-ins** on the board are loaded, kept and stored as in a chain (each under an id of its own made from the board's and the node's); a double click on the node opens its editor. Their own parameters are not rows under the board yet.
- **MIDI**: a right click on a row (window or face) or on a light, *Control by MIDI*, and the next controller or note plays it; the menu also sets its range and unties it; the row says *CC 11*. Kept with the board. Only a board's values so far.

**Decided here (proposed)**

- **The board is a built-in that holds a graph,** not a second drawing of the track's chain (Beer, 2026-12-08: split and mix anywhere, as a node editor or a modular synth, plug-ins too). A rig is then one thing: saved, copied to another track, switched off with one dot. Each fx is the same anywhere, so a new built-in is a node for free.
- **Free places, not a grid of slots**: a node goes anywhere (on a grid of 8 points) and cables bend between them, as in a modular synth; Helix's rows and columns would cap the ways at two. A tidy command lays it out left to right.
- **The amp's captures are played by `nam-rs`** (MIT, 0.5.1, OpenSauce; looked at 2026-12-08): pure Rust, three dependencies that Moody already has (`serde`, `serde_json`, `thiserror`), Rust 1.77, no allocation, lock or system call while it plays (its tests enforce it), within −129 dB of NAM Core on 109 captures, WaveNet A1 and A2, LSTM, slimmable and sequential files; it picks its SIMD path at run time. Its standard WaveNet capture took 7.6 % of a core of the cloud's 2.1 GHz Xeon, an LSTM 1.9 %. It does not resample (Moody's own resampler does) nor play ConvNet files (rare; refused with a message). **Not NeuralAmpModeler-rs** (Apache-2.0, 4.0): it wants Rust 1.99 (Moody is on 1.97), refuses to build for an x86 CPU without AVX2 and for Intel Macs, needs Linux 6.3 for its buffers and a linker script for libm, and is 180 000 lines with threads, a resampler, a convolver and an oversampler of its own: more engine than a player.
- **Moody brings no captures,** only its own voices and its own cab responses (made by Moody, as the Convolution's are): a capture belongs to whoever made it, and a user's files are theirs to drop.
- **Drives run at twice the rate,** with the Saturator's antiderivative curves on top, so a fuzz does not fold its highs back as noise; the filters up and down are IIR halfbands, so no latency.

**Open**

- **MIDI learn beyond the board**: the board's *Control by MIDI…* needs a way Moody does not have yet to tie a MIDI control to a value; built for the board, it would serve every row of every built-in and the mixer too.
- **Scenes**: a set of footswitches and values recalled at once (verse, chorus, solo), switched from a footswitch or the arrangement.
- **Feedback on the board**: a cable back to an earlier node, through a delay of at least a block, as a modular synth allows. Left out for now: loops are refused.
- **Plug-ins with several inputs** (a sidechain) as a node with more inputs, and a board inside a board.
- **More pedals** later: a looper, a whammy (pitch by a pedal), a ring modulator, a volume pedal, a doubler.

**To build**

- **The order**, each a pull request of its own with a demo in the project's *guitar* folder: the four that move with the tremolo (one modulated line and LFO, shared); the three drives (the oversampler, shared); the Pedal board with the built-ins and plug-ins there are, Split and Mix, their values automated; MIDI learn for the board's values; the Cab (the convolution's direct head); the Amp with Moody's voices; the Amp's .nam captures; the Octaver and the Wah; the Synth.
- **The engine's tests** (`moody-dsp/tests/it/guitar.rs`), a measure told beforehand for each: a chorus's sine comes back with sidebands at its rate; a flanger's notches lie at the multiples of its time; a tremolo of 70 % at 1/8 swings 10.5 dB on the beat; a fuzz on a sine keeps what folds back under −60 dB (`splatter_db`); a sub 1 on 82.41 Hz has its energy at 41.2 Hz; the synth plays an A2 heard as 110 Hz an octave down; a cab with a unit impulse is the plain sound, at once; a few .nam captures (each architecture) give what NAM Core gives for the same input within −80 dB, its output kept as a test file; the board with every node off is the plain sound, sample for sample; a Split by frequency into a Mix sums back flat within 0.1 dB; two ways of different latency meet in time (a click comes out once).
- **The listening pack**: each pedal on a clean DI guitar riff, the board's rig, and a .nam capture against Moody's Crunch.
- **The rig asserts**: a click on a node shows its rows under the board (`texts_in`); its light is one undo step (⌘ makes no difference); a drag moves a node; a drag from an output to an input adds a cable, and one that would loop is refused; a new cable let go on the ground opens the palette and wires the fx chosen, a pulled one let go there goes; a cable clicked and ⌫ goes; a node dropped on a cable goes in there; a .nam dropped on the amp's picture names it in the Model row; a plug-in's node opens its window on a double click; In's gate closes under its threshold; a click on a row's mark exposes it and the mixer's detail column for the board then lists it, under its name, with *Open the board*.
- **Each new built-in** goes in `BUILTINS` with its sort, the chooser lists in the tests (see the reverbs and delays), `fxview.rs` (`panel_width`, `view_height`, a `draw_*`) and `detail.rs`. The board's window is new: the board on top, the selected node's panel under it, its places in the table of gestures (`gestures/`: node, knob, light, port, cable, the buttons under it). The engine runs the graph in an order worked out off the audio thread when it changes, with a buffer per cable.
- In the mock (part 22, `22-guitar.js`): *Guitar: a board with two amps* (click a node, its light; drag a node; drag from an output ● to an input, or pull a cable off an input), *Guitar: a .nam amp on the board*, *Bass: a board split by frequency*, *Mixer: a board's exposed controls*, *Guitar FX: drive, fuzz, chorus, tremolo*, *Guitar FX: octaver, synth, wah, phaser*.
