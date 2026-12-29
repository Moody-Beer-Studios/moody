# Copies that stay the same

Decided as drawn on the design page, `#linked` (2026-12-28, issue #422). Mock part `window-layout/mock/50-linked.js`, demos
`linked`, `linkedmenu`, `linkededit` and `linkedfill`. [Variations](variations.md) are made of these.

The issue asks for "Paste linked" beside an ordinary paste. Moody has no paste of items: they are duplicated (`⌘D`, a
`⌥`-drag), and `⌘C` and `⌘V` copy time across all tracks. So it is `Duplicate linked`, with linked variants of the two time copies.

## The model

- `Item::link: Option<Link>`, written only when set. Items with the same id are linked; there is no list of links to
  keep in step. A link with one item left is dropped at the end of the edit, and the undo step brings it back.
- **Shared, the music inside:** for MIDI the clip (`Midi::clip`: notes and controllers; the runtime already shares it by
  `Arc`); for audio `gain_line`, `pitch`, `warp`, `varispeed`, `transpose`, `stretch_mode`, `stretch_version`,
  `reversed` and `sensitivity`. These are kept by source second or in the unwarped frame, so they mean the same whatever part an item shows.
- **Each item's own:** `start`, `len`, the offset into the clip or source, track and lane, fades, `gain_db`, `mute`,
  `name`, `colour`, `timebase`, `anchor`.
- The source is what makes a link: an audio item whose source is changed (*Render items in place*) leaves its link, and
  so does a drum part that follows a track (`follow`), whose notes are made for its place.
- A stretch that changes an item's length changes each linked item's by the same ratio, about its own start: each keeps the music it shows.
- **Kept in step in one place:** at the end of every transaction, as `follow::fit` does for drums that follow: where
  one item's shared part changed, the others with its link are given it, in the same undo step. No action has to know
  of links. Two linked items changed differently in one action (a quantize of a selection of both): the first in the song's order wins.
- A frozen track with a linked item that would change refuses the edit, naming the track, as every change to its content does.
- An older Moody drops the field and reads independent items.

## Copies and cuts

- `item.duplicate_linked` (`⌃D`), `range.paste_linked` and `range.duplicate_linked`. Every other copy leaves the link off.
- A move keeps the link: a section moved, time cut and pasted once, the first time a section plays when an arrangement is applied.
- A split leaves both pieces linked; a glue of linked items makes an independent one.
- `item.make_independent` (*Make independent*), `item.select_linked` (*Select the 3 linked items*).

## In the window

- The chain at the right of the name strip, 12 points, in the text's colour, where the strip is drawn (40 high and up) and the item is over 26 wide.
- With a linked item selected, the others not selected have a dashed accent outline (4 on, 3 off, 1.5 thick).
- The Editor's line after the item's name: *Changes 3 items ▾*, lit; its menu selects them or makes this one independent.
- What an edit says on the status line ends in *in 3 linked items*.

## As built, where it differs

- The Editor's button stands after the 200 points the line keeps for the name, and the other buttons move over for it.
- An edit that says nothing of itself says *Changed in 3 linked items* on the status line; one that does ends in *, in 3 linked items*.
- `Item::link` is a `Link { id, at }`: `at` is where in the shared clip this item's notes are counted from, since a
  split or a trim makes an item's clip start with it.
- An edit that pins a stretch at one copy's edges goes on outside them in a copy that shows more.
- `⌃D` is `Alt+Shift+D` where Ctrl is the command key, as every `⌃` key is.

## In the code

- `moody-model/src/project.rs`: `Item::link`, `Link`, `Item::same_music` (what is shared), `Item::can_link`.
- `moody-core/src/link.rs`: `fit` (at the end of `Session::transact`), `copies`, `groups`, `with_copies`, the two actions;
  `ripple.rs` and `actions/items.rs` have the linked copies. Tests: `moody-core/tests/it/linked.rs`.
- `moody-ui/src/timeline/draw.rs`: `LINK_ICON`, `LINK_FROM`, `LINK_LINE`, `LINK_DASH`; `editor/mod.rs`: `linked_button`,
  `NAME_ROOM`; `context.rs`: `LINKED`; `moody-draw/src/kit/`: `Icon::Link`, `button::icon_text`.
  Tests: `moody-ui/tests/it/window/linked.rs`.
