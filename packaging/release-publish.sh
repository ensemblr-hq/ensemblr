#!/usr/bin/env bash
# Makes a checked draft release public (ADR 0221):
#
#   1. checks the uploaded assets and that `release` can fast-forward to the tag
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
repository=ensemblr-hq/ensemblr
cd "$root"

fail() {
    echo "publish: $*" >&2
    exit 1
}

# Prints true for a draft and false for a published full release that is
# Latest. Refuses any other state for $1.
check_release() {
    local tag=$1 release latest
    release=$(gh release view "$tag" --repo "$repository" --json isDraft,isPrerelease) ||
        fail "$tag has no readable release"
    if jq -e '.isDraft' <<<"$release" >/dev/null; then
        echo true
        return
    fi
    jq -e '.isPrerelease == false' <<<"$release" >/dev/null || fail "$tag is a pre-release"
    latest=$(gh api "repos/$repository/releases/latest" --jq '.tag_name') ||
        fail "could not identify the Latest release"
    [ "$latest" = "$tag" ] || fail "$tag is published but $latest is Latest"
    echo false
}

# Prints the tag's commit, after checking that the `release` branch, when there
# is one, is an ancestor of it.
check_branch() {
    local tag=$1 sha branch
    git fetch --quiet origin "refs/tags/$tag:refs/tags/$tag" || fail "could not fetch $tag from origin"
    sha=$(git rev-parse "refs/tags/$tag^{commit}") || fail "$tag does not point to a commit"
    branch=$(git ls-remote origin refs/heads/release) || fail "could not check the release branch on origin"
    if [ -n "$branch" ]; then
        git fetch --quiet origin "+refs/heads/release:refs/remotes/origin/release" ||
            fail "could not fetch the release branch from origin"
        git merge-base --is-ancestor refs/remotes/origin/release "$sha" ||
            fail "the release branch has commits $tag lacks, so it can't fast-forward; look at \`git log $tag..origin/release\`"
    fi
    echo "$sha"
}

# Downloads every uploaded asset for $1 and verifies the files locally.
check_assets() (
    local version=$1 scratch tools="$root/target/release-tools"
    "$root/packaging/release-assets.sh" check "$version" "$repository"
    scratch=$(mktemp -d)
    trap 'find "$scratch" -depth -delete' EXIT
    gh release download "v$version" --repo "$repository" --pattern '*' --dir "$scratch"
    unset APPLE_CERT_P12 APPLE_CERT_PASSWORD APPLE_API_KEY APPLE_API_KEY_ID APPLE_API_ISSUER MINISIGN_SECRET_KEY_B64
    cargo build --locked --release --target-dir "$tools" -p ensemblr-update --bin ensemblr-verify
    RELEASE_DRY_RUN=0 "$root/packaging/draft.sh" verify "$version" "$scratch" "$tools/release/ensemblr-verify"
)

# Publishes version $1 (or the workspace version), then updates both package
# channels. An already-published Latest release resumes at the channel update.
main() {
    local version=${1:-$("$root/packaging/version.sh")} tag sha draft
    tag=v$version
    [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
        fail "version $version has a pre-release suffix; the updater skips pre-releases"
    draft=$(check_release "$tag")
    sha=$(check_branch "$tag")
    [ -x "$root/packaging/tap.sh" ] || fail "packaging/tap.sh is missing, so the casks can't follow"
    check_assets "$version"
    if [ "$draft" = true ]; then
        gh release edit "$tag" --repo "$repository" --draft=false --prerelease=false --latest
    fi
    echo "publish: $tag is public and the Latest release"
    git push origin "$sha:refs/heads/release"
    echo "publish: the release branch is at $tag"
    "$root/packaging/tap.sh" "$version"
}

main "$@"
