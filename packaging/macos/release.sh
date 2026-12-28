#!/usr/bin/env bash
# The Mac half of a release (ADR 0221), run by `.github/workflows/release.yml`
# once for each architecture, arm64 and x64. It builds Concierge and Ensemblr's
# Release channel, signs each app with the Developer ID, notarizes and staples
# it, then leaves these in target/macos/:
#
#   EnsemblrConcierge-<version>-darwin-<arch>.zip  Ensemblr-<version>-darwin-<arch>.zip
#   EnsemblrConcierge-<version>-<arch>.dmg         Ensemblr-<version>-<arch>.dmg
#
# <arch> is arm64 or x64. x64 is cross-built on an Apple silicon runner.
#
#   release.sh build ARCH       builds both apps, unsigned: no secret is in reach
#   release.sh seal ARCH        signs, notarizes, packs and checks what `build` made
#
# The workflow gives the seal job a fresh VM and a clean checkout. It runs
# these scripts and Apple's signing tools, with no cargo build or app startup.
#   APPLE_CERT_P12       the Developer ID Application .p12, itself in base64
#   APPLE_CERT_PASSWORD  the password it was exported with
#   APPLE_API_KEY        the App Store Connect API key, the .p8 file's text
#   APPLE_API_KEY_ID     its key id
#   APPLE_API_ISSUER     its issuer id
#   APPLE_TEAM_ID        the Team ID every signature has to carry
# The .p12 goes into a keychain made for this run and the key into a file only
# `notarytool` reads; both are deleted when the script ends. `security import`
# takes the .p12's password on its command line: its only other way in is a
# GUI prompt. The runner is a fresh VM that runs nothing else.
#
# RELEASE_DRY_RUN=1 is the workflow's dry run (a `ci/release-dry-run/**`
# branch): no secret, so it signs ad hoc, doesn't notarize, and skips the checks
# only a Developer ID and a ticket can pass.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
here="$root/packaging/macos"
out="$root/target/macos"
dry_run=${RELEASE_DRY_RUN:-0}
# Removed on exit: the keychain and the key file.
scratch=""
keychain=""

# The oldest macOS either app may need (ADR 0219). GitHub no longer has a macOS
# 14 runner, so the release proves it from the binaries themselves.
minimum_macos=14.0

# The designated requirement of the installed 0.3 app, which codesign derives
# from the bundle id and the Developer ID team. The updater in 0.3 installs a
# new bundle only when it satisfies the running app's (ADR 0220, ADR 0295).
installed_requirement='identifier "dev.ensemblr.app" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] and certificate leaf[field.1.2.840.113635.100.6.1.13] and certificate leaf[subject.OU] = MSU5X4VMMP'

# shellcheck source=packaging/macos/signing.sh
source "$here/signing.sh"

fail() {
    echo "release (macOS): $*" >&2
    exit 1
}

# Deletes the key file and the keychain, which `unlock` made. Fails when
# either won't go, keeping the keychain's name so `cleanup` tries again: a
# secret is still reachable. Each step checks itself,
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

# Refuses to go on without the secrets, naming each one that is missing.
require_secrets() {
    local name missing=""
    for name in APPLE_CERT_P12 APPLE_CERT_PASSWORD APPLE_API_KEY APPLE_API_KEY_ID APPLE_API_ISSUER APPLE_TEAM_ID; do
        [ -n "${!name:-}" ] || missing="$missing $name"
    done
    [ -z "$missing" ] || fail "missing$missing"
}

