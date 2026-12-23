# Ruler and global lanes

Builder details for the design page's `#ruler` (Playhead on top, range below, song structure under it). The page itself has the short card; this is
the full text it had up to Version 230 (2026-12-09), with "In the code" and "To build".

12 · Ruler and global lanes

## Playhead on top, range below, song structure under it

[Showing tracks](hiding.md) covers showing and hiding the lanes. This is what a press does in each.

as built

| Where             | Click                                                                                                                     | Drag                                                                                                                        | Double click                                                                           |
|-------------------|---------------------------------------------------------------------------------------------------------------------------|-----------------------------------------------------------------------------------------------------------------------------|----------------------------------------------------------------------------------------|
| Ruler, upper half | Places the playhead.                                                                                                      | With ⌥ held: plays the mix from the pointer while held (Listen).                                                            | —                                                                                      |
| Ruler, lower half | On the range's band: turns the range off or on. An off range keeps a faint outline. Beside the band: places the playhead. | Draws the range, with any tool. Either flag moves that edge.                                                                | —                                                                                      |
| Sections          | On a section: picks it without moving the playhead; ⌫ removes it. On empty space: places the playhead.                    | An edge resizes. The body moves the section *with its time*: a line down through the tracks shows where it lands. ⌥ copies. | On a section: the range becomes it. ⌥: rename in place. On empty space: a new section. |
| Signature, Key    | Places the playhead.                                                                                                      | Carries a change to the nearest bar without one. ⌥ carries a copy.                                                          | Types it: *6/8*, *C minor*.                                                            |
| Tempo             | ⌥-click on a point: step, ramp per second, ramp per beat.                                                                 | A point, by bar and by 0.5 bpm a point. The lane's lower edge sets its height.                                              | Adds a point, or types one's tempo.                                                    |

- **The range** is one thing with three uses. It is the selection in time (cut, copy, paste, delete and insert time all work on it across every track). With L it is the loop, and its band in the ruler gets stronger. With R it is the punch: recording comes in at its start and out at its end. Without a range, L says *no range to loop*.
- **The ruler's drawing** is the mock's (`drawGlobals`): 22 high, the bar numbers and the marks in the upper 10, the range's band from 10 to 21 under them. A numbered bar has a mark 8 high left of its number, and what lies between has one 4 high, all ending where the band begins: the other bars or, where every bar has its number, the beats (the app's own addition). Short marks less than 8 points apart are thinned out. In the code: `RULER_H`, `BAND_TOP` in `timeline/mod.rs`, `draw_grid` and `draw_short_marks` in `timeline/draw.rs`.
- **Over the lanes** the range is an accent wash with a line at each edge. In the ruler it is a band with a flag at each end and, when wide enough, the bar and beat of each end.
- **Snapping a range drawn in the ruler** (Beer, 2026-12-09): while the pointer stays in the ruler, both ends go to the grid only, never to items. Dragged down onto a track, the end is drawn to the edges (and shown transients) of that track's items within the snap distance, else the grid. A flag dragged moves the same way. The range pencil (⇧⌥ in the lanes) still snaps to every item edge in sight. In the code: `edges_on_track_at` and `drag_range` in `timeline/range.rs`.
- **The lanes' ground** is the panel's, with a line under each lane and no bar lines; the labels are 11 points, faint, and stand in the middle of their lane (`LABEL_X` in `lanes.rs`). The tempo's line and points are in the accent, a chosen point ringed. The corner says *2 hidden ▾*.
- **Markers** (⌥M) are a pole and a small flag with a name, drawn over the sections. ⌥\[ and ⌥\] step through sections and markers alike.
- **Sections may overlap;** the lane grows a row for each level. Sections get the track colours in turn.
- **With an arrangement chosen** ([Arrangements](arrangements.md)) each section says its places in it after its name, *2·4*, or *3×2* for an entry that repeats, and a section the arrangement leaves out goes pale.
- **The Comments lane** is a fifth global lane, under Sections, for the comments on a bar and on a stretch of bars, and a section that has one has its bubble at its end ([Comments](comments.md), as built).
