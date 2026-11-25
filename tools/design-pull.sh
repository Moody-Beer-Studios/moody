#!/bin/sh
# Takes the design page's files, as the Artifact tool saved them when read, into
# docs/design/window-layout/, and notes in its README which version they are.
# Read them first with the Artifact tool (action "read", the page's url, `paths` listing every
# file the artifact has: index.html, page.css, mock/*.js); its result names the folder.
#
#   tools/design-pull.sh <folder the files were saved in> <version, e.g. 72>
set -eu
[ $# -eq 2 ] || { sed -n '2,7p' "$0"; exit 2; }
src=$1 version=$2
cd "$(dirname "$0")/.."
dst=docs/design/window-layout
[ -f "$src/index.html" ] && [ -f "$src/page.css" ] && [ -d "$src/mock" ] || {
    echo "$src does not hold index.html, page.css and mock/"
    exit 1
}
rm -rf "$dst/mock" "$dst/index.html" "$dst/page.css"
mkdir -p "$dst/mock"
cp "$src/page.css" "$dst/"
cp "$src"/mock/*.js "$dst/mock/"
# The service wraps the page it hands back in a document of its own: a first line that opens
# it and a last that closes it. The page is what is inside.
awk 'NR == 1 && /^<!doctype html><html><head><meta charset=utf8>/ { next } { print }' "$src/index.html" |
    sed -e 's#</body></html>$##' |
    awk '{ lines[NR] = $0 } END { n = NR; while (n > 0 && lines[n] == "") n--; for (i = 1; i <= n; i++) print lines[i] }' \
        >"$dst/index.html"
sed -i '' -e "s/^Pulled from Version [0-9]* on [0-9-]*\.$/Pulled from Version $version on $(date +%F)./" "$dst/README.md"
git status --short -- "$dst"
