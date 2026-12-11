# An audio item's notes to MIDI

Builder details for the design page's `#tomidi` (an audio item's notes as a MIDI item). A proposal of 2026-12-11, not
built; mock states *Notes to MIDI…*, *With the bends*, *The MIDI item it made* (the item's right-click menu has the
line in the mock).

The idea came from Nota's *Convert Melody*; only the idea is taken. Melody only: Beer wants Moody small, so no
model (basic-pitch) and no ML runtime. Chords are out of scope.

## The design

- **`item.notes_to_midi`**, *Notes to MIDI…* in an audio item's right-click menu (beside *Render items in place*), the
  Item menu and the palette (words: audio to midi, convert, melody, transcribe, hum, sing to midi).
- **A sheet** (a task window, 360 wide): *From Vocal take 3 · 26 notes, E4 to D5, one at a time*, a picture of the
  notes over the sung pitch (the Pitch view's look, small), *Velocity* (*From how loud* · *All 96*), *Bends*
  (*Off* · *As pitch bend*), a line on where the notes come from, *Cancel* and *Make the MIDI item*.
- **The notes are the Pitch view's** (`moody_analysis::item_notes` with the item's `PitchEdits`): the cuts, joins,
  moves and corrections made there come out as made. A note's pitch is its centre, rounded to the semitone (the
  corrected one where it was corrected); its start is where the note starts (an onset where there is one); its end
  where it ends. Unvoiced stretches give no notes.
- **Velocity from how loud**: each note's level (the frames' level over the note, as `levels` measures) mapped so
  that the loudest note of the item is about 120 and 30 dB under it about 20.
- **As pitch bend**: the pitch line within each note against its row, as pitch bend events at ±2 semitones (the
  item's bend range), thinned to changes over 3 cents; the scoop into a note and the vibrato come along.
- **Make**: a new MIDI track under the audio's, named *Vocal take 3 notes*, in the audio track's colour, with no
  instrument (its header says so, as an empty MIDI track does), and the item at the audio item's place and length.
  One undo step. Several audio items selected: one MIDI item each, on one new track per source track.
- **What it cannot do**: a line that plays one note at a time only. A strum or a chord gives its loudest note; the
  sheet's first line says *one at a time* so nobody expects chords.

## In the code

- The notes: `crates/moody-analysis/src/notes.rs`, `pitch.rs`, `tune.rs` (`item_notes`); the item's edits:
  `crates/moody-core/src/pitch.rs`, `moody_model::PitchEdits`.
- Levels: `crates/moody-analysis/src/levels.rs`. MIDI items and controllers (pitch bend): `crates/moody-core/src/midi.rs`,
  `controllers.rs`.
- The item menu: `crates/moody-ui/src/menu.rs`; the mock: `window-layout/mock/28-tomidi.js`.

## To build

1. In moody-core: an action that makes a MIDI item from an item's notes (velocity, bends), one undo step, a new
   track under the source. Tests: a sine glide of three held pitches gives three notes at those pitches; a note
   corrected in the Pitch view comes out corrected; bends on, a vibrato gives bend events around 8192.
2. The sheet and the menu line. The rig asserts: the sheet's first line counts the notes; *Make* adds a track
   named after the item under it, with an item at the same bars; ⌘Z takes both away. Look at the sheet's picture.
