# Strum selected notes

Decided on the design page, `#strum` (2026-12-17). Beer asked to stretch a selection's starts in time and to strum
a chord as the new Cubase does; the stretch was already there (⌥-drag on a selected note's start or end), so only
the strum is new: ⇧-drag on a note's start or end. Mock part `window-layout/mock/33-strum.js`, demos `strumnotes`
and `strummed` (a chord progression in the first Bass item; by touch a plain drag on a start or end strums).

## What it is

- ⇧-drag on a note's start or end (the 4 points inside each end of a note at least 12 wide) in the piano roll,
  ⇧ at the press, an unselected note added first. The chords of the selection: notes that start before the first
  of them ends, two at least (`Clip::chords`).
- Each chord's strum is signed: + when its starts (its ends, by an end) climb with the pitch, − when they fall,
  as long as from the first to the last (`Clip::strum`). The drag adds 2 ms a point, at any zoom, converted to
  beats at the pressed note; right is +, left −. The notes are spread evenly from the earliest by pitch.
- By a start the ends stay, and the starts stop a 64th before the chord's earliest end. By an end the starts stay.
- Not snapped. The label: `Strum low to high · 40 ms`, `Strum high to low · …`, `Together` at 0. One undo step,
  "Strum notes". A selection with no chord is refused; the status line says so.
- A ⇧-press on the same note within 0.5 s of the last is a ⇧ double click (selects the row), as before.

## In the code

- `moody-model/src/midi.rs`: `Clip::chords`, `Clip::strum`.
- `moody-core/src/midi.rs`: the action `note.strum` (`by` beats, signed; `ends`), `fn strum`; in the menu Change notes.
- `moody-ui/src/gestures/editor.rs`: the `NOTE_END` drag with `⇧` (the plain resize no longer takes ⇧).
- `moody-ui/src/editor/press.rs`: `EdPress::Notes { strum }`, `strum_notes`, `STRUM_SECS_PER_POINT`.
- Tests: `moody-core/tests/it/midi.rs` (`chords_are_strummed…`, `strummed_ends…`), `moody-ui/tests/it/editor.rs`
  (`shift_on_a_note_s_start…`, `shift_on_a_note_s_end…`).
