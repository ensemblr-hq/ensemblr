#!/usr/bin/env bash
# Checks that HEAD could be released, and with --tag starts the release by
# pushing the tag (ADR 0221). The tag runs `.github/workflows/release.yml`,
# which builds everything and leaves a draft; `just release-publish` makes it
# public.
#
#   packaging/release-check.sh          checks only (`just release-check`)
#   packaging/release-check.sh --tag    checks, then tags HEAD and pushes the tag (`just release`)
#
# Every check is one the workflow repeats on GitHub; running them here fails in
# seconds rather than after the tag is pushed. Needs `gh` signed in with access
# to the repository's environments.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
repository=ensemblr-hq/ensemblr
cd "$root"

# The secret names the workflow reads from the `release` environment, and the
# variable it reads beside them.
secrets=(APPLE_CERT_P12 APPLE_CERT_PASSWORD APPLE_API_KEY APPLE_API_KEY_ID APPLE_API_ISSUER MINISIGN_SECRET_KEY_B64)
variables=(APPLE_TEAM_ID)

# Prints its arguments to stderr and exits with status 1.
fail() {
    echo "release: $*" >&2
    exit 1
}

# The tree is HEAD and GitHub has HEAD, so the statuses below name what gets built.
check_commit() {
    local status
    status=$(git status --porcelain) || fail "could not check the worktree"
    [ -z "$status" ] || fail "commit or stash your changes first"
    gh api "repos/$repository/commits/$1" --silent ||
        fail "push $1 first; GitHub can only build a commit it has"
}

# Both signoffs are green on the commit.
check_signoffs() {
    local context state
    for context in "just check (Linux)" "just check (macOS)"; do
        state=$(gh api "repos/$repository/commits/$1/status" \
            --jq "[.statuses[] | select(.context == \"$context\")][0].state // \"missing\"") ||
            fail "could not read the $context signoff"
        [ "$state" = success ] ||
            fail "$1 has no passing \"$context\" status (it is $state); run \`just signoff\` or \`just mac-signoff\` on it"
    done
}

# Nothing exists yet for the tag, a leftover draft included.
check_untagged() {
    local tag=$1 found
    found=$(git tag --list "$tag") || fail "could not check local tags"
    [ -z "$found" ] || fail "$tag already exists here; delete it, or bump version in Cargo.toml"
    found=$(git ls-remote --tags origin "refs/tags/$tag") || fail "could not check tags on origin"
    [ -z "$found" ] ||
        fail "$tag already exists on GitHub; delete it, or bump version in Cargo.toml"
    found=$("$root/packaging/release-assets.sh" find "$tag" "$repository") || fail "could not check GitHub releases"
    [ "$found" = null ] ||
        fail "$tag already has a release, a draft perhaps: \`gh release delete $tag --cleanup-tag --yes\`"
}

# The release environment has every secret and variable the workflow reads.
check_environment() {
    local present name missing=""
    present=$(gh secret list --repo "$repository" --env release --json name --jq '.[].name') ||
        fail "can't read the release environment's secrets; \`gh auth status\` needs repo access"
    for name in "${secrets[@]}"; do
        grep -qx "$name" <<<"$present" || missing="$missing $name"
    done
    present=$(gh variable list --repo "$repository" --env release --json name --jq '.[].name') ||
        fail "could not read the release environment's variables"
    for name in "${variables[@]}"; do
        grep -qx "$name" <<<"$present" || missing="$missing $name"
    done
    [ -z "$missing" ] || fail "the release environment lacks:$missing"
}

# Checks the release prerequisites, then tags and pushes HEAD if passed --tag.
main() {
    local mode=${1:-check} sha version tag
    case $mode in
    check | --tag) ;;
    *) fail "usage: release-check.sh [--tag]" ;;
    esac
    "$root/packaging/release-assets.sh" check-origin "$repository"
    sha=$(git rev-parse HEAD)
    version=$("$root/packaging/version.sh")
    tag=v$version
    [ -n "$version" ] || fail "no version in Cargo.toml"
    [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
        fail "version $version has a pre-release suffix; the updater skips pre-releases, so release only X.Y.Z"
    check_commit "$sha"
    "$root/packaging/release-assets.sh" check-master "$sha"
    "$root/packaging/release-assets.sh" notes "docs/releases/$tag.md"
    check_signoffs "$sha"
    check_untagged "$tag"
    check_environment
    echo "release: $sha could be released as $tag"
    if [ "$mode" = --tag ]; then
        git tag "$tag" "$sha"
        git push origin "refs/tags/$tag"
        echo "release: pushed $tag; follow the run with \`gh run watch\`, then check the draft and \`just release-publish\`"
    fi
}

main "$@"
