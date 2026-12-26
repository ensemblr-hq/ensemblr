#!/usr/bin/env bash
# What Concierge's and Ensemblr's signing and DMG scripts share. Source it;
# the caller defines `fail MESSAGE`, which exits, and `identity`, the signing
# identity, `-` for ad hoc.

# Refuses a signature on the app at $1, or on a program in it, from any team
# but APPLE_TEAM_ID, when that is set: a Developer ID from another account
# would sign and notarize just as well.
check_team() {
    [ -n "${APPLE_TEAM_ID:-}" ] || return 0
    local app=$1 program team
    for program in "$app" "$app"/Contents/MacOS/*; do
        team=$(codesign --display --verbose=2 "$program" 2>&1 | sed -n 's/^TeamIdentifier=//p')
        [ "$team" = "$APPLE_TEAM_ID" ] ||
            fail "$(basename "$program") is signed by team ${team:-none}, not $APPLE_TEAM_ID"
    done
}

# Packs the app at $1 and a link to /Applications into the DMG at $4, its
# volume named $2, and verifies it. With an identity the DMG is signed too,
# from the keychain at $3 unless that is empty. The staging folder is removed
# on exit, so this takes over the caller's EXIT trap.
make_dmg() {
    local app=$1 volume=$2 keychain=$3 dmg=$4
    staging=$(mktemp -d)
    trap 'rm -rf "$staging"' EXIT
    # ditto keeps the signature and a stapled ticket.
    ditto "$app" "$staging/$(basename "$app")"
    ln -s /Applications "$staging/Applications"
    rm -f "$dmg"
    hdiutil create -volname "$volume" -srcfolder "$staging" -fs HFS+ -format UDZO "$dmg"

    # shellcheck disable=SC2154 # the caller sets identity
    if [ "$identity" != - ]; then
        local options=(--sign "$identity" --timestamp)
        if [ -n "$keychain" ]; then
            options+=(--keychain "$keychain")
        fi
        codesign "${options[@]}" "$dmg"
        codesign --verify --strict --verbose=2 "$dmg"
    fi
    hdiutil verify "$dmg"
}
