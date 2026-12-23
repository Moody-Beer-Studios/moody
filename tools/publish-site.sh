#!/usr/bin/env bash
# Copies the site (site/: the landing page and the docs) to the organisation's Pages repository,
# Moody-Beer-Studios/moody-beer-studios.github.io, served from its main branch at
# https://moody-beer-studios.github.io/, as one commit, only when it changed.
#
#   tools/publish-site.sh [<commit>] [--push]
#
# Run it with each release, on the release's commit. The commit is by $MOODY_PUBLISH_NAME
# <$MOODY_PUBLISH_EMAIL>, by default the git user's name and GitHub's no-reply address.
# Without --push it stops before pushing and says how to look the commit over.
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
site=${MOODY_SITE_REPO:-https://github.com/Moody-Beer-Studios/moody-beer-studios.github.io.git}
branch=main
name=${MOODY_PUBLISH_NAME:-$(git config user.name)}
email=${MOODY_PUBLISH_EMAIL:-1000968+berendkleinhaneveld@users.noreply.github.com}

sha=$(git rev-parse --verify "$commit^{commit}")
version=$(git show "$sha:Cargo.toml" | sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p')
git cat-file -e "$sha:site" 2>/dev/null || { echo "no site/ at $sha" >&2; exit 1; }

# The Pages repository uses SHA-256 object names; a clone takes the remote's format by itself.
work=target/publish-site
rm -rf "$work"
git clone --quiet --branch "$branch" --single-branch "$site" "$work"
git -C "$work" rm -r --quiet --ignore-unmatch . >/dev/null
git archive "$sha" site | tar -x --strip-components=1 -C "$work"
# The effects' live windows (site/docs/try.js), built from the same commit: not committed.
if git cat-file -e "$sha:tools/web.sh" 2>/dev/null; then
    built=target/publish-web
    rm -rf "$built"
    git worktree add --quiet --detach "$built" "$sha"
    (cd "$built" && CARGO_TARGET_DIR="$root/target" tools/web.sh --site >/dev/null)
    cp -R "$built/site/live" "$work/live"
    git worktree remove --force "$built"
fi
git -C "$work" add -A
if git -C "$work" diff --cached --quiet; then
    echo "The site at $(git rev-parse --short "$sha") is what $site already has."
    exit 0
fi
GIT_AUTHOR_NAME="$name" GIT_AUTHOR_EMAIL="$email" GIT_COMMITTER_NAME="$name" GIT_COMMITTER_EMAIL="$email" \
    git -C "$work" commit --quiet -m "The site for Moody $version"

if $push; then
    git -C "$work" push --quiet origin "$branch"
    echo "Pushed the site of Moody $version to $site."
else
    echo "Look it over with: git -C $work show --stat"
    echo "Then publish with: tools/publish-site.sh $commit --push"
fi
