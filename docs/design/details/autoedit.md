# Editing automation points

Proposed on the design page, `#autoedit` (2026-12-17). Beer approved ideas 1 to 4 of the study "Cubase automation
editing" (https://claude.ai/artifact/4a73xornjRtGRYgE24kD6U): lift a stretch inside the range, shape handles on a
selection, a typed value for the selected points, a value label on hover. Drawing shapes is left for later. Mock part
`window-layout/mock/35-autoedit.js`, demos `aelift`, `aeshape`, `aetype` and `aehover` (the Vocal's volume; the
mock draws its automation rows 72 high while they are shown, for room).

## What it is

- **Lift**, a plain drag inside the time range on a row's curve (within 6 points of it, no point within 6): that
  stretch of the row moves by the same amount in the parameter's own units, `dv` from the drag (⇧ a tenth), clamped to
  the parameter's span. On the first move the points of the row inside `[a, b]` are replaced by: `(a, v(a))`,
  `(a + r, v(a + r) + dv)`, the original points inside `(a + r, b − r)` each `+ dv`, `(b − r, v(b − r) + dv)`,
  `(b, v(b))`, with `v` the curve at the press and `r` the ramp, 10 ms (no more than half the range). The stretch is
  drawn in the accent, 2.5 points, while the pointer is on it and while it is dragged; the label beside the pointer
  is `+3.0 dB · −2.5 dB → +0.5 dB` (the change, then the value at the press's time before and now). One undo step;
  Esc takes it back. Only the pressed row.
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

- The table: `crates/moody-ui/src/gestures/automation.rs`. The lift is a new place (the curve inside the range,
  plain drag) taken before `BESIDE`'s rubber band; the four handles are places of their own, before `POINT`. `⇧⌥`
  inside the range (`ROW`, moves in time) is unchanged.
- Drawing and presses: `timeline/auto.rs` (`GRAB` 6, the curve, the drag's value box), `timeline/autohead.rs`
  (`press_auto_head`, `on::VALUE`).
- The actions: `moody-core/src/automation.rs`. The lift and the handles end in one undo step each; `move_points`
  and `set_point` are the neighbours. Likely new: `automation.lift_range` (lane, range, delta, ramp) and
  `automation.shape_points` (lane, points, kind, amount), and `automation.set_values` (lane, points, value,
  relative) for typing.

## To build

- Lift: a press on the curve inside the range and a drag of 20 points up on a 48-point row adds the four points at
  `a`, `a + r`, `b − r`, `b`, lifts the inner points by the same amount and leaves the curve outside `[a, b]` as it
  was; one undo step restores it. A press on a point inside the range still drags the point; off the curve it is
  the rubber band. Mock: `aelift`.
- Handles: `tr` dragged down lowers the last selected point most and the first not at all; `tm` keeps every value
  above the floor and the floor's distances in proportion; `rm` keeps the middle. Mock: `aeshape`.
- Typed: with three points selected, typing `-6` in the head moves the first to −6 dB and the other two by the same
  difference. Mock: `aetype`. Assert the head's text with `texts_in`.
- Hover: the label's text near a hovered point (`texts_in`). Mock: `aehover`.
- Look at each with `rig.look_at` on the row.
