# Type to filter a right-click menu

Builder details for the design page's `#menufilter` (proposed 2026-12-14, built the same day). The card has the design; the mock's
states are in `window-layout/mock/29-menufilter.js`.

- The first printable key (no ⌘ or ⌃) while a context menu is open starts the filter; Space only once it has begun.
  The keys go to the menu before the window's own keys, so a letter never reaches a shortcut while a menu is open.
- The filter line sits under the menu's title, a line high, on the groove colour, with a search icon and a caret.
- The lines are every runnable line of the menu and of its submenus (flat), ranked by `commands::fuzzy`, best first,
  ties in menu order. A submenu's line shows `‹submenu› ›` before its title, faint. Matched letters underlined
  (as built; the window has a bold face since 2026-12-15, `kit::font`). Letters that lie scattered match too, as in the palette, and come after.
  Separators and the submenu lines themselves are left out. A greyed line stays greyed and goes last.
- The first is lit. ↑↓ move (stopping at the ends, as in the whole menu), Enter runs the lit line with its own args (as a click in its submenu
  would), the pointer still lights and clicks. ⌫ drops a letter, ⌥⌫ a word; an empty filter or Esc gives the
  whole menu back, and Esc then closes it.
- The menu keeps its top-left corner and at least its width; only its height changes.
- No match: a faint "Nothing in this menu matches" and one lit line "Search every action for “…”" (⌘K), which
  opens the palette with the query typed.

**In the code**

- `crates/moody-ui/src/context.rs`: `ContextMenu` (lines, `selected`, `open`, `sub_selected`), `context_input`
  (the keys), `context_lines` / `sub_lines`, `size_of`, `place`, `draw_lines`.
- `crates/moody-ui/src/commands.rs`: `fuzzy` (the palette's matching).
- `crates/moody-ui/src/context.rs`: `ContextMenu::query` and `whole` (the frame it keeps), `found_lines`,
  `shown_lines`, `context_filter_input`, `draw_found`; `SEARCH` is the line that opens the palette
  (`open_palette_with` in `palette.rs`).
- `crates/moody-ui/src/commands.rs`: `fuzzy_at` (the score and where the letters were found).
- `crates/moody-draw/src/kit/menu.rs`: `query` (the filter, in `value::filter`'s box), `found` (a line with its
  submenu's name and the matched letters), `QUERY_H`, `WITHIN`; a row on the kit's sheet.
- Tests: `tests/it/window/menus.rs`, the four from `typing_in_an_open_menu_filters_it…`.
