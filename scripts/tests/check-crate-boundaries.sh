#!/usr/bin/env bash
# Tests scripts/check-crate-boundaries.sh on the `cargo metadata` of five
# made-up workspaces in fixtures/. All five hold shared crates
# (ensemblr-base, ensemblr-harness), one of Ensemblr's (ensemblr-core) and
# two of Concierge's (concierge-core, concierge-daemon), which use the
# shared ones.
#
# - clean.json keeps every rule.
# - shared-depends-on-concierge.json gives ensemblr-base a dev dependency on
#   concierge-core, and the shared ensemblr-harness a dependency on
#   ensemblr-core.
# - wrong-license.json gives concierge-core the license Apache-2.0.
# - concierge-depends-on-ensemblr.json gives concierge-daemon a dev
#   dependency on Ensemblr's ensemblr-core.
# - ensemblr-target-renamed.json gives Ensemblr's ensemblr-core a macOS-only
#   dev dependency on concierge-core, renamed `cc`: neither the rename nor
#   the target may hide the edge.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
check="$here/../check-crate-boundaries.sh"
failed=0

# expect <fixture> <pass|fail> [<line the output must hold>...]
expect() {
    local fixture=$1 want=$2 output status=0 line
    shift 2
    output=$(CRATE_BOUNDARIES_METADATA="$here/fixtures/$fixture" "$check" 2>&1) || status=$?
    if { [ "$want" = pass ] && [ "$status" -ne 0 ]; } ||
        { [ "$want" = fail ] && [ "$status" -eq 0 ]; }; then
        echo "FAIL $fixture: wanted it to $want, it exited $status:" >&2
        printf '%s\n' "$output" >&2
        failed=1
        return
    fi
    for line in "$@"; do
        if ! printf '%s\n' "$output" | grep -qxF -- "$line"; then
            echo "FAIL $fixture: no line \"$line\" in:" >&2
            printf '%s\n' "$output" >&2
            failed=1
            return
        fi
    done
    echo "ok   $fixture"
}

expect clean.json pass \
    "boundaries: 5 crates, each on its side"
expect shared-depends-on-concierge.json fail \
    "boundaries: ensemblr-base (crates/ensemblr-base) -> concierge-core [dev]: a public crate can't depend on one of Concierge's" \
    "boundaries: ensemblr-harness (crates/ensemblr-harness) -> ensemblr-core: a shared crate can't depend on one of Ensemblr's own"
expect wrong-license.json fail \
    "boundaries: concierge-core (apps/concierge/crates/concierge-core) has license \"Apache-2.0\"; crates on its side are LicenseRef-Proprietary"

expect concierge-depends-on-ensemblr.json fail \
    "boundaries: concierge-daemon (apps/concierge/crates/concierge-daemon) -> ensemblr-core [dev]: a Concierge crate can't depend on one of Ensemblr's own"
expect ensemblr-target-renamed.json fail \
    "boundaries: ensemblr-core (apps/ensemblr/crates/ensemblr-core) -> concierge-core [dev]: a public crate can't depend on one of Concierge's"

exit "$failed"
