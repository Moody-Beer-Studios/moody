# Master and Monitor on one line

Builder details for the design page's `#pinned`. Decided 2026-12-29 and built. Mock states *One line* and *Dimmed, mono,
headphones gone* (`window-layout/mock/63-pinned.js`). Before it they were two rows of 48, or 24 while the tracks were low, each
with a height of its own once its upper edge was dragged (2026-12-16 and 2026-12-21).

- **Where**: at the end of the timeline's track area (Beer, 2026-12-16: "at the bottom (end of the list) and the other tracks
  scroll beneath them"). The lanes and the headers end at the hair line above it, the tracks are cut off there, and the
  scroll's range is the tracks' height against what is left. The wheel over it scrolls the tracks.
- **Height**: 24 (`PIN_H`) and the hair line, 25 together, whatever the tracks' height. Nothing drags it. In a timeline too
  short to leave the tracks 72 points (`LEAST_LANES`) it is gone. `pin_heights` in an older view file is passed over.
- **The master** stands in the headers' columns (`header_layout`) and follows their width: the name, the fx button where a
  track has its pan, and the level block in the tracks' level column. The block is the mixer's fader and meter in one; a drag
  sets `master.set_gain` as one undo step, written to its lane while its automation writes. The fx button opens the fx
  list of its chain. A right click opens the Master menu.
- **The monitor** stands beside it, from the lanes' left edge: 12 in, its name (56), its level block (40; one empty rail, for
  it has no meter), *M*, *Dim*, *Mono*, *Swap*, a gap of 8, *Ref* (`details/reference.md`), *Phones*. It is this machine's, never an undo step.
- **In a narrow lane side** *Swap*, *Mono* and *Dim* give way in that order, one that is on after those that are off, to a
  *+n* that opens the monitor's menu, which has them all.
- **The value** in dB is written while a block is pointed at or held: left of the master's fx, and in the place of the
  monitor's name.
- **Hidden** each on its own: *Hide master track* and *Hide monitor track* in their menus, or their eyes at the end of the track
  list (`track.toggle_hidden` with `master` or `monitor`; `View::master_hidden`, `monitor_hidden`). The other stays where it
  was, beside empty ground; with both hidden the line is gone. The mixer's strips stay. With the monitor muted out of sight the
  status line says *monitor muted*.
- **Not tracks**: a press on a name or the ground selects nothing and renames nothing; a track dragged onto the line lands at
  the end of the list. Every press from the line down is theirs (`press_pinned`).
- Gestures: `gestures/headers.rs`, places `PIN_*`; `gestures/tracklist.rs`, `END_EYE`, `END_ROW`.

## In the code

- `timeline/pinned.rs` (`PinnedLayout`, `PinnedRow`, `pinned_layout`, `master_row`, `monitor_row`, `pinned_place`, `press_pinned`,
  `drag_pinned`, `release_pinned`, `pinned_escape`, `right_on_pinned`, `draw_pinned`); `timeline/mod.rs` (`Frame::below`,
  `Press::PinLevel`, the lanes' bottom), `timeline/header.rs` (`edge_at`, `header_drop`), `fxlist.rs`, `app/query.rs`
  (`Layout::pinned`). Tests: `tests/it/window/pinned.rs`.

## To build

- The master's automation rows; the monitor's fx from the line; a clip mark that stays on the master's block (it is the
  meter's own, which goes out by itself).
