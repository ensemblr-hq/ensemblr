#!/usr/bin/env bash
# Bumps the Homebrew casks of ensemblr-hq/homebrew-tap to a published release.
#
#   packaging/tap.sh <version>      e.g. packaging/tap.sh 0.3.0
#
# Downloads SHA256SUMS from the published release v<version> of
# ensemblr-hq/ensemblr, sets `version` and the arm64 and x64 `sha256` of both
# casks in a temporary clone of the tap, commits, pushes a branch, opens a pull
# request, waits for its checks and squash-merges it. It runs with the user's
# `gh`, so no token goes into CI.
#
# When the tap has an open pull request from the branch `rust-<version>` (the
# one that introduces the Rust casks), the bump lands on that branch, the draft
# is marked ready and that pull request is the one that merges.
#
# Safe to run twice: a tap that already holds the release's values exits 0, and
# an open bump pull request is reused.
#
# Exit codes: 0 done or nothing to do, 1 refused or failed, 2 bad usage.
set -euo pipefail

app_repo=ensemblr-hq/ensemblr
tap_repo=ensemblr-hq/homebrew-tap
checks_wait_seconds=180
checks_timeout_seconds=1800
scratch=

fail() {
    echo "tap: $*" >&2
    exit 1
}

# Prints the SHA-256 of one asset from a SHA256SUMS file, or nothing.
#
# Arguments: the file, the asset name.
sum_of() {
    awk -v name="$2" '$2 == name || $2 == "*" name { print $1; exit }' "$1"
}

# Sets a cask's version and both checksums in place.
#
# Arguments: the cask file, the version, the arm64 sum, the x64 sum.
rewrite_cask() {
    local file=$1 version=$2 arm=$3 intel=$4
    sed -E \
        -e "s/^(  version )\"[^\"]*\"/\1\"$version\"/" \
        -e "s/^(  sha256 arm: +)\"[^\"]*\"/\1\"$arm\"/" \
        -e "s/^( +intel: +)\"[^\"]*\"/\1\"$intel\"/" \
        "$file" >"$file.new"
    mv "$file.new" "$file"
}

# Waits until the pull request's head is the commit just pushed.
#
# Arguments: the pull request number, the commit SHA.
wait_for_head() {
    local pr=$1 sha=$2 waited=0
    while [ "$(gh pr view "$pr" --repo "$tap_repo" --json headRefOid --jq .headRefOid)" != "$sha" ]; do
        [ "$waited" -lt "$checks_wait_seconds" ] || fail "pull request #$pr never showed commit $sha"
        sleep 5
        waited=$((waited + 5))
    done
}

# Check runs tap.sh requires, named as the tap's workflow names its matrix jobs.
required_checks=("test-bot (ensemblr)" "test-bot (concierge)")

# Waits until each required check run of one commit has completed, and
# refuses unless every one concluded with success. Reads the commit's check
# runs, not the pull request's, so only the exact commit to merge counts.
#
# Arguments: the commit SHA.
# Exit: fails with a message naming the check and its state on any other
# outcome (failure, cancelled, skipped, missing after the timeout).
wait_for_checks() {
    local sha=$1 waited=0 runs name state pending
    while :; do
        runs=$(gh api "repos/$tap_repo/commits/$sha/check-runs?per_page=100" --jq '.check_runs') ||
            fail "could not read the check runs of $sha"
        pending=0
        for name in "${required_checks[@]}"; do
            state=$(jq -r --arg n "$name" '[.[] | select(.name == $n)] | max_by(.id) | if . == null then "missing" elif .status != "completed" then .status else .conclusion end' <<<"$runs")
            case $state in
            success) ;;
            missing | queued | in_progress | waiting | pending | requested) pending=1 ;;
            *) fail "check '$name' on $sha ended as '$state'; not merging" ;;
            esac
        done
        [ "$pending" -eq 1 ] || return 0
        [ "$waited" -lt "$checks_timeout_seconds" ] || fail "checks on $sha did not all complete in ${checks_timeout_seconds}s; not merging"
        sleep 10
        waited=$((waited + 10))
    done
}

# Prints the version a cask file declares.
#
# Arguments: the cask file.
version_of() {
    sed -nE 's/^  version "([^"]+)".*/\1/p' "$1" | head -n 1
}

