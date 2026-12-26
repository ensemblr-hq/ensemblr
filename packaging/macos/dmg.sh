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
# shellcheck source=packaging/macos/signing.sh
source "$root/packaging/macos/signing.sh"

fail() {
    echo "dmg: $*" >&2
    exit 1
}

# Packs and signs the DMG, naming Intel builds x64 as Ensemblr 0.2 did. Exits 1
# when the app is missing or unsigned.
main() {
    [ -d "$app" ] || fail "there is no $app; run \`just bundle\` first"
    codesign --verify --deep --strict "$app" || fail "$app isn't signed; run \`just bundle\` again"
    local version arch dmg
    version=$("$root/packaging/version.sh")
    arch=$(lipo -archs "$app/Contents/MacOS/concierge-app" | tr ' ' '-')
    arch=${arch//x86_64/x64}
    dmg="$out/EnsemblrConcierge-$version-$arch.dmg"

    make_dmg "$app" Concierge "${CONCIERGE_SIGN_KEYCHAIN:-}" "$dmg"
    echo "dmg: built $dmg ($(du -h "$dmg" | cut -f1))"
}

main "$@"
