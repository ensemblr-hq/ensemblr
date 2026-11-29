#!/usr/bin/env bash
# Builds the complete local or Developer ID artifact set for one architecture.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=packaging/macos/ensemblr/common.sh
source "$here/ensemblr/common.sh"
ensemblr_packaging_identity

dmg=$ENSEMBLR_PACKAGING_OUT/$ENSEMBLR_ARTIFACT_BASE.dmg
archive=$ENSEMBLR_PACKAGING_OUT/$ENSEMBLR_ARTIFACT_NAME-$ENSEMBLR_VERSION-darwin-$ENSEMBLR_ARTIFACT_ARCH.zip
developer_id=false
complete=false

fail() {
    echo "ensemblr-artifacts: $*" >&2
    exit 1
}

cleanup_incomplete_release() {
    if [ "$developer_id" = true ] && [ "$complete" = false ]; then
        rm -f "$dmg" "$archive"
        rm -rf "$ENSEMBLR_APP"
    fi
}

main() {
    [ $# -eq 0 ] || fail "usage: ensemblr-artifacts.sh"
    [ "$(uname -s)" = Darwin ] || fail "artifact packaging runs on macOS only"

    if ensemblr_packaging_uses_developer_id; then
        developer_id=true
        rm -f "$dmg" "$archive"
        trap cleanup_incomplete_release EXIT
    fi

    "$here/ensemblr-bundle.sh"
    "$here/ensemblr-sign.sh"
    if [ "$developer_id" = true ]; then
        "$here/ensemblr-notarize.sh" "$ENSEMBLR_APP"
        ensemblr_packaging_require_app_staple
    fi

    "$here/ensemblr-dmg.sh"
    if [ "$developer_id" = true ]; then
        "$here/ensemblr-notarize.sh" "$dmg"
    fi
    "$here/ensemblr-zip.sh"
    complete=true
    echo "ensemblr-artifacts: built $dmg and $archive"
}

main "$@"