main() {
    [ "$#" -eq 1 ] || { echo "usage: $0 <version>" >&2; exit 2; }
    local version=$1
    [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "tap: '$version' is not a stable version like 0.3.0" >&2; exit 2; }
    command -v gh >/dev/null || fail "gh is not installed"
    gh auth status >/dev/null 2>&1 || fail "gh is not signed in"

    local tag=v$version work
    scratch=$(mktemp -d)
    work=$scratch
    trap 'rm -rf "$scratch"' EXIT

    local release
    release=$(gh release view "$tag" --repo "$app_repo" --json isDraft,isPrerelease,assets 2>/dev/null) ||
        fail "release $tag of $app_repo does not exist"
    [ "$(jq -r .isDraft <<<"$release")" = false ] || fail "release $tag is still a draft: publish it first"
    [ "$(jq -r .isPrerelease <<<"$release")" = false ] || fail "release $tag is a prerelease"

    jq -e '.assets[] | select(.name == "SHA256SUMS")' <<<"$release" >/dev/null || fail "release $tag has no SHA256SUMS"

    gh release download "$tag" --repo "$app_repo" --pattern SHA256SUMS --dir "$work"
    local app cask arm intel arch
    for app in Ensemblr EnsemblrConcierge; do
        for arch in arm64 x64; do
            [[ $(sum_of "$work/SHA256SUMS" "$app-$version-$arch.dmg") =~ ^[0-9a-f]{64}$ ]] ||
                fail "SHA256SUMS has no checksum for $app-$version-$arch.dmg"
        done
    done

    gh repo clone "$tap_repo" "$work/tap" -- --quiet
    cd "$work/tap"
    local base
    base=$(git branch --show-current)
    local current
    current=$(version_of Casks/ensemblr.rb)
    if [ -n "$current" ] && [ "$current" != "$version" ] &&
        [ "$(printf '%s\n%s\n' "$current" "$version" | sort -V | head -n 1)" = "$version" ]; then
        fail "the tap is at $current, which is newer than $version"
    fi

    local rust_branch=rust-$version bump_branch=bump-$version
    local branch=$bump_branch pr
    pr=$(gh pr list --repo "$tap_repo" --state open --base "$base" --head "$rust_branch" --json number,isCrossRepository --jq '[.[] | select(.isCrossRepository | not)][0].number // empty')
    if [ -n "$pr" ]; then
        branch=$rust_branch
        git checkout --quiet "$rust_branch"
    else
        pr=$(gh pr list --repo "$tap_repo" --state open --base "$base" --head "$bump_branch" --json number,isCrossRepository --jq '[.[] | select(.isCrossRepository | not)][0].number // empty')
        if git ls-remote --exit-code --heads origin "$bump_branch" >/dev/null 2>&1; then
            git fetch --quiet origin "$bump_branch"
            git checkout --quiet -B "$bump_branch" "origin/$bump_branch"
        else
            git checkout --quiet -b "$bump_branch"
        fi
    fi

    for app in Ensemblr EnsemblrConcierge; do
        case $app in
        Ensemblr) cask=ensemblr ;;
        EnsemblrConcierge) cask=concierge ;;
        esac
        [ -f "Casks/$cask.rb" ] || fail "the tap has no Casks/$cask.rb on $branch"
        arm=$(sum_of "$work/SHA256SUMS" "$app-$version-arm64.dmg")
        intel=$(sum_of "$work/SHA256SUMS" "$app-$version-x64.dmg")
        rewrite_cask "Casks/$cask.rb" "$version" "$arm" "$intel"
    done

    if git diff --quiet "origin/$base" -- Casks; then
        echo "tap: the casks already hold $version; nothing to do"
        return 0
    fi
    if [ -n "$(git status --porcelain)" ]; then
        git add Casks
        git commit --quiet -m "chore: bump the casks to $version"
    fi
    git -c credential.helper= -c 'credential.helper=!gh auth git-credential' push --quiet --set-upstream origin "$branch"
    local sha
    sha=$(git rev-parse HEAD)

    if [ -z "$pr" ]; then
        pr=$(gh pr create --repo "$tap_repo" --base "$base" --head "$branch" \
            --title "Bump the casks to $version" \
            --body "Sets version and checksums of both casks from the SHA256SUMS of release $tag." |
            grep -Eo '[0-9]+$')
    fi

    wait_for_head "$pr" "$sha"
    wait_for_checks "$sha"
    wait_for_head "$pr" "$sha"
    gh pr ready "$pr" --repo "$tap_repo" >/dev/null 2>&1 || true
    gh pr merge "$pr" --repo "$tap_repo" --squash --delete-branch --match-head-commit "$sha"
    echo "tap: casks are at $version"
}

main "$@"
