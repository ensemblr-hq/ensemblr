#!/usr/bin/env bash
# Notarizes FILE, Concierge.app or its DMG, staples the ticket to it and asks
# Gatekeeper whether it would open it (ADR 0067).
#
#   packaging/macos/notarize.sh target/macos/Concierge.app
#
# The release notarizes twice: the app, so the copy a user drags out of the
# DMG carries its own ticket, and then the DMG built from the stapled app.
#
# It signs in to Apple's notary service with an App Store Connect API key:
# APPLE_API_KEY_PATH is the path to its .p8 file, APPLE_API_KEY_ID its key id
# and APPLE_API_ISSUER its issuer id. On a developer's Mac,
# CONCIERGE_NOTARY_PROFILE can name a keychain profile that
# `xcrun notarytool store-credentials` saved instead.
set -euo pipefail

# Where the submission and its answer go, removed on exit.
scratch=""

fail() {
    echo "notarize: $*" >&2
    exit 1
}

main() {
    [ $# -eq 1 ] || fail "usage: notarize.sh Concierge.app|EnsemblrConcierge-<version>-<arch>.dmg"
    local file=${1%/} upload signin
    [ -e "$file" ] || fail "there is no $file"
    if [ -n "${CONCIERGE_NOTARY_PROFILE:-}" ]; then
        signin=(--keychain-profile "$CONCIERGE_NOTARY_PROFILE")
    elif [ -n "${APPLE_API_KEY_PATH:-}" ]; then
        [ -f "$APPLE_API_KEY_PATH" ] || fail "APPLE_API_KEY_PATH names $APPLE_API_KEY_PATH, which isn't a file"
        [ -n "${APPLE_API_KEY_ID:-}" ] || fail "APPLE_API_KEY_ID isn't set"
        [ -n "${APPLE_API_ISSUER:-}" ] || fail "APPLE_API_ISSUER isn't set"
        signin=(--key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY_ID"
            --issuer "$APPLE_API_ISSUER")
    else
        fail "set APPLE_API_KEY_PATH with APPLE_API_KEY_ID and APPLE_API_ISSUER, or CONCIERGE_NOTARY_PROFILE"
    fi

    scratch=$(mktemp -d)
    trap 'rm -rf "$scratch"' EXIT
    case $file in
    *.app)
        # The notary service takes an app as a zip archive.
        upload="$scratch/$(basename "$file" .app).zip"
        ditto -c -k --keepParent "$file" "$upload"
        ;;
    *.dmg) upload=$file ;;
    *) fail "$file is neither an app nor a DMG" ;;
    esac

    xcrun notarytool submit "$upload" "${signin[@]}" --wait --output-format json \
        >"$scratch/submission.json"
    local id status
    id=$(plutil -extract id raw -o - "$scratch/submission.json")
    status=$(plutil -extract status raw -o - "$scratch/submission.json")
    if [ "$status" != Accepted ]; then
        xcrun notarytool log "$id" "${signin[@]}" >&2 || true
        fail "Apple's notary service answered $status for $file (submission $id)"
    fi
    echo "notarize: $file accepted (submission $id)"

    xcrun stapler staple "$file"
    xcrun stapler validate "$file"
    case $file in
    *.app) spctl --assess --type execute --verbose=2 "$file" ;;
    *.dmg) spctl --assess --type open --context context:primary-signature --verbose=2 "$file" ;;
    esac
}

main "$@"