# Imports the .p12 into a keychain of this run's own and names the Developer ID
# in it, then drops the certificate and its password from the environment.
use_certificate() {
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
    unset APPLE_CERT_P12 APPLE_CERT_PASSWORD
    security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" >/dev/null
    # codesign finds the certificate's chain through the search list, so the
    # keychain joins it; `cleanup` deletes it, which takes it off again.
    local search=() line
    while IFS= read -r line; do
        line=${line#*\"}
        search+=("${line%\"*}")
    done < <(security list-keychains -d user)
    security list-keychains -d user -s "$keychain" ${search[@]+"${search[@]}"}
    APPLE_SIGNING_IDENTITY=$(security find-identity -v -p codesigning "$keychain" |
        awk '/"Developer ID Application: / { print $2; exit }')
    [ -n "$APPLE_SIGNING_IDENTITY" ] || fail "APPLE_CERT_P12 holds no Developer ID Application certificate"
    CONCIERGE_SIGN_KEYCHAIN=$keychain
    export CONCIERGE_SIGN_KEYCHAIN
}

# Makes what signing and notarizing need: the certificate in reach and the
# key as the .p8 file notarytool reads, both named in exported variables.
unlock() {
    require_secrets
    use_certificate
    (umask 077 && printf '%s\n' "$APPLE_API_KEY" >"$scratch/notary.p8")
    unset APPLE_API_KEY
    APPLE_API_KEY_PATH="$scratch/notary.p8"
    export APPLE_SIGNING_IDENTITY APPLE_TEAM_ID APPLE_API_KEY_PATH APPLE_API_KEY_ID APPLE_API_ISSUER
}

# Names the architecture for both apps' scripts, and pins Ensemblr's Release
# channel: dev builds are never released.
select_arch() {
    case ${1:-} in
    arm64 | x64) ;;
    *) fail "the architecture is arm64 or x64, not '${1:-}'" ;;
    esac
    export ENSEMBLR_BUILD_CHANNEL=release CONCIERGE_MAC_ARCH=$1 ENSEMBLR_MAC_ARCH=$1
}

# Both apps, unsigned, for one architecture. Nothing here is unlocked.
build() {
    select_arch "${1:-}"
    "$here/bundle.sh"
    "$here/ensemblr-bundle.sh"
}

# Signs Concierge and Ensemblr, and unless this is a dry run, notarizes and
# staples each app before its zip and its DMG are made from it, then notarizes
# and staples each DMG.
seal() {
    select_arch "${1:-}"
    "$here/sign.sh"
    "$here/ensemblr-sign.sh"
    if [ "$dry_run" != 1 ]; then
        "$here/notarize.sh" "$out/Concierge.app"
        "$here/ensemblr-notarize.sh" "$out/Ensemblr.app"
    fi
    "$here/zip.sh"
    "$here/ensemblr-zip.sh"
    "$here/dmg.sh"
    "$here/ensemblr-dmg.sh"
    if [ "$dry_run" != 1 ]; then
        local dmg version
        version=$("$root/packaging/version.sh")
        for dmg in "$out/EnsemblrConcierge-$version-$1.dmg" "$out/Ensemblr-$version-$1.dmg"; do
            "$here/notarize.sh" "$dmg"
        done
    fi
}

