# Versions of the project

Builder details for the design page's `#versions` (versions you keep inside the project, as a tree). A proposal of
2026-12-11, not built; the card has the short form and the mock's states (*Versions: the tree*, *Went back to an
older one*, *A new branch, being named*; ⌥⌘S and the History window's *Versions* view in the mock).

The idea came from Nota (an open-source DAW, AGPL-3.0), whose History tab draws every save as a branching tree.
Only the idea is taken: Nota's code, styles and pictures are not, and this design is Moody's own.

## Why, against what Moody has

- **The undo history** (`#history`) keeps steps: fine-grained, the last 2 000, linear. Branches were left out of it
  on purpose (2026-12-01): taking one step back alone covers most of why one would want one. Versions are the
  other level: points you choose to keep, which outlive the step limit and can branch.
- **⌥⌘S today** (`project.save_version`, REAPER's habit) writes a numbered copy of the folder beside it (*Song 2*,
  recordings hard-linked). It scatters a song over folders, says nothing of what differs, and going back means
  opening another project.
- **Moody saves as you go** (`autosave_delay`, 1 s), so Nota's *every save is a version* would make a version a
  second. A version is made on purpose, or at the project's edges (opened, closed).

## The design

- **⌥⌘S makes a version** (`project.new_version`) of the project as it is now and opens its name field: Enter keeps
  a name, Esc or an empty name leaves it said by what it changed against its parent (*Added Vocal · Tempo 116 →
  120*, at most three things, then *· 5 more*). A version made while nothing changed since the last says so and
  makes none.
- **Automatic versions**: when the project is opened and when it is closed, if it differs from the last version,
  and before *Go to it* when there are changes no version has. Their second line says why (*made when it was
  opened*, *made before going back*).
- **The History window gets two views**, *Steps · Versions*, a switch under its title bar; ⌥⌘Z opens it on the view
  used last. *Versions*: a line a version, newest at the top, 34 high: the tree on the left (a column a branch, a
  dot a version, the one the project is at larger and in the accent), its name or description, its second line,
  its date and time in mono, a star. While there are changes since the last version a first line *Now · 7 changes
  since “Slower bridge”* stands above, a hollow dot joined to its version by a dotted line, with *New version*.
- **A picked version** fills a pane under the list: its name and time, *Differs from now:* as a short list in words
  (worked out as Alone works out a step's changes, field by field, now against that version), and *Go to it*,
  *Open as a copy…*, *Take tracks…*, *Name…*, *Delete*.
- **Go to it**: the project becomes that version as **one undo step** (the edits that turn now into it, made as
  Alone makes them), so ⌘Z comes back and the undo history stays one line. Changes no version has are kept as a
  version first. The version gone to is then the one the project is at.
- **A branch**: a version made from one that has a later version already starts a new column, a curve from its
  parent. Branches have no names of their own (open question).
- **Open as a copy…** writes the version as a project of its own beside this one (what Save as does now, from the
  version's document). **Take tracks…** opens the tick list of *Import tracks…* (`#templates`) on that version:
  tracks as they were then, put in beside the ones there now.
- **Delete** forgets a version; versions made from it join its parent. The one the project is at cannot be deleted.
- **Star**: a starred version is never thinned out. Thinning (open question): keep every named or starred one and,
  of the automatic ones, the last per day after a month.

## Where they are kept, and what one costs

- **In the project, not in `.moody/`**: `.moody/` is disposable (S-4) and versions are work. A folder `versions/`
  beside `audio/`: an index (`versions.json`: id, parent, time, name, description, star, why made) and a file per
  version, its document deflated (flate2 is a dependency of moody-core already).
- **Audio is shared by nature**: Moody writes nothing into `audio/` but recordings and imports (S-2). Removing
  unused media (Media files) must count a file a version uses as used.
- **Plug-in states piece by piece**, as the history keeps them (`states.rs`, 4 KB pieces by hash), in a store the
  versions share: a version holds its document without the states and the pieces' hashes. On *sharp-zarlino*
  (420 KB, three plug-ins of about 125 KB of state each) a version would be its document without the states,
  deflated, plus the pieces that changed: some tens of KB. Not measured yet.
- **A REAPER round trip or a sync** that changes the document outside Moody makes no version by itself; the next
  opening makes one (*made when it was opened*), so the tree shows it as a step of its own.

## In the code

- Today's ⌥⌘S: `crates/moody-ui/src/projects.rs` (`save_version`, `save_copy`), `crates/moody-core/src/store.rs`
  (`next_version`, `copy_to`, `fill_copy`: hard links), the key in `crates/moody-ui/src/keymap.rs`
  (`cmd+alt+s`), REAPER's 41895 in `crates/moody-ui/src/reaper/actions.rs`.
- The History window: `crates/moody-ui/src/historywindow.rs`; steps and going: `crates/moody-core/src/session/going.rs`;
  field-level changes and taking back: `session/alone.rs` (`history_changes`); plug-in state pieces:
  `crates/moody-core/src/states.rs`; the saved history: `crates/moody-core/src/history.rs`.
- Import tracks: `crates/moody-ui/src/templates.rs`, `crates/moody-core/src/templates.rs`.
- The mock: `window-layout/mock/26-versions.js`.

## To build

1. `Store`: `versions/` with its index; write a version (document without states, deflated; states as pieces);
   read one back; the media list counting what versions use. Tests in moody-core: a version round-trips, a second
   version of a project with one plug-in tweak costs one piece, deleting a version keeps its children.
2. `project.new_version` (⌥⌘S) and the automatic versions at opening, closing and before going; the description
   in words from the field-level diff. Decide with Beer where today's numbered copy goes.
3. `project.go_to_version` as one undo step; the History window's *Versions* view, the tree, the pane, the buttons.
   The rig asserts: ⌥⌘S adds a line at the top and names it; *Go to it* changes the project and ⌘Z brings it back;
   with changes, going first adds a *before going back* version; a version made from an older one draws in a
   new column; *Open as a copy…* writes a folder that opens as that version.
4. *Take tracks…* through Import tracks; thinning once decided.
