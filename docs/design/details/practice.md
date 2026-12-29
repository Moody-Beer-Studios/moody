# Practise a section on repeat

Builder details for the design page's `#practice` (the loop, counted in before each pass, slow at first and faster every
few passes; issue #424). Decided 2026-12-29, as drawn, and built. Mock states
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

## In the window

- `⇧L` (`practice.toggle`) starts and stops it; `practice.slower`, `practice.faster` and `practice.hold` are in the Transport menu
  and the palette and can be tied to a footswitch. Stop and `⇧L` put the playhead back where it was; Space and Enter go by
  the setting `stop_returns`.
- It starts once the audio is stretched (`Engine::planning`); after 0.3 s the bar says *getting ready…*.
- *Slower* and *Faster* go to the next speed on the way, from its count-in; past the first or the last speed the practice is laid out
  again from there. *Hold* is a loop of the engine's round the speed.
- An edit is heard from where it is. Another range or another setting goes on from the count-in, at the speed nearest.
- A jump of the playhead inside the range goes there in the same pass; one beside it goes to the count-in.
- Recording, Capture, *drop and record again*, a queued section and a step of the arrangement are refused, saying so. What is
  played meanwhile is not kept for Capture.
- Automation written while practising (touch, latch) lands where it was heard, as one step, when it stops.
- The settings are the app's: `practice_count_in`, `practice_start`, `practice_target`, `practice_step`, `practice_every`
  (Settings › Playback too).
- The card is 292 wide, 20 left of the loop's button and 8 under it. The bar is 40 high, 12 over the foot of the lanes, and over the
  strip of voice commands where both do not fit.

## In the code

- `crates/moody-core/src/practice.rs`: `Practising` (the settings, `speeds`), `lay_out`, `Practice` (`project`, `laps`,
  `route`, `pass`, `leg_of`, `place`: from where the engine is to where in the song that is).
- `moody-core/tests/it/practice.rs`; `moody-engine/tests/it/practice.rs` plays bars over a tempo change at 60, 80 and 100% and
  asserts every onset and the pitch. Listening case `listen-practice`.
- `crates/moody-ui/src/app/practice.rs`: what runs, the card and the bar. `App::song_pos` is where in the song the engine is;
  read that and not `engine.pos()`. `crates/moody-draw/src/kit/practice.rs` draws them.
- `crates/moody-ui/tests/it/window/practice.rs`.

## Not known yet

- Long sections stretched as a voice or as chords at many speeds take memory, and time before they start, for each speed: not
  measured.
