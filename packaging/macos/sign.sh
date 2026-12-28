#!/usr/bin/env bash
# Signs target/macos/Concierge.app with the hardened runtime and no App
# Sandbox (ADR 0010, 0067): the programs inside first, then the app. The Share
# extension is the one part that runs in the App Sandbox (ADR 0292).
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

# shellcheck source=packaging/macos/signing.sh
source "$root/packaging/macos/signing.sh"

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

# Signs the programs inside the app, then the app, whose signature covers
# concierge-app and seals the rest. An ad hoc signature has no certificate to
# timestamp. The daemon and the app may send Apple Events, so they take the
# entitlements (ADR 0182); the Share extension takes its own, and its
# CFBundleIdentifier. Exits 1 when signing or a check fails.
main() {
    [ -d "$app" ] || fail "there is no $app; run packaging/macos/bundle.sh first"
    local options=(--force --options runtime --sign "$identity")
    if [ "$identity" = - ]; then
        options+=(--timestamp=none)
    else
        options+=(--timestamp)
    fi
    if [ -n "${CONCIERGE_SIGN_KEYCHAIN:-}" ]; then
        options+=(--keychain "$CONCIERGE_SIGN_KEYCHAIN")
    fi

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
    codesign "${options[@]}" --entitlements "$root/packaging/macos/share/share.entitlements" \
        "$app/Contents/PlugIns/ConciergeShare.appex"
    codesign "${options[@]}" "${entitlements[@]}" "$app"

    codesign --verify --deep --strict --verbose=2 "$app"
    codesign --display --verbose=2 "$app" 2>&1 | grep -E '^(Identifier|Authority|TeamIdentifier|Runtime Version|Signature)='
    if [ "$identity" = - ]; then
        echo "sign: signed $app ad hoc"
    else
        check_team "$app"
        echo "sign: signed $app; notarize it next"
    fi
}

main "$@"
