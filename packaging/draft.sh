#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
assets="$root/packaging/release-assets.sh"
dry_run=${RELEASE_DRY_RUN:-0}
repository=${GITHUB_REPOSITORY:-ensemblr-hq/ensemblr}

# Exits with a diagnostic made from its arguments.
fail() {
    echo "draft: $*" >&2
    exit 1
}

# Prints the names of artifacts that need signatures for version $1.
signature_assets() {
    "$assets" list "$1" | sed -n 's/\.minisig$//p'
}

# Copies version $1's payloads from their platform artifact dirs under $2
# into $3. Only the contract's ten payloads can cross into the release.
stage() {
    local version=$1 incoming=$2 dist=$3 name names source
    names=$("$assets" list "$version")
    mkdir -p "$dist"
    while IFS= read -r name; do
        case $name in
        *-arm64.dmg | *-darwin-arm64.zip) source=mac-arm64 ;;
        *-x64.dmg | *-darwin-x64.zip) source=mac-x64 ;;
        *-x86_64.AppImage) source=linux ;;
        *) continue ;;
        esac
        cp "$incoming/$source/$name" "$dist/$name"
    done <<<"$names"
}

# Signs the update assets for version $1 in $2, writing the dry-run
# public key beside them when needed. The private key stays in a scratch dir.
sign() (
    local version=$1 dir=$2 scratch key name names
    names=$(signature_assets "$version")
    while IFS= read -r name; do
        [ -f "$dir/$name" ] || fail "missing $dir/$name"
    done <<<"$names"
    scratch=$(mktemp -d)
    trap 'find "$scratch" -depth -delete' EXIT
    key="$scratch/minisign.key"
    if [ "$dry_run" = 1 ]; then
        minisign -G -W -p "$scratch/minisign.pub" -s "$key" >/dev/null
        tail -n 1 "$scratch/minisign.pub" >"$dir/minisign.pub"
    else
        [ -n "${MINISIGN_SECRET_KEY_B64:-}" ] || fail "MINISIGN_SECRET_KEY_B64 isn't set"
        (umask 077 && printf '%s' "$MINISIGN_SECRET_KEY_B64" | base64 --decode >"$key")
        unset MINISIGN_SECRET_KEY_B64
    fi
    while IFS= read -r name; do
        minisign -S -s "$key" -m "$dir/$name" -x "$dir/$name.minisig" >/dev/null
        echo "draft: signed $name"
    done <<<"$names"
)

# For version $2, checks the six feed docs in $3. In write mode ($1), first
# generates them with the feed writer at $4 and the notes at $5.
feeds() {
    local mode=$1 version=$2 dir=$3 writer=${4:-} notes=${5:-}
    local app name prefix target platform arch doc asset url
    for app in ensemblr concierge; do
        case $app in
        ensemblr) name=Ensemblr; prefix=update ;;
        concierge) name=EnsemblrConcierge; prefix=concierge-update ;;
        esac
        for target in darwin-arm64 darwin-x64 linux-x64; do
            platform=${target%-*}
            arch=${target#*-}
            doc="$prefix-$target.json"
            case $platform in
            darwin) asset="$name-$version-darwin-$arch.zip" ;;
            linux) asset="$name-$version-x86_64.AppImage" ;;
            esac
            if [ "$mode" = write ]; then
                "$writer" --app "$app" --version "$version" --platform "$platform" --arch "$arch" \
                    --notes-file "$notes" >"$dir/$doc"
            fi
            url="https://github.com/ensemblr-hq/ensemblr/releases/download/v$version/$asset"
            jq -es --arg url "$url" --arg version "$version" '
                length == 1 and (.[0] |
                    (keys_unsorted == ["url", "name", "notes", "pub_date"]) and
                    (.name == $version) and (.url == $url) and
                    (.notes | type == "string") and (.pub_date | type == "string"))
            ' "$dir/$doc" >/dev/null || fail "$doc must describe $url"
        done
    done
}

# Writes SHA256SUMS over the files in $1, excluding the manifest itself.
checksums() (
    cd "$1"
    local files=() file
    for file in *; do
        if [ "$file" != SHA256SUMS ]; then files+=("$file"); fi
    done
    LC_ALL=C sha256sum -- "${files[@]}" > SHA256SUMS
)

