#!/usr/bin/env bash
# Signs target/macos/Concierge.app with the hardened runtime and no App
# Sandbox (ADR 0010, 0067): the programs inside first, then the app.
#
# APPLE_SIGNING_IDENTITY names the certificate, "Developer ID Application:
# Name (TEAMID)" or its SHA-1 hash, and CONCIERGE_SIGN_KEYCHAIN the keychain
# it is in when that isn't on the search list. With APPLE_TEAM_ID set too, a
# program signed by any other team fails the signing. Without an identity the
# app is signed ad hoc: it runs on this Mac, but macOS forgets the
# permissions it was granted with every rebuild.
#
# Every program keeps the same identifier from build to build. With the same
# Developer ID that keeps its designated requirement the same, which is what
# keeps Screen Recording and Accessibility granted across updates.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
app="$root/target/macos/Concierge.app"
identity=${APPLE_SIGNING_IDENTITY:--}

fail() {
    echo "sign: $*" >&2
    exit 1
}

# The identifier a program inside the app is signed under. The app itself
# takes CFBundleIdentifier, dev.ensemblr.concierge.
identifier() {
    case $1 in
    concierge-daemon) echo dev.ensemblr.concierge.daemon ;;
    concierge-sandbox-init) echo dev.ensemblr.concierge.sandbox-init ;;
    concierge-computer-use-mcp) echo dev.ensemblr.concierge.computer-use-mcp ;;
    concierge) echo dev.ensemblr.concierge.cli ;;
    *) fail "no identifier for $1" ;;
    esac
}

# Refuses a signature from any team but APPLE_TEAM_ID, when that is set: a
# Developer ID from another account would sign and notarize just as well.
check_team() {
    [ -n "${APPLE_TEAM_ID:-}" ] || return 0
    local program team
    for program in "$app" "$app"/Contents/MacOS/*; do
        team=$(codesign --display --verbose=2 "$program" 2>&1 | sed -n 's/^TeamIdentifier=//p')
        [ "$team" = "$APPLE_TEAM_ID" ] ||
            fail "$(basename "$program") is signed by team ${team:-none}, not $APPLE_TEAM_ID"
    done
}

main() {
    [ -d "$app" ] || fail "there is no $app; run packaging/macos/bundle.sh first"
    local options=(--force --options runtime --sign "$identity")
    if [ "$identity" = - ]; then
        # An ad hoc signature has no certificate to timestamp.
        options+=(--timestamp=none)
    else
        options+=(--timestamp)
    fi
    if [ -n "${CONCIERGE_SIGN_KEYCHAIN:-}" ]; then
        options+=(--keychain "$CONCIERGE_SIGN_KEYCHAIN")
    fi

    # The daemon and the app may send Apple Events (ADR 0182).
    local entitlements=(--entitlements "$root/packaging/macos/app.entitlements")
    local program name id
    for program in "$app"/Contents/MacOS/*; do
        name=$(basename "$program")
        [ "$name" = concierge-app ] && continue
        id=$(identifier "$name")
        if [ "$name" = concierge-daemon ]; then
            codesign "${options[@]}" "${entitlements[@]}" --identifier "$id" "$program"
        else
            codesign "${options[@]}" --identifier "$id" "$program"
        fi
    done
    # Signs concierge-app, the main executable, and seals the rest.
    codesign "${options[@]}" "${entitlements[@]}" "$app"

    codesign --verify --deep --strict --verbose=2 "$app"
    codesign --display --verbose=2 "$app" 2>&1 | grep -E '^(Identifier|Authority|TeamIdentifier|Runtime Version|Signature)='
    if [ "$identity" = - ]; then
        echo "sign: signed $app ad hoc"
    else
        check_team
        echo "sign: signed $app; notarize it next"
    fi
}

main "$@"
