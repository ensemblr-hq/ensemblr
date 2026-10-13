#!/usr/bin/env bash
# Builds a release and publishes it to GitHub Releases as v<version>
# (ADR 0068): the AppImage on this machine, in an ubuntu:24.04 container, and
# at the same time the DMG on the Mac over SSH, signed with the Developer ID
# and notarized. `just release` runs it; `just release-check` (--check) runs
# only its checks and the Mac's preflight, and builds nothing.
#
# It runs on Linux with the Apple secrets in its environment. Ensemblr's run
# scripts get them from the Infisical project in .ensemblr/settings.toml;
# anywhere else, run it under `infisical run --`.
#   APPLE_CERT_P12        base64 of the Developer ID Application .p12
#   APPLE_CERT_PASSWORD   the password it was exported with
#   APPLE_API_KEY         the App Store Connect API key, the .p8 file's text
#   APPLE_API_KEY_ID      its key id
#   APPLE_API_ISSUER      its issuer id
#   APPLE_TEAM_ID         optional: the Team ID every signature has to carry
# They reach the Mac on the SSH connection's standard input, never on a
# command line. CONCIERGE_MAC_HOST picks the Mac, as for `just mac-check`.
#
# It publishes only a commit that is pushed, has passing `just check (Linux)`
# and `just check (macOS)` statuses (`just signoff`, `just mac-signoff`), and
# whose version has no tag yet.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/target/dist"
mac_host=${CONCIERGE_MAC_HOST:-10.24.24.6}
mac_dir=/tmp/concierge
secrets=(APPLE_CERT_P12 APPLE_CERT_PASSWORD APPLE_API_KEY APPLE_API_KEY_ID APPLE_API_ISSUER)

fail() {
    echo "release: $*" >&2
    exit 1
}

check_host() {
    [ "$(uname -s)" = Linux ] || fail "run it on Linux; the Mac's half runs over SSH"
    local tool
    for tool in gh docker rsync ssh sha256sum; do
        command -v "$tool" >/dev/null || fail "no $tool"
    done
}

check_secrets() {
    local name missing=""
    for name in "${secrets[@]}"; do
        [ -n "${!name:-}" ] || missing="$missing $name"
    done
    [ -z "$missing" ] ||
        fail "missing$missing; run it from Ensemblr's release script, or under \`infisical run --\`"
}

# The commit is pushed, both platforms passed `just check` on it, and its
# version is still free.
check_commit() {
    [ -z "$(git -C "$root" status --porcelain)" ] || fail "commit or stash your changes first"
    gh api "repos/{owner}/{repo}/commits/$sha" --silent ||
        fail "push $sha first; the release is made from what GitHub has"
    local platform context state failed=0
    for platform in Linux macOS; do
        context="just check ($platform)"
        state=$(gh api "repos/{owner}/{repo}/commits/$sha/status" \
            --jq "[.statuses[] | select(.context == \"$context\")][0].state // \"missing\"")
        if [ "$state" != success ]; then
            echo "release: $sha has no passing \"$context\" status (it is $state)" >&2
            failed=1
        fi
    done
    [ "$failed" = 0 ] || fail "run \`just signoff\` and \`just mac-signoff\` on it first"
    if gh api "repos/{owner}/{repo}/git/ref/tags/v$version" --silent 2>/dev/null; then
        fail "v$version is tagged already; bump the version in Cargo.toml"
    fi
}

# The secrets as the Mac's release.sh reads them: `NAME BASE64` lines.
secrets_stream() {
    local name
    for name in "${secrets[@]}" APPLE_TEAM_ID; do
        if [ -n "${!name:-}" ]; then
            printf '%s %s\n' "$name" "$(printf '%s' "${!name}" | base64 -w0)"
        fi
    done
}

# Copies this checkout to the Mac, as `just mac-check` does.
to_mac() {
    rsync -a --delete --filter=':- .gitignore' --exclude=.git "$root/" "$mac_host:$mac_dir/"
}

# Runs the Mac's release.sh with `$1`, handing it the secrets. The command
# line is expanded here, on purpose: it carries the commit, never a secret.
on_mac() {
    # shellcheck disable=SC2029
    secrets_stream | ssh "$mac_host" "bash -lc 'cd $mac_dir && (test -d .git || git init -q) && git add -A && CONCIERGE_GIT_COMMIT=$commit CONCIERGE_BUILD_DATE=$date /nix/var/nix/profiles/default/bin/nix develop -c packaging/macos/release.sh $1'"
}

main() {
    local mode=${1:-}
    case $mode in "" | --check) ;; *) fail "usage: release.sh [--check]" ;; esac
    check_host
    version=$("$root/packaging/version.sh")
    sha=$(git -C "$root" rev-parse HEAD)
    commit=$(git -C "$root" rev-parse --short=12 HEAD)
    date=$(git -C "$root" show -s --format=%cs HEAD)
    check_secrets
    to_mac
    on_mac --preflight
    check_commit
    if [ "$mode" = --check ]; then
        echo "release: $sha can be released as v$version"
        return
    fi

    mkdir -p "$out"
    rm -f "$out"/Concierge-* "$out/SHA256SUMS" "$out/macos.log"
    echo "release: building the DMG on $mac_host; its log is $out/macos.log"
    on_mac build >"$out/macos.log" 2>&1 &
    local mac=$!
    (cd "$root" && just appimage-docker)
    cp "$root/target/appimage/Concierge-$version-x86_64.AppImage" "$out/"
    if ! wait "$mac"; then
        tail -n 40 "$out/macos.log" >&2
        fail "the Mac's half failed; the whole log is $out/macos.log"
    fi
    rsync -a --include="Concierge-$version-*.dmg" --exclude='*' \
        "$mac_host:$mac_dir/target/macos/" "$out/"
    (cd "$out" && sha256sum Concierge-* >SHA256SUMS && cat SHA256SUMS)

    gh release create "v$version" --target "$sha" --title "Concierge $version" \
        --generate-notes "$out"/Concierge-* "$out/SHA256SUMS"
    echo "release: published v$version from $sha"
}

main "$@"
