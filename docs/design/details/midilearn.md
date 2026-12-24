# Play an effect's settings by MIDI

The design page's `#midilearn`, decided 2026-12-24: built after `#fxpanels`. Beer: "I hadn't thought of 'midi learn' yet, but how could we
integrate that here? Especially the sliders with 2 handles". It stands on `#fxpanels` (its rows and its bar with two
ends) and takes what the Pedal board has (`guitar.md`, *Control by MIDI*) to every built-in. Mock part
`window-layout/mock/44-midilearn.js`; the controller drawn there is the mock's, not Moody's.

## What it is

- **Learning** is a state of one effect's window, begun by the MIDI button in its bar (before the track's chip, which keeps
  only its colour where there is no room). A press on a value then picks it instead of moving it; the next control that
  comes in is tied to it, and the next value without a tie waits. The knob just tied is not heard as a new one: it plays
  its value on. Only another control ties the next. Escape, the button, or closing the window ends it; what was tied stays.
- **From a right click** only what was asked is learnt, and learning ends by itself.
- **A bar with two ends** is two values, so two ties: within 16 points of an end it is that end, outside them the nearest,
  between them both. A knob that would push an end past the other stops there. **Both** is a tie of its own: it keeps the
  distance between the ends (in octaves) and goes from the lowest to the highest place where both keep to their ranges.
  It takes the place of the ends' own ties, and they of it.
- **Time:** a knob plays what the row shows, the note or the row's own time.
- **Catch** (the default for a new tie; one made before keeps jumping): the value follows once the control has passed it, or
  come within 1 % of it. A value changed by anything else is caught again. The ring is where the control stands, once it
  has been heard. Choices and switches never wait.
- **A note** turns a switch over, or holds it on only while it is down (the default for the Stutter's Hold); takes the next
  choice, round to the first; and on a bar goes from one end of the reach to the other, as on the board today.
- **One control may play several values.** Learning one that already plays something says so.
- **The tag** says `CC 21` or `Note 36`; the EQ's three columns only the number. `↔` stands before one that plays both ends.

## In the code

- `moody-ui/src/mixer/ties.rs`: `learn_midi`, `follow_ties` (every frame, whether or not a window is open), `play_tie` (a preview,
  one undo step 0.4 s after the last move), `tie_text`. All of it looks for a board (`tied_boards`).
- `moody-model/src/board.rs`: `Tie` (`key`, `port`, `channel`, `control`, `low`, `high`), kept in `Board::ties`.
- `moody-core/src/board.rs`: `board.tie_midi`, `board.untie_midi`, `board.set_midi_range`.
- `moody-engine/src/midi_io.rs`: `ControlIn`; `Engine::listen_controls` and `controls`. A note let go comes in too, and `heard`
  drops it: *While held* needs it.

## To build

- After `#fxpanels`' rows and bar with two ends. In this order: ties on any built-in's slot, with the right click and the tag;
  learning row after row; both ends; catch; the tag's panel.
- `Tie` gains what is new with defaults that read an old project as it was (jump, not held); a board's ties stay in the board,
  any other fx's on its slot. Both ends are one tie with two keys.
- A preset and a copied fx carry their ties, as the board's do.
- The gesture table: the bar's button, a press on a value while learning (all of a panel's places), the right click on every row,
  the tag's click.
- To look at first: whether a tied value's moves are written as automation the way a drag's are, and what a tie does while
  automation plays the same value.
- The rig asserts, on simulated MIDI: two controls tie two rows in order, and the same control does not tie the second; learning
  is an undo step a tie; the ends never cross; both keep their distance; nothing moves until the control passes the value;
  a held switch goes off with its note; an old board's ties play as before.
- With a real controller: how catching feels, and whether a frame's pace is enough for a quick turn.
- The docs: the effects' page, where *Control by MIDI* is said of the board only.
