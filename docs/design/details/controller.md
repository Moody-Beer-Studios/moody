# Your MIDI controller as a panel

On the design page, `#controller`: proposed and decided as drawn on 2026-12-24. Beer, on `#midilearn`: "I could see myself recreating my
Arturia minilab II and then have this controller interface in Moody". It shows and makes the ties of `#midilearn`
(`midilearn.md`) from the controller's side. Mock part `window-layout/mock/45-controller.js`; the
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
- **Steps:** a knob set to *Turns on and on* sends relative values: they add to the value, with no catch and no ring.
- **Octave buttons** of a controller usually send nothing themselves; the drawn keys move along once a note outside them is heard.
- **Where it is kept:** the drawing is this machine's, a file a controller in the settings folder, found again by the
  name of its MIDI input. The ties stay with the effects, in the project. A tie names the control (CC or note, channel, port), never a
  place in the drawing, so one opened without a drawing still plays.

## As built, beyond the mock

- **Steps are found out**: what a knob sends while it is drawn tells whether it has ends (`moody-model/src/steps.rs`, as `#midilearn`
  does), and it is drawn as *Turns on and on*. The button at the foot sets it by hand.
- **Press…** at the foot of a chosen knob takes what pressing the real one sends.
- A CC can be made any of the five kinds (a button often sends one); a note a pad or a button; the pitch bend a fader or a strip.
- *Rename…* in the list under the name. The name is the MIDI input's until then. A drawing without controls is not kept.
- **Laying out has steps back of its own**: `⌘Z` and `⇧⌘Z` go through the drawing while it is laid out and the window was pressed, or a control
  touched, last; `⌘A` chooses all. *Done* gives them back to the project.
- A second controller touched while one is laid out is refused by name, as long as the first is connected.
- An action of its own, `fx.set_values`: a control that plays values of several effects is one undo step.

## In the code

- `moody-ui/src/controller/`: `drawing.rs` (the drawing, its file and the rules of laying it out; pure, with its own tests), `mod.rs` (which
  one is shown, its files and commands, what is heard), `panel.rs` (the layout, the pointer and the keys), `draw.rs`.
- `moody-ui/src/mixer/fromcontrol.rs`: the ties from the control's side: what a control plays, a press or a drop on a value. `mixer/ties.rs`:
  `follow_ties` gives each message to `controller_hears` first; `control_does` plays or learns, for the real control (`Heard::Sent`) and
  the screen's (`Heard::Turned`, which never catches); `let_wait` makes the real one catch after.
- `moody-draw/src/kit/control.rs`: the dial, the groove, the pad, the keys, the label and the frames, on the sheet.
- `gestures/controller.rs`: the zone, playing and laying out.
- Files: `controllers/<name>.toml` in the settings folder. `Lower::Controller` is its window; a layout keeps it (`layouts.rs`).
- What is played on the screen goes through Moody's own port to the armed track that hears the controller (`play_armed`).
- The rig: `tests/it/window/controller.rs`. The docs' picture is `site::controller`.

## To find out with the real one

- Whether touching sixteen knobs in order is pleasant, and whether the drawn knob keeps up with a quick turn.
- What a MiniLab II sends: its two pads' banks, its octave buttons, its strips and the knobs that are pressed.
- A name dragged from the window onto an effect, both in windows of their own: the rig has them inside the main window. Where the system does not say
  where windows are (Wayland), press the name and then the setting.
