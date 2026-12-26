#!/usr/bin/env bash
# Packs a signed Ensemblr app and an Applications link into one DMG.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=packaging/macos/ensemblr/common.sh
source "$here/ensemblr/common.sh"
ensemblr_packaging_identity
# shellcheck source=packaging/macos/signing.sh
source "$here/signing.sh"

identity=${APPLE_SIGNING_IDENTITY:--}
keychain=${ENSEMBLR_SIGN_KEYCHAIN:-${CONCIERGE_SIGN_KEYCHAIN:-}}
fail() {
    echo "ensemblr-dmg: $*" >&2
    exit 1
}

# Packs and signs the DMG of the stapled app. Takes no arguments and exits 1
# when the app can't be packed.
main() {
    [ $# -eq 0 ] || fail "usage: ensemblr-dmg.sh"
    [ "$(uname -s)" = Darwin ] || fail "DMG packaging runs on macOS only"
    [ -d "$ENSEMBLR_APP" ] || fail "there is no $ENSEMBLR_APP; run just ensemblr-bundle first"
    codesign --verify --deep --strict "$ENSEMBLR_APP" ||
        fail "$ENSEMBLR_APP is not signed; run just ensemblr-bundle again"
    ensemblr_packaging_require_app_staple

    local dmg=$ENSEMBLR_PACKAGING_OUT/$ENSEMBLR_ARTIFACT_BASE.dmg
    make_dmg "$ENSEMBLR_APP" "$ENSEMBLR_APP_NAME" "$keychain" "$dmg"
    echo "ensemblr-dmg: built $dmg"
}

main "$@"
