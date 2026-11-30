#!/usr/bin/env bash
# Archives a signed, and for release already notarized, Ensemblr app.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=packaging/macos/ensemblr/common.sh
source "$here/ensemblr/common.sh"
ensemblr_packaging_identity

fail() {
    echo "ensemblr-zip: $*" >&2
    exit 1
}

main() {
    [ $# -eq 0 ] || fail "usage: ensemblr-zip.sh"
    [ "$(uname -s)" = Darwin ] || fail "ZIP packaging runs on macOS only"
    [ -d "$ENSEMBLR_APP" ] || fail "there is no $ENSEMBLR_APP; run just ensemblr-bundle first"
    codesign --verify --deep --strict "$ENSEMBLR_APP" ||
        fail "$ENSEMBLR_APP is not signed; run just ensemblr-bundle again"
    ensemblr_packaging_require_app_staple
    local archive=$ENSEMBLR_PACKAGING_OUT/$ENSEMBLR_ARTIFACT_NAME-$ENSEMBLR_VERSION-darwin-$ENSEMBLR_ARTIFACT_ARCH.zip
    rm -f "$archive"
    ditto -c -k --keepParent "$ENSEMBLR_APP" "$archive"
    /usr/bin/unzip -tq "$archive" >/dev/null
    echo "ensemblr-zip: built $archive"
}

main "$@"
