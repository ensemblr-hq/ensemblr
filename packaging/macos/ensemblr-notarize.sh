#!/usr/bin/env bash
# Uses the workspace's existing Apple notary credential interface for an
# Ensemblr app or DMG. ZIPs are made after the stapled app is notarized.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)

fail() {
    echo "ensemblr-notarize: $*" >&2
    exit 1
}

main() {
    [ $# -eq 1 ] || fail "usage: ensemblr-notarize.sh Ensemblr.app|Ensemblr-<version>-<arch>.dmg"
    local file=${1%/} name
    name=$(basename "$file")
    case $name in
    Ensemblr.app | "Ensemblr Canary.app" | "Ensemblr Next.app" | Ensemblr-*.dmg) ;;
    *) fail "$file is not an Ensemblr app or DMG" ;;
    esac
    "$here/notarize.sh" "$file"
}

main "$@"
