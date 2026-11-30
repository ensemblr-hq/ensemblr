#!/usr/bin/env bash
# Archives the signed, notarized and stapled target/macos/Concierge.app as
# target/macos/EnsemblrConcierge-<version>-darwin-<arch>.zip, the file the updater
# downloads (ADR 0220). `ditto -c -k --keepParent` makes the archive's top level
# Concierge.app, which is what the updater unpacks.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
out="$root/target/macos"
app="$out/Concierge.app"

# Prints its arguments to stderr and exits with status 1.
fail() {
    echo "zip: $*" >&2
    exit 1
}

# Builds and checks the update ZIP for the signed Concierge bundle.
main() {
    [ -d "$app" ] || fail "there is no $app; run \`just bundle\` first"
    codesign --verify --deep --strict "$app" || fail "$app isn't signed; run \`just bundle\` again"
    local version arch archive
    version=$("$root/packaging/version.sh")
    arch=$(lipo -archs "$app/Contents/MacOS/concierge-app" | tr ' ' '-')
    arch=${arch//x86_64/x64}
    archive="$out/EnsemblrConcierge-$version-darwin-$arch.zip"
    rm -f "$archive"
    ditto -c -k --keepParent "$app" "$archive"
    /usr/bin/unzip -tq "$archive" >/dev/null
    echo "zip: built $archive ($(du -h "$archive" | cut -f1))"
}

main "$@"
