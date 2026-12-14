# Type to filter a right-click menu

Builder details for the design page's `#menufilter` (proposal, 2026-12-14). The card has the design; the mock's
states are in `window-layout/mock/29-menufilter.js`.

- The first printable key (no ⌘ or ⌃) while a context menu is open starts the filter; Space only once it has begun.
  The keys go to the menu before the window's own keys, so a letter never reaches a shortcut while a menu is open.
- The filter line sits under the menu's title, a line high, on the groove colour, with a search icon and a caret.
- The lines are every runnable line of the menu and of its submenus (flat), ranked by `commands::fuzzy`, best first,
  ties in menu order. A submenu's line shows `‹submenu› ›` before its title, faint. Matched letters in bold.
  Separators and the submenu lines themselves are left out. A greyed line stays greyed and goes last.
- The first is lit. ↑↓ move (wrapping), Enter runs the lit line with its own args (as a click in its submenu
  would), the pointer still lights and clicks. ⌫ drops a letter, ⌥⌫ a word; an empty filter or Esc gives the
  whole menu back, and Esc then closes it.
- The menu keeps its top-left corner and at least its width; only its height changes.
- No match: a faint "Nothing in this menu matches" and one lit line "Search every action for “…”" (⌘K), which
  opens the palette with the query typed.

**In the code**

- `crates/moody-ui/src/context.rs`: `ContextMenu` (lines, `selected`, `open`, `sub_selected`), `context_input`
  (the keys), `context_lines` / `sub_lines`, `size_of`, `place`, `draw_lines`.
- `crates/moody-ui/src/commands.rs`: `fuzzy` (the palette's matching).
- `crates/moody-ui/src/kit/menu.rs`: the menu's lines; the filter line would be a kit component with a sheet row.

**To build**

- A `query` on `ContextMenu`; `context_input` takes `Event::Text` first and keeps the keys from the window.
- The rig: open the item menu, type "fade", assert `texts_in(menu)` holds "Set fade in…" and "Gain and fades" and
  not "Glue items"; Enter sets the fade in; ⌫ ×4 gives the 14 lines back; "loop" then Enter opens the palette
  with "loop". A test that S typed in an open menu does not split. Mock states: `menufilterfade`, `menufilterinit`,
  `menufilternone`.
