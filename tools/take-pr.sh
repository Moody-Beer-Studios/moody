#!/usr/bin/env bash
# Brings a pull request of the public repository into this one, as a branch to merge into master.
#
#   tools/take-pr.sh <number> [--push]
#
# The public repository, github.com/Moody-Beer-Studios/moody, is written by tools/publish.sh:
# its next release replaces its tree with this repository's, so a pull request merged only there
# would be lost. This takes it here first. The public repository uses SHA-256 object names and
# this one SHA-1, so no object can be fetched across: the pull request comes over as patches,
# with its authors and messages kept.
#
# The patches are applied where they were written: on the release the pull request started
# from (the private commit publish.sh tagged `public/vX`), with the public tree it started from
# laid over it (the same tree, unless pull requests were merged there since that release). The
# branch is then merged with master, so a pull request against an older release still takes
# what changed since by an ordinary merge, and a conflict is resolved there as any other.
#
# Without --push it leaves the branch `public-pr/<number>` here and says how to look it over.
# With it, the branch goes to origin, ready for a pull request into master. When that is
# merged, squash-merge the public one too (its contributor sees it merged); the next release
# carries the same change, so nothing differs.
set -euo pipefail

number=
push=false
for arg in "$@"; do
    case "$arg" in
        --push) push=true ;;
        -*) echo "unknown option $arg" >&2; exit 2 ;;
        *) number=$arg ;;
    esac
done
[[ "$number" =~ ^[0-9]+$ ]] || { echo "usage: tools/take-pr.sh <number> [--push]" >&2; exit 2; }

root=$(git rev-parse --show-toplevel)
cd "$root"
public=${MOODY_PUBLIC_REPO:-https://github.com/Moody-Beer-Studios/moody.git}
branch=public-pr/$number
[[ -z "$(git status --porcelain)" ]] || { echo "the working tree has changes: commit or stash them first" >&2; exit 1; }
if git rev-parse --verify --quiet "refs/heads/$branch" >/dev/null; then
    echo "$branch already exists: delete it (git branch -D $branch) to take the pull request again" >&2
    exit 1
fi

# The pull request, its main branch and the tags, in a clone of the public repository's own.
work=target/take-pr
if [[ ! -d "$work/.git" ]]; then
    rm -rf "$work"
    git clone --quiet --no-checkout "$public" "$work"
fi
git -C "$work" fetch --quiet --tags --force origin main "+refs/pull/$number/head:refs/pr/$number"
head=$(git -C "$work" rev-parse "refs/pr/$number")
base=$(git -C "$work" merge-base "$head" origin/main) ||
    { echo "pull request $number has no commit in common with main" >&2; exit 1; }
release=$(git -C "$work" describe --tags --abbrev=0 --match 'v*' "$base") ||
    { echo "pull request $number starts before any release" >&2; exit 1; }
commits=$(git -C "$work" rev-list --count "$base..$head")
merges=$(git -C "$work" rev-list --count --merges "$base..$head")
[[ $merges -eq 0 ]] || { echo "pull request $number has merge commits: ask for a rebase, or take its diff by hand" >&2; exit 1; }

private=$(git rev-parse --verify --quiet "refs/tags/public/$release^{commit}") ||
    { echo "no tag public/$release here: tag the commit $release was published from (git tag public/$release <commit>)" >&2; exit 1; }

# A clean start at that release, the public tree laid over it.
start=$(git rev-parse --abbrev-ref HEAD)
git switch --quiet -c "$branch" "$private"
trap 'echo "stopped on $branch; back with: git am --abort; git switch $start; git branch -D $branch" >&2' ERR
git archive "$private" | tar -t | grep -v '/$' | while IFS= read -r file; do rm -f -- "$file"; done
git -C "$work" archive "$base" | tar -x
git add -A
if ! git diff --cached --quiet; then
    git commit --quiet -m "The public tree that pull request $number starts from" \
        -m "Pull requests merged in $public since $release, already in master."
fi

# The pull request's commits, as their authors wrote them.
git -C "$work" format-patch --quiet --stdout "$base..$head" | git am --quiet
trap - ERR

title=$(git -C "$work" log -1 --format=%s "$head")
[[ $commits -eq 1 ]] || title="$commits commits, the last: $title"
echo "Pull request $number ($title) is on $branch, from $release."
if git merge-tree --write-tree master "$branch" >/dev/null 2>&1; then
    echo "It merges into master without conflicts."
else
    echo "It conflicts with master: merge master into $branch and resolve it before the pull request."
fi
git switch --quiet "$start"
if $push; then
    git push --quiet -u origin "$branch"
    echo "Pushed $branch: open a pull request into master, saying Moody-Beer-Studios/moody#$number."
else
    echo "Look it over with: git log -p master..$branch"
    echo "Then: tools/take-pr.sh $number --push (after git branch -D $branch), or git push -u origin $branch"
fi
