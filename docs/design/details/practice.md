# Practise a section on repeat

Builder details for the design page's `#practice` (the loop, counted in before each pass, slow at first and faster every
few passes; issue #424). Proposed 2026-12-29. The engine's part is built; the window's waits for the decision. Mock states
*Practising*, *Its settings*, *Counting in* and *At full speed* (`window-layout/mock/56-practice.js`).

## How it plays

- What is played is a song of its own, given to the engine in the document's place: a stretch for every speed, one after
  another, each with its count-in, and a route over them (`Engine::set_route`, as an arrangement plays). So one speed
  follows another to the frame, and stopping has nothing to put back.
- A speed is a part of the song's own tempo (25% to 150%). Every time in the section is scaled with it: tempo points keep
  their beats, so a tempo change in the section stays where it is in the music.
- Audio is stretched with its pitch kept, as an item stretched by hand is (`warp::stretched`). A varispeed item keeps the pitch
  its speed gives it; where that speed changes within the item it has one pitch over the whole while slowed. At 100% every
  item is as it was.
- The count-in is whole bars of the signature and tempo the section begins with, on a track of its own: the click track's sound,
  level and output, beats only, heard also with the click muted or a track soloed.
- A frozen track plays live: its file is the song at its own speed.
- At a jump back to the count-in the items fade over the 10 ms every jump of a route has; what fx ring on goes on.
- Refused, saying why: no range, a tempo outside 20 to 400, an item already stretched so far that the speed would pass a
  quarter or four times its own, more than 30 steps.

## In the code

- `crates/moody-core/src/practice.rs`: `Practising` (the settings, `speeds`), `lay_out`, `Practice` (`project`, `laps`,
  `route`, `pass`, `leg_of`, `place`: from where the engine is to where in the song that is).
- `moody-core/tests/it/practice.rs`; `moody-engine/tests/it/practice.rs` plays bars over a tempo change at 60, 80 and 100% and
  asserts every onset and the pitch. Listening case `listen-practice`.

## To build

- `practice.toggle` (⇧L), `practice.slower`, `practice.faster`, `practice.hold`; the settings card on the loop button's right
  click (a line in the table of gestures); the bar over the lanes; the position counting in; the tempo that plays in the top bar.
- The settings are the app's, not the project's.
- The engine is given `Practice::project` as a job's result being heard is (`App::heard_instead`), and `sync_route` its route.
  Everything that reads `engine.pos()` goes through `Practice::place`. An edit while practising lays it out again.
- Audio at a new speed is planned in the background: start once `Engine::planning` is done, and say so if it takes a while. To measure:
  long sections stretched as a voice or as chords at many speeds take memory for each.
- *Slower* and *Faster* go to a speed outside the list by laying out again from it. *Hold* loops the lap (`Engine::set_loop`).
- Recording and Capture are off while practising, and saying so.
- The rig should assert: ⇧L with a range plays from the count-in and without one says to select; the playhead stays in the range at every
  speed; Space puts the playhead back and leaves the project, undo and the loop as they were; an edit while practising is heard.
- The user docs: a section in the page on playing, and the keys.
