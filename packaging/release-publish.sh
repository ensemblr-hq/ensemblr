#!/usr/bin/env bash
# Makes a checked draft release public (ADR 0221):
#
#   1. checks the uploaded assets, that GitHub lists Ensemblr's files before
#      Concierge's, and that `release` can fast-forward to the tag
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
assets="$root/packaging/release-assets.sh"
cd "$root"

# Prints its arguments to stderr and exits with status 1.
fail() {
    echo "publish: $*" >&2
    exit 1
}

# Fails unless release ID $1 is the latest published release.
check_latest() {
    local id=$1 latest
    latest=$(gh api "repos/$repository/releases/latest" --jq '.id') ||
        fail "could not identify the Latest release"
    [ "$latest" = "$id" ] || fail "release $id is published but $latest is Latest"
}

# Requires the fetched tag $1 to match build commit $2.
check_tag() {
    local tag=$1 expected=$2 sha
    git fetch --quiet origin "refs/tags/$tag:refs/tags/$tag" || fail "could not fetch $tag from origin"
    sha=$(git rev-parse "refs/tags/$tag^{commit}") || fail "$tag does not point to a commit"
    [ "$sha" = "$expected" ] || fail "$tag points to $sha, but the release was built from $expected"
}

# Requires the remote release branch to fast-forward to $2 for tag $1.
check_release_branch() {
    local tag=$1 sha=$2 branch
    branch=$(git ls-remote origin refs/heads/release) || fail "could not check the release branch on origin"
    if [ -n "$branch" ]; then
        git fetch --quiet origin "+refs/heads/release:refs/remotes/origin/release" ||
            fail "could not fetch the release branch from origin"
        git merge-base --is-ancestor refs/remotes/origin/release "$sha" ||
            fail "the release branch has commits $tag lacks, so it can't fast-forward; look at \`git log $tag..origin/release\`"
    fi
}

# Refuses publication of $1 if GitHub marks a newer stable version Latest.
check_newer_latest() {
    local version=$1 latest
    latest=$(gh api graphql -f query='
        query { repository(owner: "ensemblr-hq", name: "ensemblr") { latestRelease { tagName } } }
    ' | jq -er '.data.repository | if . == null then error("release repository not found")
                       else .latestRelease.tagName // "" end') || fail "could not identify the Latest release"
    if [[ "$latest" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] && [ "$latest" != "v$version" ] &&
        [ "$(printf '%s\n' "v$version" "$latest" | sort -V | tail -n 1)" = "$latest" ]; then
        fail "$latest is already published as Latest"
    fi
}

# Requires Ensemblr's files to come first for version $1 in release ID $2, both
# in the release itself and in the release list that 0.2's installer reads.
check_order() {
    local version=$1 id=$2
    gh api "repos/$repository/releases/$id" | "$assets" check-order "$version"
    gh api "repos/$repository/releases" --paginate --slurp |
        jq -e --argjson id "$id" '[.[][] | select(.id == $id)] | .[0]' |
        "$assets" check-order "$version"
}

# Verifies version $1 from the asset IDs in release snapshot $2.
check_assets() (
    local version=$1 release=$2 scratch tools="$root/target/release-tools"
    local expected actual entries id name
    expected=$("$assets" list "$version" | LC_ALL=C sort)
    actual=$("$assets" uploaded <<<"$release" | LC_ALL=C sort)
    if [ "$expected" != "$actual" ] ||
        ! jq -e '(.assets | length) == 23 and all(.assets[]; (.id | type) == "number")' <<<"$release" >/dev/null; then
        fail "release does not have exactly the 23 uploaded assets"
    fi
    scratch=$(mktemp -d)
    trap 'find "$scratch" -depth -delete' EXIT
    entries=$(jq -er '.assets[] | [.id, .name] | @tsv' <<<"$release")
    while IFS=$'\t' read -r id name; do
        gh api -H 'Accept: application/octet-stream' "repos/$repository/releases/assets/$id" >"$scratch/$name"
    done <<<"$entries"
    unset APPLE_CERT_P12 APPLE_CERT_PASSWORD APPLE_API_KEY APPLE_API_KEY_ID APPLE_API_ISSUER MINISIGN_SECRET_KEY_B64
    cargo build --locked --release --target-dir "$tools" -p ensemblr-update --bin ensemblr-verify
    RELEASE_DRY_RUN=0 "$root/packaging/draft.sh" verify "$version" "$scratch" "$tools/release/ensemblr-verify"
)

# Publishes version $1 (or the workspace version), then updates both package
# channels. An already-published Latest release resumes at the channel update.
main() {
    local version=${1:-$("$root/packaging/version.sh")} tag sha label draft release id remote current response
    tag=v$version
    [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
        fail "version $version has a pre-release suffix; the updater skips pre-releases"
    "$assets" check-origin "$repository"
    release=$("$assets" find "$tag" "$repository")
    [ "$release" != null ] || fail "$tag has no release"
    id=$(jq -er '.id' <<<"$release")
    draft=$(jq -r '.draft' <<<"$release")
    if [ "$draft" = false ]; then
        jq -e '.prerelease == false' <<<"$release" >/dev/null || fail "$tag is a pre-release"
        check_latest "$id"
    fi
    label=$(jq -er '.assets[] | select(.name == "SHA256SUMS") | .label | select(type == "string")' <<<"$release") ||
        fail "$tag has no build commit on its checksum asset"
    [[ "$label" =~ ^SHA256SUMS\ \(built\ from\ ([0-9a-f]{40})\)$ ]] || fail "$tag has an invalid build commit label"
    sha=${BASH_REMATCH[1]}
    check_tag "$tag" "$sha"
    check_release_branch "$tag" "$sha"
    [ -x "$root/packaging/tap.sh" ] || fail "packaging/tap.sh is missing, so the casks can't follow"
    check_assets "$version" "$release"
    remote=$("$assets" tag-commit "$tag")
    [ "$remote" = "$sha" ] || fail "$tag moved during release verification"
    current=$(gh api "repos/$repository/releases/$id" | "$assets" snapshot)
    [ "$current" = "$release" ] || fail "$tag changed during release verification"
    if [ "$draft" = true ]; then
        check_newer_latest "$version"
        check_release_branch "$tag" "$sha"
        check_order "$version" "$id"
        response=$(gh api --method PATCH "repos/$repository/releases/$id" \
            -f tag_name="$tag" -F draft=false -F prerelease=false -f make_latest=true)
        jq -e --argjson id "$id" --arg tag "$tag" \
            '.id == $id and .tag_name == $tag and .draft == false and .prerelease == false' \
            <<<"$response" >/dev/null || fail "GitHub did not confirm publication of release $id for $tag"
    else
        check_latest "$id"
    fi
    echo "publish: $tag is public and the Latest release"
    remote=$("$assets" tag-commit "$tag")
    [ "$remote" = "$sha" ] || fail "$tag moved before the release branch update"
    git push origin "$sha:refs/heads/release"
    echo "publish: the release branch is at $tag"
    "$root/packaging/tap.sh" "$version"
}

main "$@"
