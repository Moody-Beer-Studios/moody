# Your MIDI controller as a panel

On the design page, `#controller`: proposed and decided as drawn on 2026-12-24. Beer, on `#midilearn`: "I could see myself recreating my
Arturia minilab II and then have this controller interface in Moody". It shows and makes the ties of `#midilearn`
(`midilearn.md`) from the controller's side, so that is built first. Mock part `window-layout/mock/45-controller.js`; the
dark controller drawn under the window is the mock's, not Moody's. The MiniLab II's arrangement there (two strips, 2 × 8
knobs of which 1 and 9 are pressed too, 8 pads in two banks, 25 keys) and all CC and note numbers are the mock's, not
checked against Arturia's manual. Nothing in the design leans on them: a drawing is made of what is heard.

Left out, parked by Beer (2026-12-24): knobs that play whatever effect window is in front.

## What it is

- **A window of its own**, *Controller*, by the palette (`view.controller`) and remembered with a layout. Its bar: the
  controller's name (a list of those drawn, a new one, save and open as a file), whether it is connected, *Tie knobs*,
  *Lay out*. The foot counts what plays and what is free.
- **The drawing** is a grid of 48 × 27 steps of 12 points. Sizes in steps: knob 5 × 6, fader 4 × 11, strip 4 × 12, pad
  5 × 4, button 4 × 3, keys as wide as what stands above × 7. A knob's name (10.5) and its effect (9.5) stand under it, on a pad
  inside it. While a value moves, and 1.4 s after, it takes the effect's place.
- **Colour:** the arc of a tied knob has its track's colour; an untied one is grey, its line where the real one stands.
  Several ties: the first one's name, *+1* after the effect.
- **Laying out by touch:** while *Lay out* is on, a control that is not drawn is put after the last one; one that is drawn
  is chosen. CC is a knob, a note a pad, pitch bend and CC 1 strips, which go to the left at the height of what
  stands beside them. A new kind starts a row, and so does Enter. *Keys…* takes the lowest and the highest key, since a key and a
  pad both send notes. Nothing heard then plays a setting.
- **By hand:** drag (whole steps), drag around several, ⇧ for one more, arrows, ⌫, the corner to resize. Dropped on one of
  the same size they change places; on anything else it goes back. A control added by hand waits for the real one to be touched.
- **Tying:** a press on a free name waits for a setting; a press on a value ties it. A drag from the name to a row does it
  at once. *Tie knobs* goes on with the next free knob, left to right and row by row. Touching another control while one waits makes that
  the one that waits. A setting has one control, as in `#midilearn`; the message says whose place it took.
- **Turned on the screen**, the value moves like a drag in the effect's window (one undo step a drag), and the real knob
  catches again. The ring on the arc is where the real knob stands; none while the controller is away.
- **Steps:** a knob set to *Turns on and on* sends relative values: they add to the value, with no catch and no ring. This would answer the
  open question of `#midilearn` on knobs without end.
- **Octave buttons** of a controller usually send nothing themselves; the drawn keys move along once a note outside them is heard.
- **Where it is kept:** the drawing is this machine's, a file a controller in the settings folder, found again by the
  name of its MIDI input. The ties stay with the effects, in the project. A tie names the control (CC or note, channel, port), never a
  place in the drawing, so one opened without a drawing still plays.

## In the code

- `moody-ui/src/mixer/ties.rs`: `follow_ties` hears every CC and note and plays the ties; `tied_boards` is what `#midilearn`
  widens to any effect. `heard` drops pitch bend and a note let go; the panel needs both.
- `moody-engine/src/midi_io.rs`: `ControlIn` (port, channel, bytes); `Engine::listen_controls`: on while the window is open too.
- `moody-model/src/board.rs`: `Tie`.
- `moody-draw/src/kit/`: the pan knob and the fader to start from. The dial with an arc and a ring, the pad and the
  keys are new there, each with a row on the sheet.

## To build

- After `#midilearn`. In this order: the drawing's file and the window that shows it, following MIDI; turned on the screen;
  laying out by touch; by hand; tying from this side.
- A tied pad does not reach the armed track (decided 2026-12-24): its note has to be held back in the engine, before the track hears it
  or a recording takes it.
- To settle first: a kind of undo for the layout, which is not the project's.
- Relative values come in several encodings. Which ones a MiniLab II can send is to be read from its manual, and tried on the real one.
- The gesture table: a zone of its own, with places for a knob, a pad, a key, a name, an empty spot and a corner, playing and laying out.
- The rig asserts, on simulated MIDI: sixteen CCs with Enter after eight draw two rows of eight; a drawn control heard again is chosen, not
  drawn twice; a value turned on the screen is one undo step and the control then has to catch; a swap changes both places; a name
  and a press on a value make one tie; a project with ties opens without a drawing; taking a control away leaves its ties.
- With the real controller: whether touching sixteen knobs in order is pleasant, and whether the drawn knob keeps up with a quick turn.
- The docs: a page of its own beside the effects' page.
