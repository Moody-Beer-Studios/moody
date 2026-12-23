#!/usr/bin/env bash
# Builds the built-ins' windows and sound for a web page (crates/moody-web) into target/web/:
# moody.wasm beside the page in crates/moody-web/page (moody.js, worklet.js, index.html), and the
# docs' clips to play through the effects.
#
#   tools/web.sh            build
#   tools/web.sh --serve    build, then serve it at http://localhost:8001/#plate
#
# Needs the wasm32-unknown-unknown target (rustup target add wasm32-unknown-unknown).
set -euo pipefail

root=$(git rev-parse --show-toplevel)
cd "$root"
out=target/web

# Small rather than fast: the page downloads it, and the effects run well within a block anyway.
cargo build --release -p moody-web --target wasm32-unknown-unknown \
    --config 'profile.release.opt-level="s"' --config profile.release.lto=true \
    --config profile.release.codegen-units=1 --config 'profile.release.panic="abort"' \
    --config 'profile.release.strip=true'

mkdir -p "$out"
cp target/wasm32-unknown-unknown/release/moody_web.wasm "$out/moody.wasm"
cp crates/moody-web/page/* "$out/"
# The docs' dry clips (tools/site.sh makes them), to play through the effect.
mkdir -p "$out/audio"
cp site/audio/{guitar,riff,melody,piano,band,snare}.mp3 "$out/audio/"
size=$(wc -c <"$out/moody.wasm")
gz=$(gzip -9 -c "$out/moody.wasm" | wc -c)
echo "$out/moody.wasm: $((size / 1024)) KB, $((gz / 1024)) KB gzipped"

if [[ "${1:-}" == --serve ]]; then
    exec python3 -m http.server -d "$out" 8001
fi
