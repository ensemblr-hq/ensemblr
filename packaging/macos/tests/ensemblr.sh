#!/usr/bin/env bash
# Contract tests for Ensemblr's macOS artifact scripts. They run on either
# platform and exercise the public description command instead of invoking
# Xcode, codesign or the notary service.
set -euo pipefail

root=$(cd "$(dirname "$0")/../../.." && pwd)
common="$root/packaging/macos/ensemblr/common.sh"
fixtures="$root/packaging/macos/tests/fixtures"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT

fail() {
    echo "ensemblr macOS packaging test: $*" >&2
    exit 1
}

describe() {
    ENSEMBLR_BUILD_CHANNEL=$1 ENSEMBLR_MAC_ARCH=$2 "$common" describe
}

release=$(describe release arm64)
grep -qx 'app_name=Ensemblr' <<<"$release" || fail "release app name changed"
grep -qx 'app_id=dev.ensemblr.ensemblr' <<<"$release" || fail "release bundle id changed"
grep -qx 'agent_label=dev.ensemblr.ensemblr.daemon' <<<"$release" || fail "release agent label changed"
grep -qx 'rust_target=aarch64-apple-darwin' <<<"$release" || fail "arm64 target changed"
grep -qx 'artifact_arch=arm64' <<<"$release" || fail "arm64 artifact name changed"

release_x64=$(describe release x64)
grep -qx 'rust_target=x86_64-apple-darwin' <<<"$release_x64" || fail "x64 target changed"
grep -qx 'artifact_arch=x64' <<<"$release_x64" || fail "x64 artifact name changed"

# Ensemblr ships one channel, Release; Canary is gone.
if ENSEMBLR_BUILD_CHANNEL=canary ENSEMBLR_MAC_ARCH=arm64 "$common" describe >/dev/null 2>&1; then
    fail "the retired canary channel was accepted"
fi

dev=$(describe dev arm64)
grep -qx 'app_name=Ensemblr Next' <<<"$dev" || fail "development app name changed"
grep -qx 'app_id=dev.ensemblr.ensemblr-next' <<<"$dev" || fail "development bundle id changed"

if ENSEMBLR_BUILD_CHANNEL=other ENSEMBLR_MAC_ARCH=arm64 "$common" describe >/dev/null 2>&1; then
    fail "an unknown channel was accepted"
fi
if ENSEMBLR_BUILD_CHANNEL=release ENSEMBLR_MAC_ARCH=i386 "$common" describe >/dev/null 2>&1; then
    fail "an unknown architecture was accepted"
fi

mkdir -p "$scratch/bin" "$scratch/out/Ensemblr.app"
ln -s "$fixtures/codesign.sh" "$scratch/bin/codesign"
ln -s "$fixtures/xcrun-pass.sh" "$scratch/bin/xcrun"
stapler_log="$scratch/stapler.log"
APPLE_SIGNING_IDENTITY=- \
    ENSEMBLR_TEST_SIGNATURE=adhoc \
    ENSEMBLR_MAC_OUT="$scratch/out" \
    ENSEMBLR_STAPLER_LOG="$stapler_log" \
    PATH="$scratch/bin:$PATH" "$common" require-app-staple
[ ! -e "$stapler_log" ] || fail "ad-hoc packaging required a notarization staple"

if APPLE_SIGNING_IDENTITY='Developer ID Application: Ignored (IGNORED123)' \
    ENSEMBLR_TEST_SIGNATURE=adhoc \
    ENSEMBLR_MAC_OUT="$scratch/out" \
    PATH="$scratch/bin:$PATH" "$common" require-app-staple >/dev/null 2>&1; then
    fail "Developer ID packaging accepted an ad-hoc app"
fi

APPLE_SIGNING_IDENTITY=- \
    ENSEMBLR_TEST_SIGNATURE=developer-id \
    ENSEMBLR_MAC_OUT="$scratch/out" \
    ENSEMBLR_STAPLER_LOG="$stapler_log" \
    PATH="$scratch/bin:$PATH" "$common" require-app-staple
grep -qx "stapler validate $scratch/out/Ensemblr.app" "$stapler_log" ||
    fail "Developer ID packaging did not validate the app staple"

ln -sf "$fixtures/xcrun-fail.sh" "$scratch/bin/xcrun"
if APPLE_SIGNING_IDENTITY=- \
    ENSEMBLR_TEST_SIGNATURE=developer-id \
    ENSEMBLR_MAC_OUT="$scratch/out" \
    PATH="$scratch/bin:$PATH" "$common" require-app-staple >/dev/null 2>&1; then
    fail "Developer ID packaging accepted an unstapled app"
fi

scripts=(
    "$root/packaging/macos/ensemblr-bundle.sh"
    "$root/packaging/macos/ensemblr-sign.sh"
    "$root/packaging/macos/ensemblr-dmg.sh"
    "$root/packaging/macos/ensemblr-zip.sh"
    "$root/packaging/macos/ensemblr-notarize.sh"
    "$root/packaging/macos/ensemblr-artifacts.sh"
    "$root/packaging/macos/release.sh"
)
for script in "${scripts[@]}"; do
    bash -n "$script"
done

