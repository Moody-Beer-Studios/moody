#!/usr/bin/env bash
# Builds the built-ins' windows and sound for a web page (crates/moody-web) into target/web/:
# moody.wasm beside the page in crates/moody-web/page (moody.js, worklet.js, index.html), and the
# docs' clips to play through the effects.
#
#   tools/web.sh            build
#   tools/web.sh --serve    build, then serve it at http://localhost:8001/#plate
#   tools/web.sh --site     build, and put what the docs' live windows load (site/docs/try.js) and
#                           the Piano of site/last-orders in site/live (not committed: tools/publish-site.sh runs this)
#
# Needs the wasm32-unknown-unknown target (rustup target add wasm32-unknown-unknown).
set -euo pipefail

root=$(git rev-parse --show-toplevel)
cd "$root"
out=target/web

# Small rather than fast: the page downloads it, and the effects run well within a block anyway.
# With wasm's SIMD the text rasteriser of egui drops its plain fallback: 1.7 MB less. Every
# browser of the last few years has it (Safari since 16.4).
cargo build --release -p moody-web --target wasm32-unknown-unknown \
    --config 'target.wasm32-unknown-unknown.rustflags=["-C", "target-feature=+simd128"]' \
    --config 'profile.release.opt-level="s"' --config profile.release.lto=true \
    --config profile.release.codegen-units=1 --config 'profile.release.panic="abort"' \
    --config 'profile.release.strip=true'

# The Piano alone, for site/last-orders: fast rather than small, a chord with the pedal down is a good
# part of a core.
cargo build --release -p moody-piano-web --lib --target wasm32-unknown-unknown \
    --config 'target.wasm32-unknown-unknown.rustflags=["-C", "target-feature=+simd128"]' \
    --config profile.release.lto=true --config profile.release.codegen-units=1 \
    --config 'profile.release.panic="abort"' --config 'profile.release.strip=true'

mkdir -p "$out"
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/moody_piano_web.wasm" "$out/piano.wasm"
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/moody_web.wasm" "$out/moody.wasm"
cp crates/moody-web/page/* "$out/"
# The docs' dry clips (tools/site.sh makes them), to play through the effect.
mkdir -p "$out/audio"
cp site/audio/{guitar,riff,melody,piano,band,snare}.mp3 "$out/audio/"
size=$(wc -c <"$out/moody.wasm")
gz=$(gzip -9 -c "$out/moody.wasm" | wc -c)
echo "$out/moody.wasm: $((size / 1024)) KB, $((gz / 1024)) KB gzipped"

if [[ "${1:-}" == --site ]]; then
    mkdir -p site/live
    cp "$out/moody.wasm" "$out/piano.wasm" crates/moody-web/page/moody.js crates/moody-web/page/worklet.js site/live/
    echo "site/live: the docs' live windows, and the Piano of site/last-orders"
fi
if [[ "${1:-}" == --serve ]]; then
    exec python3 -m http.server -d "$out" 8001
fi
