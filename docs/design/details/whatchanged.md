# What changed between two versions

Builder details for the design page's `#whatchanged` (two versions of a song over each other, what differs in words, the same
passage heard in either, a section or a track brought back; issue #421). Proposed 2026-12-29. The comparison is built and
`moody compare` prints it; the window waits for the decision. Mock part `window-layout/mock/60-whatchanged.js`, demos
`whatchanged`, `whatchangedhear`, `whatchangedback`, `whatchangedtrack` and `whatchangedname`.

## How sections and tracks are matched

- **By id first.** ⌥⌘S copies the document, so what is in both versions has one id, whatever its name now. Then by name, in order,
  for what was made anew; a track only with one that takes the same (audio, MIDI, click, folder).
- **The song is parts:** the sections that do not lie within another, and what lies between them, which goes with the section
  before it. Neighbours with no match that are as long together in both are one stretch (sections drawn over music that stayed).
- **Within a part everything is counted in beats from its start**, so a tempo change and a longer section before it change nothing.
- **A part that became longer or shorter by whole beats:** the place where bars were put in or taken out is the one that leaves the
  most beats before and after it as they were, over all tracks; a bar line where that is as good, else the end.
- **An item as it was** (id, length, offset, starting beat) is left alone where another tempo has it end at another bar.

## In the code

- `moody_core::whatchanged` (`moody-core/src/whatchanged/`): `what_changed(then, now) -> WhatChanged`: `parts` and `tracks` with
  both sides, `changes` (about the song, a part or the mix; a track; words; where), `to_now`/`to_then` for the same place in the
  other version, `bars`, `text`. `parts.rs` matches and aligns, `played.rs` compares takes, notes and automation, `mix.rs` the rest.
- `Store::read` opens a project to look at only: no backup of an older format is written.
- `moody compare OLDER NEWER` (`moody/src/compare.rs`). Tests: `moody-core/tests/it/whatchanged.rs`, `moody/tests/cli.rs`.
- **What it cannot tell:** which of a plug-in's settings differ (its bytes are its own: *other settings*); bars put in at more than
  one place of one part (the part is lined up at the best one, the rest reads as changes); a part that became longer by less than
  a beat.

## To build

1. **The window** *What changed* (task window, 780 × 590): `file.what_changed`, in File under *Save a new version*. The map (two rows
   of 32, bands of 38 between), the list by section or by track, the picker with the versions beside this one (projects in the same
   folder with `same_song`), newest first. The comparison on a thread, made again when the song changes.
2. **Hearing it:** the part of the older version rendered in the background through the offline render, kept until another version is
   picked, and played as a reference (`Engine::set_reference`, `hear_reference`, #429) from `to_then` of the playhead. Going back
   lands at `to_now`. `B` here as in `#compare`; not while recording. Without the matching to loudness: a fader moved is a change to hear.
3. **Bringing a section back**, one undo step: the part's span now is cut out and the older one's put in with the ripple edits'
   splice (`ripple.rs`, `RangeClip`), items with new ids, its tempo and signatures along or the song's own; sources the song no
   longer has are added again, by file. Tracks only the song now has keep what they play as far as the part goes. Tracks that are
   gone are not brought back with it, and that is said.
4. **Bringing a track back**, one undo step: items through `to_now`; what gives none is left out and counted before; fx, fader and
   sends as they were, a send to a track that is gone left out. *Beside it*: a new track after it with new ids.
5. **A name at ⌥⌘S**, for the version left behind: in its document, shown by the picker and in Open recent.
6. The rig should assert: a click on a change moves the playhead there; the list is empty after everything is brought back; ⌘Z gives
   the document back to the byte; the older version's files are never written.
