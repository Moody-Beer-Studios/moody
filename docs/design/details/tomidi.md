# An audio item's notes to MIDI

Builder details for the design page's `#tomidi` (an audio item's notes as a MIDI item). Proposed on 2026-12-11,
extended to chords on 2026-12-22, decided and built on 2026-12-23. Mock states *Chords to
MIDI…*, *Fewer notes*, *The chords in the Editor*, *A sung line*, *With the bends*, *The line it made* (the item's
right-click menu has the line in the mock).

The idea came from Nota's *Convert Melody*; only the idea is taken. Beer wants Moody small, so no ML runtime: the
chords' notes come from Basic Pitch's network (Spotify, Apache-2.0, 68 KB of numbers) run by Moody's own code, which
Beer chose on 2026-12-22.

## The design

- **`item.notes_to_midi`**, *Notes to MIDI…* in an audio item's right-click menu (beside *Render items in place*), the
  Item menu and the palette (words: audio to midi, convert, melody, chords, transcribe, hum, sing to midi).
- **A sheet** (a task window, 360 wide): *From Guitar Left · 152 notes, E2 to G4*, a picture of the notes, *It plays*
  (*One note at a time* · *Several at once*), then *Keep* (*Fewer · Normal · More*) for several or *Bends* (*Off* ·
  *As pitch bend*) for one, *Loudness* (*As played* · *All the same*), a line on where the notes come from, *Cancel*
  and *Make the MIDI item*.
- **It starts on the one that fits**: several at once where two or more notes sound for at least 45 % of the time any
  does (`moody_analysis::plays_several`), over the items together. On GuitarSet it is right for 345 of 360 recordings
  (178 of 180 accompaniments, 167 of 180 solos). Until it is known neither is lit. The user's choice stands.
- **Several at once**: `moody_analysis::played`. *Keep* moves its two thresholds; a start and sounding on
  at 0.7 and 0.5 for *Fewer*, 0.6 and 0.4 for *Normal*, 0.5 and 0.3 for *More*. What was heard and is left out is drawn as outlines. No bends, and the item's `PitchEdits`
  are not in it.
- **One at a time: the notes are the Pitch view's** (`moody_analysis::item_notes` with the item's `PitchEdits`): the cuts, joins,
  moves and corrections made there come out as made. A note's pitch is its centre, rounded to the semitone (the
  corrected one where it was corrected); its start is where the note starts (an onset where there is one); its end
  where it ends. Unvoiced stretches give no notes.
- **Loudness as played**: each note's level (the frames' level over the note, as `levels` measures) mapped so
  that the loudest note of the item is about 120 and 30 dB under it about 20. *All the same* is velocity 96.
- **As pitch bend**: the pitch line within each note against its row, as pitch bend events at ±2 semitones (the
  item's bend range), thinned to changes over 3 cents; the scoop into a note and the vibrato come along.
- **Make**: a new MIDI track under the audio's, named *Vocal take 3 notes*, in the audio track's colour, with no
  instrument (its header says so, as an empty MIDI track does), and the item at the audio item's place and length.
  One undo step. Several audio items selected: one MIDI item each, on one new track per source track.
- **How right it is** (GuitarSet, real guitar with every note labelled, 36 recordings the thresholds were not chosen
  on; right is the pitch, and the start within 50 ms): of the notes it gives, 79 % are right in accompaniment and 85 %
  in solos; of those played it finds 68 % and 92 %. The network was trained on part of that set, so expect somewhat
  less elsewhere. It is weaker than the pitch detector on single low notes: a bass line is *One note at a time*.

## In the code

- The action: `crates/moody-core/src/tomidi.rs`: `item.make_notes_midi` (items, plays, keep, bends, even, colour), and
  `Session::notes_heard`, which gives the sheet the very notes the action writes. It follows the item's trim, stretch,
  reverse, transpose and the tempo.
- The sheet: `crates/moody-ui/src/tomidi.rs` (`item.notes_to_midi`); its gestures: `gestures/overlays.rs` (`TOMIDI_*`).
  A window of its own (`panelwindow.rs`), inside the main one where the system gives none. It holds the items it was
  opened on, whatever is selected after.
- Several at once: `crates/moody-analysis/src/polyphony.rs` (windows, thresholds, notes) and `polyphony/net.rs` (the
  network); 3 seconds of one core for a minute of sound, found for the whole file when the sheet first asks
  (`moody-ui/src/analyser.rs`) and cached by its hash (`PlayedCache`). The network's licence and notice stand beside
  it and go into the About window by `tools/licences.sh`.
- The notes of a line: `crates/moody-analysis/src/notes.rs`, `pitch.rs`, `tune.rs` (`item_notes`); the item's edits:
  `crates/moody-core/src/pitch.rs`, `moody_model::PitchEdits`.
- Levels: `crates/moody-analysis/src/levels.rs`. MIDI items and controllers (pitch bend): `crates/moody-core/src/midi.rs`,
  `controllers.rs`.
- The item menu: `crates/moody-ui/src/menu.rs`; the mock: `window-layout/mock/28-tomidi.js`.

## Tests

`moody-core/tests/it/tomidi.rs` (the notes, corrections, bends, chords, one undo step), `moody-ui/tests/it/window/tomidi.rs`
(the sheet counts what it makes, tells a line from chords, Cancel, Escape, its own window, silence; pictures in
`target/tmp/look/tomidi-*`), `moody-analysis/tests/it/polyphony.rs`.

## To build

Nothing of what is decided. The card's open questions wait for Beer.
