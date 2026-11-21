#!/bin/bash
# What runs before every commit: rustfmt, the tests and clippy, with a short summary.
#
#   tools/check.sh                 the whole workspace
#   tools/check.sh --quick <crate> one crate's tests and clippy (rustfmt still checks all)
#   tools/check.sh --debug         the tests unoptimised with full debug info (tools/debug.toml),
#                                  as a debugger wants them; before --quick when both
#
# The test output goes to target/check/test.log, clippy's to target/check/clippy.log.
# Exits non-zero when anything failed.

cd "$(dirname "$0")/.." || exit 2

scope="--workspace"
what="workspace"
profile=""
usage="usage: tools/check.sh [--debug] [--quick <crate>]"
if [ "$1" = "--debug" ]; then
    profile="--config tools/debug.toml"
    shift
fi
if [ "$1" = "--quick" ]; then
    if [ -z "$2" ]; then
        echo "$usage" >&2
        exit 2
    fi
    scope="-p $2"
    what="$2"
elif [ -n "$1" ]; then
    echo "$usage" >&2
    exit 2
fi

logs=target/check
mkdir -p "$logs"
failed=0

# Loose object files once filled target/debug/deps until window tests timed out. Since
# cargo 1.100 they gather in target/debug/build instead.
files=$(find target/debug/deps target/debug/build -type f 2>/dev/null | wc -l | tr -d ' ')
if [ "$files" -gt 20000 ]; then
    echo "note: target/debug holds $files build files; clear them with"
    echo "      rm -rf target/debug/{deps,incremental,.fingerprint,build}"
    echo "      (never target/tmp)"
fi

echo "== rustfmt"
if cargo fmt --all --check >"$logs/fmt.log" 2>&1; then
    echo "ok"
else
    grep '^Diff in' "$logs/fmt.log" | sed 's/^Diff in /needs formatting: /; s/:[0-9]*:$//' | sort -u
    echo "run: cargo fmt --all"
    failed=1
fi

echo "== tests ($what${profile:+, unoptimised})"
# shellcheck disable=SC2086
cargo test $profile $scope --no-fail-fast >"$logs/test.log" 2>&1
tests=$?
grep -E '^test result|FAILED|panicked|^error' "$logs/test.log" | grep -v '^test result: ok\.'
awk '/^test result/ { for (i = 1; i < NF; i++) { if ($(i + 1) ~ /^passed/) p += $i; if ($(i + 1) ~ /^ignored/) g += $i } }
     END { printf "%d passed, %d ignored\n", p, g }' "$logs/test.log"
if [ "$tests" -ne 0 ]; then
    echo "tests failed (exit $tests); the log is $logs/test.log"
    failed=1
fi

echo "== clippy ($what)"
# shellcheck disable=SC2086
cargo clippy $scope --all-targets --message-format=short >"$logs/clippy.log" 2>&1
clippy=$?
grep -E '^[^ ]+:[0-9]+:[0-9]+: (warning|error)' "$logs/clippy.log"
count=$(grep -cE '^[^ ]+:[0-9]+:[0-9]+: (warning|error)' "$logs/clippy.log")
if [ "$clippy" -ne 0 ] && [ "$count" -eq 0 ]; then
    grep -E '^error' "$logs/clippy.log"
fi
echo "$count warnings or errors"
if [ "$clippy" -ne 0 ] || [ "$count" -ne 0 ]; then
    failed=1
fi

if [ "$failed" -ne 0 ]; then
    echo "== FAILED"
    exit 1
fi
echo "== all clean"
