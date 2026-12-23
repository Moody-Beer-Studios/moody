#!/bin/bash
# Which systems CI checks a change on, as JSON for the workflow's matrix; why goes to stderr.
#
#   tools/ci-systems.sh <base> [<head>]   what a pull request of <head> (HEAD) onto <base> runs on
#   tools/ci-systems.sh --all             every system
#
# Linux always. Windows takes twice as long and macOS runners are scarce, so a pull request gets
# them only where the change can well behave differently there: a file of the lists below, or a
# changed line within ten lines of code that names the system (a `cfg`, a windows-sys call).
# That misses some: a path compared with its slashes, a character Windows has no font for. Every
# push to master runs on all three, and finds those before a release does.

cd "$(dirname "$0")/.." || exit 2

# What every system builds or runs its own way: the dependencies, the plug-in hosts, the updater,
# the devices, the line endings, and the check itself.
both='^(Cargo\.(toml|lock)|\.gitattributes|crates/[^/]+/(Cargo\.toml|build\.rs)|tools/(check|ci-systems)\.sh|tools/debug\.toml|\.github/workflows/ci\.yml)$'
both+='|^crates/(moody-plugins|moody-update|moody-test-clap|moody-test-vst3)/'
both+='|^crates/moody-engine/src/(device|devices|midi_io|midi_out)\.rs$'
# Built on macOS alone; a new `mod` under such a `cfg` belongs here.
macos_files='^crates/moody-ui/src/(trackpad/|(menubar|picker|windowcycle)\.rs$)'
macos_files+='|^crates/moody-engine/src/((coreaudio|workgroup)\.rs$|decode/apple\.rs$)'

# A line about Linux alone says that the others do something else.
linux='target_os = "linux"'
macos_code="target_os = \"macos\"|target_vendor = \"apple\"|objc2|$linux"
windows_code="target_os = \"windows\"|cfg.*\b(windows|unix)\b|windows_sys|$linux"

windows='{"name":"Windows","os":"windows-latest"}'
macos='{"name":"macOS","os":"macos-15"}'
systems='{"name":"Linux","os":"ubuntu-24.04"}'

case "$1" in
"" | -h | --help)
    echo "usage: tools/ci-systems.sh <base> [<head>] | --all" >&2
    exit 2
    ;;
--all) echo "[$systems,$windows,$macos]" && exit ;;
esac

change="$1...${2:-HEAD}"
files=$(git diff --name-only --no-renames "$change") || exit 2

# why <files> <code>: the first file of the change that asks for a system.
why() {
    local hit
    hit=$(grep -m1 -E "$1" <<<"$files") && echo "$hit" && return
    while IFS= read -r file; do
        [[ "$file" == crates/*.rs ]] || continue
        git diff -U10 --no-renames "$change" -- "$file" | grep -v '^@@' | grep -qE "$2" && echo "$file" && return
    done <<<"$files"
}

file=$(why "$both" "$windows_code")
[ -n "$file" ] && systems+=",$windows" && echo "Windows, for $file" >&2
file=$(why "$both|$macos_files" "$macos_code")
[ -n "$file" ] && systems+=",$macos" && echo "macOS, for $file" >&2
echo "[$systems]"
