#!/usr/bin/env bash
# Copies a release of Moody into the public repository as one commit, and tags it there.
#
#   tools/publish.sh [<commit>] [--push]
#
# The work happens in this (private) repository; the public one,
# github.com/Moody-Beer-Studios/moody, gets one commit per release, with no history of its own
# before it. What goes over is `git archive <commit>`: the files marked `export-ignore` in
# .gitattributes (notes, the design workflow, the spikes) stay here. The commit is by
# $MOODY_PUBLISH_NAME <$MOODY_PUBLISH_EMAIL>, by default the git user's name and GitHub's
# no-reply address, so that no private address reaches the public history.
#
# Without --push it stops before pushing and says how to look the commit over. With it, the
# tag reaches the public repository and starts the Release workflow there (docs/RELEASING.md).
set -euo pipefail

commit=HEAD
push=false
for arg in "$@"; do
    case "$arg" in
        --push) push=true ;;
        -*) echo "unknown option $arg" >&2; exit 2 ;;
        *) commit=$arg ;;
    esac
done

root=$(git rev-parse --show-toplevel)
cd "$root"
public=${MOODY_PUBLIC_REPO:-https://github.com/Moody-Beer-Studios/moody.git}
branch=main
name=${MOODY_PUBLISH_NAME:-$(git config user.name)}
email=${MOODY_PUBLISH_EMAIL:-1000968+berendkleinhaneveld@users.noreply.github.com}

sha=$(git rev-parse --verify "$commit^{commit}")
version=$(git show "$sha:Cargo.toml" | sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p')
tag=v$version
[[ -n "$version" ]] || { echo "no [workspace.package] version in Cargo.toml at $sha" >&2; exit 1; }

work=target/publish
rm -rf "$work"
if git ls-remote --exit-code --heads "$public" "$branch" >/dev/null 2>&1; then
    git clone --quiet --branch "$branch" --single-branch "$public" "$work"
    if git -C "$work" rev-parse --verify --quiet "refs/tags/$tag" >/dev/null ||
        git ls-remote --exit-code --tags "$public" "$tag" >/dev/null 2>&1; then
        echo "$tag is already published" >&2
        exit 1
    fi
else
    # The first release: an empty repository.
    git init --quiet --initial-branch="$branch" "$work"
    git -C "$work" remote add origin "$public"
fi

# The tree as it is at the commit, replacing whatever the last release left.
git -C "$work" rm -r --quiet --ignore-unmatch . >/dev/null
git archive "$sha" | tar -x -C "$work"
git -C "$work" add -A

# The commit says what changed: the version's section of CHANGELOG.md.
notes=$(awk -v v="$version" '
    /^## / { if (on) exit; on = $2 == v; next }
    on' <(git show "$sha:CHANGELOG.md" 2>/dev/null) | sed -e '/./,$!d')
message="Moody $version"
[[ -n "$notes" ]] && message+=$'\n\n'"$notes"

GIT_AUTHOR_NAME="$name" GIT_AUTHOR_EMAIL="$email" GIT_COMMITTER_NAME="$name" GIT_COMMITTER_EMAIL="$email" \
    git -C "$work" commit --quiet --allow-empty -m "$message"
GIT_COMMITTER_NAME="$name" GIT_COMMITTER_EMAIL="$email" git -C "$work" tag -a "$tag" -m "Moody $version"

echo "Moody $version ($(git rev-parse --short "$sha")) is committed and tagged $tag in $work."
if $push; then
    git -C "$work" push --quiet origin "$branch" "$tag"
    echo "Pushed to $public: the Release workflow there builds the packages into a draft release."
else
    echo "Look it over with: git -C $work show --stat"
    echo "Then publish with: tools/publish.sh $commit --push"
fi
