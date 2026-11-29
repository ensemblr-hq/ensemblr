#!/usr/bin/env bash
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
scratch=$(mktemp -d "${TMPDIR:-/tmp}/ensemblr-release.XXXXXX")
trap 'find "$scratch" -depth -delete' EXIT
project="$scratch/project"
export FIXTURE="$scratch/dist" RELEASE_STATE="$scratch/release.json" CALLS="$scratch/calls"
export BUILD_SHA=1111111111111111111111111111111111111111
export TAG_SHA=2222222222222222222222222222222222222222
export PATH="$scratch/bin:$PATH"
unset GITHUB_REPOSITORY RELEASE_DRY_RUN

mkdir -p "$project/packaging" "$project/docs/releases" "$scratch/bin" "$FIXTURE"
cp "$root"/packaging/{draft,release-assets,release-check,release-publish,version}.sh "$project/packaging/"
printf '[workspace.package]\nversion = "0.3.0"\n' >"$project/Cargo.toml"
notes="$project/docs/releases/v0.3.0.md"
printf 'Release notes\n' >"$notes"
version=0.3.0
assets="$project/packaging/release-assets.sh"
draft="$project/packaging/draft.sh"
publish="$project/packaging/release-publish.sh"
check="$project/packaging/release-check.sh"

cat >"$scratch/bin/git" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
printf 'git %s\n' "$*" >>"$CALLS"
case "$1 $2" in
    'status --porcelain'|'tag --list') ;;
    'ls-remote --tags')
        if [ "${LOOKUP_FAIL:-}" = git ]; then echo 'git lookup fixture failed' >&2; exit 5; fi ;;
    'ls-remote origin')
        if [[ "$3" == refs/tags/* ]]; then
            printf '%s\t%s\n' "$TAG_SHA" "$3" "${PEELED_COMMIT:-${REMOTE_COMMIT:-$BUILD_SHA}}" "$3^{}"
        elif [ "${BRANCH_ADVANCED:-}" = 1 ] && grep -q '^gh api graphql ' "$CALLS"; then
            printf '%s\trefs/heads/release\n' "$TAG_SHA"
        fi ;;
    'merge-base --is-ancestor') exit 1 ;;
    'fetch --quiet'|'push origin') ;;
    'remote get-url') echo "${ORIGIN_URL:-git@github.com:ensemblr-hq/ensemblr.git}" ;;
    'rev-parse HEAD') echo "$BUILD_SHA" ;;
    'rev-parse refs/tags/v0.3.0^{commit}') echo "${REMOTE_COMMIT:-$BUILD_SHA}" ;;
    *) exit 9 ;;
esac
STUB
cat >"$scratch/bin/gh" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
printf 'gh %s\n' "$*" >>"$CALLS"
case "$1 $2" in
    'api --method')
        case $3 in
            DELETE) echo null >"$RELEASE_STATE" ;;
            PATCH)
                jq -nc --arg tag "${PATCH_TAG:-v0.3.0}" \
                    '{id:42, tag_name:$tag, draft:false, prerelease:false}' ;;
            *) exit 9 ;;
        esac ;;
    'api -H')
        id=${4##*/}
        name=$(jq -er --argjson id "$id" '.assets[] | select(.id == $id) | .name' "$RELEASE_STATE")
        cat "$FIXTURE/$name" ;;
    api\ */commits/*/status) echo success ;;
    api\ */commits/*) ;;
    'api graphql')
        jq -nc --arg tag "${LATEST_TAG:-}" \
            '{data:{repository:{latestRelease:(if $tag == "" then null else {tagName:$tag} end)}}}' ;;
    api\ */releases/latest) echo 42 ;;
    api\ */releases/42)
        jq -c --arg changed "${CHANGE_ON_REREAD:-}" 'if $changed == "1" then .draft = false else . end' "$RELEASE_STATE" ;;
    api\ */releases)
        if [ "${LOOKUP_FAIL:-}" = gh ]; then echo 'gh lookup fixture failed' >&2; exit 5; fi
        jq -c '[if . == null then [] else [.] end]' "$RELEASE_STATE" ;;
    'release create') cp "$RELEASE_STATE.complete" "$RELEASE_STATE" ;;
    'secret list')
        printf '%s\n' APPLE_CERT_P12 APPLE_CERT_PASSWORD APPLE_API_KEY APPLE_API_KEY_ID APPLE_API_ISSUER MINISIGN_SECRET_KEY_B64 ;;
    'variable list') echo APPLE_TEAM_ID ;;
    *) exit 9 ;;
esac
STUB
cat >"$scratch/bin/cargo" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
mkdir -p "$5/release"
printf '#!/usr/bin/env bash\nexit 0\n' >"$5/release/ensemblr-verify"
chmod +x "$5/release/ensemblr-verify"
STUB
cat >"$project/packaging/tap.sh" <<'STUB'
#!/usr/bin/env bash
printf 'tap %s\n' "$*" >>"$CALLS"
STUB
chmod +x "$scratch/bin/"* "$project/packaging/tap.sh"

