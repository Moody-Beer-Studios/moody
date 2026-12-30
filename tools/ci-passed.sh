#!/bin/bash
# Leaves out of CI what has passed already, on exactly this code: a merge is mostly the very code its
# pull request was checked with, and a change of the design alone leaves the code as it was.
#
#   tools/ci-passed.sh <systems>    the JSON of tools/ci-systems.sh, less what has passed (why goes
#                                   to stderr)
#   tools/ci-passed.sh --cache      what the build cache depends on, as one hash
#
# A job that passes leaves an artifact named passed-<system>-<the code's hash> for a week (ci.yml).
# One left by a run of this repository's own branches counts, never a fork's. What cannot be looked
# up is checked. Needs GH_TOKEN and GITHUB_REPOSITORY, and ON_MASTER=1 on a push to master.
#
# Pull requests start from the build caches that master saves. So what has passed is still built on
# master, and not run ("build"): Linux for every new code, as its cache holds Moody's own crates;
# Windows and macOS only when what theirs holds has changed, or its week is over, since they keep
# the dependencies alone. A push there leaves cached-<system>-<that hash>.
#
# Linux stays in the list, as the ruleset waits for it and an empty matrix fails: with "skip" and
# why.

cd "$(dirname "$0")/.." || exit 2

if [ "$1" = --cache ]; then
    {
        git ls-tree -r HEAD | grep -E '(^|[/[:space:]])Cargo\.(toml|lock)$|tools/debug\.toml$|workflows/ci\.yml$'
        # A new Rust builds everything again.
        curl -fsS --max-time 20 https://static.rust-lang.org/dist/channel-rust-stable-date.txt
    } | git hash-object --stdin
    exit
fi
code=$(tools/ci-systems.sh --code) || exit 2
cache=$(tools/ci-passed.sh --cache)

# left <artifact>: the branches whose runs left it.
left() {
    gh api "repos/$GITHUB_REPOSITORY/actions/artifacts?per_page=100&name=$1" --jq '
        .artifacts[] | select(.expired | not) | .workflow_run
        | select(.repository_id == .head_repository_id) | .head_branch'
}

todo=()
while IFS= read -r system; do
    name=$(jq -r .name <<<"$system")
    if [ "$(jq -r '.skip // ""' <<<"$system")" ] || ! branches=$(left "passed-$name-$code") || [ -z "$branches" ]; then
        todo+=("$system")
        continue
    fi
    echo "$name has passed on this code: ${branches//$'\n'/, }" >&2
    if [ -n "$ON_MASTER" ]; then
        [ "$name" = Linux ] || branches=$(left "cached-$name-$cache")
        if ! grep -qx master <<<"$branches"; then
            echo "$name is built for the cache" >&2
            todo+=("$(jq -c '. + {build: true}' <<<"$system")")
            continue
        fi
    fi
    [ "$name" != Linux ] || todo+=("$(jq -c '. + {skip: "it has passed on this code"}' <<<"$system")")
done < <(jq -c '.[]' <<<"$1")
printf '%s\n' "${todo[@]}" | jq -cs .
