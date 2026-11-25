# Moody brand book

`index.html` is the artifact "Moody Brand Book" (https://claude.ai/artifact/X2absB3ZkWhcd7pA9W6Z61),
version 2, published 25 November 2026: the logo, the app icon, the wordmark, lockups, colour,
type, small sizes, usage rules and the words, for marketing.

The icon, the logo and the wordmark in it are `<symbol>`s copied from `packaging/moody.svg`,
`packaging/logo/` and `packaging/wordmark.svg`, and the small sizes are the PNGs from
`packaging/icon/` as data URIs.
All of them come from `tools/icon.py`: after the drawing changes there, copy them in again.
Publish a change with `file_path` this `index.html`, then note the version here and commit.
