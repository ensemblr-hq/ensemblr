#!/usr/bin/env bash
# The Mac half of `just release` (ADR 0068): builds both apps, Concierge and
# Ensemblr's Release channel, signs each with the Developer ID, notarizes and
# staples it, then does the same for its DMG, leaving
# target/macos/Concierge-<version>-<arch>.dmg and
# target/macos/Ensemblr-<version>-<arch>.dmg, both for this Mac's own
# architecture. With --preflight it only checks that it could: that the
# certificate signs, the notary service takes the key, and Ensemblr's Release
# channel has what its build needs.
#
# packaging/release.sh runs it on the Mac over SSH and writes the secrets to
# its standard input, one per line as `NAME BASE64-OF-VALUE`, so they stay
# off its command line. The one exception is the .p12's password, which
# `security import -P` takes on its argv for the moment the import runs: its
# only other way in is a GUI prompt, which SSH can't show.
#   APPLE_CERT_P12       the Developer ID Application .p12, itself in base64
#   APPLE_CERT_PASSWORD  the password it was exported with
#   APPLE_API_KEY        the App Store Connect API key, the .p8 file's text
#   APPLE_API_KEY_ID     its key id
#   APPLE_API_ISSUER     its issuer id
#   APPLE_TEAM_ID        optional: the Team ID every signature has to carry
# With the .p12 it signs from a throwaway keychain. Without it, it uses the
# login keychain, which works in a Terminal on the Mac but not over SSH, where
# the login keychain stays locked. Nothing is unlocked and no key is on disk
# while cargo builds: the secrets stay in this shell, unexported, until it
# signs.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
here="$root/packaging/macos"
# Ensemblr releases one channel, for the architecture Concierge's DMG gets;
# dev builds are never released.
export ENSEMBLR_BUILD_CHANNEL=release ENSEMBLR_MAC_ARCH=native
# Removed on exit: the keychain and the key file.
scratch=""
keychain=""

fail() {
    echo "release (macOS): $*" >&2
    exit 1
}

# Deletes the key file and the keychain, which `unlock` made. Fails when
# either won't go, keeping the keychain's name so `cleanup` tries again: a
# secret is still reachable, so nothing may build. Each step checks itself,
# since `lock || fail` turns errexit off in here.
lock() {
    local status=0
    if [ -n "$scratch" ] && ! rm -f "$scratch/notary.p8"; then
        echo "release (macOS): couldn't delete $scratch/notary.p8" >&2
        status=1
    fi
    if [ -n "$keychain" ] && [ -f "$keychain" ]; then
        if security delete-keychain "$keychain"; then
            keychain=""
        else
            echo "release (macOS): couldn't delete the keychain $keychain" >&2
            status=1
        fi
    else
        keychain=""
    fi
    return "$status"
}

cleanup() {
    lock || true
    if [ -n "$scratch" ]; then
        rm -rf "$scratch"
    fi
}

# Reads the secrets from standard input into variables of the same names.
read_secrets() {
    local name value
    while read -r name value || [ -n "$name" ]; do
        case $name in
        APPLE_CERT_P12 | APPLE_CERT_PASSWORD | APPLE_API_KEY | APPLE_API_KEY_ID | APPLE_API_ISSUER | APPLE_TEAM_ID)
            printf -v "$name" '%s' "$(printf '%s' "$value" | base64 --decode)"
            ;;
        "") ;;
        *) fail "unexpected secret $name" ;;
        esac
    done
    local missing=""
    for name in APPLE_API_KEY APPLE_API_KEY_ID APPLE_API_ISSUER; do
        [ -n "${!name:-}" ] || missing="$missing $name"
    done
    [ -z "$missing" ] || fail "missing$missing"
}