grep -q '<string>15.0</string>' "$root/packaging/macos/ensemblr/Info.plist.in" ||
    fail "the bundle no longer requires macOS 15"
if grep -qE 'EnvironmentVariables|Library/Logs|@log_variable@' \
    "$root/packaging/macos/ensemblr/daemon.plist.in"; then
    fail "the launch agent overrides the daemon's canonical log file"
fi
grep -q -- '--options runtime' "$root/packaging/macos/ensemblr-sign.sh" ||
    fail "the hardened runtime is not enabled"
grep -q 'NSMicrophoneUsageDescription' "$root/packaging/macos/ensemblr/Info.plist.in" ||
    fail "the bundle doesn't say why dictation asks for the microphone"
grep -q 'ensemblr/app.entitlements' "$root/packaging/macos/ensemblr-sign.sh" &&
    grep -q 'com.apple.security.device.audio-input' "$root/packaging/macos/ensemblr/app.entitlements" ||
    fail "the hardened runtime would refuse dictation's microphone"
grep -q '^ensemblr-bundle' "$root/justfile" || fail "just ensemblr-bundle is missing"
grep -q '^ensemblr-dmg' "$root/justfile" || fail "just ensemblr-dmg is missing"
grep -q '^ensemblr-zip' "$root/justfile" || fail "just ensemblr-zip is missing"
grep -q '^ensemblr-notarize' "$root/justfile" || fail "just ensemblr-notarize is missing"
grep -q 'ensemblr_packaging_require_app_staple' "$root/packaging/macos/ensemblr-dmg.sh" ||
    fail "DMG packaging does not require a staple for Developer ID apps"
grep -q 'ensemblr_packaging_require_app_staple' "$root/packaging/macos/ensemblr-zip.sh" ||
    fail "ZIP packaging does not require a staple for Developer ID apps"
grep -q 'ensemblr-notarize.sh.*ENSEMBLR_APP' "$root/packaging/macos/ensemblr-artifacts.sh" ||
    fail "artifact packaging does not notarize the Developer ID app"
grep -q 'ensemblr-notarize.sh.*dmg' "$root/packaging/macos/ensemblr-artifacts.sh" ||
    fail "artifact packaging does not notarize the Developer ID DMG"
grep -q 'rm -rf.*ENSEMBLR_APP' "$root/packaging/macos/ensemblr-artifacts.sh" ||
    fail "an incomplete Developer ID aggregate can leave an app output"

# The release workflow builds Ensemblr's Release channel for both architectures
# beside Concierge's (ADR 0221). Nothing is unlocked while cargo builds: the
# signing secrets reach the seal job on a separate runner.
mac_release="$root/packaging/macos/release.sh"
workflow="$root/.github/workflows/release.yml"
grep -q 'export ENSEMBLR_BUILD_CHANNEL=release' "$mac_release" ||
    fail "the release no longer pins Ensemblr's Release channel"
grep -q '"$here/ensemblr-bundle.sh"' "$mac_release" || fail "the release doesn't bundle Ensemblr"
build_body=$(sed -n '/^build() {/,/^}/p' "$mac_release")
grep -q 'unlock' <<<"$build_body" && fail "the build unlocks the signing keys"
for step in 'ensemblr-sign.sh' 'ensemblr-notarize.sh" "$out/Ensemblr.app"' \
    'ensemblr-zip.sh' 'ensemblr-dmg.sh' 'notarize.sh" "$dmg"'; do
    grep -q -- "$step" "$mac_release" || fail "the release skips $step"
done
grep -q 'darwin-\$ENSEMBLR_ARTIFACT_ARCH.zip' "$root/packaging/macos/ensemblr-zip.sh" ||
    fail "the update zip is not named Ensemblr-<version>-darwin-<arch>.zip"
grep -q 'ditto -c -k --keepParent' "$root/packaging/macos/ensemblr-zip.sh" ||
    fail "the update zip is not made with ditto -c -k --keepParent"
for arch in arm64 x64; do
    grep -q "arch: $arch" "$workflow" || fail "the release workflow doesn't build $arch"
done
grep -q 'release.sh build' "$workflow" || fail "the release workflow doesn't call release.sh build"

# The app icon is Icon Composer's file (ADR 0137, 0213): every layer it names
# is there, and the bundle points macOS 26 at Assets.car and macOS 15 at the icns.
icon="$root/packaging/macos/ensemblr/Ensemblr.icon"
for layer in $(sed -n 's/.*"image-name" : "\(.*\)".*/\1/p' "$icon/icon.json"); do
    [ -s "$icon/Assets/$layer" ] || fail "the app icon names $layer, which is missing"
done
[ "$(grep -c '"image-name"' "$icon/icon.json")" -eq 2 ] ||
    fail "the app icon no longer draws the mark's two lines as two layers"
grep -A1 'CFBundleIconName' "$root/packaging/macos/ensemblr/Info.plist.in" | grep -q '<string>Ensemblr</string>' ||
    fail "the bundle doesn't name the compiled app icon"
grep -q 'actool "$here/ensemblr/Ensemblr.icon"' "$root/packaging/macos/ensemblr-bundle.sh" ||
    fail "the bundle no longer compiles the Icon Composer file"

echo "ensemblr macOS packaging: contract passed"
