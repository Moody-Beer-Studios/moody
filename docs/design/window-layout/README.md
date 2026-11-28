# The design page, pulled from its artifact

Moody Window Layout: https://claude.ai/artifact/J34MeavF4a18xnHGDh5W5x

Pulled from Version 142 on 2026-11-28 (published from here: stale and contradicting parts brought up to date in `#map`, `#model`, `#headers`, `#top`, `#mixer`, `#plugins`, `#lower`, `#menus`, `#mouse` and `#open`; with the reverbs thread's Version 141).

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
