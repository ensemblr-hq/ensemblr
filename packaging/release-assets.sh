#!/usr/bin/env bash
# The assets a release carries, as a contract (ADR 0221). The updater (ADR 0220)
# and Ensemblr 0.2 depend on these names: 0.2 reads the three `update-*.json`
# documents and takes the first asset that ends in `.appimage`, so Ensemblr's
# AppImage comes first and the release uploads in this order.
#
#   packaging/release-assets.sh list <version>
#       prints every asset name, one per line, in upload order
#   packaging/release-assets.sh check <version>
#       reads v<version>'s release, a draft or published, from GitHub and fails
#       unless it has every asset, with Ensemblr's AppImage first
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

# Fails unless the release has every asset of the contract, and its first
# `.appimage` asset is Ensemblr's.
check() {
    local version=$1 tag=v$1 assets missing first
    assets=$(gh api "repos/{owner}/{repo}/releases" --paginate \
        --jq ".[] | select(.tag_name == \"$tag\") | .assets | sort_by(.id) | .[].name")
    [ -n "$assets" ] || fail "$tag has no release, or it has no assets"
    missing=$(comm -23 <(list "$version" | sort) <(sort <<<"$assets"))
    [ -z "$missing" ] || fail "$tag lacks: $(tr '\n' ' ' <<<"$missing")"
    first=$(grep -i '\.appimage$' <<<"$assets" | head -n 1)
    [ "$first" = "Ensemblr-$version-x86_64.AppImage" ] ||
        fail "the first .appimage asset of $tag is $first, not Ensemblr's"
    echo "release-assets: $tag has all $(list "$version" | wc -l | tr -d ' ') assets"
}

main() {
    local mode=${1:-} version=${2:-}
    [ -n "$version" ] || fail "usage: release-assets.sh list|check <version>"
    case $mode in
    list) list "$version" ;;
    check) check "$version" ;;
    *) fail "usage: release-assets.sh list|check <version>" ;;
    esac
}

main "$@"
