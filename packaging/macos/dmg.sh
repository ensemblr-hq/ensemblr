#!/usr/bin/env bash
# Packs target/macos/Concierge.app into
# target/macos/EnsemblrConcierge-<version>-<arch>.dmg, the Mac's release artifact
# (ADR 0067), with a link to /Applications to drag it onto.
#
# It packs the app as it is, so sign it, and notarize and staple it for a
# release, first. APPLE_SIGNING_IDENTITY and CONCIERGE_SIGN_KEYCHAIN, as
# sign.sh reads them, sign the DMG too; without them it stays unsigned.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
out="$root/target/macos"
app="$out/Concierge.app"
identity=${APPLE_SIGNING_IDENTITY:--}
# The folder the DMG is made from, removed on exit.
staging=""

fail() {
    echo "dmg: $*" >&2
    exit 1
}

main() {
    [ -d "$app" ] || fail "there is no $app; run \`just bundle\` first"
    codesign --verify --deep --strict "$app" || fail "$app isn't signed; run \`just bundle\` again"
    local version arch dmg
    version=$("$root/packaging/version.sh")
    arch=$(lipo -archs "$app/Contents/MacOS/concierge-app" | tr ' ' '-')
    # The release names Intel builds x64, as Ensemblr 0.2 did.
    arch=${arch//x86_64/x64}
    dmg="$out/EnsemblrConcierge-$version-$arch.dmg"

    staging=$(mktemp -d)
    trap 'rm -rf "$staging"' EXIT
    # ditto keeps the signature and a stapled ticket.
    ditto "$app" "$staging/Concierge.app"
    ln -s /Applications "$staging/Applications"
    rm -f "$dmg"
    hdiutil create -volname Concierge -srcfolder "$staging" -fs HFS+ -format UDZO "$dmg"

    if [ "$identity" != - ]; then
        local options=(--sign "$identity" --timestamp)
        if [ -n "${CONCIERGE_SIGN_KEYCHAIN:-}" ]; then
            options+=(--keychain "$CONCIERGE_SIGN_KEYCHAIN")
        fi
        codesign "${options[@]}" "$dmg"
        codesign --verify --strict --verbose=2 "$dmg"
    fi
    hdiutil verify "$dmg"
    echo "dmg: built $dmg ($(du -h "$dmg" | cut -f1))"
}

main "$@"
