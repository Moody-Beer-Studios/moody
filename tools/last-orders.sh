#!/usr/bin/env bash
# Writes what site/last-orders plays: the score (tools/last-orders.py) and its recording by Moody's
# Piano. The two belong together: the keys move by the score. About three minutes. Needs ffmpeg.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"
work=target/last-orders
page=site/last-orders
mkdir -p "$work"
python3 tools/last-orders.py "$work/events.txt" "$page/score.json"
secs=$(python3 -c "import json; print(json.load(open('$page/score.json'))['secs'])")
cargo run --release -p moody-piano-web --example last_orders -- "$work/events.txt" "$work/last-orders.f32" "$secs"
ffmpeg -v error -y -f f32le -ar 48000 -ac 2 -i "$work/last-orders.f32" -c:a libmp3lame -b:a 160k "$page/last-orders.mp3"
ls -l "$page/last-orders.mp3"
