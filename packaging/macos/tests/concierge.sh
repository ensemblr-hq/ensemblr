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
# Prints the exit status of check_app in the bundle script $1, with an otool
# that exits with $2 and prints $3, or $4 for the Share extension when given.
check_app_status() {
    local status=0
    (
        eval "$(sed -n '/^binaries=/p;/^check_app() {/,/^}/p' "$macos/$1")"
        # Ends the subshell with 1, as the script's own does.
        fail() { exit 1; }
        # Prints what the last argument, a program, loads.
        otool() {
            case "${!#}" in
            */PlugIns/*) printf '%s\n' "$extension_load" ;;
            *) printf '%s\n' "$load" ;;
            esac
            return "$otool_status"
        }
        # Prints the one architecture every program has.
        lipo() { echo arm64; }
        app=$fake_app ENSEMBLR_APP=$fake_app ENSEMBLR_RUST_TARGET=aarch64-apple-darwin
        extension=$fake_app/Contents/PlugIns/ConciergeShare.appex
        otool_status=$2 load=$3 extension_load=${4-$3}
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
[ "$(check_app_status bundle.sh 0 "$system" "$nix_rpath")" = 1 ] ||
    fail "bundle.sh accepts a Share extension with an rpath into /nix/store"

# ADR 0292: the Share extension is a bundle of its own in the app, so every
# check that walks the app's programs has to walk it too.
extension="$fake_app/Contents/PlugIns/ConciergeShare.appex"
mkdir -p "$extension/Contents/MacOS"
touch "$extension/Contents/MacOS/concierge-share"
# Prints the exit status of $3, a function of the release scripts, run with the
# arguments after it. The tools answer with $1 for the app and its programs,
# and with $2 for the Share extension.
release_status() {
    local status=0
    (
        eval "$(sed -n '/^programs() {/,/^}/p;/^check_team() {/,/^}/p' "$macos/signing.sh")"
        eval "$(sed -n '/^minimum_macos=/p;/^version_at_most() {/,/^}/p;/^check_[a-z]*() {/,/^}/p' "$macos/release.sh")"
        app_says=$1 extension_says=$2
        shift 2
        # Ends the subshell with 1, as the script's own does.
        fail() { exit 1; }
        # Prints the answer for the path $1.
        answer() { case "$1" in */PlugIns/*) echo "$extension_says" ;; *) echo "$app_says" ;; esac; }
        # Prints the architectures of the last argument.
        lipo() { answer "${!#}"; }
        # Prints the least macOS of the last argument.
        vtool() { echo "minos $(answer "${!#}")"; }
        # Prints the value asked for from the last argument, a plist.
        plutil() { answer "${!#}"; }
        # Prints the signature of the last argument.
        codesign() { answer "${!#}"; }
        APPLE_TEAM_ID=OURS
        "$@"
    ) >/dev/null 2>&1 || status=$?
    echo "$status"
}
# Fails with the message $2 unless release_status, run with the arguments after
# it, prints $1.
expect() {
    local want=$1 wrong=$2
    shift 2
    [ "$(release_status "$@")" = "$want" ] || fail "$wrong"
}
ours=TeamIdentifier=OURS
expect 0 "check_team refuses our own team" "$ours" "$ours" check_team "$fake_app"
expect 1 "check_team accepts an extension of another team" "$ours" TeamIdentifier=THEIRS check_team "$fake_app"
expect 0 "the release refuses the right architecture" arm64 arm64 check_architecture "$fake_app" arm64
expect 1 "the release accepts an extension for another architecture" arm64 x86_64 check_architecture "$fake_app" arm64
expect 0 "the release refuses the oldest macOS we support" 14.0 14.0 check_minimum "$fake_app" arm64
expect 1 "the release accepts an extension for a newer macOS only" 14.0 15.0 check_minimum "$fake_app" arm64
sandbox='<key>com.apple.security.app-sandbox</key><true/>'
runtime='CodeDirectory v=20500 size=1 flags=0x10000(runtime) hashes=1+1 location=embedded'
expect 0 "the release refuses a sandboxed, hardened extension" "" "$runtime
$sandbox" check_extension "$fake_app"
expect 1 "the release accepts an extension without the App Sandbox" "" "$runtime" check_extension "$fake_app"
expect 1 "the release accepts an extension with the App Sandbox off" "" "$runtime
${sandbox/true/false}" check_extension "$fake_app"
expect 1 "the release accepts an entitlement that only looks like the App Sandbox" "" "$runtime
${sandbox//./-}" check_extension "$fake_app"
expect 1 "the release accepts an extension without the hardened runtime" "" "$sandbox" check_extension "$fake_app"
expect 1 "the release accepts an app without its extension" "$runtime
$sandbox" "" check_extension "$fake_app/Contents"

# The app's signature seals the extension's, so the extension is signed first,
# with its own entitlements. sign.sh knows only Concierge's programs.
rm "$fake_app"/Contents/MacOS/Ensemblr "$fake_app"/Contents/MacOS/ensemblr-*
signed=$(
    eval "$(sed -n '/^identifier() {/,/^}/p;/^main() {/,/^}/p' "$macos/sign.sh")"
    # Prints what is signed, the last argument, and whether it is sandboxed.
    codesign() {
        case " $* " in
        *' --sign '*share/share.entitlements*) echo "sandboxed ${!#}" ;;
        *' --sign '*) echo "signed ${!#}" ;;
        *) echo Identifier=x ;;
        esac
    }
    app=$fake_app identity=-
    main
) || fail "sign.sh doesn't sign the fake app"
grep -A1 -Fx "sandboxed $extension" <<<"$signed" | grep -qFx "signed $fake_app" ||
    fail "sign.sh doesn't sign the extension, sandboxed, right before the app: $signed"

# What the extension's plist, its entitlements and its code each name.
share="$root/apps/concierge/crates/concierge-share/src"
# Prints the string under every key $2 in the plist $1, one a line.
value() {
    grep -A1 "<key>$2</key>" "$1" | sed -n 's|.*<string>\(.*\)</string>.*|\1|p'
}
grep -q "name = \"$(value "$macos/share/Info.plist" NSExtensionPrincipalClass)\"" "$share/extension.rs" ||
    fail "the extension's Info.plist names a class its code doesn't define"
[ "$(value "$macos/share/Info.plist" CFBundleIdentifier)" = "$(value "$macos/Info.plist" CFBundleIdentifier).share" ] ||
    fail "the extension's id doesn't start with the app's"
[ "$(value "$macos/share/Info.plist" LSMinimumSystemVersion)" = "$(value "$macos/Info.plist" LSMinimumSystemVersion)" ] ||
    fail "the extension and the app don't need the same macOS"
grep -A1 'com.apple.security.app-sandbox' "$macos/share/share.entitlements" | grep -q '<true/>' ||
    fail "the extension isn't sandboxed, so macOS won't start it"
kept_in=$(sed -n 's/^pub const KEPT_IN: &str = "\(.*\)";$/\1/p' "$share/keep.rs")
{ [ -n "$kept_in" ] && grep -q "<string>/Library/Caches/$kept_in/</string>" "$macos/share/share.entitlements"; } ||
    fail "the extension may not write where it keeps pictures"
grep -q "\"$kept_in\"" "$root/apps/concierge/crates/concierge-app/src/clipboard/pictures.rs" ||
    fail "the app doesn't clear the folder the extension keeps pictures in"

# The app takes what the extension opens in it, and never becomes a default:
# the types that show in Open With are ones every Mac opens in its own apps.
grep -A3 CFBundleURLSchemes "$macos/Info.plist" | grep -q '<string>concierge</string>' ||
    fail "the app doesn't take concierge:// links"
[ "$(value "$macos/Info.plist" LSHandlerRank | sort -u | tr '\n' ' ')" = "Alternate None " ] ||
    fail "the app ranks itself above Alternate for a file type"
grep -A5 '<string>None</string>' "$macos/Info.plist" | grep -q '<string>public.data</string>' ||
    fail "the extension can't open every file in the app"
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
