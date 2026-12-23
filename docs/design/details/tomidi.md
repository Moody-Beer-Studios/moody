# An audio item's notes to MIDI

Builder details for the design page's `#tomidi` (an audio item's notes as a MIDI item). A proposal of 2026-12-11,
extended to chords on 2026-12-22; the sheet is not built, what finds the chords' notes is. Mock states *Chords to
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
- **It starts on the one that fits**: how that is told is still to be found and measured (on GuitarSet, whose solos
  and accompaniments are the two cases). The user's choice stands.
- **Several at once**: `moody_analysis::played`. *Keep* moves its two thresholds; *Normal* is what it has now (a start
  of 0.6, sounding at 0.4). What was heard and is left out is drawn as outlines. No bends, and the item's `PitchEdits`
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

- Several at once: `crates/moody-analysis/src/polyphony.rs` (windows, thresholds, notes) and `polyphony/net.rs` (the
  network); 3 seconds of one core for a minute of sound, not cached yet. Its licence and notice stand beside it and
  go into the About window by `tools/licences.sh`.
- The notes of a line: `crates/moody-analysis/src/notes.rs`, `pitch.rs`, `tune.rs` (`item_notes`); the item's edits:
  `crates/moody-core/src/pitch.rs`, `moody_model::PitchEdits`.
- Levels: `crates/moody-analysis/src/levels.rs`. MIDI items and controllers (pitch bend): `crates/moody-core/src/midi.rs`,
  `controllers.rs`.
- The item menu: `crates/moody-ui/src/menu.rs`; the mock: `window-layout/mock/28-tomidi.js`.

## To build

1. In moody-core: an action that makes a MIDI item from an item's notes (velocity, bends), one undo step, a new
   track under the source. Tests: a sine glide of three held pitches gives three notes at those pitches; a note
   corrected in the Pitch view comes out corrected; bends on, a vibrato gives bend events around 8192.
2. For several at once: `played` in the background with its progress, cached by the file's hash as the pitch is, the
   item's part of the file only and its stretch followed; *Keep* as an argument; a level for each note.
3. The sheet and the menu line. The rig asserts: the sheet's first line counts the notes; *Make* adds a track
   named after the item under it, with an item at the same bars; ⌘Z takes both away. Look at the sheet's picture.
