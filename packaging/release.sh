#!/usr/bin/env bash
# Builds a release of both apps at the workspace version and publishes it to
# GitHub Releases as v<version> (ADR 0068), one tag, one Release and one
# SHA256SUMS: Concierge's AppImage on this machine, in an ubuntu:24.04
# container, and at the same time Concierge's DMG and Ensemblr's Release-channel
# DMG on the Mac over SSH, each signed with the Developer ID and notarized.
# Ensemblr has no AppImage; Linux users get it from the flake. `just release`
# runs it; `just release-check` (--check) runs only its checks and the Mac's
# preflight, Ensemblr's included, and builds nothing.
#
# It runs on Linux with the Apple secrets in its environment. Only Ensemblr's
# `release` and `release-check` run scripts get them, each under
# `infisical run --projectId ... --` (.ensemblr/settings.toml, ADR 0171);
# anywhere else, run it under `infisical run` the same way.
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
# whose version has no tag yet. It builds that commit from a detached worktree
# of its own, here and in a folder of its own on the Mac, so neither an edit
# to this checkout nor another worktree's `just mac-check` reaches the build.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/target/dist"
mac_host=${CONCIERGE_MAC_HOST:-10.24.24.6}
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
        fail "missing$missing; run it from Ensemblr's release script, or under \`infisical run --projectId ... --\`"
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

# Checks the commit out into a worktree of its own, removed when this exits.
# Its target directory is its own too: bundle.sh copies target/release/*, so a
# shared one could hand it another build's binaries.
make_source() {
    src=$(mktemp -d "${TMPDIR:-/tmp}/concierge-release.XXXXXX")
    # The Mac's folder is this run's own: a release-check of the same commit
    # from another shell would otherwise remove it under the build.
    mac_dir=/tmp/concierge-release-$sha-${src##*.}
    trap remove_source EXIT
    git -C "$root" worktree add --quiet --detach "$src" "$sha"
}

# Also drops the Mac's copy, a full checkout and target dir of many GB,
# whether the release worked or not.
remove_source() {
    ssh "$mac_host" "rm -rf '$mac_dir'" || echo "release: couldn't remove $mac_host:$mac_dir" >&2
    git -C "$root" worktree remove --force "$src" 2>/dev/null || rm -rf "$src"
    git -C "$root" worktree prune
}

# Copies the commit's worktree to the Mac, as `just mac-check` does.
to_mac() {
    rsync -a --delete --filter=':- .gitignore' --exclude=.git "$src/" "$mac_host:$mac_dir/"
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
    sha=$(git -C "$root" rev-parse HEAD)
    commit=$(git -C "$root" rev-parse --short=12 "$sha")
    date=$(git -C "$root" show -s --format=%cs "$sha")
    make_source
    version=$("$src/packaging/version.sh")
    check_secrets
    # Before the Mac gets the secrets: it runs this commit's own release.sh.
    check_commit
    to_mac
    on_mac --preflight
    if [ "$mode" = --check ]; then
        echo "release: $sha can be released as v$version"
        return
    fi

    mkdir -p "$out"
    rm -f "$out"/Concierge-* "$out"/Ensemblr-* "$out/SHA256SUMS" "$out/macos.log"
    # The artifacts are hashed and uploaded from the release's own worktree,
    # which no agent of this Workspace edits; $out gets copies for you.
    local dist="$src/target/dist"
    mkdir -p "$dist"
    echo "release: building both DMGs on $mac_host; its log is $out/macos.log"
    on_mac build >"$out/macos.log" 2>&1 &
    local mac=$!
    # Git can't read the worktree inside the container, so the commit goes in
    # by name for the build's About.
    (cd "$src" && CONCIERGE_GIT_COMMIT=$commit CONCIERGE_BUILD_DATE=$date just appimage-docker)
    cp "$src/target/appimage/Concierge-$version-x86_64.AppImage" "$dist/"
    if ! wait "$mac"; then
        tail -n 40 "$out/macos.log" >&2
        fail "the Mac's half failed; the whole log is $out/macos.log"
    fi
    rsync -a --include="Concierge-$version-*.dmg" --include="Ensemblr-$version-*.dmg" \
        --exclude='*' "$mac_host:$mac_dir/target/macos/" "$dist/"
    local app
    for app in Concierge Ensemblr; do
        compgen -G "$dist/$app-$version-*.dmg" >/dev/null || fail "the Mac left no $app DMG"
    done
    (cd "$dist" && sha256sum Concierge-* Ensemblr-* >SHA256SUMS && cat SHA256SUMS)
    cp "$dist"/Concierge-* "$dist"/Ensemblr-* "$dist/SHA256SUMS" "$out/"

    # Create-only, at the commit built here: gh ignores --target for a tag that
    # exists, so a tag made since check_commit, or one its check misread, would
    # otherwise get these artifacts.
    gh api --method POST "repos/{owner}/{repo}/git/refs" --silent \
        -f ref="refs/tags/v$version" -f sha="$sha" ||
        fail "couldn't tag $sha as v$version; is v$version tagged already?"
    gh release create "v$version" --verify-tag --title "Concierge and Ensemblr $version" \
        --generate-notes "$dist"/Concierge-* "$dist"/Ensemblr-* "$dist/SHA256SUMS" ||
        fail "v$version is tagged at $sha, but its Release didn't publish. Run \`gh release view v$version\` first: gh may have left a draft with some of the files. Finish that draft with the files in $out, checked against the sums above, or delete it before you retry the line above or delete the tag"
    echo "release: published v$version from $sha"
}

main "$@"
