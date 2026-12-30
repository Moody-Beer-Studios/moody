#!/bin/bash
# Which systems CI checks a change on, as JSON for the workflow's matrix; why goes to stderr.
#
#   tools/ci-systems.sh <base> [<head>]   what a pull request of <head> (HEAD) onto <base> runs on
#   tools/ci-systems.sh --all             every system
#   tools/ci-systems.sh --code [<commit>] the code of a commit (HEAD) as one hash: its files without
#                                         the design, the site and the notes (tools/ci-passed.sh)
#
# A change of the design, the site or the notes alone is not built: its Linux says `"skip"` and why,
# and the workflow then passes without running the check. Linux stays in the list because master's
# ruleset waits for a check of that name.
#
# Any other change runs on Linux always. Windows takes twice as long and macOS runners are scarce, so a pull request gets
# them only where the change can well behave differently there: a file of the lists below, or a
# changed line within ten lines of code that names the system (a `cfg`, a windows-sys call).
# That misses some: a path compared with its slashes, a character Windows has no font for. Every
# push to master runs on all three, and finds those before a release does.

cd "$(dirname "$0")/.." || exit 2

# What neither the build nor tools/check.sh reads. CHANGELOG.md is not here: it is compiled in
# (What's changed). A test that starts to read one of these takes it off the list.
docs='^((docs|site)/|(README|CLAUDE|CONTRIBUTING|THOUGHTS)\.md$|\.github/(ISSUE_TEMPLATE/|pull_request_template\.md$))'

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
    echo "usage: tools/ci-systems.sh <base> [<head>] | --all | --code [<commit>]" >&2
    exit 2
    ;;
--all) echo "[$systems,$windows,$macos]" && exit ;;
--code)
    set -o pipefail
    git ls-tree -r "${2:-HEAD}" | DOCS="$docs" awk -F'\t' '$2 !~ ENVIRON["DOCS"]' | git hash-object --stdin
    exit
    ;;
esac

change="$1...${2:-HEAD}"
files=$(git diff --name-only --no-renames "$change") || exit 2

if [ -n "$files" ] && ! grep -qvE "$docs" <<<"$files"; then
    echo "nothing to build: only the design, the site or the notes changed" >&2
    echo '[{"name":"Linux","os":"ubuntu-24.04","skip":"only the design, the site or the notes changed"}]'
    exit
fi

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