# True when version $1 is no newer than $2.
version_at_most() {
    [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" = "$2" ]
}

# Fails when a program of the app at $1 is built for anything but $2.
check_architecture() {
    local app=$1 want=$2 program archs
    while IFS= read -r program; do
        archs=$(lipo -archs "$program")
        [ "$archs" = "$want" ] || fail "$program is $archs, not $want"
    done < <(programs "$app")
}

# Fails when a program of the app at $1, built for $2, or an Info.plist asks
# for a newer macOS than the minimum.
check_minimum() {
    local app=$1 want=$2 program bundle minos
    while IFS= read -r program; do
        minos=$(vtool -arch "$want" -show-build "$program" | awk '$1 == "minos" { print $2; exit }')
        [ -n "$minos" ] || fail "vtool found no minimum macOS in $program"
        version_at_most "$minos" "$minimum_macos" ||
            fail "$program needs macOS $minos, and the minimum is $minimum_macos"
    done < <(programs "$app")
    for bundle in "$app" "$app"/Contents/PlugIns/*.appex; do
        [ -d "$bundle" ] || continue
        minos=$(plutil -extract LSMinimumSystemVersion raw -o - "$bundle/Contents/Info.plist")
        version_at_most "$minos" "$minimum_macos" ||
            fail "$bundle's LSMinimumSystemVersion is $minos, and the minimum is $minimum_macos"
    done
}

# Fails when the Share extension in Concierge at $1 is missing, or wouldn't run
# in the App Sandbox with the hardened runtime: macOS starts no other.
check_extension() {
    local extension="$1/Contents/PlugIns/ConciergeShare.appex" signature
    [ -d "$extension" ] || fail "$1 has no Share extension"
    signature=$(codesign --display --verbose=2 --entitlements - --xml "$extension" 2>&1) ||
        fail "codesign can't read $extension"
    grep -qF '<key>com.apple.security.app-sandbox</key><true/>' <<<"$signature" ||
        fail "$extension isn't signed for the App Sandbox"
    grep -q '^CodeDirectory .*flags=.*runtime' <<<"$signature" ||
        fail "$extension isn't signed with the hardened runtime"
}

# Checks one unpacked app: every program in it is the architecture asked for
# and needs no newer macOS than the minimum, and its signature holds. With a
# Developer ID it also needs a ticket and Gatekeeper's yes.
# Arguments: $1 is the app bundle, $2 is arm64 or x64. Prints the verified
# architecture on success; returns zero or exits nonzero on any failed check.
verify_app() {
    local app=$1 arch=$2 want id expected_id executable
    case $arch in
    arm64) want=arm64 ;;
    x64) want=x86_64 ;;
    esac
    check_architecture "$app" "$want"
    case ${app##*/} in
    Concierge.app)
        expected_id=dev.ensemblr.concierge
        check_extension "$app"
        ;;
    Ensemblr.app)
        expected_id=dev.ensemblr.app
        executable=$(plutil -extract CFBundleExecutable raw -o - "$app/Contents/Info.plist")
        [ "$executable" = Ensemblr ] || fail "the bundle executable must be Ensemblr"
        ;;
    *) fail "unexpected app bundle $app" ;;
    esac
    id=$(plutil -extract CFBundleIdentifier raw -o - "$app/Contents/Info.plist")
    [ "$id" = "$expected_id" ] || fail "$app has bundle id $id, expected $expected_id"
    check_minimum "$app" "$want"
    codesign --verify --deep --strict --verbose=2 "$app"
    if [ "$dry_run" != 1 ]; then
        xcrun stapler validate "$app"
        spctl -a -t exec -vv "$app"
    fi
    echo "release (macOS): $app is $want and passes"
}

# Verifies both update zips and DMGs for architecture $1, including their
# signatures and notarization when required.
verify_artifacts() {
    local arch=$1 version name asset app staging
    version=$("$root/packaging/version.sh")
    staging="$scratch/verify"
    for name in Concierge Ensemblr; do
        asset=$name
        if [ "$name" = Concierge ]; then asset=EnsemblrConcierge; fi
        rm -rf "$staging"
        mkdir -p "$staging"
        ditto -x -k "$out/$asset-$version-darwin-$arch.zip" "$staging"
        [ -d "$staging/$name.app" ] || fail "$asset-$version-darwin-$arch.zip has no $name.app at its top"
        verify_app "$staging/$name.app" "$arch"
        verify_app "$out/$name.app" "$arch"
        if [ "$dry_run" != 1 ]; then
            codesign --verify --strict --verbose=2 "$out/$asset-$version-$arch.dmg"
            xcrun stapler validate "$out/$asset-$version-$arch.dmg"
            spctl -a -t open --context context:primary-signature -vv "$out/$asset-$version-$arch.dmg"
        fi
    done
    if [ "$dry_run" != 1 ]; then
        app="$out/Ensemblr.app"
        codesign --verify -R="$installed_requirement" "$app" ||
            fail "Ensemblr.app doesn't satisfy the installed app's designated requirement"
        echo "release (macOS): Ensemblr.app satisfies the installed app's designated requirement"
    fi
    rm -rf "$staging"
}

# Runs the build or seal mode in $1 for architecture $2.
main() {
    local mode=${1:-} arch=${2:-}
    [ "$(uname -s)" = Darwin ] || fail "this half of the release runs on macOS"
    case $mode in
    build | seal) ;;
    *) fail "usage: release.sh build ARCH | seal ARCH" ;;
    esac
    if [ "$mode" = build ]; then
        build "$arch"
        return 0
    fi
    scratch=$(mktemp -d)
    trap cleanup EXIT
    if [ "$dry_run" != 1 ]; then
        unlock
    fi
    seal "$arch"
    verify_artifacts "$arch"
    lock || fail "the signing keychain is still unlocked"
}

main "$@"
