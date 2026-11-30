#!/usr/bin/env bash
# The assets a release carries, as a contract (ADR 0221). The updater (ADR 0220)
# and Ensemblr 0.2 depend on these names. The contract has 23 assets.
#
#   packaging/release-assets.sh list <version>
#       prints every asset name, one per line
# The other subcommands share release lookups and validation across the
# workflow, the local release gate and publication.
set -euo pipefail

# Prints its arguments to stderr and exits with status 1.
fail() {
    echo "release-assets: $*" >&2
    exit 1
}

# Prints the asset names for a version.
list() {
    local version=$1 name arch document target
    for name in Ensemblr EnsemblrConcierge; do
        echo "$name-$version-x86_64.AppImage"
        echo "$name-$version-x86_64.AppImage.minisig"
    done
    for name in Ensemblr EnsemblrConcierge; do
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

# Prints the release for tag $1 in repository $2, or null if absent.
find_release() {
    local pages
    pages=$(gh api "repos/$2/releases" --paginate --slurp) || fail "could not list GitHub releases"
    [ -n "$pages" ] || fail "GitHub returned no release list"
    jq -ce --arg tag "$1" '
        if type != "array" or length == 0 or any(.[]; type != "array")
        then error("invalid release list") else . end
        | [ .[][] | select(.tag_name == $tag) ]
        | if length > 1 then error("multiple releases for " + $tag) else .[0] // "absent" end
    ' <<<"$pages" | snapshot
}

# Normalizes the release on stdin for identity, state and asset comparisons.
snapshot() {
    jq -cS 'if . == "absent" then null
        elif (.id | type) != "number" or (.tag_name | type) != "string"
            or (.draft | type) != "boolean" or (.prerelease | type) != "boolean"
            or (.assets | type) != "array" then error("invalid release response")
        else
        {id, tag_name, draft, prerelease, assets: (.assets | map({id, name, label, state}) | sort_by(.id))}
    end'
}

# Prints the uploaded asset names for the release on stdin.
uploaded() {
    jq -r '.assets[] | select(.state == "uploaded") | .name'
}

# Requires Ensemblr's file to be the first of each kind for version $1, in the
# order GitHub lists the assets of the release on stdin. Ensemblr 0.2's
# installer takes the first AppImage it finds, and the website's downloads take
# the first match for each platform.
check_order() {
    local version=$1 names kind first
    names=$(jq -er '.assets[].name') || fail "could not read the release's assets"
    for kind in x86_64.AppImage arm64.dmg x64.dmg darwin-arm64.zip darwin-x64.zip; do
        first=$(grep -m 1 -- "-${kind//./\\.}\$" <<<"$names") || fail "the release has no $kind"
        [ "$first" = "Ensemblr-$version-$kind" ] ||
            fail "GitHub lists $first before Ensemblr-$version-$kind, and older installers take the first one"
    done
}

# Requires both origin URLs to point at the repository named by $1.
check_origin() {
    local repository=$1 fetch push url
    fetch=$(git remote get-url origin) || fail "could not read the origin fetch URL"
    push=$(git remote get-url --push --all origin) || fail "could not read the origin push URL"
    for url in "$fetch" "$push"; do
        case ${url%.git} in
        "https://github.com/$repository" | "git@github.com:$repository" | "ssh://git@github.com/$repository") ;;
        *) fail "origin must point to $repository for releases" ;;
        esac
    done
}

# Fetches origin/master and requires commit $1 to be in its history.
check_master() {
    local commit=$1
    git fetch --quiet --no-tags origin +refs/heads/master:refs/remotes/origin/master ||
        fail "could not fetch origin/master"
    git merge-base --is-ancestor "$commit" refs/remotes/origin/master ||
        fail "$commit is not on origin/master; merge first and sign off the commit on master"
}

# Reads tag $1 from origin and prints its peeled commit, failing on lookup errors.
tag_commit() {
    local ref="refs/tags/$1" refs sha
    refs=$(git ls-remote origin "$ref" "$ref^{}") || fail "could not look up $1 on origin"
    sha=$(awk -v ref="$ref" '$2 == ref { raw = $1 } $2 == ref "^{}" { peeled = $1 }
        END { if (raw != "") print (peeled == "" ? raw : peeled) }' <<<"$refs")
    [[ "$sha" =~ ^[0-9a-f]{40}$ ]] || fail "$1 has no readable tag on origin"
    printf '%s\n' "$sha"
}

# Fails if the notes at $1 cannot be read, are blank, or contain a placeholder line.
notes() {
    awk '/[^[:space:]]/ { text = 1 } /^[[:space:]]*Placeholder:/ { placeholder = 1 }
        END { exit !(text && !placeholder) }' "$1" ||
        fail "write complete release notes at $1"
}

# Dispatches the requested contract check, printing its result or failing.
main() {
    local mode=${1:-} version
    case $mode in
    list)
        version=${2:-}
        [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "expected an X.Y.Z release version"
        list "$version" ;;
    find) find_release "${2:?tag}" "${3:?repository}" ;;
    snapshot) snapshot ;;
    uploaded) uploaded ;;
    check-order) check_order "${2:?version}" ;;
    check-origin) check_origin "${2:?repository}" ;;
    check-master) check_master "${2:?commit}" ;;
    tag-commit) tag_commit "${2:?tag}" ;;
    notes) notes "${2:?release notes path}" ;;
    *) fail "usage: release-assets.sh list|find|snapshot|uploaded|check-order|check-origin|check-master|tag-commit|notes ..." ;;
    esac
}

main "$@"
