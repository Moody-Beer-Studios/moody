#!/bin/bash
# Leaves out of CI what has passed already, on exactly this code: a merge is mostly the very code its
# pull request was checked with, and a change of the design alone leaves the code as it was.
#
#   tools/ci-passed.sh <systems>    the JSON of tools/ci-systems.sh, less what has passed (why goes
#                                   to stderr)
#
# A job that passes leaves an artifact named passed-<system>-<the code's hash> for a week (ci.yml).
# One left by a run of this repository's own branches counts, never a fork's. What cannot be looked
# up is checked. Needs GH_TOKEN and GITHUB_REPOSITORY, and ON_MASTER=1 on a push to master.
#
# Linux stays in the list, as the ruleset waits for it and an empty matrix fails: with "skip" and
# why, or, on master after a pull request passed, with "build": built and not run, since every pull
# request starts from the build cache that only master saves.

cd "$(dirname "$0")/.." || exit 2
code=$(tools/ci-systems.sh --code) || exit 2

# passed <system>: the branches it passed on, this code.
passed() {
    gh api "repos/$GITHUB_REPOSITORY/actions/artifacts?per_page=100&name=passed-$1-$code" --jq '
        .artifacts[] | select(.expired | not) | .workflow_run
        | select(.repository_id == .head_repository_id) | .head_branch'
}

left=()
while IFS= read -r system; do
    name=$(jq -r .name <<<"$system")
    if [ "$(jq -r '.skip // ""' <<<"$system")" ] || ! branches=$(passed "$name") || [ -z "$branches" ]; then
        left+=("$system")
        continue
    fi
    echo "$name has passed on this code: ${branches//$'\n'/, }" >&2
    [ "$name" = Linux ] || continue
    if [ -n "$ON_MASTER" ] && ! grep -qx master <<<"$branches"; then
        left+=("$(jq -c '. + {build: true}' <<<"$system")")
    else
        left+=("$(jq -c '. + {skip: "it has passed on this code"}' <<<"$system")")
    fi
done < <(jq -c '.[]' <<<"$1")
printf '%s\n' "${left[@]}" | jq -cs .
