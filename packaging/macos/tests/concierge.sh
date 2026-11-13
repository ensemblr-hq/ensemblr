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

echo "concierge macOS packaging: contract passed"
