#!/usr/bin/env bash
# The assets a release carries, as a contract (ADR 0221). The updater (ADR 0220)
# and Ensemblr 0.2 depend on these names. The contract has 23 assets.
#
#   packaging/release-assets.sh list <version>
#       prints every asset name, one per line
#   packaging/release-assets.sh check <version> [repository]
#       reads v<version>'s release, a draft or published, from GitHub and fails
#       unless it has exactly the contract's assets
set -euo pipefail

fail() {
    echo "release-assets: $*" >&2
    exit 1
}

# Prints the asset names for a version.
list() {
    local version=$1 name arch document target
    for name in Ensemblr Concierge; do
        echo "$name-$version-x86_64.AppImage"
        echo "$name-$version-x86_64.AppImage.minisig"
    done
    for name in Ensemblr Concierge; do
        for arch in arm64 x64; do
            echo "$name-$version-$arch.dmg"
            echo "$name-$version-darwin-$arch.zip"
            echo "$name-$version-darwin-$arch.zip.minisig"
        done
    done
    for document in update concierge-update; do
        for target in darwin-arm64 darwin-x64 linux-x64; do
            echo "$document-$target.json"
        done
    done
    echo SHA256SUMS
}

# Checks that the GitHub release for version $1 in repository $2 has exactly
# the contract's assets.
check() {
    local version=$1 tag=v$1 repository=$2 assets expected
    assets=$(gh release view "$tag" --repo "$repository" --json assets --jq '.assets[].name' | LC_ALL=C sort)
    expected=$(list "$version" | LC_ALL=C sort)
    [ "$assets" = "$expected" ] || fail "$tag does not have exactly the 23 release assets"
    echo "release-assets: $tag has exactly the 23 release assets"
}

main() {
    local mode=${1:-} version=${2:-}
    [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "usage: release-assets.sh list|check <version> [repository]"
    case $mode in
    list) list "$version" ;;
    check) check "$version" "${3:-ensemblr-hq/ensemblr}" ;;
    *) fail "usage: release-assets.sh list|check <version> [repository]" ;;
    esac
}

main "$@"
