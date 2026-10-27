#!/usr/bin/env bash
# Packs a signed Ensemblr app and an Applications link into one DMG.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=packaging/macos/ensemblr/common.sh
source "$here/ensemblr/common.sh"
ensemblr_packaging_identity

identity=${APPLE_SIGNING_IDENTITY:--}
keychain=${ENSEMBLR_SIGN_KEYCHAIN:-${CONCIERGE_SIGN_KEYCHAIN:-}}
staging=""

fail() {
    echo "ensemblr-dmg: $*" >&2
    exit 1
}

cleanup() {
    if [ -n "$staging" ]; then
        rm -rf "$staging"
    fi
}

main() {
    [ $# -eq 0 ] || fail "usage: ensemblr-dmg.sh"
    [ "$(uname -s)" = Darwin ] || fail "DMG packaging runs on macOS only"
    [ -d "$ENSEMBLR_APP" ] || fail "there is no $ENSEMBLR_APP; run just ensemblr-bundle first"
    codesign --verify --deep --strict "$ENSEMBLR_APP" ||
        fail "$ENSEMBLR_APP is not signed; run just ensemblr-bundle again"
    ensemblr_packaging_require_app_staple

    local dmg=$ENSEMBLR_PACKAGING_OUT/$ENSEMBLR_ARTIFACT_BASE.dmg
    staging=$(mktemp -d)
    trap cleanup EXIT
    ditto "$ENSEMBLR_APP" "$staging/$ENSEMBLR_APP_NAME.app"
    ln -s /Applications "$staging/Applications"
    rm -f "$dmg"
    hdiutil create -volname "$ENSEMBLR_APP_NAME" -srcfolder "$staging" \
        -fs HFS+ -format UDZO "$dmg"

    if [ "$identity" != - ]; then
        local options=(--sign "$identity" --timestamp)
        if [ -n "$keychain" ]; then
            options+=(--keychain "$keychain")
        fi
        codesign "${options[@]}" "$dmg"
        codesign --verify --strict --verbose=2 "$dmg"
    fi
    hdiutil verify "$dmg"
    echo "ensemblr-dmg: built $dmg"
}

main "$@"
