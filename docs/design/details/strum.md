# Spread and strum selected notes

Proposed on the design page, `#strum` (2026-12-17, Beer: stretch a selection of notes in time by moving their
starts, and strum a chord as the new Cubase does). Mock part `window-layout/mock/33-strum.js`, demos `spreadnotes`,
`strumnotes` and `strummed` (a chord progression in the first Bass item; by touch a plain drag on a note does what
the demo shows).

## What it is

- **Spread**, `⌘⌥`-drag on a note body of the piano roll with several notes selected: the pressed note's start
  follows the pointer; every selected start scales about the anchor, `start' = anchor + (start − anchor) · f`, `f`
  from 1/64 to 64; lengths stay. The anchor is the first start, or the last when the pressed note starts with the
  first (as `⌘⌥` on hits). A dashed line at the anchor; the label `×1.55 · 3.4.1`. A press on a note outside the
  selection takes it alone (then the drag is an `⌥` copy, as with one hit). Snapped once `⌘` is let go.
- **Strum**, `⇧`-drag on a note body: the selection's chords are found (by start, a note joins a chord when it
  starts before the chord's first note ends; a chord has two notes at least). Per chord, a signed spread `T`
  (+ low to high, − high to low) is its spread at the press plus the drag at 2 ms a point, whatever the zoom;
  the `k`-th of `m` notes by pitch starts at `at + |T| · k / (m − 1)` (low to high) or `|T| · (m − 1 − k) /
  (m − 1)`, `at` the chord's earliest start; ends stay. `|T|` is held under the chord's shortest note less a
  1/64 note. Label `Strum low to high · 42 ms`, `Together` at 0. Not snapped.
- Both one undo step each, previewed as the other note drags are (`editor_preview`).

## In the code

- The table: `crates/moody-ui/src/gestures/editor.rs`, the `NOTE_BODY` drags (`DRAGGED` frees `⇧` and `⌘`,
  `WITH_ALT` frees `⌘`: both narrow); `⌘⌥` on `HIT` is the model for the spread.
- The press: `editor/press.rs`, `press_note` (the `(edge, stretch)` match ~line 943) and `drag_notes` /
  `stretch_notes` (~1185–1267).
- The actions: `moody-core/src/midi.rs`, beside `note.stretch` (~333): a `note.spread` (factor, anchor, starts
  only) and a `note.strum` (spread in seconds, signed), each with its search words (~466).

## To build

- Two actions in moody-core with tests (spread keeps lengths; strum by chord, both directions, ends kept, a
  strummed chord strummed back to 0 is together).
- The table lines and the press; `tools/gestures.sh` and the export; `#interactions` if what ⇧ means changes.
- The rig: `⌘⌥`-drag a note of the second of two selected chords right doubles the gap, the first chord stays;
  `⇧`-drag right by 20 points strums each selected chord low to high over 40 ms; dragged back to the press the
  notes are where they were; one ⌘Z undoes each. Look at the label and the anchor line with `look_at`.
