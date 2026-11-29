#!/usr/bin/env bash
# The release workflow's last job (ADR 0221): signs the update artifacts,
# writes the feed documents and the checksums, and leaves a draft release.
# Each step is a subcommand, so the workflow gives the minisign key to the one
# that signs and to nothing that runs cargo.
#
#   draft.sh sign <version> <dir>      minisign every zip and AppImage in <dir>
#   draft.sh feeds <version> <dir> <notes>   the six feed documents, with ensemblr-feed
#   draft.sh checksums <dir>           SHA256SUMS over everything but itself
#   draft.sh verify <version> <dir>    <dir> holds exactly the contract's assets
#   draft.sh create <version> <dir> <notes>  the draft, assets uploaded in contract order
#
# MINISIGN_SECRET_KEY_B64 is the base64 of the unencrypted secret key file.
# With RELEASE_DRY_RUN=1 (a `ci/release-dry-run/**` branch) `sign` makes a key
# of its own and `create` refuses, so the dry run exercises everything else.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
assets="$root/packaging/release-assets.sh"
dry_run=${RELEASE_DRY_RUN:-0}
repository=${GITHUB_REPOSITORY:-ensemblr-hq/ensemblr}
public_key=RWQalKgbDYp9fCHt7c5ZcZm4NMOLhRG6raaFvYcBIkcaPKCTtRUtD814
scratch=""

fail() {
    echo "draft: $*" >&2
    exit 1
}

cleanup() {
    if [ -n "$scratch" ]; then
        rm -rf "$scratch"
    fi
}

# True when the trusted comment of $1's signature has a `file:` field naming $1.
names_file() {
    local file=$1 field
    for field in $(sed -n 's/^trusted comment: //p' "$file.minisig"); do
        [ "$field" = "file:$(basename "$file")" ] && return 0
    done
    return 1
}

# Signs every zip and AppImage in $1 with minisign and checks each signature
# against the public key built into the apps. Each is signed under its final
# asset name with minisign's default trusted comment, whose `file:` the updater
# requires to equal the asset's name, so nothing may be renamed afterwards. The
# key file exists only while this runs.
sign() {
    local dir=$1 key verify file
    scratch=$(mktemp -d)
    trap cleanup EXIT
    key="$scratch/minisign.key"
    if [ "$dry_run" = 1 ]; then
        minisign -G -W -f -p "$scratch/minisign.pub" -s "$key" >/dev/null
        verify=(-p "$scratch/minisign.pub")
    else
        [ -n "${MINISIGN_SECRET_KEY_B64:-}" ] || fail "MINISIGN_SECRET_KEY_B64 isn't set"
        (umask 077 && printf '%s' "$MINISIGN_SECRET_KEY_B64" | base64 --decode >"$key")
        unset MINISIGN_SECRET_KEY_B64
        verify=(-P "$public_key")
    fi
    for file in "$dir"/*.zip "$dir"/*.AppImage; do
        [ -f "$file" ] || fail "no file matches $file"
        rm -f "$file.minisig"
        minisign -S -s "$key" -m "$file" -x "$file.minisig" >/dev/null
        minisign -V "${verify[@]}" -m "$file" -x "$file.minisig" >/dev/null ||
            fail "$file.minisig doesn't verify"
        names_file "$file" || fail "$file.minisig's trusted comment doesn't name $(basename "$file")"
        echo "draft: signed $(basename "$file")"
    done
}

# Writes one feed document and checks its shape: the four keys in order, the
# version, and a URL that names an asset of this release.
write_feed() {
    local app=$1 platform=$2 arch=$3 file=$4 version=$5 notes=$6 dir=$7 asset
    (cd "$root" && cargo run --locked --quiet -p ensemblr-update --bin ensemblr-feed -- \
        --app "$app" --version "$version" --platform "$platform" --arch "$arch" \
        --notes-file "$notes") >"$dir/$file"
    jq -e '(keys_unsorted == ["url", "name", "notes", "pub_date"]) and (.name == "'"$version"'")' \
        "$dir/$file" >/dev/null || fail "$file has the wrong shape"
    asset=$(jq -r '.url' "$dir/$file")
    [ "${asset%/*}" = "https://github.com/$repository/releases/download/v$version" ] ||
        fail "$file points at $asset, not an asset of v$version"
    [ -f "$dir/${asset##*/}" ] || fail "$file points at ${asset##*/}, which isn't in $dir"
    echo "draft: wrote $file for ${asset##*/}"
}

# Writes the six documents: Ensemblr's keep Ensemblr 0.2's names, Concierge's
# start with `concierge-`.
feeds() {
    local version=$1 dir=$2 notes=$3 target
    [ -f "$notes" ] || fail "there are no release notes at $notes"
    for target in darwin:arm64 darwin:x64 linux:x64; do
        write_feed ensemblr "${target%:*}" "${target#*:}" "update-${target%:*}-${target#*:}.json" \
            "$version" "$notes" "$dir"
        write_feed concierge "${target%:*}" "${target#*:}" "concierge-update-${target%:*}-${target#*:}.json" \
            "$version" "$notes" "$dir"
    done
}

# Writes SHA256SUMS over every file in $1 but itself.
checksums() {
    local dir=$1
    (
        cd "$dir"
        rm -f SHA256SUMS
        sha256sum -- * >SHA256SUMS.new
        mv SHA256SUMS.new SHA256SUMS
    )
}

# Fails when $1 lacks an asset of the contract or holds a file outside it.
verify() {
    local version=$1 dir=$2 missing extra
    missing=$(comm -23 <("$assets" list "$version" | sort) <(ls "$dir" | sort))
    [ -z "$missing" ] || fail "$dir lacks: $(tr '\n' ' ' <<<"$missing")"
    extra=$(comm -13 <("$assets" list "$version" | sort) <(ls "$dir" | sort))
    [ -z "$extra" ] || fail "$dir holds files outside the contract: $(tr '\n' ' ' <<<"$extra")"
    echo "draft: $dir holds exactly the contract's assets"
}

# Makes the draft release and uploads one asset at a time in contract order, so
# Ensemblr's AppImage gets the lowest id: the oldest Electron clients on Linux
# take the first `.appimage` asset. Then asks GitHub what the draft holds.
create() {
    local version=$1 dir=$2 notes=$3 tag=v$1 name
    [ "$dry_run" != 1 ] || fail "a dry run makes no draft"
    [ -f "$notes" ] || fail "there are no release notes at $notes"
    if [ -n "$(gh api "repos/$repository/releases" --paginate \
        --jq ".[] | select(.tag_name == \"$tag\") | .id")" ]; then
        fail "$tag already has a release; delete it and its tag, then tag again"
    fi
    gh release create "$tag" --repo "$repository" --draft --verify-tag \
        --title "Concierge and Ensemblr $version" --notes-file "$notes"
    while read -r name; do
        gh release upload "$tag" --repo "$repository" "$dir/$name"
    done < <("$assets" list "$version")
    "$assets" check "$version"
}

main() {
    case ${1:-} in
    sign) sign "${3:?usage: draft.sh sign <version> <dir>}" ;;
    feeds) feeds "${2:?version}" "${3:?dir}" "${4:?notes}" ;;
    checksums) checksums "${2:?usage: draft.sh checksums <dir>}" ;;
    verify) verify "${2:?version}" "${3:?dir}" ;;
    create) create "${2:?version}" "${3:?dir}" "${4:?notes}" ;;
    *) fail "usage: draft.sh sign|feeds|checksums|verify|create ..." ;;
    esac
}

main "$@"
