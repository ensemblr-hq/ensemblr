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

for script in bundle.sh sign.sh dmg.sh notarize.sh; do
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

# ADR 0067: both bundles refuse /nix/store in any load command, an rpath
# included, and fail when otool can't read a binary.
for script in bundle.sh ensemblr-bundle.sh; do
    grep -q 'commands=$(otool -l -arch all .*) || fail' "$macos/$script" ||
        fail "$script doesn't check every load command for /nix/store"
done

# ADR 0067: release.sh's `lock` fails while a secret is still reachable, the
# key file or the keychain, and keeps the keychain's name for `cleanup`.
eval "$(sed -n '/^lock() {/,/^}/p' "$macos/release.sh")"
lock_status() {
    local scratch keychain status=0
    scratch=$(mktemp -d)
    keychain="$scratch/signing.keychain-db"
    : >"$scratch/notary.p8"
    : >"$keychain"
    [ "$1" = writable ] || chmod 500 "$scratch"
    lock 2>/dev/null || status=$?
    chmod 700 "$scratch"
    rm -rf "$scratch"
    echo "$status ${keychain:+kept}"
}
security() { return 0; }
[ "$(lock_status read-only)" = "1 " ] || fail "lock succeeded with the key file still there"
security() { return 1; }
[ "$(lock_status writable)" = "1 kept" ] || fail "lock forgot a keychain it couldn't delete"
unset -f security

echo "concierge macOS packaging: contract passed"
