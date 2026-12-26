#!/usr/bin/env bash
# Contract tests for Concierge's macOS bundle scripts. They read the scripts
# and plists, so they run on either platform without Xcode or codesign.
set -euo pipefail

root=$(cd "$(dirname "$0")/../../.." && pwd)
macos="$root/packaging/macos"

fail() {
    echo "concierge macOS packaging test: $*" >&2
    exit 1
}

for script in bundle.sh signing.sh sign.sh dmg.sh zip.sh notarize.sh release.sh; do
    bash -n "$macos/$script"
done

grep -q -- '--options runtime' "$macos/sign.sh" || fail "the hardened runtime is not enabled"

# ADR 0182: Tasks send Apple Events, which the hardened runtime refuses
# without the entitlement, and macOS never asks without the usage string.
grep -A1 'com.apple.security.automation.apple-events' "$macos/app.entitlements" | grep -q '<true/>' ||
    fail "the entitlements no longer allow Apple Events"
grep -q 'packaging/macos/app.entitlements' "$macos/sign.sh" ||
    fail "sign.sh doesn't sign with the entitlements"
grep -q 'concierge-daemon ]; then' "$macos/sign.sh" &&
    grep -q 'entitlements\[@\]}" --identifier' "$macos/sign.sh" ||
    fail "the daemon, which Tasks' Apple Events count against, isn't signed with the entitlements"
grep -q 'entitlements\[@\]}" "$app"' "$macos/sign.sh" ||
    fail "the app isn't signed with the entitlements"
grep -A1 'NSAppleEventsUsageDescription' "$macos/Info.plist" | grep -q '<string>.\+</string>' ||
    fail "the bundle doesn't say why it asks for Automation"
grep -A1 'NSHumanReadableCopyright' "$macos/Info.plist" |
    grep -q 'Philipp Soldunov. Licensed under the Apache License, Version 2.0.' ||
    fail "the bundle does not credit its author and license"

(
    eval "$(sed -n '/^build_binaries() {/,/^}/p' "$macos/bundle.sh")"
    packages=(concierge-app)
    target_arguments=()
    unset ENSEMBLR_BUILD_CHANNEL
    cargo() { [ "${ENSEMBLR_BUILD_CHANNEL:-}" = release ]; }
    build_binaries
) || fail "the local bundle does not compile with the Release channel"

# ADR 0067: each bundle's check_app refuses /nix/store in any load command,
# an rpath included, and fails when otool can't read a binary. It runs on a
# fake app whose binaries only exit, with otool and lipo stubbed.
fake_app=$(mktemp -d)
mkdir -p "$fake_app/Contents/MacOS"
for binary in concierge-app concierge-daemon concierge Ensemblr ensemblr-daemon ensemblr-cli; do
    printf '#!/bin/sh\n' >"$fake_app/Contents/MacOS/$binary"
    chmod +x "$fake_app/Contents/MacOS/$binary"
done
check_app_status() { # <script> <otool's exit status> <otool's output>
    local status=0
    (
        eval "$(sed -n '/^binaries=/p;/^check_app() {/,/^}/p' "$macos/$1")"
        fail() { exit 1; }
        otool() { printf '%s\n' "$load"; return "$otool_status"; }
        lipo() { echo arm64; }
        app=$fake_app ENSEMBLR_APP=$fake_app ENSEMBLR_RUST_TARGET=aarch64-apple-darwin
        otool_status=$2 load=$3
        check_app
    ) >/dev/null 2>&1 || status=$?
    echo "$status"
}
system='cmd LC_LOAD_DYLIB
         name /usr/lib/libSystem.B.dylib (offset 24)'
nix_rpath='cmd LC_RPATH
         path /nix/store/0000-libiconv/lib (offset 12)'
for script in bundle.sh ensemblr-bundle.sh; do
    [ "$(check_app_status "$script" 0 "$system")" = 0 ] ||
        fail "$script refuses a binary that loads only system libraries"
    [ "$(check_app_status "$script" 0 "$nix_rpath")" = 1 ] ||
        fail "$script accepts an rpath into /nix/store"
    [ "$(check_app_status "$script" 1 "")" = 1 ] ||
        fail "$script accepts a binary otool can't read"
done
rm -rf "$fake_app"

# ADR 0067: release.sh's `lock` fails while a secret is still reachable, the
# key file or the keychain, and keeps the keychain's name for `cleanup`.
eval "$(sed -n '/^lock() {/,/^}/p' "$macos/release.sh")"
lock_status() {
    local scratch keychain status=0 key_left=""
    scratch=$(mktemp -d)
    keychain="$scratch/signing.keychain-db"
    : >"$scratch/notary.p8"
    : >"$keychain"
    lock 2>/dev/null || status=$?
    if [ -e "$scratch/notary.p8" ]; then
        key_left=1
    fi
    command rm -rf "$scratch"
    echo "$status${key_left:+ key}${keychain:+ kept}"
}
# A failing rm is stubbed, not made with file modes: root unlinks anyway.
rm() { return 1; }
security() { return 0; }
[ "$(lock_status)" = "1 key" ] || fail "lock succeeded with the key file still there"
unset -f rm
security() { return 1; }
[ "$(lock_status)" = "1 kept" ] || fail "lock forgot a keychain it couldn't delete"
security() { return 0; }
[ "$(lock_status)" = "0" ] || fail "lock left a secret behind or failed with both gone"
unset -f security

echo "concierge macOS packaging: contract passed"
