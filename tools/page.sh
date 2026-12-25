#!/usr/bin/env bash
# Builds the whole of Moody for a web page (crates/moody-page) into target/page/: the module
# beside the page in crates/moody-page/page, and the song it opens.
#
#   tools/page.sh [SONG]            build; SONG, a project's folder, is copied for the page to open
#   tools/page.sh --serve [SONG]    build, then serve it at http://localhost:8002/
#
# Needs the wasm32-wasip1-threads target (rustup target add wasm32-wasip1-threads).
set -euo pipefail

serve=false
if [[ "${1:-}" == --serve ]]; then
    serve=true
    shift
fi
song=${1:+$(cd "$1" && pwd)}

root=$(git rev-parse --show-toplevel)
cd "$root"
out=target/page
target=wasm32-wasip1-threads

# The memory is what page/page.js makes: 64 MB at first, at most 2 GB. The window's thread has
# the main stack, whose 1 MB by default is little for a frame.
flags='"-C", "target-feature=+simd128", "-C", "link-arg=--initial-memory=67108864"'
flags+=', "-C", "link-arg=--max-memory=2147483648", "-C", "link-arg=-zstack-size=8388608"'
cargo build --release -p moody-page --lib --target $target --config "target.$target.rustflags=[$flags]" \
    --config 'profile.release.strip=true'

mkdir -p "$out"
cp "${CARGO_TARGET_DIR:-target}/$target/release/moody_page.wasm" "$out/moody-page.wasm"
cp crates/moody-page/page/* crates/moody-web/page/moody.js "$out/"
size=$(wc -c <"$out/moody-page.wasm")
gz=$(gzip -9 -c "$out/moody-page.wasm" | wc -c)
echo "$out/moody-page.wasm: $((size / 1024)) KB, $((gz / 1024)) KB gzipped"

if [[ -n "$song" ]]; then
    rm -rf "$out/song"
    mkdir -p "$out/song"
    cp -R "$song" "$out/song/"
    python3 - "$out/song" <<'PY'
import json, pathlib, sys
song = pathlib.Path(sys.argv[1])
files = sorted(str(f.relative_to(song).as_posix()) for f in song.rglob("*") if f.is_file())
opened = [f for f in files if f.endswith(".moody")][:1]
(song / "files.json").write_text(json.dumps({"open": opened, "files": files}))
PY
fi

if $serve; then
    echo "http://localhost:8002/"
    # A page's threads may share memory only where its server sends these two headers.
    exec python3 - "$out" <<'PY'
import functools, http.server, sys
class Isolated(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()
http.server.ThreadingHTTPServer(("localhost", 8002), functools.partial(Isolated, directory=sys.argv[1])).serve_forever()
PY
fi
