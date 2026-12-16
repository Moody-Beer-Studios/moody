# Editor: piano roll and drum grid

Builder details for the design page's `#editor` (A piano roll or a drum grid, over a lane for velocity or a controller). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

16 · Editor

## A piano roll or a drum grid, over a lane for velocity or a controller

It edits one MIDI item, as this section says, or one audio item, as [Audio in the Editor](audio.md) says (its Waveform view as built).

as built a grid chosen by hand: as built controller lanes, the program lane, the notes and conversions with the track's rows: as built channels and drum map editing: proposal editing the neighbours in place: as built

Try *Editor: piano roll* and *Editor: drum grid* above. From top to bottom: the panel's line, a ruler (16), the grid with its keys at the left (46 wide, or 108 for drum names), and the velocity lane (48). Piano rows are 10 points, drum rows 18.

- **The line** says the item and the view, then: *Piano roll \| Drum grid*, the key (or the drum map in the drum grid), *Quantize*, and its strength (100, 75, 50%).
- **The key** is the one in force at the playhead, the same as the Key lane's. With a key set, rows in the key are lighter, the root's rows get an accent wash, the keys name every root and dot the other notes of the scale, and **a note outside the key is red**. The chooser has *No key*, the twelve roots and twelve scales.
- **Notes** are the accent, stronger the harder they are played. Selected notes get an outline in the text colour. Muted notes fade to a third. The notes of the neighbouring items are ghosts at 0.2: a press on one moves the Editor to their item and takes the note ([editing the neighbours in place](#editor-neighbours)).
- **Outside the item** the grid is shaded. The item's ends are tabs in the ruler; dragging one trims the item.
- **The drum grid** has a row a drum, named from the map (General MIDI is built in; yours are files in `drum-maps/`). A hit is a diamond, taller the harder it is played. Hits have no length.
- **The velocity lane** has a bar a note. Selected notes' bars are accent with a cap and are drawn last, so chords can be told apart. A drag sets velocity and the other selected notes change by as much; ⌥-drag tilts across the selection.

| Tool               | In the grid                                                                                                                                                                                                                                                                                                |
|--------------------|------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Select             | Click selects (⇧ or ⌘ adds). Drag moves in time and pitch, with *C4 · 2.3.1* beside the pointer; ⌥ copies; ⌘ suspends snap, or snaps while the button is off. A note's end resizes; with ⌥ it stretches the selection about its other end. ⌥ on empty space draws a note. A band from empty space selects. |
| Draw               | A press adds a note one grid step long and a drag sets its length. In the drum grid a press sets or clears a hit and a drag paints the row.                                                                                                                                                                |
| Erase, Mute, Split | Delete, mute or cut the note pressed. (Hits have no length to split.)                                                                                                                                                                                                                                      |
| A key at the left  | Selects every note of that pitch and sounds it.                                                                                                                                                                                                                                                            |
| Any tool           | ⇧-double-click a note: every note of its pitch from there to the item's end. Erase also sweeps: a drag deletes every note it touches, as one step.                                                                                                                                                         |
| Stretch            | With several notes selected, a note's end stretches them all about the far end, from a 64th to 64 times. In the drum grid a drag on a hit does it.                                                                                                                                                         |
| The ruler          | A click or drag places the playhead. The item's start and end can be taken hold of there (5 points) and trimmed, and in the grid too (3 points) where no note is.                                                                                                                                          |

- **Keys**, after a press inside the Editor: ↑↓ a semitone, with ⇧ an octave; ⌥↑⌥↓ velocity by 1, with ⇧ by 10; ←→ a grid step, with ⇧ a bar, with ⌘ a 128th; ⌥←⌥→ the next note; Q quantize (the selected notes, or all when none are); ⌘A every note; ⌫ delete. ⌘V pastes notes only when notes were copied last. S, G, M, cut, copy and duplicate act on notes while notes are selected and keep their timeline meaning otherwise.
- Notes sound when clicked, drawn or moved (a setting). The view follows the playhead by pages, as the timeline does; an item opened while the playhead plays elsewhere stays in view, as after a scroll, until the playhead is put somewhere or plays into sight. The wheel scrolls both ways; ⌘-wheel and a pinch zoom time about the pointer; ⌥⌘-wheel zooms the rows, from 6 to 36 points. A drag near the edge scrolls in time.
- **Opening an item fits it:** its length across, its notes in the middle. That is the only fit; there is no key for it, and no key zooms the Editor.
- **A note is drawn inside an item only:** the edited one, or a neighbour the Editor goes over to. Beyond every item the status line says *notes are drawn inside an item: trim one to make room*. A new note is one grid step long at velocity 100. A note's end can be taken hold of (4 points) once the note is 12 wide.
- **The grid** is the Editor's own, from its own zoom, not the timeline's. It can be chosen by hand, tuplets too: [the grid chosen by hand](#editor-grid).

**Decided here**

- The panel's buttons are right-aligned in its line, the two views as one segmented control. In the app they start 240 points in and drop out where they do not fit.
- Not built, so not drawn here: any editor for audio (proposed in [Audio in the Editor](audio.md)).

**Editing the neighbours in place** as built (proposed 2026-12-04, Beer chose pencil and ghost notes both; built the same day. Beer: *“just start to place notes in another section and have that section be activated right away”*)

- **The pencil goes over.** ⌥ pressed in the span of another MIDI item on the same lane moves the Editor to that item (selected alone, as a click on it in the timeline; the view stays where it is) and the same press draws there: a note, a grid step long, a drag setting its length; in the drum grid a hit, a drag painting the row. One undo step, the note's: going over is not a step, as selecting is not.
- **A ghost can be taken.** A press on a neighbour's note goes over the same way and then is a press on that note: it is selected, a drag moves it, ⌥-click deletes it. The double click that goes over now does so on its first press. A ghost under one of the item's own notes stays under it: the item's own note wins.
- **Empty space stays the item's.** A plain click or a band in a neighbour's span does what it does today (the playhead, a band over the item's notes): only drawing or a note goes over, so a click to place the playhead never changes what is edited.
- **Where it lands shows.** A neighbour's span is shaded half as much as the ground where no item is, its ends are thin lines in the grid and its name sits in the ruler, dim. With ⌥ held the pencil badge shows only where a press would draw; over ground with no item there is none, and a press there says, as today, *notes are drawn inside an item: trim one to make room*.
- **Not** every item on the lane at once (REAPER's “edit all items”): a band, Quantize and ⌘A stay with one item, so what a key does is never spread across items unseen.
- **Differs:** a named neighbour's name is drawn dim at the top of its span in the grid, not in the ruler, where it would meet the bar numbers. The two shades are close (the ground outside the item was already only a little darker); the neighbour's ends, faint lines, tell the spans apart more than the shade does. The double click on a ghost is gone: its first press goes over.
- **In the code:** `editor/press.rs` `editor_press` (a ghost goes over with `editor_switch_to`, then is pressed as a note of its item; ⌥ on empty ground goes over by `editor_neighbour_at`), `editor_pencil_at` for the badge; `editor/draw.rs` `NEIGHBOUR_SHADE`; `gestures/editor.rs` the `GHOSTS` Click, Drag, Hover and Escape lines; a ghost takes REAPER's keys as a note does (`gestures/reaper.rs`). Tests `editor::a_press_on_a_ghost_of_the_next_item_edits_that_item_and_takes_the_note`, `editor::the_pencil_in_the_next_item_s_span_edits_that_item_and_draws_in_it`, `editor::the_drum_grid_shows_the_next_item_s_hits_as_ghosts_and_paints_in_its_span`.

**Step input** (proposed and built 2026-11-28; Beer chose the grid for the length)

- **A button *Step* in the Editor's line**, after Quantize's strengths, lit while on (`editor.toggle_step`, in the Editor menu and the palette, no key by default). On, the Editor's playhead is the step cursor, a line in the accent colour at the grid line at or after it.
- **A note played** on the track's MIDI input is written at the cursor, as long as the grid's step, at the velocity it was played with, and the cursor moves on one step. Notes that start within 50 ms of each other are a chord: one step. Holding a note while another is played ties nothing; each is its own note.
- **Keys while it is on:** → moves on a step with no note (a rest), ← back one, ⌫ takes back the last step written and moves back to it, ⇥ lengthens the last step's notes by a step (a tie). Esc or the button turns it off. Every step written is one undo step.
- **The length is the grid's** ([the grid chosen by hand](#editor-grid), tuplets too): one control fewer, and the grid already says what a step is. Dotted and triplet steps come from the grid's own choices.
- **The item grows** to take a note written past its end, as Draw does. With no MIDI item selected the button is greyed.
- **Not** the computer keyboard as a piano: the keys above stay the timeline's. That is a separate proposal if it is wanted.

**Built**

- `note.step` (the item, a start and a length in beats, the pitches and their velocities by commas, a channel; or `tie`, beats to lengthen the notes named) is one undo step, *Write a step*, and grows the item to hold what it writes. `editor.toggle_step` is in the Editor menu and the palette.
- The engine keeps the notes struck on the track's MIDI input while step input is on (`Engine::set_step_midi`, `step_notes`); the window gathers a chord for 50 ms and writes it. The keys are taken with no modifier held, wherever the last press was.
- In the code: `crates/moody-ui/src/editor/step.rs`; `moody-core/src/midi.rs` `step`. Test `editor::step_input_writes_what_is_played_a_grid_step_each_with_rests_a_chord_taken_back_and_a_tie`.

### The grid chosen by hand, tuplets too

as built (2026-11-26).

Try *Editor: a quintuplet grid* above and press *Grid: 1/16 quintuplets ▾* in the panel's line. Before, the Editor's grid was always the finest power of two of the beat (down to a 64th) whose lines are 12 points apart at its zoom: zooming changed where a note landed, and nothing gave a triplet or a quintuplet. Now the grid is chosen: a note value, and how each step of it is divided.

- **A *Grid* button in the panel's line,** just before *Quantize*, which uses it: *Grid: auto, 1/16* while it follows the zoom (not lit), *Grid: 1/16* or *Grid: 1/8 triplets* once chosen (lit). The app's button has no ▾, as the Key button has none. The piano roll and the drum grid have the same button and the same grid.
- **Its menu** has two parts, a line between them (the app's menus have no headings; the mock's are only here). *The Editor's grid*: *Follows the zoom* (as built, with the value it is at now), then 1/1, 1/2, 1/4, 1/8, 1/16, 1/32 and 1/64. *Each step*: *Straight*, *Dotted* (2 in the time of 3), *Triplets* (3 in the time of 2), *Quintuplets* (5 in the time of 4), *Septuplets* (7 in the time of 4), and *Other tuplet…*.
- **Any tuplet:** *Other tuplet…* asks in the palette. Type *n* for *n* in the time of the power of two below it (*6* is 6 in the time of 4, *11* is 11 in the time of 8), or *n:m* for any other (*7:8*, *4:3*). The button then says *Grid: 1/8 · 7:8*.
- **The division goes with either half.** *Follows the zoom* and *Quintuplets* divides whatever value the zoom gives by five in the time of four; the zoom then leaves 12 points for a fifth of it.
- **Everything that uses the grid follows it:** a note drawn is one step long and starts on a step; moving, resizing and trimming land on steps; ←→ nudge by a step; *Quantize* and Q pull to the nearest step; a click in the ruler puts the playhead on one. ⌘ suspends it as it suspends snap today.
- **The grid starts again at every bar line,** as built. A tuplet whose group is longer than what is left of the bar (1/8 quintuplets, five in a half note, in a bar of 3/4) is cut short at the bar line, and the next bar starts a whole group.
- **The lines:** bar lines and beat lines as built; the steps between beats are drawn fainter, so a quintuplet grid reads as five between two beats. A chosen grid finer than the zoom shows is still the grid: its lines are left out under 4 points apart, and notes still land on its steps.
- **A shuffle** is a tuplet grid with notes on some of its steps: with quintuplets, notes on the first and fourth of every five are a 3:2 swing; with triplets, the first and third are the usual 2:1. The demo's hats do the first, and its fill takes all five steps of the last beat.
- **It is kept with the view** (`view.json`), one grid for the Editor: the next item opens on the same grid. A project opened anew comes back to the grid it was left on.
- **No keys of its own.** Three actions are in the palette, to be bound by whoever wants one on a key: *Editor grid* (`editor.grid`, a value or *auto*), *Editor grid: straight, dotted or a tuplet* (`editor.grid_division`) and *Editor grid: other tuplet…* (`editor.grid_tuplet`, typed).

**Decided here**

- **A value and a division, not a list of every combination.** Seven values by five divisions would be thirty-five lines; two short lists say the same, and *Other tuplet…* covers the rest.
- **Quantize counts from the item's start**, as built, while the grid starts again at every bar: for an item that starts on a bar line they are the same.
- **Notes stay in ticks** of 960 a beat, as built. Triplets and quintuplets of every value down to a 64th fall on whole ticks; a septuplet step does not, and each note is put on the tick nearest its step, at most half a tick (1/1920 of a beat) away. Every step is counted from the bar line, so that never adds up along a bar.
- **The timeline keeps its own grid,** following its zoom, as built. **To decide:** whether the top bar's snap gets the same menu for the timeline.
- **To decide: one grid for the Editor, or one per track.** Proposed is one: the grid is how you are working now. Per track would let the drums keep quintuplets while the bass is straight.
- **To decide: swing as an amount.** A straight grid whose off-steps are pushed late by a percentage (the 54% or 62% of a drum machine) is not here; a tuplet gives the exact 2:1 and 3:2, and a swing amount can be a later step on the same menu.
- In the mock: the button, the menu and *Other tuplet…* work, and drawing, moving, resizing, ←→ and Q follow the grid. The palette's lines and keeping it in the view are not acted out; in the app they are.

**In the code**

- `crates/moody-ui/src/editor/grid.rs`: `Grid` (a value or none, `n` in the time of `m`), `VALUES`, `DIVISIONS`, `parse_division`, `App::editor_grid`, the menu's lines (`grid_lines`, a context menu, `Target::EditorGrid`) and the three actions. Kept in `view.json` as `editor_grid`.
- `editor/draw.rs`: `STEP_INK` 0.55 of a beat line's strength, `MIN_APART` 4 points. The place in the table of gestures: *Editor button: Grid*.
- The rig: `tests/it/editor.rs`, `a_grid_chosen_by_hand_holds_at_any_zoom_…` and `quantize_pulls_to_a_tuplet_grid_…`.

### Proposed: the lane shows velocity or a controller

Try *Editor: piano roll* above and press the lane's name, *Velocity ▾*, at its left. A MIDI item carries controller events of its own beside its notes: a recording keeps the mod wheel, the pedal and the bend that were played, and a `.mid` brings its own. They play today, and nothing shows or changes them. The lane under the grid is where they go.

- **The lane's name is a menu.** *Velocity* first, then the controllers this item has events of, marked with a dot, so what a recording caught can be found without knowing its number; then the track's named controllers, *Pitch bend* and *Pressure*. A kind that another lane already shows is left out.
- **Any other controller:** *Other controller…* opens the palette with all 128, the ones this item has events of first. Type to narrow, by number or by name (*74*, *bright*).
- **More than one lane:** *Add a lane below* in the same menu. Lanes are 48 points high, as velocity is; the border above a lane drags its height, from 32 to 160. The grid keeps at least six rows: a lane that would take more is not added, and the status line says so.
- **Remove lane** is in the menu too. It takes the lane away and leaves the events in the item, where the dot in the menu still shows them. The last lane stays.
- **A name:** a double click on a lane's name, or *Rename…*, types a name for that controller in place (*CC 74* as *Cutoff*). It is the name the track's automation row for that controller has: from the device map of the track's output where it has one, and what is typed here overrides it for this track, as built for the rows. An empty name gives the usual one back.
- **An event is a dot, and its value holds until the next.** The lane fills under each held value, so a pedal reads as blocks and a wheel as a staircase. That is what is sent: MIDI controllers are single values, and nothing is drawn between them that is not played. Pitch bend is drawn from a centre line. A program is a block with its name in it.
- **Which lanes are shown is remembered per track,** with the view, not per item: opening the next item of the same track shows the same lanes.
- **The drum grid has the same lanes.**

| Tool           | In a controller lane                                                                                                                                                                                                                                                     |
|----------------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Select         | A click selects an event (⇧ or ⌘ adds). A drag moves the selected events in time and value, with *Mod wheel 64 · 2.3.1* beside the pointer; ⇧ is finer in value, ⌘ is the opposite of snap. A band from empty space selects. ⌥-drag draws, as it does notes in the grid. |
| Draw           | A drag writes an event at every grid step it passes, at the pointer's height, over what was there. A click writes one.                                                                                                                                                   |
| Erase          | Deletes the event pressed; a drag deletes every event it passes, as one step.                                                                                                                                                                                            |
| A double click | On an event: types its value. On empty space: adds an event at the value held there.                                                                                                                                                                                     |
| Keys           | ⌫ deletes the selected events. ⌥↑⌥↓ change their value by 1, with ⇧ by 10. Copy and paste take events when events were selected last.                                                                                                                                    |

**Decided here**

- **Two places, two things.** A controller in the Editor's lane belongs to the **item**: it moves, copies, splits and glues with the notes, as a performance does. A controller as an automation row belongs to the **track** ([Automation](automation.md)): it stays on the timeline when items move, and it can ramp between points. Neither is turned into the other without being asked.
- **When both speak for the same controller,** both are sent and the later message wins, as built. The lane says so in its name line, *also automated on the track*, and the row in the timeline says *also in items*. Two actions settle it by hand: *Controller to track automation* (the item's events become points, the item's are removed) and *Automation to items* (the other way, for the selected items).
- **Events and not curves in the item.** A ramp in an item would have to be thinned into events to be sent and to be written to a `.mid`. Drawing with the grid gives the same result and shows what is sent.
- **Velocity stays the first lane** and cannot be removed; with one lane the Editor looks as it does today.
- **To decide: where a typed name lives.** On the track, as above, or in the instrument's device map, so that every track playing that instrument gets it. The track is what is built; a later *Keep this name for the instrument* could write the device map.
- In the mock the menu switches what a lane shows, adds and removes lanes, and *Other controller…* asks in the palette. Typing a name, resizing a lane, the band, typing a value and the two converting actions are not acted out.

**To build**, each step useful alone

- **Built:** actions on an item's controller events, beside the note actions: add, move, set value, delete, with the same refusals in words. The model has the events (`moody-model/src/midi.rs`: `Clip.controls`, `ControlKind`).
- **Built:** the lane's menu and one controller lane, drawn and edited. The rig asserts: a Draw drag of two beats at a quarter grid leaves eight events of that controller and no note changed; a Select drag moves an event's tick and value; ⌫ removes it; splitting the item leaves each half the events inside it. (The rig draws at a sixteenth: two beats at a quarter grid are two steps.)
- **Built:** further lanes and their heights, remembered per track in the view; with them *Rename…*, the double clicks and copy and paste of events.
- **Built:** the two notes, *also automated on the track* and *also in items*; then the two actions that convert. With them the program lane.

**As built: controller lanes** (steps 1 to 4 of To build)

- **The actions** (`moody-core/src/item_controls.rs`): `control.add` and `control.draw` (a stroke: an event a beat given, over the events of that kind and channel from its first beat to its last), `control.select`, `control.move` (beats and a value added, kept inside the item and to the controller's range), `control.set_value` and `control.delete`, one undo step each. An event is named by its place among the item's events, and the events an action leaves are selected (`Selection::controls`); selecting events lets go of the notes and the other way round, so ⌫ and ⌥↑⌥↓ work on what was selected last.
- **The lane's name** is the menu (`editor.lane`, in the palette and the MIDI menu): *Velocity*, the controllers the item has events of with the number and a dot with how many (*CC 1 ● 12*), those the track's device map names, *Pitch bend*, *Pressure*, then *Other controller…*, which asks in the palette with all 128, those in the item first. The name is the device map's, else General MIDI's (*Mod wheel*, *Sustain*, *Brightness*), else *CC 20*; the number is under it in the faint colour, the menu's mark at the right. The keys leave the name 42 points: *Mod wheel* takes two lines, a longer word is cut.
- **Drawn** as above: a dot an event (3.5 in the text's colour while selected, 2.5 in the accent), its value held as a 2-point line to the next event or the item's end, filled at 0.22 to the foot, or to the centre line for the bend. 6 points are left over the highest value. With no events of that kind it says *No mod wheel in this item: the Draw tool or an ⌥-drag draws it*.
- **More than one lane** (step 3): *Add a lane below* (`editor.add_lane`) shows a controller of the item's that no lane shows, else the mod wheel, expression, sustain, the bend and the pressure in that order, 48 points high; refused, in words, where the grid would keep fewer than six rows. *Remove lane* (`editor.remove_lane`) leaves the events in the item; the last lane stays. A lane's menu leaves out what another lane shows, and `editor.lane` refuses it: *lane 2 shows the pitch bend already*. Lanes are stacked from the foot up with 4 points between; the border over a lane (those 4 points and its top line, from its name to the right edge) drags its height, 32 to 160 points and as far as the grid keeps six rows; the lane grows upwards, the others keep theirs; Escape gives the height back. Where the Editor is too low for the lanes they are drawn lower in proportion. Which lanes a track shows, and how high, is kept in the view file (`editor_lanes`); velocity alone is not written.
- **A name**: *Rename…* (`editor.rename_lane`; not on velocity) types a name in place, in a box over the name that reaches into the lane. It is kept on the track (`TrackProps.control_names`, `track.name_controller`, one undo step), over the device map's, and the track's automation row for that controller takes it too (*CC 1 · Vibrato*), as does one added later. An empty name gives the map's, or the usual one, back. A row renamed by hand in the timeline does not rename the lane.
- **The tools** as the table above. A double click on an event types its value in a box beside its dot (Enter sets it, Escape leaves it, a press elsewhere sets it; a value out of range is refused in words); one off the events adds an event at the grid step under the pointer at the value held there (the event before, else the one after, else the pointer's height). ⌘C ⌘X copy and cut the selected events and ⌘V pastes them at the cursor when events were copied last (`control.copy`, `control.cut`, `control.paste`; copying notes or time empties the events' clipboard and the reverse): over the events of their kinds between the first and the last, those past the item's end left out. Draw writes at the start of each grid step of the Editor's grid passed, filling the steps a quick stroke skips between the heights; Erase also takes what a quick stroke jumps over. Other tools than Draw and Erase work as Select. The label reads *Mod wheel 84 · 1.4.1*.
- **Both places** (step 4): while the track's row for a lane's controller has points the lane says *also automated on the track* at its top right (9 points, dim), and while an item of the track has events of a row's controller the row's header says *also in items* after its name. *Controller to track automation* (`control.to_automation`, in the lane's menu while the item has events of it) makes the item's events the points of the track's row for that controller over the item's time (the row is added, named after the map, when there is none) and takes them out of the item; each value holds to the next as it did, so a continuous row jumps at each event. *Automation to items* (`automation.to_items`, in the row's menu) writes the row's points over the selected MIDI items of its track into them, in place of their events of that kind: the value at an item's start, an event a point, a ramp a sixteenth at a time; the points over those items leave the row. One undo step each.
- **The program lane**: *Program* in the menu, after *Pressure*. A program of any bank is shown in it, a block from each change to the next with the program's name, as the track's device map names it, else as the timeline's program rows do (*4*, *12 (bank 1)*). Its dot sits at the program's number, so the tools work as in any lane: a drag up and down changes the number, Draw writes programs without a bank.
- **Differs:** a double click on a lane's name does not rename it (the press opens the menu; *Rename…* is there).
- **In the code** (`crates/moody-ui/src/`): `editor/lane.rs` (`Lane`, `EditorLane`, `LaneShows`, `ControlLane`, `CC_NAMES`, `LANE_H` 48, `LANE_MIN` 32, `LANE_MAX` 160, `KEPT_ROWS` 6, `REACH` 6, `TOP_ROOM` 6, the menu, the palette's choices, the keys, the typing), `editor/mod.rs` (the lanes laid out), `editor/draw.rs` (`draw_lane_name`, `draw_name_typing`), `viewfile.rs` (`editor_lanes`), `gestures/editor.rs` (`LANE_NAME`, `LANE_BORDER`, `LANE_FIELD`, `CONTROL_EVENT`, `CONTROL_LANE`); the core: `item_controls.rs` (cut, copy, paste, `of_kind`, `control.to_automation`, `automation.to_items`), `controllers.rs` (`track.name_controller`); the row's note: `timeline/auto.rs` (`items_have`). The rig: `tests/it/editor_lanes.rs`; the core: `moody-core/tests/it/item_controls.rs`.

### One MIDI channel at a time as built 2026-11-27

Try *Editor: piano roll* above and press *All channels ▾* in the panel's line: the bass riff has an upper voice on channel 2. Every note and every controller event of an item has a channel, 1 to 16, in the model and in the project file. The Editor shows and edits them as one, and nothing sets a note's channel. A part for an instrument that plays a sound a channel needs them apart.

- **A channel button in the panel's line,** after the key: *All channels*, or *Channel 2*, lit while one is chosen. Its menu has *All channels*, then the channels this item uses with what each holds (*12 notes · 4 events*), then *Other channel…*, which asks in the palette.
- **With a channel chosen** its notes are drawn and edited as always. The notes of the other channels are ghosts: grey, faint, behind the others. Nothing takes them: a click passes through, a band and ⌘A leave them out, a key at the left selects only the chosen channel's notes of that pitch. New notes are written on the chosen channel.
- **The lanes follow.** Velocity has bars for the chosen channel's notes only. A controller lane shows and edits the chosen channel's events; the other channels' events of that controller are a thin grey line behind them. Drawing writes on the chosen channel and leaves the others' events alone.
- **⌥-click a ghost** goes to its channel, so the menu is seldom needed. *Show the other channels faintly* in the menu turns the ghosts off.
- **With *All channels*** everything is edited as it is today, and a new note is on channel 1.
- **Moving between channels** is an action on the selection: *Set channel…*, in the button's menu, in a note's right click menu and in the palette. It asks for the channel in the palette. With a channel chosen, the notes moved away become ghosts.
- **No keys of its own.** `editor.channel`, *Next channel* and *Previous channel* are in the palette, to be bound by whoever needs them.
- **The channel chosen is kept with the item,** in the view on this computer: a part with several channels opens the way it was left, and a part with one never shows the question.

**Decided here**

- **Ghosts are grey, not coloured by channel.** Sixteen colours would fight the accent that says velocity and the red that says out of key. What matters is which notes are mine to edit now.
- **The drum grid has the same button.** A kit on channel 10 beside other parts in one item is the same case.
- **To decide: a hardware output.** As built, a track that plays into a plug-in sends each note on its own channel, but a track whose output is a hardware port sends everything on the output's one channel (`moody-engine/src/midi.rs`), so channels programmed here would be lost on the way out. Proposed: the output's channel gets a choice *As written* beside 1 to 16, which sends each event on its own.
- **To decide: track automation of a controller** is sent on the output's channel, or on channel 1 into a plug-in. Whether a row should name a channel is left open until someone needs it.
- In the mock: the button, its menu, the ghosts, ⌥-click on a ghost, *Other channel…* and *Set channel of the selection…* work. *Next* and *Previous channel* are not there.

**To build**, each step useful alone

- *Set channel…* on the selected notes: an action alone, useful before anything is drawn differently. The model has `Note.ch` and `Control.ch`.
- The button and the ghosts in the grid. The rig asserts: with channel 2 chosen, ⌘A selects only its notes; a note drawn is on channel 2; a click on a ghost selects nothing; ⌥-click on it changes the channel shown.
- The lanes following the channel.
- *As written* on a hardware output.

**As built** (2026-11-27)

- The button, its menu, the ghosts, ⌥-click on a ghost, *Set channel of the selection…* (`note.set_channel`, also in a note's place in the MIDI menu and the palette), *Other channel…*, *Show the other channels faintly*, `editor.channel`, *Next channel* and *Previous channel* (round the channels the item uses, All at either end), and the lanes following the channel, as above. The channel shown is kept per item in the view file.
- **Differs:** the ghosts are the dim ink at a third, drawn under the neighbouring items' ghosts' ink. Choosing a channel lets go of the selected notes and events of the others. A note's right click menu has *Set the channel of notes…* (built 2026-11-28, below).
- **Built** (2026-11-28, `editor::a_right_click_on_a_note…`, `editor_lanes::a_right_click_on_a_controller_event…`): the Editor's right click, as the timeline's. On a note or a hit: the note is selected alone when it was not (one of several selected keeps them), and the notes' menu opens: *Cut*, *Copy*, *Paste*, *Duplicate*, then *Quantize*, *Transpose…*, *Mute or unmute*, *Set the channel…*, a *Velocity* submenu, and *Delete*, the Editor menu's lines for notes. On the empty space of the roll or the grid: *Paste notes*, *Select all*, *Add a note…*; the selection stays. On a controller event: it is selected alone when it was not, and *Cut*, *Copy*, *Paste*, *Set value…*, *To automation*, *Delete*. The velocity lane, a lane's empty space, the keys, the ruler and the audio views have none.
- **Not built:** *As written* on a hardware output (to decide, above).
- **In the code** (`crates/moody-ui/src/`): `editor/channel.rs` (`editor.channel`, the menu, `editable`, `writing_channel`), `editor/mod.rs` (`EditorLayout::others`, `channel_button`), `editor/lane.rs` (`ControlLane::others`), `gestures/editor.rs` (`CHANNEL_BUTTON`, `CHANNEL_NOTE`); the core: `midi.rs` (`note.set_channel`). The rig: `tests/it/editor_channels.rs`.

### The drum map is changed in the grid as built 2026-11-27

Try *Editor: drum grid* above: drag a drum's name up or down, right click one, and press the map's name in the panel's line. A drum map is a name and its rows, each a pitch and what it plays. Today a map of your own is a text file, and *Edit drum maps* opens the folder. The rows are already on screen in the grid, so that is where they are changed.

| On a drum's name | Does                                                                                                                      |
|------------------|---------------------------------------------------------------------------------------------------------------------------|
| Click            | Selects every hit of that drum and sounds it, as built.                                                                   |
| Double click     | Renames the row in place, as tracks and sections are renamed. Enter keeps it, Esc leaves it, Tab goes on to the next row. |
| Drag up or down  | Moves the row; a line shows where it will go. The hits move with their row.                                               |
| Right click      | *Rename row* · *Change pitch…* · *Add row below* · *Remove row*.                                                          |

- **Change pitch** asks in the palette: type a note (*C1*, *36*), or play the pad, and the first note that comes in from the track's input is taken. The row's hits are not moved to the new pitch: the map says what a pitch is called, it does not rewrite the item.
- **Notes that have no row** are not hidden. Under the map's rows, below a thin line, there is a dim row for every pitch the item plays that the map leaves out, named by its note (*F♯1 · 42*). A double click on such a name adds it to the map and asks for its name.
- **Removing a row** takes it out of the map only. If the item has hits there, they show among the notes that have no row.
- **The map's name in the panel's line is a menu:** the maps, the one in use ticked, *General MIDI* marked *built in*; then *New map from this one…* and *New map from the notes in this item* (a row for each pitch the item plays, which is the quick way to a map for one kit); then *Rename map…*, *Delete map* and *Show the file*. Names are asked for in the palette. Each map is also a line in the palette (*Drum map: Studio kit*).
- **General MIDI cannot be changed.** The first change to it makes a map of your own, *General MIDI copy*, puts the track on it, and the status line says so. That way nobody has to make a map before they can move a row.
- **A change is written to the map's file at once,** and every track that uses the map shows it. The file stays the plain text it is, so it can still be made by hand or shared.

**Decided here**

- **No drum map window.** A separate table of pitches and names would show the same rows a second time, away from the hits that tell you which row is which.
- **The presets are the maps.** A map is a file in `drum-maps/` on this computer, for every project; the menu lists them. There is nothing else to save or load.
- **To decide: undo.** A map is not part of the project, so a change to one is not in the project's history today. Proposed: a change to a map is a step in the history like any other (*Undo Move row in “Studio kit”*), and undoing it writes the file back.
- **To decide: a project on another computer.** A track names its map; where that map is missing, the grid falls back to General MIDI. Should the project carry a copy of the maps its tracks use, and offer to add them where they are missing?
- In the mock: the menu chooses, copies and deletes maps; a drag moves a row; the right click's *Add row below* and *Remove row* work. Renaming in place, the pitch by pad, and the rows for notes that have no row are told in the status line, not acted out.

**To build**, each step useful alone

- Writing a map back to its file (`drummap.rs` reads them with `toml_edit`, which keeps comments), and actions on the map in use: move a row, rename a row, set a row's pitch, add and remove a row, new map from another, rename and delete a map. A change to General MIDI makes the copy first.
- The gestures on the names, and the menu on the map's name. The rig asserts: a drag of a name two rows down leaves the file's rows in that order and no note changed; a double click and typed text renames the row in the file; the first change to General MIDI leaves the track on a map of its own and General MIDI as it was.
- The rows for notes that have no row.
- The pitch by pad, from the track's MIDI input.

**As built** (2026-11-27)

- All of the above but the pitch by pad: *Change pitch…* asks for a number or a note in the palette (C4 is 60, as the keys are named). Undo was decided: a change to a map is a step of the history (`Session::record_outside`), and undoing it writes the file back, or takes away a file the step made. The first change to General MIDI is two steps: the copy made, then the track put on it.
- The map's name in the line is one button, *Studio kit ▾*, in place of a button for each map. The file is written with `toml_edit` over what it was, so the comments at its top and a row's own stay. *Rename map…* puts this project's tracks that used the old name on the new one, a step each.
- **Differs:** a row for a pitch the map leaves out is named *D2 · 38* (middle C is C4), and its right click has *Add to the map* only. A drag of a name selects that row's hits at the press, as a click does.
- **Still open:** the pitch by pad; a project carrying the maps its tracks use.
- **In the code** (`crates/moody-ui/src/`): `editor/maps.rs` (the `drum_map.*` actions, the menus, `MapStep`, renaming in place), `drummap.rs` (`write`, `new_file`), `editor/press.rs` (`EdPress::DrumRow`), `gestures/editor.rs` (`DRUM_ROW`, `MAP_BUTTON`); the core: `session.rs` (`record_outside`, `take_outside`). The rig: `tests/it/drum_maps.rs`.

**In the code** (`crates/moody-ui/src/editor/`)

- `mod.rs`: `HEAD_H` 20, `RULER_H` 16, `VELOCITY_H` 48, `KEYS_W` 46, `NAMES_W` 108, `PIANO_ROW` 10, `DRUM_ROW` 18, `STRENGTHS`. `draw.rs`: `GHOST` 0.2.
