#!/usr/bin/env bash
# Signs one Ensemblr bundle's helpers and app with the hardened runtime.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=packaging/macos/ensemblr/common.sh
source "$here/ensemblr/common.sh"
ensemblr_packaging_identity

identity=${APPLE_SIGNING_IDENTITY:--}
keychain=${ENSEMBLR_SIGN_KEYCHAIN:-${CONCIERGE_SIGN_KEYCHAIN:-}}

fail() {
    echo "ensemblr-sign: $*" >&2
    exit 1
}

# Prints the signing identifier for the named helper, or exits on an unknown name.
identifier() {
    case $1 in
    ensemblr-daemon) echo "$ENSEMBLR_APP_ID.daemon" ;;
    ensemblr-cli) echo "$ENSEMBLR_APP_ID.cli" ;;
    *) fail "no signing identifier for $1" ;;
    esac
}

check_team() {
    [ -n "${APPLE_TEAM_ID:-}" ] || return 0
    local program team
    for program in "$ENSEMBLR_APP" "$ENSEMBLR_APP"/Contents/MacOS/*; do
        team=$(codesign --display --verbose=2 "$program" 2>&1 | sed -n 's/^TeamIdentifier=//p')
        [ "$team" = "$APPLE_TEAM_ID" ] ||
            fail "$(basename "$program") is signed by team ${team:-none}, not $APPLE_TEAM_ID"
    done
}

# Signs and verifies the app and its helpers with the selected identity.
main() {
    [ $# -eq 0 ] || fail "usage: ensemblr-sign.sh"
    [ "$(uname -s)" = Darwin ] || fail "signing runs on macOS only"
    [ -d "$ENSEMBLR_APP" ] || fail "there is no $ENSEMBLR_APP; run just ensemblr-bundle first"
    local options=(--force --options runtime --sign "$identity")
    if [ "$identity" = - ]; then
        options+=(--timestamp=none)
    else
        options+=(--timestamp)
    fi
    if [ -n "$keychain" ]; then
        options+=(--keychain "$keychain")
    fi

    local program name
    for name in ensemblr-daemon ensemblr-cli; do
        program=$ENSEMBLR_APP/Contents/MacOS/$name
        codesign "${options[@]}" --identifier "$(identifier "$name")" "$program"
    done
    codesign "${options[@]}" --entitlements "$here/ensemblr/app.entitlements" "$ENSEMBLR_APP"
    codesign --verify --deep --strict --verbose=2 "$ENSEMBLR_APP"
    codesign --display --verbose=2 "$ENSEMBLR_APP" 2>&1 |
        grep -E '^(Identifier|Authority|TeamIdentifier|Runtime Version|Signature)='
    if [ "$identity" = - ]; then
        echo "ensemblr-sign: signed $ENSEMBLR_APP ad hoc"
    else
        check_team
        echo "ensemblr-sign: signed $ENSEMBLR_APP; notarize it next"
    fi
}

main "$@"
