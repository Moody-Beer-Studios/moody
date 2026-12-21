# A pitch for each click

Proposed on the design page, `#clickpitch` (2026-12-21), for Beer's wish to adjust the pitch of the click's notes one
by one. Mock part `window-layout/mock/37-clickpitch.js`, demos `cpitch`, `cptune` and `cpevery`; its sounds are made
as the engine makes them, and play while the mock plays.

## What it is

- In the click's bars, a pitch lane over the levels of each bar: 38 % of the height the levels had, at least 34 points,
  a cell a click. The middle is the sound as it is, ±12 semitones, a mark 4 high with a faint fill to the middle.
- A drag sets the cells it passes by the height of the pointer, in whole semitones, and stays in the bar it began in.
  Each new pitch sounds once. The label beside the pointer: `+5 st`, `its own pitch`. One undo step a drag. A silent
  click has no mark and takes no pitch.
- A click without a pitch sounds as today: an accent at 1.5 times the pitch (7.02 semitones, drawn at +7, faint), any
  other at 0. A click with a pitch sounds there whatever its level; the accent stays the louder of the two.
- A double click on a cell takes the click's pitch away.
- A bar's own split keeps the pitches of its beats; the clicks between them have none.
- A bar's right click: *Every bar like this one* (the region takes the bar's split, levels and pitches; bars of their
  own keep theirs), *Own pitches again*, *Back to the region's click*.

## In the code

- `moody-model/src/click.rs`: `ClickPattern` (`accents`), `BarClick` (`levels`), `bar_levels`, `clicks`, `same_but_bars`.
- `moody-core/src/actions/click.rs`: `click.set_pattern`, `click.set_bar`, `click.reset_bar`.
- `moody-engine/src/click.rs`: `synth` (the accent's 1.5); `plan.rs`: `PlanClick`, one `ClickSamples` a sound.
- `moody-ui/src/clickedit.rs`: the bars, `Paint`; `gestures/panels.rs`: `CLICK_CELL`.

## To build

- Model: an optional pitch a click in `BarClick` and in the region's pattern, not written when there is none, so old
  projects read and are written unchanged; carried by split, glue and the section operations as the levels are.
- Actions: `pitches` in `click.set_bar` and `click.set_pattern` (left out: those it has), and `click.bar_to_region`.
- Engine: a sample a sound, pitch and accent, made when the plan is compiled. The rim's noise keeps its colour, its
  knock moves. Without pitches the output is the same to the sample.
- Window: the lane and its gestures as lines of the table, the click sounded on a new pitch, the bar's menu.
- To assert: a drag sets several pitches in one undo step; a click with a pitch keeps it when its level changes; a
  double click takes it away; the engine's click at +12 has its energy at twice the pitch; an old project renders the
  same. A case in the listening pack.
