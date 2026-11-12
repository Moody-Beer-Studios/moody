# Moody

A DAW in Rust. The design is in `docs/` (SPEC, DESIGN, ARCHITECTURE, ROADMAP). The window
is egui (eframe), drawn almost entirely by hand with a painter in `crates/moody-ui`.

## Tests

`cargo test --workspace` runs everything. `cargo clippy --workspace --all-targets` should
stay clean.

The window tests in `crates/moody-ui/tests` drive the real `App::frame` code with a
simulated pointer and keyboard, without a window or an audio device:

- `tests/rig/mod.rs` is the rig: open a window with files (`Rig::new`, `Rig::with_tracks`,
  `Rig::open_with_files`), press, drag, type, and reach states that are otherwise hard to
  reach (`record` makes a recording without a device, so take lanes and comps can be set
  up in a test).
- `tests/window.rs` checks what gestures do to the project, the selection and undo.
- `tests/look.rs` renders states worth seeing and is the place for examples of looking.

## Look at what you change in the window

A test that passes says the right action ran. It does not say the result looks right:
text covered by a waveform, a background over the grid or a label clipped by a button
all pass. So any change to what the window draws is not done until you have looked at
it, and your report says what you saw and what you only tested.

The rig renders the real frame offscreen through wgpu, the way the window would, with no
window, display or screen control. Use the cheapest way that answers the question:

1. **Text** (almost free): `rig.texts()` lists every piece of text drawn with its rect;
   `rig.texts_in(rect)` gives the text inside a rect. Use it for labels, names, values,
   and to assert them.
2. **A close-up** (a few hundred tokens): `rig.look_at("name", rect)` writes the part of
   the window in `rect` at full Retina resolution. `rig.item_rect(row, n)`,
   `rig.row_rect(row)` and the rects of `rig.app.layout()` are ready-made. Use it for
   handles, fades, overlaps, colours.
3. **The whole window** (about 1 700 tokens): `rig.look("name")` writes 1440 × 900. Use it
   only when the layout as a whole is the question.

Pictures go to `target/tmp/look/<test>/<name>.png`; open them with the Read tool. To see
how an existing test leaves the window, without changing it:
`MOODY_LOOK=1 cargo test -p moody-ui --test window <test name>` writes `end.png` (or
`failed.png` when the test fails) for every rig in it.

For a look that is not worth keeping, add a test to `tests/look.rs`, look, and remove it
before committing. A look that shows something worth guarding becomes an assertion on
`texts_in` or on the project.

The rig uses the system's fonts as the real window does, and a character that no font
has fails the test instead of drawing a box.

## What the rig cannot tell you

- Sound: nothing plays. Check audio with an offline render in `moody-engine`.
- Feel: timing, glide, trackpad and wheel behaviour, and real devices (the Helix, the
  microphone) need the running app and the user's hands. Say so instead of claiming it.
- The running app can be checked with computer use, but it fails while the display is
  locked and cannot send ⌥-gestures. Prefer the rig.

## Briefs for subagents

A subagent that changes the window gets this section in its brief: it looks at its
change with the rig before it reports, and its report says what it saw.
