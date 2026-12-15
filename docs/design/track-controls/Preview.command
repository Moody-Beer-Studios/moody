#!/bin/zsh
set -eu
cd "${0:A:h}"
echo 'Open http://127.0.0.1:8431/ in the ChatGPT browser (⌘⇧B).'
echo 'Press Control-C here to stop the preview.'
exec python3 -m http.server 8431 --bind 127.0.0.1
