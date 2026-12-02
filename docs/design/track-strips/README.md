# Moody Track Strips, pulled from its artifact

Moody Track Strips: https://claude.ai/artifact/GGfS3PZ1MnUPUTMtuw2Ro9

Pulled from Version 11 on 2026-12-02 (a clean slate: `fx` and `io` on the second line, no chain and no routing in the header).

A proposal: track headers that do the mixer's work, so that the mixer panel can go. It was
section `#strips` of Moody Window Layout (`../window-layout/`), which keeps a pointer to it.
Nothing of it is built. The rules are the Window Layout page's (CLAUDE.md, "The design page"):
the artifact is the source of truth, pull before editing, publish and commit the same files.

- `index.html`: the written sections (`<section id="sheet">` to `<section id="build">`), with
  the mock above them. Third pass: a header of one width; the height uncovers the chain, the routing is at the bottom.
- `page.css`: the note's styles and tokens, copied from `../window-layout/page.css`, then the
  mock's (`.sx…`).
- `shared.js`: the few helpers the mock takes from the Window Layout page's mock.
- `strips.js`: the mock.

To pull: read the artifact with the Artifact tool (`paths`: the four files) and copy them here;
the service wraps `index.html` in a first and a last line of its own, which
`tools/design-pull.sh` shows how to take off. To look at it locally, serve `docs/design` and
open `/track-strips/`.
