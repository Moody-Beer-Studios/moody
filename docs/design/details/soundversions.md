# Versions of instruments and effects

Proposed on the design page, `#soundversions` (2026-12-22), for Beer's wish that a song does not sound different after
an update unless the user chooses the newer version, in the instrument or effect itself. Mock part
`window-layout/mock/38-soundversions.js`, demos `svold`, `svnew`, `svfx`, `svitem`; the versions in it are made up.

## What it is

- **Version 1** of every built-in and of the stretching is how it sounds in the first release after 0.1.0-alpha.1. Songs
  made in 0.1.0-alpha.1 or in builds between the two get version 1 as well, so they may sound a little different.
- A version is a number per built-in, not Moody's own. A new one is made only when a release would sound different from
  the release before it; changes between two releases are one version.
- The button `v1` in the window's bar, after the name (17 high, mono 10), only when the built-in has more than one
  version; faint on the newest, full on an older one. Also in the mixer's fx panel and with a board node's rows. The
  list (264 wide): newest first, version, the Moody it came with, one line on what is different, the one playing ticked.
- A choice plays at once and the list stays; ↑↓ choose, Enter, Esc or a press beside it closes. One undo step per visit.
- Values are kept by name. One the version does not have is not shown and stays stored; its automation row stays, unheard.
- A new instance gets the newest version. Copies, presets, templates and an imported track keep theirs. *Replace…* with
  the same built-in changes nothing; with another it takes the newest.
- An item gets the newest stretching when it is first stretched, transposed or its pitch edited, and keeps it when split,
  copied or stretched further. Its menu under *Stretch* has the versions, for all selected items; shown only when there is
  more than one.
- A frozen track plays its file whatever the versions; choosing another version is a change of its fx like any other.

## In the code (as it is, for whoever builds it)

- `moody-model/src/mix.rs`: `FxKind::Builtin { name, params }` has no version. A chain, a board's node (`Node::kind`) and
  a track preset (`PresetFx::kind`) all store an `FxKind`, so one field there covers them. `same_processor` compares
  names only: it must compare versions too, or the rack keeps the old instance.
- A parameter that is not stored has its default, so **a changed default is a changed sound**: `PARAMS` belong to a version.
- `moody-dsp/src/fx.rs`: `BUILTINS`, `builtin(name)`, `builtin_or_node`, one `make` and one `params` each. Its callers
  that look up a parameter by name (`plan.rs`, `rack.rs`, `automation.rs`, `mixer/mod.rs`) need the version as well.
- `moody-model/src/project.rs`: `Item::stretch_mode`; `moody-engine/src/warp.rs`: the plan's `Key` needs the version;
  `moody-dsp`: `stretch.rs`, `vocoder.rs`, and `pitch/` for edited notes.
- `moody-model/src/migrate.rs`: a document of a newer `FORMAT` is refused; an unknown field is ignored and lost at the
  next save. So the release with the first version 2 raises `FORMAT`; otherwise an older Moody would play version 1
  unnoticed. A preset has no format of its own.

## To build

1. `version` on `FxKind::Builtin` and a stretch version on `Item`, read as 1 when missing and not written when 1. Nothing
   to see yet, and no need for it to be in the release that defines version 1.
2. A guard on the sound: each built-in (and node, and stretch mode) at each version, rendered from a fixed input at its
   defaults and at a few settings, against a stored reference from the release's commit, within a tolerance that allows
   for another CPU. An old version that changes fails the test and says to make a new version.
3. With the first real change of a sound: the old code kept as its own module (`piano/v1`), shared helpers copied where
   the change touches them, `FORMAT` raised, `fx.set_version`, `item.set_stretch_version`, and the button and its list.

What the rig should assert: no button with one version; the list ticks the one playing; ↑ plays another and keeps the
values; one ⌘Z after three choices gives the first back; a song without versions loads as 1 and a new instance is the
newest; a copy, a preset and a template keep theirs.

## Not covered

The mix itself (faders, pan law, fades), the click's sounds and resampling have no versions. A change to how any of them
sounds would change every song and needs a decision of its own. Third-party plug-ins look after their own.