# Checks the exact asset set, all hashes and feeds, and every signature
# against the updater verifier at $3. $4 is a dry-run public key file, if any.
verify() (
    local version=$1 dir=$2 verifier=$3 key_file=${4:-} expected listed file options=()
    expected=$("$assets" list "$version" | LC_ALL=C sort)
    cd "$dir"
    listed=$(LC_ALL=C ls -A1)
    [ "$listed" = "$expected" ] || fail "$dir does not hold exactly the 23 release assets"
    if LC_ALL=C grep -Eqv '^[0-9a-f]{64}  [A-Za-z0-9._-]+$' SHA256SUMS; then
        fail "SHA256SUMS contains an invalid entry"
    fi
    listed=$(cut -c 67- SHA256SUMS | LC_ALL=C sort)
    [ "$listed" = "$(sed '/^SHA256SUMS$/d' <<<"$expected")" ] ||
        fail "SHA256SUMS must name every asset except itself exactly once"
    sha256sum --check --strict SHA256SUMS
    feeds check "$version" .
    if [ "$dry_run" = 1 ]; then
        options=(--public-key "$(cat "${key_file:?dry-run public key file}")")
    fi
    while IFS= read -r file; do
        case $file in
        *.json) "$verifier" feed "$file" ;;
        *.minisig) "$verifier" signature "${file%.minisig}" "$file" "${file%.minisig}" ${options[@]+"${options[@]}"} ;;
        esac
    done <<<"$expected"
)

# Creates the draft for $1 from directory $2 and notes $3, pinned to build
# commit $4. Leaves a complete draft intact and replaces an incomplete one.
create() {
    local version=$1 dir=$2 notes=$3 sha=$4 tag=v$1 name existing names files=()
    local remote id uploaded missing current
    [ "$dry_run" != 1 ] || fail "a dry run makes no release"
    "$assets" notes "$notes"
    names=$("$assets" list "$version" | LC_ALL=C sort)
    while IFS= read -r name; do
        [ -f "$dir/$name" ] || fail "missing $dir/$name"
        if [ "$name" = SHA256SUMS ]; then
            files+=("$dir/$name#SHA256SUMS (built from $sha)")
        else
            files+=("$dir/$name")
        fi
    done <<<"$names"
    remote=$("$assets" tag-commit "$tag")
    [ "$remote" = "$sha" ] || fail "$tag points to $remote, but the workflow built $sha"
    existing=$("$assets" find "$tag" "$repository")
    if [ "$existing" != null ]; then
        jq -e '.draft' <<<"$existing" >/dev/null || fail "$tag is already published"
        uploaded=$("$assets" uploaded <<<"$existing" | LC_ALL=C sort)
        missing=$(LC_ALL=C comm -23 <(printf '%s\n' "$names") <(printf '%s\n' "$uploaded"))
        if [ -z "$missing" ]; then
            if [ "$uploaded" != "$names" ] ||
                ! jq -e --arg label "SHA256SUMS (built from $sha)" '
                    (.assets | length) == 23 and any(.assets[]; .name == "SHA256SUMS" and .label == $label)
                ' <<<"$existing" >/dev/null; then
                fail "$tag has a complete draft with unexpected assets or a different build commit"
            fi
            echo "draft: $tag already has a complete draft"
            return
        fi
        id=$(jq -er '.id' <<<"$existing")
        current=$(gh api "repos/$repository/releases/$id" | "$assets" snapshot)
        [ "$current" = "$existing" ] || fail "$tag changed while checking its draft"
        remote=$("$assets" tag-commit "$tag")
        [ "$remote" = "$sha" ] || fail "$tag moved during draft creation"
        gh api --method DELETE "repos/$repository/releases/$id"
    fi
    remote=$("$assets" tag-commit "$tag")
    [ "$remote" = "$sha" ] || fail "$tag moved during draft creation"
    gh release create "$tag" "${files[@]}" --repo "$repository" --draft --verify-tag \
        --title "Concierge and Ensemblr $version" --notes-file "$notes"
    current=$("$assets" find "$tag" "$repository")
    uploaded=$("$assets" uploaded <<<"$current" | LC_ALL=C sort)
    [ "$uploaded" = "$names" ] || fail "$tag does not have exactly the 23 release assets"
    jq -e --arg label "SHA256SUMS (built from $sha)" \
        '.draft and any(.assets[]; .name == "SHA256SUMS" and .label == $label)' <<<"$current" >/dev/null ||
        fail "$tag does not have the build commit on its draft checksum asset"
}

# Dispatches the subcommand and validates its required arguments.
main() {
    case ${1:-} in
    stage) stage "${2:?version}" "${3:?incoming directory}" "${4:?release directory}" ;;
    sign) sign "${2:?version}" "${3:?dir}" ;;
    feeds) feeds write "${2:?version}" "${3:?dir}" "${4:?feed writer}" "${5:?notes}" ;;
    checksums) checksums "${2:?dir}" ;;
    verify) verify "${2:?version}" "${3:?dir}" "${4:?verifier}" "${5:-}" ;;
    create) create "${2:?version}" "${3:?dir}" "${4:?notes}" "${5:?build commit}" ;;
    *) fail "usage: draft.sh stage|sign|feeds|checksums|verify|create ..." ;;
    esac
}

main "$@"
