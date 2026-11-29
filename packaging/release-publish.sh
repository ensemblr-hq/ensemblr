#!/usr/bin/env bash
# Makes a checked draft release public (ADR 0221):
#
#   1. refuses unless v<version> is a draft with every asset of the contract,
#      and the `release` branch can fast-forward to the tag
#   2. publishes it as a full release marked Latest, never a pre-release (the
#      updater skips both pre-releases and pre-release version tags), which hands
#      every Ensemblr 0.2 install the update (ADR 0220)
#   3. moves the flake's `release` branch to the tag, fast-forward only, and
#      creates the branch the first time
#   4. bumps the Homebrew casks with packaging/tap.sh
#
#   packaging/release-publish.sh [version]     version defaults to Cargo.toml's
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

fail() {
    echo "publish: $*" >&2
    exit 1
}

# The release is a draft, not yet public.
check_draft() {
    local tag=$1 draft
    draft=$(gh api "repos/{owner}/{repo}/releases" --paginate \
        --jq ".[] | select(.tag_name == \"$tag\") | .draft")
    [ -n "$draft" ] || fail "$tag has no release; push the tag with \`just release\` first"
    [ "$draft" = true ] || fail "$tag is already published"
}

# Prints the tag's commit, after checking that the `release` branch, when there
# is one, is an ancestor of it.
check_branch() {
    local tag=$1 sha
    git fetch --quiet origin "refs/tags/$tag:refs/tags/$tag"
    sha=$(git rev-parse "$tag^{commit}")
    if git ls-remote --exit-code --heads origin release >/dev/null; then
        git fetch --quiet origin "+refs/heads/release:refs/remotes/origin/release"
        git merge-base --is-ancestor refs/remotes/origin/release "$sha" ||
            fail "the release branch has commits $tag lacks, so it can't fast-forward; look at \`git log $tag..origin/release\`"
    fi
    echo "$sha"
}

main() {
    local version=${1:-$("$root/packaging/version.sh")} tag sha
    tag=v$version
    [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
        fail "version $version has a pre-release suffix; the updater skips pre-releases"
    check_draft "$tag"
    "$root/packaging/release-assets.sh" check "$version"
    sha=$(check_branch "$tag")
    [ -x "$root/packaging/tap.sh" ] || fail "packaging/tap.sh is missing, so the casks can't follow; nothing was published"
    gh release edit "$tag" --draft=false --prerelease=false --latest
    echo "publish: $tag is public and the Latest release"
    git push origin "$sha:refs/heads/release"
    echo "publish: the release branch is at $tag"
    "$root/packaging/tap.sh" "$version"
}

main "$@"