# Imports the .p12 into a keychain of this run's own and names the
# Developer ID in it; without one, names the login keychain's.
use_certificate() {
    if [ -z "${APPLE_CERT_P12:-}" ]; then
        APPLE_SIGNING_IDENTITY="Developer ID Application"
        echo "release (macOS): no APPLE_CERT_P12; signing with the login keychain's Developer ID"
        return
    fi
    [ -n "${APPLE_CERT_PASSWORD:-}" ] || fail "APPLE_CERT_P12 needs APPLE_CERT_PASSWORD"
    local password
    keychain="$scratch/signing.keychain-db"
    password=$(openssl rand -base64 32)
    security create-keychain -p "$password" "$keychain"
    security set-keychain-settings -lut 21600 "$keychain"
    security unlock-keychain -p "$password" "$keychain"
    printf '%s' "$APPLE_CERT_P12" | base64 --decode >"$scratch/certificate.p12"
    security import "$scratch/certificate.p12" -k "$keychain" -P "$APPLE_CERT_PASSWORD" \
        -T /usr/bin/codesign >/dev/null
    rm "$scratch/certificate.p12"
    security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" >/dev/null
    # codesign finds the certificate's chain through the search list, so the
    # keychain joins it; `cleanup` deletes it, which takes it off again.
    local search=()
    while IFS= read -r line; do
        line=${line#*\"}
        search+=("${line%\"*}")
    done < <(security list-keychains -d user)
    security list-keychains -d user -s "$keychain" "${search[@]}"
    APPLE_SIGNING_IDENTITY=$(security find-identity -v -p codesigning "$keychain" |
        awk '/"Developer ID Application: / { print $2; exit }')
    [ -n "$APPLE_SIGNING_IDENTITY" ] || fail "APPLE_CERT_P12 holds no Developer ID Application certificate"
    CONCIERGE_SIGN_KEYCHAIN=$keychain
    export CONCIERGE_SIGN_KEYCHAIN
}

# Makes what signing and notarizing need: the certificate in reach and the
# key as the .p8 file notarytool reads, both named in exported variables.
unlock() {
    use_certificate
    (umask 077 && printf '%s\n' "$APPLE_API_KEY" >"$scratch/notary.p8")
    APPLE_API_KEY_PATH="$scratch/notary.p8"
    export APPLE_SIGNING_IDENTITY APPLE_TEAM_ID APPLE_API_KEY_PATH APPLE_API_KEY_ID APPLE_API_ISSUER
}

# Asks the notary service for its history and signs a copy of `true` the way
# sign.sh signs the app, so a bad key or certificate fails in seconds rather
# than after the build.
preflight() {
    xcrun notarytool history --key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY_ID" \
        --issuer "$APPLE_API_ISSUER" --output-format json >/dev/null ||
        fail "Apple's notary service refused the API key"
    echo "release (macOS): the notary service takes the API key"
    local probe="$scratch/probe" options=(--force --options runtime --timestamp)
    cp /usr/bin/true "$probe"
    if [ -n "${CONCIERGE_SIGN_KEYCHAIN:-}" ]; then
        options+=(--keychain "$CONCIERGE_SIGN_KEYCHAIN")
    fi
    if ! codesign "${options[@]}" --sign "$APPLE_SIGNING_IDENTITY" "$probe" 2>"$scratch/codesign.err"; then
        cat "$scratch/codesign.err" >&2
        if grep -q errSecInternalComponent "$scratch/codesign.err"; then
            fail "the login keychain is locked in this session; give release.sh APPLE_CERT_P12 and APPLE_CERT_PASSWORD"
        fi
        fail "the Developer ID didn't sign"
    fi
    local team
    team=$(codesign --display --verbose=2 "$probe" 2>&1 | sed -n 's/^TeamIdentifier=//p')
    if [ -n "${APPLE_TEAM_ID:-}" ] && [ "$team" != "$APPLE_TEAM_ID" ]; then
        fail "the certificate belongs to team $team, not $APPLE_TEAM_ID"
    fi
    echo "release (macOS): the Developer ID of team $team signs"
    codesign "${options[@]}" --entitlements "$here/ensemblr/app.entitlements" \
        --sign "$APPLE_SIGNING_IDENTITY" "$probe" ||
        fail "the Developer ID didn't sign with Ensemblr's entitlements"
    ensemblr_preflight
}

# Ensemblr's Release channel resolves, and the Mac has the tools and the Rust
# target its bundle needs, so a missing one fails before the build.
ensemblr_preflight() {
    local identity tool target
    identity=$("$here/ensemblr/common.sh" describe) ||
        fail "Ensemblr's Release channel doesn't resolve"
    grep -qx 'app_id=dev.ensemblr.ensemblr' <<<"$identity" ||
        fail "Ensemblr would build another channel than Release"
    for tool in cargo rustc plutil otool lipo hdiutil ditto; do
        command -v "$tool" >/dev/null || fail "no $tool; Ensemblr's bundle needs it"
    done
    xcrun --find actool >/dev/null 2>&1 || fail "no actool; Ensemblr's icon needs a full Xcode"
    target=$(sed -n 's/^rust_target=//p' <<<"$identity")
    [ -d "$(rustc --print target-libdir --target "$target")" ] ||
        fail "the pinned toolchain has no Rust target $target"
    echo "release (macOS): Ensemblr builds as $(sed -n 's/^artifact_base=//p' <<<"$identity")"
}

main() {
    local mode=${1:-build}
    case $mode in
    --preflight | build) ;;
    *) fail "usage: release.sh [--preflight]" ;;
    esac
    [ "$(uname -s)" = Darwin ] || fail "this half of the release runs on macOS"
    read_secrets
    scratch=$(mktemp -d)
    trap cleanup EXIT
    unlock
    preflight
    lock || fail "the signing keychain is still unlocked; nothing builds"
    [ "$mode" = build ] || return 0

    # Both apps build before anything is unlocked.
    "$here/bundle.sh"
    ENSEMBLR_GIT_COMMIT=${CONCIERGE_GIT_COMMIT:-} ENSEMBLR_BUILD_DATE=${CONCIERGE_BUILD_DATE:-} \
        "$here/ensemblr-bundle.sh"
    unlock
    "$here/sign.sh"
    "$here/notarize.sh" "$root/target/macos/Concierge.app"
    "$here/dmg.sh"
    local version dmg
    version=$("$root/packaging/version.sh")
    for dmg in "$root"/target/macos/Concierge-"$version"-*.dmg; do
        "$here/notarize.sh" "$dmg"
    done
    release_ensemblr
}

# Ensemblr's half of ensemblr-artifacts.sh, which can't be called whole: it
# builds, and here nothing builds while the keys are out. No ZIP: the release
# ships the DMG.
release_ensemblr() {
    # shellcheck source=packaging/macos/ensemblr/common.sh
    source "$here/ensemblr/common.sh"
    ensemblr_packaging_identity
    "$here/ensemblr-sign.sh"
    "$here/ensemblr-notarize.sh" "$ENSEMBLR_APP"
    ensemblr_packaging_require_app_staple
    "$here/ensemblr-dmg.sh"
    "$here/ensemblr-notarize.sh" "$ENSEMBLR_PACKAGING_OUT/$ENSEMBLR_ARTIFACT_BASE.dmg"
}

main "$@"
