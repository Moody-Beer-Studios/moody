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

## Decided 2026-12-18

Beer approved the card as the mock has it; the open questions went with these answers: the ramp is always 10 ms
(`moody_core::automation::LIFT_RAMP`); a drag on a line lifts its own row's points only; a typed value for several
points always moves them by the first one's difference; a drag on the head's value still sets the parameter.

## In the code

- The table: `crates/moody-ui/src/gestures/automation.rs`: `LINE` (plain drag lifts; `SEGMENT` is the curve with ⌥,
  which bends), `TILT_LEFT`, `TILT_RIGHT`, `SCALE`, `SQUEEZE` (the handles, before `POINT`), `VALUE` (a click with
  points selected types) and `TYPED` (the box).
- `timeline/auto.rs`: `auto_line_at` (within `GRAB` 6 of the curve), `auto_lift_set`, `auto_box` (`BOX_PAD_X` 12,
  `BOX_PAD_Y` 7, `BOX_LEAST` 22), `Handle`, `HANDLE` 7 drawn, `HANDLE_GRAB` 9 either way (18 square); `Press::AutoLift`
  and `Press::AutoShape` preview the actions while dragged; the tags (`point_tag`, `shape_tag`, `auto_diff`) are drawn
  in `draw_auto_lane`. Escape puts the lifted points' selection back (`app/keys.rs`).
- `timeline/autohead.rs`: the head shows `selected_value` in the accent with `n pts`; `release_auto_value` opens the box
  (`auto_typing_rect`, `TYPING_W` 66), `auto_value_input` and `finish_auto_value` set it; `App::parse_auto_value`
  (`automation.rs`) reads a level, a pan (C, L20, R20), mute, a parameter as its box does. A press elsewhere in the
  timeline sets it as Return does (`timeline/input.rs`).
- The actions, `moody-core/src/automation.rs`: `automation.lift_points` (lane, points, by: part of the control's
  travel, ramp), `automation.shape_points` (lane, points, shape `tilt_left`/`tilt_right`/`scale`/`squeeze`, by),
  `automation.set_values` (lane, points, value). Tests: `moody-core/tests/it/automation.rs`, and in the window
  `moody-ui/tests/it/window/automation.rs` (lift by a line and by the selection, handles, the typed value, the hover
  label; each looked at with `look_at`).

- The palette line *Set the value of the selected points…* is the window's command `automation.set_selected_values`
  (`commands.rs`, `App::set_selected_values`): it asks for `value`, filled in with the first selected point's
  (`selected_value_text`, in `palette.rs`'s `ask`), and sets every row with selected points. It is in the Automation
  menu, and a key bound to it in keymap.toml opens the palette asking.
