# Versions of instruments and effects

Design page `#soundversions`, decided and built 2026-12-22, for Beer's wish that a song does not sound different after
an update unless the user chooses the newer version, in the instrument or effect itself. Mock part
`window-layout/mock/38-soundversions.js`, demos `svold`, `svnew`, `svfx`, `svitem`; the versions in it are made up.

## What it is

- **Version 1** of every built-in and of the stretching is how it sounds in 0.1.0-alpha.3, the first release after
  0.1.0-alpha.1. Songs made in 0.1.0-alpha.1 or in builds between the two get version 1 as well, so they may sound a
  little different.
- A version is a number per built-in, not Moody's own. A new one is made only when a release would sound different from
  the release before it; changes between two releases are one version.
- The button `v1` in the window's bar, after the name (17 high, mono 10), only when the built-in has more than one
  version; faint on the newest, full on an older one; in a narrow window the track's chip gives way to it. Also in the mixer's fx panel and with a board node's rows. The
  list (264 wide): newest first, version, the Moody it came with, one line on what is different, the one playing ticked.
- A choice plays at once and the list stays; ↑↓ choose, Enter, Esc or a press beside it closes. One undo step per visit.
- Values are kept by name. One the version does not have is not shown and stays stored; its automation row stays, unheard.
- A new instance gets the newest version. Copies, presets, templates and an imported track keep theirs. *Replace…* with
  the same built-in changes nothing; with another it takes the newest.
- An item gets the newest stretching when it is first stretched, transposed or its pitch edited, and keeps it when split,
  copied or stretched further. Its menu under *Stretch* has the versions, for all selected items; shown only when there is
  more than one.
- A frozen track plays its file whatever the versions; choosing another version is a change of its fx like any other.

## In the code

- `moody-dsp/src/fx/versions.rs`: `VERSIONS` (the Piano is the first with a second version, and one code for both rather
  than two modules: see `details/piano.md`), and at its top how to make one. `versions(name)`, `newest(name)`; `builtin(name)` is the newest, `builtin_at(name, version)` and
  `builtin_or_node_at` any. `BUILTINS` has the newest of each, `Version::before` the older ones, each with its own
  `PARAMS`: a value that is not stored has its default, so **a changed default is a changed sound**.
- `moody-model/src/mix.rs`: `FxKind::Builtin { version }`, read as 1 when missing and not written when 1; it covers
  chains, board nodes, presets and templates. `same_processor` compares it, so the rack makes a new instance.
- `moody-model/src/stretching.rs`: the stretching's versions. `Item::stretch_version`; `Txn::apply` gives an item the
  newest when it is first stretched. `moody-engine/src/warp.rs`: `Key::version`.
- `moody-core/src/versions.rs`: `fx.set_version` (with `node` for one on a board) and `item.set_stretch_version`.
  `mix.rs::new_builtin` is what every new instance is made with.
- `moody-ui/src/versionlist.rs`: the list, its keys and its pointer; `kit/button.rs::version`, `kit/menu.rs::version`
  and `foot`. The button: `FxWindowLayout::version`, `ParamsLayout::version` (column, node). The list is drawn in the
  window its button is in, also a pedal board's own. A visit is a `Session::preview`, committed when the list closes.
- `moody-engine/tests/it/versions.rs` and `versions.txt`: every version of every built-in, kit, module and stretch mode
  against the levels it had when released, to 0.5 dB. `MOODY_NEW_VERSIONS=1` adds the lines of a new one.
- The feature `testing` of `moody-dsp` and `moody-model` (dev-dependencies only) has `test.two`, a built-in with two
  versions, and a second version of the stretching, for the tests while there is no real one.
- What *Stretch automatically* chooses (`moody-dsp/src/suits.rs`, and `pitch::detect` at its defaults) is part of a
  version of the stretching: another choice is another sound.
- `moody-model/src/migrate.rs`: a document of a newer `FORMAT` is refused; an unknown field is ignored and lost at the
  next save. So the release with the first version 2 raises `FORMAT`; otherwise an older Moody would play version 1
  unnoticed. A preset has no format of its own.
- An import from Reaper uses version 1 of each effect: its values are worked out to match Reaper's with that one.

## Differences from the mock

- Space and the other keys go on working while the list is open; only ↑, ↓, Enter and Escape are its own. Another edit or
  ⌘Z meanwhile ends the undo step of the visit so far.
- The monitor's own chain is this machine's and has no undo: a version chosen there is not a step.

## Decided

A plain fault (a click, a wrong pitch) that nobody would want back is mended in all versions, and its lines in
`versions.txt` written again in the same commit, which says so. Old versions stay forever.

## Not covered

The mix itself (faders, pan law, fades), the click's sounds and resampling have no versions. A change to how any of them
sounds would change every song and needs a decision of its own. Third-party plug-ins look after their own.
