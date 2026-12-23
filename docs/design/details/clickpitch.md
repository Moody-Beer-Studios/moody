# A pitch for each click

Decided on the design page, `#clickpitch`, and built as drawn (2026-12-21), for Beer's wish to adjust the pitch of the click's notes one
by one. Mock part `window-layout/mock/37-clickpitch.js`, demos `cpitch`, `cptune` and `cpevery`; its sounds are made
as the engine makes them, and play while the mock plays.

## What it is

- In the click's bars, a pitch lane over the levels of each bar: 38 % of the height the levels had, at least 34 points,
  a cell a click. The middle is the sound as it is, ±12 semitones, a mark 4 high with a faint fill to the middle.
- A drag sets the cells it passes by the height of the pointer, in whole semitones, and stays in the bar it began in.
  Each new pitch sounds once (setting *Hear notes as they are edited*). The label beside the pointer: `+5 st`, `0 st`,
  `silent`. One undo step a drag. A silent click has no mark and takes no pitch.
- A click without a pitch sounds as before: an accent at 1.5 times the pitch (7.02 semitones, drawn at +7, faint), any
  other at 0. A click with a pitch sounds there whatever its level; the accent stays the louder of the two.
- A double click on a cell takes the click's pitch away. Its first press has set one, so it is two undo steps.
- A bar's own split keeps the pitches of its beats; the clicks between them have none.
- A bar's right click: *Every bar like this one* (the region takes the bar's split, levels and pitches; bars of their
  own keep theirs), *Clear the pitches of a bar's clicks*, *Give a bar back the region's click*: the actions' own
  names, where the mock has *Own pitches again* and *Back to the region's click*.
- The click tried while dragging goes to the mix's outputs at the region's and the track's level, past the track's fx
  and a way out of its own; it is heard though the click is muted.

## In the code

- `moody-model/src/click.rs`: `pitches` of `ClickPattern` and `BarClick` (semitones, none for a click without; not
  written when no click has one), `bar_pitches`, `spread_bar`, `resplit`, `MAX_CLICK_PITCH`.
- `moody-core/src/actions/click.rs`: `pitches` in `click.set_bar` and `click.set_pattern` (`12, -, -5`; left out, those
  they have), `click.spread_bar`, `click.reset_pitches`.
- `moody-engine/src/click.rs`: `Voice`, `synth` (the rim's noise keeps its colour, its knock moves); `plan.rs`:
  `PlanClick` with its samples, made once a voice; `Engine::try_click`, `Cmd::TryClick`.
- `moody-ui/src/clickedit.rs`: `PITCH_PART` 0.38, `PITCH_LEAST` 34, `PITCH_GAP` 4, `MARK_H` 4, `pitch_paint`,
  `hear_click`; `gestures/panels.rs`: `CLICK_PITCH`, `CLICK_BAR`; `context.rs`: `Target::ClickBar`.
- Tests: `moody-model` (`a_click_has_a_pitch…`), `moody-core/tests/it/actions.rs` (`the_clicks_of_a_bar_are_pitched…`),
  `moody-engine/tests/it/listen.rs` (`clicks_pitched_one_by_one…`, the listening pack's `click_pitches`; `a_click_sounded_from_the_window…`),
  `moody-ui/tests/it/click.rs` (`a_drag_over_the_levels_pitches…`, `a_right_click_on_a_bar…`).
