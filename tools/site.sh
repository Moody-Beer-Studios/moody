#!/usr/bin/env bash
# Takes the pictures in site/img and writes the generated part of site/docs/keys.html, from the
# app itself (crates/moody-ui/tests/it/site.rs). For the effects and instruments pages it takes
# the pictures (site/img/fx), renders the sounds (site/audio) and fills the names, ranges and
# defaults in the tables; it fails naming what a page lacks, as when a built-in is new. The words
# and the rest of site/ are plain HTML, edited by hand.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test -p moody-ui --test it site:: -- --ignored --test-threads 1
