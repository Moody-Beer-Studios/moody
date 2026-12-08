# The design page, pulled from its artifact

Moody Window Layout: https://claude.ai/artifact/J34MeavF4a18xnHGDh5W5x

Pulled from Version 215 on 2026-12-08 (`#items`: a click item's ticks; `#plugins`: the inspector's colour picker; `#rest`: Settings › Keys' Find by key; with the templates and guitar sections other threads published).

The artifact is the source of truth. Comments made on it in Claude Desktop fix it there,
so it can be ahead of this folder. Pull before changing anything here (`tools/design-pull.sh`,
see CLAUDE.md, "The design page").

- `index.html`: the written sections, section by section (`<section id="audio">`).
- `page.css`: the styles of the page and of the mock.
- `mock/`: the mock's script, in parts loaded in order by `index.html`. They share one scope:
  a name declared in one part is seen in the others. Each part starts with what it holds.

On claude.ai the page opens in Claude Desktop and Chrome. Safari shows only "not supported in
this browser": claude.ai's viewer does not serve an artifact of several files there (seen
2026-11-25). Locally every browser shows it.

To look at it locally, serve `docs/design` (the `design-page` launch configuration) and open
`/window-layout/`.
