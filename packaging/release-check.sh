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
cd "$root"

# The secret names the workflow reads from the `release` environment, and the
# variable it reads beside them.
secrets=(APPLE_CERT_P12 APPLE_CERT_PASSWORD APPLE_API_KEY APPLE_API_KEY_ID APPLE_API_ISSUER MINISIGN_SECRET_KEY_B64)
variables=(APPLE_TEAM_ID)

fail() {
    echo "release: $*" >&2
    exit 1
}

# The tree is HEAD and GitHub has HEAD, so the statuses below name what gets built.
check_commit() {
    [ -z "$(git status --porcelain)" ] || fail "commit or stash your changes first"
    gh api "repos/{owner}/{repo}/commits/$1" --silent ||
        fail "push $1 first; GitHub can only build a commit it has"
}

# Both signoffs are green on the commit.
check_signoffs() {
    local context state
    for context in "just check (Linux)" "just check (macOS)"; do
        state=$(gh api "repos/{owner}/{repo}/commits/$1/status" \
            --jq "[.statuses[] | select(.context == \"$context\")][0].state // \"missing\"")
        [ "$state" = success ] ||
            fail "$1 has no passing \"$context\" status (it is $state); run \`just signoff\` or \`just mac-signoff\` on it"
    done
}

# Nothing exists yet for the tag, a leftover draft included.
check_untagged() {
    local tag=$1
    [ -z "$(git tag --list "$tag")" ] || fail "$tag already exists here; delete it, or bump version in Cargo.toml"
    [ -z "$(git ls-remote --tags origin "refs/tags/$tag")" ] ||
        fail "$tag already exists on GitHub; delete it, or bump version in Cargo.toml"
    [ -z "$(gh api "repos/{owner}/{repo}/releases" --paginate \
        --jq ".[] | select(.tag_name == \"$tag\") | .id")" ] ||
        fail "$tag already has a release, a draft perhaps: \`gh release delete $tag --cleanup-tag --yes\`"
}

# The release environment has every secret and variable the workflow reads.
check_environment() {
    local present name missing=""
    present=$(gh secret list --env release --json name --jq '.[].name') ||
        fail "can't read the release environment's secrets; \`gh auth status\` needs repo access"
    for name in "${secrets[@]}"; do
        grep -qx "$name" <<<"$present" || missing="$missing $name"
    done
    present=$(gh variable list --env release --json name --jq '.[].name')
    for name in "${variables[@]}"; do
        grep -qx "$name" <<<"$present" || missing="$missing $name"
    done
    [ -z "$missing" ] || fail "the release environment lacks:$missing"
}

main() {
    local mode=${1:-check} sha version tag
    case $mode in
    check | --tag) ;;
    *) fail "usage: release-check.sh [--tag]" ;;
    esac
    sha=$(git rev-parse HEAD)
    version=$("$root/packaging/version.sh")
    tag=v$version
    [ -n "$version" ] || fail "no version in Cargo.toml"
    [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
        fail "version $version has a pre-release suffix; the updater skips pre-releases, so release only X.Y.Z"
    check_commit "$sha"
    [ -f "docs/releases/$tag.md" ] || fail "write the release notes at docs/releases/$tag.md first"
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
