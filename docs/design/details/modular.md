# A modular synth, and LFOs on any value

Builder details for the design page's `#modular` (proposal, 2026-12-10). The page has the short card and the
mock; this has what a builder needs. Nothing is built.

Beer (2026-12-10): "I would also love to be able to build a modular synth in Moody. And also to be able to have
LFO control of parameters. Maybe that can be done by having a MIDI out for a modular synth and then being able
to set the output of that to the input of another track or plugin or automation or something."

The proposal takes that as three pieces that share one idea, a control signal:

1. **Modular**: the Pedal board's graph (`#guitar`) as an instrument, with synth nodes and control cables.
2. **MIDI out and Mod out**: what a Modular sends elsewhere. MIDI goes to another track's MIDI input; a Mod
   out is a control that any automation row can follow.
3. **Modulation on an automation row**: any value Moody can automate (fader, pan, send, a built-in's value, a
   plug-in's parameter) moved around its curve by an LFO of its own, a track's level, or a Mod out.

Rather than turning a control into MIDI CC to reach another track (Beer's first thought), a control stays a
control: it reaches a plug-in's parameter straight away, at the automation grid's rate, with no 0–127 steps
and nothing to learn. MIDI stays MIDI, converted by MIDI to CV and CV to MIDI.

## The Modular

- One built-in with the board's model (`moody_model::board`) and window (`mixer/board.rs`): the same nodes,
  cables, palette, port lights, exposed rows and ties to MIDI. As an fx it starts In → Out (the Pedal board);
  as an instrument it starts MIDI in → MIDI to CV → Osc → Filter → Amp → Audio out. Whether both carry one name is open.
- **Control cables.** A node may have control outs (◆, on its right edge) and its rows may take control ins
  (◆ along its top edge; on a node of controls only, on its left edge where sound would come in). A cable
  from a control out is let go on a node; a small list of its rows shows the one under the pointer, and the
  cable lands on that row. Each cable has an amount, −100 to +100 % of the row's range (pitch: 1 V/oct, a
  semitone per 1/12), drawn on the cable; a drag on it changes it, ⌥-click turns it over. Several on one
  row are summed, around the row's own value. Controls are signals at the sound's rate in the graph's
  buffers, so FM and audio-rate modulation work, and a row reads its control per frame where its DSP can
  (cutoff, pitch, level) or per `auto::STEP` where it cannot (a built-in's other values glide as now).
- **Three kinds of cable and port**: sound (thick, round), control (thin cyan, diamond) and MIDI (dotted
  violet, square). A cable joins ports of one kind only; a control may also go into a sound input (both are
  buffers at the sound's rate).
- **In and out**: *MIDI in* (from the track's input, a port, or another track's MIDI out; channel), *MIDI out*
  (to another track, a hardware port, or a plug-in instrument node on the patch), *Audio in* (the track's own
  sound, another track before or after its fader as a sidechain, or a device input; the board's In is this
  node), *Audio out* (the track's sound, the board's Out; or another track's input, like a send). Several of
  each may be on one patch.
- **Converters**: *MIDI to CV* (MIDI in, controls out: pitch, gate, velocity, wheel, pressure, bend, a chosen
  CC, the clock; rows voices 1–16 or mono, glide, legato, bend range, priority), *CV to MIDI* (controls in: a
  pitch and a gate become notes with a velocity, a value a CC, bend or pressure; MIDI out), *Follower* (sound
  in, its level as a control) and *Pitch* (sound in, the note it hears as pitch and gate, the Tuner's detector).
- **Nodes** (first set): Osc (saw, square with width, triangle, sine; octave, tune, fine; PolyBLEP as
  `fx/synth.rs`), Noise (white, pink), Filter (`fx/svf.rs`: low, band, high, 12 or 24 dB; cutoff, resonance,
  drive, key follow), Amp (level, pan, curve), Env (ADSR, velocity), LFO (`fx/lfo.rs`: shapes, note or Hz,
  phase, restart each note or bar or free, fade in, bipolar), Random (sample and hold, smooth), Sequencer (up
  to 32 steps on the song's grid, note, gate and value per step, swing, direction, reset), Quantize (to the
  song's key, `moody_model::key`), Slew, Math (add, multiply, invert, offset, min, max), Voices,
  Mod out; and every built-in and plug-in fx, as on the board.
- **Voices.** The nodes between MIDI to CV and the Voices node are played once per voice (a copy of their state
  per voice, up to 16); the Voices node sums them (spread, detune, steal oldest or quietest); what comes after
  plays once. A plug-in can only be placed after Voices (one instance). Without a Voices node the patch is
  mono.
- **MIDI out to a track**: that track's MIDI input (`TrackProps::midi_in`) gets a second kind beside a port:
  another track (`MidiIn::Track(TrackId)`), listed as *Seq Lab › MIDI*. The engine plays the sending track
  first in a block, as it does a send's source. A cycle (two tracks feeding each other) is refused.
- **Mod out** (Mod 1, Mod 2…, renamable; range bipolar or unipolar; smooth) is a control published by the
  track, read by modulation on any row (below). The sending track plays first, as for MIDI out.
- A Modular with no Out wired makes no sound: a track kept for what it sends. Such a track needs no items.

## Modulation on an automation row

- `AutoLane` gets an optional `Modulation { source, depth, … }`. Source: `Lfo { shape, note or hz, phase,
  restart }`, `Level { track, attack, release }` (an envelope follower; a duck when the depth points down)
  or `ModOut { track, out }`. Depth in the row's own units, ± around the curve (or one way for Level).
- The row's curve stays the centre: the value played is `curve(t) + depth × source(t)`, clamped to the
  row's range. A row with no points modulates around the control's value.
- **Engine**: `auto.rs` already takes each lane's value at a node every `STEP` (64) frames and ramps gains
  frame by frame; a modulated lane adds the source's value at the same nodes. An LFO is computed from the
  song's position (so render and playback agree); a Level or a Mod out is read from what its track produced
  in this block, which is why that track plays first. A plug-in gets the value as `CLAP_EVENT_PARAM_VALUE` at
  the node, as automation does today (`moody-plugins/src/plugin.rs`); CLAP's `PARAM_MOD` (a plug-in drawing
  the modulation itself without losing its own value) and VST3's per-sample offsets are later refinements.
- A lane that is modulated and in touch or latch writes the centre, not the moved value.
- **The row**: a chip in the row's head says what moves it (`∿ 1/2`, `⤓ Drums`, `◆ Mod 1`); a click opens a
  small panel: the source (LFO, a track's level, a Mod out), its rows, the depth, *Write as points* (one undo
  step, makes plain automation) and *Remove*. In the row, a band in the cyan control colour shows the depth
  around the curve and a thin line where the value is moved to. Action `automation.modulate` (palette, the
  row's menu): adds or changes it. Adding modulation to a value with no row adds the row.
- Undo: every change to a modulation is one step.

## Mod devices in the chain

- A device in `TrackProps::fx` (an `FxSlot` whose kind is a modulator: LFO first; then an envelope follower of the
  track's own sound, Random, a Sequencer) that passes sound through untouched and keeps a list of targets:
  `Vec<ModTarget { target: AutoTarget, amount: f64 }>`, amount −1 to 1 of the value's range. Any `AutoTarget`
  of the same track: a value of any fx in the chain (before or after the device), a plug-in parameter, the
  fader, pan, a send.
- Its window: its picture (the shape over two bars, where it is now), its rows (shape, note or Hz, phase,
  restart, fade in, bipolar), then *Moves*: a line per target with a ± amount bar (drag; past the middle turns
  it over) and ×. A target is added by dragging the ◆ out of the window onto a value (a row of a built-in's
  panel, a plug-in's last touched parameter, the fader or pan in a header or the mixer), or from *+ Add*, the
  automation target list.
- On the target: a built-in panel's row says *◆ LFO +20 %*; an automation row of that value shows the device
  as its source (`ModSource::Device(FxId)`), band and line as for any source. A row can have one source; a
  value moved by a device and by its row's own LFO sums both (open: or refuse the second).
- Engine: the device's value is taken at the automation nodes (`auto::STEP`), and added to each target's
  curve there, as a row's own source is. Bypassing the device stops it moving anything.
- Undo: adding, removing a target and every amount change are one step each.
- The mock: state `modchain` (an LFO in the Bass's chain moving cutoff, drive, pan and a send).

## On the Pedal board

The board gets the same control cables and the control nodes (LFO, Env, Random, Math, Slew, and an envelope
follower that listens to the board's input), so a tremolo on an amp's gain or a delay time that follows the
pick is a cable. A board's Mod out works as a Modular's.

## Decided

- Build the Modular first (Beer, 2026-12-10). How an LFO reaches automation (the row, a device in the chain, a Mod
  out) is decided after it: Beer is not sure about the row. The sections on those below are proposals.
- MIDI in and out, audio in and out, and converters between MIDI and controls (Beer, 2026-12-10).

## Open

- One name for the board and the Modular.
- The depth as a curve of its own; a modulated value's bar showing where the modulation has it.
- Patches to start from (bass, pad, pluck, drone, random melody) as presets.
- A sampler node, a wavetable oscillator, a drum voice.

## In the code (what it builds on)

- The board: `crates/moody-model/src/board.rs` (`Board`, `Node`, `Cable`, `Exposed`, `Tie`),
  `crates/moody-dsp/src/fx/board.rs` (order, latency alignment, values numbered `node << 12 | value`),
  `crates/moody-core/src/board.rs` (actions `board.*`), `crates/moody-ui/src/mixer/board.rs` (the window,
  `BoardView`), `crates/moody-ui/src/mixer/ties.rs` (MIDI learn).
- Oscillators and filters to reuse: `fx/synth.rs` (PolyBLEP oscillator, resonant low-pass), `fx/svf.rs`,
  `fx/lfo.rs` (`Lfo`, `SHAPES`, `period_secs`, tempo-locked phase).
- Automation: `crates/moody-model/src/automation.rs` (`AutoTarget`, `AutoLane`), `crates/moody-engine/src/auto.rs`
  (`STEP` 64, nodes), `crates/moody-ui/src/timeline/auto.rs` (the row).
- MIDI input of a track: `MidiIn` in `crates/moody-model/src/midi.rs`; instruments are plug-ins today
  (`instrument` in `crates/moody-core/src/midi.rs`).
- The mock: `docs/design/window-layout/mock/24-modular.js` (`modular1`, `modular2`, `modauto`, `modsrc`).

## As built (engine)

- Model: `Board::wires` (`Wire`: from, out, to, value name, amount) and `Board::midi` (`MidiCable`);
  `MODULES` and `module_ports` give each node of the Modular's own its sound ins/outs, controls by name and
  MIDI in/out (`Board::all_ports`); `order`, `reaches` and `check` take all three kinds of cable. A cable's
  amount is not in `shape`: it is a value, set as `node_param(WIRES, place)` (place among `Board::wires`).
- DSP: `crates/moody-dsp/src/fx/modular.rs` (the `Module` trait, `moved`, each node's values and its code;
  `Unit::Semitones` for pitch, moved by octaves), the runner in `fx/board.rs` (stretches of 32 frames when a
  board has wires or modules; nodes after MIDI to CV and before Voices run once per voice; an fx's value a
  cable moves is set at each stretch's start from its base; voice allocation in `Notes`).
- Engine: `rack.rs` `make_board` (modules by `Part::of`, wires with the target's `ParamDesc`).
- Core: `crates/moody-core/src/board.rs` (`board.wire` sets or changes an amount, `unwire`, `connect_midi`,
  `disconnect_midi`; `modular_patch`, `MODULAR`), `track.add_instrument` with kind `modular`.
- Window: `crates/moody-ui/src/mixer/board.rs` (`NodeBox::controls/cins/midi_in/midi_out`, `Lead`,
  `MixPress::BoardLead/BoardAmount`, `draw_leads`, `draw_amounts`; a cable dropped on a box asks the palette for
  the value, not a list under the pointer as the mock has it; MIDI ports on the left/right edges, not top/bottom);
  theme tokens `control`, `midi`; places `BOARD_CONTROL_OUT/IN`, `BOARD_MIDI_PORT`, `BOARD_CONTROL_CABLE`,
  `BOARD_MIDI_CABLE`. A Modular counts as the track's instrument (`plugins::is_modular`).
- Tests: `crates/moody-engine/tests/it/modular.rs`, `moody-ui/tests/it/window/board.rs` (`modular_rig`); listening case `listen::a_modular_synth_plays_a_line_and_its_chords`.
- Sequencer (up to 16 steps: pitch and on per step, note value, gate, swing; follows the song's beat while it
  plays, runs on at the tempo while it stands), Quantize (the song's key from `Transport::key`, C major where
  the song has none, or a root and scale chosen; `quantized`), CV to MIDI (pitch and gate in, a note per gate,
  again when the pitch changes) and MIDI out (`Fx::midi_out`; `Board::sent`).
- MIDI from a track: `MidiIn::track` (port `track:<id>` in `track.set_midi_input`, refused unless that track's
  board has a MIDI out). The engine collects each sending track's `midi_out` after the block
  (`MidiRt::send_out`, `PlanTrack::midi_key`) and the hearing track plays it in the next block (one block late);
  both tracks are live, not rendered ahead. The input menu lists "From ‹track›"; the header says "← ‹track›".
- The song's key: `Plan::keys`, told in `Transport::key` (root and a mask of pitch classes).
- "Modular sequencer" in Add instrument track (`MODULAR_SEQUENCER`, `sequencer_patch`): a Sequencer track
  (sequencer → quantize → saw, filter, VCA; CV to MIDI an octave down → MIDI out) and a "Bass" Modular hearing
  it. Tests: `midi::a_modular_s_midi_out_plays_another_track…`, `board::the_modular_sequencer_starts_two_tracks…`,
  window `the_modular_sequencer_shows…`; listening case `listen::a_modular_sequencer_plays_itself_in_key…`.

## To build (once decided)

1. Control signals in the board's DSP (control ports, cables with amounts, rows read per frame or per step);
   LFO, Env, Random, Math, Slew nodes; the window's diamonds and amounts. Rig: a cable dropped on a node
   lands on the row under the pointer; the amount drags; an LFO on a Tremolo's depth is heard (a measure of
   the level's swing in `hear.rs`).
2. The Modular as an instrument: MIDI in, MIDI to CV, Osc, Noise, Filter, Amp, Voices; per-voice state. Listening case: a
   mono acid bass and a six-voice pad from the same patch; `splatter_db` on the saw for aliasing.
3. MIDI out, Audio in and out to other tracks, CV to MIDI, Follower, Pitch, and `MidiIn::Track`; the engine's order of tracks. Rig: a Sequencer on one track plays notes on
   another; a cycle is refused.
4. Modulation on automation rows: model, engine (`auto.rs`), the row's chip, band and panel; Mod out and Level
   as sources. Rig: the value at a node equals curve plus depth times the LFO at that song position, in a
   render and in playback alike.
