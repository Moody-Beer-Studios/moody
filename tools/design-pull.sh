#!/bin/sh
# Takes the design page's files, as the Artifact tool saved them when read, into
# docs/design/window-layout/, and notes in its README which version they are.
# Read them first with the Artifact tool (action "read", the page's url, `paths` listing every
# file the artifact has: index.html, board.js, board.css, page.css, features/*, mock/*.js); its
# result names the folder.
#
#   tools/design-pull.sh <folder the files were saved in> <version, e.g. 72>
set -eu
[ $# -eq 2 ] || { sed -n '2,7p' "$0"; exit 2; }
src=$1 version=$2
cd "$(dirname "$0")/.."
dst=docs/design/window-layout
[ -f "$src/index.html" ] && [ -f "$src/page.css" ] && [ -d "$src/mock" ] && [ -d "$src/features" ] || {
    echo "$src does not hold index.html, page.css, mock/ and features/"
    exit 1
}
rm -rf "$dst/mock" "$dst/features" "$dst/index.html" "$dst/page.css" "$dst/board.js" "$dst/board.css"
mkdir -p "$dst/mock" "$dst/features"
cp "$src/page.css" "$src/board.js" "$src/board.css" "$dst/"
cp "$src"/mock/*.js "$dst/mock/"
cp "$src"/features/*.json "$dst/features/"
# The service wraps an HTML file it hands back in a document of its own: a first line that opens
# it and a last that closes it. The page is what is inside.
unwrap() {
    awk 'NR == 1 && /^<!doctype html><html><head><meta charset=utf8>/ { next } { print }' "$1" |
        sed -e 's#</body></html>$##' |
        awk '{ lines[NR] = $0 } END { n = NR; while (n > 0 && lines[n] == "") n--; for (i = 1; i <= n; i++) print lines[i] }'
}
unwrap "$src/index.html" >"$dst/index.html"
for f in "$src"/features/*.html; do unwrap "$f" >"$dst/features/$(basename "$f")"; done
# BSD sed (macOS); on Linux use sed -i -e
sed -i '' -e "s/^Pulled from Version [0-9]* on [0-9-]*\.$/Pulled from Version $version on $(date +%F)./" "$dst/README.md"
git status --short -- "$dst"
