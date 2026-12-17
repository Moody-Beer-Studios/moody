# Editing automation points

Proposed on the design page, `#autoedit` (2026-12-17). Beer approved ideas 1 to 4 of the study "Cubase automation
editing" (https://claude.ai/artifact/4a73xornjRtGRYgE24kD6U): lift a stretch (by the selection, since), shape handles on a
selection, a typed value for the selected points, a value label on hover. Drawing shapes is left for later. Mock part
`window-layout/mock/35-autoedit.js`, demos `aelift`, `aeshape`, `aetype` and `aehover` (the Vocal's volume; the
mock draws its automation rows 72 high while they are shown, for room).

## What it is

- **Lift by the line** (Beer, 2026-12-17: by the selection, not the time range), a plain drag on the line between
  points `i` and `i + 1` (within 6 points of it, no point within 6). The points lifted are the row's selected points
  when both `i` and `i + 1` are selected, else `i` and `i + 1` alone, which become the selection. They move by `dv`
  in the parameter's own units (⇧ a tenth), clamped. On the first move a new point goes in at `first − r` and at
  `last + r` (`r` the ramp, 10 ms), each with the curve's value there at the press, unless an unlifted point already
  lies within `r` on that side. The lifted points stay selected. The line that a drag would lift is drawn in the
  accent, 2.5 points, while pointed at (with the tag *Lift this line* or *Lift the 4 selected points*) and while
  dragged; the label beside the pointer is `+3.0 dB · −2.5 dB → +0.5 dB`. One undo step; Esc takes it back. A drag
  on a point is unchanged: it moves the selected points and adds none.
- **Handles**, with two or more points selected on a row: a dashed box from 12 points before the first to 12 after
  the last selected point, 7 above the highest and below the lowest (22 high at least). Handles 7 × 7 drawn, 18 × 18
  to grab, taking the press before a point: `tl` tilts the left end (`v += dv · (t1 − t) / (t1 − t0)`), `tr` the right
  end (`v += dv · (t − t0) / (t1 − t0)`), `tm` scales toward the row's floor (`v = min + (v − min) · f`, `f` making
  the highest selected value follow the pointer), `rm` squeezes around the middle of the selected values (`f = 1 +
  dv / half their span`, down squeezes, up spreads). Each one undo step; ⇧ a tenth; Esc takes it back. The label
  beside the pointer: `Tilt the right end: −3.4 dB at the end`, `Scale toward the floor: ×0.80`, `Squeeze around
  −2.5 dB: ×0.60`. A handle's name shows on hover.
- **Typed value**, the automation row's head: with points selected on that row, the value part shows the first
  selected point's value in the accent (dotted underline, `…` when they differ) and `n pts` before it; it replaces
  the value at the playhead until nothing is selected. A click opens the kit's value box (`kit/value.rs`); Return
  sets it: one point to the value, several all by `typed − first`; Esc leaves it. Clamped, one undo step. Also in
  the palette, *Set the value of the selected points…*.
- **Hover label**: a point under the pointer (the 6-point grab) shows `bar.beat · value` in a small panel above
  it, the same as while a point is dragged.
- Selection as now: click, ⇧ and ⌘, the rubber band beside the points across rows.

## In the code

- The table: `crates/moody-ui/src/gestures/automation.rs`. The lift is a plain drag on `SEGMENT` (today a place only
  with ⌥, which bends it), taken before `BESIDE`'s rubber band; the four handles are places of their own, before `POINT`. `⇧⌥`
  inside the range (`ROW`, moves in time) is unchanged.
- Drawing and presses: `timeline/auto.rs` (`GRAB` 6, the curve, the drag's value box), `timeline/autohead.rs`
  (`press_auto_head`, `on::VALUE`).
- The actions: `moody-core/src/automation.rs`. The lift and the handles end in one undo step each; `move_points`
  and `set_point` are the neighbours. Likely new: `automation.lift_points` (lane, points, delta, ramp) and
  `automation.shape_points` (lane, points, kind, amount), and `automation.set_values` (lane, points, value,
  relative) for typing.

## To build

- Lift: with points 2 to 5 selected, a drag of 20 points up on the line between 3 and 4 moves 2 to 5 by the same
  amount, adds a point 10 ms before 2 and after 5 at the curve's old values, and leaves every other point; one undo
  step restores it. A drag on the line between two unselected points lifts those two alone, with the same two new
  points. A drag on a selected point adds no points. Mock: `aelift`.
- Handles: `tr` dragged down lowers the last selected point most and the first not at all; `tm` keeps every value
  above the floor and the floor's distances in proportion; `rm` keeps the middle. Mock: `aeshape`.
- Typed: with three points selected, typing `-6` in the head moves the first to −6 dB and the other two by the same
  difference. Mock: `aetype`. Assert the head's text with `texts_in`.
- Hover: the label's text near a hovered point (`texts_in`). Mock: `aehover`.
- Look at each with `rig.look_at` on the row.