while IFS= read -r name; do
    printf '%s\n' "$name" >"$FIXTURE/$name"
    case $name in
        *.json)
            product=Ensemblr
            target=${name#update-}
            if [[ "$name" == concierge-* ]]; then product=Concierge; target=${name#concierge-update-}; fi
            asset="$product-$version-${target%.json}.zip"
            if [[ "$target" == linux-* ]]; then asset="$product-$version-x86_64.AppImage"; fi
            jq -n --arg url "https://github.com/ensemblr-hq/ensemblr/releases/download/v$version/$asset" \
                '{url:$url,name:"0.3.0",notes:"notes",pub_date:"2026-11-30T00:00:00Z"}' >"$FIXTURE/$name" ;;
    esac
done < <("$assets" list "$version")
"$draft" checksums "$FIXTURE"
"$assets" list "$version" | jq -Rn --arg sha "$BUILD_SHA" '
    {id:42, tag_name:"v0.3.0", draft:true, prerelease:false,
     assets: ([inputs] | to_entries | map({id: (.key + 100), name: .value, state:"uploaded",
         label: (if .value == "SHA256SUMS" then "SHA256SUMS (built from " + $sha + ")" else null end)}))}
' >"$RELEASE_STATE.complete"

# Runs a command and exits with status 1 unless it fails with diagnostic $1.
refuses() {
    local diagnostic=$1
    shift
    if "$@" >"$scratch/output" 2>&1 || ! grep -Fq "$diagnostic" "$scratch/output"; then
        cat "$scratch/output" >&2
        echo "expected refusal: $diagnostic" >&2
        exit 1
    fi
}

# Fails the test if any command attempted to change a GitHub release.
no_mutation() {
    if grep -Eq 'gh (api --method (PATCH|DELETE)|release create)' "$CALLS"; then
        cat "$CALLS" >&2
        exit 1
    fi
}

cp "$RELEASE_STATE.complete" "$RELEASE_STATE"
: >"$CALLS"
"$draft" create "$version" "$FIXTURE" "$notes" "$BUILD_SHA"
no_mutation
refuses 'the workflow built' env REMOTE_COMMIT="$TAG_SHA" "$draft" create "$version" "$FIXTURE" "$notes" "$BUILD_SHA"
refuses 'the release was built from' env REMOTE_COMMIT="$TAG_SHA" "$publish" "$version"
refuses 'moved during release verification' env PEELED_COMMIT="$TAG_SHA" "$publish" "$version"
refuses 'origin must point to' env ORIGIN_URL='https://github.com/example/ensemblr' "$publish" "$version"
refuses 'origin must point to' env ORIGIN_URL='https://github.com/example/ensemblr' "$check"
refuses 'is already published as Latest' env LATEST_TAG=v0.10.0 "$publish" "$version"
no_mutation
: >"$CALLS"
refuses "can't fast-forward" env BRANCH_ADVANCED=1 "$publish" "$version"
refuses 'changed during release verification' env CHANGE_ON_REREAD=1 "$publish" "$version"
refuses 'gh lookup fixture failed' env LOOKUP_FAIL=gh "$draft" create "$version" "$FIXTURE" "$notes" "$BUILD_SHA"
no_mutation
: >"$CALLS"
refuses 'did not confirm publication' env PATCH_TAG=v0.3.1 "$publish" "$version"
if grep -q '^git push ' "$CALLS"; then exit 1; fi
: >"$CALLS"
jq '(.assets[] | select(.name == "SHA256SUMS") | .label) = "stale"' "$RELEASE_STATE.complete" >"$RELEASE_STATE"
refuses 'complete draft with unexpected assets or a different build commit' "$draft" create "$version" "$FIXTURE" "$notes" "$BUILD_SHA"
no_mutation

jq '.assets[0].state = "starter"' "$RELEASE_STATE.complete" >"$RELEASE_STATE"
"$draft" create "$version" "$FIXTURE" "$notes" "$BUILD_SHA"
grep -Fxq 'gh api --method DELETE repos/ensemblr-hq/ensemblr/releases/42' "$CALLS"
grep -Fq "SHA256SUMS#SHA256SUMS (built from $BUILD_SHA)" "$CALLS"
"$publish" "$version"
grep -Fq 'gh api --method PATCH repos/ensemblr-hq/ensemblr/releases/42 -f tag_name=v0.3.0 ' "$CALLS"

: >"$CALLS"
jq '.draft = false' "$RELEASE_STATE.complete" >"$RELEASE_STATE"
refuses 'already published' "$draft" create "$version" "$FIXTURE" "$notes" "$BUILD_SHA"
"$publish" "$version"
no_mutation
grep -Fxq "git push origin $BUILD_SHA:refs/heads/release" "$CALLS"

echo null >"$RELEASE_STATE"
refuses 'git lookup fixture failed' env LOOKUP_FAIL=git "$check"
refuses 'gh lookup fixture failed' env LOOKUP_FAIL=gh "$check"
env GH_REPO=example/ensemblr "$check"
grep -Fq 'gh api repos/ensemblr-hq/ensemblr/commits/' "$CALLS"
grep -Fq 'gh secret list --repo ensemblr-hq/ensemblr --env release' "$CALLS"
printf '\n \t\n' >"$notes"
refuses 'write complete release notes' "$check"
printf 'macOS compatibility note\n\nPlaceholder: write the notes\n' >"$notes"
refuses 'write complete release notes' "$check"
rm "$notes"
refuses 'write complete release notes' "$check"
echo 'release shell tests: passed'
